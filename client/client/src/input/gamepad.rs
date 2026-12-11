//! Game controllers, after roBrowser's JoystickUI: left stick walks, right stick moves the cursor, A/B are the
//! mouse buttons, X attacks the closest monster, Y picks up the closest item or else talks to the nearest NPC (in
//! a dialog A goes on and B cancels; in a shop A moves a line across, Start buys). L1, R1 or both held with a face
//! button use a hotbar slot, in one of three sets (Select+L1/R1). The camera is ours (the design canvas,
//! "Camera on controller and touch"): L2/R2 turn it, with Select held they tilt it, Select+Up/Down zooms, R3
//! puts the starting view back. Start is Enter, Select+Start Escape, the D-pad alone the arrow keys. While the
//! HUD's menu is open, A, B, X, Y, L1 and R1 are its keys (`menu_press`).
//!
//! Buttons arrive as key events carrying the Android keycode; sticks, the D-pad hat and the triggers as
//! DeviceEvent::Motion (vendor/winit). Android only for now.

use nostalre_game::context_action::{Act, Near, cycle_pool, decide};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{DeviceId, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, KeyCode, NativeKey, PhysicalKey};
use winit::window::WindowId;

use crate::App;
use nostalre_game::app_state::AppState;

/// d36 (TODO 22): the movement spike's lab (NOSTALRE_MOVE_PROTO=1)
#[path = "move_lab.rs"]
pub(crate) mod move_lab;
use nostalre_game::entity::EntityType;
use nostalre_game::entity_collection::TALK_RANGE;
use nostalre_game::hotkey::{PAD_SET_SLOTS, PAD_SETS};
use nostalre_renderer::camera::CameraControl;

/// Stick values within this are rest (roBrowser joyDeadline).
const DEADZONE: f32 = 0.1;
/// Cursor speed at full tilt, logical pixels per second: four times roBrowser's (joySense 25), for a handheld's
/// screen at 150%
const CURSOR_SPEED: f32 = 1000.0;
/// Cells ahead the walk aims at full tilt; a partial tilt aims shorter.
const WALK_REACH: f32 = 3.0;
/// A walk request is repeated at least this often while the stick is held (the server walks one cell each
/// `speed` ms, this is its fallback when the speed is unknown).
const WALK_REPEAT_FALLBACK: Duration = Duration::from_millis(150);
/// Search radius, in cells, for X (monsters) and Y (floor items).
const REACH_CELLS: i32 = 20;
/// The camera at full trigger: degrees turned or tilted a second; a light press goes slower (squared)
const TURN_DEG_PER_SEC: f32 = 120.0;
const TILT_DEG_PER_SEC: f32 = 30.0;
/// Select+Up/Down held: wheel notches a second
const ZOOM_NOTCHES_PER_SEC: f32 = 6.0;
/// A trigger pressed less than this is at rest
const TRIGGER_REST: f32 = 0.05;
/// The camera readout stays this long after the camera stops moving, seconds
const READOUT_LINGER: f32 = 1.0;

/// Android axis ids (MotionEvent.AXIS_*), as vendor/winit reports them (iOS's snapshot is written into the same:
/// `poll_pad`)
pub(super) mod axis {
    pub const X: u32 = 0;
    pub const Y: u32 = 1;
    pub const Z: u32 = 11;
    pub const RZ: u32 = 14;
    pub const HAT_X: u32 = 15;
    pub const HAT_Y: u32 = 16;
    pub const LTRIGGER: u32 = 17;
    pub const RTRIGGER: u32 = 18;
    pub const GAS: u32 = 22;
    pub const BRAKE: u32 = 23;
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Button {
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    R3,
    /// d18: the left stick pressed in (iOS)
    L3,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
}

impl Button {
    /// Android KeyEvent.KEYCODE_BUTTON_* / KEYCODE_DPAD_*.
    fn from_android(code: u32) -> Option<Self> {
        Some(match code {
            96 => Self::A,
            97 => Self::B,
            99 => Self::X,
            100 => Self::Y,
            102 => Self::L1,
            103 => Self::R1,
            104 => Self::L2,
            105 => Self::R2,
            107 => Self::R3,
            108 => Self::Start,
            109 => Self::Select,
            _ => return None,
        })
    }
}

/// The modifier held with a face button: which hotbar slots the face buttons reach.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    L1,
    R1,
    L1R1,
}

/// A set's twelve slots, in the order of the HUD: L1's four, L1+R1's, R1's, each Y, X, B, A
fn hotbar_slot(group: Group, face: Button, set: u8) -> Option<usize> {
    let face = match face {
        Button::Y => 0,
        Button::X => 1,
        Button::B => 2,
        Button::A => 3,
        _ => return None,
    };
    let group = match group {
        Group::L1 => 0,
        Group::L1R1 => 1,
        Group::R1 => 2,
    };
    Some(PAD_SET_SLOTS * set as usize + 4 * group + face)
}

/// Octant 0..8 of a direction, for "walk again when the direction turns".
fn octant(x: f32, y: f32) -> i32 {
    ((y.atan2(x) / std::f32::consts::FRAC_PI_4).round() as i32) & 7
}

/// The cell the left stick aims at from `cell`: `stick` is the raw stick (y down), `yaw` the camera's.
fn walk_target(cell: (u16, u16), stick: (f32, f32), yaw: f32) -> (i32, i32) {
    // screen up is +y on the map at yaw 0; the camera's yaw turns the screen over the map
    let (sx, sy) = (stick.0, -stick.1);
    let (sin, cos) = yaw.sin_cos();
    let dx = sx * cos - sy * sin;
    let dy = sx * sin + sy * cos;
    (
        (cell.0 as f32 + dx * WALK_REACH).round() as i32,
        (cell.1 as f32 + dy * WALK_REACH).round() as i32,
    )
}

/// The stick's direction on the map, a unit vector: `stick` raw (y down), `yaw` the camera's (as `walk_target`)
pub(super) fn map_direction(stick: (f32, f32), yaw: f32) -> (f32, f32) {
    let (sx, sy) = (stick.0, -stick.1);
    let (sin, cos) = yaw.sin_cos();
    let (dx, dy) = (sx * cos - sy * sin, sx * sin + sy * cos);
    let n = (dx * dx + dy * dy).sqrt().max(1e-6);
    (dx / n, dy / n)
}

/// d14 smooth movement: the stick's line on the map (through `origin`, along `dir`), kept while the stick's
/// angle stays within `STEER_REANCHOR_DEG` of it
#[derive(Clone, Copy, Debug)]
struct Steer {
    origin: (f32, f32),
    dir: (f32, f32),
    /// The last request: from which node, to which cell, when
    sent: Option<((u16, u16), (u16, u16), Instant)>,
}

/// The stick's line is drawn again (through the node the player heads to) when its angle turns more than this
/// (d30: 8°, was 6°: a hand's wobble keeps the line)
const STEER_REANCHOR_DEG: f32 = 8.0;
/// Cells a smooth stick request reaches along its step: the path stays at least two cells long between requests
const STEER_REACH: i32 = 3;

/// The step (one of the eight) from `node` that keeps nearest the line (`origin`, `dir`) while going along it;
/// `walkable` says which cells can be stood on (a diagonal also needs both cells beside it, as rAthena's paths)
fn steer_step(node: (i32, i32), origin: (f32, f32), dir: (f32, f32), walkable: &dyn Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    let mut best: Option<(f32, f32, (i32, i32))> = None;
    for s in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
        let len = if s.0 != 0 && s.1 != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
        let along = (s.0 as f32 * dir.0 + s.1 as f32 * dir.1) / len;
        // only the two steps either side of the stick's angle (within 45°): never a step away from the line's
        // way, so a node off the line is walked back to it, not zig-zagged about it
        if along < 0.7 || !step_ok(node, s, walkable) {
            continue;
        }
        let (px, py) = ((node.0 + s.0) as f32 - origin.0, (node.1 + s.1) as f32 - origin.1);
        let off = (px * dir.1 - py * dir.0).abs();
        let better = best.is_none_or(|(bo, ba, _)| off < bo - 1e-4 || (off < bo + 1e-4 && along > ba));
        if better {
            best = Some((off, along, s));
        }
    }
    best.map(|(_, _, s)| s)
}

fn step_ok(from: (i32, i32), s: (i32, i32), walkable: &dyn Fn(i32, i32) -> bool) -> bool {
    let to = (from.0 + s.0, from.1 + s.1);
    walkable(to.0, to.1) && (s.0 == 0 || s.1 == 0 || (walkable(from.0 + s.0, from.1) && walkable(from.0, from.1 + s.1)))
}

/// d30: between the grid's ways the line is walked one run at a time: the steps from a node along the line up to
/// and including its next minor step (the diagonal among straights, or the straight among diagonals), then the
/// major steps up to the one before the following minor, at most this many. rAthena's walk path to a cell is
/// diagonal-first (A* with a Manhattan heuristic, path.cpp), so a far target walked as an L (d25's 8-cell point:
/// three diagonals, five straights, renewed: the stair-step); a run's L strays under a cell from the line.
const RUN_MAX: usize = 8;

/// d25: the snap's limits: (enter within, keep while within), degrees from a grid way. d30: a few degrees (was
/// 20/25 and 15/20): within them exactly the grid's way, beyond them the stick's true angle
const SNAP_PAD: (f32, f32) = (7.0, 10.0);
const SNAP_TOUCH: (f32, f32) = (8.0, 12.0);
/// d32: the default, 8-way: each of the eight ways owns its ±22.5° sector and is left only 10° past the sector's
/// edge, so a slight push never changes the way; the walk goes straight along it (no off-way steps, the facing never
/// flips while the way holds). Settings › Display › Stick › Free angle brings back d30's true-angle line (SNAP_PAD /
/// SNAP_TOUCH)
const SNAP_8WAY: (f32, f32) = (22.5, 32.5);

/// d30: the run from `node` along the line (`origin`, `dir`): its steps' sum (the request's target offset) and
/// how many steps; None when no step along the line can be taken
fn line_run(node: (i32, i32), origin: (f32, f32), dir: (f32, f32), walkable: &dyn Fn(i32, i32) -> bool) -> Option<((i32, i32), usize)> {
    // the line's next steps from the node (as the per-node steer would take them)
    let mut steps = Vec::with_capacity(RUN_MAX * 2);
    let mut at = node;
    while steps.len() < RUN_MAX * 2 {
        let Some(s) = steer_step(at, origin, dir, walkable) else { break };
        steps.push(s);
        at = (at.0 + s.0, at.1 + s.1);
    }
    if steps.is_empty() {
        return None;
    }
    // the major step: the more frequent of the line's two
    let first = steps[0];
    let n_first = steps.iter().filter(|&&s| s == first).count();
    let major = if n_first * 2 >= steps.len() { first } else { *steps.iter().find(|&&s| s != first).unwrap_or(&first) };
    let mut taken = 0;
    let mut minor_seen = false;
    for (i, s) in steps.iter().enumerate() {
        if *s != major {
            if minor_seen {
                break;
            }
            minor_seen = true;
        }
        taken = i + 1;
        if taken >= RUN_MAX {
            break;
        }
    }
    let sum = steps[..taken].iter().fold((0, 0), |a, s| (a.0 + s.0, a.1 + s.1));
    Some((sum, taken))
}
/// d25: the controller's radial dead zone: a tilt under INNER is rest, over OUTER full; between, rescaled
const RADIAL_INNER: f32 = 0.15;
const RADIAL_OUTER: f32 = 0.92;

/// d25: a stick through the radial dead zone, its way kept, its tilt rescaled to 0..1
fn radial(x: f32, y: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    if m <= RADIAL_INNER {
        return (0.0, 0.0);
    }
    let k = ((m - RADIAL_INNER) / (RADIAL_OUTER - RADIAL_INNER)).min(1.0) / m;
    (x * k, y * k)
}

