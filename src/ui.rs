//! egui chrome: toolbar, address bar, error pages, status bar.
//!
//! The UI never touches `wry`. It mutates [`TabState`] and returns [`UiAction`]s
//! for the app to perform, which keeps layout logic testable and borrow-safe.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use eframe::egui;

use crate::bookmarks::Bookmark;
use crate::profiles::{self, Profile, ProfileStore};
use crate::state::TabState;

// macOS Safari (dark) palette: neutral grays, one Apple blue accent, and
// hairline separators. No gradients or glows, so the chrome stays quiet.
const BG: egui::Color32 = egui::Color32::from_rgb(30, 30, 32);
const TOOLBAR_BG: egui::Color32 = egui::Color32::from_rgb(43, 43, 46);
const TOOLBAR_BG_2: egui::Color32 = egui::Color32::from_rgb(58, 58, 61);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(32, 32, 34);
const CARD_BG: egui::Color32 = egui::Color32::from_rgb(50, 50, 53);
const BORDER: egui::Color32 = egui::Color32::from_rgb(72, 72, 76);
const BORDER_SOFT: egui::Color32 = egui::Color32::from_rgb(60, 60, 64);
const SEPARATOR: egui::Color32 = egui::Color32::from_rgb(62, 62, 66);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(245, 245, 247);
const TEXT_DIM: egui::Color32 = egui::Color32::from_rgb(152, 152, 157);
const ICON: egui::Color32 = egui::Color32::from_rgb(210, 210, 214);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(10, 132, 255);
const ACCENT_SOFT: egui::Color32 = egui::Color32::from_rgba_premultiplied(1, 20, 38, 38);
const GOOD: egui::Color32 = egui::Color32::from_rgb(52, 199, 89);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 159, 10);
const DANGER: egui::Color32 = egui::Color32::from_rgb(255, 69, 58);
const HOVER_OVERLAY: egui::Color32 = egui::Color32::from_rgba_premultiplied(14, 14, 14, 14);
const ICON_HOVER_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(28, 28, 28, 28);
const ICON_HOVER_STROKE: egui::Color32 = egui::Color32::from_rgba_premultiplied(54, 54, 54, 54);
const ROW_BG: egui::Color32 = egui::Color32::from_rgb(58, 58, 62);
const PROFILE_ACCENTS: [egui::Color32; profiles::PROFILE_ACCENT_COUNT] = [
    egui::Color32::from_rgb(10, 132, 255),
    egui::Color32::from_rgb(94, 92, 230),
    egui::Color32::from_rgb(191, 90, 242),
    egui::Color32::from_rgb(48, 209, 88),
    egui::Color32::from_rgb(255, 55, 95),
];
const TAB_ACCENTS: [egui::Color32; 6] = [
    egui::Color32::from_rgb(90, 140, 200),
    egui::Color32::from_rgb(120, 160, 120),
    egui::Color32::from_rgb(190, 140, 90),
    egui::Color32::from_rgb(150, 120, 180),
    egui::Color32::from_rgb(190, 110, 110),
    egui::Color32::from_rgb(110, 160, 170),
];

/// Chrome actions requested by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    Navigate(String),
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    NewTab,
    OpenInNewTab(String),
    CloseTab(u64),
    SelectTab(u64),
    ToggleBookmark,
    OpenBookmark(String),
    RemoveBookmark(String),
    OpenFind,
    CloseFind,
    FindNext,
    FindPrevious,
    CustomizeNewTab,
    ToggleBrowserMenu,
    ToggleAppsMenu,
    ToggleProfileMenu,
    OpenPasswordsAutofill,
    OpenAccountOverview,
    GoogleSignIn,
    ConnectGoogle {
        client_id: String,
        client_secret: String,
    },
    CustomizeProfile,
    OpenAccountSync,
    SignOutProfile,
    AddProfile,
    OpenGuestProfile,
    ManageProfiles,
    SelectProfile(u64),
    RemoveProfile(u64),
    CreateProfile(String),
    RenameProfile(u64, String),
    UpdateProfile {
        id: u64,
        name: String,
        avatar: String,
        accent: usize,
        photo: String,
    },
    OpenHistory,
    OpenDownloads,
    OpenSettings,
    OpenAllTabs,
    Quit,
    OpenExtensions,
    InstallExtension(String),
    InstallExtensionFromStore(String),
    OpenChromeWebStore,
    OpenClearBrowsingData,
    ClearBrowsingData {
        history: bool,
        downloads: bool,
        bookmarks: bool,
        cookies_cache: bool,
    },
    OpenHistoryEntry(String),
    ClearHistory,
}

/// Immutable snapshot of one tab for the tab strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSummary {
    pub id: u64,
    pub title: String,
    pub loading: bool,
    pub has_error: bool,
    pub active: bool,
}

/// Read-only status data for the chrome.
pub struct UiStatus<'a> {
    pub engine_version: Option<&'a str>,
}

pub struct UiOutcome {
    pub actions: Vec<UiAction>,
    pub content_rect: egui::Rect,
    /// True when focus moved from the page to the chrome; the app must call
    /// `focus_parent` on the webview so the OS sends keys to egui.
    pub focus_parent: bool,
    pub address_focused: bool,
}

/// Find-in-page chrome state. `query` is the editable text; `applied_*` tracks
/// what has actually been sent to the page so the app can debounce changes.
#[derive(Debug, Clone)]
pub struct FindState {
    pub open: bool,
    pub query: String,
    pub case_sensitive: bool,
    pub count: Option<usize>,
    /// Zero-based active match index, if any.
    pub index: Option<usize>,
    pub applied_query: String,
    pub applied_case_sensitive: bool,
    pub pending: bool,
    pub focus: bool,
}

impl FindState {
    pub fn new() -> Self {
        Self {
            open: false,
            query: String::new(),
            case_sensitive: false,
            count: None,
            index: None,
            applied_query: String::new(),
            applied_case_sensitive: false,
            pending: false,
            focus: false,
        }
    }
}

/// One row in the History window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
}

/// One row in the Downloads window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadItem {
    pub name: String,
    pub url: String,
    pub path: String,
    pub status: String,
}

/// UI-only state for the overflow menu windows.
#[derive(Debug, Clone)]
pub struct BrowserUiState {
    pub history_open: bool,
    pub downloads_open: bool,
    pub extensions_open: bool,
    pub clear_open: bool,
    pub clear_history: bool,
    pub clear_downloads: bool,
    pub clear_bookmarks: bool,
    pub clear_cookies_cache: bool,
    pub extension_store_input: String,
    pub notice: Option<String>,
}

impl BrowserUiState {
    pub fn new() -> Self {
        Self {
            history_open: false,
            downloads_open: false,
            extensions_open: false,
            clear_open: false,
            clear_history: true,
            clear_downloads: true,
            clear_bookmarks: false,
            clear_cookies_cache: true,
            extension_store_input: String::new(),
            notice: None,
        }
    }

    pub fn any_open(&self) -> bool {
        self.history_open || self.downloads_open || self.extensions_open || self.clear_open
    }
}

/// UI-only state for the profile menu, modals, and profile manager.
#[derive(Clone)]
pub struct ProfileUiState {
    pub passwords_open: bool,
    pub account_open: bool,
    pub sync_open: bool,
    pub customize_open: bool,
    pub manage_open: bool,
    pub customize_name: String,
    pub customize_avatar: String,
    pub customize_accent: usize,
    pub customize_photo: String,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_busy: bool,
    /// Decoded profile photos keyed by path, with the file mtime they were
    /// loaded from so edits on disk are picked up.
    pub photo_textures: HashMap<String, (SystemTime, egui::TextureHandle)>,
    pub new_profile_name: String,
    pub rename_id: Option<u64>,
    pub rename_text: String,
    pub save_passwords: bool,
    pub autofill: bool,
    pub notice: Option<String>,
}

impl ProfileUiState {
    pub fn new() -> Self {
        Self {
            passwords_open: false,
            account_open: false,
            sync_open: false,
            customize_open: false,
            manage_open: false,
            customize_name: String::new(),
            customize_avatar: String::new(),
            customize_accent: 0,
            customize_photo: String::new(),
            google_client_id: String::new(),
            google_client_secret: String::new(),
            google_busy: false,
            photo_textures: HashMap::new(),
            new_profile_name: String::new(),
            rename_id: None,
            rename_text: String::new(),
            save_passwords: true,
            autofill: true,
            notice: None,
        }
    }

    pub fn any_open(&self) -> bool {
        self.passwords_open
            || self.account_open
            || self.sync_open
            || self.customize_open
            || self.manage_open
    }
}

/// Apply the dark Safari-inspired theme once at startup.
pub fn install_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG;
    visuals.window_fill = CARD_BG;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = TOOLBAR_BG_2;
    visuals.code_bg_color = egui::Color32::from_rgb(38, 38, 40);
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, SEPARATOR);
    visuals.widgets.inactive.bg_fill = TOOLBAR_BG_2;
    visuals.widgets.inactive.weak_bg_fill = TOOLBAR_BG_2;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(72, 72, 76);
    visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(66, 66, 70);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    for widgets in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widgets.rounding = egui::Rounding::same(6.0);
        widgets.bg_stroke.width = 1.0;
    }
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER_SOFT);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.window_rounding = egui::Rounding::same(12.0);
    visuals.menu_rounding = egui::Rounding::same(9.0);
    visuals.window_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 14.0),
        blur: 38.0,
        spread: 0.0,
        color: egui::Color32::from_black_alpha(130),
    };
    visuals.popup_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 10.0),
        blur: 28.0,
        spread: 0.0,
        color: egui::Color32::from_black_alpha(100),
    };
    visuals.button_frame = true;
    visuals.window_highlight_topmost = true;
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(11.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.visuals.window_fill = CARD_BG;
    for size in style.text_styles.values_mut() {
        size.size = size.size.round();
    }
    ctx.set_style(style);
}

/// Shared frame for every modal/panel window so they all feel like native
/// macOS sheets rather than generic egui windows.
fn window_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.style())
        .fill(CARD_BG)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
        .outer_margin(egui::Margin::same(8.0))
        .shadow(egui::Shadow {
            offset: egui::vec2(0.0, 16.0),
            blur: 44.0,
            spread: 0.0,
            color: egui::Color32::from_black_alpha(140),
        })
}

