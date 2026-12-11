//! Controllers through gilrs (IOKit HID on macOS), read once a frame on the main thread by the client
//! (`nostalre_client::set_pad_source`) as the same snapshot ios/host/src/pad.rs makes from GCController; rumble
//! through gilrs force feedback (`set_haptics`) where the pad offers it. The Deck host's pad.rs (deck/host), less
//! Steam Input's device rules: the first connected pad is read; any input from it switches the game to controller
//! mode (the client's Automatic input setting), a mouse press or a touch switches back.

use std::cell::RefCell;
use std::time::Duration;

use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, GamepadId, Gilrs};
use nostalre_client::{PadKind, PadSnapshot, pad_buttons as b};

struct State {
    gilrs: Option<Gilrs>,
    /// The pad read last frame, its kind
    current: Option<(GamepadId, PadKind)>,
    /// The pad pressed or pushed last (with two connected, the one in the player's hands)
    active: Option<GamepadId>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
}

impl State {
    fn new() -> State {
        let gilrs = match Gilrs::new() {
            Ok(g) => Some(g),
            Err(gilrs::Error::NotImplemented(g)) => {
                tracing::warn!("pad: gilrs has no backend here");
                Some(g)
            }
            Err(e) => {
                tracing::warn!("pad: gilrs failed to start ({e}): no controllers");
                None
            }
        };
        if let Some(g) = &gilrs {
            for (id, pad) in g.gamepads() {
                tracing::info!(
                    "pad: found \"{}\" ({:04x}:{:04x}, id {id})",
                    pad.name(),
                    pad.vendor_id().unwrap_or(0),
                    pad.product_id().unwrap_or(0)
                );
            }
        }
        State { gilrs, current: None, active: None }
    }
}

/// Whose controller, from its name (Xbox and most others: ABXY)
pub fn kind_of(name: &str) -> PadKind {
    let n = name.to_ascii_lowercase();
    if n.contains("nintendo") || n.contains("switch") || n.contains("joy-con") {
        PadKind::Nintendo
    } else if n.contains("playstation") || n.contains("ps4") || n.contains("ps5") || n.contains("dualsense") || n.contains("dualshock") || n.contains("sony")
        || n.contains("wireless controller")
    {
        PadKind::PlayStation
    } else {
        PadKind::Xbox
    }
}

/// The pad to read: the one used last, else the first connected one
fn pick(gilrs: &Gilrs, active: Option<GamepadId>) -> Option<GamepadId> {
    active
        .filter(|id| gilrs.connected_gamepad(*id).is_some())
        .or_else(|| gilrs.gamepads().find(|(_, pad)| pad.is_connected()).map(|(id, _)| id))
}

