//! and: an Android controller as the handheld profile's [`PadSnapshot`] (the console scheme, its HUD, glyphs and
//! Automatic input switching read the snapshot, as iOS's GCController and the Deck's gilrs feed it).
//!
//! Android delivers a controller as key events carrying the KEYCODE_BUTTON_* codes (winit: `NativeKey::Android`)
//! and as joystick motion (vendor/winit: `DeviceEvent::Motion`, the axis = MotionEvent.AXIS_*). With the handheld
//! profile on (PlayRO's host, android/host) they are folded into one snapshot here, which the host hands back as its
//! pad source (`nostalre_client::set_pad_source(nostalre_client::android_pad_snapshot)`), so a controller on Android
//! plays exactly as on the phone. Without the profile (upstream's own Android app) gamepad.rs reads the events
//! directly, as before.
//!
//! The Back key (KEYCODE_BACK) is the controller's B while a controller is in use, else Escape: `back_is_b`.

use std::sync::Mutex;

use super::pad::{PadKind, PadSnapshot, buttons};

static SNAP: Mutex<PadSnapshot> = Mutex::new(PadSnapshot {
    connected: false,
    kind: PadKind::Xbox,
    buttons: 0,
    left: [0.0; 2],
    right: [0.0; 2],
    lt: 0.0,
    rt: 0.0,
});

/// Buttons pressed since the last read: a tap shorter than a frame (a press and its release between two polls, as
/// `adb shell input` and a quick finger on Back give) still reaches the game for one poll
static LATCHED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The raw trigger axes: LTRIGGER, BRAKE, RTRIGGER, GAS
static TRIGGERS: Mutex<[f32; 4]> = Mutex::new([0.0; 4]);

/// Whether the snapshot path is used (Android with the handheld profile on)
pub(crate) fn active() -> bool {
    cfg!(target_os = "android") && nostalre_resources::platform::handheld()
}

/// The snapshot bit of an Android KEYCODE_* (KeyEvent): the face buttons, shoulders, sticks' clicks, Start/Select,
/// the D-pad's keys. The triggers' keys (104/105) are left to the trigger axes (most pads send both).
pub(crate) fn bit(code: u32) -> Option<u32> {
    Some(match code {
        96 => buttons::A,
        // DPAD_CENTER: a remote's or a cheap pad's select
        23 => buttons::A,
        97 => buttons::B,
        99 => buttons::X,
        100 => buttons::Y,
        102 => buttons::LB,
        103 => buttons::RB,
        106 => buttons::L3,
        107 => buttons::R3,
        108 => buttons::MENU,
        109 => buttons::VIEW,
        19 => buttons::UP,
        20 => buttons::DOWN,
        21 => buttons::LEFT,
        22 => buttons::RIGHT,
        _ => return None,
    })
}

/// A controller's key: folded into the snapshot. False when the code is not a controller's.
pub(crate) fn key(code: u32, pressed: bool) -> bool {
    let trigger = matches!(code, 104 | 105);
    let Some(bit) = bit(code) else {
        if trigger {
            let mut s = SNAP.lock().unwrap();
            s.connected = true;
            let v = if pressed { 1.0 } else { 0.0 };
            if code == 104 { s.lt = v } else { s.rt = v }
            return true;
        }
        return false;
    };
    let mut s = SNAP.lock().unwrap();
    if !s.connected {
        tracing::info!("android pad: a controller (key {code})");
    }
    s.connected = true;
    if pressed {
        s.buttons |= bit;
        LATCHED.fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
    } else {
        s.buttons &= !bit;
    }
    true
}

/// A joystick axis (MotionEvent.AXIS_*; Android's y is down, the snapshot's up)
pub(crate) fn axis(id: u32, value: f64) {
    let v = value as f32;
    let mut s = SNAP.lock().unwrap();
    match id {
        0 => s.left[0] = v,
        1 => s.left[1] = -v,
        11 => s.right[0] = v,
        14 => s.right[1] = -v,
        // the D-pad as a hat
        15 => {
            s.buttons &= !(buttons::LEFT | buttons::RIGHT);
            if v < -0.5 {
                s.buttons |= buttons::LEFT;
            } else if v > 0.5 {
                s.buttons |= buttons::RIGHT;
            }
        }
        16 => {
            s.buttons &= !(buttons::UP | buttons::DOWN);
            if v < -0.5 {
                s.buttons |= buttons::UP;
            } else if v > 0.5 {
                s.buttons |= buttons::DOWN;
            }
        }
        // LTRIGGER / BRAKE, RTRIGGER / GAS: whichever the pad sends (each motion event carries all four)
        17 | 23 | 18 | 22 => {
            let mut t = TRIGGERS.lock().unwrap();
            let i = match id {
                17 => 0,
                23 => 1,
                18 => 2,
                _ => 3,
            };
            t[i] = v.clamp(0.0, 1.0);
            s.lt = t[0].max(t[1]);
            s.rt = t[2].max(t[3]);
        }
        _ => return,
    }
    if !s.connected {
        tracing::info!("android pad: a controller (axis {id})");
        s.connected = true;
    }
}

/// The controller's state now (the host's pad source)
pub fn snapshot() -> PadSnapshot {
    let mut s = *SNAP.lock().unwrap();
    s.buttons |= LATCHED.swap(0, std::sync::atomic::Ordering::Relaxed);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_axes_fold_into_the_snapshot() {
        assert!(key(96, true));
        assert!(key(108, true));
        assert!(!key(29, true), "a letter key is the keyboard's");
        axis(1, -1.0);
        axis(15, 1.0);
        let s = snapshot();
        assert!(s.connected);
        assert_eq!(s.buttons & (buttons::A | buttons::MENU | buttons::RIGHT), buttons::A | buttons::MENU | buttons::RIGHT);
        assert_eq!(s.left[1], 1.0, "Android's up is -1, the snapshot's +1");
        key(96, false);
        axis(15, 0.0);
        assert_eq!(snapshot().buttons & (buttons::A | buttons::RIGHT), 0);
        // a tap between two reads is seen once
        key(97, true);
        key(97, false);
        assert_eq!(snapshot().buttons & buttons::B, buttons::B);
        assert_eq!(snapshot().buttons & buttons::B, 0);
    }
}
