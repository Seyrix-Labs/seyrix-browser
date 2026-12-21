//! Browser settings: a tiny `key=value` store with no extra dependencies.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Browser theme: `"dark"` or `"light"`.
    pub theme: String,
    /// Make built-in tabs follow the browser theme.
    pub sync_tabs: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            sync_tabs: true,
        }
    }
}

impl Settings {
    pub fn is_light(&self) -> bool {
        self.theme == "light"
    }

    /// Built-in pages use light colors only when the user picked the light
    /// theme and turned tab sync on.
    pub fn pages_light(&self) -> bool {
        self.is_light() && self.sync_tabs
    }
}

/// Location of the settings file next to the other per-user stores.
pub fn store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(
                PathBuf::from(appdata)
                    .join("SeyrixBrowser")
                    .join("settings.txt"),
            );
        }
    }
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("seyrix-browser")
                .join("settings.txt"),
        );
    }
    None
}

pub fn load(path: &Path) -> io::Result<Settings> {
    let text = fs::read_to_string(path)?;
    Ok(parse_settings(&text))
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serialize_settings(settings))
}

pub fn parse_settings(text: &str) -> Settings {
    let mut settings = Settings::default();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "theme" => {
                let value = value.trim().to_ascii_lowercase();
                settings.theme = if value == "light" { "light" } else { "dark" }.to_string();
            }
            "sync_tabs" => {
                settings.sync_tabs = matches!(value.trim(), "1" | "true" | "yes" | "on");
            }
            _ => {}
        }
    }
    settings
}

pub fn serialize_settings(settings: &Settings) -> String {
    format!(
        "# Seyrix Browser settings\ntheme={}\nsync_tabs={}\n",
        if settings.is_light() { "light" } else { "dark" },
        if settings.sync_tabs { 1 } else { 0 }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_settings() {
        let mut settings = Settings::default();
        settings.theme = "light".to_string();
        settings.sync_tabs = false;
        assert_eq!(parse_settings(&serialize_settings(&settings)), settings);
        assert!(!settings.pages_light());
    }

    #[test]
    fn unknown_values_fall_back_to_defaults() {
        let settings = parse_settings("theme=blue\nsync_tabs=maybe\n");
        assert_eq!(settings.theme, "dark");
        assert!(!settings.sync_tabs);
    }
}
