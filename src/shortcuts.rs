//! New Tab shortcut storage.
//!
//! Shortcuts are stored as JSON because a shortcut can contain a data-URL
//! photo, which does not fit the single-line bookmark format. The file is
//! per-profile: `shortcuts.json` for profile 1 and `shortcuts-<id>.json` for
//! additional local profiles.

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde_json::Value;

const MAX_SHORTCUTS: usize = 100;
const MAX_NAME_CHARS: usize = 80;
const MAX_URL_CHARS: usize = 2048;
const MAX_PHOTO_CHARS: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub name: String,
    pub url: String,
    /// Optional `data:image/...` tile image.
    pub photo: String,
}

impl Shortcut {
    fn normalized(name: &str, url: &str, photo: &str) -> Option<Self> {
        let name = name.trim().chars().take(MAX_NAME_CHARS).collect::<String>();
        let url = url.trim().chars().take(MAX_URL_CHARS).collect::<String>();
        if name.is_empty() || url.is_empty() {
            return None;
        }
        let photo = photo.trim();
        let photo = if photo.starts_with("data:image/") {
            photo.chars().take(MAX_PHOTO_CHARS).collect()
        } else {
            String::new()
        };
        Some(Self { name, url, photo })
    }
}

/// Default shortcuts file for the primary profile.
///
/// Windows uses `%APPDATA%\SeyrixBrowser\shortcuts.json`; other platforms use
/// `$HOME/.config/seyrix-browser/shortcuts.json`.
pub fn store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(
                PathBuf::from(appdata)
                    .join("SeyrixBrowser")
                    .join("shortcuts.json"),
            );
        }
    }

    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("seyrix-browser")
                .join("shortcuts.json"),
        );
    }

    None
}

pub fn load(path: &std::path::Path) -> io::Result<Vec<Shortcut>> {
    let text = fs::read_to_string(path)?;
    parse_shortcuts(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn save(path: &std::path::Path, shortcuts: &[Shortcut]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serialize_shortcuts(shortcuts);
    fs::write(path, json)
}

/// Parse either the stored `{"shortcuts": [...]}` object or the bare array
/// sent by the New Tab page over IPC.
pub fn parse_shortcuts(text: &str) -> Result<Vec<Shortcut>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("invalid shortcut data: {error}"))?;
    let items = match &value {
        Value::Array(items) => items,
        Value::Object(object) => object
            .get("shortcuts")
            .and_then(Value::as_array)
            .ok_or_else(|| "shortcut data has no shortcuts array".to_string())?,
        _ => return Err("shortcut data must be an array or object".to_string()),
    };

    let mut shortcuts = Vec::new();
    for item in items.iter().take(MAX_SHORTCUTS) {
        let Some(shortcut) = Shortcut::normalized(
            item.get("name").and_then(Value::as_str).unwrap_or(""),
            item.get("url").and_then(Value::as_str).unwrap_or(""),
            item.get("photo").and_then(Value::as_str).unwrap_or(""),
        ) else {
            continue;
        };
        shortcuts.push(shortcut);
    }
    Ok(shortcuts)
}

pub fn serialize_shortcuts(shortcuts: &[Shortcut]) -> String {
    let items: Vec<Value> = shortcuts
        .iter()
        .map(|shortcut| {
            serde_json::json!({
                "name": shortcut.name,
                "url": shortcut.url,
                "photo": shortcut.photo,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "shortcuts": items }))
        .unwrap_or_else(|_| "{\"shortcuts\":[]}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_shortcuts() {
        let text = r#"{"shortcuts":[{"name":"Rust","url":"https://rust-lang.org","photo":"data:image/png;base64,AAA"}]}"#;
        let shortcuts = parse_shortcuts(text).unwrap();
        assert_eq!(shortcuts.len(), 1);
        assert_eq!(shortcuts[0].name, "Rust");
        assert_eq!(shortcuts[0].photo, "data:image/png;base64,AAA");
        let parsed = parse_shortcuts(&serialize_shortcuts(&shortcuts)).unwrap();
        assert_eq!(parsed, shortcuts);
    }

    #[test]
    fn accepts_bare_array_from_page_ipc() {
        let shortcuts =
            parse_shortcuts(r#"[{"name":"Docs","url":"https://example.com"}]"#).unwrap();
        assert_eq!(shortcuts[0].url, "https://example.com");
        assert!(shortcuts[0].photo.is_empty());
    }

    #[test]
    fn skips_invalid_entries_and_rejects_bad_shapes() {
        let shortcuts = parse_shortcuts(r#"[{"name":"","url":"https://a"},{"name":"A","url":""},{"name":"B","url":"https://b"}]"#).unwrap();
        assert_eq!(shortcuts.len(), 1);
        assert!(parse_shortcuts("{}").is_err());
        assert!(parse_shortcuts("not json").is_err());
    }

    #[test]
    fn photo_must_be_an_image_data_url() {
        let shortcuts = parse_shortcuts(
            r#"[{"name":"A","url":"https://a","photo":"https://evil.example/x.png"}]"#,
        )
        .unwrap();
        assert!(shortcuts[0].photo.is_empty());
    }
}
