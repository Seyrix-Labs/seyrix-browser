//! Pure navigation state shared by the UI and the engine bridge.
//!
//! This module deliberately has no `wry` or `egui` types. Everything here can
//! be unit-tested without opening a window or loading a web engine.

use crate::net::UrlError;
use crate::pages;

/// A linear navigation history with a cursor.
///
/// Pushing after going back discards the forward entries, exactly like a
/// browser. `replace_current` is used for redirects, reloads, and initial
/// loads so a final URL replaces the requested URL instead of duplicating it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    entries: Vec<String>,
    index: usize,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn current(&self) -> Option<&str> {
        self.entries.get(self.index).map(String::as_str)
    }

    pub fn can_go_back(&self) -> bool {
        !self.entries.is_empty() && self.index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        !self.entries.is_empty() && self.index + 1 < self.entries.len()
    }

    /// Add a new entry after the cursor, dropping any forward entries.
    pub fn push(&mut self, url: impl Into<String>) {
        if self.entries.is_empty() {
            self.entries.push(url.into());
            self.index = 0;
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(url.into());
        self.index = self.entries.len() - 1;
    }

    /// Replace the URL at the cursor (redirects, reloads, initial load).
    /// Pushes when the history is empty.
    pub fn replace_current(&mut self, url: impl Into<String>) {
        if self.entries.is_empty() {
            self.push(url);
        } else {
            self.entries[self.index] = url.into();
        }
    }

    /// Move the cursor back. Returns the entry to load.
    pub fn go_back(&mut self) -> Option<&str> {
        if !self.can_go_back() {
            return None;
        }
        self.index -= 1;
        self.current()
    }

    /// Move the cursor forward. Returns the entry to load.
    pub fn go_forward(&mut self) -> Option<&str> {
        if !self.can_go_forward() {
            return None;
        }
        self.index += 1;
        self.current()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.index = 0;
    }
}

/// A user-facing failure page (invalid URL, timeout, engine failure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageError {
    pub title: String,
    pub message: String,
    pub detail: String,
    /// What the user typed or the URL that was being loaded.
    pub attempted: String,
}

impl PageError {
    pub fn from_input(input: &str, error: &UrlError) -> Self {
        let detail = match error {
            UrlError::Empty => "Type a domain such as example.com, or a full URL.",
            UrlError::UnsupportedScheme(_) => {
                "This browser supports http://, https://, file:// and about:blank."
            }
            UrlError::InvalidUrl(_) => "Check the spelling, or try a domain such as example.com.",
            UrlError::MissingHost => "A URL needs a host, for example https://example.com.",
        };

        Self {
            title: "Can’t open this page".to_string(),
            message: error.to_string(),
            detail: detail.to_string(),
            attempted: input.trim().to_string(),
        }
    }

    pub fn timeout(url: &str, seconds: u64) -> Self {
        Self {
            title: "Page took too long".to_string(),
            message: format!("The page did not finish loading within {seconds} seconds."),
            detail: "Check your connection and try again, or open the start page.".to_string(),
            attempted: url.to_string(),
        }
    }

    pub fn engine_failure(url: &str, detail: impl Into<String>) -> Self {
        Self {
            title: "Page could not be loaded".to_string(),
            message: "The embedded web engine rejected this navigation.".to_string(),
            detail: detail.into(),
            attempted: url.to_string(),
        }
    }
}

/// Everything the chrome knows about one tab.
#[derive(Debug, Clone)]
pub struct TabState {
    pub id: u64,
    pub history: History,
    pub title: String,
    pub address_input: String,
    pub loading: bool,
    /// The navigation that started is already reflected in `history`; when it
    /// finishes, replace that entry with the final (post-redirect) URL.
    pub expect_replace: bool,
    pub error: Option<PageError>,
}

impl TabState {
    /// A fresh tab showing the built-in start page.
    pub fn new(id: u64) -> Self {
        Self::at(id, pages::START_PAGE_URL)
    }

    /// A tab whose only history entry is `url`.
    pub fn at(id: u64, url: impl Into<String>) -> Self {
        let url = url.into();
        let mut history = History::new();
        history.push(url.clone());
        Self {
            id,
            history,
            title: "New Tab".to_string(),
            address_input: url,
            loading: true,
            expect_replace: true,
            error: None,
        }
    }

