# Seyrix Browser

A desktop browser written in Rust. The window chrome (tabs, address bar,
navigation buttons, status bar, error pages) is native `egui`/`eframe`; page
content is rendered by the operating system web engine through `wry`
(Microsoft Edge WebView2 on Windows). See [`ARCHITECTURE.md`](ARCHITECTURE.md)
for the full design and the phase plan.

## Status: Phase 3 complete

Phase 1 delivered the shell, Phase 2 added real browser navigation, and Phase 3
adds browser polish:

- A native window with a working address bar, Back/Forward/Reload/Start buttons.
- A real embedded WebView that tracks the window and resizes with it.
- Rendering of **local files** (`file://…`), the built-in start page
  (`about:blank`), and real **HTTPS** pages through WebView2.
- **Multiple tabs** with a visible tab strip: create (`+` or Ctrl+T), switch by
  clicking, close (`×` or Ctrl+W). Every tab keeps its own live WebView, so
  switching does not reload the page; closing the last tab opens a fresh one.
- **Per-tab history**: Back/Forward walk that tab's own stack (buttons or
  Alt+Left/Right from the chrome or the page), and Reload reloads in place.
  Redirects replace the requested entry instead of duplicating it.
- **Load timeouts**: a hung load shows the in-app error page after 20 s (or
  `--load-timeout-seconds`) and stops the engine.
- **Error states**: invalid/unsupported input, engine navigation failures, and
  timeouts show designed egui pages with retry/start actions; unreachable hosts
  show the OS engine's own error page. Tabs also flag loading/error with a
  coloured dot.
- Page-title updates per tab; the window title follows the active tab.
- URL normalization: bare input gets `https://`, path spaces are escaped,
  Windows paths become `file://` URLs, and unsupported schemes are rejected.
- Ctrl+L (address focus + select all) and Ctrl+R/F5 reload from both the chrome
  and the page (the page bridge forwards them over IPC).

Phase 3 additions:

- **Stop button**: aborts an in-flight load without committing the canceled
  navigation to history.
- **Find in page**: `Ctrl+F` or the Find button opens a find bar with match
  count, previous/next, match-case toggle, and highlighted matches.
- **Bookmarks**: `Ctrl+D` or the star toggles a bookmark for the current page;
  the Bookmarks menu opens/removes entries. They persist in
  `%APPDATA%\SeyrixBrowser\bookmarks.txt` on Windows
  (`~/.config/seyrix-browser/bookmarks.txt` elsewhere).
- The page keyboard bridge now also forwards `Ctrl+F` and `Ctrl+D` from inside
  the page.

Appearance:

- Dark Safari-inspired chrome: macOS traffic lights, a graphite tab strip with
  the `+` button on the left, thin monochrome navigation icons, and one rounded
  address/search field with reload/stop at the trailing edge. The built-in
  start page uses the same graphite palette with Safari blue as the default
  accent; its customization controls still work.

Ask Seyrix (AI answers):

- Type `ask <question>` in the New Tab search box (or click the ✦ button) —
  or `ask <question>` in the address bar — and Seyrix answers in a dedicated
  page instead of searching Google. Answer pages live at internal
  `seyrix://ask?q=…` URLs, keep their own history entries, support follow-up
  questions, retry, and a "search the web instead" escape hatch.
- Backend: Gemini `streamGenerateContent` (SSE) via `GEMINI_API_KEY` (model
  `gemini-3.5-flash-lite`, override with `SEYRX_ASK_MODEL`). Answers stream
  token-by-token into the page as live previews, then finalize when the
  stream completes. Answers are rendered from an escaped markdown subset —
  model output can never inject HTML/JS.
- Headless check: `seyrix-browser --ask "your question"` prints the answer.
- Asks are only honored from the start page, ask pages, and the address bar;
  arbitrary web pages cannot trigger API calls through the IPC bridge.

Startup:

- Every launch opens a single fresh tab. A URL passed on the command line is
  loaded in that tab; tabs from a previous session are not restored.

### Session / new-tab verification (Windows 11, WebView2 159.0.4402.55)

- Plain launch with a stale `session.txt` opens one fresh start-page tab;
  `session.txt` is left untouched.
- Repeated Ctrl+T opens tabs with viewports in ~80 ms each (previously each
  new tab blocked for ~10 s reinstalling unpacked extensions). Extensions are
  installed once per process into the shared WebView2 profile; later tabs
  inherit them.

### Phase 3 verification (Windows 11, WebView2 158.0.4370.61)

- `cargo check --all-targets`: clean.
- `cargo test`: 50/50 unit tests pass (URL normalization, history/state,
  bookmark parse/serialize round-trips, profiles, shortcuts, Ask rendering).
- `cargo build`: dev profile finished; `WebView2Loader.dll` is beside
  `target\debug\seyrix-browser.exe`.
- Automated smoke runs: start page and `tests/fixtures/local.html` load through
  WebView2 and exit with code `0`.

### Phase 2 verification (Windows 11, WebView2 158.0.4370.61)

- `cargo check --all-targets`: clean.
- `cargo test`: 28/28 unit tests pass (14 URL normalization, 14 history/state,
  including independent per-tab histories and timeout/error transitions).
- Interactive smoke run: start page → `example.com` → `rust-lang.org` → Back →
  Forward → Reload → Ctrl+T → Ctrl+W → Ctrl+W all produce the expected window
  titles and engine load events; screenshots confirm the tab strip, white pages,
  and the dark start page.
