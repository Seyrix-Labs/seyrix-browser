//! Bookmark storage: a tiny line-based format with no extra dependencies.
//!
//! Each bookmark is stored as `title<TAB>url`. Titles are sanitized to a single
//! line; the URL is stored verbatim because it is already normalized by `net`.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

impl Bookmark {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        let mut title = title.into();
        let url = url.into();
        if title.trim().is_empty() {
            title = url.clone();
        }
        Self {
            title: sanitize_line(&title),
            url: sanitize_line(&url),
        }
    }
}

/// Default per-user bookmark file location.
///
/// Windows uses `%APPDATA%\SeyrixBrowser\bookmarks.txt`; other platforms use
/// `$HOME/.config/seyrix-browser/bookmarks.txt`.
pub fn store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(
                PathBuf::from(appdata)
                    .join("SeyrixBrowser")
                    .join("bookmarks.txt"),
            );
        }
    }

    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("seyrix-browser")
                .join("bookmarks.txt"),
        );
    }

    None
}

pub fn load(path: &Path) -> io::Result<Vec<Bookmark>> {
    let text = fs::read_to_string(path)?;
    Ok(parse_bookmarks(&text))
}

pub fn save(path: &Path, bookmarks: &[Bookmark]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serialize_bookmarks(bookmarks))
}

pub fn parse_bookmarks(text: &str) -> Vec<Bookmark> {
    let mut bookmarks = Vec::new();
    let mut seen = HashSet::new();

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

        let bookmark = Bookmark::new(title, url);
        if seen.insert(bookmark.url.clone()) {
            bookmarks.push(bookmark);
        }
    }

    bookmarks
}

pub fn serialize_bookmarks(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from("# Seyrix Browser bookmarks\n");
    for bookmark in bookmarks {
        out.push_str(&bookmark.title);
        out.push('\t');
        out.push_str(&bookmark.url);
        out.push('\n');
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_title_tab_url_lines() {
        let text = "Rust\thttps://www.rust-lang.org/\nExample\thttps://example.com/\n";
        let bookmarks = parse_bookmarks(text);
        assert_eq!(bookmarks.len(), 2);
        assert_eq!(bookmarks[0].title, "Rust");
        assert_eq!(bookmarks[0].url, "https://www.rust-lang.org/");
    }

    #[test]
    fn url_only_lines_use_url_as_title() {
        let bookmarks = parse_bookmarks("https://example.com/\n");
        assert_eq!(bookmarks[0].title, "https://example.com/");
    }

    #[test]
    fn skips_blank_comments_and_duplicates() {
        let text = "# comment\n\nhttps://a.example/\nhttps://a.example/\n  \n";
        let bookmarks = parse_bookmarks(text);
        assert_eq!(bookmarks.len(), 1);
        assert_eq!(bookmarks[0].url, "https://a.example/");
    }

    #[test]
    fn serialize_round_trips() {
        let bookmarks = vec![
            Bookmark::new("Rust", "https://www.rust-lang.org/"),
            Bookmark::new("Local", "file:///C:/temp/page.html"),
        ];
        let parsed = parse_bookmarks(&serialize_bookmarks(&bookmarks));
        assert_eq!(parsed, bookmarks);
    }

    #[test]
    fn titles_are_single_line() {
        let bookmark = Bookmark::new("Two\nLines\tHere", "https://example.com/");
        assert_eq!(bookmark.title, "Two Lines Here");
        assert!(!bookmark.title.contains('\n'));
        assert!(!bookmark.title.contains('\t'));
    }
}
