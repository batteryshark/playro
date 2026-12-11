//! The handheld profile: the touch-first UI the iOS port built (glass sheets, the mobile HUD, tap-sized controls,
//! the console scheme for controllers, the on-screen keyboard's flow). It was gated on `target_os = "ios"`; it is a
//! runtime switch now, so another handheld host (the Steam Deck's, deck/host) turns the same UI on.
//!
//! - iOS: always on, folded at compile time (`cfg!(target_os = "ios") || ...`), so iOS behaves exactly as before.
//! - Elsewhere: off unless the host calls [`set_handheld`] before `nostalre_client::run`.
//!
//! What stays a compile-time `target_os` gate is a fact of the platform, not of the profile: winit's iOS-only
//! APIs, the clipboard crate, the UI scale steps (an iPhone's 3 pixels a point), TV mode (an iOS host feature).

use std::sync::atomic::{AtomicBool, Ordering};

static HANDHELD: AtomicBool = AtomicBool::new(false);

/// The handheld profile is on (always on iOS)
#[inline]
pub fn handheld() -> bool {
    cfg!(target_os = "ios") || HANDHELD.load(Ordering::Relaxed)
}

/// Turns the handheld profile on or off (once, before the game starts; iOS ignores it: always on)
pub fn set_handheld(on: bool) {
    HANDHELD.store(on, Ordering::Relaxed);
}

// --- what a handheld host other than iOS supplies (the Steam Deck's, deck/host): iOS sets none of these

use std::sync::OnceLock;
use std::sync::atomic::AtomicU32;

/// The host's screen pixels per touch point (f32 bits; 0: the window's own scale factor, as on iOS)
static PIXELS_PER_POINT: AtomicU32 = AtomicU32::new(0);

/// Sets the screen's pixels per touch point, for touch sizing (44 points the smallest target): a host whose window
/// reports scale 1 on a dense screen (the Deck: 1280x800 on 7", 1.34 pixels per iPhone point) makes targets the
/// size they are on a phone
pub fn set_pixels_per_point(pixels: f32) {
    PIXELS_PER_POINT.store(pixels.to_bits(), Ordering::Relaxed);
}

/// Pixels per touch point: the host's when it set one, else the window's scale factor
pub fn pixels_per_point(window_scale: f32) -> f32 {
    match f32::from_bits(PIXELS_PER_POINT.load(Ordering::Relaxed)) {
        p if p > 0.0 => p,
        _ => window_scale,
    }
}

static KEYBOARD_HOOK: OnceLock<fn(bool)> = OnceLock::new();

/// Sets the host's on-screen keyboard (once, before the game): called with true where iOS shows its keyboard (a
/// text field took the keyboard), false where it hides it (the Deck: Steam's keyboard, steam://open/keyboard)
pub fn set_keyboard_hook(hook: fn(bool)) {
    let _ = KEYBOARD_HOOK.set(hook);
}

/// The on-screen keyboard shown (true) or put away (false): to the host's hook, if any
pub fn keyboard_changed(shown: bool) {
    if let Some(hook) = KEYBOARD_HOOK.get() {
        hook(shown);
    }
}

static KEYBOARD_PREVIEW_HOOK: OnceLock<fn(&str)> = OnceLock::new();

/// and: sets the host's preview of the text being typed (once, before the game): where iOS shows the text in its
/// keyboard's bar, Android's host shows a bar above its keyboard (the keyboard covers the field in landscape)
pub fn set_keyboard_preview_hook(hook: fn(&str)) {
    let _ = KEYBOARD_PREVIEW_HOOK.set(hook);
}

/// Whether the host shows a preview of the text being typed
pub fn has_keyboard_preview() -> bool {
    KEYBOARD_PREVIEW_HOOK.get().is_some()
}

/// The text in the field that has the keyboard, when it changed: to the host's preview, if any
pub fn keyboard_preview(text: &str) {
    if let Some(hook) = KEYBOARD_PREVIEW_HOOK.get() {
        hook(text);
    }
}

/// mac/host: the UI scale for a surface of (width, height) pixels, asked whenever the window resizes or goes full
/// screen; given the scale in use (percent), it answers a new one, or None to keep it (the player picked one)
static AUTO_UI_SCALE: OnceLock<fn(u32, u32, f32) -> Option<f32>> = OnceLock::new();

/// Sets the host's automatic UI scale (once, before the game)
pub fn set_auto_ui_scale(hook: fn(u32, u32, f32) -> Option<f32>) {
    let _ = AUTO_UI_SCALE.set(hook);
}

/// The host's UI scale for this surface, if it has one and it differs from `current`
pub fn auto_ui_scale(width: u32, height: u32, current: f32) -> Option<f32> {
    AUTO_UI_SCALE.get().and_then(|hook| hook(width, height, current)).filter(|s| *s != current)
}

// --- kbm (playtest: "make keyboard and mouse a first-class input"): a desktop host's mouse and keyboard

/// The host is a desktop (mac/host, windows/host, linux/host off the Deck): a mouse and a keyboard are its own input
static DESKTOP_INPUT: AtomicBool = AtomicBool::new(false);

/// kbm: the host says it is a desktop (once, before the game): Settings › Controls offers Mouse & keyboard, Automatic
/// starts in it, a mouse or a key brings it back; Settings › Interface (New / Classic) shows. iOS, Android and the
/// Deck never call it
pub fn set_desktop_input(on: bool) {
    DESKTOP_INPUT.store(on, Ordering::Relaxed);
}

/// kbm: a desktop host (never on iOS or Android)
#[inline]
pub fn desktop_input() -> bool {
    !cfg!(any(target_os = "ios", target_os = "android")) && DESKTOP_INPUT.load(Ordering::Relaxed)
}

/// kbm: the host's mouse is a finger (its event filter turns the left button into touches): on until the client is in
/// mouse & keyboard mode, when the mouse is a mouse again. The filter reads it at each event
static MOUSE_AS_TOUCH: AtomicBool = AtomicBool::new(true);

/// kbm: the client's mode: the mouse as a finger (touch, controller) or as a mouse (mouse & keyboard)
pub fn set_mouse_as_touch(on: bool) {
    MOUSE_AS_TOUCH.store(on, Ordering::Relaxed);
}

/// kbm: whether the host's filter turns the mouse's left button into touches now
#[inline]
pub fn mouse_as_touch() -> bool {
    MOUSE_AS_TOUCH.load(Ordering::Relaxed)
}

/// kbm: set on the ids of the touches a host's filter makes from the mouse, so the client tells them from a
/// touchscreen's real finger (winit gives Windows' touches and its mouse the same device id)
pub const MOUSE_TOUCH_ID: u64 = 1 << 62;
