//! Application state machine: tabs, engine events, focus, viewport geometry.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use wry::WebView;

use crate::ask;
use crate::bookmarks::{self, Bookmark};
use crate::engine::{self, EngineEvent, EventQueue};
use crate::extensions;
use crate::google;
use crate::history;
use crate::install;
use crate::net;
use crate::pages;
use crate::profiles::ProfileStore;
use crate::settings::{self, Settings};
use crate::shortcuts::{self, Shortcut};
use crate::state::{PageError, TabState};
use crate::ui::{self, UiAction, UiStatus};

/// Default deadline for a load before the timeout error page is shown.
/// Heavy sites such as chess.com can take tens of seconds to finish loading
/// all of their resources, so the deadline is generous.
const LOAD_TIMEOUT: Duration = Duration::from_secs(90);

struct TabView {
    state: TabState,
    webview: Option<WebView>,
    /// Deadline for the in-flight load, armed by `LoadStarted`.
    load_deadline: Option<Instant>,
    /// URL the app asked the engine to load, until its `LoadFinished` arrives.
    /// Used to recognize stale events from a canceled navigation.
    pending_url: Option<String>,
    /// Whether a `LoadStarted` arrived for the current `pending_url`; a finish
    /// before that belongs to an older, canceled navigation.
    pending_started: bool,
    /// The user stopped this navigation; late load events must not commit.
    cancel_pending: bool,
    /// URL of a navigation the app replaced while it was still loading.
    abandoned_url: Option<String>,
    /// In-flight Ask Seyrix request for this tab, if any.
    ask: Option<PendingAsk>,
}

/// An Ask Seyrix request running on a worker thread. `text` accumulates
/// streamed deltas for live preview; `result` holds the final outcome once
/// `AskEvent::Done` arrives, and is injected into the tab's webview.
struct PendingAsk {
    rx: std::sync::mpsc::Receiver<ask::AskEvent>,
    text: String,
    result: Option<ask::AskResult>,
}

/// Small pop-out animation played when the window opens or returns from the
/// background: it grows from 90% to full size around its center.
struct PopAnimation {
    start: Instant,
    target_min: egui::Pos2,
    target_size: egui::Vec2,
}

/// A Chrome Web Store extension download/unpack running on a worker thread.
struct ExtensionJob {
    id: String,
    rx: std::sync::mpsc::Receiver<Result<PathBuf, String>>,
}

fn bookmark_path_for(profiles: &ProfileStore) -> Option<PathBuf> {
    if profiles.is_guest() {
        return None;
    }
    let profile = profiles.active_profile();
    let base = bookmarks::store_path()?;
    if profile.id == 1 {
        Some(base)
    } else {
        Some(base.with_file_name(format!("bookmarks-{}.txt", profile.id)))
    }
}

fn history_path_for(profiles: &ProfileStore) -> Option<PathBuf> {
    if profiles.is_guest() {
        return None;
    }
    let profile = profiles.active_profile();
    let base = history::store_path()?;
    if profile.id == 1 {
        Some(base)
    } else {
        Some(base.with_file_name(format!("history-{}.txt", profile.id)))
    }
}

fn shortcuts_path_for(profiles: &ProfileStore) -> Option<PathBuf> {
    if profiles.is_guest() {
        return None;
    }
    let profile = profiles.active_profile();
    let base = shortcuts::store_path()?;
    if profile.id == 1 {
        Some(base)
    } else {
        Some(base.with_file_name(format!("shortcuts-{}.json", profile.id)))
    }
}

pub struct BrowserApp {
    tabs: Vec<TabView>,
    active: usize,
    next_tab_id: u64,
    events: EventQueue,
    engine_version: Option<String>,
    content_rect: egui::Rect,
    webview_bounds: Option<engine::Bounds>,
    webview_visible: bool,
    focus_address: bool,
    address_focused: bool,
    pending_actions: Vec<UiAction>,
    fatal_error: Option<String>,
    bookmarks: Vec<Bookmark>,
    bookmarks_path: Option<PathBuf>,
    history: Vec<history::HistoryEntry>,
    history_path: Option<PathBuf>,
    settings: Settings,
    settings_path: Option<PathBuf>,
    install_message: Option<String>,
    /// Set by another launch to wake the hidden window.
    show_flag: Option<Arc<AtomicBool>>,
    quitting: bool,
    pop_pending: bool,
    pop_animation: Option<PopAnimation>,
    profiles: ProfileStore,
    profile_ui: ui::ProfileUiState,
    browser_ui: ui::BrowserUiState,
    google_store: google::GoogleStore,
    google_rx: Option<std::sync::mpsc::Receiver<Result<google::GoogleSignInResult, String>>>,
    downloads: Vec<ui::DownloadItem>,
    find: ui::FindState,
    find_revision: u64,
    last_window_title: String,
    last_url_poll: Instant,
    exit_at: Option<Instant>,
    load_timeout: Duration,
    /// Whether unpacked extensions have been installed into the shared
    /// WebView2 profile. All child webviews use the same user-data folder, so
    /// this only needs to happen once per process.
    profile_extensions_ready: bool,
    shortcuts: Vec<Shortcut>,
    shortcuts_path: Option<PathBuf>,
    extensions_path: Option<PathBuf>,
    installed_extensions: Vec<extensions::InstalledExtension>,
    extension_jobs: Vec<ExtensionJob>,
    pending_extension_installs: Vec<(String, PathBuf)>,
    extension_bootstrap_done: bool,
}