    /// Start a navigation that adds a history entry (address bar, link, new
    /// window). The entry may be replaced by a redirect when loading finishes.
    pub fn begin_push(&mut self, url: impl Into<String>) {
        let url = url.into();
        self.history.push(url.clone());
        self.address_input = url;
        self.loading = true;
        self.expect_replace = true;
        self.error = None;
    }

    /// Start a navigation to an entry already selected in history
    /// (back/forward/reload).
    pub fn begin_existing(&mut self, url: impl Into<String>) {
        let url = url.into();
        if self.history.is_empty() {
            self.history.push(url.clone());
        }
        self.address_input = url;
        self.loading = true;
        self.expect_replace = true;
        self.error = None;
    }

    /// Show a failure without navigating the engine.
    pub fn show_error(&mut self, input: &str, error: &UrlError) {
        self.loading = false;
        self.expect_replace = false;
        self.title = "Problem loading page".to_string();
        self.error = Some(PageError::from_input(input, error));
    }

    pub fn show_timeout(&mut self, seconds: u64) {
        self.loading = false;
        self.expect_replace = false;
        let attempted = self
            .history
            .current()
            .unwrap_or(self.address_input.as_str())
            .to_string();
        self.title = "Problem loading page".to_string();
        self.error = Some(PageError::timeout(&attempted, seconds));
    }

    /// Process the engine's finished event.
    ///
    /// - app-initiated navigation (`expect_replace`): final URL replaces the
    ///   requested entry, so redirects never create duplicate history;
    /// - link/`window.open` navigation: pushes a new entry;
    /// - while an error page is shown, stale engine events are ignored.
    pub fn commit_load(&mut self, final_url: &str, update_address: bool) {
        if self.error.is_some() {
            self.loading = false;
            return;
        }

        if self.expect_replace {
            self.history.replace_current(final_url);
        } else if self.history.current() != Some(final_url) {
            self.history.push(final_url);
        }

        self.expect_replace = false;
        self.loading = false;
        if update_address {
            self.address_input = final_url.to_string();
        }
    }

    pub fn current_url(&self) -> Option<&str> {
        self.history.current()
    }

    pub fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    pub fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history_with(urls: &[&str]) -> History {
        let mut history = History::new();
        for url in urls {
            history.push(*url);
        }
        history
    }

    #[test]
    fn new_history_is_empty() {
        let mut history = History::new();
        assert!(history.is_empty());
        assert_eq!(history.current(), None);
        assert!(!history.can_go_back());
        assert!(!history.can_go_forward());
        assert_eq!(history.go_back(), None);
        assert_eq!(history.go_forward(), None);
    }

    #[test]
    fn push_moves_cursor_to_new_entry() {
        let history = history_with(&["a", "b", "c"]);
        assert_eq!(history.entries(), &["a", "b", "c"]);
        assert_eq!(history.index(), 2);
        assert_eq!(history.current(), Some("c"));
    }

    #[test]
    fn back_and_forward_traverse_entries() {
        let mut history = history_with(&["a", "b", "c"]);
        assert!(history.can_go_back());
        assert_eq!(history.go_back(), Some("b"));
        assert_eq!(history.go_back(), Some("a"));
        assert!(!history.can_go_back());
        assert_eq!(history.go_back(), None);
        assert!(history.can_go_forward());
        assert_eq!(history.go_forward(), Some("b"));
        assert_eq!(history.go_forward(), Some("c"));
        assert_eq!(history.go_forward(), None);
    }

    #[test]
    fn pushing_after_back_discards_forward_entries() {
        let mut history = history_with(&["a", "b", "c"]);
        assert_eq!(history.go_back(), Some("b"));
        history.push("d");
        assert_eq!(history.entries(), &["a", "b", "d"]);
        assert_eq!(history.current(), Some("d"));
        assert!(!history.can_go_forward());
    }

    #[test]
    fn replace_current_does_not_add_entry() {
        let mut history = history_with(&["a", "b"]);
        history.replace_current("b-final");
        assert_eq!(history.entries(), &["a", "b-final"]);
        assert_eq!(history.current(), Some("b-final"));
    }

