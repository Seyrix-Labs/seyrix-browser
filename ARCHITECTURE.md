# Seyrix Browser — Architecture

## Decision: Option A — real browser engine, Rust-native chrome

**Chosen approach:** a Rust desktop application whose window chrome (tabs, address
bar, navigation controls, status bar, error states) is drawn with `egui` via
`eframe`, and whose page viewport is an embedded OS web engine via `wry`.

This is the recommended Option A from the project brief. It gives real HTTPS,
HTTP redirects, cookies, TLS, forms, JavaScript, images, video, CSS, and modern
web compatibility without pretending a toy engine is a browser.

### Pinned crates and platform engines

| Layer | Crate | Version | Engine on the current OS (Windows) |
| --- | --- | --- | --- |
| Window / chrome | `eframe` (incl. `egui`, `glow`) | `0.29.1` | Native Win32 window + OpenGL UI |
| Page viewport | `wry` | `0.58.2` | Microsoft Edge WebView2 (Chromium) |
| URL parsing | `url` | `2.5` | — |

`wry` uses WebView2 on Windows, WKWebView/WebKit on macOS, and WebKitGTK on
Linux. WebView2 Runtime `159.0.4402.55` was verified on this machine (earlier
builds were verified with `158.0.4370.61`).

### Why not Servo / a custom engine

- The published Servo embedding API is not a stable, turnkey crate for a
  desktop product; `wry` is the production-proven embedder used by Tauri.
- Option B (custom tokenizer / cascade / layout / JS runtime) would take far
  longer and would only render a small static subset of the web. That is not a
  "working desktop browser" for real pages.

### Integration strategy

`eframe` owns the native window and pumps the Win32 message loop. On the first
frame, the app asks `wry` for a **child WebView** parented to the `eframe`
window (`WebViewBuilder::build_as_child`). The chrome is laid out with egui
panels; the WebView is positioned in the remaining content rectangle with
`WebView::set_bounds`, using physical pixels so DPI changes are consistent.
Because the WebView is a native child window, it paints only inside that
rectangle and the egui chrome stays interactive above it.

The chrome uses a dark Safari-inspired visual language: macOS-style traffic
lights, a graphite tab strip with the new-tab button on the left, thin
monochrome navigation icons, and one rounded address/search field with
reload/stop at its trailing edge. The built-in start page uses the same
graphite palette (Safari blue accent by default) while keeping the existing
customization controls.

Cross-boundary events (page load start/finish, document title, keyboard
shortcuts pressed while the page has focus, `window.open`) flow back through a
`Mutex<Vec<EngineEvent>>` queue drained on the UI thread. Page keyboard
shortcuts are captured by an initialization script and sent over
`window.ipc.postMessage`, then the app calls `WebView::focus_parent()` so egui
receives keys in the address bar.

### Module layout (`browser/src`)

```
main.rs      entry point, CLI arguments, eframe boot
lib.rs       library root (unit-testable modules)
app.rs       application state machine: tabs, viewport lifecycle, timeouts, focus
ui.rs        egui chrome: tab strip, toolbar, address bar, error/loading surfaces
engine.rs    wry wrapper: creates child WebViews, event bridge, shortcut JS
state.rs     pure navigation state: URL history stack, tab state (no wry types)
net.rs       user-input URL normalization + validation (no I/O)
bookmarks.rs bookmark model + line-based persistence (no GUI/engine types)
pages.rs     built-in start/ask page HTML + ask pseudo-URL helpers
ask.rs       Ask Seyrix backend (Gemini) + markdown→HTML answer renderer
```

`state`, `net`, and `bookmarks` have no GUI or engine dependencies, so their unit tests run
headlessly. `engine` isolates every `wry` call. `ui` only mutates state and
returns user actions.

### Navigation model

