//! d18: a controller as a snapshot each frame, from wherever it comes: the host's (iOS: GCController's extended
//! gamepad, ios/host/src/pad.rs, set with `nostalre_client::set_pad_source`) and the script's virtual controller
//! (`pad` steps, so a simulator run can press what no hand presses there). Both reach the game the same way:
//! `Gamepad::poll` turns the snapshot's changes into the presses, releases and axes gamepad.rs reads.

use std::time::{Duration, Instant};

/// The snapshot's buttons, a bit each
pub mod buttons {
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    pub const X: u32 = 1 << 2;
    pub const Y: u32 = 1 << 3;
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const L3: u32 = 1 << 6;
    pub const R3: u32 = 1 << 7;
    /// Xbox Menu (≡), PlayStation Options: Start
    pub const MENU: u32 = 1 << 8;
    /// Xbox View (⧉), PlayStation Create/Share: Select
    pub const VIEW: u32 = 1 << 9;
    pub const UP: u32 = 1 << 10;
    pub const DOWN: u32 = 1 << 11;
    pub const LEFT: u32 = 1 << 12;
    pub const RIGHT: u32 = 1 << 13;
}

/// Whose controller: the glyphs follow it (Xbox's by default)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PadKind {
    #[default]
    Xbox = 0,
    PlayStation = 1,
    Other = 2,
    /// d21: Switch Pro, Joy-Con
    Nintendo = 3,
}

/// A controller's state at one moment
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct PadSnapshot {
    pub connected: bool,
    pub kind: PadKind,
    /// `buttons::*`
    pub buttons: u32,
    /// Sticks, -1 to 1, y up (GCController's way)
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Triggers, 0 to 1
    pub lt: f32,
    pub rt: f32,
}

static SOURCE: std::sync::OnceLock<fn() -> PadSnapshot> = std::sync::OnceLock::new();

/// Sets where the controller is read each frame (once, before `run`); without one only the script's virtual
/// controller exists (Android's buttons still come as key events)
pub fn set_pad_source(source: fn() -> PadSnapshot) {
    let _ = SOURCE.set(source);
}

