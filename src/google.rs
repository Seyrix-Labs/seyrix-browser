//! Google account sign-in via OAuth 2.0 loopback flow.
//!
//! The user creates an OAuth "Desktop app" client in Google Cloud Console;
//! we open the system browser to Google's consent page, catch the redirect
//! on `http://127.0.0.1:<port>/`, exchange the code for tokens, fetch the
//! userinfo (email/name/picture), and download the picture locally so the
//! avatar works offline.
//!
//! Everything here is blocking — callers run it on a worker thread.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::Value;

const AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const USERINFO_ENDPOINT: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const SCOPES: &str = "openid email profile";
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
const SIGN_IN_DEADLINE: Duration = Duration::from_secs(300);

#[derive(Clone, Default)]
pub struct GoogleConfig {
    pub client_id: String,
    pub client_secret: String,
    pub refresh_token: String,
}

impl GoogleConfig {
    pub fn configured(&self) -> bool {
        !self.client_id.trim().is_empty()
    }
}

#[derive(Clone)]
pub struct GoogleIdentity {
    pub email: String,
    pub name: String,
    pub picture_url: String,
}

/// Persisted Google OAuth state, stored as `google.json` next to
/// `profiles.txt`.
#[derive(Clone, Default)]
pub struct GoogleStore {
    pub config: GoogleConfig,
    path: Option<PathBuf>,
}

impl GoogleStore {
    pub fn load() -> Self {
        let path = store_path();
        let mut store = Self {
            config: GoogleConfig::default(),
            path,
        };
        if let Some(path) = &store.path {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(value) = serde_json::from_str::<Value>(&text) {
                    store.config.client_id = value["client_id"].as_str().unwrap_or("").to_string();
                    store.config.client_secret =
                        value["client_secret"].as_str().unwrap_or("").to_string();
                    store.config.refresh_token =
                        value["refresh_token"].as_str().unwrap_or("").to_string();
                }
            }
        }
        store
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::json!({
            "client_id": self.config.client_id,
            "client_secret": self.config.client_secret,
            "refresh_token": self.config.refresh_token,
        });
        std::fs::write(path, serde_json::to_string_pretty(&json)?)
    }
}

fn store_path() -> Option<PathBuf> {
    crate::profiles::store_path().map(|path| path.with_file_name("google.json"))
}

fn photos_dir() -> Option<PathBuf> {
    crate::profiles::store_path().and_then(|path| path.parent().map(|dir| dir.join("photos")))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .build()
        .new_agent()
}

fn open_browser(url: &str) -> Result<(), String> {
    // NOTE: do not use `cmd /C start` here — Rust only quotes args containing
    // whitespace, so cmd.exe splits the auth URL at every '&' and Google
    // receives a query with just client_id ("missing response_type").
    // rundll32's FileProtocolHandler goes through ShellExecute directly.
    #[cfg(windows)]
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .status();
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(url).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = std::process::Command::new("xdg-open").arg(url).status();
    status
        .map(|_| ())
        .map_err(|error| format!("could not open browser: {error}"))
}

fn build_auth_url(config: &GoogleConfig, redirect_uri: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", config.client_id.trim())
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .finish();
    format!("{AUTH_ENDPOINT}?{query}")
}

