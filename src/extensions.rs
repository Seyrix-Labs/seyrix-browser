//! Chrome Web Store extension download, unpack, and local catalog.
//!
//! WebView2 can load unpacked extension folders through
//! `ICoreWebView2Profile7::AddBrowserExtension`. The Chrome Web Store does not
//! serve those folders directly, so this module downloads the CRX package,
//! strips the CRX3/CRX2 container, extracts the ZIP payload, and leaves a
//! stable folder under the Seyrix profile directory for the engine to load.

use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

const HTTP_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_CRX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_UNPACKED_FILES: usize = 50_000;
const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Extensions Seyrix can install on demand from the Chrome Web Store.
pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "gighmmpiobklfepjocnamgkkbiglidom",
        name: "AdBlock — block ads across the web",
        description: "Block ads on YouTube and your favorite sites for free",
    },
    CatalogEntry {
        id: "effdbpeggelllpfkjppbokhmmiinhlmg",
        name: "Better Lyrics (Lyrics for YouTube Music)",
        description: "Show lyrics for YouTube Music videos",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledExtension {
    /// Folder name under the installed-extensions root. For Seyrix-installed
    /// store extensions this is the Chrome Web Store extension id.
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub path: PathBuf,
}

/// Folder that WebView2 bootstraps on the first webview (`with_extensions_path`).
pub fn installed_root() -> Option<PathBuf> {
    crate::profiles::store_path().and_then(|path| {
        path.parent()
            .map(|dir| dir.join("extensions").join("installed"))
    })
}

/// Create the installed-extensions root if needed and return its path.
pub fn prepare_installed_root() -> Option<PathBuf> {
    let root = installed_root()?;
    fs::create_dir_all(&root).ok()?;
    Some(root)
}

pub fn catalog_entry(id: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|entry| entry.id == id)
}

/// Whether `id` has the shape of a Chrome extension id folder name.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn is_store_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "chromewebstore.google.com"
        || host.ends_with(".chromewebstore.google.com")
        || host == "chrome.google.com"
        || host.ends_with(".chrome.google.com")
}

/// Whether `url` points at the Chrome Web Store, where Seyrix can offer
/// one-click extension installs.
pub fn is_store_url(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|url| {
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(is_store_host)
    })
}

/// Extract an extension id from user input: either a bare id or a Chrome Web
/// Store detail URL (`.../detail/<slug>/<32-char id>`).
pub fn store_extension_id(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if is_valid_id(input) {
        return Some(input.to_string());
    }
    let parsed = url::Url::parse(input)
        .ok()
        .or_else(|| url::Url::parse(&format!("https://{input}")).ok())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    if !is_store_host(host) {
        return None;
    }
    parsed
        .path_segments()?
        .filter(|segment| {
            segment.len() == 32 && segment.chars().all(|ch| ('a'..='p').contains(&ch))
        })
        .last()
        .map(str::to_string)
}

/// List unpacked extension folders that Seyrix will load on startup.
pub fn installed_extensions(root: &Path) -> Vec<InstalledExtension> {
    let mut installed = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return installed;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        let manifest = path.join("manifest.json");
        if !manifest.is_file() {
            continue;
        }
        let info = manifest_info(&manifest);
        let fallback = file_name.clone();
        installed.push(InstalledExtension {
            id: file_name,
            name: info.0.filter(|name| !name.is_empty()).unwrap_or(fallback),
            description: info.1,
            version: info.2,
            path,
        });
    }
    installed.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    installed
}