/// Elevated surface used by error pages and empty states.
fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .rounding(egui::Rounding::same(14.0))
        .inner_margin(egui::Margin::symmetric(28.0, 24.0))
        .shadow(egui::Shadow {
            offset: egui::vec2(0.0, 12.0),
            blur: 34.0,
            spread: 0.0,
            color: egui::Color32::from_black_alpha(100),
        })
}

fn primary_button(text: impl Into<egui::WidgetText>) -> egui::Button<'static> {
    egui::Button::new(text)
        .fill(ACCENT)
        .stroke(egui::Stroke::new(1.0_f32, ACCENT))
        .rounding(egui::Rounding::same(7.0))
        .min_size(egui::vec2(96.0, 30.0))
}

fn secondary_button(text: impl Into<egui::WidgetText>) -> egui::Button<'static> {
    egui::Button::new(text)
        .fill(TOOLBAR_BG_2)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .rounding(egui::Rounding::same(7.0))
        .min_size(egui::vec2(96.0, 30.0))
}

fn window_heading(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(title)
            .size(17.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    if let Some(subtitle) = subtitle {
        ui.add_space(1.0);
        ui.label(egui::RichText::new(subtitle).size(12.0).color(TEXT_DIM));
    }
    ui.add_space(12.0);
}

fn row_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(ROW_BG)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 7.0))
}

fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str) {
    egui::Frame::none()
        .fill(SURFACE)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(14.0, 18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(title).color(TEXT_PRIMARY));
                ui.add_space(2.0);
                ui.label(egui::RichText::new(hint).small().color(TEXT_DIM));
            });
        });
}

fn dialog_footer(ui: &mut egui::Ui, done_label: &str) -> bool {
    ui.add_space(12.0);
    let mut done = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(primary_button(done_label)).clicked() {
                done = true;
            }
        });
    });
    done
}

/// Draw the complete chrome and return the actions and content rectangle.
pub fn draw(
    ctx: &egui::Context,
    tabs: &[TabSummary],
    tab: &mut TabState,
    bookmarks: &[Bookmark],
    find: &mut FindState,
    profiles: &ProfileStore,
    profile_ui: &mut ProfileUiState,
    history: &[HistoryEntry],
    downloads: &[DownloadItem],
    extensions: &[crate::extensions::InstalledExtension],
    installing_extensions: &HashSet<String>,
    browser_ui: &mut BrowserUiState,
    google: &crate::google::GoogleStore,
    browser_menu_in_page: bool,
    _status: &UiStatus<'_>,
    request_address_focus: bool,
    fatal_error: Option<&str>,
) -> UiOutcome {
    let address_id = egui::Id::new(("seyrix-address", tab.id));
    let mut actions = Vec::new();
    let mut focus_parent = false;

    let active_photo = profiles.active_profile().photo;
    let profile_photo = photo_texture(ctx, &mut profile_ui.photo_textures, &active_photo);

    if request_address_focus {
        ctx.memory_mut(|memory| memory.request_focus(address_id));
        focus_parent = true;
    }

    let find_id = egui::Id::new("seyrix-find");
    if find.focus {
        ctx.memory_mut(|memory| memory.request_focus(find_id));
        find.focus = false;
        focus_parent = true;
    }

    // Paint the window background on the background layer so the rounded
    // corner notches show the app color instead of the (black) clear color.
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        ctx.screen_rect(),
        egui::Rounding::ZERO,
        BG,
    );

    egui::TopBottomPanel::top("seyrix-chrome")
        .frame(
            egui::Frame::none()
                .fill(TOOLBAR_BG)
                .rounding(egui::Rounding {
                    nw: 10.0,
                    ne: 10.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(10.0, 4.0)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
            draw_tab_strip(ui, tabs, &mut actions);
            draw_toolbar_row(
                ui,
                tab,
                bookmarks,
                find,
                profiles,
                profile_photo.as_ref(),
                browser_menu_in_page,
                address_id,
                &mut actions,
                &mut focus_parent,
            );
            if find.open {
                draw_find_bar(ui, find, find_id, &mut actions);
            }
        });

    egui::TopBottomPanel::bottom("seyrix-status")
        .frame(
            egui::Frame::none()
                .fill(TOOLBAR_BG)
                .rounding(egui::Rounding {
                    nw: 0.0,
                    ne: 0.0,
                    sw: 10.0,
                    se: 10.0,
                })
                .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
        )
        .show(ctx, |ui| {
            let status_rect = ui.max_rect().expand2(egui::vec2(12.0, 4.0));
            ui.painter().line_segment(
                [
                    egui::pos2(status_rect.left(), status_rect.top()),
                    egui::pos2(status_rect.right(), status_rect.top()),
                ],
                egui::Stroke::new(1.0_f32, SEPARATOR),
            );
            draw_status_row(ui, tab, tabs.len(), fatal_error);
        });

    draw_profile_windows(ctx, profiles, google, profile_ui, &mut actions);
    draw_browser_windows(
        ctx,
        history,
        downloads,
        extensions,
        installing_extensions,
        browser_ui,
        &mut actions,
    );

    // Ctrl+L focuses the address bar *and* selects the whole URL, so typing
    // replaces it the way desktop browsers behave.
    if request_address_focus {
        select_all_address(ctx, address_id, &tab.address_input);
    }

    let mut content_rect = egui::Rect::NOTHING;
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG))
        .show(ctx, |ui| {
            content_rect = ui.max_rect();
            if let Some(error) = fatal_error {
                draw_fatal_error(ui, error);
            } else if let Some(error) = &tab.error {
                draw_page_error(ui, error, &mut actions);
            } else if tab.loading && tab.title == "New Tab" {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Starting the web engine…").color(TEXT_DIM));
                    });
                });
            }
        });

    let address_focused = ctx.memory(|memory| memory.focused()) == Some(address_id);

    UiOutcome {
        actions,
        content_rect,
        focus_parent,
        address_focused,
    }
}

fn draw_tab_strip(ui: &mut egui::Ui, tabs: &[TabSummary], actions: &mut Vec<UiAction>) {
    ui.horizontal(|ui| {
        let drag_rect = ui.max_rect();
        let mut widget_pressed = false;

        ui.add_space(2.0);
        widget_pressed |= traffic_lights(ui);
        ui.add_space(8.0);

        // Safari lays tabs out left to right and puts the new-tab button just
        // after the last tab, with the open-tabs overview button beside it.
        let spacing = ui.spacing().item_spacing.x;
        let plus_slot = 28.0 + spacing + 28.0 + spacing;
        let tabs_width = (ui.available_width() - plus_slot).max(120.0);
        // Scroll the strip to the active tab only when the active tab changes,
        // so a new or selected tab never hides past the edge of the strip.
        let active_tab_id = tabs.iter().find(|tab| tab.active).map(|tab| tab.id);
        let active_key = egui::Id::new("seyrix-tabs-active-id");
        let active_changed = ui.ctx().data(|data| data.get_temp::<u64>(active_key)) != active_tab_id;
        if active_changed {
            if let Some(id) = active_tab_id {
                ui.ctx().data_mut(|data| data.insert_temp(active_key, id));
            }
        }
        let mut active_rect: Option<egui::Rect> = None;
        ui.allocate_ui_with_layout(
            egui::vec2(tabs_width, 32.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("seyrix-tabs")
                    .max_height(32.0)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for summary in tabs {
                                let (pressed, rect) = draw_tab(ui, summary, actions);
                                widget_pressed |= pressed;
                                if summary.active {
                                    active_rect = Some(rect);
                                }
                            }
                            if active_changed {
                                if let Some(rect) = active_rect {
                                    ui.scroll_to_rect(rect.expand2(egui::vec2(10.0, 0.0)), None);
                                }
                            }
                        });
                    });
            },
        );

        let plus = ui.allocate_response(egui::vec2(28.0, 28.0), egui::Sense::click());
        let plus_rect = plus.rect;
        let plus_active = plus.hovered() || plus.is_pointer_button_down_on();
        if plus_active {
            ui.painter().rect_filled(
                plus_rect.shrink(1.0),
                egui::Rounding::same(6.0),
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 7),
            );
        }
        paint_plus_icon(
            ui.painter(),
            plus_rect,
            if plus_active {
                egui::Color32::from_rgb(226, 226, 230)
            } else {
                ICON.gamma_multiply(0.85)
            },
        );
        let plus = plus.on_hover_text("New tab (Ctrl+T)");
        widget_pressed |= plus.is_pointer_button_down_on();
        if plus.clicked() {
            actions.push(UiAction::NewTab);
        }

        // Show all tabs: opens a full page that lists every open tab.
        let overview = icon_button(
            ui,
            egui::vec2(28.0, 28.0),
            "Show all tabs",
            true,
            paint_tabs_overview_icon,
        );
        widget_pressed |= overview.is_pointer_button_down_on();
        if overview.clicked() {
            actions.push(UiAction::OpenAllTabs);
        }

        let start_drag = ui.input(|input| {
            input.pointer.primary_pressed()
                && input
                    .pointer
                    .press_origin()
                    .is_some_and(|pos| drag_rect.contains(pos))
        });
        if start_drag && !widget_pressed {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    });
}

