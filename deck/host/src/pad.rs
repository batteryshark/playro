//! Controllers through gilrs (evdev + udev), read once a frame on the main thread by the client
//! (`nostalre_client::set_pad_source`) as the same snapshot ios/host/src/pad.rs makes from GCController; rumble
//! through gilrs force feedback (`set_haptics`).
//!
//! Which pad: Steam Input presents the Deck's controls (and any pad it manages) to a non-Steam game as a virtual
//! Xbox 360 pad (28de:11ff); that one is preferred. The raw Deck device (28de:1205, kernel hid-steam) is never
//! read: Steam reads it itself, and reading both would double every press. Devices in Steam's
//! `SDL_GAMECONTROLLER_IGNORE_DEVICES` list (vid/pid pairs it sets for games) are skipped too. Otherwise the first
//! connected pad is read.

use std::cell::RefCell;
use std::time::Duration;

use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, GamepadId, Gilrs};
use nostalre_client::{PadKind, PadSnapshot, pad_buttons as b};

const VALVE: u16 = 0x28de;
/// The Deck's own controls as the kernel's hid-steam shows them
const DECK_RAW: [u16; 2] = [0x1205, 0x1102];
/// Steam Input's virtual pad
const STEAM_VIRTUAL: u16 = 0x11ff;

struct State {
    gilrs: Option<Gilrs>,
    /// The pad read last frame, its kind
    current: Option<(GamepadId, PadKind)>,
    ignored: Vec<(u16, u16)>,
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
        let ignored = std::env::var("SDL_GAMECONTROLLER_IGNORE_DEVICES")
            .unwrap_or_default()
            .split(',')
            .filter_map(|pair| {
                let (v, p) = pair.trim().split_once('/')?;
                let hex = |s: &str| u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok();
                Some((hex(v)?, hex(p)?))
            })
            .collect::<Vec<_>>();
        if let Some(g) = &gilrs {
            for (id, pad) in g.gamepads() {
                tracing::info!(
                    "pad: found \"{}\" ({:04x}:{:04x}, id {id}){}",
                    pad.name(),
                    pad.vendor_id().unwrap_or(0),
                    pad.product_id().unwrap_or(0),
                    if usable(&ignored, pad.vendor_id(), pad.product_id()) { "" } else { ": ignored" }
                );
            }
        }
        State { gilrs, current: None, ignored }
    }
}

fn usable(ignored: &[(u16, u16)], vendor: Option<u16>, product: Option<u16>) -> bool {
    let (v, p) = (vendor.unwrap_or(0), product.unwrap_or(0));
    !(v == VALVE && DECK_RAW.contains(&p)) && !ignored.contains(&(v, p))
}

/// Whose controller, from its name (Steam's virtual pad is an Xbox 360 pad: the Deck's ABXY match it)
pub fn kind_of(name: &str) -> PadKind {
    let n = name.to_ascii_lowercase();
    if n.contains("nintendo") || n.contains("switch") || n.contains("joy-con") {
        PadKind::Nintendo
    } else if n.contains("playstation") || n.contains("dualsense") || n.contains("dualshock") || n.contains("sony")
        || n.contains("wireless controller")
    {
        PadKind::PlayStation
    } else {
        PadKind::Xbox
    }
}

/// The pad to read: Steam's virtual one first, then any usable one
fn pick(gilrs: &Gilrs, ignored: &[(u16, u16)]) -> Option<GamepadId> {
    let mut usable_pads = gilrs
        .gamepads()
        .filter(|(_, pad)| pad.is_connected() && usable(ignored, pad.vendor_id(), pad.product_id()));
    let all: Vec<_> = usable_pads.by_ref().map(|(id, pad)| (id, pad.product_id(), pad.vendor_id())).collect();
    all.iter()
        .find(|(_, p, v)| *v == Some(VALVE) && *p == Some(STEAM_VIRTUAL))
        .or(all.first())
        .map(|(id, _, _)| *id)
}

/// The controller as the client reads it each frame
pub fn poll() -> PadSnapshot {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let State { gilrs, current, ignored } = &mut *state;
        let Some(gilrs) = gilrs else {
            return PadSnapshot::default();
        };
        // the events update gilrs's cached state (and its list of pads)
        while let Some(event) = gilrs.next_event() {
            match event.event {
                gilrs::EventType::Connected => {
                    let pad = gilrs.gamepad(event.id);
                    tracing::info!(
                        "pad: connected \"{}\" ({:04x}:{:04x}){}",
                        pad.name(),
                        pad.vendor_id().unwrap_or(0),
                        pad.product_id().unwrap_or(0),
                        if usable(ignored, pad.vendor_id(), pad.product_id()) { "" } else { ": ignored" }
                    );
                }
                gilrs::EventType::Disconnected => tracing::info!("pad: disconnected (id {})", event.id),
                _ => {}
            }
        }
        let Some(id) = pick(gilrs, ignored) else {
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

    #[test]
    fn the_raw_deck_is_never_read() {
        assert!(!usable(&[], Some(VALVE), Some(0x1205)));
        assert!(usable(&[], Some(VALVE), Some(STEAM_VIRTUAL)));
        assert!(!usable(&[(0x045e, 0x028e)], Some(0x045e), Some(0x028e)));
    }
}

/// d30: how Steam Input treats this run. Started by Steam (Game Mode, or the PlayRO shortcut in Desktop Mode) the
/// game's controller layout drives the virtual pad gilrs reads; started outside Steam in Desktop Mode, Steam keeps
/// its Desktop layout (A Enter, B Esc, the D-pad and left stick arrow keys, the right stick the mouse) and the
/// virtual pad stays silent, so the controls cannot reach controller mode.
pub fn log_launch_context() {
    let steam_game = std::env::var("SteamGameId").ok().filter(|v| !v.is_empty());
    let game_mode = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.eq_ignore_ascii_case("gamescope"))
        || std::env::var("GAMESCOPE_WAYLAND_DISPLAY").is_ok_and(|v| !v.is_empty());
    match (&steam_game, game_mode) {
        (Some(id), _) => tracing::info!(
            "pad: started by Steam (game {id}, {}): Steam applies the game's controller layout to the virtual pad",
            if game_mode { "Game Mode" } else { "Desktop Mode" }
        ),
        (None, true) => tracing::info!("pad: Game Mode, not started by Steam"),
        (None, false) => tracing::warn!(
            "pad: started outside Steam in Desktop Mode: Steam's Desktop layout turns the Deck's controls into keys and \
             the mouse, so the virtual pad stays silent; start PlayRO from the Steam library to play with the controls"
        ),
    }
}

