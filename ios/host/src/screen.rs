//! The game's UI scale on an iPhone, chosen from the screen before the game starts.
//!
//! nostalRE's `dpi_scale` (config.json, percent) multiplies PHYSICAL pixels: the game's windows and touch controls
//! are laid out on a screen of `pixels / (dpi_scale / 100)` units. An iPhone's screen is 3 pixels per point, so the
//! Android default (150) gives an 880-unit-tall screen on a 1320-pixel-tall iPhone 17 Pro Max: windows a third of
//! their size in UIKit points, far too small at arm's length.
//!
//! The default is the largest of the game's UI scale steps on iOS (graphic_options.rs) at which the screen left
//! between the safe area's side insets still holds [`MIN_UNITS`]: the touch HUD (stick, turn buttons, hotbar, skill
//! arc, attack button, minimap) was laid out for Android phones (about 1600x720 units at 150%) and overlaps itself
//! below that. Compared on the simulator (iPhone 18 Pro, 2622x1206 px): 250% (907x482 units) and 225% (1008x536)
//! overlap, 200% (1134x603) does not (evidence/screenshot-s4-map-*.png). The insets are not known before the window
//! exists: [`SIDE_INSET_POINTS`] is a landscape iPhone's with a notch or Dynamic Island (the simulator's measured 61-62
//! points; winit's view keeps clear of them, upstream vendor/winit ios/view.rs).
//!
//! The player's own choice (the game's options window writes `dpi_scale`) is kept: the host remembers in
//! `host-state.json` (main.rs) the value it wrote last and replaces `dpi_scale` only while it is still that value (or
//! 150, the value the first iOS builds wrote before host-state.json existed).

use serde_json::{Map, Value, json};

/// The least screen, in game units, the touch HUD lays out on without overlapping itself
pub const MIN_UNITS: (f64, f64) = (1100.0, 580.0);
/// A landscape iPhone's left and right safe area insets with a notch or Dynamic Island (screens wider than 2:1)
const SIDE_INSET_POINTS: f64 = 62.0;
/// The game's UI scale steps on iOS (upstream lib/ui-component graphic_options.rs, UI_SCALE_OPTIONS)
const STEPS: [f64; 6] = [100.0, 150.0, 200.0, 225.0, 250.0, 300.0];
/// What the host wrote before it remembered what it wrote
const LEGACY_DEFAULT: f64 = 150.0;

#[derive(Debug, Clone, Copy)]
pub struct Screen {
    /// pixels, landscape
    pub width: f64,
    pub height: f64,
    /// pixels per UIKit point
    pub scale: f64,
}

#[cfg(target_os = "ios")]
mod uikit {
    use objc2::encode::{Encode, Encoding};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    /// The main screen's size in pixels (nativeBounds: portrait, whatever the orientation) and its points' scale.
    /// Asked on the main thread before UIApplicationMain; UIScreen.mainScreen is deprecated for scene apps but
    /// still answers, and there is no scene yet to ask instead.
    pub fn main_screen() -> Option<super::Screen> {
        unsafe {
            let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
            if screen.is_null() {
                return None;
            }
            let bounds: CGRect = msg_send![screen, nativeBounds];
            let scale: f64 = msg_send![screen, nativeScale];
            let (w, h) = (bounds.size.width, bounds.size.height);
            (w > 0.0 && h > 0.0 && scale > 0.0).then(|| super::Screen {
                width: w.max(h),
                height: w.min(h),
                scale,
            })
        }
    }

    /// mA-4: the main screen's highest refresh (UIScreen.maximumFramesPerSecond: 120 on ProMotion) and whether
    /// Info.plist lets an iPhone app use it (CADisableMinimumFrameDurationOnPhone)
    pub fn promotion() -> (isize, bool) {
        unsafe {
            let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
            let max: isize = if screen.is_null() { 60 } else { msg_send![screen, maximumFramesPerSecond] };
            let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
            let key = std::ffi::CString::new("CADisableMinimumFrameDurationOnPhone").expect("no NUL");
            let key: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: key.as_ptr()];
            let value: *mut AnyObject = if bundle.is_null() { std::ptr::null_mut() } else { msg_send![bundle, objectForInfoDictionaryKey: key] };
            let allowed = !value.is_null() && {
                let b: bool = msg_send![value, boolValue];
                b
            };
            (max, allowed)
        }
    }
}

/// mA-4: whether the game may draw above 60 fps: a screen of over 60 Hz and Info.plist's
/// CADisableMinimumFrameDurationOnPhone (both logged)
#[cfg(target_os = "ios")]
pub fn promotion() -> bool {
    let (max, allowed) = uikit::promotion();
    tracing::info!("screen: up to {max} fps, CADisableMinimumFrameDurationOnPhone {allowed}");
    // test only (the simulator's screen says 60): NOSTALRE_PROMOTION=1 (env.txt) as if it went to 120
    (max > 60 && allowed) || std::env::var("NOSTALRE_PROMOTION").is_ok_and(|v| v == "1")
}

#[cfg(not(target_os = "ios"))]
pub fn promotion() -> bool {
    false
}

#[cfg(target_os = "ios")]
pub fn main_screen() -> Option<Screen> {
    uikit::main_screen()
}

#[cfg(not(target_os = "ios"))]
pub fn main_screen() -> Option<Screen> {
    None
}

/// The pixels the game draws on: the screen less the side insets (see [`SIDE_INSET_POINTS`])
pub fn drawn_size(screen: &Screen) -> (f64, f64) {
    let inset = if screen.width / screen.height > 2.0 { 2.0 * SIDE_INSET_POINTS * screen.scale } else { 0.0 };
    (screen.width - inset, screen.height)
}

/// The largest UI scale step at which the drawn screen holds [`MIN_UNITS`]
pub fn default_scale(screen: &Screen) -> f64 {
    let (w, h) = drawn_size(screen);
    let fits = 100.0 * (w / MIN_UNITS.0).min(h / MIN_UNITS.1);
    STEPS.into_iter().filter(|step| *step <= fits).last().unwrap_or(STEPS[0])
}

/// Sets `config["dpi_scale"]` to `scale` unless the player chose another; remembers it in `state`
/// (host-state.json)
pub fn apply(config: &mut Map<String, Value>, scale: f64, state: &mut Value) {
    let written = state.get("dpi_scale").and_then(Value::as_f64);
    let current = config.get("dpi_scale").and_then(Value::as_f64);
    let ours = match (current, written) {
        (None, _) => true,
        (Some(c), Some(w)) => c == w,
        (Some(c), None) => c == LEGACY_DEFAULT,
    };
    if !ours {
        tracing::info!(
            "UI scale: the player's {}% kept (the host's default would be {scale}%)",
            current.unwrap_or_default()
        );
        return;
    }
    if current != Some(scale) {
        tracing::info!("UI scale: {scale}% replaces the host's earlier default {current:?}");
    }
    config.insert("dpi_scale".into(), json!(scale));
    state["dpi_scale"] = json!(scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_for_the_screens_tried() {
        let phone = Screen { width: 2868.0, height: 1320.0, scale: 3.0 };
        let sim = Screen { width: 2622.0, height: 1206.0, scale: 3.0 };
        // 2496x1320 drawn: 1109x587 units at 225%; 2250x1206: 1125x603 at 200%
        assert_eq!(default_scale(&phone), 225.0);
        assert_eq!(default_scale(&sim), 200.0);
    }
}
