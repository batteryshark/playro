//! The main display (CoreGraphics, before winit opens a window) and the UI scale picked for it, as ios/host's
//! screen.rs picks one for a phone: the largest of the desktop build's steps that leaves the HUD its MIN_UNITS.

use std::ffi::c_void;

#[allow(non_camel_case_types)]
type CGDirectDisplayID = u32;

unsafe extern "C" {
    fn CGMainDisplayID() -> CGDirectDisplayID;
    fn CGDisplayPixelsWide(display: CGDirectDisplayID) -> usize;
    fn CGDisplayPixelsHigh(display: CGDirectDisplayID) -> usize;
    fn CGDisplayCopyDisplayMode(display: CGDirectDisplayID) -> *mut c_void;
    fn CGDisplayModeGetPixelWidth(mode: *mut c_void) -> usize;
    fn CGDisplayModeRelease(mode: *mut c_void);
}

/// The UI units the HUD wants at least (ios/host/src/screen.rs MIN_UNITS)
const MIN_UNITS: (f64, f64) = (1100.0, 580.0);
/// The desktop build's UI scale steps (graphic_options.rs UI_SCALE_OPTIONS off iOS)
const STEPS: [f64; 6] = [75.0, 100.0, 125.0, 150.0, 175.0, 200.0];

pub struct Display {
    /// Points (AppKit's coordinates)
    pub width: f64,
    pub height: f64,
    /// Pixels per point (2 on a Retina screen)
    pub backing: f64,
}

pub fn main_display() -> Display {
    unsafe {
        let id = CGMainDisplayID();
        let width = CGDisplayPixelsWide(id) as f64;
        let height = CGDisplayPixelsHigh(id) as f64;
        let mode = CGDisplayCopyDisplayMode(id);
        let backing = if mode.is_null() || width <= 0.0 {
            1.0
        } else {
            let px = CGDisplayModeGetPixelWidth(mode) as f64;
            CGDisplayModeRelease(mode);
            (px / width).max(1.0).round()
        };
        Display { width: width.max(800.0), height: height.max(500.0), backing }
    }
}

/// The scale for a surface of `px_w` x `px_h` pixels: the UI units are pixels / scale
pub fn default_scale(px_w: f64, px_h: f64) -> f64 {
    let fits = 100.0 * (px_w / MIN_UNITS.0).min(px_h / MIN_UNITS.1);
    STEPS.into_iter().filter(|step| *step <= fits).last().unwrap_or(STEPS[0])
}

/// The automatic scale in use (percent bits; 0: the player picked one, none automatic)
static AUTO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static STATE_FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// At launch: the scale the host wrote (Some) or the player's own (None); host-state.json, where the automatic one
/// is kept so the next launch knows it from a player's choice
pub fn set_auto(scale: Option<f64>, state_file: std::path::PathBuf) {
    AUTO.store(scale.map_or(0, |s| (s as f32).to_bits()), std::sync::atomic::Ordering::Relaxed);
    let _ = STATE_FILE.set(state_file);
}

/// The client's hook (platform::set_auto_ui_scale): the window is now width x height pixels, `current` the scale in
/// use; the rule the handheld builds use for their screen, while the scale is still the automatic one
pub fn auto_ui_scale(width: u32, height: u32, current: f32) -> Option<f32> {
    use std::sync::atomic::Ordering;
    let auto = f32::from_bits(AUTO.load(Ordering::Relaxed));
    if auto == 0.0 {
        return None;
    }
    if auto != current {
        // the player picked a scale in Settings: it stays, the window no longer changes it
        tracing::info!("UI scale: the player's {current}% from now on (was automatic {auto}%)");
        AUTO.store(0, Ordering::Relaxed);
        return None;
    }
    let scale = default_scale(width as f64, height as f64) as f32;
    if scale == current {
        return None;
    }
    AUTO.store(scale.to_bits(), Ordering::Relaxed);
    if let Some(path) = STATE_FILE.get() {
        let mut state: serde_json::Value = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        state["dpi_scale"] = serde_json::json!(scale as f64);
        if let Ok(text) = serde_json::to_string_pretty(&state) {
            let _ = std::fs::write(path, text);
        }
    }
    Some(scale)
}

#[cfg(test)]
mod tests {
    #[test]
    fn scales() {
        // a 1920x1080 window on a 1x screen: 150% (1280x720 units); on Retina (3840x2160 px): 200%
        assert_eq!(super::default_scale(1920.0, 1080.0), 150.0);
        assert_eq!(super::default_scale(3840.0, 2160.0), 200.0);
        assert_eq!(super::default_scale(1280.0, 800.0), 100.0);
    }
}
