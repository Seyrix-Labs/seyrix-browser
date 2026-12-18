//! Keep one browser process alive in the background.
//!
//! The first launch starts a local listener on 127.0.0.1. Later launches
//! connect to it, ask the running window to show itself, and exit at once.
//! That makes reopening the browser nearly instant.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ADDR: &str = "127.0.0.1:38479";

/// If another instance is already running, ask it to show its window.
/// Returns `true` when an existing instance answered.
pub fn signal_existing_instance() -> bool {
    let Ok(addr) = ADDR.parse() else {
        return false;
    };
    match TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
        Ok(mut stream) => {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
            let _ = stream.write_all(b"show\n");
            let _ = stream.flush();
            true
        }
        Err(_) => false,
    }
}

/// Listen for "show" requests from later launches. The returned flag becomes
/// `true` when the hidden window should appear again.
pub fn start_listener() -> Option<Arc<AtomicBool>> {
    let listener = TcpListener::bind(ADDR).ok()?;
    let flag = Arc::new(AtomicBool::new(false));
    let thread_flag = Arc::clone(&flag);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
            let mut buf = [0u8; 16];
            let read = stream.read(&mut buf).unwrap_or(0);
            if buf[..read].starts_with(b"show") {
                thread_flag.store(true, Ordering::SeqCst);
            }
        }
    });
    Some(flag)
}
