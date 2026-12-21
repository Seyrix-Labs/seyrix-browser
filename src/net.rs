//! URL handling for the address bar.
//!
//! The browser intentionally accepts a small, predictable set of schemes:
//! `http`, `https`, `file`, and `about:blank`. Bare host names get `https://`
//! prepended, matching the requested behavior. Everything is validated before
//! it reaches the embedded engine.

use std::fmt;
use std::path::PathBuf;

use url::Url;

/// Supported non-web special page.
pub const ABOUT_BLANK: &str = "about:blank";

/// Why user input could not be turned into a loadable URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlError {
    /// Nothing (or only whitespace) was entered.
    Empty,
    /// A syntactically valid scheme that this browser does not support.
    UnsupportedScheme(String),
    /// The URL is malformed.
    InvalidUrl(String),
    /// The URL has no host where one is required.
    MissingHost,
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "Enter a URL to open."),
            Self::UnsupportedScheme(scheme) => write!(
                f,
                "The “{scheme}:” scheme is not supported. Use http, https, file, or about:blank."
            ),
            Self::InvalidUrl(input) => write!(f, "“{input}” is not a valid URL."),
            Self::MissingHost => write!(f, "The URL is missing a host name."),
        }
    }
}

impl std::error::Error for UrlError {}

/// Normalize user input into an absolute URL string suitable for the engine.
///
/// Rules:
/// - trim surrounding whitespace;
/// - accept `about:blank` (case-insensitive);
/// - accept `http://`, `https://` and `file://` URLs;
/// - convert Windows drive paths such as `C:\docs\index.html` to file URLs;
/// - prepend `https://` when no scheme is present (`example.com` becomes
///   `https://example.com/`);
/// - reject unsupported schemes (`javascript:`, `mailto:`, `ftp:`, ...),
///   empty input, and URLs without a host.
pub fn normalize_url(input: &str) -> Result<String, UrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(UrlError::Empty);
    }

    if trimmed.eq_ignore_ascii_case(ABOUT_BLANK) {
        return Ok(ABOUT_BLANK.to_string());
    }

    if let Some(path) = windows_drive_path(trimmed) {
        return file_url_from_path(path);
    }

    if let Some(scheme) = detected_scheme(trimmed) {
        let lowered = scheme.to_ascii_lowercase();
        match lowered.as_str() {
            "http" | "https" | "file" => {
                let parsed = parse(trimmed, trimmed)?;
                return validate_parsed(parsed, trimmed);
            }
            "about" => {
                return Err(UrlError::UnsupportedScheme(lowered));
            }
            _ => return Err(UrlError::UnsupportedScheme(lowered)),
        }
    }

    // No scheme: default to HTTPS. This also covers `host:port` forms because
    // `detected_scheme` only treats known schemes or `scheme://` as schemes.
    let candidate = format!("https://{trimmed}");
    let parsed = parse(&candidate, trimmed)?;
    validate_parsed(parsed, trimmed)
}

/// Build the fallback search URL used by the address bar for non-URL input.
pub fn search_url(query: &str) -> String {
    let mut url =
        Url::parse("https://www.google.com/search").expect("search endpoint must be a valid URL");
    url.query_pairs_mut().append_pair("q", query.trim());
    url.to_string()
}

/// Normalize address-bar input: real URLs keep URL rules, plain text becomes
/// a search query instead of an error page.
pub fn normalize_address(input: &str) -> Result<String, UrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(UrlError::Empty);
    }
    if looks_like_url(trimmed) {
        normalize_url(trimmed)
    } else {
        Ok(search_url(trimmed))
    }
}

fn looks_like_url(input: &str) -> bool {
    if input.eq_ignore_ascii_case(ABOUT_BLANK) || input.contains("://") {
        return true;
    }
    if windows_drive_path(input).is_some() {
        return true;
    }
    if let Some(scheme) = detected_scheme(input) {
        if KNOWN_SCHEMES
            .iter()
            .any(|known| known.eq_ignore_ascii_case(scheme))
        {
            return true;
        }
    }

    let authority = input.split(['/', '?', '#']).next().unwrap_or(input);
    let without_userinfo = authority.rsplit('@').next().unwrap_or(authority);
    let host = without_userinfo
        .split(':')
        .next()
        .unwrap_or(without_userinfo);
    let host = host.trim_matches(|c| c == '[' || c == ']');
    !host.is_empty()
        && (host.contains('.')
            || host.eq_ignore_ascii_case("localhost")
            || host.parse::<std::net::IpAddr>().is_ok()
            || without_userinfo.contains(':'))
}

fn parse(input: &str, original: &str) -> Result<Url, UrlError> {
    Url::parse(input).map_err(|err| match err {
        url::ParseError::EmptyHost => UrlError::MissingHost,
        _ => UrlError::InvalidUrl(original.to_string()),
    })
}

fn validate_parsed(parsed: Url, original: &str) -> Result<String, UrlError> {
    match parsed.scheme() {
        "http" | "https" => {
            if parsed.host_str().is_none_or(str::is_empty) {
                return Err(UrlError::MissingHost);
            }
        }
        "file" => {
            if parsed.path().is_empty() {
                return Err(UrlError::InvalidUrl(original.to_string()));
            }
        }
        other => {
            return Err(UrlError::UnsupportedScheme(other.to_string()));
        }
    }

    Ok(parsed.to_string())
}