fn draw_tab(
    ui: &mut egui::Ui,
    tab: &TabSummary,
    actions: &mut Vec<UiAction>,
) -> (bool, egui::Rect) {
    let active = tab.active;
    let text_color = if active { TEXT_PRIMARY } else { TEXT_DIM };
    let favicon_color = tab_accent(&tab.title);
    let mut pressed = false;

    let inner = egui::Frame::none()
        .fill(if active {
            TOOLBAR_BG_2
        } else {
            egui::Color32::TRANSPARENT
        })
        .rounding(egui::Rounding::same(7.0))
        .inner_margin(egui::Margin::symmetric(9.0, 4.0))
        .show(ui, |ui| {
            ui.set_min_width(174.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Close button sits at the trailing edge, like Safari.
                let close = icon_button(
                    ui,
                    egui::vec2(16.0, 16.0),
                    "Close tab (Ctrl+W)",
                    true,
                    move |painter, rect, _| {
                        paint_x_icon(
                            painter,
                            rect,
                            if active {
                                TEXT_DIM
                            } else {
                                TEXT_DIM.gamma_multiply(0.6)
                            },
                        )
                    },
                );
                pressed |= close.is_pointer_button_down_on();
                if close.clicked() {
                    actions.push(UiAction::CloseTab(tab.id));
                }

                let title = truncate_title(&tab.title, 20);
                let label = ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .size(12.5_f32)
                            .color(text_color),
                    )
                    .selectable(false)
                    .sense(egui::Sense::click()),
                );
                if label.clicked() {
                    actions.push(UiAction::SelectTab(tab.id));
                }
                pressed |= label.is_pointer_button_down_on();

                // Small square site tile, like a favicon.
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                if tab.has_error {
                    ui.painter().circle_filled(icon_rect.center(), 3.5_f32, DANGER);
                } else {
                    ui.painter().rect_filled(
                        icon_rect.shrink(1.0),
                        egui::Rounding::same(2.5),
                        favicon_color,
                    );
                }
            });
        })
        .response;

    if !active && inner.hovered() {
        ui.painter()
            .rect_filled(inner.rect, egui::Rounding::same(7.0), HOVER_OVERLAY);
    }
    (pressed, inner.rect)
}

fn tab_accent(title: &str) -> egui::Color32 {
    let hash = title.bytes().fold(0usize, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as usize)
    });
    TAB_ACCENTS[hash % TAB_ACCENTS.len()]
}

fn truncate_title(title: &str, max_chars: usize) -> String {
    let title = title.trim();
    if title.is_empty() {
        return "New Tab".to_string();
    }
    let mut truncated: String = title.chars().take(max_chars).collect();
    if title.chars().count() > max_chars {
        truncated.push('…');
    }
    truncated
}

fn icon_button(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    tooltip: &str,
    enabled: bool,
    paint: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> egui::Response {
    let response = ui
        .allocate_response(size, egui::Sense::click())
        .on_hover_text(tooltip);
    let rect = response.rect;
    let hovered = enabled && response.hovered();
    let color = if !enabled {
        TEXT_DIM.gamma_multiply(0.4)
    } else if hovered || response.is_pointer_button_down_on() {
        TEXT_PRIMARY
    } else {
        ICON
    };
    let pressed = response.is_pointer_button_down_on();
    if enabled && (hovered || pressed) {
        let box_rect = rect.shrink(1.0);
        ui.painter().rect_filled(
            box_rect,
            egui::Rounding::same(6.0),
            if pressed {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 44)
            } else {
                ICON_HOVER_FILL
            },
        );
        ui.painter().rect_stroke(
            box_rect,
            egui::Rounding::same(6.0),
            egui::Stroke::new(1.0_f32, ICON_HOVER_STROKE),
        );
    }
    paint(ui.painter(), rect, color);
    response
}

fn paint_plus_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let center = rect.center();
    let arm = rect.width().min(rect.height()) * 0.28;
    let stroke = egui::Stroke::new(1.7_f32, color);
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y),
            egui::pos2(center.x + arm, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - arm),
            egui::pos2(center.x, center.y + arm),
        ],
        stroke,
    );
}

fn paint_chevron(painter: &egui::Painter, rect: egui::Rect, forward: bool, color: egui::Color32) {
    let stroke = egui::Stroke::new(2.0_f32, color);
    let top = rect.top() + rect.height() * 0.28;
    let bottom = rect.bottom() - rect.height() * 0.28;
    let mid_y = rect.center().y;
    let left = rect.left() + rect.width() * 0.30;
    let right = rect.left() + rect.width() * 0.70;
    let mid_x = rect.center().x;

    if forward {
        painter.line_segment([egui::pos2(left, top), egui::pos2(mid_x, mid_y)], stroke);
        painter.line_segment([egui::pos2(mid_x, mid_y), egui::pos2(left, bottom)], stroke);
    } else {
        painter.line_segment([egui::pos2(right, top), egui::pos2(mid_x, mid_y)], stroke);
        painter.line_segment(
            [egui::pos2(mid_x, mid_y), egui::pos2(right, bottom)],
            stroke,
        );
    }
}

fn paint_back_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    paint_chevron(painter, rect, false, color);
}

fn paint_forward_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    paint_chevron(painter, rect, true, color);
}

fn paint_reload_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(2.0_f32, color);
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.32).max(6.0);
    let start = 320.0_f32;
    let end = 630.0_f32;
    let segments = 56;
    let points: Vec<egui::Pos2> = (0..=segments)
        .map(|i| {
            let angle = start + (end - start) * (i as f32 / segments as f32);
            let radians = angle.to_radians();
            egui::pos2(
                center.x + radius * radians.cos(),
                center.y + radius * radians.sin(),
            )
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));

    let arc_end = egui::pos2(center.x, center.y - radius);
    let head = (radius * 0.55).clamp(4.0, 7.0);
    let wing = (radius * 0.38).clamp(3.0, 5.0);
    let tip = egui::pos2(arc_end.x + head, arc_end.y);
    let wing_back = head * 0.45;
    painter.line_segment([arc_end, tip], stroke);
    painter.line_segment(
        [tip, egui::pos2(arc_end.x + wing_back, arc_end.y - wing)],
        stroke,
    );
    painter.line_segment(
        [tip, egui::pos2(arc_end.x + wing_back, arc_end.y + wing)],
        stroke,
    );
}

fn paint_x_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    let inner = rect.shrink(4.5);
    painter.line_segment([inner.left_top(), inner.right_bottom()], stroke);
    painter.line_segment([inner.right_top(), inner.left_bottom()], stroke);
}

fn paint_overflow_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let center_y = rect.center().y;
    for x in [0.32, 0.50, 0.68] {
        painter.circle_filled(
            egui::pos2(rect.left() + rect.width() * x, center_y),
            2.0,
            color,
        );
    }
}

// --- macOS-style traffic lights -------------------------------------------

const TRAFFIC_GLYPH: egui::Color32 = egui::Color32::from_rgb(0x4A, 0x2C, 0x2C);

fn paint_close_glyph(painter: &egui::Painter, rect: egui::Rect) {
    let stroke = egui::Stroke::new(1.1_f32, TRAFFIC_GLYPH);
    let inner = rect.shrink(1.5);
    painter.line_segment([inner.left_top(), inner.right_bottom()], stroke);
    painter.line_segment([inner.right_top(), inner.left_bottom()], stroke);
}

fn paint_minimize_glyph(painter: &egui::Painter, rect: egui::Rect) {
    let y = rect.center().y;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 1.5, y),
            egui::pos2(rect.right() - 1.5, y),
        ],
        egui::Stroke::new(1.2_f32, TRAFFIC_GLYPH),
    );
}

fn paint_maximize_glyph(painter: &egui::Painter, rect: egui::Rect) {
    let stroke = egui::Stroke::new(1.1_f32, TRAFFIC_GLYPH);
    let c = rect.center();
    let arm = rect.width() * 0.22;
    painter.line_segment(
        [egui::pos2(c.x - arm, c.y), egui::pos2(c.x + arm, c.y)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(c.x, c.y - arm), egui::pos2(c.x, c.y + arm)],
        stroke,
    );
}

fn traffic_light(
    ui: &mut egui::Ui,
    color: egui::Color32,
    tooltip: &str,
    paint_glyph: fn(&egui::Painter, egui::Rect),
    command: egui::ViewportCommand,
) -> bool {
    let size = egui::vec2(14.0, 14.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = response.on_hover_text(tooltip);
    let center = rect.center();
    let radius = 6.0_f32;
    ui.painter().circle_filled(center, radius, color);
    if response.hovered() || response.is_pointer_button_down_on() {
        paint_glyph(ui.painter(), rect.shrink(4.5));
    }
    if response.clicked() {
        ui.ctx().send_viewport_cmd(command);
    }
    response.is_pointer_button_down_on()
}

fn traffic_lights(ui: &mut egui::Ui) -> bool {
    let mut pressed = false;
    let maximized = ui
        .input(|input| input.viewport().maximized)
        .unwrap_or(false);

    pressed |= traffic_light(
        ui,
        egui::Color32::from_rgb(0xFF, 0x5F, 0x57),
        "Close",
        paint_close_glyph,
        egui::ViewportCommand::Close,
    );
    ui.add_space(7.0);
    pressed |= traffic_light(
        ui,
        egui::Color32::from_rgb(0xFE, 0xBC, 0x2E),
        "Minimize",
        paint_minimize_glyph,
        egui::ViewportCommand::Minimized(true),
    );
    ui.add_space(7.0);
    pressed |= traffic_light(
        ui,
        egui::Color32::from_rgb(0x28, 0xC8, 0x40),
        if maximized { "Zoom" } else { "Maximize" },
        paint_maximize_glyph,
        egui::ViewportCommand::Maximized(!maximized),
    );
    ui.add_space(6.0);
    pressed
}

fn paint_search_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.6_f32, color);
    let center = rect.center() - egui::vec2(1.5, 1.5);
    let radius = rect.width() * 0.30;
    painter.circle_stroke(center, radius, stroke);
    painter.line_segment(
        [
            egui::pos2(center.x + radius * 0.72, center.y + radius * 0.72),
            egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
        ],
        stroke,
    );
}

fn paint_tabs_overview_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    let size = egui::vec2(rect.width() * 0.46, rect.height() * 0.46);
    let back = egui::Rect::from_min_size(
        rect.left_top() + egui::vec2(rect.width() * 0.18, rect.height() * 0.18),
        size,
    );
    let front = egui::Rect::from_min_size(
        rect.left_top() + egui::vec2(rect.width() * 0.36, rect.height() * 0.36),
        size,
    );
    painter.rect_stroke(back, egui::Rounding::same(2.5), stroke);
    painter.rect_filled(front, egui::Rounding::same(2.5), TOOLBAR_BG);
    painter.rect_stroke(front, egui::Rounding::same(2.5), stroke);
}

fn paint_extensions_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let inner = rect.shrink(5.0);
    let gap = 4.0;
    let cell = (inner.width() - gap) / 2.0;
    for row in 0..2 {
        for col in 0..2 {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(
                        inner.left() + col as f32 * (cell + gap),
                        inner.top() + row as f32 * (cell + gap),
                    ),
                    egui::vec2(cell, cell),
                ),
                egui::Rounding::same(2.5),
                color,
            );
        }
    }
}