    #[test]
    fn replace_on_empty_history_pushes() {
        let mut history = History::new();
        history.replace_current("a");
        assert_eq!(history.entries(), &["a"]);
        assert_eq!(history.current(), Some("a"));
    }

    #[test]
    fn redirect_replaces_requested_entry_in_state() {
        let mut tab = TabState::new(1);
        let before = tab.history.len();
        tab.begin_push("https://example.com/");
        tab.commit_load("https://www.example.com/", true);
        assert_eq!(tab.history.len(), before + 1);
        assert_eq!(tab.history.current(), Some("https://www.example.com/"));
        assert_eq!(tab.address_input, "https://www.example.com/");
        assert!(tab.expect_replace == false);
    }

    #[test]
    fn initial_load_replaces_start_page_entry() {
        let mut tab = TabState::new(1);
        assert_eq!(tab.history.current(), Some(pages::START_PAGE_URL));
        let before = tab.history.len();
        tab.commit_load("https://example.com/", true);
        assert_eq!(tab.history.len(), before);
        assert_eq!(tab.history.current(), Some("https://example.com/"));
        assert!(!tab.loading);
    }

    #[test]
    fn link_navigation_pushes_a_new_entry() {
        let mut tab = TabState::new(1);
        tab.commit_load("https://example.com/", true);
        tab.expect_replace = false; // a link click starts inside the engine
        tab.loading = true;
        tab.commit_load("https://example.com/about", true);
        assert_eq!(
            tab.history.entries(),
            &["https://example.com/", "https://example.com/about"]
        );
        assert_eq!(tab.history.index(), 1);
    }

    #[test]
    fn error_preserves_history_and_ignores_stale_loads() {
        let mut tab = TabState::new(1);
        tab.commit_load("https://example.com/", true);
        let entries_before = tab.history.entries().to_vec();
        tab.show_error(
            "javascript:alert(1)",
            &UrlError::UnsupportedScheme("javascript".into()),
        );
        assert!(tab.error.is_some());
        assert!(!tab.loading);
        tab.commit_load("about:blank", true);
        assert_eq!(tab.history.entries(), entries_before);
        assert!(tab.error.is_some());
    }

    #[test]
    fn timeout_sets_error_and_stops_loading() {
        let mut tab = TabState::new(1);
        tab.begin_push("https://slow.example/");
        tab.show_timeout(30);
        assert!(!tab.loading);
        let error = tab.error.as_ref().expect("timeout error");
        assert_eq!(error.attempted, "https://slow.example/");
        assert!(error.message.contains("30 seconds"));
    }

    #[test]
    fn retrying_after_timeout_reuses_the_history_entry() {
        let mut tab = TabState::new(1);
        tab.begin_push("https://slow.example/");
        let entries_before = tab.history.entries().to_vec();
        tab.show_timeout(20);
        assert!(tab.error.is_some());

        tab.begin_existing("https://slow.example/");
        assert!(tab.error.is_none());
        assert!(tab.loading);
        assert_eq!(tab.history.entries(), entries_before.as_slice());
        assert_eq!(tab.history.current(), Some("https://slow.example/"));
    }

    #[test]
    fn successful_navigation_clears_error() {
        let mut tab = TabState::new(1);
        tab.show_error("not a url", &UrlError::InvalidUrl("not a url".into()));
        assert!(tab.error.is_some());
        tab.begin_push("https://example.com/");
        assert!(tab.error.is_none());
        assert!(tab.loading);
    }

    #[test]
    fn tabs_keep_independent_histories_and_errors() {
        let mut first = TabState::new(1);
        let mut second = TabState::new(2);

        first.begin_push("https://one.example/");
        first.commit_load("https://one.example/", true);
        second.begin_push("https://two.example/");
        second.show_timeout(20);

        assert_eq!(first.current_url(), Some("https://one.example/"));
        assert!(first.error.is_none());
        assert_eq!(second.current_url(), Some("https://two.example/"));
        assert!(second.error.is_some());

        // Recovering the second tab leaves the first untouched.
        second.begin_existing("https://two.example/");
        assert!(second.error.is_none());
        assert_eq!(first.current_url(), Some("https://one.example/"));
        assert_eq!(
            first.history.entries(),
            &[pages::START_PAGE_URL, "https://one.example/"]
        );
    }
}
