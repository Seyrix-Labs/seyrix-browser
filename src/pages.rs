//! Built-in pages rendered by the embedded engine.

/// The internal URL the start page is associated with.
pub const START_PAGE_URL: &str = "about:blank";

/// The page shown in a fresh tab.
pub const START_PAGE_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>New Tab</title>
<style>
  :root {
    color-scheme: dark;
    --accent: #0a84ff;
    --accent-2: #4ea1ff;
    --accent-soft: rgba(10, 132, 255, 0.14);
    --accent-line: rgba(10, 132, 255, 0.38);
    --line: rgba(255, 255, 255, 0.10);
    --line-strong: rgba(255, 255, 255, 0.22);
    --panel: rgba(44, 44, 46, 0.72);
    --panel-solid: #2c2c2e;
    --surface: rgba(255, 255, 255, 0.07);
    --surface-hover: rgba(255, 255, 255, 0.11);
    --text: #f5f5f7;
    --muted: #a1a1a6;
    --muted-2: #7c7c80;
    --bg-a: #2a2a2d;
    --bg-b: #1c1c1e;
    --bg-c: #141416;
    --glow-opacity: 1;
    --shadow-lg: 0 24px 60px rgba(0, 0, 0, 0.38);
    --shadow-md: 0 10px 28px rgba(0, 0, 0, 0.28);
  }
  body[data-accent="cyan"] {
    --accent: #64d2ff; --accent-2: #8be3ff;
    --accent-soft: rgba(100, 210, 255, 0.14); --accent-line: rgba(100, 210, 255, 0.34);
  }
  body[data-accent="blue"] {
    --accent: #0a84ff; --accent-2: #4ea1ff;
    --accent-soft: rgba(10, 132, 255, 0.14); --accent-line: rgba(10, 132, 255, 0.38);
  }
  body[data-accent="violet"] {
    --accent: #bf5af2; --accent-2: #d48cf7;
    --accent-soft: rgba(191, 90, 242, 0.14); --accent-line: rgba(191, 90, 242, 0.34);
  }
  body[data-accent="emerald"] {
    --accent: #30d158; --accent-2: #6ee08a;
    --accent-soft: rgba(48, 209, 88, 0.13); --accent-line: rgba(48, 209, 88, 0.32);
  }
  body[data-accent="rose"] {
    --accent: #ff375f; --accent-2: #ff6b88;
    --accent-soft: rgba(255, 55, 95, 0.13); --accent-line: rgba(255, 55, 95, 0.32);
  }
  body[data-glow="subtle"] { --glow-opacity: 0.45; }
  body[data-glow="balanced"] { --glow-opacity: 1; }
  body[data-glow="vivid"] { --glow-opacity: 1.45; }
  body[data-bg="midnight"] { --bg-a: #2a2a2d; --bg-b: #1c1c1e; --bg-c: #141416; }
  body[data-bg="aurora"] { --bg-a: #2a2f36; --bg-b: #1a1e24; --bg-c: #121418; }
  body[data-bg="dusk"] { --bg-a: #2f2a2d; --bg-b: #1f1b1d; --bg-c: #151314; }
  body.compact main { padding-top: 56px; padding-bottom: 88px; }
  body.compact .wordmark { font-size: clamp(34px, 4.8vw, 52px); }
  body.compact .search-wrap { margin-top: 28px; }
  body.compact .favorites { margin-top: 34px; }

  * { box-sizing: border-box; }
  html, body { height: 100%; }
  body {
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "SF Pro Display", ui-sans-serif, system-ui,
      "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
    color: var(--text);
    background:
      radial-gradient(1200px 520px at 50% -8%, rgba(255, 255, 255, 0.08), transparent 62%),
      linear-gradient(180deg, var(--bg-a) 0%, var(--bg-b) 38%, var(--bg-c) 100%);
    overflow: hidden;
    user-select: none;
    -webkit-user-select: none;
    -webkit-user-drag: none;
    transition: background 180ms ease, color 180ms ease;
  }
  .ambient {
    position: fixed; inset: 0; pointer-events: none; opacity: var(--glow-opacity);
    transition: opacity 180ms ease;
    background:
      radial-gradient(900px 420px at 50% -6%, rgba(255, 255, 255, 0.09), transparent 68%),
      radial-gradient(760px 360px at 18% 8%, rgba(10, 132, 255, 0.10), transparent 72%),
      radial-gradient(700px 340px at 82% 10%, rgba(100, 210, 255, 0.06), transparent 74%);
  }
  .ambient::after {
    content: "";
    position: absolute; inset: 0;
    background: linear-gradient(180deg, rgba(0,0,0,0.0) 0%, rgba(0,0,0,0.10) 100%);
  }
  .top-links {
    position: fixed; top: 20px; right: 26px; display: flex; align-items: center; gap: 10px;
    color: var(--muted); font-size: 13px; z-index: 2;
  }
  .top-links a {
    color: var(--muted); text-decoration: none; display: inline-flex; align-items: center;
    height: 32px; line-height: 1; padding: 0 6px; border-radius: 8px;
    transition: color 140ms ease, background-color 140ms ease;
  }
  .top-links a:hover { color: var(--text); background: rgba(255,255,255,0.05); }
  .icon-btn {
    width: 34px; height: 34px; border: 0; border-radius: 10px; background: transparent;
    color: var(--muted); display: inline-grid; place-items: center; cursor: pointer;
    transition: color 140ms ease, background-color 140ms ease, transform 140ms ease;
  }
  .icon-btn:hover { background: rgba(255,255,255,0.08); color: var(--text); }
  .icon-btn:active { transform: scale(0.98); }
  .avatar {
    position: relative; overflow: hidden; padding: 0;
    width: 30px; height: 30px; border-radius: 50%; display: inline-grid; place-items: center;
    background: linear-gradient(180deg, var(--accent-2), var(--accent)); color: #fff;
    font-weight: 600; font-size: 13px; letter-spacing: -0.01em;
    box-shadow: 0 0 0 1px rgba(255,255,255,0.16) inset, 0 4px 10px rgba(0,0,0,0.22);
    transition: transform 140ms ease, box-shadow 140ms ease;
  }
  .avatar:hover { transform: translateY(-1px); box-shadow: 0 0 0 1px rgba(255,255,255,0.2) inset, 0 8px 18px rgba(0,0,0,0.28); }
  .avatar-letter { display: inline-flex; align-items: center; justify-content: center; width: 100%; height: 100%; }
  .avatar-photo { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; display: block; }
  main {
    position: relative; min-height: 100%; display: flex; flex-direction: column;
    align-items: center; justify-content: flex-start; padding: 96px 24px 96px; z-index: 1;
  }
  .hero { width: min(760px, 92vw); margin: 0 auto; text-align: center; }
  .logo { display: inline-flex; align-items: center; gap: 10px; margin-top: 10px; }
  .logo, .logo * {
    user-select: none !important; -webkit-user-select: none !important;
    -webkit-user-drag: none !important; pointer-events: none !important;
  }
  .logo ::selection { background: transparent; }
  .mark {
    display: inline-flex; align-items: center; justify-content: center;
    width: 44px; height: 44px;
    font-size: 30px; line-height: 1; color: var(--accent);
    background: transparent; border: none; box-shadow: none;
    transform: translateY(-1px);
  }
  .spark { display: block; width: 1em; height: 1em; flex: 0 0 auto; }
  .wordmark {
    font-size: clamp(40px, 5.6vw, 60px); line-height: 1; letter-spacing: -0.035em;
    font-weight: 650; color: #f7f7f8;
    text-shadow: 0 1px 0 rgba(0,0,0,0.18);
  }
  .tagline {
    margin: 14px 0 0;
    font-size: 14px;
    line-height: 1.4;
    letter-spacing: 0.01em;
    color: var(--muted);
  }
  .search-wrap { width: min(700px, 100%); margin: 34px auto 0; }
  form.search {
    display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 10px 0 16px;
    border-radius: 14px; background: rgba(58, 58, 60, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.22), 0 1px 0 rgba(255,255,255,0.06) inset;
    backdrop-filter: blur(22px) saturate(120%);
    -webkit-backdrop-filter: blur(22px) saturate(120%);
    transition: border-color 160ms ease, box-shadow 160ms ease, background-color 160ms ease, transform 160ms ease;
  }
  form.search:hover {
    border-color: rgba(255, 255, 255, 0.16);
    background: rgba(64, 64, 67, 0.78);
  }
  form.search:focus-within {
    border-color: rgba(10, 132, 255, 0.52);
    box-shadow: 0 12px 34px rgba(0, 0, 0, 0.28), 0 0 0 3px rgba(10, 132, 255, 0.18), 0 1px 0 rgba(255,255,255,0.08) inset;
  }
  .search-icon { color: #9a9aa0; flex: 0 0 auto; }
  form.search:focus-within .search-icon { color: var(--accent); }
  .plus {
    width: 28px; height: 28px; border-radius: 9px; display: inline-grid; place-items: center;
    color: var(--accent); background: var(--accent-soft); border: 1px solid var(--accent-line);
    font-size: 18px; line-height: 1;
  }
  input[type="search"] {
    flex: 1; min-width: 0; border: 0; outline: 0; background: transparent; color: #f5f5f7;
    font-size: 16px; line-height: 1.2; font-family: inherit; letter-spacing: -0.01em;
  }
  input[type="search"]::placeholder { color: #8e8e93; }
  input, textarea { user-select: text; -webkit-user-select: text; }
  .right-icons { display: flex; align-items: center; gap: 4px; color: var(--accent); margin-left: 4px; }
  .favorites {
    width: min(860px, 100%);
    margin: 42px auto 0;
    text-align: left;
  }
  .section-label {
    margin: 0 0 14px 6px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: #8e8e93;
  }
  .shortcut-row {
    display: flex; gap: 18px 16px; justify-content: flex-start; flex-wrap: wrap;
    padding: 4px 2px 0;
  }
  button.add-shortcut {
    border: 0; background: transparent; color: #d1d1d6; cursor: pointer; width: 96px;
    display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 8px 4px;
    border-radius: 14px; transition: background-color 140ms ease;
  }
  button.add-shortcut:hover { background: rgba(255,255,255,0.04); }
  button.add-shortcut:focus-visible, .shortcut-tile:focus-visible, .cp-option:focus-visible, .cp-reset:focus-visible, .customize:focus-visible, .icon-btn:focus-visible, .mini-btn:focus-visible, .avatar:focus-visible {
    outline: 2px solid rgba(10, 132, 255, 0.55);
    outline-offset: 2px;
  }
  .tile-circle {
    width: 64px; height: 64px; border-radius: 18px; display: grid; place-items: center;
    background: linear-gradient(180deg, rgba(82, 82, 86, 0.72), rgba(52, 52, 56, 0.72));
    border: 1px solid rgba(255,255,255,0.10);
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.24), 0 1px 0 rgba(255,255,255,0.08) inset;
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    transition: transform 160ms ease, border-color 160ms ease, box-shadow 160ms ease, background-color 160ms ease;
  }
  button.add-shortcut:hover .tile-circle,
  .shortcut-tile:hover .tile-circle {
    transform: translateY(-2px);
    border-color: rgba(255,255,255,0.20);
    box-shadow: 0 14px 30px rgba(0, 0, 0, 0.30), 0 1px 0 rgba(255,255,255,0.10) inset;
  }
  .tile-circle svg { width: 24px; height: 24px; }
  .add-shortcut span:last-child { font-size: 12px; color: #d7d7db; letter-spacing: -0.01em; }
  .customize {
    position: fixed; right: 24px; bottom: 22px; height: 36px; padding: 0 14px; border-radius: 999px;
    border: 1px solid rgba(255,255,255,0.10); background: rgba(44,44,46,0.58); color: #d1d1d6;
    font-size: 13px; cursor: pointer; backdrop-filter: blur(16px) saturate(120%); -webkit-backdrop-filter: blur(16px) saturate(120%);
    z-index: 3; display: inline-flex; align-items: center; gap: 8px;
    box-shadow: 0 8px 20px rgba(0,0,0,0.18);
    transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease, transform 140ms ease;
  }
  .customize svg { width: 14px; height: 14px; flex: 0 0 auto; opacity: 0.92; }
  .customize:hover, .customize[aria-expanded="true"] {
    border-color: rgba(255,255,255,0.20); color: #fff; background: rgba(58,58,60,0.72);
  }
  .customize:active { transform: translateY(1px); }
  .footnote { margin-top: 40px; color: #6e6e73; font-size: 12px; text-align: center; letter-spacing: 0.01em; }

  .customize-panel {
    position: fixed; top: 64px; right: 24px; bottom: 76px; width: min(340px, calc(100vw - 48px));
    z-index: 4; display: flex; flex-direction: column; gap: 14px; padding: 16px;
    border-radius: 18px; border: 1px solid var(--line); background: var(--panel);
    box-shadow: 0 24px 70px rgba(2, 8, 20, 0.55); backdrop-filter: blur(16px);
    transform: translateX(112%); opacity: 0; pointer-events: none;
    transition: transform 180ms ease, opacity 180ms ease;
  }
  .customize-panel.open { transform: translateX(0); opacity: 1; pointer-events: auto; }
  .cp-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .cp-head h2 { margin: 0; font-size: 16px; letter-spacing: -0.01em; color: #f5f5f7; }
  .cp-close {
    width: 30px; height: 30px; border: 0; border-radius: 50%; background: transparent;
    color: #98989d; cursor: pointer; font-size: 18px; line-height: 1;
  }
  .cp-close:hover { background: rgba(255,255,255,0.07); color: #fff; }
  .cp-section { display: grid; gap: 8px; }
  .cp-label { font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: #8ea3c4; }
  .cp-row { display: flex; flex-wrap: wrap; gap: 8px; }
  .cp-option {
    min-height: 34px; padding: 0 12px; border-radius: 999px; border: 1px solid var(--line);
    background: rgba(255,255,255,0.06); color: #d1d1d6; font-size: 12.5px; cursor: pointer;
    display: inline-flex; align-items: center; gap: 8px; transition: border-color 120ms ease, background 120ms ease;
  }
  .cp-option:hover { border-color: var(--line-strong); }
  .cp-option.active { border-color: var(--accent); background: var(--accent-soft); color: #fff; }
  .cp-swatch { width: 12px; height: 12px; border-radius: 50%; background: var(--swatch); box-shadow: 0 0 0 1px rgba(255,255,255,0.16) inset; }
  .cp-foot { margin-top: auto; display: flex; justify-content: flex-end; }
  .cp-reset {
    border: 1px solid var(--line); background: transparent; color: #98989d; border-radius: 999px;
    height: 34px; padding: 0 14px; font-size: 12.5px; cursor: pointer;
  }
  .cp-reset:hover { color: #fff; border-color: var(--line-strong); }

  .mini-btn {
    width: 30px; height: 30px; border: 0; border-radius: 50%; background: transparent;
    color: var(--accent); display: inline-grid; place-items: center; cursor: pointer;
  }
  .mini-btn:hover { background: rgba(255,255,255,0.07); color: #fff; }
  .mini-btn.active { background: var(--accent-soft); color: #fff; box-shadow: 0 0 0 1px var(--accent-line); }
  button.plus { border: 0; cursor: pointer; font-family: inherit; }
  .avatar { border: 0; cursor: pointer; font-family: inherit; }
  .pop {
    position: fixed; top: 58px; right: 24px; min-width: 190px; z-index: 6; display: none;
    border-radius: 14px; border: 1px solid var(--line); background: var(--panel);
    box-shadow: 0 18px 50px rgba(2,8,20,.5); backdrop-filter: blur(14px); padding: 6px;
  }
  .pop.open { display: block; }
  .pop button, .pop a {
    display: flex; width: 100%; align-items: center; gap: 8px; border: 0; background: transparent;
    color: #d1d1d6; text-decoration: none; font-size: 13px; padding: 8px 10px; border-radius: 9px; cursor: pointer;
  }
  .pop button:hover, .pop a:hover { background: var(--accent-soft); color: #fff; }
  .toast {
    position: fixed; left: 50%; bottom: 72px; transform: translateX(-50%) translateY(8px);
    z-index: 7; opacity: 0; pointer-events: none; padding: 10px 16px; border-radius: 999px;
    border: 1px solid var(--line); background: var(--panel); color: #eef4ff; font-size: 13px;
    transition: opacity .18s ease, transform .18s ease; backdrop-filter: blur(12px);
  }
  .toast.show { opacity: 1; transform: translateX(-50%) translateY(0); }
  .shortcut-row { margin-top: 26px; display: flex; gap: 14px; justify-content: center; flex-wrap: wrap; }
  .shortcut-tile {
    width: 92px; border: 0; background: transparent; color: #d1d1d6; cursor: pointer;
    display: flex; flex-direction: column; align-items: center; gap: 8px; position: relative;
  }
  .shortcut-tile .tile-circle { width: 54px; height: 54px; border-radius: 16px; display: grid; place-items: center; background: var(--panel); border: 1px solid var(--line); overflow: hidden; }
  .shortcut-tile:hover .tile-circle { border-color: var(--line-strong); transform: translateY(-2px); }
  .shortcut-tile .shortcut-photo { width: 100%; height: 100%; object-fit: cover; display: block; border-radius: 14px; }
  .shortcut-tile span:last-child { font-size: 12px; max-width: 92px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .shortcut-remove {
    position: absolute; top: -4px; right: 8px; width: 20px; height: 20px; border-radius: 50%;
    border: 1px solid var(--line); background: #2c2c2e; color: #d1d1d6; font-size: 12px; cursor: pointer;
  }
  .shortcut-modal {
    position: fixed; inset: 0; z-index: 8; display: none; place-items: center;
    background: rgba(3, 7, 14, 0.58); backdrop-filter: blur(4px);
  }
  .shortcut-modal.open { display: grid; }
  .shortcut-card {
    width: min(420px, calc(100vw - 32px)); border-radius: 18px; border: 1px solid var(--line);
    background: #2c2c2e; padding: 18px; box-shadow: 0 24px 70px rgba(2,8,20,.6);
  }
  .shortcut-card h3 { margin: 0 0 12px; font-size: 17px; }
  .shortcut-card label { display: grid; gap: 6px; font-size: 12px; color: #98989d; margin-top: 10px; }
  .shortcut-card input {
    height: 38px; border-radius: 10px; border: 1px solid var(--line); background: rgba(255,255,255,.04);
    color: #f5f5f7; padding: 0 12px; font: inherit; outline: 0;
  }
  .shortcut-card input:focus { border-color: var(--accent-line); }
  .shortcut-photo-field { display: grid; gap: 6px; font-size: 12px; color: #98989d; margin-top: 10px; }
  .shortcut-photo-row { display: flex; align-items: center; gap: 10px; }
  .shortcut-photo-button, .shortcut-photo-clear {
    height: 34px; padding: 0 12px; border-radius: 999px; border: 1px solid var(--line);
    background: rgba(255,255,255,.04); color: #d1d1d6; font-size: 12.5px; cursor: pointer;
  }
  .shortcut-photo-button:hover, .shortcut-photo-clear:hover { border-color: var(--line-strong); color: #fff; }
  .shortcut-photo-preview {
    width: 54px; height: 54px; border-radius: 16px; object-fit: cover; display: block;
    border: 1px solid var(--line); background: rgba(255,255,255,.04);
  }
  .shortcut-photo-preview[hidden], .shortcut-photo-clear[hidden] { display: none; }
  .shortcut-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
  .shortcut-actions button {
    height: 34px; padding: 0 14px; border-radius: 999px; border: 1px solid var(--line);
    background: transparent; color: #d1d1d6; cursor: pointer; font-size: 13px;
  }
  .shortcut-actions .primary { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .shortcut-error { min-height: 18px; color: #ffb4b4; font-size: 12px; margin-top: 8px; }

  @media (max-width: 640px) {
    .top-links { gap: 8px; right: 14px; }
    .top-links .hide-sm { display: none; }
    .wordmark { font-size: 54px; }
    .customize-panel { top: 56px; right: 10px; left: 10px; width: auto; bottom: 76px; }
  }
</style>
</head>
<body data-accent="blue" data-glow="balanced" data-bg="midnight">
<div class="ambient"></div>

<div class="top-links">
  <a class="hide-sm" href="https://mail.google.com">Gmail</a>
  <a class="hide-sm" href="https://www.google.com/imghp">Images</a>
  <button class="icon-btn" id="apps-button" type="button" aria-label="Apps" title="Apps">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="5" cy="5" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="5" r="1.4" fill="currentColor" stroke="none"/><circle cx="19" cy="5" r="1.4" fill="currentColor" stroke="none"/><circle cx="5" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="19" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="5" cy="19" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="19" r="1.4" fill="currentColor" stroke="none"/><circle cx="19" cy="19" r="1.4" fill="currentColor" stroke="none"/></svg>
  </button>
  <button class="avatar" id="profile-button" type="button" aria-label="Sync with Google" title="Sync with Google account">S</button>
</div>

<div class="pop" id="apps-pop" role="menu">
  <a href="https://mail.google.com">Gmail</a>
  <a href="https://www.google.com/imghp">Images</a>
  <button type="button" data-action="focus-search">Search Seyrix</button>
  <button type="button" data-action="reload">Reload page</button>
  <button type="button" data-action="customize">Customize Seyrix</button>
</div>
<div class="toast" id="toast" role="status"></div>

<main>
  <div class="hero">
    <div class="logo">
      <span class="mark" aria-hidden="true"><svg class="spark" viewBox="0 0 24 24" fill="currentColor" focusable="false"><path d="M12 1.2c.95 5.95 4.85 9.85 10.8 10.8C16.85 12.95 12.95 16.85 12 22.8 11.05 16.85 7.15 12.95 1.2 12 7.15 11.05 11.05 7.15 12 1.2Z"/></svg></span>
      <span class="wordmark">Seyrix</span>
    </div>

    <div class="search-wrap">
      <form class="search" id="seyrix-search" action="https://www.google.com/search" method="get" role="search">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" style="color:var(--accent);flex:0 0 auto"><circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.5 15.5 21 21"/></svg>
        <input id="q" name="q" type="search" placeholder="Ask Seyrix or search the web" autocomplete="off" spellcheck="false">
        <span class="right-icons">
          <button class="mini-btn" id="ask-seyrix" type="button" aria-label="Ask Seyrix" title="Ask Seyrix"><svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M12 2l2.1 6.1L20 10l-5.9 1.9L12 18l-2.1-6.1L4 10l5.9-1.9z"/><path d="M19 15l.9 2.6L22.5 18.5l-2.6.9L19 22l-.9-2.6-2.6-.9 2.6-.9z" opacity=".7"/></svg></button>
          <button class="mini-btn" type="button" data-toast="Image search: type a prompt above" aria-label="Image search"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/></svg></button>
        </span>
      </form>
    </div>


    <div class="shortcut-row" id="shortcut-row">
      <button class="add-shortcut" id="add-shortcut" type="button">
        <span class="tile-circle"><svg viewBox="0 0 24 24" fill="none" stroke="#f5f5f7" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg></span>
        <span>Add shortcut</span>
      </button>
    </div>

    <p class="footnote">Seyrix · egui chrome · wry + WebView2 · Rust</p>
  </div>
</main>

<button class="customize" id="customize-button" type="button" aria-expanded="false" aria-controls="customize-panel"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4l10-10-4-4L4 16v4z"/><path d="M13.5 6.5l4 4"/></svg>Customize Seyrix</button>

<aside class="customize-panel" id="customize-panel" aria-label="Customize Seyrix">
  <div class="cp-head">
    <h2>Customize Seyrix</h2>
    <button class="cp-close" id="customize-close" type="button" aria-label="Close">×</button>
  </div>

  <section class="cp-section">
    <div class="cp-label">Accent</div>
    <div class="cp-row" id="accent-options">
      <button class="cp-option" type="button" data-accent="cyan"><span class="cp-swatch" style="--swatch:#64d2ff"></span>Cyan</button>
      <button class="cp-option active" type="button" data-accent="blue"><span class="cp-swatch" style="--swatch:#0a84ff"></span>Blue</button>
      <button class="cp-option" type="button" data-accent="violet"><span class="cp-swatch" style="--swatch:#bf5af2"></span>Violet</button>
      <button class="cp-option" type="button" data-accent="emerald"><span class="cp-swatch" style="--swatch:#30d158"></span>Emerald</button>
      <button class="cp-option" type="button" data-accent="rose"><span class="cp-swatch" style="--swatch:#ff375f"></span>Rose</button>
    </div>
  </section>

  <section class="cp-section">
    <div class="cp-label">Glow</div>
    <div class="cp-row" id="glow-options">
      <button class="cp-option" type="button" data-glow="subtle">Subtle</button>
      <button class="cp-option active" type="button" data-glow="balanced">Balanced</button>
      <button class="cp-option" type="button" data-glow="vivid">Vivid</button>
    </div>
  </section>

  <section class="cp-section">
    <div class="cp-label">Background</div>
    <div class="cp-row" id="bg-options">
      <button class="cp-option active" type="button" data-bg="midnight">Midnight</button>
      <button class="cp-option" type="button" data-bg="aurora">Aurora</button>
      <button class="cp-option" type="button" data-bg="dusk">Dusk</button>
    </div>
  </section>

  <section class="cp-section">
    <div class="cp-label">Density</div>
    <div class="cp-row" id="density-options">
      <button class="cp-option active" type="button" data-density="comfortable">Comfortable</button>
      <button class="cp-option" type="button" data-density="compact">Compact</button>
    </div>
  </section>

  <div class="cp-foot">
    <button class="cp-reset" id="customize-reset" type="button">Reset</button>
  </div>
</aside>

<div class="shortcut-modal" id="shortcut-modal" role="dialog" aria-modal="true" aria-labelledby="shortcut-title">
  <div class="shortcut-card">
    <h3 id="shortcut-title">Add shortcut</h3>
    <label>Name<input id="shortcut-name" type="text" maxlength="40" placeholder="Example" autocomplete="off"></label>
    <label>URL<input id="shortcut-url" type="text" placeholder="https://example.com" autocomplete="off" spellcheck="false"></label>
    <div class="shortcut-photo-field">Photo
      <span class="shortcut-photo-row">
        <img id="shortcut-photo-preview" class="shortcut-photo-preview" alt="" hidden>
        <button id="shortcut-photo-button" class="shortcut-photo-button" type="button">Choose photo</button>
        <button id="shortcut-photo-clear" class="shortcut-photo-clear" type="button" hidden>Remove</button>
        <input id="shortcut-photo" type="file" accept="image/*" hidden>
      </span>
    </div>
    <div class="shortcut-error" id="shortcut-error"></div>
    <div class="shortcut-actions">
      <button id="shortcut-cancel" type="button">Cancel</button>
      <button id="shortcut-save" class="primary" type="button">Save</button>
    </div>
  </div>
</div>


<script>
(function () {
  var input = document.getElementById('q');
  var logo = document.querySelector('.logo');
  if (logo) {
    logo.addEventListener('selectstart', function (event) { event.preventDefault(); });
    logo.addEventListener('mousedown', function (event) { event.preventDefault(); });
  }
  document.addEventListener('selectstart', function (event) {
    if (event.target && event.target.closest && event.target.closest('.logo')) {
      event.preventDefault();
    }
  });
  document.querySelectorAll('[data-prompt]').forEach(function (el) {
    el.addEventListener('click', function () {
      input.value = el.getAttribute('data-prompt') || '';
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
    });
  });
  var add = document.getElementById('add-shortcut');

  var KEY = 'seyrix-newtab';
  var defaults = { accent: 'blue', glow: 'balanced', bg: 'midnight', density: 'comfortable' };
  var state = {};
  try {
    state = JSON.parse(localStorage.getItem(KEY) || '{}') || {};
  } catch (ignored) {
    state = {};
  }
  state = {
    accent: state.accent || defaults.accent,
    glow: state.glow || defaults.glow,
    bg: state.bg || defaults.bg,
    density: state.density || defaults.density
  };

  var button = document.getElementById('customize-button');
  var panel = document.getElementById('customize-panel');
  var close = document.getElementById('customize-close');
  var reset = document.getElementById('customize-reset');

  function save() {
    try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (ignored) {}
  }
  function apply() {
    document.body.dataset.accent = state.accent;
    document.body.dataset.glow = state.glow;
    document.body.dataset.bg = state.bg;
    document.body.classList.toggle('compact', state.density === 'compact');
    document.querySelectorAll('#accent-options .cp-option').forEach(function (el) {
      el.classList.toggle('active', el.getAttribute('data-accent') === state.accent);
    });
    document.querySelectorAll('#glow-options .cp-option').forEach(function (el) {
      el.classList.toggle('active', el.getAttribute('data-glow') === state.glow);
    });
    document.querySelectorAll('#bg-options .cp-option').forEach(function (el) {
      el.classList.toggle('active', el.getAttribute('data-bg') === state.bg);
    });
    document.querySelectorAll('#density-options .cp-option').forEach(function (el) {
      el.classList.toggle('active', el.getAttribute('data-density') === state.density);
    });
  }
  function setOpen(open) {
    panel.classList.toggle('open', open);
    button.setAttribute('aria-expanded', open ? 'true' : 'false');
  }
  function bindOptions(groupId, key, attr) {
    document.querySelectorAll('#' + groupId + ' .cp-option').forEach(function (el) {
      el.addEventListener('click', function () {
        state[key] = el.getAttribute(attr);
        apply();
        save();
      });
    });
  }
  bindOptions('accent-options', 'accent', 'data-accent');
  bindOptions('glow-options', 'glow', 'data-glow');
  bindOptions('bg-options', 'bg', 'data-bg');
  bindOptions('density-options', 'density', 'data-density');

  button.addEventListener('click', function () { setOpen(!panel.classList.contains('open')); });
  close.addEventListener('click', function () { setOpen(false); });
  reset.addEventListener('click', function () {
    state = { accent: defaults.accent, glow: defaults.glow, bg: defaults.bg, density: defaults.density };
    apply();
    save();
  });
  document.addEventListener('keydown', function (event) {
    if (event.key === 'Escape') setOpen(false);
  });
  document.addEventListener('click', function (event) {
    if (!panel.classList.contains('open')) return;
    if (panel.contains(event.target) || button.contains(event.target)) return;
    setOpen(false);
  });
  apply();
})();
</script>
<script>
(function () {
  function $(id) { return document.getElementById(id); }
  var input = $('q'), form = $('seyrix-search'), toast = $('toast'), row = $('shortcut-row');
  var toastTimer;
  function showToast(msg) {
    toast.textContent = msg || 'Not configured yet';
    toast.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toast.classList.remove('show'); }, 1800);
  }
  function closePops() { document.querySelectorAll('.pop.open').forEach(function (p) { p.classList.remove('open'); }); }
  function togglePop(id) { var p = $(id); var open = p.classList.contains('open'); closePops(); if (!open) { p.classList.add('open'); } }
  $('apps-button').addEventListener('click', function (e) { e.stopPropagation(); togglePop('apps-pop'); });
  $('profile-button').addEventListener('click', function (e) {
    e.stopPropagation();
    closePops();
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage('seyrix:menu:google-signin');
    } else {
      showToast('Sign in needs the Seyrix browser shell');
    }
  });
  document.addEventListener('click', function (e) {
    if (!e.target.closest('.pop') && !e.target.closest('#apps-button') && !e.target.closest('#profile-button')) { closePops(); }
  });
  function runAction(action) {
    if (action === 'focus-search') { input.focus(); }
    else if (action === 'reload') { location.reload(); }
    else if (action === 'customize') { var b = $('customize-button'); if (b) { b.click(); } }
    closePops();
  }
  document.querySelectorAll('.pop [data-action]').forEach(function (el) {
    el.addEventListener('click', function () { runAction(el.getAttribute('data-action')); });
  });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') { closePops(); closeModal(); } });

  var plus = $('plus-button');
  if (plus) { plus.addEventListener('click', function () { input.focus(); showToast('Prompt tools are not configured yet'); }); }
  document.querySelectorAll('[data-toast]').forEach(function (el) {
    el.addEventListener('click', function () { showToast(el.getAttribute('data-toast')); });
  });

  // Ask Seyrix: the ✦ button toggles an ask mode (highlighted) so whatever
  // you type next is answered by Seyrix; with text already in the box it
  // asks immediately. Typing "ask <question>" + Enter works without the
  // button. Everything else falls through to the normal Google submit.
  var askMode = false;
  var askPlaceholder = input.placeholder;
  function setAskMode(on) {
    askMode = on;
    if (askBtn) { askBtn.classList.toggle('active', on); }
    input.placeholder = on ? 'Ask Seyrix…' : askPlaceholder;
  }
  function askSeyrix(text) {
    text = (text || '').trim();
    if (!text) { input.focus(); return; }
    if (window.ipc && window.ipc.postMessage) {
      setAskMode(false);
      window.ipc.postMessage('seyrix:ask:' + text);
    } else {
      showToast('Ask Seyrix needs the Seyrix browser shell');
    }
  }
  var askBtn = $('ask-seyrix');
  if (askBtn) {
    askBtn.addEventListener('click', function () {
      if (askMode) { setAskMode(false); return; }
      if (input.value.trim()) { askSeyrix(input.value); }
      else { setAskMode(true); input.focus(); }
    });
  }
  form.addEventListener('submit', function (event) {
    var value = input.value.trim();
    var match = value.match(/^ask\s+([\s\S]+)$/i);
    var query = match ? match[1].trim() : (askMode ? value : '');
    if (query && window.ipc && window.ipc.postMessage) {
      event.preventDefault();
      askSeyrix(query);
    } else {
      setAskMode(false);
    }
  });


  var SKEY = 'seyrix-shortcuts';
  function loadShortcuts() { try { return JSON.parse(localStorage.getItem(SKEY) || '[]') || []; } catch (e) { return []; } }
  function saveShortcuts(list) {
    try { localStorage.setItem(SKEY, JSON.stringify(list)); } catch (e) {}
    try {
      if (window.ipc && window.ipc.postMessage) {
        window.ipc.postMessage('seyrix:shortcuts:' + encodeURIComponent(JSON.stringify(list)));
      }
    } catch (e) {}
  }
  var shortcuts = loadShortcuts();
  window.__seyrixSetShortcuts = function (list) {
    if (Array.isArray(list)) { shortcuts = list; renderShortcuts(); }
  };
  function escapeHtml(s) { return String(s).replace(/[&<>"']/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]; }); }
  function normUrl(u) {
    u = (u || '').trim(); if (!u) { return ''; }
    if (/^(https?|file|about):/i.test(u) || u.indexOf('://') !== -1) { return u; }
    if (u.toLowerCase() === 'about:blank') { return 'about:blank'; }
    if (u.indexOf('.') !== -1 || u.indexOf(':') !== -1) { return 'https://' + u; }
    return 'https://www.google.com/search?q=' + encodeURIComponent(u);
  }
  function renderShortcuts() {
    row.querySelectorAll('.shortcut-tile').forEach(function (n) { n.remove(); });
    shortcuts.forEach(function (s, i) {
      var tile = document.createElement('div');
      tile.className = 'shortcut-tile'; tile.tabIndex = 0;
      var icon = s.photo ? '<img class="shortcut-photo" src="' + escapeHtml(s.photo) + '" alt="">' : escapeHtml((s.name || 'S').slice(0, 1));
      tile.innerHTML = '<span class="tile-circle">' + icon + '</span><span>' + escapeHtml(s.name || s.url) + '</span>';
      var rm = document.createElement('button');
      rm.className = 'shortcut-remove'; rm.type = 'button'; rm.textContent = '×'; rm.setAttribute('aria-label', 'Remove shortcut');
      rm.addEventListener('click', function (ev) { ev.stopPropagation(); shortcuts.splice(i, 1); saveShortcuts(shortcuts); renderShortcuts(); });
      tile.appendChild(rm);
      function go() { var u = normUrl(s.url); if (u) { location.href = u; } }
      tile.addEventListener('click', go);
      tile.addEventListener('keydown', function (ev) { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); go(); } });
      row.appendChild(tile);
    });
  }
  var modal = $('shortcut-modal'), mName = $('shortcut-name'), mUrl = $('shortcut-url'), mErr = $('shortcut-error');
  var mPhotoBtn = $('shortcut-photo-button'), mPhoto = $('shortcut-photo'), mPhotoPrev = $('shortcut-photo-preview'), mPhotoClear = $('shortcut-photo-clear');
  var photoData = '';
  function setPhoto(data) {
    photoData = data || '';
    if (photoData) {
      mPhotoPrev.src = photoData; mPhotoPrev.hidden = false; mPhotoClear.hidden = false;
    } else {
      mPhotoPrev.removeAttribute('src'); mPhotoPrev.hidden = true; mPhotoClear.hidden = true;
    }
  }
  function resetPhoto() { mPhoto.value = ''; setPhoto(''); }
  function openModal() {
    mErr.textContent = ''; mName.value = ''; mUrl.value = ''; resetPhoto();
    modal.classList.add('open'); setTimeout(function () { mName.focus(); }, 30);
  }
  function closeModal() { modal.classList.remove('open'); }
  $('add-shortcut').addEventListener('click', openModal);
  $('shortcut-cancel').addEventListener('click', closeModal);
  mPhotoBtn.addEventListener('click', function () { mPhoto.click(); });
  mPhotoClear.addEventListener('click', function () { resetPhoto(); });
  mPhoto.addEventListener('change', function () {
    var f = mPhoto.files && mPhoto.files[0];
    if (!f) { setPhoto(''); return; }
    var reader = new FileReader();
    reader.onload = function () {
      var result = String(reader.result || '');
      if (result.indexOf('data:image/') === 0) { setPhoto(result); } else { mErr.textContent = 'Choose an image file'; }
    };
    reader.onerror = function () { mErr.textContent = 'Could not read that image'; };
    reader.readAsDataURL(f);
  });
  modal.addEventListener('click', function (e) { if (e.target === modal) { closeModal(); } });
  $('shortcut-save').addEventListener('click', function () {
    var name = mName.value.trim(), url = mUrl.value.trim();
    if (!name) { mErr.textContent = 'Name is required'; return; }
    if (!url) { mErr.textContent = 'URL is required'; return; }
    var item = { name: name, url: url };
    if (photoData) { item.photo = photoData; }
    shortcuts.push(item); saveShortcuts(shortcuts); renderShortcuts();
    mName.value = ''; mUrl.value = ''; resetPhoto(); closeModal();
  });
  renderShortcuts();
})();
</script>
</body>
</html>
"##;

/// Whether a URL should show the built-in start page rather than a blank page.
pub fn is_start_page(url: &str) -> bool {
    url.eq_ignore_ascii_case(START_PAGE_URL)
}

// ---------------------------------------------------------------------------
// Ask Seyrix pages
// ---------------------------------------------------------------------------

/// Pseudo-URL scheme for Ask Seyrix answer pages. These are `load_html`
/// documents — the engine reports `about:blank` — so the app keeps this URL
/// as the canonical history/address entry and maps the finish event back.
pub const ASK_URL_PREFIX: &str = "seyrix://ask";

/// Whether `url` is an Ask Seyrix pseudo-URL (`seyrix://ask?q=…`).
pub fn is_ask_url(url: &str) -> bool {
    let rest = match url.get(..ASK_URL_PREFIX.len()) {
        Some(prefix) if prefix.eq_ignore_ascii_case(ASK_URL_PREFIX) => &url[ASK_URL_PREFIX.len()..],
        _ => return false,
    };
    rest.is_empty() || rest.starts_with('?') || rest.starts_with('/') || rest.starts_with('#')
}

/// Build the pseudo-URL stored in history for an Ask Seyrix query.
pub fn ask_url(query: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    format!("{ASK_URL_PREFIX}?q={encoded}")
}

/// Extract the `q` parameter from an Ask Seyrix pseudo-URL.
pub fn ask_query(url: &str) -> Option<String> {
    if !is_ask_url(url) {
        return None;
    }
    let query = url.split_once('?')?.1;
    let query = query.split('#').next().unwrap_or(query);
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == "q" {
            return Some(value.into_owned());
        }
    }
    None
}

/// Tab/title text for an Ask Seyrix page.
pub fn ask_title(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return "Ask Seyrix".to_string();
    }
    let count = trimmed.chars().count();
    if count > 48 {
        let short: String = trimmed.chars().take(48).collect();
        format!("Ask Seyrix — {short}…")
    } else {
        format!("Ask Seyrix — {trimmed}")
    }
}

/// The Ask Seyrix answer page: thinking state, answer container, error
/// state, and a follow-up box. The Rust side injects the result through
/// `window.__seyrixAsk.done(html)` / `.fail(message)`.
pub fn ask_page_html(query: &str) -> String {
    let escaped_query = crate::ask::escape_html(query);
    let title = crate::ask::escape_html(&ask_title(query));
    ASK_PAGE_TEMPLATE
        .replace("__TITLE__", &title)
        .replace("__QUERY__", &escaped_query)
}

const ASK_PAGE_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<style>
  :root { color-scheme: dark; --accent:#38bdf8; --ink:#e8eefc; --dim:#8ea3c4; --line:rgba(126,174,255,.20); }
  * { box-sizing: border-box; }
  html, body { height: 100%; }
  body {
    margin: 0; color: var(--ink);
    font-family: ui-sans-serif, system-ui, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
    background:
      radial-gradient(900px 480px at 50% -10%, rgba(56,189,248,.14), transparent 60%),
      radial-gradient(700px 420px at 85% 110%, rgba(37,99,235,.12), transparent 60%),
      #0b111e;
  }
  [hidden] { display: none !important; }
  main { max-width: 760px; margin: 0 auto; padding: 56px 24px 120px; }
  .brand { display: flex; align-items: center; gap: 10px; margin-bottom: 28px; }
  .brand .mark { color: var(--accent); font-size: 22px; }
  .brand .word { font-size: 20px; font-weight: 700; letter-spacing: .02em; }
  .brand .tag { margin-left: auto; font-size: 12px; color: var(--dim); letter-spacing: .08em; text-transform: uppercase; }
  .query {
    font-size: 15px; color: var(--dim); margin: 0 0 18px;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .query::before { content: "✦ "; color: var(--accent); }
  #thinking { display: flex; align-items: center; gap: 12px; color: var(--dim); font-size: 14px; }
  .spinner {
    width: 18px; height: 18px; border-radius: 50%; flex: 0 0 auto;
    border: 2px solid var(--line); border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  #answer { font-size: 15.5px; line-height: 1.65; }
  #answer h2, #answer h3, #answer h4 { color: var(--ink); margin: 1.2em 0 .5em; line-height: 1.3; }
  #answer h2 { font-size: 21px; } #answer h3 { font-size: 18px; } #answer h4 { font-size: 16px; }
  #answer p { margin: 0 0 .9em; }
  #answer ul, #answer ol { margin: 0 0 .9em; padding-left: 1.4em; }
  #answer li { margin-bottom: .3em; }
  #answer code {
    font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: .88em;
    background: rgba(125,190,255,.10); border: 1px solid var(--line);
    border-radius: 5px; padding: 1px 5px;
  }
  #answer pre {
    background: rgba(4,8,16,.75); border: 1px solid var(--line); border-radius: 10px;
    padding: 14px 16px; overflow-x: auto; margin: 0 0 1em;
  }
  #answer pre code { background: none; border: none; padding: 0; font-size: 13px; line-height: 1.55; }
  #answer a { color: var(--accent); }
  #answer blockquote {
    margin: 0 0 1em; padding: 2px 0 2px 14px; color: var(--dim);
    border-left: 3px solid var(--accent);
  }
  #answer hr { border: none; border-top: 1px solid var(--line); margin: 1.4em 0; }
  #ask-error {
    border: 1px solid rgba(251,113,133,.4); background: rgba(251,113,133,.08);
    border-radius: 12px; padding: 14px 16px; font-size: 14px;
  }
  #ask-error .row { display: flex; align-items: center; gap: 12px; margin-top: 10px; }
  #ask-error button, #followup button {
    font: inherit; color: var(--ink); background: var(--accent); border: none;
    border-radius: 8px; padding: 7px 14px; cursor: pointer; font-weight: 600;
  }
  #ask-error button.ghost, #search-link { background: none; color: var(--accent); font-weight: 500; }
  #followup {
    position: fixed; left: 50%; bottom: 28px; transform: translateX(-50%);
    width: min(720px, calc(100% - 48px)); display: flex; gap: 8px;
  }
  #followup-input {
    flex: 1; font: inherit; font-size: 14px; color: var(--ink);
    background: rgba(13,22,38,.9); border: 1px solid var(--line); border-radius: 999px;
    padding: 11px 18px; outline: none;
  }
  #followup-input:focus { border-color: var(--accent); }
  #search-link { display: inline-block; margin-top: 22px; font-size: 13px; color: var(--dim); text-decoration: none; }
  #search-link:hover { color: var(--accent); }
</style>
<style>
  /* Safari-style neutral dark layout for Ask Seyrix. */
  :root { color-scheme: dark; --accent:#0a84ff; --ink:#f5f5f7; --dim:#98989d; --line:rgba(255,255,255,.09); --surface:#2c2c2e; --surface-2:#323235; }
  body {
    background: #1c1c1e;
    color: var(--ink);
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif;
    -webkit-font-smoothing: antialiased;
  }
  main { max-width: 760px; padding: 34px 28px 150px; }
  .brand { margin: 0 0 30px; padding-bottom: 14px; gap: 8px; border-bottom: 1px solid var(--line); }
  .brand .mark { font-size: 16px; color: var(--accent); }
  .brand .word { font-size: 15px; font-weight: 600; letter-spacing: -0.01em; }
  .brand .tag { font-size: 11px; letter-spacing: .04em; text-transform: none; color: var(--dim); }
  .ask-head { display: flex; align-items: flex-start; gap: 14px; margin: 0 0 26px; }
  .ask-glyph {
    width: 30px; height: 30px; border-radius: 8px; flex: 0 0 auto; margin-top: 2px;
    display: grid; place-items: center; font-size: 14px;
    color: var(--accent); background: rgba(10,132,255,.14);
  }
  .query {
    font-size: 23px; font-weight: 700; line-height: 1.32; letter-spacing: -0.02em;
    color: var(--ink); margin: 0; white-space: normal; overflow: visible;
  }
  .query::before { content: none; }
  #thinking { color: var(--dim); font-size: 14px; }
  .spinner { border-color: rgba(255,255,255,.14); border-top-color: var(--accent); }
  #answer {
    font-size: 15.5px; line-height: 1.7; color: var(--ink);
    background: var(--surface); border: 1px solid var(--line); border-radius: 14px;
    padding: 20px 24px;
  }
  #answer:empty { display: none; }
  #answer h2, #answer h3, #answer h4 { margin: 1.1em 0 .5em; line-height: 1.35; font-weight: 650; }
  #answer h2:first-child, #answer h3:first-child, #answer p:first-child { margin-top: 0; }
  #answer h2 { font-size: 19px; } #answer h3 { font-size: 17px; } #answer h4 { font-size: 15.5px; }
  #answer p { margin: 0 0 .95em; }
  #answer ul, #answer ol { margin: 0 0 .95em; padding-left: 1.35em; }
  #answer li { margin-bottom: .35em; }
  #answer li::marker { color: var(--dim); }
  #answer code {
    font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: .86em;
    background: var(--surface-2); border: 1px solid var(--line); border-radius: 5px; padding: 1px 5px;
  }
  #answer pre {
    background: #161618; border: 1px solid var(--line); border-radius: 10px;
    padding: 14px 16px; overflow-x: auto; margin: 0 0 1em;
  }
  #answer pre code { background: none; border: none; padding: 0; font-size: 13px; line-height: 1.6; }
  #answer a { color: var(--accent); }
  #answer blockquote { margin: 0 0 1em; padding: 2px 0 2px 14px; color: var(--dim); border-left: 3px solid #48484a; }
  #answer hr { border: none; border-top: 1px solid var(--line); margin: 1.4em 0; }
  #answer table { border-collapse: collapse; width: 100%; margin: 0 0 1em; }
  #answer th, #answer td { border: 1px solid var(--line); padding: 7px 10px; text-align: left; }
  #ask-error {
    border: 1px solid var(--line); background: var(--surface);
    border-radius: 14px; padding: 18px 20px; font-size: 14px; color: var(--ink);
  }
  #ask-error .row { gap: 10px; margin-top: 14px; }
  #ask-error button, #followup button {
    font: inherit; font-size: 13px; font-weight: 600; color: #fff; background: var(--accent);
    border: none; border-radius: 9px; padding: 8px 16px; cursor: pointer;
  }
  #ask-error button:hover, #followup button:hover { filter: brightness(1.08); }
  #ask-error button.ghost, #search-link { background: none; color: var(--accent); font-weight: 500; }
  #search-instead { color: var(--accent); font-weight: 500; font-size: 13px; text-decoration: none; }
  #search-instead:hover { text-decoration: underline; }
  #followup {
    background: linear-gradient(180deg, rgba(28,28,30,0), #1c1c1e 34%);
    padding: 26px 0 24px; gap: 8px; align-items: center;
  }
  #followup-input {
    background: var(--surface); border: 1px solid rgba(255,255,255,.12); border-radius: 999px;
    padding: 12px 18px; font-size: 14px; color: var(--ink);
  }
  #followup-input::placeholder { color: var(--dim); }
  #followup-input:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(10,132,255,.24); }
  #followup button { border-radius: 999px; padding: 11px 20px; }
  #search-link { display: block; margin-top: 22px; font-size: 13px; color: var(--dim); }
  #search-link:hover { color: var(--ink); }
</style>
</head>
<body data-query="__QUERY__">
<main>
  <div class="brand"><span class="mark"><svg class="spark" viewBox="0 0 24 24" fill="currentColor" focusable="false"><path d="M12 1.2c.95 5.95 4.85 9.85 10.8 10.8C16.85 12.95 12.95 16.85 12 22.8 11.05 16.85 7.15 12.95 1.2 12 7.15 11.05 11.05 7.15 12 1.2Z"/></svg></span><span class="word">Seyrix</span><span class="tag">Ask Seyrix</span></div>
  <div class="ask-head"><span class="ask-glyph"><svg class="spark" viewBox="0 0 24 24" fill="currentColor" focusable="false"><path d="M12 1.2c.95 5.95 4.85 9.85 10.8 10.8C16.85 12.95 12.95 16.85 12 22.8 11.05 16.85 7.15 12.95 1.2 12 7.15 11.05 11.05 7.15 12 1.2Z"/></svg></span><p class="query">__QUERY__</p></div>

  <div id="thinking"><span class="spinner"></span><span>Seyrix is thinking…</span></div>

  <div id="answer" hidden></div>

  <div id="ask-error" hidden>
    <span id="ask-error-msg"></span>
    <div class="row">
      <button id="retry" type="button">Try again</button>
      <a id="search-instead" href="#">Search the web instead</a>
    </div>
  </div>

  <a id="search-link" href="#">Search the web instead</a>
</main>

<form id="followup">
  <input id="followup-input" type="text" placeholder="Ask a follow-up…" autocomplete="off" spellcheck="false">
  <button type="submit">Ask</button>
</form>

<script>
(function () {
  function $(id) { return document.getElementById(id); }
  var LAST = document.body.getAttribute('data-query') || '';
  var searchUrl = 'https://www.google.com/search?q=' + encodeURIComponent(LAST);
  $('search-link').href = searchUrl;
  $('search-instead').href = searchUrl;

  window.__seyrixAsk = {
    preview: function (html) {
      $('thinking').hidden = true;
      $('ask-error').hidden = true;
      $('answer').innerHTML = html;
      $('answer').hidden = false;
    },
    done: function (html) {
      window.__seyrixAsk.preview(html);
      window.scrollTo(0, 0);
    },
    fail: function (msg) {
      $('thinking').hidden = true;
      $('answer').hidden = true;
      $('ask-error-msg').textContent = msg || 'Ask Seyrix failed.';
      $('ask-error').hidden = false;
    }
  };

  function ask(text) {
    text = (text || '').trim();
    if (!text) { return; }
    if (window.ipc && window.ipc.postMessage) {
      $('thinking').hidden = false;
      $('answer').hidden = true;
      $('answer').innerHTML = '';
      $('ask-error').hidden = true;
      window.ipc.postMessage('seyrix:ask:' + text);
    }
  }

  $('followup').addEventListener('submit', function (event) {
    event.preventDefault();
    ask($('followup-input').value);
    $('followup-input').value = '';
  });
  $('retry').addEventListener('click', function () { ask(LAST); });
})();
</script>
</body>
</html>
"##;

// ---------------------------------------------------------------------------
// Built-in History and Downloads pages
// ---------------------------------------------------------------------------

/// Pseudo-URL for the built-in History page.
pub const HISTORY_PAGE_URL: &str = "seyrix://history";

/// Pseudo-URL for the built-in Downloads page.
pub const DOWNLOADS_PAGE_URL: &str = "seyrix://downloads";
/// Pseudo-URL for the Passwords & autofill page.
pub const PASSWORDS_PAGE_URL: &str = "seyrix://passwords";
/// Pseudo-URL for the Seyrix Account page.
pub const ACCOUNT_PAGE_URL: &str = "seyrix://account";
/// Pseudo-URL for the Customize profile page.
pub const CUSTOMIZE_PROFILE_PAGE_URL: &str = "seyrix://customize-profile";
/// Pseudo-URL for the Account & sync page.
pub const SYNC_PAGE_URL: &str = "seyrix://account-sync";
/// Pseudo-URL for the Manage profiles page.
pub const PROFILES_PAGE_URL: &str = "seyrix://profiles";
/// Pseudo-URL for the Browser settings page.
pub const SETTINGS_PAGE_URL: &str = "seyrix://settings";
/// Pseudo-URL for the Show all tabs page.
pub const TABS_PAGE_URL: &str = "seyrix://tabs";

/// Whether `url` is one of the built-in data pages.
pub fn is_builtin_page(url: &str) -> bool {
    [
        HISTORY_PAGE_URL,
        DOWNLOADS_PAGE_URL,
        PASSWORDS_PAGE_URL,
        ACCOUNT_PAGE_URL,
        CUSTOMIZE_PROFILE_PAGE_URL,
        SYNC_PAGE_URL,
        PROFILES_PAGE_URL,
        SETTINGS_PAGE_URL,
        TABS_PAGE_URL,
    ]
    .iter()
    .any(|candidate| url.eq_ignore_ascii_case(candidate))
}

pub fn is_history_page(url: &str) -> bool {
    url.eq_ignore_ascii_case(HISTORY_PAGE_URL)
}

pub fn is_downloads_page(url: &str) -> bool {
    url.eq_ignore_ascii_case(DOWNLOADS_PAGE_URL)
}

/// Escape text for use inside a double-quoted HTML attribute.
fn attr_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn site_dot(url: &str) -> &'static str {
    const DOTS: [&str; 7] = [
        "#0a84ff", "#30d158", "#ff9f0a", "#ff375f", "#bf5af2", "#64d2ff", "#ffd60a",
    ];
    let hash = url.bytes().fold(0usize, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as usize)
    });
    DOTS[hash % DOTS.len()]
}

const HISTORY_PAGE_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>History</title>
<style>
  :root { color-scheme: dark; --bg:#1c1c1e; --surface:#2c2c2e; --row:#323235; --line:rgba(255,255,255,.08); --text:#f5f5f7; --dim:#98989d; --accent:#0a84ff; }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--text); font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif; font-size: 14px; -webkit-font-smoothing: antialiased; }
  .wrap { max-width: 780px; margin: 0 auto; padding: 40px 28px 80px; }
  header { display: flex; align-items: center; gap: 16px; margin-bottom: 20px; }
  h1 { font-size: 26px; font-weight: 700; letter-spacing: -0.02em; margin: 0; }
  .count { color: var(--dim); font-size: 13px; margin-top: 4px; }
  .spacer { flex: 1; }
  button { font: inherit; font-size: 13px; color: var(--text); background: var(--surface); border: 1px solid var(--line); border-radius: 8px; padding: 7px 14px; cursor: pointer; }
  button:hover { background: #3a3a3d; }
  input[type=search] { width: 100%; font: inherit; color: var(--text); background: var(--surface); border: 1px solid var(--line); border-radius: 10px; padding: 10px 14px; outline: none; margin-bottom: 18px; }
  input[type=search]:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(10,132,255,.28); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li.empty { color: var(--dim); text-align: center; padding: 48px 0; }
  a.row { display: flex; align-items: center; gap: 12px; text-decoration: none; color: inherit; background: var(--row); border: 1px solid var(--line); border-radius: 10px; padding: 11px 14px; }
  a.row:hover { background: #3c3c40; border-color: rgba(255,255,255,.14); }
  .dot { width: 14px; height: 14px; border-radius: 4px; flex: 0 0 auto; }
  .meta { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .title { color: var(--text); font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .url { color: var(--dim); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hidden { display: none; }
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div><h1>History</h1><div class="count" id="count">__COUNT__</div></div>
    <div class="spacer"></div>
    __CLEAR__
  </header>
  <input id="q" type="search" placeholder="Search history" autocomplete="off" spellcheck="false">
  <ul id="list">__ITEMS__</ul>
</div>
<script>
(function () {
  var q = document.getElementById('q');
  var count = document.getElementById('count');
  var items = Array.prototype.slice.call(document.querySelectorAll('#list li.item'));
  var total = items.length;
  if (total > 0) {
    q.addEventListener('input', function () {
      var term = q.value.trim().toLowerCase();
      var shown = 0;
      items.forEach(function (li) {
        var hit = !term || (li.getAttribute('data-q') || '').indexOf(term) !== -1;
        li.classList.toggle('hidden', !hit);
        if (hit) { shown++; }
      });
      count.textContent = shown + ' of ' + total + (total === 1 ? ' entry' : ' entries');
    });
  }
  var clear = document.getElementById('clear-history');
  if (clear) {
    clear.addEventListener('click', function () {
      if (window.ipc && window.ipc.postMessage) { window.ipc.postMessage('seyrix:menu:clear-history'); }
    });
  }
})();
</script>
</body>
</html>
"##;

/// Add a light-theme override to a dark-only template when needed.
fn with_light_style(html: String, light: bool) -> String {
    if !light {
        return html;
    }
    html.replacen(
        "</head>",
        "<style>:root{--bg:#f5f5f7;--surface:#ffffff;--row:#ffffff;--line:rgba(0,0,0,.10);--text:#1c1c1e;--dim:#6e6e73;--accent:#007aff} a.row:hover,button:hover{background:#f0f0f2} input[type=search]{background:#fff}</style></head>",
        1,
    )
}

/// Render the built-in History page for the stored `(title, url)` entries.
pub fn history_page_html(entries: &[(String, String)], light: bool) -> String {
    let mut items = String::new();
    for (title, url) in entries {
        let title = if title.trim().is_empty() { url.as_str() } else { title.as_str() };
        let search = format!("{} {}", title, url).to_lowercase();
        items.push_str(&format!(
            "<li class=\"item\" data-q=\"{}\"><a class=\"row\" href=\"{}\"><span class=\"dot\" style=\"background:{}\"></span><span class=\"meta\"><span class=\"title\">{}</span><span class=\"url\">{}</span></span></a></li>\n",
            attr_escape(&search),
            attr_escape(url),
            site_dot(url),
            crate::ask::escape_html(title),
            crate::ask::escape_html(url),
        ));
    }
    let (count, clear) = if entries.is_empty() {
        items = "<li class=\"empty\">No history yet. Pages you visit will appear here.</li>\n".to_string();
        ("0 entries".to_string(), String::new())
    } else {
        (
            format!(
                "{} entr{}",
                entries.len(),
                if entries.len() == 1 { "y" } else { "ies" }
            ),
            "<button id=\"clear-history\" type=\"button\">Clear history</button>".to_string(),
        )
    };
    with_light_style(
        HISTORY_PAGE_TEMPLATE
            .replace("__COUNT__", &count)
            .replace("__CLEAR__", &clear)
            .replace("__ITEMS__", &items),
        light,
    )
}

const DOWNLOADS_PAGE_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Downloads</title>
<style>
  :root { color-scheme: dark; --bg:#1c1c1e; --surface:#2c2c2e; --row:#323235; --line:rgba(255,255,255,.08); --text:#f5f5f7; --dim:#98989d; --accent:#0a84ff; }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--text); font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif; font-size: 14px; -webkit-font-smoothing: antialiased; }
  .wrap { max-width: 780px; margin: 0 auto; padding: 40px 28px 80px; }
  h1 { font-size: 26px; font-weight: 700; letter-spacing: -0.02em; margin: 0; }
  .count { color: var(--dim); font-size: 13px; margin-top: 4px; }
  header { margin-bottom: 22px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li.empty { color: var(--dim); text-align: center; padding: 48px 0; }
  .row { background: var(--row); border: 1px solid var(--line); border-radius: 10px; padding: 12px 14px; display: flex; align-items: center; gap: 12px; }
  .icon { width: 30px; height: 30px; border-radius: 8px; background: var(--surface); display: grid; place-items: center; color: var(--dim); flex: 0 0 auto; font-size: 15px; }
  .meta { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { color: var(--text); font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--dim); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ok { color: #30d158; }
  .fail { color: #ff453a; }
</style>
</head>
<body>
<div class="wrap">
  <header><h1>Downloads</h1><div class="count">__COUNT__</div></header>
  <ul>__ITEMS__</ul>
</div>
</body>
</html>
"##;

/// Render the built-in Downloads page for `(name, status, url, path)` items.
pub fn downloads_page_html(
    downloads: &[(String, String, String, String)],
    light: bool,
) -> String {
    let mut items = String::new();
    for (name, status, url, path) in downloads {
        let class = if status == "Failed" { "fail" } else { "ok" };
        let mut sub = format!(
            "<span class=\"{class}\">{}</span> · {}",
            crate::ask::escape_html(status),
            crate::ask::escape_html(url)
        );
        if !path.is_empty() {
            sub.push_str(&format!(" · {}", crate::ask::escape_html(path)));
        }
        items.push_str(&format!(
            "<li><div class=\"row\"><span class=\"icon\">↓</span><span class=\"meta\"><span class=\"name\">{}</span><span class=\"sub\">{}</span></span></div></li>\n",
            crate::ask::escape_html(name),
            sub,
        ));
    }
    let count = if downloads.is_empty() {
        items = "<li class=\"empty\">No downloads yet. Files you download will appear here.</li>\n".to_string();
        "0 items".to_string()
    } else {
        format!(
            "{} item{}",
            downloads.len(),
            if downloads.len() == 1 { "" } else { "s" }
        )
    };
    with_light_style(
        DOWNLOADS_PAGE_TEMPLATE
            .replace("__COUNT__", &count)
            .replace("__ITEMS__", &items),
        light,
    )
}

// ---------------------------------------------------------------------------
// Profile and settings pages
// ---------------------------------------------------------------------------

const PAGE_ACCENT_HEX: [&str; 5] = ["#0a84ff", "#5e5ce6", "#bf5af2", "#30d158", "#ff375f"];

const DATA_PAGE_CSS: &str = r##"
:root { color-scheme: dark; --bg:#1c1c1e; --surface:#2c2c2e; --row:#323235; --row-hover:#3c3c40; --line:rgba(255,255,255,.09); --line-strong:rgba(255,255,255,.2); --text:#f5f5f7; --dim:#98989d; --accent:#0a84ff; --input:#323235; --danger:#ff453a; --good:#30d158; }
html.light { color-scheme: light; --bg:#f5f5f7; --surface:#ffffff; --row:#ffffff; --row-hover:#f0f0f2; --line:rgba(0,0,0,.10); --line-strong:rgba(0,0,0,.2); --text:#1c1c1e; --dim:#6e6e73; --accent:#007aff; --input:#ffffff; --danger:#d70015; --good:#248a3d; }
* { box-sizing: border-box; }
body { margin:0; background:var(--bg); color:var(--text); font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI",system-ui,sans-serif; font-size:14px; -webkit-font-smoothing:antialiased; }
.wrap { max-width:780px; margin:0 auto; padding:40px 28px 80px; }
h1 { font-size:26px; font-weight:700; letter-spacing:-.02em; margin:0 0 4px; }
h2 { font-size:12px; font-weight:600; letter-spacing:.06em; text-transform:uppercase; color:var(--dim); margin:26px 0 8px; }
.sub { color:var(--dim); font-size:13px; }
.card { background:var(--surface); border:1px solid var(--line); border-radius:12px; padding:16px 18px; }
.card + .card { margin-top:8px; }
.row { display:flex; align-items:center; gap:12px; }
.grow { flex:1; min-width:0; }
.name { font-weight:600; }
.dim { color:var(--dim); font-size:12px; }
label { display:block; font-size:12px; color:var(--dim); margin:12px 0 5px; }
input[type=text], input[type=password] { width:100%; font:inherit; color:var(--text); background:var(--input); border:1px solid var(--line); border-radius:8px; padding:9px 12px; outline:none; }
input[type=text]:focus, input[type=password]:focus { border-color:var(--accent); box-shadow:0 0 0 3px rgba(10,132,255,.28); }
button, .btn { font:inherit; font-size:13px; font-weight:500; color:var(--text); background:var(--surface); border:1px solid var(--line); border-radius:8px; padding:7px 14px; cursor:pointer; text-decoration:none; display:inline-flex; align-items:center; gap:6px; }
button:hover, .btn:hover { background:var(--row-hover); }
button.primary { background:var(--accent); border-color:transparent; color:#fff; font-weight:600; }
button.primary:hover { filter:brightness(1.08); background:var(--accent); }
button.danger { color:var(--danger); }
button:disabled { opacity:.45; cursor:default; }
.actions { display:flex; gap:8px; align-items:center; margin-top:16px; flex-wrap:wrap; }
.toggle { display:flex; align-items:center; justify-content:space-between; gap:16px; padding:12px 0; border-top:1px solid var(--line); }
.toggle:first-child { border-top:0; padding-top:0; }
.toggle:last-child { padding-bottom:0; }
.toggle input { width:38px; height:22px; accent-color:var(--accent); cursor:pointer; flex:0 0 auto; }
.badge { font-size:11px; color:var(--accent); background:rgba(10,132,255,.16); border-radius:5px; padding:2px 7px; }
.avatar { width:40px; height:40px; border-radius:50%; display:inline-flex; align-items:center; justify-content:center; color:#fff; font-weight:700; font-size:16px; flex:0 0 auto; }
.swatches { display:flex; gap:10px; margin-top:6px; }
.swatch { width:26px; height:26px; border-radius:50%; border:2px solid transparent; padding:0; cursor:pointer; }
.swatch.on { border-color:var(--text); }
.opt { display:flex; align-items:center; gap:10px; padding:10px 12px; border:1px solid var(--line); border-radius:9px; cursor:pointer; margin-top:8px; }
.opt:first-of-type { margin-top:0; }
.opt input { accent-color:var(--accent); }
"##;

const SEND_HELPER_JS: &str = r#"
function seyrixSend(message) {
  if (window.ipc && window.ipc.postMessage) { window.ipc.postMessage(message); }
}
"#;

fn avatar_span(badge: &str, accent: usize) -> String {
    let color = PAGE_ACCENT_HEX[accent.min(PAGE_ACCENT_HEX.len() - 1)];
    format!(
        "<span class=\"avatar\" style=\"background:{}\">{}</span>",
        color,
        crate::ask::escape_html(badge)
    )
}

fn data_page(title: &str, subtitle: &str, light: bool, body: &str, script: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"{cls}>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{css}</style>\n</head>\n<body>\n<div class=\"wrap\">\n<h1>{title}</h1>\n<div class=\"sub\">{subtitle}</div>\n{body}\n</div>\n<script>{send}{script}</script>\n</body>\n</html>\n",
        cls = if light { " class=\"light\"" } else { "" },
        title = crate::ask::escape_html(title),
        subtitle = crate::ask::escape_html(subtitle),
        css = DATA_PAGE_CSS,
        body = body,
        send = SEND_HELPER_JS,
        script = script,
    )
}

/// Passwords & autofill page.
pub fn passwords_page_html(
    light: bool,
    save_passwords: bool,
    autofill: bool,
    profile_name: &str,
) -> String {
    let body = format!(
        r##"<h2>Profile</h2>
<div class="card"><div class="row"><div class="grow"><div class="name">{name}</div><div class="dim">Saved passwords stay on this device for this profile.</div></div></div></div>
<h2>Saved passwords</h2>
<div class="card"><div class="name">No saved passwords yet</div><div class="dim">Seyrix can offer to save passwords on supported sites.</div></div>
<h2>Options</h2>
<div class="card">
  <div class="toggle"><div><div class="t">Offer to save passwords</div><div class="dim">Ask before saving a password you type.</div></div><input id="save-pw" type="checkbox" {save}></div>
  <div class="toggle"><div><div class="t">Autofill forms and passwords</div><div class="dim">Fill saved passwords and form fields for you.</div></div><input id="autofill" type="checkbox" {auto}></div>
</div>
<div class="actions"><button id="save" class="primary" type="button">Save</button><a class="btn" href="seyrix://settings">Browser settings</a></div>"##,
        name = crate::ask::escape_html(profile_name),
        save = if save_passwords { "checked" } else { "" },
        auto = if autofill { "checked" } else { "" },
    );
    let script = r#"
document.getElementById('save').addEventListener('click', function () {
  var p = new URLSearchParams();
  p.set('save', document.getElementById('save-pw').checked ? '1' : '0');
  p.set('autofill', document.getElementById('autofill').checked ? '1' : '0');
  seyrixSend('seyrix:page:passwords?' + p.toString());
});
"#;
    data_page(
        "Passwords & Autofill",
        "Seyrix saves your passwords for this profile.",
        light,
        &body,
        script,
    )
}

/// The Seyrix Account page with the Google connection form.
pub fn account_page_html(
    light: bool,
    name: &str,
    badge: &str,
    accent: usize,
    email: &str,
    client_id: &str,
    client_secret: &str,
) -> String {
    let status = if email.is_empty() {
        "Local profile · not signed in".to_string()
    } else {
        format!("Connected: {email}")
    };
    let google_card = if email.is_empty() {
        format!(
            r##"<div class="card">
  <div class="dim">Paste an OAuth client ID from Google Cloud Console (Desktop app), then connect.</div>
  <label for="cid">Client ID</label><input id="cid" type="text" value="{cid}" placeholder="xxxx.apps.googleusercontent.com" autocomplete="off" spellcheck="false">
  <label for="csec">Client secret</label><input id="csec" type="password" value="{csec}" placeholder="GOCSPX-…" autocomplete="off" spellcheck="false">
</div>"##,
            cid = attr_escape(client_id),
            csec = attr_escape(client_secret),
        )
    } else {
        format!(
            r##"<div class="card"><div class="name">Google account</div><div class="dim">Connected: {email}</div><div class="dim">Your Google name and photo sync to this profile.</div></div>"##,
            email = crate::ask::escape_html(email),
        )
    };
    let connect_label = if email.is_empty() {
        "Connect Google account"
    } else {
        "Reconnect Google account"
    };
    let body = format!(
        r##"<h2>Profile</h2>
<div class="card"><div class="row">{avatar}<div class="grow"><div class="name">{name}</div><div class="dim">{status}</div></div><span class="badge">{session}</span></div>
  <div class="actions"><a class="btn" href="seyrix://customize-profile">Customize profile</a><a class="btn" href="seyrix://profiles">Manage profiles</a><button class="danger" id="signout" type="button">Sign out</button></div>
</div>
<h2>Google account</h2>
{google_card}
<div class="actions"><button id="connect" class="primary" type="button">{connect_label}</button><a class="btn" href="seyrix://account-sync">Account &amp; sync</a></div>"##,
        avatar = avatar_span(badge, accent),
        name = crate::ask::escape_html(name),
        status = crate::ask::escape_html(&status),
        session = if name == "Guest" { "Guest" } else { "Local" },
        google_card = google_card,
        connect_label = connect_label,
    );
    let script = r#"
document.getElementById('signout').addEventListener('click', function () {
  seyrixSend('seyrix:page:profiles?signout=1');
});
document.getElementById('connect').addEventListener('click', function () {
  var p = new URLSearchParams();
  var cid = document.getElementById('cid');
  var csec = document.getElementById('csec');
  if (cid) { p.set('client_id', cid.value.trim()); }
  if (csec) { p.set('client_secret', csec.value.trim()); }
  p.set('signin', '1');
  seyrixSend('seyrix:page:google?' + p.toString());
});
"#;
    data_page("Seyrix Account", "Profile and Google connection.", light, &body, script)
}

/// Customize profile page: name, avatar letter, and accent color.
pub fn customize_profile_page_html(
    light: bool,
    name: &str,
    badge: &str,
    accent: usize,
    can_edit: bool,
) -> String {
    let mut swatches = String::new();
    for (index, color) in PAGE_ACCENT_HEX.iter().enumerate() {
        swatches.push_str(&format!(
            "<button type=\"button\" class=\"swatch{}\" data-i=\"{index}\" style=\"background:{color}\" aria-label=\"Accent {}\"></button>",
            if index == accent { " on" } else { "" },
            index + 1
        ));
    }
    let note = if can_edit {
        format!("Changes apply to {}.", crate::ask::escape_html(name))
    } else {
        "The Guest profile cannot be saved.".to_string()
    };
    let body = format!(
        r##"<div class="card"><div class="row">{avatar}<div class="grow"><div class="name">{name}</div><div class="dim">{note}</div></div></div></div>
<h2>Profile details</h2>
<div class="card">
  <label for="name">Profile name</label><input id="name" type="text" value="{name}" maxlength="32" autocomplete="off">
  <label for="avatar">Avatar letter</label><input id="avatar" type="text" value="{badge}" maxlength="2" autocomplete="off" style="width:90px">
  <label>Accent color</label>
  <div class="swatches">{swatches}</div>
</div>
<div class="actions"><button id="save" class="primary" type="button">Save</button><a class="btn" href="seyrix://account">Back to account</a></div>"##,
        avatar = avatar_span(badge, accent),
        name = crate::ask::escape_html(name),
        badge = crate::ask::escape_html(badge),
        note = note,
        swatches = swatches,
    );
    let script = format!(
        r#"
var accent = {accent};
var locked = {locked};
Array.prototype.forEach.call(document.querySelectorAll('.swatch'), function (b) {{
  b.addEventListener('click', function () {{
    accent = Number(b.getAttribute('data-i'));
    Array.prototype.forEach.call(document.querySelectorAll('.swatch'), function (x) {{ x.classList.remove('on'); }});
    b.classList.add('on');
  }});
}});
document.getElementById('save').addEventListener('click', function () {{
  if (locked) {{ return; }}
  var p = new URLSearchParams();
  p.set('name', document.getElementById('name').value.trim());
  p.set('avatar', document.getElementById('avatar').value.trim());
  p.set('accent', String(accent));
  seyrixSend('seyrix:page:profile?' + p.toString());
}});
"#,
        accent = accent,
        locked = if can_edit { "false" } else { "true" },
    );
    data_page("Customize profile", &note, light, &body, &script)
}

/// Account & sync page.
pub fn sync_page_html(
    light: bool,
    name: &str,
    id: u64,
    guest: bool,
    email: &str,
) -> String {
    let google = if email.is_empty() {
        "Not connected".to_string()
    } else {
        email.to_string()
    };
    let body = format!(
        r##"<h2>Account</h2>
<div class="card">
  <div class="row"><div class="grow"><div class="dim">Profile</div><div class="name">{name}</div></div></div>
  <div class="row" style="margin-top:12px"><div class="grow"><div class="dim">Profile ID</div><div class="name">{id}</div></div></div>
  <div class="row" style="margin-top:12px"><div class="grow"><div class="dim">Session</div><div class="name">{session}</div></div></div>
  <div class="row" style="margin-top:12px"><div class="grow"><div class="dim">Google account</div><div class="name">{google}</div></div></div>
</div>
<h2>Sync</h2>
<div class="card"><div class="name">Stays on this device</div><div class="dim">Sync is not configured for this build. Bookmarks, history, and shortcuts stay on this device and are kept for each profile.</div></div>
<div class="actions"><a class="btn" href="seyrix://account">Open account</a><a class="btn" href="seyrix://profiles">Manage profiles</a><button class="danger" id="signout" type="button">Sign out</button></div>"##,
        name = crate::ask::escape_html(name),
        id = id,
        session = if guest { "Guest (temporary)" } else { "Local" },
        google = crate::ask::escape_html(&google),
    );
    let script = r#"
document.getElementById('signout').addEventListener('click', function () {
  seyrixSend('seyrix:page:profiles?signout=1');
});
"#;
    data_page(
        "Account & sync",
        "Your profile, session, and sync status.",
        light,
        &body,
        script,
    )
}

/// Manage profiles page. Each entry is `(id, name, badge, accent, email, active)`.
pub fn profiles_page_html(
    light: bool,
    profiles: &[(u64, String, String, usize, String, bool)],
    guest: bool,
    can_remove: bool,
) -> String {
    let mut cards = String::new();
    for (id, name, badge, accent, email, active) in profiles {
        let status = if email.is_empty() {
            "Local".to_string()
        } else {
            format!("Local · {email}")
        };
        let badge_html = if *active {
            "<span class=\"badge\">Active</span>".to_string()
        } else {
            String::new()
        };
        let switch = if *active {
            String::new()
        } else {
            format!(
                "<button type=\"button\" data-cmd=\"select\" data-val=\"{id}\">Switch</button>"
            )
        };
        let remove = if can_remove {
            format!(
                "<button type=\"button\" class=\"danger\" data-cmd=\"remove\" data-val=\"{id}\">Remove</button>"
            )
        } else {
            String::new()
        };
        cards.push_str(&format!(
            "<div class=\"card\"><div class=\"row\">{avatar}<div class=\"grow\"><div class=\"name\">{name} {badge_html}</div><div class=\"dim\">{status}</div></div>{switch}{remove}</div></div>\n",
            avatar = avatar_span(badge, *accent),
            name = crate::ask::escape_html(name),
            badge_html = badge_html,
            status = crate::ask::escape_html(&status),
            switch = switch,
            remove = remove,
        ));
    }
    let guest_badge = if guest {
        " <span class=\"badge\">Active</span>"
    } else {
        ""
    };
    let body = format!(
        r##"<h2>New profile</h2>
<div class="card"><div class="row"><input id="new-name" type="text" placeholder="Profile name" maxlength="32" autocomplete="off" class="grow"><button id="add" class="primary" type="button">Add</button></div><div class="dim" style="margin-top:8px">Each profile keeps its own bookmarks, shortcuts, and history.</div></div>
<h2>Profiles</h2>
{cards}<h2>Guest</h2>
<div class="card"><div class="row">{guest_avatar}<div class="grow"><div class="name">Guest profile{guest_badge}</div><div class="dim">Temporary · isolated bookmarks</div></div><button type="button" data-cmd="guest">Open Guest</button></div></div>
<div class="actions"><a class="btn" href="seyrix://account">Back to account</a></div>"##,
        cards = cards,
        guest_avatar = avatar_span("G", 4),
        guest_badge = guest_badge,
    );
    let script = r#"
document.getElementById('add').addEventListener('click', function () {
  var input = document.getElementById('new-name');
  var name = input.value.trim();
  if (!name) { return; }
  var p = new URLSearchParams();
  p.set('add', name);
  seyrixSend('seyrix:page:profiles?' + p.toString());
});
document.getElementById('new-name').addEventListener('keydown', function (e) {
  if (e.key === 'Enter') { document.getElementById('add').click(); }
});
document.addEventListener('click', function (e) {
  var b = e.target.closest ? e.target.closest('button[data-cmd]') : null;
  if (!b) { return; }
  var p = new URLSearchParams();
  p.set(b.getAttribute('data-cmd'), b.getAttribute('data-val') || '1');
  seyrixSend('seyrix:page:profiles?' + p.toString());
});
"#;
    data_page(
        "Manage profiles",
        "Each profile keeps its own bookmarks and shortcuts.",
        light,
        &body,
        script,
    )
}

/// Browser settings page: theme and tab theme sync.
pub fn settings_page_html(
    light: bool,
    theme: &str,
    sync_tabs: bool,
    install_message: Option<&str>,
) -> String {
    let dark_checked = if theme == "dark" { " checked" } else { "" };
    let light_checked = if theme == "light" { " checked" } else { "" };
    let install_msg = install_message
        .map(|msg| format!("<div class=\"msg\">{}</div>", crate::ask::escape_html(msg)))
        .unwrap_or_default();
    let body = format!(
        r##"<h2>Browser theme</h2>
<div class="card">
  <div class="dim">Pick the theme Seyrix uses for its built-in pages.</div>
  <label class="opt"><input type="radio" name="theme" value="dark"{dark}><span><span class="name">Dark</span><div class="dim">Neutral dark gray with the blue accent, like Safari dark mode.</div></span></label>
  <label class="opt"><input type="radio" name="theme" value="light"{light}><span><span class="name">Light</span><div class="dim">Light gray with the blue accent, like Safari light mode.</div></span></label>
</div>
<h2>Tabs</h2>
<div class="card">
  <div class="toggle"><div><div class="t">Sync every tab with the browser theme</div><div class="dim">Built-in pages such as New Tab, History, Downloads, and profile pages use the browser theme colors.</div></div><input id="sync" type="checkbox"{sync}></div>
</div>
<div class="actions"><button id="save" class="primary" type="button">Save</button><a class="btn" href="seyrix://account">Account</a></div>
<h2>Install</h2>
<div class="card"><div class="row"><div class="grow"><div class="name">Install Seyrix Browser</div><div class="dim">Copy the app to your user folder and add Desktop and Start Menu shortcuts.</div></div><button id="install" class="primary" type="button">Install</button></div>{install_msg}</div>"##,
        dark = dark_checked,
        light = light_checked,
        sync = if sync_tabs { " checked" } else { "" },
        install_msg = install_msg,
    );
    let script = r#"
document.getElementById('save').addEventListener('click', function () {
  var picked = document.querySelector('input[name=theme]:checked');
  var p = new URLSearchParams();
  p.set('theme', picked ? picked.value : 'dark');
  p.set('sync', document.getElementById('sync').checked ? '1' : '0');
  seyrixSend('seyrix:page:settings?' + p.toString());
});
document.getElementById('install').addEventListener('click', function () {
  seyrixSend('seyrix:page:install?go=1');
});
"#;
    data_page(
        "Browser settings",
        "Customize how Seyrix looks and behaves.",
        light,
        &body,
        script,
    )
}

/// Show all tabs page. Each entry is `(id, title, dot_color, active)`.
pub fn tabs_page_html(light: bool, tabs: &[(u64, String, String, bool)]) -> String {
    let mut cards = String::new();
    for (id, title, color, active) in tabs {
        let badge = if *active {
            "<span class=\"badge\">Active</span>"
        } else {
            ""
        };
        let open = if *active {
            String::new()
        } else {
            format!(
                "<button type=\"button\" class=\"primary\" data-cmd=\"select\" data-val=\"{id}\">Open</button>"
            )
        };
        cards.push_str(&format!(
            "<div class=\"card\"><div class=\"row\"><span class=\"avatar\" style=\"background:{color};border-radius:5px;width:14px;height:14px\"></span><div class=\"grow\"><div class=\"name\">{title} {badge}</div></div>{open}<button type=\"button\" class=\"danger\" data-cmd=\"close\" data-val=\"{id}\">Close</button></div></div>\n",
            color = color,
            title = crate::ask::escape_html(title),
            badge = badge,
            open = open,
            id = id,
        ));
    }
    let count = if tabs.is_empty() {
        cards = "<div class=\"card\"><div class=\"name\">No other open tabs</div><div class=\"dim\">Tabs you open will appear here.</div></div>".to_string();
        "0 tabs".to_string()
    } else {
        format!(
            "{} tab{}",
            tabs.len(),
            if tabs.len() == 1 { "" } else { "s" }
        )
    };
    let body = format!(
        "<div class=\"dim\" style=\"margin-bottom:14px\">{count}</div>{cards}<div class=\"actions\"><a class=\"btn\" href=\"seyrix://settings\">Browser settings</a></div>"
    );
    let script = r#"
document.addEventListener('click', function (e) {
  var b = e.target.closest ? e.target.closest('button[data-cmd]') : null;
  if (!b) { return; }
  var p = new URLSearchParams();
  p.set(b.getAttribute('data-cmd'), b.getAttribute('data-val'));
  seyrixSend('seyrix:page:tabs?' + p.toString());
});
"#;
    data_page(
        "All tabs",
        "Every tab that is open in this window.",
        light,
        &body,
        script,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_pages_escape_content() {
        let html = history_page_html(&[("<b>Hi</b>".to_string(), "https://example.com/?a=\"x\"".to_string())], false);
        assert!(html.contains("&lt;b&gt;Hi&lt;/b&gt;"));
        assert!(!html.contains("<b>Hi</b>"));
        assert!(html.contains("https://example.com/?a=&quot;x&quot;"));
        assert!(is_builtin_page(HISTORY_PAGE_URL));
        assert!(is_builtin_page(DOWNLOADS_PAGE_URL));
        assert!(!is_builtin_page("https://history.example/"));
    }

    #[test]
    fn ask_url_round_trips_query() {
        let url = ask_url("what is rust & why?");
        assert!(is_ask_url(&url));
        assert_eq!(ask_query(&url).as_deref(), Some("what is rust & why?"));
    }

    #[test]
    fn ask_url_rejects_lookalikes() {
        assert!(!is_ask_url("seyrix://asker"));
        assert!(!is_ask_url("https://example.com"));
        assert!(!is_ask_url("about:blank"));
        assert_eq!(ask_query("seyrix://ask"), None);
    }

    #[test]
    fn ask_page_escapes_query() {
        let html = ask_page_html("<b>hi</b>");
        assert!(html.contains("&lt;b&gt;hi&lt;/b&gt;"));
        assert!(!html.contains("<b>hi</b>"));
        assert!(html.contains("<title>Ask Seyrix — &lt;b&gt;hi&lt;/b&gt;</title>"));
    }
}