impl BrowserApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        startup: Option<String>,
        exit_after: Option<Duration>,
        load_timeout: Option<Duration>,
        debug_open_customize: bool,
        debug_open_account: bool,
    ) -> Self {
        ui::install_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        // Ask for the WebView version on a worker thread: the probe can take a
        // moment and must not delay the window.

        let profiles = ProfileStore::load();
        let bookmarks_path = bookmark_path_for(&profiles);
        let mut bookmarks = Vec::new();
        if let Some(path) = &bookmarks_path {
            match bookmarks::load(path) {
                Ok(loaded) => bookmarks = loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load bookmarks {}: {error}",
                            path.display()
                        );
                    }
                }
            }
        } else if !profiles.is_guest() {
            eprintln!("[browser] bookmark storage unavailable; bookmarks will not persist");
        }

        let settings_path = settings::store_path();
        let mut settings = Settings::default();
        if let Some(path) = &settings_path {
            match settings::load(path) {
                Ok(loaded) => settings = loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load settings {}: {error}",
                            path.display()
                        );
                    }
                }
            }
        }

        let history_path = history_path_for(&profiles);
        let mut history_entries = Vec::new();
        if let Some(path) = &history_path {
            match history::load(path) {
                Ok(loaded) => history_entries = loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load history {}: {error}",
                            path.display()
                        );
                    }
                }
            }
        }

        let shortcuts_path = shortcuts_path_for(&profiles);
        let mut shortcuts = Vec::new();
        if let Some(path) = &shortcuts_path {
            match shortcuts::load(path) {
                Ok(loaded) => shortcuts = loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load shortcuts {}: {error}",
                            path.display()
                        );
                    }
                }
            }
        } else if !profiles.is_guest() {
            eprintln!("[browser] shortcut storage unavailable; shortcuts will not persist");
        }

        let extensions_path = extensions::prepare_installed_root();
        let installed_extensions = extensions_path
            .as_ref()
            .map(|path| extensions::installed_extensions(path))
            .unwrap_or_default();

        // Every launch starts from a single fresh tab. An explicit URL (or an
        // Ask Seyrix pseudo-URL) is loaded in that tab; previous-session tabs
        // are deliberately not restored.
        let (tab_states, active_index, next_tab_id) = if let Some(raw) = startup {
            let mut tab = TabState::new(0);
            if pages::is_ask_url(raw.trim()) {
                println!("[browser] startup ask URL: {}", raw.trim());
                tab = TabState::at(0, raw.trim().to_string());
            } else {
                match net::normalize_url(&raw) {
                    Ok(url) => {
                        println!("[browser] startup URL: {url}");
                        tab = TabState::at(0, url);
                    }
                    Err(error) => {
                        eprintln!("[browser] invalid startup URL {raw:?}: {error}");
                        tab.show_error(&raw, &error);
                    }
                }
            }
            (vec![tab], 0, 1)
        } else {
            (vec![TabState::new(0)], 0, 1)
        };

        let mut app = Self {
            tabs: tab_states
                .into_iter()
                .map(|state| TabView {
                    state,
                    webview: None,
                    load_deadline: None,
                    pending_url: None,
                    pending_started: false,
                    cancel_pending: false,
                    abandoned_url: None,
                    ask: None,
                })
                .collect(),
            active: active_index,
            next_tab_id,
            events: engine::new_event_queue(),
            engine_version: None,
            content_rect: egui::Rect::NOTHING,
            webview_bounds: None,
            webview_visible: false,
            focus_address: false,
            address_focused: false,
            pending_actions: Vec::new(),
            fatal_error: None,
            bookmarks,
            bookmarks_path,
            history: history_entries,
            history_path,
            settings,
            settings_path,
            install_message: None,
            show_flag: None,
            quitting: false,
            pop_pending: true,
            pop_animation: None,
            profiles,
            profile_ui: ui::ProfileUiState::new(),
            browser_ui: ui::BrowserUiState::new(),
            google_store: google::GoogleStore::load(),
            google_rx: None,
            downloads: Vec::new(),
            find: ui::FindState::new(),
            find_revision: 0,
            last_window_title: "Seyrix Browser".to_string(),
            last_url_poll: Instant::now(),
            exit_at: exit_after.map(|after| Instant::now() + after),
            load_timeout: load_timeout.unwrap_or(LOAD_TIMEOUT),
            profile_extensions_ready: false,
            shortcuts,
            shortcuts_path,
            extensions_path,
            installed_extensions,
            extension_jobs: Vec::new(),
            pending_extension_installs: Vec::new(),
            extension_bootstrap_done: false,
        };
        if debug_open_customize {
            app.open_customize_profile();
        }
        if debug_open_account {
            app.profile_ui.account_open = true;
            app.profile_ui.google_client_id = app.google_store.config.client_id.clone();
            app.profile_ui.google_client_secret = app.google_store.config.client_secret.clone();
        }
        app
    }

    pub fn set_show_flag(&mut self, flag: Option<Arc<AtomicBool>>) {
        self.show_flag = flag;
    }

    fn start_pop_animation(&mut self, ctx: &egui::Context) {
        let rect = ctx.input(|input| {
            let viewport = input.viewport();
            viewport.outer_rect.or(viewport.inner_rect)
        });
        let maximized = ctx.input(|input| input.viewport().maximized).unwrap_or(false);
        let Some(rect) = rect else {
            return;
        };
        if maximized || rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        self.pop_animation = Some(PopAnimation {
            start: Instant::now(),
            target_min: rect.min,
            target_size: rect.size(),
        });
    }

    fn drive_pop_animation(&mut self, ctx: &egui::Context) {
        let Some(animation) = &self.pop_animation else {
            return;
        };
        let elapsed = animation.start.elapsed();
        let t = (elapsed.as_secs_f32() / 0.18).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let scale = 0.90 + 0.10 * eased;
        let size = animation.target_size * scale;
        let center = animation.target_min + animation.target_size / 2.0;
        let position = center - size / 2.0;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        if t >= 1.0 {
            self.pop_animation = None;
        }
        ctx.request_repaint();
    }

    fn tab_mut(&mut self, tab_id: u64) -> Option<&mut TabView> {
        self.tabs.iter_mut().find(|tab| tab.state.id == tab_id)
    }

    fn tab_index(&self, tab_id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.state.id == tab_id)
    }

    fn history_entries(&self) -> Vec<ui::HistoryEntry> {
        self.history
            .iter()
            .filter(|entry| !pages::is_start_page(&entry.url))
            .map(|entry| ui::HistoryEntry {
                url: entry.url.clone(),
                title: entry.title.clone(),
            })
            .collect()
    }

    fn persist_history(&mut self) {
        let Some(path) = &self.history_path else {
            return;
        };
        if let Err(error) = history::save(path, &self.history) {
            eprintln!(
                "[browser] could not save history {}: {error}",
                path.display()
            );
        }
    }

    /// HTML for a built-in data page (History, Downloads, profile pages,
    /// settings), generated from the current app state.
    fn builtin_html(&self, url: &str) -> Option<String> {
        let light = self.settings.pages_light();
        if pages::is_history_page(url) {
            let entries: Vec<(String, String)> = self
                .history_entries()
                .into_iter()
                .map(|entry| (entry.title, entry.url))
                .collect();
            Some(pages::history_page_html(&entries, light))
        } else if pages::is_downloads_page(url) {
            let downloads: Vec<(String, String, String, String)> = self
                .downloads
                .iter()
                .map(|item| {
                    (
                        item.name.clone(),
                        item.status.clone(),
                        item.url.clone(),
                        item.path.clone(),
                    )
                })
                .collect();
            Some(pages::downloads_page_html(&downloads, light))
        } else if url.eq_ignore_ascii_case(pages::PASSWORDS_PAGE_URL) {
            Some(pages::passwords_page_html(
                light,
                self.profile_ui.save_passwords,
                self.profile_ui.autofill,
                &self.profiles.active_profile().name,
            ))
        } else if url.eq_ignore_ascii_case(pages::ACCOUNT_PAGE_URL) {
            let profile = self.profiles.active_profile();
            Some(pages::account_page_html(
                light,
                &profile.name,
                &profile.badge(),
                profile.accent,
                &profile.email,
                &self.google_store.config.client_id,
                &self.google_store.config.client_secret,
            ))
        } else if url.eq_ignore_ascii_case(pages::CUSTOMIZE_PROFILE_PAGE_URL) {
            let profile = self.profiles.active_profile();
            Some(pages::customize_profile_page_html(
                light,
                &profile.name,
                &profile.badge(),
                profile.accent,
                !profile.is_guest(),
            ))
        } else if url.eq_ignore_ascii_case(pages::SYNC_PAGE_URL) {
            let profile = self.profiles.active_profile();
            Some(pages::sync_page_html(
                light,
                &profile.name,
                profile.id,
                profile.is_guest(),
                &profile.email,
            ))
        } else if url.eq_ignore_ascii_case(pages::PROFILES_PAGE_URL) {
            let active_id = if self.profiles.is_guest() {
                None
            } else {
                Some(self.profiles.active_id)
            };
            let items: Vec<(u64, String, String, usize, String, bool)> = self
                .profiles
                .profiles
                .iter()
                .map(|profile| {
                    (
                        profile.id,
                        profile.name.clone(),
                        profile.badge(),
                        profile.accent,
                        profile.email.clone(),
                        active_id == Some(profile.id),
                    )
                })
                .collect();
            Some(pages::profiles_page_html(
                light,
                &items,
                self.profiles.is_guest(),
                self.profiles.profiles.len() > 1,
            ))
        } else if url.eq_ignore_ascii_case(pages::SETTINGS_PAGE_URL) {
            Some(pages::settings_page_html(
                light,
                &self.settings.theme,
                self.settings.sync_tabs,
                self.install_message.as_deref(),
            ))
        } else if url.eq_ignore_ascii_case(pages::TABS_PAGE_URL) {
            let tabs: Vec<(u64, String, String, bool)> = self
                .tabs
                .iter()
                .filter(|tab| {
                    !tab.state
                        .current_url()
                        .is_some_and(|tab_url| tab_url.eq_ignore_ascii_case(pages::TABS_PAGE_URL))
                })
                .map(|tab| {
                    let title = tab.state.title.trim();
                    let title = if title.is_empty() || title == "New Tab" {
                        "New Tab".to_string()
                    } else {
                        title.to_string()
                    };
                    let tab_url = tab.state.current_url().unwrap_or_default();
                    (
                        tab.state.id,
                        title,
                        pages::site_dot(tab_url).to_string(),
                        tab.state.id == self.tabs[self.active].state.id,
                    )
                })
                .collect();
            Some(pages::tabs_page_html(light, &tabs))
        } else {
            None
        }
    }

    fn persist_settings(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Err(error) = settings::save(path, &self.settings) {
            eprintln!(
                "[browser] could not save settings {}: {error}",
                path.display()
            );
        }
    }

    /// Re-render the built-in page shown in the tab with `tab_id`.
    fn refresh_builtin_tab(&mut self, tab_id: u64) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        let Some(url) = self.tabs[index]
            .state
            .current_url()
            .filter(|url| pages::is_builtin_page(url))
            .map(str::to_string)
        else {
            return;
        };
        self.start_app_load(index, &url, true);
        self.load_tab(index, &url);
    }

    /// Handle a form command posted by a built-in page.
    fn handle_page_command(&mut self, tab_id: u64, command: &str) {
        // Only built-in pages may change browser settings and profile data.
        let allowed = self.tab_index(tab_id).is_some_and(|index| {
            self.tabs[index]
                .state
                .current_url()
                .is_some_and(pages::is_builtin_page)
        });
        if !allowed {
            eprintln!("[browser] ignored page command from non-builtin tab {tab_id}");
            return;
        }
        let (name, query) = command.split_once('?').unwrap_or((command, ""));
        let params: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
        let param = |key: &str| -> Option<String> {
            params
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        match name.trim() {
            "settings" => {
                let theme = param("theme").unwrap_or_else(|| "dark".to_string());
                self.settings.theme = if theme == "light" {
                    "light".to_string()
                } else {
                    "dark".to_string()
                };
                self.settings.sync_tabs = param("sync").as_deref() != Some("0");
                self.persist_settings();
                self.refresh_builtin_tab(tab_id);
            }
            "passwords" => {
                self.profile_ui.save_passwords = param("save").as_deref() != Some("0");
                self.profile_ui.autofill = param("autofill").as_deref() != Some("0");
                self.refresh_builtin_tab(tab_id);
            }
            "profile" => {
                let profile = self.profiles.active_profile();
                if !profile.is_guest() {
                    let name = param("name").unwrap_or_default();
                    let avatar = param("avatar").unwrap_or_default();
                    let accent = param("accent")
                        .and_then(|value| value.parse::<usize>().ok())
                        .unwrap_or(profile.accent);
                    if self
                        .profiles
                        .update_profile(profile.id, &name, &avatar, accent, &profile.photo)
                    {
                        self.persist_profiles();
                        self.refresh_profile_buttons();
                    }
                }
                self.refresh_builtin_tab(tab_id);
            }
            "google" => {
                let client_id = param("client_id");
                let client_secret = param("client_secret");
                if client_id.is_some() || client_secret.is_some() {
                    if let Some(client_id) = client_id {
                        self.google_store.config.client_id = client_id;
                    }
                    if let Some(client_secret) = client_secret {
                        self.google_store.config.client_secret = client_secret;
                    }
                    if let Err(error) = self.google_store.save() {
                        eprintln!("[browser] could not save Google settings: {error}");
                    }
                }
                if param("signin").as_deref() == Some("1") {
                    self.start_google_sign_in(None);
                }
                self.refresh_builtin_tab(tab_id);
            }
            "install" => {
                self.install_message = Some(match install::install() {
                    Ok(message) => message,
                    Err(error) => format!("Install failed: {error}"),
                });
                self.refresh_builtin_tab(tab_id);
            }
            "tabs" => {
                if let Some(id) = param("select") {
                    if let Ok(id) = id.parse::<u64>() {
                        self.select_tab(id);
                        return;
                    }
                } else if let Some(id) = param("close") {
                    if let Ok(id) = id.parse::<u64>() {
                        self.close_tab(id);
                    }
                }
                self.refresh_builtin_tab(tab_id);
            }
            "profiles" => {
                if let Some(id) = param("select") {
                    if let Ok(id) = id.parse::<u64>() {
                        self.select_profile(id);
                    }
                } else if let Some(name) = param("add") {
                    self.add_profile(Some(name));
                } else if let Some(id) = param("remove") {
                    if let Ok(id) = id.parse::<u64>() {
                        self.remove_profile(id);
                    }
                } else if param("guest").is_some() {
                    self.open_guest_profile();
                } else if param("signout").is_some() {
                    self.sign_out_profile();
                }
                self.refresh_builtin_tab(tab_id);
            }
            other => {
                eprintln!("[browser] unknown page command: {other}");
            }
        }
    }

    /// Save a visited page in the persistent history list.
    fn record_history_visit(&mut self, url: &str, title: &str) {
        let url = url.trim();
        if url.is_empty()
            || pages::is_start_page(url)
            || pages::is_ask_url(url)
            || pages::is_builtin_page(url)
        {
            return;
        }
        let previous = self.history.first().map(|entry| entry.url.clone());
        history::record(&mut self.history, title, url);
        if self.history.first().map(|entry| entry.url.clone()) != previous {
            self.persist_history();
        }
    }

    fn allocate_view(&mut self, url: Option<String>) -> TabView {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let state = match url {
            Some(url) => TabState::at(id, url),
            None => TabState::new(id),
        };
        TabView {
            state,
            webview: None,
            load_deadline: None,
            pending_url: None,
            pending_started: false,
            cancel_pending: false,
            abandoned_url: None,
            ask: None,
        }
    }

    /// Hide the active tab's viewport without destroying it, so a hidden tab
    /// keeps its page alive and can be shown again instantly.
    fn hide_active_viewport(&mut self) {
        if let Some(webview) = self.tabs[self.active].webview.as_ref() {
            if let Err(error) = webview.set_visible(false) {
                eprintln!("[browser] could not hide viewport: {error}");
            }
        }
        self.webview_bounds = None;
        self.webview_visible = false;
    }

    fn open_new_tab(&mut self, url: Option<String>) {
        self.close_find();
        self.hide_active_viewport();
        // An empty tab lands on the start page, so put the caret in the
        // address bar. A tab opened with a URL (target=_blank, window.open)
        // should show that page instead of focusing the chrome.
        let focus_address = url.is_none();
        let view = self.allocate_view(url);
        println!("[browser] opened tab {}", view.state.id);
        self.tabs.push(view);
        self.active = self.tabs.len() - 1;
        self.focus_address = focus_address;
    }

    fn close_tab(&mut self, tab_id: u64) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        if index == self.active {
            self.close_find();
        }

        if let Some(webview) = self.tabs[index].webview.take() {
            // Dropping the WebView tears down its child HWND; hide it first to
            // avoid a one-frame flash of the closing page.
            let _ = webview.set_visible(false);
            drop(webview);
        }
        println!("[browser] closed tab {tab_id}");
        self.tabs.remove(index);

        if self.tabs.is_empty() {
            // Closing the last tab leaves a fresh start page, like a browser
            // window that refuses to sit empty.
            let view = self.allocate_view(None);
            self.tabs.push(view);
            self.active = 0;
            self.webview_bounds = None;
            self.webview_visible = false;
            self.focus_address = true;
            return;
        }

        if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = index.min(self.tabs.len() - 1);
            self.webview_bounds = None;
            self.webview_visible = false;
        }
    }

    fn select_tab(&mut self, tab_id: u64) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        if index == self.active {
            return;
        }
        self.close_find();
        self.hide_active_viewport();
        self.active = index;
        // The All tabs page shows a live list; refresh it when opened again.
        if self.tabs[index]
            .state
            .current_url()
            .is_some_and(|url| url.eq_ignore_ascii_case(pages::TABS_PAGE_URL))
        {
            self.start_app_load(index, pages::TABS_PAGE_URL, true);
            self.load_tab(index, pages::TABS_PAGE_URL);
        }
    }

    fn persist_bookmarks(&mut self) {
        let Some(path) = &self.bookmarks_path else {
            return;
        };
        if let Err(error) = bookmarks::save(path, &self.bookmarks) {
            eprintln!(
                "[browser] could not save bookmarks {}: {error}",
                path.display()
            );
        }
    }

    fn persist_shortcuts(&mut self) {
        let Some(path) = &self.shortcuts_path else {
            return;
        };
        if let Err(error) = shortcuts::save(path, &self.shortcuts) {
            eprintln!(
                "[browser] could not save shortcuts {}: {error}",
                path.display()
            );
        }
    }

    /// Push the persisted shortcuts into every open start-page tab.
    fn refresh_shortcuts(&mut self) {
        for tab in &mut self.tabs {
            let on_start_page = tab.state.current_url().is_some_and(pages::is_start_page);
            if !on_start_page {
                continue;
            }
            if let Some(webview) = tab.webview.as_ref() {
                engine::inject_shortcuts(webview, &self.shortcuts);
            }
        }
    }

    fn persist_profiles(&mut self) {
        if let Err(error) = self.profiles.save() {
            eprintln!("[browser] could not save profiles: {error}");
        }
    }

    /// Push the active profile's badge/photo into the avatar button of every
    /// open start-page tab. The button's click handler is static HTML, so
    /// the identity has to be injected after each load and profile change.
    fn refresh_profile_buttons(&mut self) {
        let profile = self.profiles.active_profile();
        let badge = profile.badge();
        let photo = profile.photo.clone();
        for tab in &mut self.tabs {
            let on_start_page = tab.state.current_url().is_some_and(pages::is_start_page);
            if !on_start_page {
                continue;
            }
            if let Some(webview) = tab.webview.as_ref() {
                engine::inject_profile_button(webview, &badge, &photo);
            }
        }
    }

    fn reload_bookmarks_for_profile(&mut self) {
        if let Some(path) = self.bookmarks_path.clone() {
            if let Err(error) = bookmarks::save(&path, &self.bookmarks) {
                eprintln!(
                    "[browser] could not save bookmarks {}: {error}",
                    path.display()
                );
            }
        }

        self.bookmarks_path = bookmark_path_for(&self.profiles);
        self.bookmarks = match &self.bookmarks_path {
            Some(path) => match bookmarks::load(path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load bookmarks {}: {error}",
                            path.display()
                        );
                    }
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
    }

    fn reload_shortcuts_for_profile(&mut self) {
        if let Some(path) = self.shortcuts_path.clone() {
            if let Err(error) = shortcuts::save(&path, &self.shortcuts) {
                eprintln!(
                    "[browser] could not save shortcuts {}: {error}",
                    path.display()
                );
            }
        }

        self.shortcuts_path = shortcuts_path_for(&self.profiles);
        self.shortcuts = match &self.shortcuts_path {
            Some(path) => match shortcuts::load(path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load shortcuts {}: {error}",
                            path.display()
                        );
                    }
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        self.refresh_shortcuts();
    }

    fn profile_switched(&mut self, notice: String) {
        self.persist_profiles();
        self.reload_bookmarks_for_profile();
        self.reload_history_for_profile();
        self.reload_shortcuts_for_profile();
        self.refresh_profile_buttons();
        self.profile_ui.notice = Some(notice);
    }

    fn select_profile(&mut self, id: u64) {
        if self.profiles.select(id) {
            let name = self.profiles.active_profile().name;
            self.profile_switched(format!("Switched to {name}"));
        }
    }

    fn open_guest_profile(&mut self) {
        self.profiles.open_guest();
        self.profile_switched("Guest profile active".to_string());
    }

    fn sign_out_profile(&mut self) {
        self.profiles.sign_out();
        self.profile_switched("Signed out of Seyrix".to_string());
    }

    fn add_profile(&mut self, name: Option<String>) {
        let id = self.profiles.add_profile(name.as_deref().unwrap_or(""));
        if self.profiles.select(id) {
            let name = self.profiles.active_profile().name;
            self.profile_switched(format!("Added profile {name}"));
        }
    }

    fn remove_profile(&mut self, id: u64) {
        if self.profiles.remove_profile(id) {
            self.profile_switched("Profile removed".to_string());
        }
    }

    fn open_customize_profile(&mut self) {
        let profile = self.profiles.active_profile();
        self.profile_ui.customize_name = profile.name;
        self.profile_ui.customize_avatar = profile.avatar;
        self.profile_ui.customize_accent = profile.accent;
        self.profile_ui.customize_photo = profile.photo;
        self.profile_ui.customize_open = true;
    }

    fn start_google_sign_in(&mut self, credentials: Option<(String, String)>) {
        if let Some((client_id, client_secret)) = credentials {
            self.google_store.config.client_id = client_id;
            self.google_store.config.client_secret = client_secret;
            if let Err(error) = self.google_store.save() {
                self.profile_ui.notice = Some(format!("Could not save Google settings: {error}"));
                return;
            }
        }
        if !self.google_store.config.configured() {
            self.profile_ui.account_open = true;
            self.profile_ui.notice =
                Some("Enter a Google OAuth client ID first (Account window)".to_string());
            return;
        }
        if self.google_rx.is_some() {
            return;
        }
        let config = self.google_store.config.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.google_rx = Some(rx);
        self.profile_ui.google_busy = true;
        std::thread::spawn(move || {
            let _ = tx.send(google::sign_in(&config));
        });
    }

    fn poll_google_sign_in(&mut self) {
        let Some(rx) = &self.google_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok((identity, refresh_token, photo_path))) => {
                self.google_rx = None;
                self.profile_ui.google_busy = false;
                self.google_store.config.refresh_token = refresh_token;
                let _ = self.google_store.save();
                let profile_id = self.profiles.active_profile().id;
                let linked = self.profiles.link_google(
                    profile_id,
                    &identity.email,
                    &identity.name,
                    photo_path.as_deref().unwrap_or(""),
                );
                if linked {
                    self.persist_profiles();
                    self.refresh_profile_buttons();
                    let name = self.profiles.active_profile().name;
                    self.profile_ui.notice =
                        Some(format!("Signed in as {} ({})", name, identity.email));
                } else {
                    self.profile_ui.notice = Some(format!(
                        "Signed in as {} — switch to a local profile to link it",
                        identity.email
                    ));
                }
            }
            Ok(Err(error)) => {
                self.google_rx = None;
                self.profile_ui.google_busy = false;
                self.profile_ui.notice = Some(format!("Google sign-in failed: {error}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.google_rx = None;
                self.profile_ui.google_busy = false;
            }
        }
    }

    fn toggle_bookmark(&mut self) {
        let Some(url) = self.tabs[self.active]
            .state
            .current_url()
            .map(str::to_string)
        else {
            return;
        };
        if pages::is_start_page(&url) {
            return;
        }

        if let Some(index) = self
            .bookmarks
            .iter()
            .position(|bookmark| bookmark.url == url)
        {
            let removed = self.bookmarks.remove(index);
            println!("[browser] removed bookmark {}", removed.url);
        } else {
            let title = self.tabs[self.active].state.title.trim();
            let title = if title.is_empty() || title == "New Tab" {
                url.clone()
            } else {
                title.to_string()
            };
            let bookmark = Bookmark::new(title, url.clone());
            println!("[browser] added bookmark {}", bookmark.url);
            self.bookmarks.push(bookmark);
        }
        self.persist_bookmarks();
    }

    fn remove_bookmark(&mut self, url: &str) {
        if let Some(index) = self
            .bookmarks
            .iter()
            .position(|bookmark| bookmark.url == url)
        {
            let removed = self.bookmarks.remove(index);
            println!("[browser] removed bookmark {}", removed.url);
            self.persist_bookmarks();
        }
    }

    fn open_bookmark(&mut self, url: &str) {
        if !url.trim().is_empty() {
            self.navigate(url);
        }
    }

    fn extension_webview(&self) -> Option<&WebView> {
        self.tabs.iter().find_map(|tab| tab.webview.as_ref())
    }

    fn reload_installed_extensions(&mut self) {
        self.installed_extensions = self
            .extensions_path
            .as_ref()
            .map(|path| extensions::installed_extensions(path))
            .unwrap_or_default();
    }

    fn extension_is_installed(&self, id: &str) -> bool {
        self.installed_extensions.iter().any(|item| item.id == id)
    }

    fn extension_is_pending(&self, id: &str) -> bool {
        self.extension_jobs.iter().any(|job| job.id == id)
            || self
                .pending_extension_installs
                .iter()
                .any(|(pending_id, _)| pending_id == id)
    }

    /// Start the background Chrome Web Store download/unpack for an extension.
    fn install_extension(&mut self, id: &str) {
        if !cfg!(target_os = "windows") {
            self.browser_ui.notice =
                Some("Browser extensions are only supported on Windows.".to_string());
            return;
        }
        if self.extension_is_installed(id) || self.extension_is_pending(id) {
            return;
        }
        let Some(root) = self.extensions_path.clone() else {
            self.browser_ui.notice = Some("Extension storage is unavailable.".to_string());
            return;
        };
        let id = id.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.extension_jobs
            .push(ExtensionJob { id: id.clone(), rx });
        self.browser_ui.notice = Some(format!("Downloading {id}…"));
        std::thread::spawn(move || {
            let _ = tx.send(extensions::download_and_unpack(&id, &root));
        });
    }

    /// First webview creation bootstraps unpacked folders; after that, Seyrix
    /// installs the requested catalog entries in the background.
    fn maybe_start_extension_installs(&mut self) {
        if self.extension_bootstrap_done || self.extension_webview().is_none() {
            return;
        }
        self.extension_bootstrap_done = true;
        for entry in extensions::CATALOG {
            self.install_extension(entry.id);
        }
    }

    fn finish_extension_install(&mut self, id: String, path: PathBuf) {
        let result = self
            .extension_webview()
            .map(|webview| engine::install_browser_extension(webview, &path));
        match result {
            Some(Ok(())) => {
                self.reload_installed_extensions();
                let name = extensions::catalog_entry(&id)
                    .map(|entry| entry.name)
                    .unwrap_or(id.as_str());
                self.browser_ui.notice = Some(format!("Installed {name}."));
                println!("[browser] installed extension {id} from {}", path.display());
            }
            Some(Err(error)) => {
                let _ = std::fs::remove_dir_all(&path);
                self.browser_ui.notice = Some(format!("Could not install {id}: {error}"));
                eprintln!("[browser] extension install failed for {id}: {error}");
            }
            None => {
                self.pending_extension_installs.push((id, path));
            }
        }
    }

    fn poll_extension_jobs(&mut self) {
        if self.extension_jobs.is_empty() {
            return;
        }
        let jobs = std::mem::take(&mut self.extension_jobs);
        for job in jobs {
            match job.rx.try_recv() {
                Ok(Ok(path)) => self.finish_extension_install(job.id, path),
                Ok(Err(error)) => {
                    self.browser_ui.notice =
                        Some(format!("Could not download {}: {error}", job.id));
                    eprintln!(
                        "[browser] extension download failed for {}: {error}",
                        job.id
                    );
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => self.extension_jobs.push(job),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.browser_ui.notice = Some(format!(
                        "Extension download for {} was interrupted.",
                        job.id
                    ));
                }
            }
        }
    }

    fn poll_pending_extension_installs(&mut self) {
        if self.pending_extension_installs.is_empty() || self.extension_webview().is_none() {
            return;
        }
        let pending = std::mem::take(&mut self.pending_extension_installs);
        for (id, path) in pending {
            self.finish_extension_install(id, path);
        }
    }

    /// Ids with a download or COM install in flight, for the Extensions UI.
    fn extension_activity(&self) -> std::collections::HashSet<String> {
        self.extension_jobs
            .iter()
            .map(|job| job.id.clone())
            .chain(
                self.pending_extension_installs
                    .iter()
                    .map(|(id, _)| id.clone()),
            )
            .collect()
    }

    fn download_name(url: &str, path: &str) -> String {
        PathBuf::from(path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                url.rsplit('/')
                    .find(|part| !part.is_empty())
                    .unwrap_or(url)
                    .to_string()
            })
    }

    fn record_download_started(&mut self, _tab_id: u64, url: String, path: String) {
        let name = Self::download_name(&url, &path);
        self.downloads.push(ui::DownloadItem {
            name,
            url,
            path,
            status: "Downloading".to_string(),
        });
    }

    fn record_download_completed(
        &mut self,
        _tab_id: u64,
        url: String,
        path: Option<String>,
        success: bool,
    ) {
        let path = path.unwrap_or_default();
        let name = Self::download_name(&url, &path);
        let status = if success { "Completed" } else { "Failed" }.to_string();
        if let Some(item) = self
            .downloads
            .iter_mut()
            .rev()
            .find(|download| download.url == url && (path.is_empty() || download.path == path))
        {
            item.name = name;
            item.path = path;
            item.status = status;
        } else {
            self.downloads.push(ui::DownloadItem {
                name,
                url,
                path,
                status,
            });
        }
    }

    fn reload_history_for_profile(&mut self) {
        self.persist_history();
        self.history_path = history_path_for(&self.profiles);
        self.history = match &self.history_path {
            Some(path) => match history::load(path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!(
                            "[browser] could not load history {}: {error}",
                            path.display()
                        );
                    }
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
    }

    fn clear_history_entries(&mut self) -> usize {
        let mut removed = self.history.len();
        self.history.clear();
        self.persist_history();
        for tab in &mut self.tabs {
            removed += tab.state.history.len();
            let current = tab.state.current_url().map(str::to_string);
            tab.state.history.clear();
            if let Some(url) = current {
                tab.state.history.push(url);
            }
            tab.state.expect_replace = false;
        }
        removed
    }

    fn clear_history(&mut self) {
        let removed = self.clear_history_entries();
        self.browser_ui.notice = Some(format!(
            "Cleared {} history entr{}.",
            removed,
            if removed == 1 { "y" } else { "ies" }
        ));
    }

    fn clear_browsing_data(
        &mut self,
        history: bool,
        downloads: bool,
        bookmarks: bool,
        cookies_cache: bool,
    ) {
        let mut cleared = Vec::new();
        if history {
            let count = self.clear_history_entries();
            cleared.push(format!("history ({count} entries)"));
        }
        if downloads {
            let count = self.downloads.len();
            self.downloads.clear();
            cleared.push(format!("downloads ({count})"));
        }
        if bookmarks {
            let count = self.bookmarks.len();
            self.bookmarks.clear();
            self.persist_bookmarks();
            cleared.push(format!("bookmarks ({count})"));
        }
        if cookies_cache {
            for tab in &self.tabs {
                if let Some(webview) = tab.webview.as_ref() {
                    let _ = webview.clear_all_browsing_data();
                }
            }
            cleared.push("cookies and cache".to_string());
        }
        self.browser_ui.notice = Some(if cleared.is_empty() {
            "Nothing selected to clear.".to_string()
        } else {
            format!("Cleared {}.", cleared.join(", "))
        });
    }

    fn stop_loading(&mut self) {
        let tab = &mut self.tabs[self.active];
        if !tab.state.loading {
            return;
        }
        tab.cancel_pending = true;
        tab.state.loading = false;
        tab.state.expect_replace = false;
        tab.load_deadline = None;
        tab.pending_started = false;
        if let Some(webview) = tab.webview.as_ref() {
            let _ = webview.evaluate_script("window.stop();");
        }
        eprintln!("[browser] load stopped by user (tab {})", tab.state.id);
    }

    fn open_find(&mut self) {
        self.find.open = true;
        self.find.focus = true;
    }

    fn close_find(&mut self) {
        self.find.open = false;
        self.find.focus = false;
        self.find.query.clear();
        self.find.applied_query.clear();
        self.find.applied_case_sensitive = false;
        self.find.count = None;
        self.find.index = None;
        self.find.pending = false;
        if let Some(webview) = self.tabs[self.active].webview.as_ref() {
            engine::find_clear(webview);
        }
    }

    fn reset_find_results(&mut self) {
        self.find.applied_query.clear();
        self.find.applied_case_sensitive = false;
        self.find.count = None;
        self.find.index = None;
        self.find.pending = false;
    }

    fn sync_find(&mut self) {
        if !self.find.open {
            return;
        }
        let query = self.find.query.clone();
        let case_sensitive = self.find.case_sensitive;
        if query == self.find.applied_query && case_sensitive == self.find.applied_case_sensitive {
            return;
        }
        if self.fatal_error.is_some() || self.tabs[self.active].state.error.is_some() {
            self.find.count = None;
            self.find.index = None;
            self.find.pending = false;
            return;
        }
        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };

        self.find_revision += 1;
        let tag = self.find_revision;
        let tab_id = self.tabs[self.active].state.id;
        self.find.applied_query = query.clone();
        self.find.applied_case_sensitive = case_sensitive;
        self.find.count = None;
        self.find.index = None;
        self.find.pending = true;
        engine::find_search(
            webview,
            tab_id,
            self.events.clone(),
            tag,
            &query,
            case_sensitive,
        );
    }

    fn send_find_step(&mut self, forward: bool) {
        if !self.find.open
            || self.fatal_error.is_some()
            || self.tabs[self.active].state.error.is_some()
        {
            return;
        }
        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };
        self.find_revision += 1;
        let tag = self.find_revision;
        let tab_id = self.tabs[self.active].state.id;
        self.find.pending = true;
        engine::find_step(webview, tab_id, self.events.clone(), tag, forward);
    }

    fn enforce_load_timeouts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let timeout = self.load_timeout;
        let seconds = timeout.as_secs();
        let mut timed_out = false;

        for tab in &mut self.tabs {
            if !tab.state.loading {
                tab.load_deadline = None;
                continue;
            }
            let expired = tab
                .load_deadline
                .map(|deadline| now >= deadline)
                .unwrap_or(false);
            if !expired {
                continue;
            }

            tab.load_deadline = None;
            tab.pending_url = None;
            tab.pending_started = false;
            tab.abandoned_url = None;
            tab.state.show_timeout(seconds);
            timed_out = true;
            eprintln!(
                "[browser] load timed out (tab {}); stopping the engine",
                tab.state.id
            );
            if let Some(webview) = tab.webview.as_ref() {
                // Abort outstanding fetches. The stale load-finished event is
                // ignored because the tab now shows an error page.
                let _ = webview.evaluate_script("window.stop();");
            }
        }

        if timed_out {
            ctx.request_repaint();
        }
    }

    fn drain_engine_events(&mut self) {
        let events = {
            let mut guard = self
                .events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            std::mem::take(&mut *guard)
        };

        let active_id = self.tabs[self.active].state.id;
        for event in events {
            match event {
                EngineEvent::LoadStarted { tab_id, url } => {
                    eprintln!("[engine] load started tab={tab_id} url={url}");
                    let deadline = Instant::now() + self.load_timeout;
                    if let Some(tab) = self.tab_mut(tab_id) {
                        if tab.state.error.is_none() && !tab.cancel_pending {
                            tab.state.loading = true;
                            tab.pending_started = true;
                            tab.load_deadline = Some(deadline);
                        }
                    }
                }
                EngineEvent::LoadFinished { tab_id, url } => {
                    eprintln!("[engine] load finished tab={tab_id} url={url}");
                    let update_address = !self.address_focused;
                    let deadline = Instant::now() + self.load_timeout;
                    let mut committed = false;
                    if let Some(tab) = self.tab_mut(tab_id) {
                        tab.load_deadline = None;
                        // Events from a canceled navigation must not commit:
                        //  - the user pressed Stop;
                        //  - the finish names the navigation we abandoned;
                        //  - a canceled document reports the *previous* URL
                        //    (usually `about:blank`) instead of the real target;
                        //  - the new navigation has not even started loading yet.
                        let canceled = tab.cancel_pending;
                        let stale_abandoned = tab.abandoned_url.as_deref() == Some(url.as_str());
                        // Ask pages are load_html documents: the engine
                        // reports about:blank, which is the *expected*
                        // finish URL — not a canceled navigation.
                        let stale_blank = url.eq_ignore_ascii_case("about:blank")
                            && tab.pending_url.as_deref().is_some_and(|pending| {
                                !pages::is_start_page(pending)
                                    && !pages::is_ask_url(pending)
                                    && !pages::is_builtin_page(pending)
                            });
                        let never_started = tab.pending_url.is_some() && !tab.pending_started;
                        // For ask pages and built-in data pages the
                        // pseudo-URL is canonical: the engine only ever
                        // reports about:blank.
                        let canonical = tab
                            .pending_url
                            .as_deref()
                            .filter(|pending| {
                                pages::is_ask_url(pending) || pages::is_builtin_page(pending)
                            })
                            .map(str::to_string);
                        if tab.state.error.is_none()
                            && (canceled || stale_abandoned || stale_blank || never_started)
                        {
                            eprintln!(
                                "[engine] ignoring stale finish (tab {tab_id}, url={url}, pending {:?}, started={}, canceled={canceled})",
                                tab.pending_url, tab.pending_started
                            );
                            if stale_abandoned {
                                tab.abandoned_url = None;
                            }
                            if canceled {
                                tab.cancel_pending = false;
                            }
                            tab.load_deadline = Some(deadline);
                            continue;
                        }
                        tab.pending_url = None;
                        tab.pending_started = false;
                        tab.cancel_pending = false;
                        tab.abandoned_url = None;
                        tab.state.commit_load(
                            canonical.as_deref().unwrap_or(url.as_str()),
                            update_address,
                        );
                        committed = true;
                    }
                    if committed && tab_id == active_id {
                        self.reset_find_results();
                    }
                    if committed {
                        let visit = self.tab_index(tab_id).map(|index| {
                            let tab = &self.tabs[index];
                            let recorded_url = tab
                                .state
                                .current_url()
                                .map(str::to_string)
                                .unwrap_or_else(|| url.clone());
                            let title = tab.state.title.clone();
                            (recorded_url, title)
                        });
                        if let Some((recorded_url, title)) = visit {
                            let title = if title.trim().is_empty() || title == "New Tab" {
                                String::new()
                            } else {
                                title
                            };
                            self.record_history_visit(&recorded_url, &title);
                        }
                    }
                    // Start/ask pages are load_html documents, so their
                    // finish URL is about:blank; refresh the avatar button
                    // now that the document exists.
                    if committed && pages::is_start_page(&url) {
                        let profile = self.profiles.active_profile();
                        let badge = profile.badge();
                        let photo = profile.photo.clone();
                        let shortcuts = self.shortcuts.clone();
                        if let Some(tab) = self.tab_mut(tab_id) {
                            if let Some(webview) = tab.webview.as_ref() {
                                engine::inject_profile_button(webview, &badge, &photo);
                                engine::inject_shortcuts(webview, &shortcuts);
                            }
                        }
                    }
                    // Chrome Web Store detail pages get an "Add to Seyrix"
                    // button that installs through the same CRX pipeline.
                    if committed {
                        if let Some(extension_id) = extensions::store_extension_id(&url) {
                            if let Some(tab) = self.tab_mut(tab_id) {
                                if let Some(webview) = tab.webview.as_ref() {
                                    engine::inject_store_install_button(webview, &extension_id);
                                }
                            }
                        }
                    }
                }
                EngineEvent::TitleChanged { tab_id, title } => {
                    let mut updated = None;
                    if let Some(tab) = self.tab_mut(tab_id) {
                        if tab.state.error.is_none() {
                            let trimmed = title.trim();
                            if !trimmed.is_empty() {
                                tab.state.title = trimmed.to_string();
                                if let Some(url) = tab.state.current_url() {
                                    updated = Some((url.to_string(), trimmed.to_string()));
                                }
                            }
                        }
                    }
                    if let Some((url, title)) = updated {
                        history::update_title(&mut self.history, &url, &title);
                        self.persist_history();
                    }
                }
                EngineEvent::Shortcut { tab_id, key } => {
                    if tab_id == active_id {
                        match key.as_str() {
                            "l" => self.focus_address = true,
                            "r" => self.pending_actions.push(UiAction::Reload),
                            "t" => self.pending_actions.push(UiAction::NewTab),
                            "w" => self.pending_actions.push(UiAction::CloseTab(active_id)),
                            "back" => self.pending_actions.push(UiAction::Back),
                            "forward" => self.pending_actions.push(UiAction::Forward),
                            "f" => self.pending_actions.push(UiAction::OpenFind),
                            "d" => self.pending_actions.push(UiAction::ToggleBookmark),
                            _ => {}
                        }
                    }
                }
                EngineEvent::MenuAction { tab_id, action } => {
                    if tab_id == active_id {
                        if let Some(action) = Self::page_menu_action(&action) {
                            self.pending_actions.push(action);
                        }
                    }
                }
                EngineEvent::AskSeyrix { tab_id, query } => {
                    self.start_ask(tab_id, &query);
                }
                EngineEvent::Shortcuts { tab_id, payload } => {
                    self.apply_shortcuts_payload(tab_id, &payload);
                }
                EngineEvent::ExtensionInstall { tab_id, id } => {
                    // Only trust install requests from Chrome Web Store pages;
                    // any site could otherwise trigger downloads via IPC.
                    let on_store = self.tab_index(tab_id).is_some_and(|index| {
                        self.tabs[index]
                            .state
                            .current_url()
                            .is_some_and(extensions::is_store_url)
                    });
                    if on_store {
                        self.install_extension(&id);
                    } else {
                        eprintln!(
                            "[browser] ignored extension install request from non-store page (tab {tab_id})"
                        );
                    }
                }
                EngineEvent::NewWindow { tab_id, url } => {
                    // `target=_blank` and `window.open` open a real new tab.
                    if tab_id == active_id && !url.trim().is_empty() {
                        self.pending_actions.push(UiAction::OpenInNewTab(url));
                    }
                }
                EngineEvent::FindResult {
                    tab_id,
                    tag,
                    count,
                    index,
                } => {
                    if tab_id == active_id && tag == self.find_revision && self.find.open {
                        self.find.pending = false;
                        self.find.count = Some(count);
                        self.find.index = if count > 0 {
                            Some(index.max(0) as usize)
                        } else {
                            None
                        };
                    }
                }
                EngineEvent::DownloadStarted { tab_id, url, path } => {
                    if tab_id == active_id {
                        self.record_download_started(tab_id, url, path);
                    }
                }
                EngineEvent::DownloadCompleted {
                    tab_id,
                    url,
                    path,
                    success,
                } => {
                    if tab_id == active_id {
                        self.record_download_completed(tab_id, url, path, success);
                    }
                }
                EngineEvent::PageCommand { tab_id, command } => {
                    self.handle_page_command(tab_id, &command);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut focus_address = false;
        let mut reload = false;
        let mut new_tab = false;
        let mut close_tab = false;
        let mut back = false;
        let mut forward = false;
        let mut bookmark = false;
        let mut open_find = false;
        let mut close_find = false;
        let find_open = self.find.open;

        ctx.input_mut(|input| {
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::L) {
                focus_address = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::R)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::F5)
            {
                reload = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::T) {
                new_tab = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::W) {
                close_tab = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::D) {
                bookmark = true;
            }
            if input.consume_key(egui::Modifiers::COMMAND, egui::Key::F) {
                open_find = true;
            }
            if find_open && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                close_find = true;
            }
            if input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft) {
                back = true;
            }
            if input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight) {
                forward = true;
            }
        });

        if focus_address {
            self.focus_address = true;
        }
        if reload {
            self.pending_actions.push(UiAction::Reload);
        }
        if back {
            self.pending_actions.push(UiAction::Back);
        }
        if forward {
            self.pending_actions.push(UiAction::Forward);
        }
        if bookmark {
            self.toggle_bookmark();
        }
        if open_find {
            self.open_find();
        }
        if close_find {
            self.close_find();
        }
        if new_tab {
            self.open_new_tab(None);
        } else if close_tab {
            let id = self.tabs[self.active].state.id;
            self.close_tab(id);
        }
    }

    fn apply_action(&mut self, action: UiAction) {
        match action {
            UiAction::Navigate(input) => self.navigate(&input),
            UiAction::Back => self.go_back(),
            UiAction::Forward => self.go_forward(),
            UiAction::Reload => self.reload(),
            UiAction::Stop => self.stop_loading(),
            UiAction::Home => self.go_home(),
            UiAction::NewTab => self.open_new_tab(None),
            UiAction::OpenInNewTab(url) => self.open_new_tab(Some(url)),
            UiAction::CloseTab(tab_id) => self.close_tab(tab_id),
            UiAction::SelectTab(tab_id) => self.select_tab(tab_id),
            UiAction::ToggleBookmark => self.toggle_bookmark(),
            UiAction::OpenBookmark(url) => self.open_bookmark(&url),
            UiAction::RemoveBookmark(url) => self.remove_bookmark(&url),
            UiAction::OpenFind => self.open_find(),
            UiAction::CloseFind => self.close_find(),
            UiAction::FindNext => self.send_find_step(true),
            UiAction::FindPrevious => self.send_find_step(false),
            UiAction::CustomizeNewTab => self.customize_new_tab(),
            UiAction::ToggleBrowserMenu => self.toggle_browser_menu(),
            UiAction::ToggleAppsMenu => self.toggle_apps_menu(),
            UiAction::ToggleProfileMenu => self.toggle_profile_menu(),
            UiAction::GoogleSignIn => self.start_google_sign_in(None),
            UiAction::ConnectGoogle {
                client_id,
                client_secret,
            } => self.start_google_sign_in(Some((client_id, client_secret))),
            UiAction::OpenPasswordsAutofill => {
                self.open_new_tab(Some(pages::PASSWORDS_PAGE_URL.to_string()));
            }
            UiAction::OpenAccountOverview => {
                self.open_new_tab(Some(pages::ACCOUNT_PAGE_URL.to_string()));
            }
            UiAction::CustomizeProfile => {
                self.open_new_tab(Some(pages::CUSTOMIZE_PROFILE_PAGE_URL.to_string()));
            }
            UiAction::OpenAccountSync => {
                self.open_new_tab(Some(pages::SYNC_PAGE_URL.to_string()));
            }
            UiAction::SignOutProfile => self.sign_out_profile(),
            UiAction::AddProfile => self.add_profile(None),
            UiAction::OpenGuestProfile => self.open_guest_profile(),
            UiAction::ManageProfiles => {
                self.open_new_tab(Some(pages::PROFILES_PAGE_URL.to_string()));
            }
            UiAction::OpenSettings => {
                self.open_new_tab(Some(pages::SETTINGS_PAGE_URL.to_string()));
            }
            UiAction::OpenAllTabs => {
                self.open_new_tab(Some(pages::TABS_PAGE_URL.to_string()));
            }
            UiAction::Quit => self.quitting = true,
            UiAction::SelectProfile(id) => self.select_profile(id),
            UiAction::RemoveProfile(id) => self.remove_profile(id),
            UiAction::CreateProfile(name) => self.add_profile(Some(name)),
            UiAction::RenameProfile(id, name) => {
                if self.profiles.rename_profile(id, &name) {
                    self.persist_profiles();
                }
            }
            UiAction::UpdateProfile {
                id,
                name,
                avatar,
                accent,
                photo,
            } => {
                if self
                    .profiles
                    .update_profile(id, &name, &avatar, accent, &photo)
                {
                    self.persist_profiles();
                    self.refresh_profile_buttons();
                }
            }
            UiAction::OpenHistory => {
                self.browser_ui.history_open = false;
                self.browser_ui.notice = None;
                self.open_new_tab(Some(pages::HISTORY_PAGE_URL.to_string()));
            }
            UiAction::OpenDownloads => {
                self.browser_ui.downloads_open = false;
                self.browser_ui.notice = None;
                self.open_new_tab(Some(pages::DOWNLOADS_PAGE_URL.to_string()));
            }
            UiAction::OpenExtensions => {
                self.browser_ui.extensions_open = true;
                self.browser_ui.notice = None;
                self.reload_installed_extensions();
            }
            UiAction::InstallExtension(id) => self.install_extension(&id),
            UiAction::InstallExtensionFromStore(input) => {
                match extensions::store_extension_id(&input) {
                    Some(id) => {
                        self.browser_ui.notice = None;
                        self.install_extension(&id);
                    }
                    None => {
                        self.browser_ui.notice =
                            Some("Paste a Chrome Web Store link or extension ID.".to_string());
                    }
                }
            }
            UiAction::OpenChromeWebStore => {
                self.open_new_tab(Some("https://chromewebstore.google.com/".to_string()));
            }
            UiAction::OpenClearBrowsingData => {
                self.browser_ui.clear_open = true;
                self.browser_ui.notice = None;
            }
            UiAction::ClearBrowsingData {
                history,
                downloads,
                bookmarks,
                cookies_cache,
            } => self.clear_browsing_data(history, downloads, bookmarks, cookies_cache),
            UiAction::OpenHistoryEntry(url) => {
                self.browser_ui.history_open = false;
                self.navigate(&url);
            }
            UiAction::ClearHistory => {
                self.clear_history();
                let active_url = self.tabs[self.active].state.current_url().map(str::to_string);
                if let Some(url) = active_url.filter(|url| pages::is_builtin_page(url)) {
                    // Re-render the built-in page so the cleared list shows.
                    self.start_app_load(self.active, &url, true);
                    self.load_active(&url);
                }
            }
        }
    }

    fn toggle_browser_menu(&mut self) {
        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };
        engine::toggle_browser_menu(webview, &self.bookmarks);
    }

    fn toggle_apps_menu(&mut self) {
        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };
        engine::toggle_apps_menu(webview);
    }

    fn toggle_profile_menu(&mut self) {
        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };
        let profile = self.profiles.active_profile();
        engine::toggle_profile_menu(webview, &profile);
    }

    fn page_menu_action(action: &str) -> Option<UiAction> {
        if let Some(url) = action.strip_prefix("open-bookmark\n") {
            return Some(UiAction::OpenBookmark(url.to_string()));
        }
        if let Some(url) = action.strip_prefix("remove-bookmark\n") {
            return Some(UiAction::RemoveBookmark(url.to_string()));
        }
        match action {
            "new-tab" => Some(UiAction::NewTab),
            "reload" => Some(UiAction::Reload),
            "find" => Some(UiAction::OpenFind),
            "customize" => Some(UiAction::CustomizeNewTab),
            "history" => Some(UiAction::OpenHistory),
            "downloads" => Some(UiAction::OpenDownloads),
            "clear-history" => Some(UiAction::ClearHistory),
            "extensions" => Some(UiAction::OpenExtensions),
            "clear-data" => Some(UiAction::OpenClearBrowsingData),
            "toggle-bookmark" => Some(UiAction::ToggleBookmark),
            "home" => Some(UiAction::Home),
            "google-signin" => Some(UiAction::GoogleSignIn),
            "passwords" => Some(UiAction::OpenPasswordsAutofill),
            "account" => Some(UiAction::OpenAccountOverview),
            "customize-profile" => Some(UiAction::CustomizeProfile),
            "sync" => Some(UiAction::OpenAccountSync),
            "sign-out" => Some(UiAction::SignOutProfile),
            "add-profile" => Some(UiAction::AddProfile),
            "guest-profile" => Some(UiAction::OpenGuestProfile),
            "manage-profiles" => Some(UiAction::ManageProfiles),
            "settings" => Some(UiAction::OpenSettings),
            "quit" => Some(UiAction::Quit),
            _ => None,
        }
    }

    /// Persist shortcut edits posted by the New Tab page. The IPC bridge is
    /// installed on every page, so only the start page may rewrite the store.
    fn apply_shortcuts_payload(&mut self, tab_id: u64, payload: &str) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        let allowed = self.tabs[index]
            .state
            .current_url()
            .is_some_and(pages::is_start_page);
        if !allowed {
            eprintln!("[browser] ignored shortcuts update from non-start page (tab {tab_id})");
            return;
        }

        let query = format!("payload={payload}");
        let decoded = url::form_urlencoded::parse(query.as_bytes())
            .next()
            .map(|(_, value)| value.into_owned())
            .unwrap_or_else(|| payload.to_string());
        match shortcuts::parse_shortcuts(&decoded) {
            Ok(shortcuts) => {
                self.shortcuts = shortcuts;
                self.persist_shortcuts();
                self.refresh_shortcuts();
            }
            Err(error) => eprintln!("[browser] ignored invalid shortcuts payload: {error}"),
        }
    }

    fn customize_new_tab(&mut self) {
        let on_start = self.tabs[self.active]
            .state
            .current_url()
            .is_some_and(pages::is_start_page);
        if on_start {
            if let Some(webview) = self.tabs[self.active].webview.as_ref() {
                let _ = webview.evaluate_script(
                    "var b=document.getElementById('customize-button'); if(b){b.click();}",
                );
            }
        } else {
            self.go_home();
        }
    }

    fn start_app_load(&mut self, index: usize, url: &str, existing: bool) {
        self.reset_find_results();
        let timeout = self.load_timeout;
        let tab = &mut self.tabs[index];
        // If another navigation is still in flight, remember it so its late
        // `LoadFinished` can be recognized as stale instead of committing.
        if tab.state.loading {
            if let Some(inflight) = tab.pending_url.clone() {
                if inflight != url {
                    tab.abandoned_url = Some(inflight);
                }
            }
        }
        if existing {
            tab.state.begin_existing(url.to_string());
        } else {
            tab.state.begin_push(url.to_string());
        }
        tab.pending_url = Some(url.to_string());
        tab.pending_started = false;
        tab.cancel_pending = false;
        tab.load_deadline = Some(Instant::now() + timeout);
    }

    fn navigate(&mut self, input: &str) {
        let trimmed = input.trim();
        // "ask <question>" in the address bar goes straight to Ask Seyrix.
        if trimmed
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ask "))
        {
            let query = trimmed[4..].trim();
            if !query.is_empty() {
                self.begin_ask(self.active, query);
                return;
            }
        }
        // Ask Seyrix pseudo-URLs (bookmarks, pasted links) re-run the query.
        if pages::is_ask_url(trimmed) {
            let url = trimmed.to_string();
            self.start_app_load(self.active, &url, false);
            self.load_tab(self.active, &url);
            return;
        }
        // Built-in data pages (History, Downloads) can be opened by URL too.
        if pages::is_builtin_page(trimmed) {
            let url = trimmed.to_string();
            self.start_app_load(self.active, &url, false);
            self.load_tab(self.active, &url);
            return;
        }
        match net::normalize_address(input) {
            Ok(url) => {
                println!("[browser] navigating to {url}");
                // Retrying a failed load reuses its history entry instead of
                // treating the retry as a brand-new navigation.
                let retrying = {
                    let state = &self.tabs[self.active].state;
                    state.error.is_some() && state.current_url() == Some(url.as_str())
                };
                self.start_app_load(self.active, &url, retrying);
                self.load_active(&url);
            }
            Err(error) => {
                eprintln!("[browser] rejected address {input:?}: {error}");
                self.tabs[self.active].pending_url = None;
                self.tabs[self.active].pending_started = false;
                self.tabs[self.active].abandoned_url = None;
                self.tabs[self.active].load_deadline = None;
                self.tabs[self.active].state.show_error(input, &error);
            }
        }
    }

    fn go_home(&mut self) {
        if self.tabs[self.active].state.current_url() == Some(pages::START_PAGE_URL) {
            self.reload();
        } else {
            self.navigate(pages::START_PAGE_URL);
        }
    }

    fn go_back(&mut self) {
        let target = self.tabs[self.active]
            .state
            .history
            .go_back()
            .map(str::to_string);
        if let Some(url) = target {
            self.start_app_load(self.active, &url, true);
            self.load_active(&url);
        }
    }

    fn go_forward(&mut self) {
        let target = self.tabs[self.active]
            .state
            .history
            .go_forward()
            .map(str::to_string);
        if let Some(url) = target {
            self.start_app_load(self.active, &url, true);
            self.load_active(&url);
        }
    }

    fn reload(&mut self) {
        let Some(url) = self.tabs[self.active]
            .state
            .current_url()
            .map(str::to_string)
        else {
            return;
        };

        self.start_app_load(self.active, &url, true);

        // Ask pages have no engine document to reload; re-ask instead.
        if pages::is_ask_url(&url) {
            self.load_tab(self.active, &url);
            return;
        }
        // Built-in data pages are re-rendered from the current app state.
        if pages::is_builtin_page(&url) {
            self.load_tab(self.active, &url);
            return;
        }

        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            // The viewport is created from the current history entry on the
            // next frame, so a reload before first paint is already correct.
            return;
        };

        let result = if pages::is_start_page(&url) {
            webview.load_html(pages::START_PAGE_HTML)
        } else {
            webview.reload()
        };

        if let Err(error) = result {
            self.show_engine_error(&url, error.to_string());
        }
    }

    fn load_tab(&mut self, index: usize, url: &str) {
        if pages::is_builtin_page(url) {
            let Some(html) = self.builtin_html(url) else {
                return;
            };
            if let Some(webview) = self.tabs[index].webview.as_ref() {
                if let Err(error) = webview.load_html(&html) {
                    self.show_engine_error_at(index, url, error.to_string());
                }
            }
            return;
        }
        match self.tabs[index]
            .webview
            .as_ref()
            .map(|webview| engine::load_target(webview, url))
        {
            Some(Err(error)) => self.show_engine_error_at(index, url, error.to_string()),
            _ => {
                // Ask pages are re-asked whenever they are (re)loaded:
                // fresh asks, back/forward, reloads, and late webview
                // creation all funnel through here.
                if let Some(query) = pages::ask_query(url) {
                    self.spawn_ask(index, query);
                }
            }
        }
    }

    fn load_active(&mut self, url: &str) {
        self.load_tab(self.active, url);
    }

    fn show_engine_error_at(&mut self, index: usize, attempted: &str, detail: String) {
        eprintln!("[browser] engine navigation failed for {attempted}: {detail}");
        self.tabs[index].load_deadline = None;
        self.tabs[index].pending_url = None;
        self.tabs[index].pending_started = false;
        self.tabs[index].abandoned_url = None;
        let tab = &mut self.tabs[index].state;
        tab.loading = false;
        tab.expect_replace = false;
        tab.title = "Problem loading page".to_string();
        tab.error = Some(PageError::engine_failure(attempted, detail));
    }

    fn show_engine_error(&mut self, attempted: &str, detail: String) {
        self.show_engine_error_at(self.active, attempted, detail);
    }

    /// Start an Ask Seyrix flow in `index`: push the pseudo-URL into
    /// history, load the thinking page, and spawn the API request.
    fn begin_ask(&mut self, index: usize, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        let url = pages::ask_url(query);
        println!(
            "[browser] ask seyrix (tab {}): {query}",
            self.tabs[index].state.id
        );
        self.start_app_load(index, &url, false);
        self.tabs[index].state.title = pages::ask_title(query);
        self.load_tab(index, &url);
    }

    /// Ask requested by page script (`seyrix:ask:` IPC). Only honored from
    /// the start page or an existing ask page — the IPC bridge is installed
    /// on every page, and arbitrary sites must not be able to spend API
    /// quota. The address bar uses [`Self::begin_ask`] directly instead.
    fn start_ask(&mut self, tab_id: u64, query: &str) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        let allowed = self.tabs[index]
            .state
            .current_url()
            .is_some_and(|url| pages::is_start_page(url) || pages::is_ask_url(url));
        if !allowed {
            eprintln!("[browser] ignored ask from non-start page (tab {tab_id})");
            return;
        }
        self.begin_ask(index, query);
    }

    fn spawn_ask(&mut self, index: usize, query: String) {
        eprintln!(
            "[browser] ask request spawned (tab {})",
            self.tabs[index].state.id
        );
        let (tx, rx) = std::sync::mpsc::channel();
        self.tabs[index].ask = Some(PendingAsk {
            rx,
            text: String::new(),
            result: None,
        });
        std::thread::spawn(move || {
            ask::ask_stream(&query, tx);
        });
    }

    /// Drain Ask Seyrix streams: forward deltas as live previews and
    /// inject the final result once `Done` lands. Requests may outlive the
    /// page that started them, so results wait for a webview to exist.
    fn poll_asks(&mut self) {
        for tab in &mut self.tabs {
            let mut streamed = false;
            {
                let Some(pending) = &mut tab.ask else {
                    continue;
                };
                loop {
                    match pending.rx.try_recv() {
                        Ok(ask::AskEvent::Delta(delta)) => {
                            pending.text.push_str(&delta);
                            streamed = true;
                        }
                        Ok(ask::AskEvent::Done(result)) => pending.result = Some(result),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            if pending.result.is_none() {
                                pending.result =
                                    Some(Err("Ask Seyrix request failed.".to_string()));
                            }
                            break;
                        }
                    }
                }
            }

            // Live preview while the model is still generating.
            if streamed {
                let finished = tab.ask.as_ref().is_some_and(|p| p.result.is_some());
                if !finished {
                    if let (Some(pending), Some(webview)) = (tab.ask.as_ref(), tab.webview.as_ref())
                    {
                        let html = ask::render_answer(&pending.text);
                        engine::inject_ask_preview(webview, &html);
                    }
                }
            }

            let ready = tab.ask.as_ref().is_some_and(|p| p.result.is_some());
            if !ready {
                continue;
            }
            let Some(webview) = tab.webview.as_ref() else {
                continue;
            };
            let result = tab.ask.as_mut().and_then(|pending| pending.result.take());
            if let Some(result) = result {
                eprintln!("[browser] ask answer ready (tab {})", tab.state.id);
                engine::inject_ask_result(webview, result);
                tab.ask = None;
            }
        }
    }

    fn ensure_webview(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.fatal_error.is_some() || self.tabs[self.active].webview.is_some() {
            return;
        }
        // Nothing to display while an error page is shown; the webview is
        // created on the next successful navigation instead.
        if self.tabs[self.active].state.error.is_some() {
            return;
        }
        if self.content_rect.width() < 4.0 || self.content_rect.height() < 4.0 {
            return;
        }

        let tab_id = self.tabs[self.active].state.id;
        let initial_url = self.tabs[self.active]
            .state
            .current_url()
            .unwrap_or(pages::START_PAGE_URL)
            .to_string();
        let visible = true;
        let ppp = ctx.pixels_per_point();
        let (bounds_rect, bounds) = engine::physical_rect(
            self.content_rect.min.x,
            self.content_rect.min.y,
            self.content_rect.width(),
            self.content_rect.height(),
            ppp,
        );

        // Every child webview uses the same WebView2 user-data folder, so all
        // of them share one profile. Installing unpacked extensions is a
        // blocking COM call that can take seconds; doing it for every new tab
        // freezes the UI frame. Install once, before the first navigation, and
        // let later tabs inherit the already-activated profile extensions.
        let extensions_path = (!self.profile_extensions_ready)
            .then(|| self.extensions_path.clone())
            .flatten();
        let installing_extensions = extensions_path.is_some();
        let initial_html = self.builtin_html(&initial_url);
        let spec = engine::WebViewSpec {
            tab_id,
            initial_url: initial_url.clone(),
            initial_html,
            bounds: bounds_rect,
            visible,
            extensions_path,
        };

        match engine::create_child_webview(&*frame, spec, self.events.clone()) {
            Ok(webview) => {
                println!("[browser] viewport created (tab {tab_id}, {initial_url})");
                // Record the engine version after the first web view exists, so
                // the probe never delays or competes with startup.
                if self.engine_version.is_none() {
                    match engine::webview_version() {
                        Some(version) => {
                            println!("[browser] embedded WebView version: {version}");
                            self.engine_version = Some(version);
                        }
                        None => eprintln!(
                            "[browser] warning: embedded WebView runtime not detected"
                        ),
                    }
                }
                if installing_extensions {
                    self.profile_extensions_ready = true;
                }
                // A tab opened straight onto an Ask Seyrix URL (startup arg)
                // still needs its request spawned; asks started through
                // load_tab already have one pending.
                let ask_to_spawn = {
                    let tab = &mut self.tabs[self.active];
                    tab.webview = Some(webview);
                    pages::ask_query(&initial_url).filter(|_| tab.ask.is_none())
                };
                if let Some(query) = ask_to_spawn {
                    self.spawn_ask(self.active, query);
                }
                let tab = &mut self.tabs[self.active];
                // A host that hangs before ContentLoading never emits
                // `LoadStarted`, so arm the deadline at creation time too.
                if tab.state.loading {
                    tab.pending_url = Some(initial_url);
                    tab.pending_started = false;
                    tab.abandoned_url = None;
                    tab.load_deadline = Some(Instant::now() + self.load_timeout);
                }
                self.webview_bounds = Some(bounds);
                self.webview_visible = visible;
            }
            Err(error) => {
                eprintln!("[browser] could not create viewport: {error}");
                self.fatal_error = Some(error.to_string());
            }
        }
    }

    fn sync_webview(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        let (bounds_rect, bounds) = engine::physical_rect(
            self.content_rect.min.x,
            self.content_rect.min.y,
            self.content_rect.width(),
            self.content_rect.height(),
            ppp,
        );

        let popup_open = ctx.memory(|mem| mem.any_popup_open());
        let wanted_visible = self.fatal_error.is_none()
            && self.tabs[self.active].state.error.is_none()
            && !self.profile_ui.any_open()
            && !self.browser_ui.any_open()
            && !popup_open
            && bounds.width > 1
            && bounds.height > 1;

        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };

        if self.webview_bounds != Some(bounds) {
            if let Err(error) = webview.set_bounds(bounds_rect) {
                eprintln!("[browser] set_bounds failed: {error}");
            } else {
                println!(
                    "[browser] viewport bounds {}x{} @ ({}, {})",
                    bounds.width, bounds.height, bounds.x, bounds.y
                );
            }
            self.webview_bounds = Some(bounds);
        }

        if self.webview_visible != wanted_visible {
            if let Err(error) = webview.set_visible(wanted_visible) {
                eprintln!("[browser] set_visible({wanted_visible}) failed: {error}");
            }
            self.webview_visible = wanted_visible;
            if wanted_visible {
                // Hand keyboard focus back to the page when chrome UI that
                // hid the viewport (profile windows, popups) goes away.
                if let Err(error) = webview.focus() {
                    eprintln!("[browser] focus failed: {error}");
                }
            } else {
                // The hidden WebView2 child keeps OS keyboard focus, which
                // would swallow typing into egui windows (profile customize,
                // manage profiles, …). Hand focus back to the parent window.
                if let Err(error) = webview.focus_parent() {
                    eprintln!("[browser] focus_parent failed: {error}");
                }
            }
        }
    }

    fn focus_active_parent(&mut self) {
        if let Some(webview) = self.tabs[self.active].webview.as_ref() {
            if let Err(error) = webview.focus_parent() {
                eprintln!("[browser] focus_parent failed: {error}");
            }
        }
    }

    /// Detect SPA navigations (`history.pushState`) that do not emit a load
    /// event. Only polled while idle, so redirects do not create entries.
    fn poll_url(&mut self) {
        if self.last_url_poll.elapsed() < Duration::from_millis(200) {
            return;
        }
        self.last_url_poll = Instant::now();

        let Some(webview) = self.tabs[self.active].webview.as_ref() else {
            return;
        };
        if self.tabs[self.active].state.loading || self.tabs[self.active].state.error.is_some() {
            return;
        }
        // Ask pages and built-in data pages live at about:blank inside the
        // engine; the pseudo-URL in history is canonical and must not be
        // "corrected" by polling.
        if self.tabs[self.active]
            .state
            .current_url()
            .is_some_and(|url| pages::is_ask_url(url) || pages::is_builtin_page(url))
        {
            return;
        }

        let Ok(url) = webview.url() else {
            return;
        };
        if url.is_empty() {
            return;
        }

        let changed = {
            let tab = &mut self.tabs[self.active].state;
            if tab.history.current() == Some(url.as_str()) {
                return;
            }

            eprintln!("[browser] URL changed without a load event: {url}");
            tab.history.push(url.clone());
            if !self.address_focused {
                tab.address_input = url;
            }
            true
        };
        if changed {
            self.reset_find_results();
        }
    }

    fn update_window_title(&mut self, ctx: &egui::Context) {
        let title = self.tabs[self.active].state.title.trim();
        let full_title = if title.is_empty() {
            "Seyrix Browser".to_string()
        } else {
            format!("{title} — Seyrix Browser")
        };

        if full_title != self.last_window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(full_title.clone()));
            self.last_window_title = full_title;
        }
    }

    fn maybe_exit(&mut self, ctx: &egui::Context) {
        if let Some(deadline) = self.exit_at {
            if Instant::now() >= deadline {
                println!("[browser] automated test interval elapsed; closing window");
                self.exit_at = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for BrowserApp {
    // Match the app background so rounded-corner notches don't show
    // eframe's default near-black clear color.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::from_rgb(10, 14, 21).to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // A later launch asked the running background window to come forward.
        if self
            .show_flag
            .as_ref()
            .is_some_and(|flag| flag.swap(false, Ordering::SeqCst))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.pop_pending = true;
        }
        // Closing the window keeps the browser warm in the background.
        if ctx.input(|input| input.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // WebKitGTK needs its GTK main loop pumped on the main thread.
        #[cfg(all(unix, not(target_os = "macos")))]
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }

        self.drain_engine_events();
        self.handle_shortcuts(ctx);
        self.enforce_load_timeouts(ctx);

        let engine_version = self.engine_version.clone();
        let status = UiStatus {
            engine_version: engine_version.as_deref(),
        };
        let summaries: Vec<ui::TabSummary> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| ui::TabSummary {
                id: tab.state.id,
                title: tab.state.title.clone(),
                loading: tab.state.loading,
                has_error: tab.state.error.is_some(),
                active: index == self.active,
            })
            .collect();

        let history = self.history_entries();
        let extension_activity = self.extension_activity();
        let browser_menu_in_page = self.fatal_error.is_none()
            && self.tabs[self.active].webview.is_some()
            && self.tabs[self.active].state.error.is_none();
        let outcome = ui::draw(
            ctx,
            &summaries,
            &mut self.tabs[self.active].state,
            &self.bookmarks,
            &mut self.find,
            &self.profiles,
            &mut self.profile_ui,
            &history,
            &self.downloads,
            &self.installed_extensions,
            &extension_activity,
            &mut self.browser_ui,
            &self.google_store,
            browser_menu_in_page,
            &status,
            self.focus_address,
            self.fatal_error.as_deref(),
        );

        self.focus_address = false;
        self.address_focused = outcome.address_focused;
        self.content_rect = outcome.content_rect;

        if outcome.focus_parent {
            self.focus_active_parent();
        }

        self.pending_actions.extend(outcome.actions);
        let actions = std::mem::take(&mut self.pending_actions);
        for action in actions {
            self.apply_action(action);
        }
        self.poll_google_sign_in();
        self.poll_asks();
        self.sync_find();

        self.ensure_webview(ctx, frame);
        self.sync_webview(ctx);
        self.poll_extension_jobs();
        self.poll_pending_extension_installs();
        self.maybe_start_extension_installs();
        self.poll_url();
        self.update_window_title(ctx);
        self.maybe_exit(ctx);

        if self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.pop_pending {
            self.pop_pending = false;
            self.start_pop_animation(ctx);
        }
        self.drive_pop_animation(ctx);

        // Keep the status bar, URL polling and loading spinner alive even when
        // the user is not moving the mouse. Ask Seyrix streams repaints
        // faster so partial answers appear promptly.
        let ask_active = self.tabs.iter().any(|tab| tab.ask.is_some());
        ctx.request_repaint_after(if ask_active {
            Duration::from_millis(60)
        } else {
            Duration::from_millis(250)
        });
    }
}
