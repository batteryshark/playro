//! d18: game controllers through Apple's GameController framework (GCController's extended gamepad: Xbox,
//! PlayStation, MFi), read once a frame on the main thread by the client (`nostalre_client::set_pad_source`) as a
//! snapshot: buttons, sticks, triggers, and whose controller it is (productCategory, so the glyphs can follow).
//! The first controller with an extended gamepad is the one read; one connecting or going is noticed on the next
//! frame (the client logs it) and its name logged here. Haptics are later (Phase 3).

use nostalre_client::{PadKind, PadSnapshot};

/// The controller as the client reads it each frame
pub fn poll() -> PadSnapshot {
    #[cfg(target_os = "ios")]
    let real = gc::poll();
    #[cfg(not(target_os = "ios"))]
    let real = PadSnapshot::default();
    REAL.set(real.connected);
    // pF: the phone's touch pad while the TV draws (tv_pad.rs), merged with a real controller
    match crate::tv_pad::snapshot() {
        Some(touch) if !real.connected => touch,
        Some(touch) => merge(real, touch),
        None => real,
    }
}

thread_local! {
    static REAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// pF: a GameController controller was read last frame (the touch pad not counted)
pub fn real_connected() -> bool {
    REAL.get()
}

/// Both at once: buttons either way, each stick the one pushed further, triggers the higher
fn merge(a: PadSnapshot, b: PadSnapshot) -> PadSnapshot {
    let len = |v: [f32; 2]| v[0] * v[0] + v[1] * v[1];
    PadSnapshot {
        connected: true,
        kind: a.kind,
        buttons: a.buttons | b.buttons,
        left: if len(b.left) > len(a.left) { b.left } else { a.left },
        right: if len(b.right) > len(a.right) { b.right } else { a.right },
        lt: a.lt.max(b.lt),
        rt: a.rt.max(b.rt),
    }
}

/// d21: one rumble (intensity, sharpness, seconds; 0 s: a tap) on the controller read last: its haptics engine
/// (GCController.haptics, CoreHaptics), made once per controller; false when it has none (the simulator's virtual
/// controller, older pads)
pub fn rumble(intensity: f32, sharpness: f32, secs: f32) -> bool {
    #[cfg(target_os = "ios")]
    {
        gc::rumble(intensity, sharpness, secs) || (!real_connected() && crate::tv_pad::rumble(intensity))
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (intensity, sharpness, secs);
        false
    }
}

/// Whose controller, from GCController's productCategory ("Xbox One", "DualShock 4", "DualSense", "MFi", ...)
pub fn kind_of(category: &str) -> PadKind {
    let c = category.to_ascii_lowercase();
    if c.contains("switch") || c.contains("joy-con") || c.contains("nintendo") {
        PadKind::Nintendo
    } else if c.contains("dualshock") || c.contains("dualsense") || c.contains("playstation") {
        PadKind::PlayStation
    } else if c.contains("xbox") {
        PadKind::Xbox
    } else {
        PadKind::Other
    }
}

#[cfg(target_os = "ios")]
mod gc {
    use std::cell::Cell;
    use std::ffi::{CStr, c_char};

    use nostalre_client::{PadKind, PadSnapshot, pad_buttons as b};
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};

    #[link(name = "GameController", kind = "framework")]
    unsafe extern "C" {
        static GCHapticsLocalityDefault: *const AnyObject;
    }

    #[link(name = "CoreHaptics", kind = "framework")]
    unsafe extern "C" {
        static CHHapticEventTypeHapticTransient: *const AnyObject;
        static CHHapticEventTypeHapticContinuous: *const AnyObject;
        static CHHapticEventParameterIDHapticIntensity: *const AnyObject;
        static CHHapticEventParameterIDHapticSharpness: *const AnyObject;
    }

    thread_local! {
        /// The controller the engine is for (its address) and the engine (retained), or null: none
        static ENGINE: Cell<(usize, *mut AnyObject)> = const { Cell::new((0, std::ptr::null_mut())) };
    }

    /// The haptics engine of `controller`, started; made on first use (null: it has none)
    unsafe fn engine_for(controller: *mut AnyObject) -> *mut AnyObject {
        unsafe {
            let (for_c, engine) = ENGINE.get();
            if for_c == controller as usize {
                return engine;
            }
            if !engine.is_null() {
                let _: () = msg_send![engine, stopWithCompletionHandler: std::ptr::null_mut::<AnyObject>()];
                let _: () = msg_send![engine, release];
            }
            let responds: Bool = msg_send![controller, respondsToSelector: objc2::sel!(haptics)];
            let haptics: *mut AnyObject = if responds.as_bool() { msg_send![controller, haptics] } else { std::ptr::null_mut() };
            let mut made: *mut AnyObject = std::ptr::null_mut();
            if !haptics.is_null() {
                made = msg_send![haptics, createEngineWithLocality: GCHapticsLocalityDefault];
                if !made.is_null() {
                    let _: *mut AnyObject = msg_send![made, retain];
                    let mut err: *mut AnyObject = std::ptr::null_mut();
                    let ok: Bool = msg_send![made, startAndReturnError: &mut err];
                    tracing::info!("pad: haptics engine {}", if ok.as_bool() { "started" } else { "failed to start" });
                    if !ok.as_bool() {
                        let _: () = msg_send![made, release];
                        made = std::ptr::null_mut();
                    }
                }
            } else {
                tracing::info!("pad: this controller has no haptics");
            }
            ENGINE.set((controller as usize, made));
            made
        }
    }

    unsafe fn number(v: f32) -> *mut AnyObject {
        unsafe { msg_send![class!(NSNumber), numberWithFloat: v] }
    }

    unsafe fn param(id: *const AnyObject, v: f32) -> *mut AnyObject {
        unsafe {
            let p: *mut AnyObject = msg_send![class!(CHHapticEventParameter), alloc];
            let p: *mut AnyObject = msg_send![p, initWithParameterID: id, value: v];
            let _: *mut AnyObject = msg_send![p, autorelease];
            let _ = number;
            p
        }
    }

    pub fn rumble(intensity: f32, sharpness: f32, secs: f32) -> bool {
        objc2::rc::autoreleasepool(|_| unsafe {
            let controller = LAST.get().0 as *mut AnyObject;
            if controller.is_null() {
                return false;
            }
            let engine = engine_for(controller);
            if engine.is_null() {
                return false;
            }
            let params = [param(CHHapticEventParameterIDHapticIntensity, intensity), param(CHHapticEventParameterIDHapticSharpness, sharpness)];
            let params: *mut AnyObject = msg_send![class!(NSArray), arrayWithObjects: params.as_ptr(), count: params.len()];
            let event: *mut AnyObject = msg_send![class!(CHHapticEvent), alloc];
            let event: *mut AnyObject = if secs > 0.0 {
                msg_send![event, initWithEventType: CHHapticEventTypeHapticContinuous, parameters: params, relativeTime: 0.0f64, duration: f64::from(secs)]
            } else {
                msg_send![event, initWithEventType: CHHapticEventTypeHapticTransient, parameters: params, relativeTime: 0.0f64]
            };
            let _: *mut AnyObject = msg_send![event, autorelease];
            let events = [event];
            let events: *mut AnyObject = msg_send![class!(NSArray), arrayWithObjects: events.as_ptr(), count: 1usize];
            let empty: *mut AnyObject = msg_send![class!(NSArray), array];
            let mut err: *mut AnyObject = std::ptr::null_mut();
            let pattern: *mut AnyObject = msg_send![class!(CHHapticPattern), alloc];
            let pattern: *mut AnyObject = msg_send![pattern, initWithEvents: events, parameters: empty, error: &mut err];
            if pattern.is_null() {
                return false;
            }
            let _: *mut AnyObject = msg_send![pattern, autorelease];
            let player: *mut AnyObject = msg_send![engine, createPlayerWithPattern: pattern, error: &mut err];
            if player.is_null() {
                return false;
            }
            let ok: Bool = msg_send![player, startAtTime: 0.0f64, error: &mut err];
            ok.as_bool()
        })
    }

    thread_local! {
        /// The controller read last frame (its address) and its kind: its name is logged once
        static LAST: Cell<(usize, PadKind)> = const { Cell::new((0, PadKind::Xbox)) };
    }

    unsafe fn pressed(button: *mut AnyObject) -> bool {
        if button.is_null() {
            return false;
        }
        let down: Bool = unsafe { msg_send![button, isPressed] };
        down.as_bool()
    }

    unsafe fn value(input: *mut AnyObject) -> f32 {
        if input.is_null() {
            return 0.0;
        }
        unsafe { msg_send![input, value] }
    }

    unsafe fn stick(pad: *mut AnyObject) -> [f32; 2] {
        if pad.is_null() {
            return [0.0; 2];
        }
        unsafe {
            let x: *mut AnyObject = msg_send![pad, xAxis];
            let y: *mut AnyObject = msg_send![pad, yAxis];
            [value(x), value(y)]
        }
    }

    unsafe fn string(s: *mut AnyObject) -> String {
        if s.is_null() {
            return String::new();
        }
        unsafe {
            let utf8: *const c_char = msg_send![s, UTF8String];
            if utf8.is_null() { String::new() } else { CStr::from_ptr(utf8).to_string_lossy().into_owned() }
        }
    }

    pub fn poll() -> PadSnapshot {
        objc2::rc::autoreleasepool(|_| unsafe { read() })
    }

    unsafe fn read() -> PadSnapshot {
        unsafe {
            let list: *mut AnyObject = msg_send![class!(GCController), controllers];
            if list.is_null() {
                return PadSnapshot::default();
            }
            let count: usize = msg_send![list, count];
            let mut found: Option<(*mut AnyObject, *mut AnyObject)> = None;
            for i in 0..count {
                let controller: *mut AnyObject = msg_send![list, objectAtIndex: i];
                let pad: *mut AnyObject = msg_send![controller, extendedGamepad];
                if !pad.is_null() {
                    found = Some((controller, pad));
                    break;
                }
            }
            let Some((controller, pad)) = found else {
                if LAST.get().0 != 0 {
                    tracing::info!("pad: GCController gone ({count} without an extended gamepad)");
                    LAST.set((0, PadKind::Xbox));
                }
                return PadSnapshot::default();
            };
            let kind = if LAST.get().0 == controller as usize {
                LAST.get().1
            } else {
                let name: *mut AnyObject = msg_send![controller, vendorName];
                let category: *mut AnyObject = msg_send![controller, productCategory];
                let (name, category) = (string(name), string(category));
                let kind = super::kind_of(&category);
                tracing::info!("pad: GCController \"{name}\" ({category}): {kind:?} glyphs");
                LAST.set((controller as usize, kind));
                kind
            };
            let mut buttons = 0u32;
            let mut set = |bit: u32, input: *mut AnyObject| {
                if pressed(input) {
                    buttons |= bit;
                }
            };
            set(b::A, msg_send![pad, buttonA]);
            set(b::B, msg_send![pad, buttonB]);
            set(b::X, msg_send![pad, buttonX]);
            set(b::Y, msg_send![pad, buttonY]);
            set(b::LB, msg_send![pad, leftShoulder]);
            set(b::RB, msg_send![pad, rightShoulder]);
            set(b::L3, msg_send![pad, leftThumbstickButton]);
            set(b::R3, msg_send![pad, rightThumbstickButton]);
            set(b::MENU, msg_send![pad, buttonMenu]);
            set(b::VIEW, msg_send![pad, buttonOptions]);
            let dpad: *mut AnyObject = msg_send![pad, dpad];
            if !dpad.is_null() {
                set(b::UP, msg_send![dpad, up]);
                set(b::DOWN, msg_send![dpad, down]);
                set(b::LEFT, msg_send![dpad, left]);
                set(b::RIGHT, msg_send![dpad, right]);
            }
            let left: *mut AnyObject = msg_send![pad, leftThumbstick];
            let right: *mut AnyObject = msg_send![pad, rightThumbstick];
            let lt: *mut AnyObject = msg_send![pad, leftTrigger];
            let rt: *mut AnyObject = msg_send![pad, rightTrigger];
            PadSnapshot {
                connected: true,
                kind,
                buttons,
                left: stick(left),
                right: stick(right),
                lt: value(lt),
                rt: value(rt),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_name_the_glyphs() {
        assert_eq!(kind_of("Xbox One"), PadKind::Xbox);
        assert_eq!(kind_of("DualSense"), PadKind::PlayStation);
        assert_eq!(kind_of("DualShock 4"), PadKind::PlayStation);
        assert_eq!(kind_of("MFi"), PadKind::Other);
        assert_eq!(kind_of("Switch Pro Controller"), PadKind::Nintendo);
        assert_eq!(kind_of("Nintendo Switch Joy-Con (L/R)"), PadKind::Nintendo);
    }
}