/// Recognized schemes that should be treated as explicit even without `://`.
const KNOWN_SCHEMES: &[&str] = &[
    "http",
    "https",
    "file",
    "about",
    "data",
    "mailto",
    "javascript",
    "ftp",
    "ftps",
    "ws",
    "wss",
    "chrome",
    "edge",
    "view-source",
];

/// Return the scheme when the input either contains `://` or begins with one
/// of the known scheme names followed by `:`.
fn detected_scheme(input: &str) -> Option<&str> {
    if let Some(idx) = input.find("://") {
        let prefix = &input[..idx];
        if is_valid_scheme(prefix) {
            return Some(prefix);
        }
        return None;
    }

    let colon = input.find(':')?;
    let prefix = &input[..colon];
    if !is_valid_scheme(prefix) {
        return None;
    }
    if KNOWN_SCHEMES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(prefix))
    {
        Some(prefix)
    } else {
        None
    }
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn windows_drive_path(input: &str) -> Option<PathBuf> {
    let bytes = input.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        Some(PathBuf::from(input))
    } else {
        None
    }
}

fn file_url_from_path(path: PathBuf) -> Result<String, UrlError> {
    let url =
        Url::from_file_path(&path).map_err(|_| UrlError::InvalidUrl(path.display().to_string()))?;
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_domain_defaults_to_https() {
        assert_eq!(
            normalize_url("example.com").unwrap(),
            "https://example.com/"
        );
        assert_eq!(
            normalize_url("  example.com/path?q=rust  ").unwrap(),
            "https://example.com/path?q=rust"
        );
    }

    #[test]
    fn explicit_https_is_preserved() {
        assert_eq!(
            normalize_url("https://www.rust-lang.org").unwrap(),
            "https://www.rust-lang.org/"
        );
    }

    #[test]
    fn explicit_http_is_preserved() {
        assert_eq!(
            normalize_url("http://example.com:8080/a").unwrap(),
            "http://example.com:8080/a"
        );
    }

    #[test]
    fn host_port_without_scheme_is_not_mistaken_for_a_scheme() {
        assert_eq!(
            normalize_url("localhost:8080").unwrap(),
            "https://localhost:8080/"
        );
        assert_eq!(
            normalize_url("example.com:8443/test").unwrap(),
            "https://example.com:8443/test"
        );
    }

    #[test]
    fn about_blank_is_accepted_case_insensitively() {
        assert_eq!(normalize_url("about:blank").unwrap(), "about:blank");
        assert_eq!(normalize_url("ABOUT:BLANK").unwrap(), "about:blank");
    }

    #[test]
    fn other_about_pages_are_rejected() {
        assert_eq!(
            normalize_url("about:config"),
            Err(UrlError::UnsupportedScheme("about".into()))
        );
    }

    #[test]
    fn unsupported_schemes_are_rejected() {
        assert_eq!(
            normalize_url("javascript:alert(1)"),
            Err(UrlError::UnsupportedScheme("javascript".into()))
        );
        assert_eq!(
            normalize_url("mailto:someone@example.com"),
            Err(UrlError::UnsupportedScheme("mailto".into()))
        );
        assert_eq!(
            normalize_url("ftp://example.com/file"),
            Err(UrlError::UnsupportedScheme("ftp".into()))
        );
        assert_eq!(
            normalize_url("data:text/html,hello"),
            Err(UrlError::UnsupportedScheme("data".into()))
        );
    }

    #[test]
    fn empty_input_is_rejected() {
        assert_eq!(normalize_url(""), Err(UrlError::Empty));
        assert_eq!(normalize_url("   \t\n "), Err(UrlError::Empty));
    }

    #[test]
    fn missing_host_is_rejected() {
        assert_eq!(normalize_url("http://"), Err(UrlError::MissingHost));
        assert_eq!(normalize_url("https://"), Err(UrlError::MissingHost));
    }

    #[test]
    fn malformed_input_is_rejected() {
        assert!(matches!(
            normalize_url("https://exa mple.com"),
            Err(UrlError::InvalidUrl(_))
        ));
        assert!(matches!(
            normalize_url("example.com:not_a_port"),
            Err(UrlError::InvalidUrl(_))
        ));
    }

    #[test]
    fn file_urls_are_supported() {
        let url = normalize_url("file:///C:/temp/page.html").unwrap();
        assert!(url.starts_with("file:///C:/temp/page.html"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_drive_paths_become_file_urls() {
        assert_eq!(
            normalize_url(r"C:\temp\page.html").unwrap(),
            "file:///C:/temp/page.html"
        );
        assert_eq!(
            normalize_url(r"C:\temp\hello world.html").unwrap(),
            "file:///C:/temp/hello%20world.html"
        );
    }

    #[test]
    fn query_and_fragment_are_preserved() {
        assert_eq!(
            normalize_url("https://example.com/search?q=hello%20world#section").unwrap(),
            "https://example.com/search?q=hello%20world#section"
        );
    }

    #[test]
    fn path_spaces_are_percent_encoded() {
        assert_eq!(
            normalize_url("example.com/path with spaces").unwrap(),
            "https://example.com/path%20with%20spaces"
        );
    }
}
