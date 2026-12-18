//! Browser profile storage: a tiny line-based format with no extra dependencies.
//!
//! Each profile is stored as `id<TAB>name<TAB>avatar<TAB>accent`. The active
//! profile id is stored on an `active<TAB>id` line. Guest sessions are runtime
//! only and are never written to disk.

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

pub const PROFILE_ACCENT_COUNT: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: u64,
    pub name: String,
    /// Single-character badge shown in the toolbar avatar.
    pub avatar: String,
    /// Index into the UI accent palette.
    pub accent: usize,
    /// Optional path to a local image used as the profile photo.
    pub photo: String,
    /// Email of the linked Google account, if any.
    pub email: String,
}

impl Profile {
    pub fn badge(&self) -> String {
        self.avatar
            .trim()
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().next().unwrap_or(ch))
            .unwrap_or('S')
            .to_string()
    }

    pub fn is_guest(&self) -> bool {
        self.id == 0
    }
}

pub fn default_profile() -> Profile {
    Profile {
        id: 1,
        name: "Seyrix".to_string(),
        avatar: "S".to_string(),
        accent: 0,
        photo: String::new(),
        email: String::new(),
    }
}

pub fn guest_profile() -> Profile {
    Profile {
        id: 0,
        name: "Guest".to_string(),
        avatar: "G".to_string(),
        accent: PROFILE_ACCENT_COUNT - 1,
        photo: String::new(),
        email: String::new(),
    }
}

#[derive(Debug, Clone)]
pub struct ProfileStore {
    pub profiles: Vec<Profile>,
    pub active_id: u64,
    /// Guest is a temporary, non-persisted profile session.
    pub guest: bool,
    path: Option<PathBuf>,
}

impl ProfileStore {
    pub fn load() -> Self {
        let path = store_path();
        let mut store = Self {
            profiles: Vec::new(),
            active_id: default_profile().id,
            guest: false,
            path,
        };

        if let Some(path) = store.path.clone() {
            match fs::read_to_string(&path) {
                Ok(text) => store.parse(&text),
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    eprintln!(
                        "[browser] could not load profiles {}: {error}",
                        path.display()
                    );
                }
                Err(_) => {}
            }
        }

        store.ensure_default();
        if !store
            .profiles
            .iter()
            .any(|profile| profile.id == store.active_id)
        {
            store.active_id = default_profile().id;
        }
        store
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serialize_profiles(self))
    }

    fn parse(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('\t') {
                if key == "active" {
                    if let Ok(id) = value.trim().parse::<u64>() {
                        self.active_id = id;
                    }
                    continue;
                }
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 4 {
                continue;
            }
            let Ok(id) = fields[0].trim().parse::<u64>() else {
                continue;
            };
            let accent = fields[3].trim().parse::<usize>().unwrap_or(0);
            self.profiles.push(Profile {
                id,
                name: sanitize_field(fields[1]),
                avatar: sanitize_field(fields[2]),
                accent: accent.min(PROFILE_ACCENT_COUNT - 1),
                photo: fields
                    .get(4)
                    .map(|value| sanitize_field(value))
                    .unwrap_or_default(),
                email: fields
                    .get(5)
                    .map(|value| sanitize_field(value))
                    .unwrap_or_default(),
            });
        }
    }

    fn ensure_default(&mut self) {
        if !self.profiles.iter().any(|profile| profile.id == 1) {
            self.profiles.insert(0, default_profile());
        }
    }

    pub fn active_profile(&self) -> Profile {
        if self.guest {
            return guest_profile();
        }
        self.profiles
            .iter()
            .find(|profile| profile.id == self.active_id)
            .cloned()
            .unwrap_or_else(default_profile)
    }

    pub fn is_guest(&self) -> bool {
        self.guest
    }

    pub fn select(&mut self, id: u64) -> bool {
        if !self.profiles.iter().any(|profile| profile.id == id) {
            return false;
        }
        self.active_id = id;
        self.guest = false;
        true
    }

    pub fn open_guest(&mut self) {
        self.guest = true;
    }

    /// Local sign-out: drop to the temporary Guest session.
    pub fn sign_out(&mut self) {
        self.guest = true;
    }

    pub fn add_profile(&mut self, name: &str) -> u64 {
        let id = self
            .profiles
            .iter()
            .map(|profile| profile.id)
            .max()
            .unwrap_or(0)
            + 1;
        let name = if name.trim().is_empty() {
            format!("Profile {id}")
        } else {
            sanitize_field(name)
        };
        let avatar = name
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().next().unwrap_or(ch).to_string())
            .unwrap_or_else(|| "P".to_string());
        let accent = (id as usize) % PROFILE_ACCENT_COUNT;
        self.profiles.push(Profile {
            id,
            name,
            avatar,
            accent,
            photo: String::new(),
            email: String::new(),
        });
        id
    }

    pub fn remove_profile(&mut self, id: u64) -> bool {
        if self.profiles.len() <= 1 {
            return false;
        }
        let Some(index) = self.profiles.iter().position(|profile| profile.id == id) else {
            return false;
        };
        self.profiles.remove(index);
        if self.active_id == id {
            self.active_id = default_profile().id;
            self.guest = false;
        }
        true
    }

    pub fn rename_profile(&mut self, id: u64, name: &str) -> bool {
        let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == id) else {
            return false;
        };
        let name = sanitize_field(name);
        if name.is_empty() {
            return false;
        }
        if let Some(ch) = name.chars().next() {
            profile.avatar = ch.to_uppercase().next().unwrap_or(ch).to_string();
        }
        profile.name = name;
        true
    }

    pub fn update_profile(
        &mut self,
        id: u64,
        name: &str,
        avatar: &str,
        accent: usize,
        photo: &str,
    ) -> bool {
        let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == id) else {
            return false;
        };
        let name = sanitize_field(name);
        if name.is_empty() {
            return false;
        }
        let avatar = sanitize_field(avatar);
        profile.name = name;
        if !avatar.is_empty() {
            profile.avatar = avatar
                .chars()
                .next()
                .map(|ch| ch.to_uppercase().next().unwrap_or(ch).to_string())
                .unwrap_or_else(|| profile.avatar.clone());
        }
        profile.accent = accent.min(PROFILE_ACCENT_COUNT - 1);
        profile.photo = sanitize_field(photo);
        true
    }

    /// Link a Google account to a profile: stores the account email and
    /// name, and swaps in the downloaded profile photo.
    pub fn link_google(&mut self, id: u64, email: &str, name: &str, photo: &str) -> bool {
        let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == id) else {
            return false;
        };
        profile.email = sanitize_field(email);
        let name = sanitize_field(name);
        if !name.is_empty() {
            profile.name = name;
        }
        let photo = sanitize_field(photo);
        if !photo.is_empty() {
            profile.photo = photo;
        }
        true
    }
}