Each tab owns its own history stack (not the engine's implicit history), which
makes back/forward deterministic and unit-testable. The WebView's native
history stays available to the engine, but browser chrome actions use our stack
and `load_url`. App-initiated loads replace the current entry when the final
redirect target arrives; link clicks push a new entry; SPA `pushState` changes
are detected by polling `WebView::url` while idle.

Tabs are real: each has its own child WebView, kept alive (hidden with
`set_visible(false)`) while another tab is active, so switching is instant and
does not reload the page. Closing a tab drops its WebView; closing the last tab
leaves a fresh start page. The engine's Chromium browser accelerators are
disabled (`with_browser_accelerator_keys(false)`), so back/forward/reload/tab
keys are routed through the app's own history model instead of desyncing it.

Loads are guarded by a deadline (20 s by default, `--load-timeout-seconds` for
tests). A host that hangs before content starts never emits a page-load-start
event, so the deadline is armed when a viewport is created as well as on start
events. A timed-out tab shows the egui error page and the engine is stopped with
`window.stop()`. Late `LoadFinished` events from canceled navigations are
recognized (a stale `about:blank` finish cannot overwrite a real pending target)
and ignored.

Invalid/unsupported URLs never reach the engine: they produce an in-app error
page drawn by egui, with retry and start-page actions.

Each launch opens a single fresh tab (or the URL passed on the command line).
Open tabs are **not** persisted or restored from a previous session.

Unpacked WebView2 extensions are installed into the shared profile once, before
the first child webview navigates. All wry environments use the same user-data
folder, so later tabs inherit the activated extensions; repeating the blocking
`AddBrowserExtension` calls per tab would freeze the UI for seconds on every
new tab.

### Platform dependencies

- **Windows (verified here):** Microsoft Edge WebView2 Runtime (preinstalled on
  Windows 10/11; Evergreen bootstrapper otherwise). The MSVC Rust toolchain is
  preferred; this machine builds with the GNU toolchain, so
  `WebView2Loader.dll` is linked dynamically and `build.rs` copies it beside the
  executable (see “Build-toolchain notes” below).
- **macOS:** WebKit is part of the OS. No extra packages.
- **Linux:** `libwebkit2gtk-4.1-dev`, GTK 3, X11/Wayland dev libraries. `wry`
  child WebViews require X11 and a GTK main-loop integration; Linux support is
  therefore documented but not verified in this Windows environment.

### Build-toolchain notes (this machine)

- The MSVC linker is not installed, so the crate is pinned to
  `stable-x86_64-pc-windows-gnu` (`.cargo/config.toml`).
- The WinLibs GCC driver produced an executable whose CRT constructor table
  jumped to a non-relocated address and crashed before `main` with `eframe`
  linked. The fix is to link with **LLD**, which ships inside the Rust
  toolchain: `rustlib/x86_64-pc-windows-gnu/bin/rust-lld.exe`. LLD accepts the
  self-contained MinGW import libraries rustc passes and produces a valid image.
- `webview2-com-sys` links `WebView2Loader.dll` dynamically on non-MSVC targets.
  `build.rs` finds the x64 loader in the target `build/` tree and copies it next
  to the executable and test binaries; without it the process exits with
  `STATUS_DLL_NOT_FOUND`.
- On MSVC (the documented default for other machines) the loader is linked
  statically and `build.rs` does nothing.

### Phase plan (each phase compiles, is tested, and is run)

1. **Hello Browser — complete.** Window, address bar, URL normalization + tests,
   start page, real `https://` navigation, invalid-URL error surface.
2. **Navigation & Tabs — complete.** Back/forward/reload with per-tab history,
   a tab strip (`+`/`×`, Ctrl+T/Ctrl+W), per-tab WebView lifecycle, load
   timeouts, and expanded error/status states.
3. **Interactivity & Polish — complete.** `target=_blank`/`window.open` open real
   tabs, scrolling stays in the engine, page-forwarded shortcuts cover
   Ctrl+L/R/T/W/F/D plus Alt+←/→, a Stop button cancels in-flight loads without
   committing them, find-in-page highlights matches through the page bridge,
   and bookmarks persist in a small line-based store.

### Deliberate scope boundaries

- Downloads use WebView2/WebKit defaults; a download manager UI is out of scope.
- No custom HTML/CSS/JS engine — this is Option A, so the engine is the web.
- `about:` schemes other than `about:blank` are rejected with a clear error.
- Linux/Wayland child-webview support needs GTK embedding work and is noted as
  a platform limitation rather than silently claimed.