/// Decode and cache a profile photo. Returns `None` for empty paths,
/// missing files, or undecodable images so callers can fall back to the
/// letter badge.
fn photo_texture(
    ctx: &egui::Context,
    cache: &mut HashMap<String, (SystemTime, egui::TextureHandle)>,
    path: &str,
) -> Option<egui::TextureHandle> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified = metadata.modified().ok()?;
    if let Some((mtime, texture)) = cache.get(path) {
        if *mtime == modified {
            return Some(texture.clone());
        }
    }
    let bytes = std::fs::read(path).ok()?;
    let image = egui_extras::image::load_image_bytes(&bytes).ok()?;
    let texture = ctx.load_texture(path, image, egui::TextureOptions::LINEAR);
    cache.insert(path.to_string(), (modified, texture.clone()));
    Some(texture)
}

/// Center-crop UVs so non-square photos fill the square avatar without
/// stretching.
fn avatar_uv(texture: &egui::TextureHandle) -> egui::Rect {
    let size = texture.size_vec2();
    let (w, h) = (size.x.max(1.0), size.y.max(1.0));
    if w > h {
        let vw = h / w;
        egui::Rect::from_min_max(
            egui::pos2((1.0 - vw) / 2.0, 0.0),
            egui::pos2((1.0 + vw) / 2.0, 1.0),
        )
    } else if h > w {
        let vh = w / h;
        egui::Rect::from_min_max(
            egui::pos2(0.0, (1.0 - vh) / 2.0),
            egui::pos2(1.0, (1.0 + vh) / 2.0),
        )
    } else {
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
    }
}

fn paint_profile_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: egui::Color32,
    letter: &str,
) {
    painter.circle_filled(rect.center(), rect.width() * 0.34, color);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        egui::FontId::new(11.0, egui::FontFamily::Proportional),
        egui::Color32::WHITE,
    );
}

fn star_points(center: egui::Pos2, outer: f32, inner: f32) -> Vec<egui::Pos2> {
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { outer } else { inner };
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            egui::pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

fn paint_star_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32, filled: bool) {
    let center = rect.center();
    let points = star_points(center, rect.width() * 0.42, rect.width() * 0.18);
    if filled {
        painter.add(egui::Shape::convex_polygon(
            points,
            color,
            egui::Stroke::NONE,
        ));
    } else {
        painter.add(egui::Shape::convex_polygon(
            points,
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(1.8_f32, color),
        ));
    }
}

fn bookmark_button(ui: &mut egui::Ui, bookmarked: bool, actions: &mut Vec<UiAction>) {
    if icon_button(
        ui,
        egui::vec2(30.0, 30.0),
        "Bookmark this page (Ctrl+D)",
        true,
        move |painter, rect, color| paint_star_icon(painter, rect, color, bookmarked),
    )
    .clicked()
    {
        actions.push(UiAction::ToggleBookmark);
    }
}

fn menu_item(ui: &mut egui::Ui, label: &str, action: UiAction, actions: &mut Vec<UiAction>) {
    if ui.selectable_label(false, label).clicked() {
        actions.push(action);
        ui.ctx().memory_mut(|mem| mem.close_popup());
    }
}

fn draw_apps_menu(ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
    ui.set_min_width(210.0);
    menu_item(ui, "New tab    Ctrl+T", UiAction::NewTab, actions);
    menu_item(ui, "Reload    Ctrl+R", UiAction::Reload, actions);
    menu_item(ui, "Find in page    Ctrl+F", UiAction::OpenFind, actions);
    menu_item(
        ui,
        "Bookmark this page    Ctrl+D",
        UiAction::ToggleBookmark,
        actions,
    );
    ui.separator();
    menu_item(ui, "Open start page", UiAction::Home, actions);
}

fn apps_button(ui: &mut egui::Ui, tab_id: u64, in_page: bool, actions: &mut Vec<UiAction>) {
    let popup_id = egui::Id::new(("seyrix-apps", tab_id));
    let response = icon_button(
        ui,
        egui::vec2(30.0, 30.0),
        "Apps and tools",
        true,
        paint_extensions_icon,
    );
    if response.clicked() {
        if in_page {
            actions.push(UiAction::ToggleAppsMenu);
        } else {
            ui.ctx().memory_mut(|mem| mem.toggle_popup(popup_id));
        }
    }
    if !in_page {
        egui::popup::popup_below_widget(
            ui,
            popup_id,
            &response,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| draw_apps_menu(ui, actions),
        );
    }
}

#[derive(Clone, Copy)]
enum ProfileMenuIcon {
    Passwords,
    Account,
    Customize,
    Sync,
    SignOut,
    Add,
    Guest,
    Manage,
}

fn profile_accent(index: usize) -> egui::Color32 {
    PROFILE_ACCENTS[index.min(PROFILE_ACCENTS.len() - 1)]
}

fn paint_menu_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    kind: ProfileMenuIcon,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.6_f32, color);
    let center = rect.center();
    let size = rect.width();
    match kind {
        ProfileMenuIcon::Passwords => {
            let key = egui::pos2(rect.left() + size * 0.22, rect.top() + size * 0.22);
            painter.circle_stroke(key, size * 0.14, stroke);
            painter.line_segment(
                [
                    egui::pos2(key.x + size * 0.10, key.y + size * 0.10),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.right() - size * 0.30, rect.bottom() - size * 0.30),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.12),
                ],
                stroke,
            );
        }
        ProfileMenuIcon::Account | ProfileMenuIcon::Guest => {
            painter.circle_stroke(
                egui::pos2(center.x, rect.top() + size * 0.26),
                size * 0.15,
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + size * 0.12, rect.bottom() - size * 0.10),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.10),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + size * 0.28, rect.bottom() - size * 0.10),
                    egui::pos2(rect.left() + size * 0.28, rect.bottom() - size * 0.28),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.right() - size * 0.28, rect.bottom() - size * 0.10),
                    egui::pos2(rect.right() - size * 0.28, rect.bottom() - size * 0.28),
                ],
                stroke,
            );
        }
        ProfileMenuIcon::Customize => {
            for i in 0..3 {
                let y = rect.top() + size * (0.24 + i as f32 * 0.26);
                painter.line_segment(
                    [
                        egui::pos2(rect.left() + size * 0.10, y),
                        egui::pos2(rect.right() - size * 0.10, y),
                    ],
                    stroke,
                );
                painter.circle_filled(
                    egui::pos2(rect.left() + size * (0.22 + i as f32 * 0.24), y),
                    size * 0.08,
                    color,
                );
            }
        }
        ProfileMenuIcon::Sync => paint_reload_icon(painter, rect, color),
        ProfileMenuIcon::SignOut => {
            painter.line_segment(
                [
                    egui::pos2(rect.left() + size * 0.12, rect.top() + size * 0.12),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.right() - size * 0.30, rect.bottom() - size * 0.30),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.30),
                    egui::pos2(rect.right() - size * 0.12, rect.bottom() - size * 0.12),
                ],
                stroke,
            );
        }
        ProfileMenuIcon::Add => {
            painter.line_segment(
                [
                    egui::pos2(center.x - size * 0.24, center.y),
                    egui::pos2(center.x + size * 0.24, center.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y - size * 0.24),
                    egui::pos2(center.x, center.y + size * 0.24),
                ],
                stroke,
            );
        }
        ProfileMenuIcon::Manage => {
            for row in 0..2 {
                for col in 0..2 {
                    let cell = egui::Rect::from_min_size(
                        egui::pos2(
                            rect.left() + size * (0.14 + col as f32 * 0.38),
                            rect.top() + size * (0.14 + row as f32 * 0.38),
                        ),
                        egui::vec2(size * 0.24, size * 0.24),
                    );
                    painter.rect_stroke(cell, egui::Rounding::same(1.0), stroke);
                }
            }
        }
    }
}

fn profile_menu_item(
    ui: &mut egui::Ui,
    icon: ProfileMenuIcon,
    label: &str,
    action: UiAction,
    actions: &mut Vec<UiAction>,
) {
    let mut clicked = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        paint_menu_icon(ui.painter(), rect, icon, TEXT_DIM.gamma_multiply(0.9));
        clicked = ui.selectable_label(false, label).clicked();
    });
    if clicked {
        actions.push(action);
        ui.ctx().memory_mut(|mem| mem.close_popup());
    }
}

fn draw_profile_menu(ui: &mut egui::Ui, profile: &Profile, actions: &mut Vec<UiAction>) {
    ui.set_min_width(270.0);
    let header = ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
        paint_profile_icon(
            ui.painter(),
            rect,
            profile_accent(profile.accent),
            &profile.badge(),
        );
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(&profile.name).strong());
            ui.label(
                egui::RichText::new(if profile.is_guest() {
                    "Guest profile · temporary session"
                } else if profile.email.is_empty() {
                    "Local profile · click to sync with Google"
                } else {
                    "Linked with Google"
                })
                .small()
                .color(TEXT_DIM),
            );
        });
    });
    // Clicking the profile header (avatar + name) starts Google sign-in so
    // the profile syncs with the account.
    let header_response = ui.interact(
        header.response.rect,
        ui.id().with("profile-header"),
        egui::Sense::click(),
    );
    if header_response.hovered() {
        ui.painter().rect_filled(
            header.response.rect,
            egui::Rounding::same(8.0),
            egui::Color32::from_white_alpha(10),
        );
    }
    if header_response.clicked() {
        actions.push(UiAction::GoogleSignIn);
        ui.ctx().memory_mut(|mem| mem.close_popup());
    }
    ui.separator();

    profile_menu_item(
        ui,
        ProfileMenuIcon::Passwords,
        "Passwords and autofill",
        UiAction::OpenPasswordsAutofill,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::Account,
        "Manage your Seyrix Account",
        UiAction::OpenAccountOverview,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::Customize,
        "Customize profile",
        UiAction::CustomizeProfile,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::Sync,
        "Your account in Seyrix",
        UiAction::OpenAccountSync,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::SignOut,
        "Sign out of Seyrix",
        UiAction::SignOutProfile,
        actions,
    );

    ui.separator();
    profile_menu_item(
        ui,
        ProfileMenuIcon::Add,
        "Add Seyrix profile",
        UiAction::AddProfile,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::Guest,
        "Open Guest profile",
        UiAction::OpenGuestProfile,
        actions,
    );
    profile_menu_item(
        ui,
        ProfileMenuIcon::Manage,
        "Manage Seyrix profiles",
        UiAction::ManageProfiles,
        actions,
    );
}