/// Default per-user profile file location.
///
/// Windows uses `%APPDATA%\SeyrixBrowser\profiles.txt`; other platforms use
/// `$HOME/.config/seyrix-browser/profiles.txt`.
pub fn store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(
                PathBuf::from(appdata)
                    .join("SeyrixBrowser")
                    .join("profiles.txt"),
            );
        }
    }

    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("seyrix-browser")
                .join("profiles.txt"),
        );
    }

    None
}

fn serialize_profiles(store: &ProfileStore) -> String {
    let mut out = String::from("# Seyrix Browser profiles\n");
    out.push_str("active\t");
    out.push_str(&store.active_id.to_string());
    out.push('\n');
    for profile in &store.profiles {
        out.push_str(&profile.id.to_string());
        out.push('\t');
        out.push_str(&profile.name);
        out.push('\t');
        out.push_str(&profile.avatar);
        out.push('\t');
        out.push_str(&profile.accent.to_string());
        out.push('\t');
        out.push_str(&profile.photo);
        out.push('\t');
        out.push_str(&profile.email);
        out.push('\n');
    }
    out
}

fn sanitize_field(value: &str) -> String {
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
    fn default_profile_is_seeded() {
        let mut store = ProfileStore {
            profiles: Vec::new(),
            active_id: 1,
            guest: false,
            path: None,
        };
        store.ensure_default();
        assert_eq!(store.profiles.len(), 1);
        assert_eq!(store.active_profile().name, "Seyrix");
    }

    #[test]
    fn add_select_remove_profiles() {
        let mut store = ProfileStore {
            profiles: vec![default_profile()],
            active_id: 1,
            guest: false,
            path: None,
        };
        let id = store.add_profile("Work");
        assert!(store.select(id));
        assert_eq!(store.active_profile().name, "Work");
        assert!(store.remove_profile(id));
        assert_eq!(store.active_profile().id, 1);
    }

    #[test]
    fn guest_is_not_a_stored_profile() {
        let mut store = ProfileStore {
            profiles: vec![default_profile()],
            active_id: 1,
            guest: false,
            path: None,
        };
        store.open_guest();
        assert!(store.is_guest());
        assert_eq!(store.active_profile().name, "Guest");
        assert_eq!(store.profiles.len(), 1);
    }
}