- Timeout run: an unroutable host (`http://192.0.2.1/`) with a 4 s timeout shows
  the egui timeout page; the log records `load timed out`; an invalid
  `ftp://` address shows the scheme error; navigating to `example.com` recovers
  in the same tab; an offline host shows WebView2's error page. No crash, exits
  cleanly.
- Every automated run exits with code `0`.
- Keyboard path: Ctrl+L/Ctrl+R/Ctrl+T/Ctrl+W and Alt+Left/Alt+Right reach the
  chrome from inside the page over IPC.

### Phase 1 verification

- 26/26 tests at the time, `file://` fixture rendering, resize tracking, and
  invalid-URL handling without engine navigation.

## Build and run

```powershell
cd browser
cargo run                                        # start page
cargo run -- example.com                         # HTTPS (scheme added)
cargo run -- "file:///C:/path/to/page.html"      # local file
cargo run -- --exit-after-seconds 10             # automated smoke test
cargo test                                       # URL + history unit tests
```

The window can also be driven by tests with `--exit-after-seconds N`, which
closes it automatically.

Install the app for the current user from **Settings → Install** inside the
browser. On Windows this copies the exe to `%LOCALAPPDATA%\SeyrixBrowser\App`
and adds Desktop and Start Menu shortcuts. On Linux it copies the binary to
`~/.local/share/seyrix-browser/seyrix-browser`, links it in `~/.local/bin`, and
adds `.desktop` entries for the applications menu and (if present) the Desktop.

### Requirements

- **Windows 10/11:** the Microsoft Edge **WebView2 Runtime** (Evergreen). It is
  preinstalled on current Windows builds. No other packages are needed.
- **Rust:** this checkout is pinned to the GNU toolchain on this machine
  (`browser/.cargo/config.toml`). The MSVC toolchain works too and is
  recommended elsewhere. On the GNU target `build.rs` copies
  `WebView2Loader.dll` next to the executable, because non-MSVC builds link it
  dynamically. See "Build-toolchain notes" in `ARCHITECTURE.md`.
- **macOS:** WebKit ships with the OS.
- **Linux:** pages render with WebKitGTK through GTK 3 and an X11 window handle
  (XWayland is used automatically on Wayland sessions). Install the
  development packages first:

  ```bash
  # Debian / Ubuntu
  sudo apt install build-essential curl wget file libssl-dev \
    libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev \
    libayatana-appindicator3-dev librsvg2-dev
  # Fedora
  sudo dnf install gcc gcc-c++ make openssl-devel gtk3-devel \
    webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel
  # Arch
  sudo pacman -S --needed base-devel openssl gtk3 webkit2gtk-4.1
  ```

  Then build and run:

  ```bash
  cargo build --release
  ./target/release/seyrix-browser
  ```

  The `.cargo/config.toml` linker setting only applies to the Windows GNU
  target, so Linux builds use the normal system linker. Linux builds were not
  run on this machine (Windows only); the Linux code path uses the same `wry`
  API behind `cfg` gates.

## Smoke-test fixtures

`tests/fixtures/local.html` is a self-contained styled page used to verify
local rendering:

```powershell
$url = "file:///" + ((Resolve-Path tests/fixtures/local.html).Path -replace '\\','/')
cargo run -- $url
```

## Command-line options

```
seyrix-browser [URL] [--exit-after-seconds N] [--load-timeout-seconds N]
seyrix-browser --help
```

Only one startup URL is accepted. Input is normalized with the same rules as
the address bar. `--load-timeout-seconds` lowers/raises the timeout page deadline
(default 20 s) and is useful for automated tests.

## Android (phone) version

`android/` holds a small Android app (package `com.seyrix.browser`, Android 8.0+)
with a dark Safari-style layout: address/search bar on top, WebView content in
the middle, and a bottom bar with Back, Forward, Reload and Home. Links to other
apps (for example `mailto:` or `tel:`) open in the system app. Downloads go to
the system Download manager. The app opens `http`/`https` links that other apps
share with it.

The app is plain Java and needs no Gradle, Rust or NDK. To build the APK, install
the Android SDK (platform 35, build-tools 35.0.0), a JDK 17, and Python, then run:

```bash
cd browser/android
bash build.sh
```

The script compiles resources with `aapt2`, compiles Java with `javac`, converts
to dex with `d8`, adds the dex, aligns with `zipalign`, and signs with
`apksigner`. Output: `android/build/SeyrixBrowser.apk`. The signing key is
created once at `~/.seyrix-android-key.jks` (override with `SEYRIX_KEYSTORE`);
keep that key to install updates over an older build.

On the phone, allow "install unknown apps" for the file manager, open the APK
and tap Install. The GitHub release `v0.1.0` includes `SeyrixBrowser.apk`.

## Real ROM for the Galaxy S20 Ultra

`docs/S20-ULTRA-ROM.md` is a step-by-step guide to install **LineageOS 24.0**
(Android 17) on the Galaxy S20 Ultra, codename `z3s`. LineageOS supports this
phone officially and still ships builds.

The ROM itself comes from the LineageOS project, not from this repo. This repo
cannot build or host it. The guide covers the model check (SM-G988B only), the
required Android 13 stock firmware, bootloader unlock, recovery flash with
`samloader-rs`, sideload, and how to set Seyrix TV as the home app afterwards.
