//! Where iOS shows its on-screen keyboard (a text field took the keyboard: the chat line, a name, an amount),
//! the Deck opens Steam's: `steam://open/keyboard`, through xdg-open (Steam's URL handler). The Steamworks
//! text-input API would need an app ID, which a non-Steam shortcut lacks. Steam's keyboard types as a keyboard
//! (uinput), so the text arrives as key events, Return included. It closes itself (its own Done or Return);
//! Steam has no URL to close it, so a hide is only logged. NOSTALRE_STEAM_KEYBOARD=0 turns it off.

use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST_OPEN: Mutex<Option<Instant>> = Mutex::new(None);

/// The client's keyboard hook (platform::set_keyboard_hook)
pub fn changed(shown: bool) {
    if !shown {
        tracing::info!("keyboard: the game put the keyboard away");
        return;
    }
    if std::env::var("NOSTALRE_STEAM_KEYBOARD").is_ok_and(|v| v == "0") {
        return;
    }
    // one open for a burst of focus changes
    let mut last = LAST_OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|at| at.elapsed() < Duration::from_millis(800)) {
        return;
    }
    *last = Some(Instant::now());
    match std::process::Command::new("xdg-open")
        .arg("steam://open/keyboard")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            tracing::info!("keyboard: Steam's on-screen keyboard asked for (steam://open/keyboard)");
            // reaped on a thread of its own, so no zombie is left
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => tracing::warn!("keyboard: xdg-open steam://open/keyboard failed: {e}"),
    }
}
