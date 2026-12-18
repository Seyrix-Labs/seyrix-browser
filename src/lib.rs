//! Seyrix Browser library root.
//!
//! Layers:
//! - [`net`] normalizes user URL input. Pure, unit-tested.
//! - [`state`] owns per-tab navigation history. Pure, unit-tested.
//! - [`bookmarks`] owns the small persisted bookmark store. Pure, unit-tested.
//! - [`ask`] is the Ask Seyrix AI backend (Gemini) and answer renderer.
//! - [`engine`] owns every `wry`/WebView call.
//! - [`ui`] draws the egui chrome and returns user actions.
//! - [`app`] wires the layers together and owns the eframe application.

pub mod app;
pub mod ask;
pub mod bookmarks;
pub mod engine;
pub mod extensions;
pub mod google;
pub mod history;
pub mod install;
pub mod net;
pub mod pages;
pub mod profiles;
pub mod settings;
pub mod single_instance;
pub mod shortcuts;
pub mod state;
pub mod ui;