/// The controller as the client reads it each frame
pub fn poll() -> PadSnapshot {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let State { gilrs, current, active } = &mut *state;
        let Some(gilrs) = gilrs else {
            return PadSnapshot::default();
        };
        // the events update gilrs's cached state (and its list of pads)
        while let Some(event) = gilrs.next_event() {
            match event.event {
                gilrs::EventType::Connected => {
                    let pad = gilrs.gamepad(event.id);
                    tracing::info!(
                        "pad: connected \"{}\" ({:04x}:{:04x})",
                        pad.name(),
                        pad.vendor_id().unwrap_or(0),
                        pad.product_id().unwrap_or(0)
                    );
                }
                gilrs::EventType::Disconnected => tracing::info!("pad: disconnected (id {})", event.id),
                gilrs::EventType::ButtonPressed(..) => *active = Some(event.id),
                gilrs::EventType::AxisChanged(_, v, _) if v.abs() > 0.6 => *active = Some(event.id),
                _ => {}
            }
        }
        let Some(id) = pick(gilrs, *active) else {
            if current.take().is_some() {
                tracing::info!("pad: none to read");
            }
            return PadSnapshot::default();
        };
        let pad = gilrs.gamepad(id);
        let kind = match current {
            Some((cid, kind)) if *cid == id => *kind,
            _ => {
                let kind = kind_of(pad.name());
                tracing::info!(
                    "pad: reading \"{}\" ({:04x}:{:04x}): {kind:?} glyphs, rumble {}",
                    pad.name(),
                    pad.vendor_id().unwrap_or(0),
                    pad.product_id().unwrap_or(0),
                    pad.is_ff_supported()
                );
                *current = Some((id, kind));
                kind
            }
        };
        let mut buttons = 0u32;
        let mut set = |bit: u32, button: Button| {
            if pad.is_pressed(button) {
                buttons |= bit;
            }
        };
        set(b::A, Button::South);
        set(b::B, Button::East);
        set(b::X, Button::West);
        set(b::Y, Button::North);
        set(b::LB, Button::LeftTrigger);
        set(b::RB, Button::RightTrigger);
        set(b::L3, Button::LeftThumb);
        set(b::R3, Button::RightThumb);
        set(b::MENU, Button::Start);
        set(b::VIEW, Button::Select);
        set(b::UP, Button::DPadUp);
        set(b::DOWN, Button::DPadDown);
        set(b::LEFT, Button::DPadLeft);
        set(b::RIGHT, Button::DPadRight);
        // a D-pad reported as a hat axis
        let (hx, hy) = (pad.value(Axis::DPadX), pad.value(Axis::DPadY));
        if hy > 0.5 {
            buttons |= b::UP;
        } else if hy < -0.5 {
            buttons |= b::DOWN;
        }
        if hx < -0.5 {
            buttons |= b::LEFT;
        } else if hx > 0.5 {
            buttons |= b::RIGHT;
        }
        let trigger = |button: Button| pad.button_data(button).map_or(0.0, |d| d.value()).clamp(0.0, 1.0);
        PadSnapshot {
            connected: true,
            kind,
            buttons,
            // gilrs's sticks are y up, as GCController's
            left: [pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY)],
            right: [pad.value(Axis::RightStickX), pad.value(Axis::RightStickY)],
            lt: trigger(Button::LeftTrigger2),
            rt: trigger(Button::RightTrigger2),
        }
    })
}

/// One rumble (intensity, sharpness, seconds; 0 s: a tap) on the pad read last: the strong (low) motor for the
/// intensity's dull part, the weak (high) one for its sharp part; false when the pad has no force feedback
pub fn rumble(intensity: f32, sharpness: f32, secs: f32) -> bool {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let State { gilrs, current, .. } = &mut *state;
        let (Some(gilrs), Some((id, _))) = (gilrs.as_mut(), *current) else {
            return false;
        };
        if !gilrs.gamepad(id).is_ff_supported() {
            return false;
        }
        // gilrs's force feedback turns in 50 ms ticks: a tap is two of them
        let ms = if secs <= 0.0 { 100 } else { ((secs * 1000.0) as u32).max(100) };
        let level = |x: f32| (x.clamp(0.0, 1.0) * u16::MAX as f32) as u16;
        let strong = level(intensity * (1.0 - sharpness * 0.7));
        let weak = level(intensity * (0.3 + sharpness * 0.7));
        let replay = Replay { play_for: Ticks::from_ms(ms), ..Default::default() };
        let effect = EffectBuilder::new()
            .add_effect(BaseEffect { kind: BaseEffectType::Strong { magnitude: strong }, scheduling: replay, ..Default::default() })
            .add_effect(BaseEffect { kind: BaseEffectType::Weak { magnitude: weak }, scheduling: replay, ..Default::default() })
            .gamepads(&[id])
            .finish(gilrs);
        match effect {
            Ok(effect) => {
                let played = effect.play().is_ok();
                tracing::info!("pad: rumble {intensity:.2}/{sharpness:.2} for {ms} ms (strong {strong}, weak {weak}): {played}");
                // the effect stops when dropped: kept until it has played
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(ms as u64 + 50));
                    drop(effect);
                });
                played
            }
            Err(e) => {
                tracing::debug!("pad: rumble failed: {e}");
                false
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(kind_of("Microsoft X-Box 360 pad 0"), PadKind::Xbox);
        assert_eq!(kind_of("Sony Interactive Entertainment DualSense Wireless Controller"), PadKind::PlayStation);
        assert_eq!(kind_of("Nintendo Switch Pro Controller"), PadKind::Nintendo);
    }
}