/// d25: `dir` (a unit vector on the map) snapped to the nearest of the grid's eight ways when within `limits.0`
/// degrees of it, or within `limits.1` of the way it was snapped to already; else as it is (between the ways)
fn snap_dir(dir: (f32, f32), snapped: Option<i32>, limits: (f32, f32)) -> ((f32, f32), Option<i32>) {
    let a = dir.1.atan2(dir.0).to_degrees().rem_euclid(360.0);
    let way = |o: i32| {
        let r = (o as f32 * 45.0).to_radians();
        (r.cos(), r.sin())
    };
    let off = |o: i32| {
        let d = (a - o as f32 * 45.0).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    if let Some(o) = snapped
        && off(o) <= limits.1
    {
        return (way(o), Some(o));
    }
    let nearest = ((a / 45.0).round() as i32).rem_euclid(8);
    if off(nearest) <= limits.0 {
        (way(nearest), Some(nearest))
    } else {
        (dir, None)
    }
}

/// d33: the touch stick as a thumb moves it: it wobbles a few degrees, its distance from the centre wanders, and it
/// dips toward the centre for a frame or two. Before d33 each dip read as letting go (the walk stopped and the 8-way
/// memory was lost, so the next frame could pick the neighbouring way: a zig-zag) and the per-axis dead zone bent
/// small angles. Now: a radial dead zone with hysteresis (engage past ENGAGE, let go under RELEASE), a dip shorter than
/// GRACE keeps walking the way it went, and the direction is smoothed (SMOOTH of each new sample), so wobble never
/// reaches a sector edge. Only a lifted finger (the stick exactly at rest) resets it.
#[derive(Default)]
struct TouchFilter {
    dir: Option<(f32, f32)>,
    magnitude: f32,
    engaged: bool,
    low_since: Option<Instant>,
}

/// d33b: 8-way walking has eight grid ways; a camera turned between them (22.5°, 30°) makes a push straight up the
/// screen walk visibly crooked. Once the camera rests this long after the player turned it, it eases to the nearest
/// 45°, where screen up/down/left/right and the diagonals are grid ways exactly (8-way only; not indoors, where the
/// camera keeps its fixed angle, nor with the free camera or in photo mode)
const DETENT_WAIT: Duration = Duration::from_millis(400);

const TOUCH_ENGAGE: f32 = 0.22;
const TOUCH_RELEASE: f32 = 0.12;
const TOUCH_GRACE: Duration = Duration::from_millis(250);
const TOUCH_SMOOTH: f32 = 0.25;

impl TouchFilter {
    fn step(&mut self, raw: (f32, f32), now: Instant) -> (f32, f32) {
        if raw == (0.0, 0.0) {
            *self = TouchFilter::default();
            return (0.0, 0.0);
        }
        let r = (raw.0 * raw.0 + raw.1 * raw.1).sqrt();
        let low = r < TOUCH_RELEASE || (!self.engaged && r < TOUCH_ENGAGE);
        if low {
            if self.engaged && let Some(d) = self.dir {
                let since = *self.low_since.get_or_insert(now);
                if now.duration_since(since) < TOUCH_GRACE {
                    return (d.0 * self.magnitude, d.1 * self.magnitude);
                }
            }
            self.engaged = false;
            self.dir = None;
            self.low_since = None;
            return (0.0, 0.0);
        }
        self.engaged = true;
        self.low_since = None;
        let u = (raw.0 / r, raw.1 / r);
        let d = match self.dir {
            Some(p) => {
                let (dx, dy) = (p.0 * (1.0 - TOUCH_SMOOTH) + u.0 * TOUCH_SMOOTH, p.1 * (1.0 - TOUCH_SMOOTH) + u.1 * TOUCH_SMOOTH);
                let n = (dx * dx + dy * dy).sqrt().max(1e-6);
                (dx / n, dy / n)
            }
            None => u,
        };
        self.dir = Some(d);
        self.magnitude = r.min(1.0);
        (d.0 * self.magnitude, d.1 * self.magnitude)
    }
}

fn dead(v: f32) -> f32 {
    if v.abs() <= DEADZONE { 0.0 } else { v }
}

#[derive(Default)]
pub(crate) struct Gamepad {
    held: HashSet<Button>,
    /// Pressed since the last frame, in order.
    fresh: Vec<Button>,
    released: Vec<Button>,
    axes: [f32; 24],
    /// Hotbar set (Select+L1/R1): 0 to `PAD_SETS - 1`.
    pub(crate) set: u8,
    /// iOS HUD: the monster the crosshair picked last (still the current one while the player walks to it)
    pub(crate) crosshair: Option<u32>,
    /// fx1 (rv1 B1): a slot tapped by touch in landscape with a monster being fought: cast at it once the slot's
    /// skill waits for a target (the monster, frames left to wait for the hotbar's events)
    pub(crate) touch_cast: Option<(u32, u8)>,
    /// fx1 (playtest rule 4): items still to pick up after one press of Pick up
    pub(crate) pickup_queue: Vec<u32>,
    /// Seconds the camera readout still shows
    readout: f32,
    /// R3 was pressed: the starting view, next frame
    pub(crate) reset: bool,
    /// Last walk request: when, and the octant it went.
    walk: Option<(Instant, i32)>,
    /// d14 smooth movement: the stick's line while it is held
    steer: Option<Steer>,
    /// d25: the grid way the stick is snapped to (0 = +x, counter-clockwise in eighths), and the snap's limits
    /// (enter, keep) in degrees for the stick held now
    snapped: Option<i32>,
    snap_limits: (f32, f32),
    /// d33: the touch stick's filter
    touch_filter: TouchFilter,
    /// d33b: the camera's yaw as last seen and since when it rests (the 45° detent)
    detent_seen: f32,
    detent_since: Option<Instant>,
    /// d15: the stick let go: the cell the walk ends on, and when (a server walk already on its way then is cut
    /// there: `handle_player_moved`)
    pub(crate) release_stop: Option<((u16, u16), Instant)>,
    /// d37: the stick (controller or touch) was pushed last frame
    stick_held: bool,
    last_frame: Option<Instant>,
    /// The pad drives the cursor from here (logical px), seeded from the mouse position.
    cursor: Option<(f32, f32)>,
    /// d18: the cursor was just put at its start (cursor mode on): moved there on the next frame
    cursor_seeded: bool,
    /// Pressed while the menu was open: the menu's keys, so their release is not a click.
    menu_presses: HashSet<Button>,
    /// d18: the console scheme (iOS): the controller's snapshot, the soft-locked target, cursor mode
    pub(crate) console: super::console::ConsoleState,
}

impl Gamepad {
    /// A controller button: noted for the next frame. False for anything else (keyboards keep their keys).
    pub(crate) fn key(&mut self, event: &KeyEvent) -> bool {
        // and: PlayRO's Android host: a controller's keys go into its snapshot (android_pad.rs), read by poll_pad
        if super::android_pad::active()
            && let Key::Unidentified(NativeKey::Android(code)) = &event.logical_key
        {
            return !event.repeat && super::android_pad::key(*code, event.state == ElementState::Pressed)
                || event.repeat && super::android_pad::bit(*code).is_some();
        }
        let button = match (&event.logical_key, event.physical_key) {
            (Key::Unidentified(NativeKey::Android(code)), _) => Button::from_android(*code),
            (_, PhysicalKey::Code(code)) => self.arrow(code, event.state),
            _ => None,
        };
        let Some(button) = button else {
            return false;
        };
        match event.state {
            ElementState::Pressed if !event.repeat => self.press(button),
            ElementState::Pressed => {}
            ElementState::Released => self.release(button),
        }
        true
    }

    /// Controllers that send their D-pad as arrow keys: the pad's own with Select held (zoom), plain
    /// arrow keys otherwise. A release is the pad's while its button is held, also when Select was let go first.
    fn arrow(&self, code: KeyCode, state: ElementState) -> Option<Button> {
        let button = match code {
            KeyCode::ArrowUp => Button::Up,
            KeyCode::ArrowDown => Button::Down,
            KeyCode::ArrowLeft => Button::Left,
            KeyCode::ArrowRight => Button::Right,
            _ => return None,
        };
        let held = |b| self.held.contains(&b);
        (held(Button::Select) || (state == ElementState::Released && held(button))).then_some(button)
    }

    pub(crate) fn axis(&mut self, id: u32, value: f64) {
        let Some(slot) = self.axes.get_mut(id as usize) else {
            return;
        };
        *slot = value as f32;
        match id {
            axis::HAT_X => {
                self.set_held(Button::Left, value < -0.5);
                self.set_held(Button::Right, value > 0.5);
            }
            axis::HAT_Y => {
                self.set_held(Button::Up, value < -0.5);
                self.set_held(Button::Down, value > 0.5);
            }
            // triggers that only report an axis still work as L2/R2
            axis::LTRIGGER | axis::BRAKE => {
                let v = self.axes[axis::LTRIGGER as usize].max(self.axes[axis::BRAKE as usize]);
                self.set_held(Button::L2, v > 0.5);
            }
            axis::RTRIGGER | axis::GAS => {
                let v = self.axes[axis::RTRIGGER as usize].max(self.axes[axis::GAS as usize]);
                self.set_held(Button::R2, v > 0.5);
            }
            _ => {}
        }
    }

    /// d18: whether `button` is down now
    pub(crate) fn held(&self, button: Button) -> bool {
        self.held.contains(&button)
    }

    /// d18: the left stick past its dead zone, y down
    pub(super) fn left_stick(&self) -> (f32, f32) {
        self.stick(axis::X, axis::Y)
    }

    /// d18: the right stick past its dead zone, y down
    pub(crate) fn right_stick(&self) -> (f32, f32) {
        self.stick(axis::Z, axis::RZ)
    }

    /// d18: R3: the starting view next frame
    pub(super) fn request_reset(&mut self) {
        self.reset = true;
    }

    /// d18: the free cursor starts at `at` (UI units)
    pub(crate) fn seed_cursor(&mut self, at: (f32, f32)) {
        self.cursor = Some(at);
        self.cursor_seeded = true;
    }

    /// kb: the presses and releases since the last frame, taken (the controller's on-screen keyboard reads them)
    pub(super) fn take_presses(&mut self) -> (Vec<Button>, Vec<Button>) {
        (std::mem::take(&mut self.fresh), std::mem::take(&mut self.released))
    }

    /// kb: `button`'s press since the last frame taken away from the rest of the frame; whether there was one
    pub(super) fn take_press(&mut self, button: Button) -> bool {
        let before = self.fresh.len();
        self.fresh.retain(|&b| b != button);
        self.fresh.len() != before
    }

    fn press(&mut self, button: Button) {
        if self.held.insert(button) {
            self.fresh.push(button);
        }
    }

    fn release(&mut self, button: Button) {
        if self.held.remove(&button) {
            self.released.push(button);
        }
    }

    fn set_held(&mut self, button: Button, down: bool) {
        if down {
            self.press(button)
        } else {
            self.release(button)
        }
    }

    /// Select held this frame: still down, or let go since the last one (a quick Select+D-pad press can start
    /// and end between two frames).
    fn select_down(&self) -> bool {
        self.held.contains(&Button::Select) || self.released.contains(&Button::Select)
    }

    fn stick(&self, x: u32, y: u32) -> (f32, f32) {
        (dead(self.axes[x as usize]), dead(self.axes[y as usize]))
    }

    /// The group a face button is read in. A shoulder pressed in the same frame as the face button does
    /// not count (roBrowser reads only held modifiers).
    fn group(&self) -> Option<Group> {
        let held = |b: Button| self.held.contains(&b) && !self.fresh.contains(&b);
        match (held(Button::L1), held(Button::R1)) {
            (true, true) => Some(Group::L1R1),
            (true, false) => Some(Group::L1),
            (false, true) => Some(Group::R1),
            (false, false) => None,
        }
    }

    /// How far a trigger is pressed, 0 to 1: its axis, or all the way for one that only sends a button
    pub(super) fn trigger(&self, button: Button) -> f32 {
        let (a, b) = match button {
            Button::L2 => (axis::LTRIGGER, axis::BRAKE),
            _ => (axis::RTRIGGER, axis::GAS),
        };
        let analog = self.axes[a as usize].max(self.axes[b as usize]);
        if analog > TRIGGER_REST {
            analog.min(1.0)
        } else if self.held.contains(&button) {
            1.0
        } else {
            0.0
        }
    }

    /// R2 minus L2, a light press counting less (squared): -1 to 1
    fn trigger_turn(&self) -> f32 {
        let curve = |v: f32| v * v;
        curve(self.trigger(Button::R2)) - curve(self.trigger(Button::L2))
    }
}

impl App {
    /// Once per frame, before the UI is built: what the pad did since the last one.
    pub(crate) fn gamepad_frame(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
        let now = Instant::now();
        let dt = self
            .gamepad
            .last_frame
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        self.gamepad.last_frame = Some(now);
        self.poll_pad(now);
        self.apply_input_mode();
        // kb: the on-screen keyboard up takes the controller (input/text_entry.rs)
        if self.text_entry_pad_frame(event_loop, window, now) {
            return;
        }
        if self.console_scheme() {
            self.console_frame(event_loop, window, now, dt);
            return;
        }

        self.gamepad_cursor(event_loop, window, dt);
        self.gamepad_walk(now);
        self.gamepad_camera(dt);
        self.touch_actions();
        self.touch_wheel_frame(event_loop, dt);

        let select = self.gamepad.select_down();
        let fresh = std::mem::take(&mut self.gamepad.fresh);
        let released = std::mem::take(&mut self.gamepad.released);
        let group = self.gamepad.group();
        for &button in &fresh {
            self.gamepad_press(event_loop, window, button, select, group);
        }
        for button in released {
            if self.gamepad.menu_presses.remove(&button) {
                continue;
            }
            match button {
                Button::A => self.gamepad_click(
                    event_loop,
                    window,
                    MouseButton::Left,
                    ElementState::Released,
                ),
                Button::B => self.gamepad_click(
                    event_loop,
                    window,
                    MouseButton::Right,
                    ElementState::Released,
                ),
                _ => {}
            }
        }
    }

    /// d18: the controller's snapshot (the host's and the script's virtual one) as presses, releases and axes; a
    /// controller connected or gone is logged. Any input from it is controller mode (Automatic)
    fn poll_pad(&mut self, now: Instant) {
        use super::pad::{PadSnapshot, buttons as pb, merge, read_source};
        let real = if self.gamepad.console.virt.masks_real() { None } else { read_source() };
        let virt = self.gamepad.console.virt.snapshot(now);
        let prev = self.gamepad.console.prev;
        // pI: the portrait deck's stick and A, a touch controller as the TV's phone pad is: merged after the Swap A/B
        // (its A is always A) and not a controller's input for the mode (the HUD stays the portrait one)
        let deck = self.deck_snapshot();
        let deck_live = deck.buttons != 0 || deck.left != [0.0; 2];
        if real.is_none() && !virt.connected && !prev.connected && !deck_live && prev == PadSnapshot::default() {
            return;
        }
        let mut snap = merge(real.unwrap_or_default(), virt);
        // mJ: Settings › Comfort's controller map: a button waited for takes the next press (none of it reaches the
        // game, until it is let go); then each physical button does its function's job
        snap.buttons = self.remap_pad_buttons(snap.buttons);
        // d21: Swap A/B: the bottom and right buttons trade roles before anything reads them (the setting changed
        // while a button is held: last frame's state is read the new way too, so no press appears from nothing)
        let swap = self.swap_ab();
        let mut prev = prev;
        if swap != self.gamepad.console.swapped {
            self.gamepad.console.swapped = swap;
            let (a, b) = (prev.buttons & pb::A != 0, prev.buttons & pb::B != 0);
            prev.buttons &= !(pb::A | pb::B);
            prev.buttons |= if a { pb::B } else { 0 } | if b { pb::A } else { 0 };
            let (ha, hb) = (self.gamepad.held.remove(&Button::A), self.gamepad.held.remove(&Button::B));
            if ha {
                self.gamepad.held.insert(Button::B);
            }
            if hb {
                self.gamepad.held.insert(Button::A);
            }
        }
        if swap {
            let (a, b) = (snap.buttons & pb::A != 0, snap.buttons & pb::B != 0);
            snap.buttons &= !(pb::A | pb::B);
            if a {
                snap.buttons |= pb::B;
            }
            if b {
                snap.buttons |= pb::A;
            }
        }
        let pad_only = snap;
        snap.buttons |= deck.buttons;
        if deck.left != [0.0; 2] {
            snap.left = deck.left;
        }
        if snap.connected != prev.connected || snap.kind != prev.kind {
            tracing::info!("pad: controller {} ({:?})", if snap.connected { "connected" } else { "gone" }, snap.kind);
            self.gamepad.console.connected = snap.connected;
            self.gamepad.console.kind = snap.kind;
            if !snap.connected && self.config.ios_input_mode != nostalre_game::display::InputMode::Controller {
                // the controller gone: the touch HUD again; kbm: mouse & keyboard on a desktop host
                let after = self.controls().without_pad(self.config.ios_input_mode, nostalre_resources::platform::desktop_input());
                self.set_controls(after);
                self.set_cursor_mode(false);
            }
            // fx3 (N8): a controller connecting on the account screens (New character, character select, Connect)
            // switches them to its words and hint row at once, not at its first press
            // fx2: not for the simulator's own controller ("Other", there at every launch) in a scripted run: a touch
            // script started in controller mode (its taps found the pad's tab ids); the scripts' `pad connect` still does
            // fx3: at the root: on a simulator build the iOS simulator's always-present virtual "Other" pad never counts
            // (scripted or not), unless NOSTALRE_SIM_PAD=1 asks for it; a device's own generic controller still does
            let simulator_pad = snap.kind == crate::input::pad::PadKind::Other
                && (cfg!(target_abi = "sim") || std::env::var_os("NOSTALRE_SCRIPT").is_some())
                && std::env::var_os("NOSTALRE_SIM_PAD").is_none_or(|v| v != "1");
            if snap.connected
                && !prev.connected
                && !simulator_pad
                && self.game.session.app_state != AppState::InGame
                && self.pad_takes_hud()
            {
                tracing::info!("pad: controller connected on an account screen: controller mode");
                self.gamepad.console.mode_since = Some(now);
                self.set_controls(nostalre_game::display::Controls::Controller);
            }
        }
        const MAP: [(u32, Button); 14] = [
            (pb::A, Button::A),
            (pb::B, Button::B),
            (pb::X, Button::X),
            (pb::Y, Button::Y),
            (pb::LB, Button::L1),
            (pb::RB, Button::R1),
            (pb::L3, Button::L3),
            (pb::R3, Button::R3),
            (pb::MENU, Button::Start),
            (pb::VIEW, Button::Select),
            (pb::UP, Button::Up),
            (pb::DOWN, Button::Down),
            (pb::LEFT, Button::Left),
            (pb::RIGHT, Button::Right),
        ];
        for (bit, button) in MAP {
            let (was, is) = (prev.buttons & bit != 0, snap.buttons & bit != 0);
            if is && !was {
                self.gamepad.press(button);
            } else if was && !is {
                self.gamepad.release(button);
            }
        }
        if snap.connected || prev.connected || deck_live || prev.left != [0.0; 2] {
            // y up on the snapshot, down here (Android's axes)
            self.gamepad.axis(axis::X, f64::from(snap.left[0]));
            self.gamepad.axis(axis::Y, f64::from(-snap.left[1]));
            self.gamepad.axis(axis::Z, f64::from(snap.right[0]));
            self.gamepad.axis(axis::RZ, f64::from(-snap.right[1]));
            self.gamepad.axis(axis::LTRIGGER, f64::from(snap.lt));
            self.gamepad.axis(axis::RTRIGGER, f64::from(snap.rt));
        }
        let tilt = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt() > 0.35;
        // the controller's own input (not the portrait deck's) switches to controller mode
        let active = pad_only.buttons & !prev.buttons != 0
            || tilt(pad_only.left)
            || tilt(pad_only.right)
            || (pad_only.lt > 0.3 && prev.lt <= 0.3)
            || (pad_only.rt > 0.3 && prev.rt <= 0.3);
        // d30: the host asked to start in controller mode (the Deck): once, as soon as a controller is there and the
        // UI exists
        if !self.gamepad.console.launch_mode_done
            && snap.connected
            && self.ui_context.is_some()
            && super::pad::start_in_controller_mode()
        {
            self.gamepad.console.launch_mode_done = true;
            if self.pad_takes_hud() {
                tracing::info!("pad: controller mode at launch");
                self.gamepad.console.mode_since = Some(now);
                self.set_controls(nostalre_game::display::Controls::Controller);
            }
        }
        // d40: controller input hides the mouse cursor (ours, drawn after a real mouse moved) and the system's again
        // (the Deck in Game Mode: gamescope's first pointer event at launch drew ours in the middle for good)
        if active && std::mem::take(&mut self.real_mouse) {
            tracing::info!("input: controller input: the cursor is hidden");
            if let Some(window) = &self.window {
                window.set_cursor_visible(false);
            }
        }
        if active && self.pad_takes_hud() {
            let was = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
            if !was {
                tracing::info!("pad: controller mode");
                self.gamepad.console.mode_since = Some(now);
            }
            self.set_controls(nostalre_game::display::Controls::Controller);
        }
        self.gamepad.console.prev = snap;
    }

    /// d60v (a tester: "force a specific control input ... without the detection switching back and forth"):
    /// Settings › Controls › Controller holds controller mode against a keyboard's key and a finger (or the mouse's
    /// touches) while a controller is connected; without one they bring the touch HUD back, so there are controls
    pub(crate) fn controller_locked(&self) -> bool {
        self.config.ios_input_mode == nostalre_game::display::InputMode::Controller && self.gamepad.console.connected
    }

    /// kbm: the controls the HUD is drawn for now
    pub(crate) fn controls(&self) -> nostalre_game::display::Controls {
        use nostalre_game::display::Controls;
        match &self.ui_context {
            Some(c) if c.pad_labels => Controls::Controller,
            Some(c) if c.kbm => Controls::MouseKeyboard,
            _ => Controls::Touch,
        }
    }

    /// kbm: the HUD's controls for them (`pad_labels`, `kbm`) and the host's mouse (a finger or a mouse)
    pub(crate) fn set_controls(&mut self, controls: nostalre_game::display::Controls) {
        use nostalre_game::display::Controls;
        self.with_ui(|ui| {
            ui.pad_labels = controls == Controls::Controller;
            ui.kbm = controls == Controls::MouseKeyboard;
        });
        nostalre_resources::platform::set_mouse_as_touch(controls != Controls::MouseKeyboard);
    }

    /// kbm (playtest: "a mouse move/click or a keyboard key switches back to mouse & keyboard; only a real touchscreen
    /// finger brings the touch overlay"): an input the player gave; the HUD follows it as Settings › Controls says
    /// (`Controls::after`: a forced mode holds, d60v's Controller while a controller is connected)
    pub(crate) fn input_seen(&mut self, input: nostalre_game::display::InputSource) {
        let now = self.controls();
        let next = now.after(
            input,
            self.config.ios_input_mode,
            nostalre_resources::platform::desktop_input(),
            self.gamepad.console.connected,
        );
        if next != now {
            tracing::info!("input: {input:?}: {now:?} -> {next:?}");
            self.set_controls(next);
        }
    }

    /// kbm: a controller's input takes the HUD (not while Settings › Controls is Touch or Mouse & keyboard)
    fn pad_takes_hud(&self) -> bool {
        use nostalre_game::display::{Controls, InputSource};
        self.controls().after(
            InputSource::Pad,
            self.config.ios_input_mode,
            nostalre_resources::platform::desktop_input(),
            self.gamepad.console.connected,
        ) == Controls::Controller
    }

    /// d18: the Settings' Controls choice: Touch keeps the touch HUD, Controller the controller's (while one is
    /// connected: without one it would leave no controls), Automatic follows the last input
    fn apply_input_mode(&mut self) {
        use nostalre_game::display::{Controls, InputMode};
        let connected = self.gamepad.console.connected;
        let desktop = nostalre_resources::platform::desktop_input();
        // kbm: a desktop host starts in mouse & keyboard mode (Automatic), once the UI is there
        if desktop && !self.gamepad.console.kbm_launch_done && self.ui_context.is_some() {
            self.gamepad.console.kbm_launch_done = true;
            let start = Controls::at_launch(self.config.ios_input_mode, desktop);
            if !self.ui_context.as_ref().is_some_and(|c| c.pad_labels) {
                tracing::info!("input: controls at launch {start:?}");
                self.set_controls(start);
            }
        }
        match self.config.ios_input_mode {
            InputMode::Touch => self.set_controls(Controls::Touch),
            InputMode::Controller if connected => self.set_controls(Controls::Controller),
            InputMode::MouseKeyboard if desktop => self.set_controls(Controls::MouseKeyboard),
            _ => {}
        }
        // kbm: never off a desktop host (iOS, Android, the Deck); the host's filter follows the mode
        if !desktop && self.ui_context.as_ref().is_some_and(|c| c.kbm) {
            self.with_ui(|ui| ui.kbm = false);
        }
        let kbm = self.ui_context.as_ref().is_some_and(|c| c.kbm && !c.pad_labels);
        nostalre_resources::platform::set_mouse_as_touch(!kbm);
        nostalre_ui_component::menu::set_pad_connected(connected);
        let style = match self.gamepad.console.kind {
            super::pad::PadKind::PlayStation => nostalre_ui_component::pad_glyph::PadStyle::PlayStation,
            super::pad::PadKind::Nintendo => nostalre_ui_component::pad_glyph::PadStyle::Nintendo,
            _ => nostalre_ui_component::pad_glyph::PadStyle::Xbox,
        };
        nostalre_ui_component::pad_glyph::set_controller(style, self.swap_ab());
        let pad_mode = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        if !pad_mode && self.gamepad.console.cursor_mode {
            self.set_cursor_mode(false);
        }
    }

    /// d18: the console scheme's frame (iOS): the cursor in cursor mode, the walk, the camera, the touch
    /// controls' taps, the soft-locked target, then the presses; the controller's HUD while in controller mode
    fn console_frame(&mut self, event_loop: &ActiveEventLoop, window: WindowId, now: Instant, dt: f32) {
        self.camera_detent(now);
        // mE: the world map up: the sticks pan it and the triggers zoom it (console_press gives it the buttons); the
        // player stands and the camera stays
        let world_map = self.world_map_up();
        if world_map {
            let (l, r) = (self.gamepad.left_stick(), self.gamepad.right_stick());
            let (lt, rt) = (self.gamepad.trigger(Button::L2), self.gamepad.trigger(Button::R2));
            self.windows.world_map_window.pad_axes([l.0, -l.1], [r.0, -r.1], lt, rt);
        }
        if self.gamepad.console.cursor_mode && !self.gamepad.console.wheel && !world_map {
            self.gamepad_cursor(event_loop, window, dt);
        }
        // d19: in a menu, a window or a dialog the stick moves the focus (console_nav_repeat), not the player
        let navigating = world_map || self.console_nav_repeat(now);
        if (!navigating || self.gamepad.console.cursor_mode) && !world_map {
            self.gamepad_walk(now);
        } else if self.lab_mode() > 0 {
            // d36: a menu, a dialog: the lab's walk stops (the map server's direction walk with it)
            self.lab_release();
        }
        // kg: the right stick scrolls a glass item list (identify...) instead of turning the camera under it; sp: a
        // shop's details; hb: any glass window's pane (the topmost)
        self.pane_stick_scroll(now);
        // sp: nor under a shop; hb: nor under a window whose pane takes the stick
        if !world_map && !self.item_list_glass_up() && !self.shop_stick_up() && !self.pane_stick_up() {
            self.gamepad_camera(dt);
        }
        self.touch_actions();
        // pI: the portrait deck's slots and buttons
        self.deck_actions(event_loop);
        self.update_soft_target();
        self.aim_frame(dt);
        self.wheel_frame();
        self.touch_wheel_frame(event_loop, dt);
        self.trace_open_windows();
        // d20/d21: the minimap's zoom as the controller left it, in controller mode only (a new map starts it at the
        // whole map); the touch HUD keeps its own taps, unkept, as in d17
        let pad_mode = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        if pad_mode && self.windows.minimap_window.zoom() != self.config.ios_minimap_zoom {
            self.windows.minimap_window.set_zoom(self.config.ios_minimap_zoom);
            self.gamepad.console.zoom_applied = true;
        } else if !pad_mode && std::mem::take(&mut self.gamepad.console.zoom_applied) {
            self.windows.minimap_window.set_zoom(0);
        }
        self.with_ui(|ui| ui.pad_targets = pad_mode);
        // d20: the set held, for the skill bar picker (cl: else the set its LB / RB turned to)
        let held_set = self.pad_active_set();
        if !self.windows.menu.picking() {
            self.gamepad.console.picker_set = 0;
        }
        let held_set = if held_set == 0 { self.gamepad.console.picker_set } else { held_set };
        // d29: the Bottom bar is the one controller HUD
        let bar = pad_mode;
        self.with_ui(|ui| {
            ui.pad_set = held_set;
            ui.pad_direct = None;
            ui.pad_bar = bar;
        });
        self.nav_frame();
        let fresh = std::mem::take(&mut self.gamepad.fresh);
        let released = std::mem::take(&mut self.gamepad.released);
        for button in fresh {
            if crate::script::trace() {
                tracing::info!("trace: pad press {button:?}");
            }
            self.console_press(event_loop, window, button);
        }
        for button in released {
            self.console_release(event_loop, window, button);
        }
        let old = self.windows.hud.input.pad.take();
        // pI: the portrait layout draws the controller's soft target (its ring, A's verb on the deck)
        let pad_mode = pad_mode || self.windows.hud.portrait;
        self.windows.hud.input.pad = pad_mode.then(|| {
            let mut hud = self.pad_hud();
            if hud.set != self.gamepad.console.last_set {
                self.gamepad.console.last_set = hud.set;
                self.gamepad.console.set_changed = Some(now);
                hud.set_age = 0.0;
            }
            if let Some(old) = old {
                hud.faces = old.faces;
                hud.dpad = old.dpad;
            }
            hud
        });
        if let Some(mut hud) = self.windows.hud.input.pad.take() {
            self.settle_plate(&mut hud, dt);
            self.windows.hud.input.pad = Some(hud);
        }
    }

    /// d33b: the camera's 45° detent (DETENT_WAIT)
    fn camera_detent(&mut self, now: Instant) {
        // d34: opt-in (Settings › Display › Controller › Camera: settle to 45°, default off: the camera stays where
        // the player leaves it)
        if !self.config.camera_settle || self.config.stick_free_angle || self.config.free_camera || self.game.session.camera_locked || self.photo_active() {
            return;
        }
        let Some(r) = &mut self.renderer else { return };
        let dest = r.camera.dest_yaw;
        if (dest - self.gamepad.detent_seen).abs() > 1e-5 || self.gamepad.detent_since.is_none() {
            self.gamepad.detent_seen = dest;
            self.gamepad.detent_since = Some(now);
            return;
        }
        if self.gamepad.detent_since.is_some_and(|t| now.duration_since(t) < DETENT_WAIT) {
            return;
        }
        let step = std::f32::consts::FRAC_PI_4;
        let snapped = (dest / step).round() * step;
        if (snapped - dest).abs() > 1e-4 {
            r.camera.dest_yaw = snapped;
            self.gamepad.detent_seen = snapped;
            if crate::script::trace() {
                tracing::info!("trace: camera detent {:.1}° -> {:.0}°", dest.to_degrees(), snapped.to_degrees());
            }
        }
    }

    pub(super) fn pad_menu_press(&mut self, button: Button) -> bool {
        self.menu_press(button)
    }

    /// The D-pad as the arrow keys
    pub(super) fn pad_arrow(&mut self, button: Button) {
        match button {
            Button::Up => self.with_ui(|ui| ui.key_up = true),
            Button::Down => self.with_ui(|ui| ui.key_down = true),
            Button::Left => self.with_ui(|ui| ui.key_left = true),
            Button::Right => self.with_ui(|ui| ui.key_right = true),
            _ => {}
        }
    }

    pub(super) fn pad_click(&mut self, event_loop: &ActiveEventLoop, window: WindowId, button: MouseButton, state: ElementState) {
        self.gamepad_click(event_loop, window, button, state);
    }

    pub(super) fn with_ui_pub(&mut self, set: impl FnOnce(&mut nostalre_ui::context::UiContext)) {
        self.with_ui(set);
    }

    fn gamepad_press(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: WindowId,
        button: Button,
        select: bool,
        group: Option<Group>,
    ) {
        let in_game = self.game.session.app_state == AppState::InGame;
        let playing = in_game && !self.windows.menu.is_open();
        // kbm: not while Settings › Controls holds mouse & keyboard
        if self.pad_takes_hud() || !nostalre_resources::platform::desktop_input() {
            self.with_ui(|ui| ui.pad_labels = true);
            self.with_ui(|ui| ui.kbm = false);
        }
        if select {
            match button {
                Button::Start => self.with_ui(|ui| ui.key_escape = true),
                Button::L1 if playing => {
                    self.gamepad.set = (self.gamepad.set + PAD_SETS - 1) % PAD_SETS;
                }
                Button::R1 if playing => self.gamepad.set = (self.gamepad.set + 1) % PAD_SETS,
                // mH-4: Select + A / B: the best HP / SP potion
                Button::A if playing => self.use_best_potion(nostalre_game::best_potion::Pool::Hp, "Select+A"),
                Button::B if playing => self.use_best_potion(nostalre_game::best_potion::Pool::Sp, "Select+B"),
                // le: Select + R3: the newest equipment or card pickup's sheet
                Button::R3 if playing => self.open_newest_pickup("Select+R3"),
                _ => {}
            }
            return;
        }
        if in_game && self.windows.menu.is_open() && self.menu_press(button) {
            self.gamepad.menu_presses.insert(button);
            return;
        }
        if in_game
            && group.is_none()
            && self.windows.npc_shop.shop.is_open()
            && self.shop_press(button)
        {
            self.gamepad.menu_presses.insert(button);
            return;
        }
        if in_game
            && group.is_none()
            && self.windows.npc_dialog.dialog.is_open()
            && self.dialog_press(button)
        {
            self.gamepad.menu_presses.insert(button);
            return;
        }
        match button {
            Button::Start => self.with_ui(|ui| ui.key_enter = true),
            Button::Up => self.with_ui(|ui| ui.key_up = true),
            Button::Down => self.with_ui(|ui| ui.key_down = true),
            Button::Left => self.with_ui(|ui| ui.key_left = true),
            Button::Right => self.with_ui(|ui| ui.key_right = true),
            Button::A | Button::B | Button::X | Button::Y if group.is_some() => {
                if let Some(slot) = group.and_then(|g| hotbar_slot(g, button, self.gamepad.set)) {
                    self.use_hotbar_slot(slot);
                }
            }
            Button::A => {
                self.gamepad_click(event_loop, window, MouseButton::Left, ElementState::Pressed)
            }
            Button::B => self.gamepad_click(
                event_loop,
                window,
                MouseButton::Right,
                ElementState::Pressed,
            ),
            Button::X if in_game => self.attack_closest_monster(),
            Button::Y if in_game => {
                if !self.pick_up_closest_item() {
                    self.talk_to_nearest_npc();
                }
            }
            Button::R3 if in_game => self.gamepad.reset = true,
            // rs: out of the game Y is Tab: character select's Play online / Single player
            Button::Y => self.with_ui(|ui| ui.key_tab = true),
            // fx3 (S5): X is Delete at character select (its hint row says so)
            Button::X if self.game.session.app_state == nostalre_game::app_state::AppState::CharacterSelect => {
                self.with_ui(|ui| ui.key_delete = true)
            }
            _ => {}
        }
    }

    /// The menu's keys (`docs/nostalre-menu.md`): A opens, B goes back, L1 and R1 turn the tabs, Y takes
    /// off or drops, X puts on the skill bar; false for a button the menu leaves alone
    fn menu_press(&mut self, button: Button) -> bool {
        match button {
            Button::A => self.with_ui(|ui| ui.key_enter = true),
            Button::B => self.with_ui(|ui| ui.key_escape = true),
            Button::Y => self.with_ui(|ui| ui.key_delete = true),
            Button::X => self.with_ui(|ui| ui.pressed_codes.push(KeyCode::KeyS)),
            Button::L1 => self.with_ui(|ui| ui.pressed_codes.push(KeyCode::PageUp)),
            Button::R1 => self.with_ui(|ui| ui.pressed_codes.push(KeyCode::PageDown)),
            _ => return false,
        }
        true
    }

    /// An NPC's dialog: A goes on (next, close, the chosen line), B cancels, the D-pad picks a line (arrow
    /// keys); X and Y wait, so a press meant for the dialog attacks or talks to no one
    fn dialog_press(&mut self, button: Button) -> bool {
        match button {
            Button::A => self.with_ui(|ui| ui.key_enter = true),
            Button::B => self.with_ui(|ui| ui.key_escape = true),
            Button::X | Button::Y => {}
            _ => return false,
        }
        true
    }

    /// A shop (buy, sell, a market, a barter): the D-pad (arrow keys) walks the list, the basket and, down off
    /// the basket, its Buy and Cancel; A moves the picked line across, presses the button or answers the amount
    /// (where Left/Right step it by ten), B closes the amount or the shop, Start buys or sells; X and Y wait
    fn shop_press(&mut self, button: Button) -> bool {
        match button {
            Button::A => self.with_ui(|ui| ui.key_enter = true),
            Button::B => self.with_ui(|ui| ui.key_escape = true),
            Button::Start => self.with_ui(|ui| ui.pressed_codes.push(KeyCode::Space)),
            // d26: R3 the picked line's information and comparison
            Button::R3 => self.with_ui(|ui| ui.pressed_codes.push(KeyCode::KeyC)),
            Button::X | Button::Y => {}
            _ => return false,
        }
        true
    }

    fn with_ui(&mut self, set: impl FnOnce(&mut nostalre_ui::context::UiContext)) {
        if let Some(ui) = &mut self.ui_context {
            set(ui);
        }
    }

    /// The camera while buttons are held: L2/R2 or the touch turn buttons turn it (tilt with Select),
    /// Select+Up/Down or the touch zoom buttons zoom. Not while the menu is open. The HUD's readout shows
    /// while it moves and a moment after
    fn gamepad_camera(&mut self, dt: f32) {
        self.gamepad.readout = (self.gamepad.readout - dt).max(0.0);
        let playing =
            self.game.session.app_state == AppState::InGame && !self.windows.menu.is_open();
        let touch = self.windows.hud.touch_input();
        let pad = &self.gamepad;
        let select = pad.select_down();
        // d18: the console scheme turns and zooms with the right stick (`console_camera`); its triggers are the
        // hotbar's
        let console = self.console_scheme();
        let turn = if console { touch.turn } else { (pad.trigger_turn() + touch.turn).clamp(-1.0, 1.0) };
        let zoom = match (
            pad.held.contains(&Button::Up),
            pad.held.contains(&Button::Down),
        ) {
            (true, false) if select && !console => 1.0,
            (false, true) if select && !console => -1.0,
            _ => touch.zoom,
        };
        let compass = std::mem::take(&mut self.windows.minimap_window.compass_tapped);
        let reset = std::mem::take(&mut self.gamepad.reset) || touch.reset || compass;
        if touch.reset || compass {
            tracing::info!("trace: camera reset (the HUD's button)");
        }
        let stick_camera = playing && console && self.console_camera(dt);
        let moving = playing && (turn != 0.0 || zoom != 0.0 || reset || stick_camera);
        if moving {
            self.gamepad.readout = READOUT_LINGER;
        }
        let pad = &self.gamepad;
        let select = pad.select_down() && !console;
        let control = self.camera_control();
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let camera = &mut renderer.camera;
        // d60h: the map's compass (a tap resets the view) while the view is off its start
        self.windows.hud.input.touch_slots.camera_turn = camera.off_start(control);
        self.windows.hud.input.camera = (playing && self.gamepad.readout > 0.0).then(|| {
            nostalre_ui_component::hud::CameraReadout {
                turn_deg: camera.yaw.to_degrees().rem_euclid(360.0),
                tilt_deg: camera.pitch.to_degrees(),
                distance: camera.distance,
            }
        });
        if !moving {
            return;
        }
        if reset {
            camera.reset_view(control);
        }
        // each only when asked: a call by 0 still pulls the view into its band (a Ctrl-lifted zoom)
        if turn != 0.0 && select {
            // the whole band, as kRO's Ctrl+Shift drag: 45° is below the band without it
            let tilt = CameraControl {
                ctrl: true,
                ..control
            };
            camera.tilt_by(turn * TILT_DEG_PER_SEC * dt, tilt);
        } else if turn != 0.0 {
            camera.rotate_by(turn * TURN_DEG_PER_SEC * dt, control);
        }
        if zoom != 0.0 {
            // no Ctrl here: it would lift the zoom's limits
            camera.apply_wheel(zoom * ZOOM_NOTCHES_PER_SEC * dt, control);
        }
    }

    /// The on-screen controls' taps: Attack as X, a slot button as its hotbar slot, the set button as
    /// Select+R1. The stick walks in `gamepad_walk`, the camera buttons work in `gamepad_camera`
    fn touch_actions(&mut self) {
        // fx1 (rv1 K1): upright with a controller the deck follows the controller's set (LT, LT + LB held)
        let pad_upright = self.windows.hud.portrait && self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        self.windows.hud.input.touch_slots.set = if pad_upright { self.pad_active_set() } else { self.gamepad.set };
        // pH: the slot picker's icons
        let picker_art = self.windows.hud.slot_picker.take_wanted_textures();
        if !picker_art.is_empty() {
            self.preload_item_icons(picker_art);
        }
        if let Some(note) = self.windows.hud.slot_picker.take_note() {
            tracing::info!("slot picker: {note}");
        }
        if self.game.session.app_state != AppState::InGame {
            self.windows.hud.slot_picker.close();
            // out of the game no control is drawn, and none keeps a finger or a press
            self.windows.hud.hidden();
            return;
        }
        if self.windows.menu.is_open() {
            return;
        }
        // Talk shows the NPC it would talk to; none while a dialog or a shop is up
        let talk = (!self.windows.npc_dialog.dialog.is_open()
            && !self.windows.npc_shop.shop.is_open())
        .then(|| self.talkable_npc())
        .flatten()
        .map(|(_, name)| name.unwrap_or_default().to_string());
        if crate::script::trace() && talk.is_some() != self.windows.hud.input.touch_slots.talk.is_some() {
            let nearest = self.game.world.entities.player().and_then(|p| {
                let from = p.movement.cell_position();
                self.game
                    .world
                    .entities
                    .nearest_talkable_npc(from, u16::MAX)
                    .map(|npc| {
                        let (x, y) = npc.movement.cell_position();
                        x.abs_diff(from.0).max(y.abs_diff(from.1))
                    })
            });
            tracing::info!(
                "trace: Talk {} (nearest NPC {} cells, range {})",
                if talk.is_some() { "shown" } else { "hidden" },
                nearest.map_or("none".to_string(), |d| d.to_string()),
                talk_range()
            );
        }
        self.windows.hud.input.touch_slots.talk = talk;
        // iOS HUD: the rail opened or closed is kept in config.json for the next launch
        if self.windows.hud.rail.open != self.config.ios_hud_rail_open {
            self.config.ios_hud_rail_open = self.windows.hud.rail.open;
            self.save_config_soon();
            if crate::script::trace() {
                tracing::info!("trace: HUD rail {}", if self.config.ios_hud_rail_open { "opened" } else { "closed" });
            }
        }
        // d19: the map see-through (controller mode)
        if self.windows.hud.map_clear != self.config.ios_hud_map_clear {
            self.config.ios_hud_map_clear = self.windows.hud.map_clear;
            self.save_config_soon();
        }
        // and the map collapsed or shown (d13)
        if self.windows.hud.map_collapsed != self.config.ios_hud_map_collapsed {
            self.config.ios_hud_map_collapsed = self.windows.hud.map_collapsed;
            self.save_config_soon();
            if crate::script::trace() {
                tracing::info!(
                    "trace: HUD map {}",
                    if self.config.ios_hud_map_collapsed { "collapsed" } else { "shown" }
                );
            }
        }
        let touch = self.windows.hud.touch_input();
        // fx1 (rv1 B4, playtest): one action button: what it would do now is drawn on it
        let act = self.touch_act();
        // fx1: the Target button's pick ringed (an NPC or item has no frame to show it)
        self.windows.hud.input.touch_target = self.gamepad.crosshair.filter(|_| self.touch_near().iter().any(|n| Some(n.id) == self.gamepad.crosshair)).and_then(|_| self.touch_target_view());
        self.windows.hud.input.touch_slots.act = Some(act.map_or(Act::Attack, |(a, _)| a));
        if touch.stick != (0.0, 0.0) {
            self.gamepad.pickup_queue.clear();
        }
        if touch.attack {
            self.touch_act_on(act);
        }
        self.pickup_queue_step();
        if touch.cycle_target {
            self.attack_next_monster();
        }
        if touch.talk {
            self.talk_to_nearest_npc();
        }
        // fx1 (rv1 B2): the armed skill's ✕ cancels it
        if touch.cancel_armed && self.game.pending_casts.pending_skill_target.take().is_some() {
            tracing::info!("touch: armed skill cancelled");
        }
        if let Some(i) = touch.slot {
            let slot = self.windows.hud.input.touch_slots.slot(i);
            let content = self.game.character.hotkeys.get_slot(slot);
            let armed = self.game.pending_casts.pending_skill_target.map(|p| p.skill());
            match content {
                // fx1 (rv1 B2): a second tap on the armed skill's slot cancels it
                nostalre_game::hotkey::HotkeySlotContent::Skill { skill, .. } if armed == Some(skill) => {
                    self.game.pending_casts.pending_skill_target = None;
                    tracing::info!("touch: armed {skill:?} cancelled (its slot tapped again)");
                }
                _ => {
                    self.use_hotbar_slot(slot);
                    // fx1 (rv1 B1): a monster being fought: the skill goes at it, as upright and the controller do
                    self.gamepad.touch_cast = self.touch_fight_target().map(|id| (id, 3));
                }
            }
        }
        // pH: an empty slot held: the slot picker
        if let Some(i) = touch.slot_hold {
            let slot = self.windows.hud.input.touch_slots.slot(i);
            self.open_slot_picker(slot);
        }
        if touch.next_set {
            self.gamepad.set = (self.gamepad.set + 1) % PAD_SETS;
        }
    }

    /// fx1 (rv1 B1): the monster a touch-tapped target skill goes at without a second tap: the one being attacked,
    /// else the crosshair's pick, else the last one attacked; alive and in reach. None: the skill arms as before
    fn touch_fight_target(&self) -> Option<u32> {
        let player = self.game.world.entities.player()?;
        let from = player.movement.cell_position();
        [self.game.combat.attack_target_id, self.gamepad.crosshair, self.game.combat.last_attacked_enemy]
            .into_iter()
            .flatten()
            .find(|&id| {
                self.game.world.entities.get(id).is_some_and(|e| {
                    e.entity_type == EntityType::Monster
                        && !e.is_pet
                        && !e.server_npc
                        && e.is_alive()
                        && cell_distance(from, e.movement.cell_position()) <= REACH_CELLS
                })
            })
    }

    /// fx1 (rv1 B1): after the frame's events: a touch-tapped slot whose attack skill now waits for a target goes at
    /// the monster being fought (`touch_cast`); a support or ground skill, or no skill waiting, is left as it is
    pub(crate) fn touch_cast_resolve(&mut self) {
        let Some((id, frames)) = self.gamepad.touch_cast.take() else {
            return;
        };
        let Some(pending) = self.game.pending_casts.pending_skill_target else {
            if frames > 1 {
                self.gamepad.touch_cast = Some((id, frames - 1));
            }
            return;
        };
        let nostalre_game::cursor::PendingSkillTarget::Entity { skill, level } = pending else {
            return;
        };
        let support = self
            .game
            .resolve_cast_skill(skill)
            .is_some_and(|(kind, _)| nostalre_game::targeting::skill_target_class(kind) == nostalre_game::targeting::TargetClass::Supportive);
        if support || !self.game.world.entities.get(id).is_some_and(|e| e.is_alive()) {
            return;
        }
        self.game.pending_casts.pending_skill_target = None;
        self.game.pending_casts.pending_skill = None;
        self.game.pending_casts.pending_skill_level = None;
        if crate::script::trace() {
            tracing::info!("trace: touch cast {skill:?} {level} on {id} (the monster being fought)");
        }
        self.cast_skill_on_unit(skill, level, id);
    }

    /// pI: the portrait deck's stick and A as a controller's snapshot (nothing while the deck is not drawn)
    fn deck_snapshot(&self) -> super::pad::PadSnapshot {
        let d = self.windows.hud.deck_input();
        super::pad::PadSnapshot {
            connected: false,
            buttons: if d.a { super::pad::buttons::A } else { 0 },
            // y up on the snapshot
            left: [d.stick.0, -d.stick.1],
            ..Default::default()
        }
    }

    /// pI: the portrait deck's taps: a slot fires (as the controller's do: a targeted skill on the soft target), an
    /// empty one held opens the picker, the set's switch
    fn deck_actions(&mut self, event_loop: &ActiveEventLoop) {
        if !self.windows.hud.portrait || self.game.session.app_state != AppState::InGame || self.windows.menu.is_open() {
            return;
        }
        let d = self.windows.hud.deck_input();
        let base = nostalre_game::hotkey::PAD_SET_SLOTS * self.gamepad.set as usize;
        if let Some(i) = d.slot {
            if crate::script::trace() {
                tracing::info!("trace: deck slot {i} (hotbar {})", base + i);
            }
            self.fire_slot(base + i, event_loop, None);
        }
        if let Some(i) = d.slot_hold {
            tracing::info!("deck: empty slot {} held: the slot picker", base + i);
            self.open_slot_picker(base + i);
        }
        if d.next_set {
            self.gamepad.set = (self.gamepad.set + 1) % PAD_SETS;
        }
    }

    /// Right stick: the cursor, as if the mouse moved (the UI and the world both see it).
    fn gamepad_cursor(&mut self, event_loop: &ActiveEventLoop, window: WindowId, dt: f32) {
        let (x, y) = self.gamepad.stick(axis::Z, axis::RZ);
        // d18: the console scheme's cursor stays where it was left (and goes to its seed at once)
        let console = self.console_scheme();
        let seeded = std::mem::take(&mut self.gamepad.cursor_seeded);
        if x == 0.0 && y == 0.0 && !(console && seeded) {
            if !console {
                self.gamepad.cursor = None;
            }
            return;
        }
        let dpi = self.renderer.as_ref().map_or(1.0, |r| r.dpi_scale);
        let (w, h) = self
            .window
            .as_ref()
            .map(|w| w.inner_size())
            .map_or((1.0, 1.0), |s| {
                (s.width as f32 / dpi, s.height as f32 / dpi)
            });
        let (cx, cy) = self.gamepad.cursor.unwrap_or((
            self.input.mouse_position.0 as f32,
            self.input.mouse_position.1 as f32,
        ));
        // speed by the tilt squared: a light push stays fine enough for a small button, a full one crosses
        // the screen in about a second
        let gain = CURSOR_SPEED * (x * x + y * y).sqrt().min(1.0) * dt;
        let next = (
            (cx + x * gain).clamp(0.0, w - 1.0),
            (cy + y * gain).clamp(0.0, h - 1.0),
        );
        self.gamepad.cursor = Some(next);
        let position =
            winit::dpi::PhysicalPosition::new((next.0 * dpi) as f64, (next.1 * dpi) as f64);
        self.synthetic_input += 1;
        self.window_event(
            event_loop,
            window,
            WindowEvent::CursorMoved {
                device_id: pad(),
                position,
            },
        );
        self.synthetic_input -= 1;
    }

    fn gamepad_click(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: WindowId,
        button: MouseButton,
        state: ElementState,
    ) {
        let event = WindowEvent::MouseInput {
            device_id: pad(),
            state,
            button,
        };
        self.synthetic_input += 1;
        self.window_event(event_loop, window, event);
        self.synthetic_input -= 1;
    }

    /// Left stick: walk toward where it points, relative to the camera. A request goes out when the direction
    /// turns, else once per cell walked.
    fn gamepad_walk(&mut self, now: Instant) {
        // d29: photo mode: the character holds still
        if self.photo_active() {
            return;
        }
        // d25: the controller's stick through a radial dead zone (rescaled, a full push 1.0); the touch stick as before.
        // Each snaps to the grid's eight ways (controller ±20°, the touch stick ±15°)
        let (mut x, mut y) = if self.console_scheme() {
            radial(self.gamepad.axes[axis::X as usize], self.gamepad.axes[axis::Y as usize])
        } else {
            self.gamepad.stick(axis::X, axis::Y)
        };
        let free = self.config.stick_free_angle;
        let mut snap = if free { SNAP_PAD } else { SNAP_8WAY };
        if x == 0.0 && y == 0.0 {
            // d33: through the touch filter (radial dead zone with hysteresis, a dip's grace, the direction smoothed)
            (x, y) = self.gamepad.touch_filter.step(self.windows.hud.touch_input().stick, now);
            snap = if free { SNAP_TOUCH } else { SNAP_8WAY };
        }
        self.gamepad.snap_limits = snap;
        // d37: the stick takes over from a click, an attack's chase, a pickup's or a cast's walk at once (all modes)
        let pushed = (x, y) != (0.0, 0.0) && self.game.session.app_state == AppState::InGame;
        if pushed {
            self.stick_cancels_intents(!self.gamepad.stick_held);
        }
        self.gamepad.stick_held = pushed;
        // d36: the move lab draws and steers the walk itself (NOSTALRE_MOVE_PROTO=1)
        if self.game.session.app_state == AppState::InGame && self.lab_walk(now, (x, y)) {
            return;
        }
        if (x == 0.0 && y == 0.0) || self.game.session.app_state != AppState::InGame {
            // d15: the stick let go while it steered: stop at once (the cell being entered)
            if self.gamepad.steer.is_some() && self.move_smooth() {
                self.stick_released();
            }
            self.gamepad.walk = None;
            self.gamepad.steer = None;
            self.gamepad.snapped = None;
            return;
        }
        if self.move_smooth() {
            self.stick_steer(now, (x, y));
            return;
        }
        let Some(player) = self.game.world.entities.player() else {
            return;
        };
        let cell = player.movement.cell_position();
        let repeat = match player.speed {
            0 => WALK_REPEAT_FALLBACK,
            ms => Duration::from_millis(ms as u64),
        };
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw);
        let (tx, ty) = walk_target(cell, (x, y), yaw);
        let turn = octant(x, -y);
        let due = self
            .gamepad
            .walk
            .is_none_or(|(at, last)| last != turn || now.duration_since(at) >= repeat);
        if !due {
            return;
        }
        self.gamepad.walk = Some((now, turn));
        self.stop_attacking();
        self.walk_to(tx, ty);
    }

    /// d14 smooth movement: the stick held. The player walks the cells nearest the stick's true line (not the
    /// octant's), one step decided per cell: as the walk heads into a node, a request goes out for `STEER_REACH`
    /// cells along the step that keeps nearest the line from that node, unless the path already goes that way
    /// for two cells or more. rAthena changes a walk's target at the next cell (unit.cpp change_walk_target), so
    /// a request sent while heading into a node takes effect there, and the path never runs out between requests.
    fn stick_steer(&mut self, now: Instant, stick: (f32, f32)) {
        self.gamepad.release_stop = None;
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw);
        let dir = map_direction(stick, yaw);
        // d25: within SNAP of one of the grid's eight ways (with hysteresis), exactly that way: a stick a few degrees
        // off made the walk alternate straight and diagonal requests, and the server's paths between them sidestepped
        let (dir, way) = snap_dir(dir, self.gamepad.snapped, self.gamepad.snap_limits);
        if way != self.gamepad.snapped && crate::script::trace() {
            tracing::info!("trace: stick snap {:?} -> {:?}", self.gamepad.snapped, way);
        }
        self.gamepad.snapped = way;
        let Some(player) = self.game.world.entities.player() else {
            return;
        };
        let node = player.movement.next_node();
        let moving = player.movement.is_moving();
        let speed = match player.speed {
            0 => WALK_REPEAT_FALLBACK,
            ms => Duration::from_millis(ms as u64),
        };
        // the path's next steps from the node, as (dx, dy)
        let mut ahead = Vec::new();
        let mut at = (node.0 as i32, node.1 as i32);
        for n in player.movement.nodes_after_next().iter().take(2) {
            ahead.push((n.x as i32 - at.0, n.y as i32 - at.1));
            at = (n.x as i32, n.y as i32);
        }
        let reanchor = self.gamepad.steer.is_none_or(|s| {
            let dot = (s.dir.0 * dir.0 + s.dir.1 * dir.1).clamp(-1.0, 1.0);
            dot.acos().to_degrees() > STEER_REANCHOR_DEG
        });
        if reanchor {
            let sent = self.gamepad.steer.and_then(|s| s.sent);
            self.gamepad.steer = Some(Steer { origin: (node.0 as f32, node.1 as f32), dir, sent });
        }
        let Some(steer) = self.gamepad.steer else {
            return;
        };
        let Some(gat) = &self.game.session.gat else {
            return;
        };
        let walkable = |x: i32, y: i32| gat.is_walkable(x, y);
        let n = (node.0 as i32, node.1 as i32);
        // d30: between the grid's ways (not snapped): the stick's true line, one run at a time (line_run): the next
        // run goes out as the walk heads into the last one's end (rAthena takes it at that cell, so the walk never
        // stops), or at once when the line was drawn again or the walk stopped. d25's far point walked an L
        if self.gamepad.snapped.is_none() {
            let due = reanchor || !moving || steer.sent.is_none_or(|(_, to, _)| to == node);
            if !due {
                return;
            }
            // not twice from one node before the server can have answered
            if !reanchor && steer.sent.is_some_and(|(from, _, at)| from == node && now.duration_since(at) < speed) {
                return;
            }
            let Some(((ox, oy), len)) = line_run(n, steer.origin, steer.dir, &walkable) else {
                return;
            };
            let t = (n.0 + ox, n.1 + oy);
            let Some(path) = nostalre_game::path::try_move_to(gat, node.0, node.1, t.0, t.1) else {
                return;
            };
            let target = (path.dest_x, path.dest_y);
            // the same run again (the walk paused for the server's answer): not before it can have answered
            if !reanchor && steer.sent.is_some_and(|(_, to, at)| to == target && now.duration_since(at) < speed * 2) {
                return;
            }
            if let Some(s) = &mut self.gamepad.steer {
                s.sent = Some((node, target, now));
            }
            if crate::script::trace() {
                tracing::info!("trace: stick run {len} from {},{} to {},{}", n.0, n.1, target.0, target.1);
            }
            self.gamepad.walk = Some((now, octant(stick.0, -stick.1)));
            self.stop_attacking();
            self.walk_requested("steer-run", target);
            self.channel.send_packet(nostalre_network::build_request_move_packet(target.0, target.1, self.active_packetver));
            return;
        }
        let Some(step) = steer_step(n, steer.origin, steer.dir, &walkable) else {
            // nothing along the line can be stepped on: the old aim, at the old pace
            let due = self.gamepad.walk.is_none_or(|(at, _)| now.duration_since(at) >= speed);
            if due {
                self.gamepad.walk = Some((now, octant(stick.0, -stick.1)));
                let (tx, ty) = walk_target(player.movement.cell_position(), stick, yaw);
                self.stop_attacking();
                self.walk_to(tx, ty);
            }
            return;
        };
        let mut reach = 1;
        while reach < STEER_REACH && step_ok((n.0 + reach * step.0, n.1 + reach * step.1), step, &walkable) {
            reach += 1;
        }
        let target = ((n.0 + reach * step.0) as u16, (n.1 + reach * step.1) as u16);
        match steer.sent {
            // a request from this node already: not repeated before the server can have answered it, but
            // replaced when the step changed (the server takes the last one at the node)
            Some((from, to, at)) if from == node => {
                if to == target && now.duration_since(at) < speed * 2 {
                    return;
                }
            }
            // none: the path already goes this way for two cells or more
            _ => {
                if moving && ahead.len() >= 2 && ahead[0] == step && ahead[1] == step {
                    return;
                }
            }
        }
        if let Some(s) = &mut self.gamepad.steer {
            s.sent = Some((node, target, now));
        }
        self.gamepad.walk = Some((now, octant(stick.0, -stick.1)));
        self.stop_attacking();
        self.walk_requested("steer", target);
        self.channel.send_packet(nostalre_network::build_request_move_packet(
            target.0,
            target.1,
            self.active_packetver,
        ));
    }

    /// d37: the stick pushed (`fresh`: this frame, from rest) cancels what would walk the character elsewhere: on the
    /// push, an attack (and its chase), a pickup, a cast's walk, a queued click; while held, an attack or cast whose
    /// target is out of reach (an attack started in reach while walking still swings). Before this an attack target
    /// up in unreachable stands kept pulling the walk back (only a mouse click broke it)
    fn stick_cancels_intents(&mut self, fresh: bool) {
        let combat = &self.game.combat;
        let casts = &self.game.pending_casts;
        let walks = casts.pending_pickup_item_id.is_some()
            || casts.pending_ground_cast.is_some()
            || casts.pending_skill_unit_cast.is_some()
            || combat.queued_move.is_some();
        let cancel = if fresh {
            walks || combat.attack_target_id.is_some() || casts.pending_skill.is_some()
        } else {
            walks || combat.attack_target_id.is_some_and(|id| !self.target_in_reach(id))
        };
        if !cancel {
            return;
        }
        if crate::script::trace() || crate::move_trace::enabled() {
            tracing::info!(
                "target: stick cancels (attack {:?}, pickup {:?}, skill {:?}, queued {:?})",
                combat.attack_target_id,
                casts.pending_pickup_item_id,
                casts.pending_skill,
                combat.queued_move
            );
        }
        self.cancel_move_intents();
    }

    /// d37: within reach of `id` now: the attack's range, or the pending cast's
    fn target_in_reach(&self, id: u32) -> bool {
        let Some(at) = self.attack_target_cell(id) else { return false };
        let Some(me) = self.game.world.entities.player().map(|p| p.movement.cell_position()) else { return false };
        let range = match self.game.pending_casts.pending_skill {
            Some(skill) => self.game.resolve_cast_skill(skill).map_or(1, |(_, r)| r as i32),
            None => self.game.combat.attack_range as i32,
        };
        nostalre_game::path::in_attack_range(me.0 as i32, me.1 as i32, at.0 as i32, at.1 as i32, range)
    }

    /// d37: every intent that walks the character on its own ends: the attack (the server's repeat attack too), a
    /// pickup, a cast waiting to get in range, a click queued behind a swing
    pub(crate) fn cancel_move_intents(&mut self) {
        self.chill_stop("movement input");
        self.stop_attacking();
        self.game.combat.chase = None;
        self.game.combat.pickup_chase = None;
        self.game.combat.queued_move = None;
        self.game.combat.queued_move_state = None;
        let casts = &mut self.game.pending_casts;
        casts.pending_pickup_item_id = None;
        casts.pending_skill = None;
        casts.pending_skill_level = None;
        casts.pending_ground_cast = None;
        casts.pending_skill_unit_cast = None;
    }

    /// d15: the stick let go: the walk (here and on the server) ends at the cell it is entering, and the 3-cell
    /// look-ahead is dropped. rAthena takes the new target at that cell, so the server's unit stops there too.
    fn stick_released(&mut self) {
        let Some(player) = self.game.world.entities.player_mut() else {
            return;
        };
        let Some(end) = player.movement.stop_at_next() else {
            return;
        };
        self.gamepad.release_stop = Some((end, Instant::now()));
        self.walk_requested("release", end);
        self.channel.send_packet(nostalre_network::build_request_move_packet(
            end.0,
            end.1,
            self.active_packetver,
        ));
    }

    /// A walk request toward `(x, y)`, cut to where the path from the player can go.
    fn walk_to(&mut self, x: i32, y: i32) {
        let Some(gat) = &self.game.session.gat else {
            return;
        };
        let Some((sx, sy)) = self
            .game
            .world
            .entities
            .player()
            .map(|e| e.movement.cell_position())
        else {
            return;
        };
        if let Some(step) = nostalre_game::path::try_move_to(gat, sx, sy, x, y) {
            self.walk_requested("stick", (step.dest_x, step.dest_y));
            self.channel
                .send_packet(nostalre_network::build_request_move_packet(
                    step.dest_x,
                    step.dest_y,
                    self.active_packetver,
                ));
        }
    }

    fn attack_closest_monster(&mut self) {
        let Some(player) = self.game.world.entities.player() else {
            return;
        };
        let (px, py) = player.movement.cell_position();
        let closest = self
            .game
            .world
            .entities
            .iter()
            .filter(|e| e.entity_type == EntityType::Monster && !e.is_pet && !e.server_npc && e.is_alive())
            .map(|e| (e.id, cell_distance((px, py), e.movement.cell_position())))
            .filter(|&(_, d)| d <= REACH_CELLS)
            .min_by_key(|&(_, d)| d)
            .map(|(id, _)| id);
        if let Some(id) = closest {
            self.initiate_attack(id);
        }
    }

    /// The iOS HUD's crosshair: the next monster in reach, nearest first, after the one being attacked (or
    /// last attacked); the nearest when there is none, round to the nearest after the farthest
    fn attack_next_monster(&mut self) {
        // fx1 (rv1 B4/B8, playtest rule 5): the monsters in reach, nearest first; with none, the items and NPCs
        let pool = cycle_pool(&self.touch_near());
        let current = self.gamepad.crosshair.or(self.game.combat.attack_target_id).or(self.game.combat.last_attacked_enemy);
        let next = current
            .and_then(|id| pool.iter().position(|&(_, e)| e == id))
            .map_or(0, |i| (i + 1) % pool.len().max(1));
        if crate::script::trace() {
            tracing::info!("trace: crosshair: {} in reach, from {current:?} to {:?}", pool.len(), pool.get(next));
        }
        if let Some(&(_, id)) = pool.get(next) {
            // the server's repeat attack on the last one ends first, else it goes on and takes the target back
            if Some(id) != current {
                self.stop_attacking();
            }
            // fx1 (rv1 B8): the crosshair picks (the frame and ring show it); the action button or a skill acts on it.
            // It walked a caster into melee
            self.gamepad.crosshair = Some(id);
            if crate::script::trace() {
                tracing::info!("trace: crosshair picked {id} (no attack)");
            }
        }
    }

    /// fx1 (rv1 B8): the Target button's pick while it is a monster alive and in reach (the target frame's)
    pub(crate) fn touch_pick(&self) -> Option<u32> {
        let id = self.gamepad.crosshair?;
        self.touch_near().into_iter().find(|n| n.id == id && n.act == Act::Attack).map(|n| n.id)
    }

    /// fx1 (rv1 B4, playtest): what the action button can act on: monsters in reach, and NPCs and items within Talk's
    /// reach
    pub(crate) fn touch_near(&self) -> Vec<Near> {
        let Some(player) = self.game.world.entities.player() else {
            return Vec::new();
        };
        let from = player.movement.cell_position();
        let near = i32::from(talk_range());
        let mut out = Vec::new();
        for e in self.game.world.entities.iter() {
            let d = cell_distance(from, e.movement.cell_position());
            if e.entity_type == EntityType::Monster && !e.is_pet && !e.server_npc && e.is_alive() && d <= REACH_CELLS {
                out.push(Near { act: Act::Attack, id: e.id, dist: d });
            } else if e.entity_type == EntityType::Npc
                && !nostalre_game::sprite_path::is_undrawn_actor(e.job)
                && !(nostalre_resources::platform::handheld() && nostalre_game::sprite_path::is_hidden(e.effect_state))
                && d <= near
            {
                out.push(Near { act: Act::Talk, id: e.id, dist: d });
            }
        }
        for item in self.game.world.floor_items.values() {
            let d = cell_distance(from, (item.x as u16, item.y as u16));
            if d <= near {
                out.push(Near { act: Act::PickUp, id: item.id, dist: d });
            }
        }
        out
    }

    /// fx1 (rv1 B4, playtest): the action button's choice: the explicit target (the Target button's pick, the monster
    /// being attacked), else the rules of `context_action::decide`
    pub(crate) fn touch_act(&self) -> Option<(Act, u32)> {
        let near = self.touch_near();
        let find = |id: u32| near.iter().find(|n| n.id == id).map(|n| (n.act, n.id));
        let target = self.gamepad.crosshair.and_then(find).or_else(|| {
            self.game.combat.attack_target_id.and_then(find).filter(|(a, _)| *a == Act::Attack)
        });
        decide(target, &near)
    }

    /// fx1: the action button pressed: attack, talk, or pick up every item in reach (nearest first)
    fn touch_act_on(&mut self, act: Option<(Act, u32)>) {
        if crate::script::trace() {
            tracing::info!("trace: action button: {act:?}");
        }
        match act {
            Some((Act::Attack, id)) => self.initiate_attack(id),
            Some((Act::Talk, id)) => {
                self.stop_attacking();
                self.gamepad.crosshair = None;
                self.channel.send_packet(nostalre_network::sender::build_contact_npc_packet(id, self.active_packetver));
                self.talk_sent(id);
            }
            Some((Act::PickUp, first)) => self.touch_act_on_pickup(first),
            None => {}
        }
    }

    /// fx1 (playtest rule 4): pick up every item in reach (Talk's reach), `first` first, the rest nearest first
    pub(crate) fn touch_act_on_pickup(&mut self, first: u32) {
        let mut items: Vec<Near> = self.touch_near().into_iter().filter(|n| n.act == Act::PickUp).collect();
        items.sort_by_key(|n| (n.id != first, n.dist, n.id));
        let mut queue: Vec<u32> = items.into_iter().map(|n| n.id).collect();
        if !queue.contains(&first) {
            queue.insert(0, first);
        }
        self.gamepad.pickup_queue = queue;
        self.gamepad.crosshair = None;
        self.game.pending_casts.pending_pickup_item_id = None;
        tracing::info!("action: pick up {} items in reach", self.gamepad.pickup_queue.len());
        self.pickup_queue_step();
    }

    /// fx1 (rule 4): the next queued item once the last pickup is done
    pub(crate) fn pickup_queue_step(&mut self) {
        if self.gamepad.pickup_queue.is_empty() || self.game.pending_casts.pending_pickup_item_id.is_some() {
            return;
        }
        while let Some(id) = (!self.gamepad.pickup_queue.is_empty()).then(|| self.gamepad.pickup_queue.remove(0)) {
            if self.game.world.floor_items.contains_key(&id) {
                self.game.combat.attack_target_id = None;
                self.game.combat.pickup_chase = None;
                self.game.pending_casts.pending_pickup_item_id = Some(id);
                self.check_pending_pickup();
                return;
            }
        }
    }

    /// False when no item lies within reach
    fn pick_up_closest_item(&mut self) -> bool {
        let Some(player) = self.game.world.entities.player() else {
            return false;
        };
        let (px, py) = player.movement.cell_position();
        let closest = self
            .game
            .world
            .floor_items
            .values()
            .map(|item| {
                (
                    item.id,
                    cell_distance((px, py), (item.x as u16, item.y as u16)),
                )
            })
            .filter(|&(_, d)| d <= REACH_CELLS)
            .min_by_key(|&(_, d)| d)
            .map(|(id, _)| id);
        let Some(id) = closest else {
            return false;
        };
        self.game.combat.attack_target_id = None;
        self.game.combat.pickup_chase = None;
        self.game.pending_casts.pending_pickup_item_id = Some(id);
        self.check_pending_pickup();
        true
    }

    /// The NPC the player can talk to now (`nearest_talkable_npc`): its id and name
    pub(crate) fn talkable_npc(&self) -> Option<(u32, Option<&str>)> {
        let entities = &self.game.world.entities;
        let from = entities.player()?.movement.cell_position();
        entities
            .nearest_talkable_npc(from, talk_range())
            .map(|npc| (npc.id, npc.name.as_deref()))
    }

    /// Talks to the nearest NPC in reach, as a click on it does; false when none is
    pub(crate) fn talk_to_nearest_npc(&mut self) -> bool {
        let Some((id, _)) = self.talkable_npc() else {
            return false;
        };
        self.stop_attacking();
        self.channel
            .send_packet(nostalre_network::sender::build_contact_npc_packet(
                id,
                self.active_packetver,
            ));
        self.talk_sent(id);
        true
    }

    /// pH: the slot picker for hotbar slot `slot` (a long press on it, empty): its skills and usable items
    pub(crate) fn open_slot_picker(&mut self, slot: usize) {
        if self.windows.menu.is_open()
            || self.game.character.hotkeys.get_slot(slot) != nostalre_game::hotkey::HotkeySlotContent::Empty
        {
            return;
        }
        self.windows.hud.slot_picker.open(slot, &self.game.character);
    }

    fn use_hotbar_slot(&mut self, slot: usize) {
        let mut events = Vec::new();
        self.windows.hotkey_bar.execute_slot(
            slot,
            &self.game.character,
            self.game.data_table.skill_use_level.as_ref(),
            &mut events,
        );
        self.pending_events.extend(events);
    }
}