/// d30: the host starts the game in controller mode (the Deck: its controls are a controller); set before `run`
static START_IN_CONTROLLER_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// d30: start in controller mode once a controller is connected (unless Settings › Controls says Touch); a finger
/// still switches to the touch HUD, any press or stick back
pub fn set_start_in_controller_mode() {
    START_IN_CONTROLLER_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn start_in_controller_mode() -> bool {
    START_IN_CONTROLLER_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn read_source() -> Option<PadSnapshot> {
    SOURCE.get().map(|f| f())
}

/// d21: what the controller's rumble marks
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadHaptic {
    /// The player took damage
    Hurt,
    /// The player landed a critical hit
    Critical,
    LevelUp,
    /// An item picked up
    Pickup,
    /// A skill cast from the controller
    Cast,
    /// mG: a big hit taken (a share of the HP, a boss's skill)
    BigHit,
    /// mG: the MVP went to the player
    MvpKill,
    /// mG: a boss began a big cast
    Warning,
    /// tw: the touch wheel opened by a hold, or a slide picked a slice: a light tick
    Tick,
}

impl PadHaptic {
    /// (intensity 0-1, sharpness 0-1, seconds; 0: a single tap): subtle by design
    pub fn pattern(self) -> (f32, f32, f32) {
        match self {
            Self::Hurt => (0.45, 0.3, 0.08),
            Self::Critical => (0.6, 0.85, 0.0),
            Self::LevelUp => (0.5, 0.4, 0.35),
            Self::Pickup => (0.3, 0.9, 0.0),
            Self::Cast => (0.25, 0.6, 0.0),
            Self::BigHit => (0.75, 0.25, 0.16),
            Self::MvpKill => (0.8, 0.5, 0.6),
            Self::Warning => (0.4, 0.7, 0.12),
            Self::Tick => (0.2, 0.9, 0.0),
        }
    }

    /// mG: the phone's tap in touch play (intensity, sharpness), for the ones that have one (no tap for a pickup
    /// or a cast: the finger is on the glass already)
    pub fn phone(self) -> Option<(f32, f32)> {
        match self {
            Self::Hurt => Some((0.5, 0.3)),
            Self::Critical => Some((0.7, 0.9)),
            Self::LevelUp => Some((0.8, 0.5)),
            Self::BigHit => Some((1.0, 0.2)),
            Self::MvpKill => Some((1.0, 0.6)),
            Self::Warning => Some((0.6, 0.8)),
            Self::Tick => Some((0.35, 0.9)),
            Self::Pickup | Self::Cast => None,
        }
    }
}

static HAPTICS: std::sync::OnceLock<fn(f32, f32, f32) -> bool> = std::sync::OnceLock::new();

/// Sets the host's rumble (once, before `run`): (intensity, sharpness, seconds) → whether the controller played it
pub fn set_haptics(play: fn(f32, f32, f32) -> bool) {
    let _ = HAPTICS.set(play);
}

/// Plays `kind` on the controller: false when there is no rumble (no host, a controller without haptics)
/// mG: `kind` at the haptics strength `scale` (Settings › Gameplay › Haptics)
pub(crate) fn play_haptic_scaled(kind: PadHaptic, scale: f32) -> bool {
    let (i, s, d) = kind.pattern();
    HAPTICS.get().is_some_and(|f| f((i * scale).min(1.0), s, d))
}

/// What a script's `pad` step asks
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PadStep {
    Connect(PadKind),
    /// `disconnect all`: the host's controllers are left out too (d57: the simulator always has its own virtual
    /// "Gamepad" connected, so a plain disconnect never reached the "controller gone" path)
    Disconnect(bool),
    /// Pressed, let go after the duration
    Button(u32, Duration),
    Hold(u32),
    Release(u32),
    /// Which (0 left, 1 right), where (y up), for how long (none: until the next)
    Stick(u8, [f32; 2], Option<Duration>),
    /// Which (0 LT, 1 RT), how far, for how long
    Trigger(u8, f32, Option<Duration>),
    /// The free cursor put on a tap target (the script's shortcut for a right-stick journey): its id, where in it
    /// (fractions of its width and height; the centre by default)
    CursorTo(u32, f32, f32),
}

/// A button's name in a `pad` step
fn button_bits(name: &str) -> Option<u32> {
    use buttons::*;
    Some(match name.to_ascii_lowercase().as_str() {
        "a" => A,
        "b" => B,
        "x" => X,
        "y" => Y,
        "lb" | "l1" => LB,
        "rb" | "r1" => RB,
        "l3" => L3,
        "r3" => R3,
        "start" | "menu" => MENU,
        "view" | "select" | "back" => VIEW,
        "up" => UP,
        "down" => DOWN,
        "left" => LEFT,
        "right" => RIGHT,
        _ => return None,
    })
}

fn millis(word: Option<&str>) -> Option<Duration> {
    let w = word?;
    let n: f32 = w.trim_end_matches("ms").parse().ok()?;
    Some(Duration::from_micros((n.max(0.0) * 1000.0).round() as u64))
}

impl PadStep {
    /// `connect [xbox|ps]`, `disconnect`, `button NAME [MS]`, `hold NAME`, `release NAME`,
    /// `stick left|right X Y [MS]`, `trigger lt|rt VALUE [MS]` (lt/rt also work as `button`, `hold`, `release`)
    pub(crate) fn parse(rest: &str) -> Option<Self> {
        let mut w = rest.split_whitespace();
        let verb = w.next()?;
        Some(match verb {
            "connect" => Self::Connect(match w.next() {
                Some("ps" | "playstation") => PadKind::PlayStation,
                Some("switch" | "nintendo") => PadKind::Nintendo,
                Some("other") => PadKind::Other,
                _ => PadKind::Xbox,
            }),
            "disconnect" => Self::Disconnect(w.next() == Some("all")),
            "cursor_to" => Self::CursorTo(
                w.next()?.parse().ok()?,
                w.next().and_then(|v| v.parse().ok()).unwrap_or(0.5),
                w.next().and_then(|v| v.parse().ok()).unwrap_or(0.5),
            ),
            "button" | "hold" | "release" => {
                let name = w.next()?;
                let trigger = match name.to_ascii_lowercase().as_str() {
                    "lt" | "l2" => Some(0),
                    "rt" | "r2" => Some(1),
                    _ => None,
                };
                if let Some(t) = trigger {
                    return Some(match verb {
                        "button" => Self::Trigger(t, 1.0, Some(millis(w.next()).unwrap_or(Duration::from_millis(120)))),
                        "hold" => Self::Trigger(t, 1.0, None),
                        _ => Self::Trigger(t, 0.0, None),
                    });
                }
                let bits = button_bits(name)?;
                match verb {
                    "button" => Self::Button(bits, millis(w.next()).unwrap_or(Duration::from_millis(120))),
                    "hold" => Self::Hold(bits),
                    _ => Self::Release(bits),
                }
            }
            "stick" => {
                let which = match w.next()? {
                    "left" | "l" => 0,
                    "right" | "r" => 1,
                    _ => return None,
                };
                let x: f32 = w.next()?.parse().ok()?;
                let y: f32 = w.next()?.parse().ok()?;
                Self::Stick(which, [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)], millis(w.next()))
            }
            "trigger" => {
                let which = match w.next()? {
                    "lt" | "l2" => 0,
                    "rt" | "r2" => 1,
                    _ => return None,
                };
                let v: f32 = w.next()?.parse().ok()?;
                Self::Trigger(which, v.clamp(0.0, 1.0), millis(w.next()))
            }
            _ => return None,
        })
    }
}

/// What a virtual press undoes later
#[derive(Debug, Clone, Copy)]
enum Undo {
    Release(u32),
    Stick(u8),
    Trigger(u8),
}

/// The script's controller (SYNTHETIC: drives the same path as GCController's)
#[derive(Debug, Default)]
pub(crate) struct VirtualPad {
    state: PadSnapshot,
    later: Vec<(Instant, Undo)>,
    /// d57: after `disconnect all`, until the next `connect`: the host's controllers read as none
    mask_real: bool,
}

impl VirtualPad {
    /// d57: a script's `disconnect all` hides the host's controllers
    pub(crate) fn masks_real(&self) -> bool {
        self.mask_real
    }

    pub(crate) fn apply(&mut self, step: &PadStep, now: Instant) {
        let s = &mut self.state;
        match *step {
            PadStep::Connect(kind) => {
                s.connected = true;
                s.kind = kind;
                self.mask_real = false;
            }
            PadStep::Disconnect(all) => {
                *s = PadSnapshot::default();
                self.mask_real = all;
            }
            PadStep::CursorTo(..) => {}
            PadStep::Button(bits, held) => {
                s.connected = true;
                s.buttons |= bits;
                self.later.push((now + held, Undo::Release(bits)));
            }
            PadStep::Hold(bits) => {
                s.connected = true;
                s.buttons |= bits;
            }
            PadStep::Release(bits) => s.buttons &= !bits,
            PadStep::Stick(which, at, held) => {
                s.connected = true;
                if which == 0 {
                    s.left = at;
                } else {
                    s.right = at;
                }
                self.later.retain(|(_, u)| !matches!(u, Undo::Stick(w) if *w == which));
                if let Some(d) = held {
                    self.later.push((now + d, Undo::Stick(which)));
                }
            }
            PadStep::Trigger(which, v, held) => {
                s.connected = true;
                if which == 0 {
                    s.lt = v;
                } else {
                    s.rt = v;
                }
                self.later.retain(|(_, u)| !matches!(u, Undo::Trigger(w) if *w == which));
                if let Some(d) = held {
                    self.later.push((now + d, Undo::Trigger(which)));
                }
            }
        }
    }

    /// The undoes that are due, then the state
    pub(crate) fn snapshot(&mut self, now: Instant) -> PadSnapshot {
        let s = &mut self.state;
        self.later.retain(|&(at, undo)| {
            if at > now {
                return true;
            }
            match undo {
                Undo::Release(bits) => s.buttons &= !bits,
                Undo::Stick(0) => s.left = [0.0; 2],
                Undo::Stick(_) => s.right = [0.0; 2],
                Undo::Trigger(0) => s.lt = 0.0,
                Undo::Trigger(_) => s.rt = 0.0,
            }
            false
        });
        self.state
    }
}

/// The real controller and the virtual one as one: buttons either, an axis the virtual one moves wins
pub(crate) fn merge(real: PadSnapshot, virt: PadSnapshot) -> PadSnapshot {
    let pick2 = |r: [f32; 2], v: [f32; 2]| if v != [0.0; 2] { v } else { r };
    let pick = |r: f32, v: f32| if v != 0.0 { v } else { r };
    PadSnapshot {
        connected: real.connected || virt.connected,
        // the script's controller names its kind (glyph checks) while it is connected
        kind: if virt.connected { virt.kind } else { real.kind },
        buttons: real.buttons | virt.buttons,
        left: pick2(real.left, virt.left),
        right: pick2(real.right, virt.right),
        lt: pick(real.lt, virt.lt),
        rt: pick(real.rt, virt.rt),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnect_all_hides_the_hosts_controllers_until_a_connect() {
        assert_eq!(PadStep::parse("disconnect"), Some(PadStep::Disconnect(false)));
        assert_eq!(PadStep::parse("disconnect all"), Some(PadStep::Disconnect(true)));
        let now = Instant::now();
        let mut v = VirtualPad::default();
        v.apply(&PadStep::Connect(PadKind::Xbox), now);
        v.apply(&PadStep::Disconnect(false), now);
        assert!(!v.masks_real(), "a plain disconnect leaves the host's controller (the simulator's own Gamepad)");
        v.apply(&PadStep::Disconnect(true), now);
        assert!(v.masks_real() && !v.snapshot(now).connected);
        v.apply(&PadStep::Connect(PadKind::Xbox), now);
        assert!(!v.masks_real());
    }

    #[test]
    fn steps_parse() {
        assert_eq!(PadStep::parse("button a"), Some(PadStep::Button(buttons::A, Duration::from_millis(120))));
        assert_eq!(PadStep::parse("button view 300ms"), Some(PadStep::Button(buttons::VIEW, Duration::from_millis(300))));
        assert_eq!(PadStep::parse("hold lt"), Some(PadStep::Trigger(0, 1.0, None)));
        assert_eq!(
            PadStep::parse("stick left 0.0 1.0 500ms"),
            Some(PadStep::Stick(0, [0.0, 1.0], Some(Duration::from_millis(500))))
        );
        assert_eq!(PadStep::parse("trigger rt 1"), Some(PadStep::Trigger(1, 1.0, None)));
        assert_eq!(PadStep::parse("connect ps"), Some(PadStep::Connect(PadKind::PlayStation)));
        assert_eq!(PadStep::parse("button q"), None);
    }

    #[test]
    fn a_virtual_press_lets_go_on_time() {
        let mut v = VirtualPad::default();
        let t0 = Instant::now();
        v.apply(&PadStep::Button(buttons::A, Duration::from_millis(100)), t0);
        assert_eq!(v.snapshot(t0).buttons, buttons::A);
        assert_eq!(v.snapshot(t0 + Duration::from_millis(150)).buttons, 0);
        v.apply(&PadStep::Stick(1, [0.5, 0.0], Some(Duration::from_millis(50))), t0);
        assert_eq!(v.snapshot(t0).right, [0.5, 0.0]);
        assert_eq!(v.snapshot(t0 + Duration::from_millis(60)).right, [0.0, 0.0]);
    }

    #[test]
    fn the_virtual_pad_adds_to_the_real_one() {
        let real = PadSnapshot { connected: true, buttons: buttons::B, left: [0.3, 0.0], ..Default::default() };
        let virt = PadSnapshot { connected: true, kind: PadKind::PlayStation, buttons: buttons::A, ..Default::default() };
        let m = merge(real, virt);
        assert_eq!(m.buttons, buttons::A | buttons::B);
        assert_eq!(m.left, [0.3, 0.0]);
        assert_eq!(m.kind, PadKind::PlayStation);
    }
}