fn profile_button(
    ui: &mut egui::Ui,
    tab_id: u64,
    profile: &Profile,
    photo: Option<&egui::TextureHandle>,
    in_page: bool,
    actions: &mut Vec<UiAction>,
) {
    let popup_id = egui::Id::new(("seyrix-profile", tab_id));
    let response = if let Some(texture) = photo {
        let size = egui::vec2(30.0, 30.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let response = response.on_hover_text("Profile");
        if response.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(2.0), egui::Rounding::same(6.0), TOOLBAR_BG_2);
        }
        ui.put(
            rect,
            egui::Image::from_texture((texture.id(), texture.size_vec2()))
                .fit_to_exact_size(rect.size())
                .uv(avatar_uv(texture))
                .rounding(egui::Rounding::same(999.0))
                .sense(egui::Sense::hover()),
        );
        response
    } else {
        let color = profile_accent(profile.accent);
        let badge = profile.badge();
        icon_button(
            ui,
            egui::vec2(30.0, 30.0),
            "Profile",
            true,
            move |painter, rect, _| paint_profile_icon(painter, rect, color, badge.as_str()),
        )
    };
    if response.clicked() {
        if in_page {
            actions.push(UiAction::ToggleProfileMenu);
        } else {
            ui.ctx().memory_mut(|mem| mem.toggle_popup(popup_id));
        }
    }
    if !in_page {
        egui::popup::popup_below_widget(
            ui,
            popup_id,
            &response,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| draw_profile_menu(ui, profile, actions),
        );
    }
}

fn draw_profile_windows(
    ctx: &egui::Context,
    store: &ProfileStore,
    google: &crate::google::GoogleStore,
    profile_ui: &mut ProfileUiState,
    actions: &mut Vec<UiAction>,
) {
    let profile = store.active_profile();
    draw_passwords_window(ctx, profile_ui);
    draw_account_window(ctx, &profile, google, profile_ui, actions);
    draw_sync_window(ctx, &profile, profile_ui, actions);
    draw_customize_window(ctx, &profile, profile_ui, actions);
    draw_manage_window(ctx, store, profile_ui, actions);
}

fn draw_browser_windows(
    ctx: &egui::Context,
    history: &[HistoryEntry],
    downloads: &[DownloadItem],
    extensions: &[crate::extensions::InstalledExtension],
    installing_extensions: &HashSet<String>,
    browser_ui: &mut BrowserUiState,
    actions: &mut Vec<UiAction>,
) {
    draw_history_window(ctx, history, browser_ui, actions);
    draw_downloads_window(ctx, downloads, browser_ui);
    draw_extensions_window(ctx, extensions, installing_extensions, browser_ui, actions);
    draw_clear_window(ctx, browser_ui, actions);
}

fn draw_history_window(
    ctx: &egui::Context,
    history: &[HistoryEntry],
    browser_ui: &mut BrowserUiState,
    actions: &mut Vec<UiAction>,
) {
    if !browser_ui.history_open {
        return;
    }
    egui::Window::new("History")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(true)
        .default_size(egui::vec2(560.0, 460.0))
        .show(ctx, |ui| {
            ui.set_min_width(480.0);
            window_heading(
                ui,
                "History",
                Some(&format!(
                    "{} entr{}",
                    history.len(),
                    if history.len() == 1 { "y" } else { "ies" }
                )),
            );
            if history.is_empty() {
                empty_state(ui, "No history yet", "Pages you visit will appear here.");
            } else {
                egui::ScrollArea::vertical()
                    .max_height(340.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in history {
                            let title = if entry.title.trim().is_empty() {
                                &entry.url
                            } else {
                                &entry.title
                            };
                            row_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let clicked = ui
                                    .add(
                                        egui::Label::new(
                                            egui::RichText::new(title).strong().color(TEXT_PRIMARY),
                                        )
                                        .sense(egui::Sense::click()),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked();
                                if clicked {
                                    actions.push(UiAction::OpenHistoryEntry(entry.url.clone()));
                                    browser_ui.history_open = false;
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&entry.url).small().color(TEXT_DIM),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.add_space(6.0);
                        }
                    });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(secondary_button("Clear history")).clicked() {
                    actions.push(UiAction::ClearHistory);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(primary_button("Done")).clicked() {
                        browser_ui.history_open = false;
                    }
                });
            });
        });
}

fn draw_downloads_window(
    ctx: &egui::Context,
    downloads: &[DownloadItem],
    browser_ui: &mut BrowserUiState,
) {
    if !browser_ui.downloads_open {
        return;
    }
    egui::Window::new("Downloads")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(true)
        .default_size(egui::vec2(540.0, 430.0))
        .show(ctx, |ui| {
            ui.set_min_width(450.0);
            window_heading(
                ui,
                "Downloads",
                Some(&format!(
                    "{} item{}",
                    downloads.len(),
                    if downloads.len() == 1 { "" } else { "s" }
                )),
            );
            if downloads.is_empty() {
                empty_state(
                    ui,
                    "No downloads yet",
                    "Files you download will appear here.",
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(310.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for download in downloads {
                            row_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(&download.name)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {}",
                                        download.status, download.url
                                    ))
                                    .small()
                                    .color(TEXT_DIM),
                                );
                                if !download.path.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&download.path)
                                                .small()
                                                .color(TEXT_DIM),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                            ui.add_space(6.0);
                        }
                    });
            }
            if dialog_footer(ui, "Done") {
                browser_ui.downloads_open = false;
            }
        });
}

fn draw_extensions_window(
    ctx: &egui::Context,
    extensions: &[crate::extensions::InstalledExtension],
    installing_extensions: &HashSet<String>,
    browser_ui: &mut BrowserUiState,
    actions: &mut Vec<UiAction>,
) {
    if !browser_ui.extensions_open {
        return;
    }
    egui::Window::new("Extensions")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(true)
        .default_size(egui::vec2(560.0, 430.0))
        .show(ctx, |ui| {
            ui.set_min_width(470.0);
            window_heading(
                ui,
                "Extensions",
                Some(&format!(
                    "{} installed · WebView2 browser extensions",
                    extensions.len()
                )),
            );
            if let Some(notice) = &browser_ui.notice {
                ui.label(egui::RichText::new(notice).small().color(GOOD));
                ui.add_space(8.0);
            }
            ui.label(
                egui::RichText::new("Add from Chrome Web Store")
                    .size(12.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.add_space(4.0);
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut browser_ui.extension_store_input)
                            .hint_text("Store link or extension ID")
                            .desired_width(310.0),
                    );
                    let submit =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.add(primary_button("Install")).clicked() || submit)
                        && !browser_ui.extension_store_input.trim().is_empty()
                    {
                        let value = browser_ui.extension_store_input.trim().to_string();
                        browser_ui.extension_store_input.clear();
                        actions.push(UiAction::InstallExtensionFromStore(value));
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(secondary_button("Open Chrome Web Store")).clicked() {
                    actions.push(UiAction::OpenChromeWebStore);
                }
                ui.label(
                    egui::RichText::new("Store pages show an 'Add to Seyrix' button.")
                        .small()
                        .color(TEXT_DIM),
                );
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for entry in crate::extensions::CATALOG {
                        let installed = extensions.iter().find(|item| item.id == entry.id);
                        let installing = installing_extensions.contains(entry.id);
                        row_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(entry.name)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    if !entry.description.is_empty() {
                                        ui.label(
                                            egui::RichText::new(entry.description)
                                                .small()
                                                .color(TEXT_DIM),
                                        );
                                    }
                                    ui.label(
                                        egui::RichText::new(entry.id).small().color(TEXT_DIM),
                                    );
                                    if let Some(installed) = installed {
                                        let mut details = format!(
                                            "Installed from {}",
                                            installed.path.display()
                                        );
                                        if !installed.version.is_empty() {
                                            details =
                                                format!("v{} · {}", installed.version, details);
                                        }
                                        ui.label(
                                            egui::RichText::new(details).small().color(GOOD),
                                        );
                                    }
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if installed.is_some() {
                                            ui.label(
                                                egui::RichText::new("Installed")
                                                    .small()
                                                    .color(GOOD),
                                            );
                                        } else if installing {
                                            ui.add_enabled(
                                                false,
                                                egui::Button::new("Installing…"),
                                            );
                                        } else if ui.add(primary_button("Install")).clicked() {
                                            actions.push(UiAction::InstallExtension(
                                                entry.id.to_string(),
                                            ));
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(6.0);
                    }

                    let extra: Vec<_> = extensions
                        .iter()
                        .filter(|item| {
                            !crate::extensions::CATALOG
                                .iter()
                                .any(|entry| entry.id == item.id)
                        })
                        .collect();
                    if !extra.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Other installed extensions")
                                .small()
                                .strong()
                                .color(TEXT_DIM),
                        );
                        for item in extra {
                            row_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(&item.name)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        if !item.description.is_empty() {
                                            ui.label(
                                                egui::RichText::new(&item.description)
                                                    .small()
                                                    .color(TEXT_DIM),
                                            );
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format!(
                                                    "{} · {}",
                                                    item.id,
                                                    item.path.display()
                                                ))
                                                .small()
                                                .color(TEXT_DIM),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new("Installed")
                                                    .small()
                                                    .color(GOOD),
                                            );
                                        },
                                    );
                                });
                            });
                            ui.add_space(6.0);
                        }
                    }
                });
            if dialog_footer(ui, "Done") {
                browser_ui.extensions_open = false;
            }
        });
}

