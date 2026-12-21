//! Build helper: place `WebView2Loader.dll` beside the executable.
//!
//! On the MSVC toolchain `webview2-com-sys` links the loader statically. On the
//! GNU toolchain it links `WebView2Loader.dll` dynamically, so the DLL ships in
//! `webview2-com-sys`'s `OUT_DIR` and must be copied next to our binary or the
//! process cannot start (STATUS_DLL_NOT_FOUND). This script copies it into the
//! profile directory (`target/debug`, `target/release`, ...) and into our own
//! `OUT_DIR`, which is where this Cargo version places test executables.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // MSVC builds link the loader statically; nothing to ship.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        return;
    }

    let out_dir = match env::var_os("OUT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => return,
    };
    // OUT_DIR = <target>/<profile>/build/.../out. Find the `build` directory
    // and step up to the profile directory, tolerating either
    // `build/<pkg>-<hash>/out` or `build/<pkg>/<hash>/out` layouts.
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|path| path.file_name().and_then(|name| name.to_str()) == Some("build"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
    else {
        return;
    };

    let Some(loader) = find_loader(&profile_dir.join("build")) else {
        println!(
            "cargo:warning=WebView2Loader.dll not found under {}; \
             the browser will not start until it is copied next to the executable",
            profile_dir.join("build").display()
        );
        return;
    };

    for dest in [
        profile_dir.join("WebView2Loader.dll"),
        out_dir.join("WebView2Loader.dll"),
    ] {
        if let Err(error) = fs::copy(&loader, &dest) {
            println!(
                "cargo:warning=failed to copy WebView2Loader.dll to {}: {error}",
                dest.display()
            );
        }
    }
}

/// Locate the newest x64 `WebView2Loader.dll` in the target `build` directory.
fn find_loader(build_dir: &Path) -> Option<PathBuf> {
    let mut matches = Vec::new();
    walk(build_dir, 0, &mut matches);

    matches
        .into_iter()
        .filter_map(|path| {
            // Prefer the x64 copy when several architectures are present.
            let modified = fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let x64 = path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name.eq_ignore_ascii_case("x64"));
            Some((x64, modified, path))
        })
        .max_by_key(|(x64, modified, _)| (*x64, *modified))
        .map(|(_, _, path)| path)
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            walk(&path, depth + 1, out);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("WebView2Loader.dll"))
        {
            out.push(path);
        }
    }
}