/// Download `id` from the Chrome Web Store update endpoint and unpack it into
/// `installed_root/<id>`. Returns the stable extension folder path.
pub fn download_and_unpack(id: &str, installed_root: &Path) -> Result<PathBuf, String> {
    validate_extension_id(id)?;
    fs::create_dir_all(installed_root)
        .map_err(|error| format!("could not create extensions folder: {error}"))?;

    let crx = download_crx(id)?;
    let zip_offset = crx_zip_offset(&crx)?;
    if zip_offset >= crx.len() || &crx[zip_offset..zip_offset + 2] != b"PK" {
        return Err("downloaded package is not a Chrome extension archive".to_string());
    }

    let staging_root = installed_root
        .parent()
        .map(|parent| parent.join("staging"))
        .unwrap_or_else(|| installed_root.to_path_buf());
    let staging = staging_root.join(format!("{id}-{}", std::process::id()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging)
        .map_err(|error| format!("could not create staging folder: {error}"))?;

    let result = (|| {
        extract_zip(&crx[zip_offset..], &staging)?;
        if !staging.join("manifest.json").is_file() {
            return Err("extension archive did not contain manifest.json".to_string());
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    let destination = installed_root.join(id);
    if destination.exists() {
        fs::remove_dir_all(&destination)
            .map_err(|error| format!("could not replace existing extension: {error}"))?;
    }
    fs::rename(&staging, &destination).map_err(|error| {
        let _ = fs::remove_dir_all(&staging);
        format!("could not install unpacked extension: {error}")
    })?;
    Ok(destination)
}

fn validate_extension_id(id: &str) -> Result<(), String> {
    if is_valid_id(id) {
        Ok(())
    } else {
        Err(format!("invalid extension id: {id}"))
    }
}

fn crx_url(id: &str) -> String {
    let mut url = url::Url::parse("https://clients2.google.com/service/update2/crx")
        .expect("Chrome update endpoint must be valid");
    url.query_pairs_mut()
        .append_pair("response", "redirect")
        .append_pair("os", "win")
        .append_pair("arch", "x86-64")
        .append_pair("os_arch", "x86-64")
        .append_pair("nacl_arch", "x86-64")
        .append_pair("prod", "chromecrx")
        .append_pair("prodchannel", "unknown")
        .append_pair("prodversion", "141.0")
        .append_pair("lang", "en-US")
        .append_pair("acceptformat", "crx2,crx3")
        .append_pair("x", &format!("id={id}&installsource=ondemand&uc"));
    url.to_string()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .user_agent(CHROME_UA)
        .build()
        .new_agent()
}

fn download_crx(id: &str) -> Result<Vec<u8>, String> {
    let url = crx_url(id);
    let mut response = agent()
        .get(&url)
        .call()
        .map_err(|error| format!("could not download extension: {error}"))?;
    let status = response.status().as_u16();
    if status == 204 {
        return Err("Chrome Web Store returned no extension package".to_string());
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_CRX_BYTES)
        .read_to_vec()
        .map_err(|error| format!("could not read extension download: {error}"))
}

/// Locate the ZIP payload inside a CRX2 or CRX3 container.
fn crx_zip_offset(bytes: &[u8]) -> Result<usize, String> {
    if bytes.len() < 12 || &bytes[..4] != b"Cr24" {
        return Err("download is not a CRX package".to_string());
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or([0; 4]));
    match version {
        3 => {
            let header_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or([0; 4])) as usize;
            let offset = 12usize
                .checked_add(header_len)
                .ok_or_else(|| "invalid CRX header length".to_string())?;
            if offset > bytes.len() {
                return Err("truncated CRX header".to_string());
            }
            Ok(offset)
        }
        2 => {
            if bytes.len() < 16 {
                return Err("truncated CRX2 header".to_string());
            }
            let public_key_len =
                u32::from_le_bytes(bytes[8..12].try_into().unwrap_or([0; 4])) as usize;
            let signature_len =
                u32::from_le_bytes(bytes[12..16].try_into().unwrap_or([0; 4])) as usize;
            let offset = 16usize
                .checked_add(public_key_len)
                .and_then(|value| value.checked_add(signature_len))
                .ok_or_else(|| "invalid CRX2 lengths".to_string())?;
            if offset > bytes.len() {
                return Err("truncated CRX2 package".to_string());
            }
            Ok(offset)
        }
        _ => find_zip_start(bytes).ok_or_else(|| "unknown CRX version".to_string()),
    }
}

fn find_zip_start(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"PK\x03\x04")
}

fn extract_zip(zip_bytes: &[u8], destination: &Path) -> Result<(), String> {
    let cursor = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|error| format!("could not read extension archive: {error}"))?;
    if archive.len() > MAX_UNPACKED_FILES {
        return Err("extension archive has too many files".to_string());
    }

    let mut total_unpacked = 0u64;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|error| format!("could not read archive entry: {error}"))?;
        let Some(relative) = file.enclosed_name() else {
            continue;
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        let output = destination.join(relative);
        if file.is_dir() {
            fs::create_dir_all(&output)
                .map_err(|error| format!("could not create extension folder: {error}"))?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("could not create extension folder: {error}"))?;
        }
        if file.size() > MAX_FILE_BYTES {
            return Err("extension archive contains an oversized file".to_string());
        }
        total_unpacked = total_unpacked
            .checked_add(file.size())
            .ok_or_else(|| "extension archive is too large".to_string())?;
        if total_unpacked > MAX_UNPACKED_BYTES {
            return Err("extension archive is too large".to_string());
        }
        let mut input = file;
        let mut output_file = fs::File::create(&output)
            .map_err(|error| format!("could not write extension file: {error}"))?;
        io::copy(&mut input, &mut output_file)
            .map_err(|error| format!("could not extract extension file: {error}"))?;
        output_file
            .flush()
            .map_err(|error| format!("could not finish extension file: {error}"))?;
    }
    Ok(())
}

fn manifest_info(path: &Path) -> (Option<String>, String, String) {
    let Ok(text) = fs::read_to_string(path) else {
        return (None, String::new(), String::new());
    };
    let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
        return (None, String::new(), String::new());
    };
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let description = manifest
        .get("description")
        .or_else(|| manifest.get("short_name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let version = manifest
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    (name, description, version)
}
