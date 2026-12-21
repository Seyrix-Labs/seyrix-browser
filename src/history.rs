//! Persistent browsing history: a small line-based store.
//!
//! Each visit is stored as `title<TAB>url`, newest first. Titles are
//! sanitized to a single line; the URL is stored verbatim because it is
//! already normalized by `net`.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
}

impl HistoryEntry {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        let url = sanitize_line(&url.into());
        let mut title = sanitize_line(&title.into());
        if title.is_empty() {
            title = url.clone();
        }
        Self { title, url }
    }
}

/// Default per-user history file location.
///
/// Windows uses `%APPDATA%\SeyrixBrowser\history.txt`; other platforms use
/// `$HOME/.config/seyrix-browser/history.txt`.
pub fn store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(
                PathBuf::from(appdata)
                    .join("SeyrixBrowser")
                    .join("history.txt"),
            );
        }
    }

    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("seyrix-browser")
                .join("history.txt"),
        );
    }

    None
}

pub fn load(path: &Path) -> io::Result<Vec<HistoryEntry>> {
    let text = fs::read_to_string(path)?;
    Ok(parse_history(&text))
}

pub fn save(path: &Path, entries: &[HistoryEntry]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serialize_history(entries))
}

pub fn parse_history(text: &str) -> Vec<HistoryEntry> {
    let mut entries = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (title, url) = match line.split_once('\t') {
            Some((title, url)) => (title.trim(), url.trim()),
            None => (line, line),
        };
        if url.is_empty() {
            continue;
        }
        entries.push(HistoryEntry::new(title, url));
    }
    entries
}

pub fn serialize_history(entries: &[HistoryEntry]) -> String {
    let mut out = String::from("# Seyrix Browser history\n");
    for entry in entries {
        out.push_str(&entry.title);
        out.push('\t');
        out.push_str(&entry.url);
        out.push('\n');
    }
    out
}

/// Add a visit at the top of the list. A visit to the page that is already at
/// the top (a reload) does not add a second entry.
pub fn record(entries: &mut Vec<HistoryEntry>, title: &str, url: &str) {
    let url = sanitize_line(url);
    if url.is_empty() {
        return;
    }
    if entries.first().is_some_and(|entry| entry.url == url) {
        return;
    }
    entries.insert(0, HistoryEntry::new(title, url));
    entries.truncate(MAX_ENTRIES);
}

/// Keep the newest history entry for `url` in sync with a late page title.
pub fn update_title(entries: &mut [HistoryEntry], url: &str, title: &str) {
    let title = sanitize_line(title);
    if title.is_empty() {
        return;
    }
    let Some(entry) = entries.iter_mut().find(|entry| entry.url == url) else {
        return;
    };
    entry.title = title;
}

fn sanitize_line(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            '\t' | '\r' | '\n' => ' ',
            _ => ch,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Maximum number of visits kept on disk.
pub const MAX_ENTRIES: usize = 5000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let entries = vec![
            HistoryEntry::new("Example", "https://example.com/"),
            HistoryEntry::new("Rust", "https://www.rust-lang.org/"),
        ];
        assert_eq!(parse_history(&serialize_history(&entries)), entries);
    }

    #[test]
    fn record_puts_newest_first_and_skips_repeat() {
        let mut entries = Vec::new();
        record(&mut entries, "A", "https://a.test/");
        record(&mut entries, "B", "https://b.test/");
        record(&mut entries, "B again", "https://b.test/");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].url, "https://b.test/");
        assert_eq!(entries[1].url, "https://a.test/");
    }

    #[test]
    fn update_title_replaces_title_for_url() {
        let mut entries = vec![HistoryEntry::new("https://a.test/", "https://a.test/")];
        update_title(&mut entries, "https://a.test/", "A page");
        assert_eq!(entries[0].title, "A page");
    }
}