fn draw_clear_window(
    ctx: &egui::Context,
    browser_ui: &mut BrowserUiState,
    actions: &mut Vec<UiAction>,
) {
    if !browser_ui.clear_open {
        return;
    }
    egui::Window::new("Delete browsing data")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            window_heading(
                ui,
                "Delete browsing data",
                Some("Choose what to remove from this profile."),
            );
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.checkbox(&mut browser_ui.clear_history, "Browsing history");
                ui.checkbox(&mut browser_ui.clear_downloads, "Download history");
                ui.checkbox(&mut browser_ui.clear_bookmarks, "Bookmarks");
                ui.checkbox(
                    &mut browser_ui.clear_cookies_cache,
                    "Cookies and cached images/files",
                );
            });
            ui.add_space(10.0);
            if let Some(notice) = &browser_ui.notice {
                ui.label(egui::RichText::new(notice).small().color(GOOD));
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                if ui
                    .add(
                        secondary_button("Clear data")
                            .fill(egui::Color32::from_rgb(90, 44, 44))
                            .stroke(egui::Stroke::new(1.0_f32, DANGER.gamma_multiply(0.6))),
                    )
                    .clicked()
                {
                    actions.push(UiAction::ClearBrowsingData {
                        history: browser_ui.clear_history,
                        downloads: browser_ui.clear_downloads,
                        bookmarks: browser_ui.clear_bookmarks,
                        cookies_cache: browser_ui.clear_cookies_cache,
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(primary_button("Cancel")).clicked() {
                        browser_ui.clear_open = false;
                    }
                });
            });
        });
}

fn draw_passwords_window(ctx: &egui::Context, profile_ui: &mut ProfileUiState) {
    if !profile_ui.passwords_open {
        return;
    }
    egui::Window::new("Passwords & Autofill")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            window_heading(
                ui,
                "Passwords & Autofill",
                Some("Seyrix saves your passwords for this profile."),
            );
            empty_state(
                ui,
                "No saved passwords yet",
                "Seyrix can offer to save passwords on supported sites.",
            );
            ui.add_space(10.0);
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.checkbox(&mut profile_ui.save_passwords, "Offer to save passwords");
                ui.checkbox(&mut profile_ui.autofill, "Autofill forms and passwords");
            });
            if dialog_footer(ui, "Done") {
                profile_ui.passwords_open = false;
            }
        });
}

fn draw_account_window(
    ctx: &egui::Context,
    profile: &Profile,
    google: &crate::google::GoogleStore,
    profile_ui: &mut ProfileUiState,
    actions: &mut Vec<UiAction>,
) {
    if !profile_ui.account_open {
        return;
    }
    egui::Window::new("Seyrix Account")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_width(390.0);
            window_heading(ui, "Seyrix Account", Some("Profile and Google connection."));
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::hover());
                    paint_profile_icon(
                        ui.painter(),
                        rect,
                        profile_accent(profile.accent),
                        &profile.badge(),
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(&profile.name)
                                .strong()
                                .size(16.0)
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            egui::RichText::new(if profile.is_guest() {
                                "Guest profile · temporary session"
                            } else {
                                "Local profile · not signed in"
                            })
                            .small()
                            .color(TEXT_DIM),
                        );
                    });
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(secondary_button("Customize profile")).clicked() {
                    actions.push(UiAction::CustomizeProfile);
                    profile_ui.account_open = false;
                }
                if ui.add(secondary_button("Manage profiles")).clicked() {
                    actions.push(UiAction::ManageProfiles);
                    profile_ui.account_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(secondary_button("Sign out")).clicked() {
                        actions.push(UiAction::SignOutProfile);
                        profile_ui.account_open = false;
                    }
                });
            });
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new("GOOGLE ACCOUNT")
                    .size(11.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.add_space(5.0);
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if !profile.email.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("Connected: {}", profile.email))
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Your Google name and photo sync to this profile.",
                        )
                        .small()
                        .color(TEXT_DIM),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Paste an OAuth client ID from Google Cloud Console (Desktop app), then sign in.",
                        )
                        .small()
                        .color(TEXT_DIM),
                    );
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Client ID").small().color(TEXT_DIM));
                    ui.add(
                        egui::TextEdit::singleline(&mut profile_ui.google_client_id)
                            .desired_width(f32::INFINITY)
                            .hint_text("xxxx.apps.googleusercontent.com"),
                    );
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Client secret").small().color(TEXT_DIM));
                    ui.add(
                        egui::TextEdit::singleline(&mut profile_ui.google_client_secret)
                            .desired_width(f32::INFINITY)
                            .password(true)
                            .hint_text("GOCSPX-…"),
                    );
                }
                ui.add_space(8.0);
                let sign_in_label = if profile_ui.google_busy {
                    "Waiting for browser sign-in…"
                } else if profile.email.is_empty() {
                    "Connect Google account"
                } else {
                    "Reconnect Google account"
                };
                if ui
                    .add_enabled(
                        !profile_ui.google_busy,
                        primary_button(sign_in_label),
                    )
                    .clicked()
                {
                    actions.push(UiAction::ConnectGoogle {
                        client_id: profile_ui.google_client_id.trim().to_string(),
                        client_secret: profile_ui.google_client_secret.trim().to_string(),
                    });
                }
            });
            let _ = google;
            if dialog_footer(ui, "Done") {
                profile_ui.account_open = false;
            }
        });
}

fn draw_sync_window(
    ctx: &egui::Context,
    profile: &Profile,
    profile_ui: &mut ProfileUiState,
    actions: &mut Vec<UiAction>,
) {
    if !profile_ui.sync_open {
        return;
    }
    egui::Window::new("Your account in Seyrix")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_width(390.0);
            window_heading(
                ui,
                "Account & sync",
                Some("Sync is not configured for this build; profile data stays on this device."),
            );
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let rows = [
                    ("Profile", profile.name.clone()),
                    ("Profile ID", profile.id.to_string()),
                    (
                        "Session",
                        if profile.is_guest() { "Guest" } else { "Local" }.to_string(),
                    ),
                ];
                for (index, (label, value)) in rows.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(*label).small().color(TEXT_DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(value).strong().color(TEXT_PRIMARY));
                        });
                    });
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(secondary_button("Manage profiles")).clicked() {
                    actions.push(UiAction::ManageProfiles);
                    profile_ui.sync_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(secondary_button("Sign out")).clicked() {
                        actions.push(UiAction::SignOutProfile);
                        profile_ui.sync_open = false;
                    }
                });
            });
            if dialog_footer(ui, "Done") {
                profile_ui.sync_open = false;
            }
        });
}

fn draw_customize_window(
    ctx: &egui::Context,
    profile: &Profile,
    profile_ui: &mut ProfileUiState,
    actions: &mut Vec<UiAction>,
) {
    if !profile_ui.customize_open {
        return;
    }
    egui::Window::new("Customize profile")
        .collapsible(false)
        .frame(window_frame(ctx))
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            window_heading(
                ui,
                "Customize profile",
                Some(&format!("Changes apply to {}.", profile.name)),
            );
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Profile name").small().color(TEXT_DIM));
                        ui.add(
                            egui::TextEdit::singleline(&mut profile_ui.customize_name)
                                .desired_width(150.0),
                        );
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Avatar letter").small().color(TEXT_DIM));
                        ui.add(
                            egui::TextEdit::singleline(&mut profile_ui.customize_avatar)
                                .desired_width(70.0)
                                .char_limit(2),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Photo").small().color(TEXT_DIM));
                let preview_path = profile_ui.customize_photo.clone();
                let preview = photo_texture(ctx, &mut profile_ui.photo_textures, &preview_path);
                ui.horizontal(|ui| {
                    if let Some(texture) = preview {
                        ui.put(
                            egui::Rect::from_min_size(ui.cursor().min, egui::vec2(36.0, 36.0)),
                            egui::Image::from_texture((texture.id(), texture.size_vec2()))
                                .fit_to_exact_size(egui::vec2(36.0, 36.0))
                                .uv(avatar_uv(&texture))
                                .rounding(egui::Rounding::same(999.0))
                                .sense(egui::Sense::hover()),
                        );
                        ui.add_space(36.0);
                    } else {
                        ui.label(egui::RichText::new("No photo").small().color(TEXT_DIM));
                    }
                    if ui.add(secondary_button("Choose photo…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                            .pick_file()
                        {
                            profile_ui.customize_photo = path.display().to_string();
                        }
                    }
                    if !profile_ui.customize_photo.trim().is_empty()
                        && ui.add(secondary_button("Remove photo")).clicked()
                    {
                        profile_ui.customize_photo.clear();
                    }
                });
                if !profile_ui.customize_photo.trim().is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&profile_ui.customize_photo)
                                .monospace()
                                .small()
                                .color(TEXT_DIM),
                        )
                        .truncate(),
                    );
                }
            });
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("ACCENT COLOR")
                    .size(11.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                for (index, color) in PROFILE_ACCENTS.iter().enumerate() {
                    let selected = profile_ui.customize_accent == index;
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
                    let center = rect.center();
                    if selected {
                        ui.painter().circle_stroke(
                            center,
                            13.0,
                            egui::Stroke::new(2.0_f32, TEXT_PRIMARY),
                        );
                    }
                    let radius = if response.hovered() { 11.5 } else { 10.0 };
                    ui.painter().circle_filled(center, radius, *color);
                    if response.on_hover_text(format!("Accent {}", index + 1)).clicked() {
                        profile_ui.customize_accent = index;
                    }
                }
            });
            ui.add_space(14.0);
            let can_edit = !profile.is_guest();
            ui.horizontal(|ui| {
                if ui.add_enabled(can_edit, primary_button("Save")).clicked() {
                    actions.push(UiAction::UpdateProfile {
                        id: profile.id,
                        name: profile_ui.customize_name.trim().to_string(),
                        avatar: profile_ui.customize_avatar.trim().to_string(),
                        accent: profile_ui.customize_accent,
                        photo: profile_ui.customize_photo.trim().to_string(),
                    });
                    profile_ui.customize_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(secondary_button("Cancel")).clicked() {
                        profile_ui.customize_open = false;
                    }
                });
            });
        });
}