/// Wait for the OAuth redirect on the loopback listener and return the
/// authorization code (or the `error` description).
fn wait_for_code(listener: &TcpListener) -> Result<String, String> {
    let deadline = Instant::now() + SIGN_IN_DEADLINE;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = Vec::with_capacity(4096);
                let mut chunk = [0u8; 2048];
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 8192 {
                                break;
                            }
                        }
                    }
                }
                let request = String::from_utf8_lossy(&buf);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("");
                let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
                let mut code = None;
                let mut error = None;
                for pair in query.split('&') {
                    let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                    match key {
                        "code" => code = Some(percent_decode(value)),
                        "error" => error = Some(percent_decode(value)),
                        _ => {}
                    }
                }
                let body = if code.is_some() {
                    "<!doctype html><meta charset=utf-8><title>Seyrix</title><body style=\"font-family:system-ui;background:#1c1c1e;color:#f5f5f7;display:grid;place-items:center;height:100vh;margin:0\"><div style=text-align:center><h2>Signed in</h2><p>You can close this tab and return to Seyrix Browser.</p></div>"
                } else {
                    "<!doctype html><meta charset=utf-8><title>Seyrix</title><body style=\"font-family:system-ui;background:#1c1c1e;color:#f5f5f7;display:grid;place-items:center;height:100vh;margin:0\"><div style=text-align:center><h2>Sign-in failed</h2><p>Return to Seyrix Browser for details.</p></div>"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
                if let Some(code) = code {
                    return Ok(code);
                }
                return Err(error.unwrap_or_else(|| "no authorization code returned".to_string()));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err("timed out waiting for Google sign-in".to_string());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(format!("loopback listener failed: {error}")),
        }
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[i + 1..i + 3], 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn post_token(config: &GoogleConfig, fields: &[(&str, &str)]) -> Result<Value, String> {
    let agent = agent();
    let mut pairs: Vec<(&str, &str)> = vec![
        ("client_id", config.client_id.trim()),
        ("client_secret", config.client_secret.trim()),
    ];
    pairs.extend_from_slice(fields);
    let mut response = agent
        .post(TOKEN_ENDPOINT)
        .send_form(pairs.iter().copied())
        .map_err(|error| format!("token request failed: {error}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("could not read token response: {error}"))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|_| format!("unexpected token response: {}", truncate(&text)))?;
    if let Some(error) = value["error"].as_str() {
        let description = value["error_description"].as_str().unwrap_or(error);
        return Err(format!("Google sign-in failed: {description}"));
    }
    Ok(value)
}

fn fetch_userinfo(access_token: &str) -> Result<GoogleIdentity, String> {
    let agent = agent();
    let mut response = agent
        .get(USERINFO_ENDPOINT)
        .header("Authorization", format!("Bearer {access_token}"))
        .call()
        .map_err(|error| format!("userinfo request failed: {error}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("could not read userinfo: {error}"))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|_| format!("unexpected userinfo response: {}", truncate(&text)))?;
    Ok(GoogleIdentity {
        email: value["email"].as_str().unwrap_or("").to_string(),
        name: value["name"].as_str().unwrap_or("").to_string(),
        picture_url: value["picture"].as_str().unwrap_or("").to_string(),
    })
}

fn truncate(text: &str) -> String {
    text.chars().take(200).collect()
}

/// Download the Google profile picture into the photos directory and
/// return its local path.
pub fn download_picture(picture_url: &str, email: &str) -> Option<String> {
    if picture_url.is_empty() {
        return None;
    }
    let dir = photos_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let agent = agent();
    let mut response = agent.get(picture_url).call().ok()?;
    let bytes = response.body_mut().read_to_vec().ok()?;
    if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    let stem: String = email
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .take(48)
        .collect();
    let path = dir.join(format!("google_{stem}.jpg"));
    std::fs::write(&path, &bytes).ok()?;
    Some(path.display().to_string())
}

/// Result of a completed sign-in: identity, refresh token (may be empty),
/// and the local path of the downloaded profile photo.
pub type GoogleSignInResult = (GoogleIdentity, String, Option<String>);

/// Full sign-in flow. Blocks until the user completes (or abandons)
/// consent in the browser. Returns the identity, any refresh token, and
/// the local photo path.
pub fn sign_in(config: &GoogleConfig) -> Result<GoogleSignInResult, String> {
    if !config.configured() {
        return Err("Google OAuth client ID is not configured".to_string());
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|error| format!("could not bind loopback listener: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("could not configure listener: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("could not read listener address: {error}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/");
    let auth_url = build_auth_url(config, &redirect_uri);
    open_browser(&auth_url)?;

    let code = wait_for_code(&listener)?;
    let token = post_token(
        config,
        &[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
        ],
    )?;
    let access_token = token["access_token"]
        .as_str()
        .ok_or_else(|| "token response missing access_token".to_string())?
        .to_string();
    let refresh_token = token["refresh_token"].as_str().unwrap_or("").to_string();

    let identity = fetch_userinfo(&access_token)?;
    let photo_path = download_picture(&identity.picture_url, &identity.email);
    Ok((identity, refresh_token, photo_path))
}