/// How near an NPC must be for Talk: rAthena's whole answer range (TALK_RANGE, 15 cells: area_size and one) on
/// desktop and Android; on iOS an NPC beside the player (5 cells), so the button is there when one is, not
/// whenever any NPC of a town is in sight
fn talk_range() -> u16 {
    if nostalre_resources::platform::handheld() { 5 } else { TALK_RANGE }
}

/// Chebyshev distance in cells, how RO measures range.
fn cell_distance(a: (u16, u16), b: (u16, u16)) -> i32 {
    (a.0 as i32 - b.0 as i32)
        .abs()
        .max((a.1 as i32 - b.1 as i32).abs())
}

/// The device the pad's mouse events claim to come from.
fn pad() -> DeviceId {
    DeviceId::dummy()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_sets_of_twelve_cover_the_four_rows() {
        assert_eq!(hotbar_slot(Group::L1, Button::Y, 0), Some(0));
        assert_eq!(hotbar_slot(Group::L1R1, Button::Y, 0), Some(4));
        assert_eq!(hotbar_slot(Group::R1, Button::A, 0), Some(11));
        assert_eq!(hotbar_slot(Group::L1, Button::X, 1), Some(13));
        assert_eq!(hotbar_slot(Group::R1, Button::A, 2), Some(35));
        assert_eq!(hotbar_slot(Group::L1, Button::Start, 0), None);
    }

    #[test]
    fn triggers_are_no_hotbar_group() {
        let mut pad = Gamepad::default();
        pad.press(Button::L2);
        pad.fresh.clear();
        assert_eq!(pad.group(), None);
    }

    #[test]
    fn a_trigger_turns_by_how_far_it_is_pressed() {
        let mut pad = Gamepad::default();
        assert_eq!(pad.trigger_turn(), 0.0);
        pad.axis(axis::RTRIGGER, 0.5);
        assert!((pad.trigger_turn() - 0.25).abs() < 1e-6);
        pad.axis(axis::LTRIGGER, 1.0);
        assert!((pad.trigger_turn() + 0.75).abs() < 1e-6);
        // a trigger that only sends a button is all the way in
        let mut digital = Gamepad::default();
        digital.press(Button::L2);
        assert_eq!(digital.trigger_turn(), -1.0);
    }

    #[test]
    fn a_shoulder_pressed_with_the_face_button_is_no_modifier() {
        let mut pad = Gamepad::default();
        pad.press(Button::L1);
        assert_eq!(pad.group(), None);
        pad.fresh.clear();
        assert_eq!(pad.group(), Some(Group::L1));
        pad.press(Button::R1);
        pad.fresh.clear();
        assert_eq!(pad.group(), Some(Group::L1R1));
    }

    #[test]
    fn an_arrow_released_after_select_still_releases() {
        let mut pad = Gamepad::default();
        assert_eq!(pad.arrow(KeyCode::ArrowUp, ElementState::Pressed), None);
        pad.press(Button::Select);
        let up = pad.arrow(KeyCode::ArrowUp, ElementState::Pressed);
        assert_eq!(up, Some(Button::Up));
        pad.press(Button::Up);
        pad.release(Button::Select);
        assert_eq!(pad.arrow(KeyCode::ArrowUp, ElementState::Released), Some(Button::Up));
        pad.release(Button::Up);
        assert_eq!(pad.arrow(KeyCode::ArrowUp, ElementState::Released), None);
    }

    #[test]
    fn select_let_go_within_the_frame_still_counts() {
        let mut pad = Gamepad::default();
        assert!(!pad.select_down());
        pad.press(Button::Select);
        pad.press(Button::Down);
        pad.release(Button::Select);
        pad.release(Button::Down);
        assert!(pad.select_down());
    }

    #[test]
    fn the_hat_is_the_dpad() {
        let mut pad = Gamepad::default();
        pad.axis(axis::HAT_X, -1.0);
        assert_eq!(pad.fresh, [Button::Left]);
        pad.axis(axis::HAT_X, 0.0);
        assert_eq!(pad.released, [Button::Left]);
    }

    #[test]
    fn analog_triggers_are_l2_r2() {
        let mut pad = Gamepad::default();
        pad.axis(axis::GAS, 0.9);
        assert!(pad.held.contains(&Button::R2));
        pad.axis(axis::GAS, 0.1);
        assert!(!pad.held.contains(&Button::R2));
    }

    #[test]
    fn the_smooth_stick_walks_the_cells_nearest_its_line() {
        // 20° off +x on open ground: a diagonal about every 2.75 cells, never more than half a cell off the line
        let open = |_: i32, _: i32| true;
        let dir = (20f32.to_radians().cos(), 20f32.to_radians().sin());
        let mut at = (0, 0);
        let mut diagonals = 0;
        for _ in 0..40 {
            let s = steer_step(at, (0.0, 0.0), dir, &open).unwrap();
            diagonals += i32::from(s.0 != 0 && s.1 != 0);
            at = (at.0 + s.0, at.1 + s.1);
            let off = (at.0 as f32 * dir.1 - at.1 as f32 * dir.0).abs();
            assert!(off <= 0.5, "{at:?} {off}");
        }
        let angle = (at.1 as f32).atan2(at.0 as f32).to_degrees();
        assert!((angle - 20.0).abs() < 1.5, "walked {angle}°");
        assert!((13..=16).contains(&diagonals), "{diagonals}");
    }

    #[test]
    fn the_smooth_stick_never_cuts_a_wall_corner() {
        // straight +x with the next cell a wall: no step along the line (a diagonal past it would cut its
        // corner, which rAthena's paths do not), so the stick falls back to a path search
        let wall = |x: i32, y: i32| !(x == 1 && y == 0);
        assert_eq!(steer_step((0, 0), (0.0, 0.0), (1.0, 0.0), &wall), None);
        // a wall two cells ahead does not change the first step
        let dir = (20f32.to_radians().cos(), 20f32.to_radians().sin());
        let wall_ahead = |x: i32, y: i32| !(x == 2 && y == 0);
        assert_eq!(steer_step((0, 0), (0.0, 0.0), dir, &wall_ahead), Some((1, 0)));
        // a diagonal needs both cells beside it (rAthena's paths)
        let corner = |x: i32, y: i32| !(x == 1 && y == 0);
        assert!(!step_ok((0, 0), (1, 1), &corner));
        let boxed = |x: i32, _: i32| x <= 0;
        assert_eq!(steer_step((0, 0), (0.0, 0.0), (1.0, 0.0), &boxed), None);
    }

    #[test]
    fn walk_aims_up_the_screen_at_full_tilt() {
        assert_eq!(walk_target((100, 100), (0.0, -1.0), 0.0), (100, 103));
        assert_eq!(walk_target((100, 100), (1.0, 0.0), 0.0), (103, 100));
        assert_eq!(walk_target((100, 100), (0.0, -0.5), 0.0), (100, 102));
    }

    #[test]
    fn a_stick_near_a_grid_way_walks_it_exactly() {
        let at = |deg: f32| (deg.to_radians().cos(), deg.to_radians().sin());
        // d30: 5° off straight: snapped; 15° (a playtester's "down and slightly right"): the true angle
        let (d, o) = snap_dir(at(-90.0 + 5.0), None, SNAP_PAD);
        assert_eq!(o, Some(6));
        assert!(d.0.abs() < 1e-5 && (d.1 + 1.0).abs() < 1e-5);
        assert_eq!(snap_dir(at(-90.0 + 15.0), None, SNAP_PAD).1, None);
        assert_eq!(snap_dir(at(-90.0 + 22.5), None, SNAP_PAD).1, None);
        // hysteresis: 9° stays snapped once snapped, is not entered fresh
        assert_eq!(snap_dir(at(-90.0 + 9.0), Some(6), SNAP_PAD).1, Some(6));
        assert_eq!(snap_dir(at(-90.0 + 9.0), None, SNAP_PAD).1, None);
        // the diagonal
        assert_eq!(snap_dir(at(-45.0 + 6.0), None, SNAP_PAD).1, Some(7));
        // the touch stick's a little wider snap
        assert_eq!(snap_dir(at(7.5), None, SNAP_TOUCH).1, Some(0));
        assert_eq!(snap_dir(at(10.0), None, SNAP_TOUCH).1, None);
    }

    /// d32: 8-way: every angle has a way; the way holds until 10° past its sector's edge
    #[test]
    fn eight_way_sectors_hold_with_hysteresis() {
        let at = |deg: f32| (deg.to_radians().cos(), deg.to_radians().sin());
        // map angles here: 0 = east, 90 = north (y up); way o = o * 45°
        for deg in [0.0f32, 5.0, 15.0, 22.0, -22.0, 40.0, 67.0, 100.0, 200.0, 359.0] {
            assert!(snap_dir(at(deg), None, SNAP_8WAY).1.is_some(), "{deg}° has a way");
        }
        assert_eq!(snap_dir(at(20.0), None, SNAP_8WAY).1, Some(0));
        assert_eq!(snap_dir(at(25.0), None, SNAP_8WAY).1, Some(1));
        // held east, the stick drifts to 30°: still east; past 32.5°: north-east
        assert_eq!(snap_dir(at(30.0), Some(0), SNAP_8WAY).1, Some(0));
        assert_eq!(snap_dir(at(34.0), Some(0), SNAP_8WAY).1, Some(1));
        // back from north-east to 15°: still north-east (12.5° hysteresis band... 30° from it), at 12°: east
        assert_eq!(snap_dir(at(15.0), Some(1), SNAP_8WAY).1, Some(1));
        assert_eq!(snap_dir(at(12.0), Some(1), SNAP_8WAY).1, Some(0));
        // the snapped direction is the way exactly
        let (d, _) = snap_dir(at(17.0), None, SNAP_8WAY);
        assert!((d.0 - 1.0).abs() < 1e-5 && d.1.abs() < 1e-5);
    }

    /// d30: walking a line off the grid's ways run by run: each run holds one minor step, and rAthena's
    /// diagonal-first path to the run's end strays under a cell from the true line
    #[test]
    fn a_line_between_the_ways_is_walked_in_runs_that_stay_on_it() {
        let open = |_: i32, _: i32| true;
        for deg in [-70.0f32, -60.0, -30.0, -20.0, -10.0, 15.0, 33.0] {
            let dir = (deg.to_radians().cos(), deg.to_radians().sin());
            let origin = (100.0, 100.0);
            let mut n = (100, 100);
            let mut cells = vec![n];
            for _ in 0..12 {
                let ((dx, dy), len) = line_run(n, origin, dir, &open).expect("a run");
                assert!((1..=RUN_MAX).contains(&len), "{deg}: run of {len}");
                // the server's walk to it: diagonals first, then straight (path.cpp's A* with Manhattan cost)
                let (mut x, mut y) = n;
                let (tx, ty) = (n.0 + dx, n.1 + dy);
                while (x, y) != (tx, ty) {
                    x += (tx - x).signum();
                    y += (ty - y).signum();
                    cells.push((x, y));
                }
                n = (tx, ty);
            }
            let worst = cells
                .iter()
                .map(|&(x, y)| ((x as f32 - origin.0) * dir.1 - (y as f32 - origin.1) * dir.0).abs())
                .fold(0.0f32, f32::max);
            assert!(worst < 1.25, "{deg}°: strays {worst:.2} cells from the line");
            // and it goes the stick's way, within a few degrees over the whole walk
            let (ex, ey) = ((n.0 - 100) as f32, (n.1 - 100) as f32);
            let heading = ey.atan2(ex).to_degrees();
            assert!((heading - deg).abs() < 4.0, "{deg}°: walked {heading:.1}°");
        }
    }

    #[test]
    fn the_radial_dead_zone_rescales() {
        assert_eq!(radial(0.1, 0.05), (0.0, 0.0));
        let (x, y) = radial(0.95, 0.0);
        assert!((x - 1.0).abs() < 1e-5 && y == 0.0);
        let (x, _) = radial(0.535, 0.0);
        assert!((x - 0.5).abs() < 0.01);
    }

    /// d33: a thumb's dip into the dead zone keeps the walk; wobble is smoothed; a lifted finger stops at once
    #[test]
    fn the_touch_filter_rides_out_dips_and_wobble() {
        let mut f = TouchFilter::default();
        let t0 = Instant::now();
        let at = |deg: f32, r: f32| (deg.to_radians().cos() * r, -deg.to_radians().sin() * r);
        // not engaged under 0.22
        assert_eq!(f.step(at(0.0, 0.18), t0), (0.0, 0.0));
        let v = f.step(at(0.0, 0.8), t0);
        assert!(v.0 > 0.7);
        // a 50 ms dip: still walking right
        let v = f.step(at(0.0, 0.05), t0 + Duration::from_millis(16));
        assert!(v.0 > 0.7, "{v:?}");
        let v = f.step(at(0.0, 0.05), t0 + Duration::from_millis(66));
        assert!(v.0 > 0.7);
        // held near the centre past the grace: stops
        let _ = f.step(at(0.0, 0.05), t0 + Duration::from_millis(400));
        assert_eq!(f.step(at(0.0, 0.05), t0 + Duration::from_millis(420)), (0.0, 0.0));
        // a 10° jump in one frame moves the direction only 2.5°
        let mut f = TouchFilter::default();
        f.step(at(0.0, 0.8), t0);
        let v = f.step(at(10.0, 0.8), t0);
        let a = (-v.1).atan2(v.0).to_degrees();
        assert!(a > 1.0 && a < 4.0, "{a}");
        // lifted: at rest at once
        assert_eq!(f.step((0.0, 0.0), t0), (0.0, 0.0));
        assert!(f.dir.is_none());
    }

    #[test]
    fn deadzone_is_rest() {
        assert_eq!(dead(0.05), 0.0);
        assert_eq!(dead(-0.3), -0.3);
    }
}