fn draw_manage_window(
    ctx: &egui::Context,
    store: &ProfileStore,
    profile_ui: &mut ProfileUiState,
    actions: &mut Vec<UiAction>,
) {
    if !profile_ui.manage_open {
        return;
    }
    egui::Window::new("Manage Seyrix profiles")
        .collapsible(false)
        .frame(window_frame(ctx))
        .default_size(egui::vec2(520.0, 470.0))
        .show(ctx, |ui| {
            ui.set_min_width(480.0);
            window_heading(
                ui,
                "Manage profiles",
                Some("Each profile keeps its own bookmarks and shortcuts."),
            );
            if let Some(notice) = &profile_ui.notice {
                ui.label(egui::RichText::new(notice).small().color(GOOD));
                ui.add_space(8.0);
            }

            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("New profile").small().color(TEXT_DIM));
                    ui.add(
                        egui::TextEdit::singleline(&mut profile_ui.new_profile_name)
                            .desired_width(200.0)
                            .hint_text("Profile name"),
                    );
                    if ui.add(primary_button("Add")).clicked() {
                        let name = profile_ui.new_profile_name.trim().to_string();
                        if !name.is_empty() {
                            actions.push(UiAction::CreateProfile(name));
                            profile_ui.new_profile_name.clear();
                        }
                    }
                });
            });

            if let Some(rename_id) = profile_ui.rename_id {
                ui.add_space(8.0);
                row_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Rename").small().color(TEXT_DIM));
                        ui.add(
                            egui::TextEdit::singleline(&mut profile_ui.rename_text)
                                .desired_width(200.0),
                        );
                        if ui.add(primary_button("Save")).clicked() {
                            let name = profile_ui.rename_text.trim().to_string();
                            if !name.is_empty() {
                                actions.push(UiAction::RenameProfile(rename_id, name));
                            }
                            profile_ui.rename_id = None;
                        }
                        if ui.add(secondary_button("Cancel")).clicked() {
                            profile_ui.rename_id = None;
                        }
                    });
                });
            }

            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("PROFILES")
                    .size(11.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(230.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for profile in &store.profiles {
                        let active = !store.is_guest() && store.active_id == profile.id;
                        row_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(28.0, 28.0),
                                    egui::Sense::hover(),
                                );
                                paint_profile_icon(
                                    ui.painter(),
                                    rect,
                                    profile_accent(profile.accent),
                                    &profile.badge(),
                                );
                                ui.add_space(2.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&profile.name)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Accent {} · {}",
                                            profile.accent + 1,
                                            if profile.is_guest() { "Guest" } else { "Local" }
                                        ))
                                        .small()
                                        .color(TEXT_DIM),
                                    );
                                });
                                if active {
                                    let badge = egui::Frame::none()
                                        .fill(ACCENT_SOFT)
                                        .rounding(egui::Rounding::same(5.0))
                                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new("Active")
                                                    .size(11.0)
                                                    .color(ACCENT),
                                            );
                                        });
                                    let _ = badge;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                store.profiles.len() > 1,
                                                egui::Button::new("Remove")
                                                    .min_size(egui::vec2(64.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            actions.push(UiAction::RemoveProfile(profile.id));
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new("Rename")
                                                    .min_size(egui::vec2(64.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            profile_ui.rename_id = Some(profile.id);
                                            profile_ui.rename_text = profile.name.clone();
                                        }
                                        if ui
                                            .add_enabled(
                                                !active,
                                                egui::Button::new("Switch")
                                                    .min_size(egui::vec2(64.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            actions.push(UiAction::SelectProfile(profile.id));
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(6.0);
                    }
                });

            ui.add_space(6.0);
            row_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Guest profile")
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            egui::RichText::new("Temporary · isolated bookmarks")
                                .small()
                                .color(TEXT_DIM),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !store.is_guest(),
                                secondary_button("Open Guest")
                                    .min_size(egui::vec2(104.0, 28.0)),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::OpenGuestProfile);
                        }
                    });
                });
            });

            if dialog_footer(ui, "Done") {
                profile_ui.manage_open = false;
            }
        });
}

fn nav_button(ui: &mut egui::Ui, enabled: bool, forward: bool, actions: &mut Vec<UiAction>) {
    let tooltip = if forward { "Forward" } else { "Back" };
    let response = icon_button(
        ui,
        egui::vec2(30.0, 30.0),
        tooltip,
        enabled,
        move |painter, rect, color| {
            if forward {
                paint_forward_icon(painter, rect, color);
            } else {
                paint_back_icon(painter, rect, color);
            }
        },
    );
    if enabled && response.clicked() {
        actions.push(if forward {
            UiAction::Forward
        } else {
            UiAction::Back
        });
    }
}

fn reload_stop_button(ui: &mut egui::Ui, loading: bool, actions: &mut Vec<UiAction>) {
    let response = icon_button(
        ui,
        egui::vec2(30.0, 30.0),
        if loading {
            "Stop loading"
        } else {
            "Reload the page (Ctrl+R)"
        },
        true,
        move |painter, rect, color| {
            if loading {
                paint_x_icon(painter, rect, color);
            } else {
                paint_reload_icon(painter, rect, color);
            }
        },
    );
    if response.clicked() {
        actions.push(if loading {
            UiAction::Stop
        } else {
            UiAction::Reload
        });
    }
}

fn draw_overflow_menu(ui: &mut egui::Ui, bookmarks: &[Bookmark], actions: &mut Vec<UiAction>) {
    ui.set_min_width(230.0);
    menu_item(ui, "New tab    Ctrl+T", UiAction::NewTab, actions);
    menu_item(ui, "Reload    Ctrl+R", UiAction::Reload, actions);
    menu_item(ui, "Find in page    Ctrl+F", UiAction::OpenFind, actions);
    menu_item(ui, "Customize Seyrix", UiAction::CustomizeNewTab, actions);

    ui.separator();
    menu_item(ui, "History", UiAction::OpenHistory, actions);
    menu_item(ui, "Downloads", UiAction::OpenDownloads, actions);
    menu_item(ui, "Settings", UiAction::OpenSettings, actions);
    menu_item(ui, "Extensions", UiAction::OpenExtensions, actions);
    menu_item(
        ui,
        "Delete browsing data",
        UiAction::OpenClearBrowsingData,
        actions,
    );

    ui.separator();
    ui.label(
        egui::RichText::new("Bookmarks")
            .small()
            .strong()
            .color(TEXT_DIM),
    );
    draw_bookmark_menu(ui, bookmarks, actions);
}

fn overflow_button(
    ui: &mut egui::Ui,
    tab_id: u64,
    bookmarks: &[Bookmark],
    browser_menu_in_page: bool,
    actions: &mut Vec<UiAction>,
) {
    let popup_id = egui::Id::new(("seyrix-overflow", tab_id));
    let response = icon_button(
        ui,
        egui::vec2(30.0, 30.0),
        "Browser menu",
        true,
        paint_overflow_icon,
    );
    if response.clicked() {
        if browser_menu_in_page {
            actions.push(UiAction::ToggleBrowserMenu);
        } else {
            ui.ctx().memory_mut(|mem| mem.toggle_popup(popup_id));
        }
    }
    if !browser_menu_in_page {
        egui::popup::popup_below_widget(
            ui,
            popup_id,
            &response,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| draw_overflow_menu(ui, bookmarks, actions),
        );
    }
}

fn draw_toolbar_row(
    ui: &mut egui::Ui,
    tab: &mut TabState,
    bookmarks: &[Bookmark],
    _find: &FindState,
    profiles: &ProfileStore,
    profile_photo: Option<&egui::TextureHandle>,
    browser_menu_in_page: bool,
    address_id: egui::Id,
    actions: &mut Vec<UiAction>,
    focus_parent: &mut bool,
) {
    ui.horizontal(|ui| {
        nav_button(ui, tab.can_go_back(), false, actions);
        nav_button(ui, tab.can_go_forward(), true, actions);
        let loading = tab.loading;
        let profile = profiles.active_profile();

        let current_url = tab.current_url();
        let bookmarkable = current_url.is_some_and(|url| !crate::pages::is_start_page(url));
        let bookmarked = bookmarkable
            && current_url.is_some_and(|url| {
                bookmarks
                    .iter()
                    .any(|bookmark| bookmark.url.as_str() == url)
            });

        let address_focused = ui.ctx().memory(|memory| memory.focused()) == Some(address_id);
        let has_address_text = !tab.address_input.is_empty();
        let right_width = 4.0 * 30.0 + 3.0 * ui.spacing().item_spacing.x + 10.0;
        let frame_width = (ui.available_width() - right_width - 8.0).max(180.0);
        let field_button_width = 30.0;
        let clear_width = if has_address_text { 20.0 } else { 0.0 };
        let edit_width = (frame_width - 26.0 - field_button_width - clear_width - 18.0).max(70.0);

        let field = egui::Frame::none()
            .fill(SURFACE)
            .stroke(egui::Stroke::new(
                1.0_f32,
                if address_focused { ACCENT } else { BORDER_SOFT },
            ))
            .rounding(egui::Rounding::same(9.0))
            .inner_margin(egui::Margin::symmetric(10.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (search_rect, _) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    paint_search_icon(ui.painter(), search_rect, TEXT_DIM);

                    let edit_response = ui.add_sized(
                        [edit_width, 26.0],
                        egui::TextEdit::singleline(&mut tab.address_input)
                            .id(address_id)
                            .hint_text("Search or enter address")
                            .frame(false)
                            .margin(egui::Margin::symmetric(5.0, 6.0)),
                    );

                    if edit_response.gained_focus() || edit_response.clicked() {
                        *focus_parent = true;
                    }
                    if edit_response.gained_focus() {
                        select_all_address(ui.ctx(), address_id, &tab.address_input);
                    }

                    let entered = edit_response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    // Keep a visible affordance even if the TextEdit does not surrender
                    // focus on this platform/IME combination.
                    let enter_on_focused = edit_response.has_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if entered || enter_on_focused {
                        if !tab.address_input.trim().is_empty() {
                            actions.push(UiAction::Navigate(tab.address_input.clone()));
                        }
                    }

                    if has_address_text && (address_focused || edit_response.has_focus()) {
                        if icon_button(
                            ui,
                            egui::vec2(20.0, 20.0),
                            "Clear address",
                            true,
                            paint_x_icon,
                        )
                        .clicked()
                        {
                            tab.address_input.clear();
                        }
                    }

                    // Safari keeps reload/stop at the trailing edge of the
                    // unified address/search field.
                    reload_stop_button(ui, loading, actions);
                });
            });

        if address_focused {
            // Thin macOS-style focus ring around the field.
            ui.painter().rect_stroke(
                field.response.rect.expand(1.5),
                egui::Rounding::same(11.0),
                egui::Stroke::new(3.0_f32, egui::Color32::from_rgba_unmultiplied(10, 132, 255, 56)),
            );
        }

        ui.add_space(2.0);
        bookmark_button(ui, bookmarked, actions);
        apps_button(ui, tab.id, browser_menu_in_page, actions);
        profile_button(
            ui,
            tab.id,
            &profile,
            profile_photo,
            browser_menu_in_page,
            actions,
        );
        overflow_button(ui, tab.id, bookmarks, browser_menu_in_page, actions);
    });

    if !bookmarks.is_empty() {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if browser_menu_in_page {
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new("All Bookmarks")
                            .small()
                            .color(TEXT_DIM.gamma_multiply(0.9)),
                    ))
                    .clicked()
                {
                    actions.push(UiAction::ToggleBrowserMenu);
                }
            } else {
                ui.menu_button(
                    egui::RichText::new("All Bookmarks")
                        .small()
                        .color(TEXT_DIM.gamma_multiply(0.9)),
                    |ui| draw_bookmark_menu(ui, bookmarks, actions),
                );
            }
        });
    }
}

