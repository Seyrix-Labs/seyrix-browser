//! Seyrix Browser entry point.
//!
//! Usage:
//!   seyrix-browser [URL]
//!   seyrix-browser --exit-after-seconds 12 [URL]   (automated smoke tests)
//!   seyrix-browser --load-timeout-seconds 5 [URL]
//!   seyrix-browser --help

// Hide the console window on Windows for debug and release builds alike.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::time::Duration;

use eframe::egui;
use seyrix_browser::app::BrowserApp;

/// Ask Windows 11 to round the window corners and use a dark frame.
/// Older Windows versions do not support this and ignore the call.
#[cfg(target_os = "windows")]
fn apply_window_rounding(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Load dwmapi at runtime so the GNU toolchain does not need its import library.
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
        fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
    }

    type DwmSetWindowAttributeFn = unsafe extern "system" fn(
        hwnd: *mut std::ffi::c_void,
        attribute: u32,
        value: *const std::ffi::c_void,
        size: u32,
    ) -> i32;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;

    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as *mut std::ffi::c_void;

    let module_name: Vec<u16> = "dwmapi.dll"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let corner = DWMWCP_ROUND;
    let dark = 1u32;
    unsafe {
        let module = LoadLibraryW(module_name.as_ptr());
        if module.is_null() {
            return;
        }
        let symbol = GetProcAddress(module, b"DwmSetWindowAttribute\0".as_ptr());
        if symbol.is_null() {
            return;
        }
        let set_attribute: DwmSetWindowAttributeFn = std::mem::transmute(symbol);
        let _ = set_attribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = set_attribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_rounding(_cc: &eframe::CreationContext<'_>) {}

/// On Linux, wry renders pages with WebKitGTK, which needs GTK initialized on
/// the main thread and an X11 window handle (XWayland works on Wayland).
#[cfg(all(unix, not(target_os = "macos")))]
fn init_linux_web_engine() {
    if std::env::var_os("WINIT_UNIX_BACKEND").is_none() {
        std::env::set_var("WINIT_UNIX_BACKEND", "x11");
    }
    if let Err(error) = gtk::init() {
        eprintln!("[browser] could not initialize GTK: {error}");
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn init_linux_web_engine() {}

/// Draw the taskbar/window icon: the Seyrix four-point star in white on a
/// rounded Apple-blue tile. Rendered here so the app needs no image files.
fn taskbar_icon(size: u32) -> egui::IconData {
    let s = size as f32;
    let half = s / 2.0;
    let corner = s * 0.225;
    let star_reach = s * 0.37;
    let star_threshold = star_reach.sqrt();
    let tile = [10.0_f32, 132.0, 255.0];
    let ink = [255.0_f32, 255.0, 255.0];
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let samples = 4;
    for y in 0..size {
        for x in 0..size {
            let mut cover = 0.0_f32;
            let mut r_sum = 0.0_f32;
            let mut g_sum = 0.0_f32;
            let mut b_sum = 0.0_f32;
            for sy in 0..samples {
                for sx in 0..samples {
                    let px = x as f32 + (sx as f32 + 0.5) / samples as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / samples as f32;
                    let dx = (px - half).abs();
                    let dy = (py - half).abs();
                    // Rounded-square tile distance.
                    let qx = (dx - (half - corner)).max(0.0);
                    let qy = (dy - (half - corner)).max(0.0);
                    let dist = (qx * qx + qy * qy).sqrt()
                        + (dx - (half - corner)).max(dy - (half - corner)).min(0.0);
                    if dist > corner {
                        continue;
                    }
                    cover += 1.0;
                    // Concave four-point star: sqrt(|dx|) + sqrt(|dy|) <= sqrt(R).
                    let sx_d = px - half;
                    let sy_d = py - half;
                    let inside_star = sx_d.abs().sqrt() + sy_d.abs().sqrt() <= star_threshold;
                    let color = if inside_star { ink } else { tile };
                    r_sum += color[0];
                    g_sum += color[1];
                    b_sum += color[2];
                }
            }
            let total = (samples * samples) as f32;
            let index = ((y * size + x) * 4) as usize;
            if cover > 0.0 {
                rgba[index] = (r_sum / cover).round() as u8;
                rgba[index + 1] = (g_sum / cover).round() as u8;
                rgba[index + 2] = (b_sum / cover).round() as u8;
                rgba[index + 3] = ((cover / total) * 255.0).round() as u8;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

fn main() {
    let mut startup = None;
    let mut exit_after = None;
    let mut load_timeout = None;
    let mut debug_open_customize = false;
    let mut debug_open_account = false;
    let mut ask_query: Option<String> = None;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "Seyrix Browser\n\nUsage: seyrix-browser [URL] [options]\n\n\
                     Options:\n\
                     \x20 --exit-after-seconds N    close the window after N seconds\n\
                     \x20 --load-timeout-seconds N  show the timeout page after N seconds (default 20)\n\n\
                     URL is normalized: bare domains get https://, and file://, http://,\n\
                     https://, and about:blank are supported."
                );
                return;
            }
            "--exit-after-seconds" => {
                let value = args.next().unwrap_or_default();
                match value.parse::<f64>() {
                    Ok(seconds) if seconds.is_finite() && seconds > 0.0 => {
                        exit_after = Some(Duration::from_secs_f64(seconds));
                    }
                    _ => {
                        eprintln!("--exit-after-seconds expects a positive number, got {value:?}");
                        std::process::exit(2);
                    }
                }
            }
            "--load-timeout-seconds" => {
                let value = args.next().unwrap_or_default();
                match value.parse::<f64>() {
                    Ok(seconds) if seconds.is_finite() && seconds > 0.0 => {
                        load_timeout = Some(Duration::from_secs_f64(seconds));
                    }
                    _ => {
                        eprintln!(
                            "--load-timeout-seconds expects a positive number, got {value:?}"
                        );
                        std::process::exit(2);
                    }
                }
            }
            "--open-customize-profile" => debug_open_customize = true,
            "--open-account" => debug_open_account = true,
            "--ask" => {
                ask_query = args.next();
                if ask_query.is_none() {
                    eprintln!("--ask expects a query argument");
                    std::process::exit(2);
                }
            }
            other if other.starts_with("--") => {
                eprintln!("Unknown option: {other}");
                std::process::exit(2);
            }
            other => {
                if startup.is_some() {
                    eprintln!("Only one startup URL is supported; ignoring {other:?}");
                } else {
                    startup = Some(other.to_string());
                }
            }
        }
    }

    // Headless Ask Seyrix check: run the backend once and print the answer.
    if let Some(query) = ask_query {
        match seyrix_browser::ask::ask(&query) {
            Ok(answer) => {
                println!("{answer}");
                println!(
                    "\n--- rendered HTML ---\n{}",
                    seyrix_browser::ask::render_answer(&answer)
                );
            }
            Err(error) => {
                eprintln!("ask failed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    init_linux_web_engine();

    // Reopening the app wakes the running background window instead.
    if seyrix_browser::single_instance::signal_existing_instance() {
        return;
    }
    let show_flag = seyrix_browser::single_instance::start_listener();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([720.0, 480.0])
            .with_decorations(false)
            .with_title("Seyrix Browser")
            .with_icon(taskbar_icon(256)),
        ..Default::default()
    };

    if let Err(error) = eframe::run_native(
        "Seyrix Browser",
        options,
        Box::new(move |cc| {
            apply_window_rounding(cc);
            let mut app = BrowserApp::new(
                cc,
                startup,
                exit_after,
                load_timeout,
                debug_open_customize,
                debug_open_account,
            );
            app.set_show_flag(show_flag);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    ) {
        eprintln!("failed to start Seyrix Browser: {error}");
        std::process::exit(1);
    }
}