fn draw_bookmark_menu(ui: &mut egui::Ui, bookmarks: &[Bookmark], actions: &mut Vec<UiAction>) {
    ui.set_min_width(220.0);
    if bookmarks.is_empty() {
        ui.label(egui::RichText::new("No bookmarks yet").color(TEXT_DIM));
        ui.label(
            egui::RichText::new("Press Ctrl+D on a page to save it.")
                .small()
                .color(TEXT_DIM),
        );
        return;
    }

    for bookmark in bookmarks {
        ui.horizontal(|ui| {
            let title = if bookmark.title.trim().is_empty() {
                bookmark.url.as_str()
            } else {
                bookmark.title.as_str()
            };
            if ui
                .selectable_label(false, truncate_title(title, 28))
                .on_hover_text(&bookmark.url)
                .clicked()
            {
                actions.push(UiAction::OpenBookmark(bookmark.url.clone()));
                ui.close_menu();
                ui.ctx().memory_mut(|mem| mem.close_popup());
            }
            if ui
                .small_button("×")
                .on_hover_text("Remove bookmark")
                .clicked()
            {
                actions.push(UiAction::RemoveBookmark(bookmark.url.clone()));
            }
        });
    }
}

fn find_count_label(find: &FindState) -> String {
    match (find.count, find.index) {
        (Some(count), Some(index)) if count > 0 => format!("{} of {}", index + 1, count),
        (Some(0), _) => "No matches".to_string(),
        (Some(count), _) => format!("{count} matches"),
        (None, _) if find.pending => "…".to_string(),
        _ => String::new(),
    }
}

fn draw_find_bar(
    ui: &mut egui::Ui,
    find: &mut FindState,
    find_id: egui::Id,
    actions: &mut Vec<UiAction>,
) {
    let count_label = find_count_label(find);
    let no_matches = find.count == Some(0);
    let can_step = find.count.unwrap_or(0) > 0;

    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 4.0))
        .shadow(egui::Shadow {
            offset: egui::vec2(0.0, 6.0),
            blur: 18.0,
            spread: 0.0,
            color: egui::Color32::from_black_alpha(90),
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (search_rect, _) =
                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                paint_search_icon(ui.painter(), search_rect, TEXT_DIM);

                let badge_width = if count_label.is_empty() { 0.0 } else { 78.0 };
                let width = (ui.available_width() - 132.0 - badge_width).max(120.0);
                let response = ui.add_sized(
                    [width, 26.0],
                    egui::TextEdit::singleline(&mut find.query)
                        .id(find_id)
                        .hint_text("Find in page")
                        .font(egui::TextStyle::Monospace),
                );

                if ui
                    .add(
                        egui::Button::new("Aa")
                            .fill(if find.case_sensitive { ACCENT_SOFT } else { TOOLBAR_BG_2 })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if find.case_sensitive { ACCENT } else { BORDER },
                            ))
                            .rounding(egui::Rounding::same(8.0))
                            .min_size(egui::vec2(32.0, 26.0)),
                    )
                    .on_hover_text("Match case")
                    .clicked()
                {
                    find.case_sensitive = !find.case_sensitive;
                }

                if icon_button(
                    ui,
                    egui::vec2(26.0, 26.0),
                    "Previous match",
                    can_step,
                    |painter, rect, color| paint_chevron(painter, rect, false, color),
                )
                .clicked()
                {
                    actions.push(UiAction::FindPrevious);
                }
                if icon_button(
                    ui,
                    egui::vec2(26.0, 26.0),
                    "Next match",
                    can_step,
                    |painter, rect, color| paint_chevron(painter, rect, true, color),
                )
                .clicked()
                {
                    actions.push(UiAction::FindNext);
                }

                if !count_label.is_empty() {
                    egui::Frame::none()
                        .fill(if no_matches {
                            egui::Color32::from_rgba_unmultiplied(255, 69, 58, 40)
                        } else {
                            ACCENT_SOFT
                        })
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&count_label)
                                    .small()
                                    .color(if no_matches { DANGER } else { ACCENT }),
                            );
                        });
                }

                if icon_button(ui, egui::vec2(24.0, 24.0), "Close find", true, paint_x_icon)
                    .clicked()
                {
                    actions.push(UiAction::CloseFind);
                }

                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    if ui.input(|input| input.modifiers.shift) {
                        actions.push(UiAction::FindPrevious);
                    } else {
                        actions.push(UiAction::FindNext);
                    }
                }
            });
        });
}

fn draw_status_row(ui: &mut egui::Ui, tab: &TabState, tab_count: usize, fatal_error: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        if fatal_error.is_some() {
            status_dot(ui, DANGER);
            ui.label(egui::RichText::new("Engine error").small().color(DANGER));
        } else if tab.loading {
            ui.spinner();
            ui.label(egui::RichText::new("Loading…").small().color(WARN));
        } else {
            status_dot(ui, GOOD);
            ui.label(egui::RichText::new("Ready").small().color(TEXT_DIM));
        }

        ui.add_space(4.0);
        ui.separator();
        let location = tab
            .current_url()
            .or(Some(tab.address_input.as_str()))
            .unwrap_or("");
        ui.add(
            egui::Label::new(
                egui::RichText::new(location)
                    .monospace()
                    .small()
                    .color(TEXT_DIM),
            )
            .truncate(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new("Ctrl+L · Ctrl+T · Ctrl+W · Ctrl+R")
                    .size(10.5_f32)
                    .color(TEXT_DIM.gamma_multiply(0.6)),
            );
            ui.label(
                egui::RichText::new(format!("{tab_count} tabs · {} history", tab.history.len()))
                    .monospace()
                    .small()
                    .color(TEXT_DIM.gamma_multiply(0.85)),
            );
            ui.add_space(6.0);
        });
    });
}

fn status_dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0_f32, color);
    ui.add_space(4.0);
}

/// Select the full contents of the address bar.
fn select_all_address(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        let len = text.chars().count();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
        egui::TextEdit::store_state(ctx, id, state);
    }
}

fn draw_page_error(
    ui: &mut egui::Ui,
    error: &crate::state::PageError,
    actions: &mut Vec<UiAction>,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add_space(56.0);
        ui.vertical_centered(|ui| {
            let width = ui.available_width().min(640.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        error_glyph(ui, DANGER);
                        ui.add_space(14.0);
                        ui.heading(
                            egui::RichText::new(&error.title)
                                .size(25.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(&error.message).size(14.5_f32));
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(&error.detail).small().color(TEXT_DIM));
                        if !error.attempted.is_empty() {
                            ui.add_space(14.0);
                            egui::Frame::none()
                                .fill(SURFACE)
                                .stroke(egui::Stroke::new(1.0_f32, SEPARATOR))
                                .rounding(egui::Rounding::same(8.0))
                                .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&error.attempted)
                                                .monospace()
                                                .small()
                                                .color(TEXT_DIM),
                                        )
                                        .truncate(),
                                    );
                                });
                        }
                        ui.add_space(20.0);
                        ui.horizontal(|ui| {
                            if ui.add(primary_button("Try again")).clicked() {
                                actions.push(UiAction::Navigate(error.attempted.clone()));
                            }
                            if ui.add(secondary_button("Open start page")).clicked() {
                                actions.push(UiAction::Home);
                            }
                            if !error.attempted.is_empty()
                                && ui.add(secondary_button("Copy address")).clicked()
                            {
                                ui.output_mut(|output| {
                                    output.copied_text = error.attempted.clone();
                                });
                            }
                        });
                    });
                },
            );
        });
    });
}

fn error_glyph(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter().circle_filled(
        center,
        21.0,
        egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 38),
    );
    ui.painter()
        .circle_stroke(center, 21.0, egui::Stroke::new(1.5_f32, color));
    ui.painter().text(
        center,
        egui::Align2::CENTER_CENTER,
        "!",
        egui::FontId::proportional(22.0),
        color,
    );
}

fn draw_fatal_error(ui: &mut egui::Ui, message: &str) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add_space(56.0);
        ui.vertical_centered(|ui| {
            let width = ui.available_width().min(680.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        error_glyph(ui, DANGER);
                        ui.add_space(14.0);
                        ui.heading(
                            egui::RichText::new("Embedded web engine unavailable")
                                .size(24.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "The browser chrome is running, but the page viewport could not be created.",
                            )
                            .size(14.5_f32),
                        );
                        ui.add_space(12.0);
                        egui::Frame::none()
                            .fill(SURFACE)
                            .stroke(egui::Stroke::new(1.0_f32, SEPARATOR))
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(message)
                                        .monospace()
                                        .small()
                                        .color(egui::Color32::from_rgb(255, 186, 186)),
                                );
                            });
                        ui.add_space(14.0);
                        ui.label(
                            egui::RichText::new(
                                "Windows: install the Microsoft Edge WebView2 Runtime (Evergreen).\n\
                                 macOS: WebKit is provided by the OS.\n\
                                 Linux: install libwebkit2gtk-4.1-dev and run under X11.",
                            )
                            .small()
                            .color(TEXT_DIM),
                        );
                    });
                },
            );
        });
    });
}
