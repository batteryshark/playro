//! Scripted runs on the desktop: with `NOSTALRE_SCRIPT=<file>` the client performs the file's steps on its own once
//! in game, so a change can be watched without a hand on the controls (Ragnarok Solo's
//! `scripts/run-nostalre-script.sh` writes the files and takes the screenshots `shot` asks for).
//!
//! One step per line; `#` starts a comment:
//!
//! ```text
//! wait SECONDS        pause
//! chat TEXT           send TEXT as chat; GM commands start with @
//! wait_map NAME       until the player stands on map NAME (gives up after 30 s)
//! walk DX DY          walk to the cell DX, DY away from the player's
//! zoom NOTCHES        camera zoom in mouse-wheel notches
//! turn DEGREES        camera rotation
//! equip ITEM_ID       wear the first such item in the inventory where it goes
//! attack              attack the nearest monster, repeatedly, as a click on it does
//! attack_job JOB      the same on the nearest monster of class JOB (d51: the boss among his summons)
//! talk                talk to the nearest NPC in reach, as a click on it does
//! hotkey ACTION       the window a hotkey opens, by its action name (`ToggleStatus`, `ToggleBasicInfo`...), as
//!                     the classic layout opens it whatever the HUD
//! menu ACTION         the hotkey as the player presses it: with the frameless HUD, the menu's screen for it
//! skill ID LEVEL      use skill ID at LEVEL, as its hotbar slot does (on the player, or by targeting)
//! skill-at ID LEVEL   use skill ID at LEVEL as its hotbar slot does, then click as its kind asks: the nearest
//!                     monster (an attack), the player (a support skill), the monster's cell or the player's (ground)
//! click ID DX DY      a left click DX, DY (UI pixels) from the top-left corner of the window with widget id ID,
//!                     where it was drawn last (fixed popups too)
//! type TEXT           TEXT typed into the focused text field
//! dclick ID DX DY     the same as a double-click
//! drag ID DX DY ID2 DX2 DY2
//!                     press at the first point, move to the second, let go there (an item into a slot)
//! shot NAME           log "script shot NAME" for the wrapper's screenshot, then wait a second for it
//! snap NAME           the same screenshot without the wait, for a shot timed to a skill's effects
//! escape              press Escape once, as the keyboard does (closes the window on top: a skill's menu)
//! key NAME            press a key the menu reads: enter, up, down, left, right, delete, pageup, pagedown, or a
//!                     letter (key s)
//! wait_monster JOB [SECS]  tf: until a live monster of class JOB is in sight and, with the controller scheme,
//!                     the pad's soft target (what A attacks), SECS at most (default 30): a pad fight that starts
//!                     when its monster is there, not after a fixed wait
//! wait_status EFST [SECS]  tf: until the player has status EFST (an icon: 135 Tornado Stance), SECS at most
//!                     (default 30): a stance or buff switched on before the fight goes on
//! wait_hit SECONDS    until the player's last skill shows its result (a damage, no-damage or ground skill packet
//!                     from the server), SECONDS at most: shots timed to a skill's release
//! charselect          back to character select, as the system menu's button
//! quit                close the client
//! touch X Y           SYNTHETIC touch: a finger down at X, Y (UI pixels) and up three frames later, as winit's
//!                     Touch events, through the touch-to-mouse translation (input/touch.rs)
//! swipe X1 Y1 X2 Y2   SYNTHETIC touch: a finger down at X1, Y1, moved over thirty frames (half a second) to X2, Y2, lifted there
//! ime_dismiss         SYNTHETIC: the Ime::Disabled winit sends when iOS hides the on-screen keyboard (its Done)
//! touch_cell DX DY    SYNTHETIC touch on the ground cell DX, DY away from the player (where the camera shows it)
//! touch_monster       SYNTHETIC touch on the nearest monster (just above its feet)
//! hold DX DY DX2 DY2  SYNTHETIC finger held still on cell DX, DY (past the long press), then moved to DX2, DY2,
//!                     lifted there
//! pinch X Y FROM TO   SYNTHETIC two fingers on the world about X, Y, FROM apart (UI pixels, side by side), moved
//!                     over thirty frames to TO apart, lifted: zoom in (TO > FROM) or out
//! hold_target ID      SYNTHETIC finger held still on target ID's centre for 45 frames (past the 0.4 s long press)
//! dump_targets        log every tap target the last frame drew: widget id, rect on screen, size in points
//!                     (NOSTALRE_TRACE=1)
//! mock_trade NAME    mB, test only: the trade window opens with NAME (no one on the server: what is added
//!                     goes nowhere) offering an Apple x5, a Knife and 1,200 z; `mock_trade lock` NAME locks, `lockme` you,
//!                     `mock_trade mine ITEM_ID` puts the bag's ITEM_ID on your side, `mock_trade end` closes it
//! orient portrait|landscape  pI: the interface turned (the scene's geometry request), as the device turning would
//! frame_load MS       perf54, test only: each frame busied MS ms from now on (0 off), as a heavy moment would
//! stick DEG SECS [TILT]  SYNTHETIC finger on the HUD's move stick (7010; the portrait deck's 7901), pushed toward DEG (0 = screen right,
//!                     90 = up) at TILT (0-1, default 1) and held SECS seconds (a point a frame at 60 fps), lifted
//! stick_noisy DEG SECS [WOBBLE]  a real thumb on the stick: DEG ±WOBBLE (5) wobbling, the radius wandering, short
//!                     dips into the dead zone (d33)
//! stick_circle SECS [TURNS] [DEG]  the same finger going round the stick (counter-clockwise) TURNS times (default 1)
//!                     in SECS, starting at DEG (default 0)
//! pad VERB ...       SYNTHETIC controller (d18), through the same snapshot path as GCController's:
//!                     `pad connect [xbox|ps]`, `pad disconnect`, `pad button NAME [MS]` (pressed, let go after MS,
//!                     default 120), `pad hold NAME`, `pad release NAME`, `pad stick left|right X Y [MS]` (y up;
//!                     without MS it stays), `pad trigger lt|rt VALUE [MS]`; names a b x y lb rb lt rt l3 r3 start
//!                     view up down left right; `pad cursor_to ID [FX FY]` puts the free cursor on target ID (fractions
//!                     of its size, the centre by default)
//! tap_target ID in|out  SYNTHETIC touch just inside the bottom-right corner of target ID's hit rect, or just
//!                     outside it (NOSTALRE_TRACE logs "clicked widget ID" when it counts)
//!
//! NOSTALRE_TRACE=1 logs, as "trace:", the player's own walks the map server confirms, attack packets the player
//! sends or takes, and NPC dialog text: what a scripted run checks without asking the server in chat.
//! ```
//!
//! Every step is logged as "script: <step>" and the end as "script done". The steps start once in game, or at the
//! first frame with `NOSTALRE_SCRIPT_EARLY=1` (clicks and typing in the windows before it).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use winit::event_loop::ActiveEventLoop;
use winit::keyboard::KeyCode;

use models::enums::skill_enums::SkillEnum;
use nostalre_game::cursor::PendingSkillTarget;
use nostalre_game::entity::EntityCategory;
use nostalre_game::targeting::{TargetClass, skill_target_class};
use nostalre_ui::state::StateCache;

use crate::App;

const MAP_TIMEOUT: Duration = Duration::from_secs(30);
/// tf: `wait_monster` / `wait_status` without SECS
const WAIT_FOR_TIMEOUT: Duration = Duration::from_secs(30);

/// tf: what `wait_monster` / `wait_status` wait for
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cond {
    /// A live monster of this class in sight (and the pad's soft target with the controller scheme)
    Monster(u16),
    /// The player has this status (EFST)
    Status(i16),
}
const SHOT_SETTLE: Duration = Duration::from_secs(1);
/// ti: with `NOSTALRE_SHOT_ACK=<dir>` (ios/scripts/sim/run.sh sets it) a `shot` holds until the runner has taken the
/// screenshot and written `<dir>/<name>`, at most this long: under load the runner saw the log line 1-3 s late and the
/// screenshot showed the steps after the shot
const SHOT_ACK_TIMEOUT: Duration = Duration::from_secs(10);

/// perf54: the script's `frame_load MS` (test only; NOSTALRE_TEST_FRAME_LOAD_MS sets it at launch)
pub(crate) static FRAME_LOAD_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Wait(Duration),
    Chat(String),
    /// sr: `rule KEY VALUE`: a rule change whispered to server_rules.txt (as the Server Rules page will)
    Rule(String, i32),
    /// sr: `caps`: the capability handshake's state into the log
    Caps,
    /// sr: `whisper TARGET TEXT`: a whisper as the client's own quiet ones (no chat line), e.g. to a test NPC
    Whisper(String, String),
    WaitMap(String),
    Walk(i32, i32),
    Zoom(f32),
    Turn(f32),
    Shot(String),
    Equip(u32),
    Attack,
    /// d51: the nearest monster of this class
    AttackJob(u16),
    Talk,
    /// The action's window, as the classic layout opens it
    Hotkey(nostalre_game::keybinding::HotkeyAction),
    /// The action's key as the player presses it: the frameless HUD's menu screen for it
    Menu(nostalre_game::keybinding::HotkeyAction),
    Skill(SkillEnum, i16),
    SkillAt(SkillEnum, i16),
    /// The point, and whether it is a double-click
    Click(WindowPoint, bool),
    Drag(WindowPoint, WindowPoint),
    Type(String),
    /// A `shot` without the settle, the steps after it going on at once
    Snap(String),
    Escape,
    /// A key the menu reads (`key enter`, `key down`, `key pagedown`...)
    Key(ScriptKey),
    WaitHit(Duration),
    /// d43: `wait_combo SECS`: until a combo window opens (a Taekwon kick's, a Monk combo's), or SECS
    WaitCombo(Duration),
    /// tf: `wait_monster JOB [SECS]` / `wait_status EFST [SECS]`: until the condition holds, or SECS
    WaitFor(Cond, Duration),
    CharSelect,
    Quit,
    /// Synthetic window events: a touch, a swipe, the keyboard hidden (iOS input tests)
    Touch(f32, f32),
    Swipe(f32, f32, f32, f32),
    ImeDismiss,
    TouchCell(i32, i32),
    TouchMonster,
    /// tt: a synthetic touch at the middle of the drawn body of the nearest unit with this job, whatever it is
    /// (`touch_job 20543`: Torus, an NPC drawn with a monster's sprite)
    TouchJob(u16),
    Hold(i32, i32, i32, i32),
    DumpTargets,
    /// mB, test only: a trade window with no one to trade with (`mock_trade NAME`, `mock_trade lock`,
    /// `mock_trade mine ITEM_ID`, `mock_trade end`)
    MockTrade(String),
    TapTarget(u32, bool),
    Pinch(f32, f32, f32, f32),
    HoldTarget(u32),
    /// ig: one tap on a target's middle
    TapMid(u32),
    /// ig: two quick taps on a target's middle (a double tap)
    DoubleTapTarget(u32),
    /// ig: a finger from one target's middle to another's, moving at once (a drag, not a long press)
    DragTarget(u32, u32),
    /// ul: a finger on target ID's centre moved DY (UI pixels, up negative) and lifted: a text pane scrolled
    SwipeTarget(u32, f32),
    /// tw: hold a target, slide DEG (0 up, clockwise) by DIST units, lift
    HoldSlide(u32, f32, f32),
    /// tw: a sideways swipe across a target by DX units
    HSwipeTarget(u32, f32),
    /// The move stick held: degrees, seconds, tilt
    Stick(f32, f32, f32),
    /// The move stick turned round: seconds, turns, starting degrees
    StickCircle(f32, f32, f32),
    /// d33: a real thumb: DEG wobbling ±WOBBLE° (two sines, irregular), the radius wandering 0.55-0.95, and every
    /// ~1.2 s a three-frame dip into the dead zone; SECS long
    StickNoisy(f32, f32, f32),
    /// d18: the virtual controller
    Pad(crate::input::pad::PadStep),
    /// d22: a tap on TV mode's phone overlay (UIKit's, which synthetic touches never reach)
    TvTap,
    /// pI: the interface turned upright (true) or to landscape, as the device turning would
    Orient(bool),
    /// perf54: test only: each frame busied MS ms from now on (0: off), as a slow GPU's frames or a heavy moment
    FrameLoad(u64),
}

/// A point DX, DY (UI pixels) from a window's top-left corner
#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowPoint {
    window: u32,
    dx: f32,
    dy: f32,
}

impl WindowPoint {
    fn parse<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        Some(Self {
            window: words.next()?.parse().ok()?,
            dx: words.next()?.parse().ok()?,
            dy: words.next()?.parse().ok()?,
        })
    }
}

/// Where a window-relative point is on screen, the window as drawn last
fn on_screen(ui: &StateCache, point: WindowPoint) -> Option<(f32, f32)> {
    let origin = ui.drawn_window_origin(nostalre_ui::frame::WidgetId(point.window));
    if origin.is_none() {
        tracing::warn!("script: no window {} on screen", point.window);
    }
    origin.map(|[x, y]| (x + point.dx, y + point.dy))
}

/// A drag's two screen points and its stage
struct Drag {
    from: (f32, f32),
    to: (f32, f32),
    frame: u8,
}

impl Step {
    /// Talks to the map server or acts in the world: held while not in game (after `charselect`)
    fn needs_game(&self) -> bool {
        matches!(
            self,
            Step::Chat(_)
                | Step::Rule(..)
                | Step::Whisper(..)
                | Step::Walk(..)
                | Step::Equip(_)
                | Step::Attack
                | Step::AttackJob(_)
                | Step::Talk
                | Step::Hotkey(_)
                | Step::Skill(..)
                | Step::SkillAt(..)
                | Step::TouchCell(..)
                | Step::TouchMonster
                | Step::TouchJob(_)
                | Step::Hold(..)
        )
    }
}

/// An evidence switch set to 1 in the environment (NOSTALRE_NO_MAGNIFY, NOSTALRE_NO_TOUCH_SIZING: the sizes the d5
/// build had, measured on the same code)
pub(crate) fn flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v == "1")
}

/// NOSTALRE_TRACE=1: the "trace:" lines (see the module's notes)
pub(crate) fn trace() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var("NOSTALRE_TRACE").is_ok_and(|v| v == "1"))
}

/// A comment starts a line, or is a `#` standing alone; one before a word is a GM char command (`#option <name>`).
fn strip_comment(line: &str) -> &str {
    let line = line.trim();
    if line.starts_with('#') {
        return "";
    }
    let at = line
        .match_indices('#')
        .find(|(i, _)| {
            line[..*i].ends_with(char::is_whitespace)
                && line[i + 1..].chars().next().is_none_or(char::is_whitespace)
        })
        .map_or(line.len(), |(i, _)| i);
    line[..at].trim_end()
}

fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = strip_comment(line);
        if line.is_empty() {
            continue;
        }
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let number = |what: &str| -> Result<f32, String> {
            rest.parse()
                .map_err(|_| format!("line {}: {word} needs {what}", n + 1))
        };
        let step = match word {
            "wait" => Step::Wait(
                Duration::try_from_secs_f32(number("seconds")?)
                    .map_err(|_| format!("line {}: wait needs seconds, 0 or more", n + 1))?,
            ),
            "chat" => Step::Chat(rest.to_string()),
            "rule" => {
                let (k, v) = rest.split_once(' ').ok_or_else(|| format!("line {}: rule KEY VALUE", n + 1))?;
                Step::Rule(k.to_string(), v.trim().parse().map_err(|_| format!("line {}: rule KEY VALUE", n + 1))?)
            }
            "caps" => Step::Caps,
            "whisper" => {
                let (t, m) = rest.split_once(' ').ok_or_else(|| format!("line {}: whisper TARGET TEXT", n + 1))?;
                Step::Whisper(t.to_string(), m.to_string())
            }
            "wait_map" => Step::WaitMap(rest.to_string()),
            "walk" => {
                let mut cells = rest.split_whitespace().map(str::parse::<i32>);
                match (cells.next(), cells.next()) {
                    (Some(Ok(dx)), Some(Ok(dy))) => Step::Walk(dx, dy),
                    _ => return Err(format!("line {}: walk needs DX DY", n + 1)),
                }
            }
            "zoom" => Step::Zoom(number("notches")?),
            "turn" => Step::Turn(number("degrees")?),
            "shot" => Step::Shot(rest.to_string()),
            "snap" => Step::Snap(rest.to_string()),
            "escape" => Step::Escape,
            "touch" | "swipe" => {
                let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match (word, v.as_slice()) {
                    ("touch", [x, y]) => Step::Touch(*x, *y),
                    ("swipe", [x1, y1, x2, y2]) => Step::Swipe(*x1, *y1, *x2, *y2),
                    _ => return Err(format!("line {}: {word} needs its points", n + 1)),
                }
            }
            "ime_dismiss" => Step::ImeDismiss,
            "tv_tap" => Step::TvTap,
            "frame_load" => Step::FrameLoad(rest.trim().parse().map_err(|_| format!("line {}: frame_load MS", n + 1))?),
            "orient" => match rest {
                "portrait" => Step::Orient(true),
                "landscape" => Step::Orient(false),
                _ => return Err(format!("line {}: orient portrait|landscape", n + 1)),
            },
            "pad" => Step::Pad(
                crate::input::pad::PadStep::parse(rest)
                    .ok_or_else(|| format!("line {}: pad {rest}: unknown", n + 1))?,
            ),
            "touch_monster" => Step::TouchMonster,
            "touch_job" => Step::TouchJob(
                rest.trim()
                    .parse()
                    .map_err(|_| format!("line {}: touch_job needs JOB", n + 1))?,
            ),
            "dump_targets" => Step::DumpTargets,
            "mock_trade" => Step::MockTrade(rest.to_string()),
            "hold_target" => Step::HoldTarget(
                rest.trim()
                    .parse()
                    .map_err(|_| format!("line {}: hold_target needs ID", n + 1))?,
            ),
            "tap_mid" => Step::TapMid(
                rest.trim()
                    .parse()
                    .map_err(|_| format!("line {}: tap_mid needs ID", n + 1))?,
            ),
            "dtap_target" => Step::DoubleTapTarget(
                rest.trim()
                    .parse()
                    .map_err(|_| format!("line {}: dtap_target needs ID", n + 1))?,
            ),
            "drag_target" => {
                let v: Vec<u32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match v.as_slice() {
                    [from, to] => Step::DragTarget(*from, *to),
                    _ => return Err(format!("line {}: drag_target needs ID ID2", n + 1)),
                }
            }
            // tw: hold a target (the wheel's HOLD and more), then slide DEG (0 up, clockwise) by DIST units and lift
            "hold_slide" => {
                let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match v.as_slice() {
                    [id, deg, dist] => Step::HoldSlide(*id as u32, *deg, *dist),
                    _ => return Err(format!("line {}: hold_slide needs ID DEG DIST", n + 1)),
                }
            }
            // tw: a sideways swipe across a target's middle by DX units
            "hswipe_target" => {
                let v: Vec<&str> = rest.split_whitespace().collect();
                match (v.first().and_then(|w| w.parse().ok()), v.get(1).and_then(|w| w.parse().ok())) {
                    (Some(id), Some(dx)) => Step::HSwipeTarget(id, dx),
                    _ => return Err(format!("line {}: hswipe_target needs ID DX", n + 1)),
                }
            }
            "swipe_target" => {
                let v: Vec<&str> = rest.split_whitespace().collect();
                match (v.first().and_then(|w| w.parse().ok()), v.get(1).and_then(|w| w.parse().ok())) {
                    (Some(id), Some(dy)) => Step::SwipeTarget(id, dy),
                    _ => return Err(format!("line {}: swipe_target needs ID DY", n + 1)),
                }
            }
            "stick_noisy" => {
                let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match v.as_slice() {
                    [deg, secs] => Step::StickNoisy(*deg, *secs, 5.0),
                    [deg, secs, wobble] => Step::StickNoisy(*deg, *secs, *wobble),
                    _ => return Err(format!("line {}: stick_noisy needs DEG SECS [WOBBLE]", n + 1)),
                }
            }
            "stick" | "stick_circle" => {
                let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match (word, v.as_slice()) {
                    ("stick", [deg, secs]) => Step::Stick(*deg, *secs, 1.0),
                    ("stick", [deg, secs, tilt]) => Step::Stick(*deg, *secs, *tilt),
                    ("stick_circle", [secs]) => Step::StickCircle(*secs, 1.0, 0.0),
                    ("stick_circle", [secs, turns]) => Step::StickCircle(*secs, *turns, 0.0),
                    ("stick_circle", [secs, turns, deg]) => Step::StickCircle(*secs, *turns, *deg),
                    _ => return Err(format!("line {}: {word} needs its numbers", n + 1)),
                }
            }
            "pinch" => {
                let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match v.as_slice() {
                    [x, y, from, to] => Step::Pinch(*x, *y, *from, *to),
                    _ => return Err(format!("line {}: pinch needs X Y FROM TO", n + 1)),
                }
            }
            "tap_target" => {
                let mut v = rest.split_whitespace();
                match (v.next().and_then(|w| w.parse().ok()), v.next()) {
                    (Some(id), Some("in")) => Step::TapTarget(id, true),
                    (Some(id), Some("out")) => Step::TapTarget(id, false),
                    _ => return Err(format!("line {}: tap_target needs ID in|out", n + 1)),
                }
            }
            "touch_cell" | "hold" => {
                let v: Vec<i32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                match (word, v.as_slice()) {
                    ("touch_cell", [dx, dy]) => Step::TouchCell(*dx, *dy),
                    ("hold", [dx, dy, dx2, dy2]) => Step::Hold(*dx, *dy, *dx2, *dy2),
                    _ => return Err(format!("line {}: {word} needs its cells", n + 1)),
                }
            }
            "key" => Step::Key(
                ScriptKey::parse(rest)
                    .ok_or_else(|| format!("line {}: unknown key {rest}", n + 1))?,
            ),
            "wait_combo" => Step::WaitCombo(
                Duration::try_from_secs_f32(number("seconds")?)
                    .map_err(|_| format!("line {}: wait_combo needs seconds, 0 or more", n + 1))?,
            ),
            "wait_monster" | "wait_status" => {
                let mut v = rest.split_whitespace();
                let what = v.next().unwrap_or("");
                let secs = match v.next() {
                    Some(t) => t.parse::<f32>().ok().and_then(|t| Duration::try_from_secs_f32(t).ok()),
                    None => Some(WAIT_FOR_TIMEOUT),
                };
                let cond = if word == "wait_monster" {
                    what.parse().ok().map(Cond::Monster)
                } else {
                    what.parse().ok().map(Cond::Status)
                };
                match (cond, secs) {
                    (Some(cond), Some(secs)) => Step::WaitFor(cond, secs),
                    _ => {
                        let id = if word == "wait_monster" { "JOB" } else { "EFST" };
                        return Err(format!("line {}: {word} needs {id} [SECS]", n + 1));
                    }
                }
            }
            "wait_hit" => Step::WaitHit(
                Duration::try_from_secs_f32(number("seconds")?)
                    .map_err(|_| format!("line {}: wait_hit needs seconds, 0 or more", n + 1))?,
            ),
            "equip" => Step::Equip(
                rest.parse()
                    .map_err(|_| format!("line {}: equip needs ITEM_ID", n + 1))?,
            ),
            "attack" => Step::Attack,
            "attack_job" => Step::AttackJob(
                rest.trim().parse().map_err(|_| format!("line {}: attack_job needs a monster class id", n + 1))?,
            ),
            "talk" => Step::Talk,
            "hotkey" | "menu" => {
                let action = serde_json::from_value(serde_json::Value::String(rest.to_string()))
                    .map_err(|_| format!("line {}: unknown hotkey action {rest}", n + 1))?;
                if word == "menu" {
                    Step::Menu(action)
                } else {
                    Step::Hotkey(action)
                }
            }
            "click" | "dclick" => {
                let mut v = rest.split_whitespace();
                match WindowPoint::parse(&mut v) {
                    Some(point) => Step::Click(point, word == "dclick"),
                    None => return Err(format!("line {}: {word} needs ID DX DY", n + 1)),
                }
            }
            "drag" => {
                let mut v = rest.split_whitespace();
                match (WindowPoint::parse(&mut v), WindowPoint::parse(&mut v)) {
                    (Some(from), Some(to)) => Step::Drag(from, to),
                    _ => return Err(format!("line {}: drag needs ID DX DY ID2 DX2 DY2", n + 1)),
                }
            }
            "skill" | "skill-at" => {
                let mut v = rest.split_whitespace();
                let parsed = (
                    v.next()
                        .and_then(|s| s.parse::<u32>().ok())
                        .and_then(|id| SkillEnum::try_from_value(id).ok()),
                    v.next().and_then(|s| s.parse::<i16>().ok()),
                );
                match parsed {
                    (Some(skill), Some(level)) if word == "skill" => Step::Skill(skill, level),
                    (Some(skill), Some(level)) => Step::SkillAt(skill, level),
                    _ => {
                        return Err(format!(
                            "line {}: skill needs a known SKILL_ID and LEVEL",
                            n + 1
                        ));
                    }
                }
            }
            "type" => Step::Type(rest.to_string()),
            "charselect" => Step::CharSelect,
            "quit" => Step::Quit,
            other => return Err(format!("line {}: unknown step {other}", n + 1)),
        };
        steps.push(step);
    }
    Ok(steps)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptKey {
    Enter,
    Up,
    Down,
    Left,
    Right,
    Delete,
    PageUp,
    PageDown,
    /// A letter key, by its code (`key s`: the menu's "to bar")
    Letter(KeyCode),
}

const LETTERS: [KeyCode; 26] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];

impl ScriptKey {
    fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "enter" => Self::Enter,
            "up" => Self::Up,
            "down" => Self::Down,
            "left" => Self::Left,
            "right" => Self::Right,
            "delete" => Self::Delete,
            "pageup" => Self::PageUp,
            "pagedown" => Self::PageDown,
            letter if letter.len() == 1 && letter.as_bytes()[0].is_ascii_lowercase() => {
                Self::Letter(LETTERS[usize::from(letter.as_bytes()[0] - b'a')])
            }
            _ => return None,
        })
    }
}

pub(crate) struct Script {
    steps: VecDeque<Step>,
    /// The current step holds until then (`wait`, `shot`), or until the map (`wait_map`).
    until: Option<Instant>,
    map: Option<String>,
    /// A `click` (and whether it is a double one), made before the next frame's UI is built (the UI context
    /// forgets clicks at the end of a frame)
    click: Option<(f32, f32, bool)>,
    /// `type`'s text, given to the next frame's UI as typed characters
    typed: Option<String>,
    /// `escape`, given to the next frame's UI as the key
    escape: bool,
    /// `key`, given to the next frame's UI
    key: Option<ScriptKey>,
    /// Whether the player's last skill showed its result (`wait_hit`), from its `skill-at` on
    skill_result: bool,
    /// `wait_hit` holds until `skill_result`, or `until`
    awaiting_result: bool,
    /// `wait_combo` holds until a combo window opened after `combo_since` (its start), or `until`
    awaiting_combo: bool,
    combo_since: Option<f32>,
    /// tf: `wait_monster` / `wait_status` hold until this holds, or `until`
    awaiting: Option<Cond>,
    /// A `drag` under way, one stage a frame
    drag: Option<Drag>,
    /// Steps begin once in game; out of it (`charselect`) only those that need no game go on
    started: bool,
    /// ti: `NOSTALRE_SHOT_ACK`'s folder: a `shot` waits for the runner's file of its name there
    shot_ack: Option<std::path::PathBuf>,
    /// The ack file the current `shot` holds for (until it exists, or `until`)
    awaiting_shot: Option<std::path::PathBuf>,
    /// Synthetic window events (`touch`, `swipe`, `ime_dismiss`), each sent when its count of frames is
    /// down to 0
    events: VecDeque<(u32, winit::event::WindowEvent)>,
}

impl Script {
    pub(crate) fn from_env() -> Option<Self> {
        let path = std::env::var_os("NOSTALRE_SCRIPT")?;
        let steps = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| parse(&text));
        match steps {
            Ok(steps) => {
                tracing::info!("script {}: {} steps", path.to_string_lossy(), steps.len());
                Some(Self {
                    steps: steps.into(),
                    until: None,
                    // NOSTALRE_SCRIPT_EARLY=1: from the first frame, for the windows before the game (an iOS port's
                    // character creation through the New Character window)
                    started: std::env::var("NOSTALRE_SCRIPT_EARLY").is_ok_and(|v| v == "1"),
                    events: VecDeque::new(),
                    shot_ack: std::env::var_os("NOSTALRE_SHOT_ACK").map(std::path::PathBuf::from),
                    awaiting_shot: None,
                    map: None,
                    click: None,
                    typed: None,
                    escape: false,
                    key: None,
                    skill_result: false,
                    awaiting_result: false,
                    awaiting_combo: false,
                    combo_since: None,
                    awaiting: None,
                    drag: None,
                })
            }
            Err(e) => {
                tracing::error!("script {}: {e}", path.to_string_lossy());
                None
            }
        }
    }
}

impl App {
    /// tf: whether `wait_monster` / `wait_status`'s condition holds now
    fn script_cond_holds(&self, cond: Cond) -> bool {
        match cond {
            Cond::Monster(job) => {
                let entities = &self.game.world.entities;
                let is_it = |id: u32| {
                    entities
                        .get(id)
                        .is_some_and(|e| e.category() == EntityCategory::Monster && e.job == job && e.is_alive())
                };
                if self.console_scheme() {
                    self.gamepad.console.soft.is_some_and(|(_, id)| is_it(id))
                } else {
                    entities.iter().any(|e| is_it(e.id))
                }
            }
            Cond::Status(efst) => self.game.character.active_statuses.iter().any(|s| s.efst == efst),
        }
    }

    /// A skill's result from the server (its damage, no-damage or ground packet): the player's ends `wait_hit`
    pub(crate) fn note_script_skill_result(&mut self, src_gid: u32) {
        if let Some(script) = &mut self.script
            && self.game.world.entities.player_id() == Some(src_gid)
        {
            script.skill_result = true;
        }
    }

    /// The script's pending `click` and `type`, for the UI about to be built
    pub(crate) fn apply_script_input(&mut self) {
        let (Some(script), Some(ui_ctx)) = (self.script.as_mut(), self.ui_context.as_mut()) else {
            return;
        };
        if let Some((x, y, double)) = script.click.take() {
            ui_ctx.mouse_x = x;
            ui_ctx.mouse_y = y;
            ui_ctx.mouse_clicked = true;
            ui_ctx.mouse_pressed = true;
            ui_ctx.mouse_double_clicked = double;
        }
        if let Some(text) = script.typed.take() {
            ui_ctx.typed_chars.extend(text.chars());
        }
        if std::mem::take(&mut script.escape) {
            ui_ctx.key_escape = true;
        }
        match script.key.take() {
            Some(ScriptKey::Enter) => {
                ui_ctx.key_enter = true;
                // d57b: as the on-screen keyboard's Return (ios_keyboard_event): the keyboard hears it too
                if nostalre_resources::platform::handheld() {
                    self.ios_keyboard.entered = true;
                }
            }
            Some(ScriptKey::Up) => ui_ctx.key_up = true,
            Some(ScriptKey::Down) => ui_ctx.key_down = true,
            Some(ScriptKey::Left) => ui_ctx.key_left = true,
            Some(ScriptKey::Right) => ui_ctx.key_right = true,
            Some(ScriptKey::Delete) => ui_ctx.key_delete = true,
            Some(ScriptKey::PageUp) => ui_ctx.pressed_codes.push(KeyCode::PageUp),
            Some(ScriptKey::PageDown) => ui_ctx.pressed_codes.push(KeyCode::PageDown),
            Some(ScriptKey::Letter(code)) => ui_ctx.pressed_codes.push(code),
            None => {}
        }
        if let Some(drag) = &mut script.drag {
            // pressed on the source, moved past the drag threshold, onto the target, let go there
            let (x, y, down) = match drag.frame {
                0 => (drag.from.0, drag.from.1, true),
                1 => (
                    (drag.from.0 + drag.to.0) / 2.0,
                    (drag.from.1 + drag.to.1) / 2.0,
                    true,
                ),
                2 => (drag.to.0, drag.to.1, true),
                _ => (drag.to.0, drag.to.1, false),
            };
            ui_ctx.mouse_x = x;
            ui_ctx.mouse_y = y;
            ui_ctx.mouse_down = down;
            ui_ctx.mouse_clicked = drag.frame == 0;
            ui_ctx.mouse_pressed = drag.frame == 0;
            drag.frame += 1;
            if !down {
                script.drag = None;
            }
        }
    }

    /// The id of the unit of this category closest to the player, in cells
    fn nearest_entity(&self, category: EntityCategory) -> Option<u32> {
        let (px, py) = self.game.world.entities.player()?.movement.cell_position();
        self.game
            .world
            .entities
            .iter()
            .filter(|e| e.category() == category)
            .min_by_key(|e| {
                let (x, y) = e.movement.cell_position();
                x.abs_diff(px).max(y.abs_diff(py))
            })
            .map(|e| e.id)
    }

    /// The click a skill waiting for its target gets from `skill-at`, through the click's own cast
    fn click_for_skill(&mut self) {
        let Some(pending) = self.game.pending_casts.pending_skill_target.take() else {
            return;
        };
        let monster = self.nearest_entity(EntityCategory::Monster);
        let player = self.game.world.entities.player_id();
        match pending {
            PendingSkillTarget::Entity { skill, level } => {
                let support = self.game.resolve_cast_skill(skill).is_some_and(|(kind, _)| {
                    skill_target_class(kind) == TargetClass::Supportive
                });
                match if support { player } else { monster } {
                    Some(target) => {
                        self.cast_skill_on_unit(skill, level, target);
                    }
                    None => tracing::warn!("script: no target for {skill:?}"),
                }
            }
            PendingSkillTarget::Ground { skill, level } => {
                let cell = monster
                    .or(player)
                    .and_then(|id| self.game.world.entities.get(id))
                    .map(|e| e.movement.cell_position());
                match cell {
                    Some((x, y)) => self.cast_skill_on_cell(skill, level, x as i16, y as i16),
                    None => tracing::warn!("script: no cell for {skill:?}"),
                }
            }
            PendingSkillTarget::SkillUnit { skill, .. } => {
                tracing::warn!("script: {skill:?} is cast on a trap, which skill-at does not pick")
            }
        }
    }

    fn player_cell(&self) -> Option<(i32, i32)> {
        let (x, y) = self.game.world.entities.player()?.movement.cell_position();
        Some((x as i32, y as i32))
    }

    /// Where the camera shows a point of the ground (cells, fractional), in UI pixels
    fn cell_on_screen(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let renderer = self.renderer.as_ref()?;
        let coords = self.game.session.map_coords.as_ref()?;
        let gat = self.game.session.gat.as_ref()?;
        let (wx, _, wz) = coords.cell_to_world(x, y);
        let wy = gat.get_height(x, y);
        let sw = renderer.device.surface_config.width as f32 / renderer.dpi_scale;
        let sh = renderer.device.surface_config.height as f32 / renderer.dpi_scale;
        // fy3 (rv4 C3): in the interface's space
        let (ox, oy) = self.ui_context.as_ref().map_or((0.0, 0.0), |c| c.origin());
        renderer.camera.world_to_screen(wx, wy, wz, sw, sh).map(|(x, y)| (x - ox, y - oy))
    }

    fn queue_touch(&mut self, events: Vec<(u32, winit::event::WindowEvent)>) {
        if let Some(script) = &mut self.script {
            script.events.extend(events);
        }
    }

    /// The synthetic window events whose frame has come, sent as the window's own: at a frame's start, where real
    /// input arrives (sent after the frame, a touch's "landed" would be cleared before the HUD's controls saw it)
    pub(crate) fn send_script_events(&mut self, event_loop: &ActiveEventLoop) {
        let Some(script) = &mut self.script else {
            return;
        };
        let mut due = Vec::new();
        while script.events.front().is_some_and(|(frames, _)| *frames == 0) {
            due.extend(script.events.pop_front().map(|(_, event)| event));
        }
        if let Some((frames, _)) = script.events.front_mut() {
            *frames -= 1;
        }
        let Some(id) = self.window.as_ref().map(|w| w.id()) else {
            return;
        };
        for event in due {
            winit::application::ApplicationHandler::window_event(self, event_loop, id, event);
        }
    }

    /// Runs the script's steps that are due; called every frame (steps start once in game).
    pub(crate) fn run_script(&mut self, now: Instant, event_loop: &ActiveEventLoop) {
        let in_game = self.game.session.app_state == nostalre_game::app_state::AppState::InGame;
        // fy3 (rv4 C3): a script's points are the interface's (the safe area's); a finger lands on the surface
        let dpi = Px {
            dpi: self.renderer.as_ref().map_or(1.0, |r| r.dpi_scale) as f64,
            origin: self.ui_context.as_ref().map_or((0.0, 0.0), |c| c.origin()),
        };
        let secs = self.start_time.elapsed().as_secs_f32();
        let combo_since = self.script.as_ref().and_then(|s| s.combo_since);
        let combo_open = combo_since.is_some_and(|t| self.game.character.combo.opened_after(t, secs));
        let awaited = self.script.as_ref().and_then(|s| s.awaiting).map(|c| self.script_cond_holds(c));
        let Some(script) = &mut self.script else {
            return;
        };
        script.started |= in_game;
        if !script.started {
            return;
        }
        if let Some(map) = &script.map {
            let on_map = self.game.session.current_map.as_deref().is_some_and(|m| {
                m.trim_end_matches(".gat") == map.as_str()
                    || m.trim_end_matches(".rsw") == map.as_str()
            });
            let late = script.until.is_some_and(|t| now >= t);
            if !on_map && !late {
                return;
            }
            if late && !on_map {
                tracing::warn!("script: not on {map} after {}s", MAP_TIMEOUT.as_secs());
            }
            script.map = None;
            script.until = None;
        }
        if script.awaiting_result {
            let late = script.until.is_some_and(|t| now >= t);
            if !script.skill_result && !late {
                return;
            }
            if !script.skill_result {
                tracing::warn!("script: no result of the last skill");
            }
            script.awaiting_result = false;
            script.until = None;
        }
        if script.awaiting_combo {
            let late = script.until.is_some_and(|t| now >= t);
            if !combo_open && !late {
                return;
            }
            if !combo_open {
                tracing::warn!("script: no combo window opened");
            }
            script.awaiting_combo = false;
            script.combo_since = None;
            script.until = None;
        }
        if let (Some(cond), Some(holds)) = (script.awaiting, awaited) {
            let late = script.until.is_some_and(|t| now >= t);
            if !holds && !late {
                return;
            }
            if holds {
                tracing::info!("script: {cond:?} holds");
            } else {
                tracing::warn!("script: {cond:?} did not hold in time");
            }
            script.awaiting = None;
            script.until = None;
        }
        if let Some(ack) = &script.awaiting_shot {
            let late = script.until.is_some_and(|t| now >= t);
            let taken = ack.exists();
            if !taken && !late {
                return;
            }
            if !taken {
                tracing::warn!("script: no screenshot ack {} in {}s", ack.display(), SHOT_ACK_TIMEOUT.as_secs());
            }
            script.awaiting_shot = None;
            script.until = None;
        }
        if script.until.is_some_and(|t| now < t) {
            return;
        }
        script.until = None;
        if !in_game && script.steps.front().is_some_and(Step::needs_game) {
            return;
        }
        let Some(step) = script.steps.pop_front() else {
            tracing::info!("script done");
            self.script = None;
            return;
        };
        tracing::info!("script: {step:?}");
        if matches!(step, Step::Skill(..) | Step::SkillAt(..)) {
            script.skill_result = false;
        }
        match step {
            Step::Wait(d) => script.until = Some(now + d),
            Step::WaitMap(map) => {
                script.map = Some(map);
                script.until = Some(now + MAP_TIMEOUT);
            }
            Step::Shot(name) => {
                tracing::info!("script shot {name}");
                match &script.shot_ack {
                    Some(dir) => {
                        script.awaiting_shot = Some(dir.join(&name));
                        script.until = Some(now + SHOT_ACK_TIMEOUT);
                    }
                    None => script.until = Some(now + SHOT_SETTLE),
                }
            }
            Step::Snap(name) => tracing::info!("script shot {name}"),
            Step::Escape => script.escape = true,
            Step::TouchCell(dx, dy) => {
                let target = self.player_cell().map(|(x, y)| (x + dx, y + dy));
                match target.and_then(|(x, y)| self.cell_on_screen(x as f32 + 0.5, y as f32 + 0.5)) {
                    Some((sx, sy)) => {
                        let (x, y) = target.unwrap_or_default();
                        tracing::info!("script: SYNTHETIC touch on cell {x}, {y} at {sx:.0}, {sy:.0}");
                        self.queue_touch(synthetic_touch(&[(sx, sy), (sx, sy), (sx, sy)], dpi));
                    }
                    None => tracing::warn!("script: cell {dx}, {dy} from the player is not on screen"),
                }
            }
            Step::Pinch(x, y, from, to) => {
                tracing::info!("script: SYNTHETIC pinch about {x}, {y} from {from} to {to} apart");
                if let Some(script) = &mut self.script {
                    script.events.extend(synthetic_pinch(x, y, from, to, dpi));
                }
            }
            Step::HoldTarget(id) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    tracing::info!("script: SYNTHETIC finger held on target {id} at {:.0}, {:.0}", at.0, at.1);
                    self.queue_touch(synthetic_touch(&vec![at; 45], dpi));
                }
                None => tracing::warn!("script: no target {id} drawn"),
            },
            Step::TapMid(id) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    tracing::info!("script: SYNTHETIC tap on target {id}'s middle at {:.0}, {:.0}", at.0, at.1);
                    self.queue_touch(synthetic_touch(&[at; 3], dpi));
                }
                None => tracing::warn!("script: no target {id} drawn"),
            },
            Step::DoubleTapTarget(id) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    tracing::info!("script: SYNTHETIC double tap on target {id} at {:.0}, {:.0}", at.0, at.1);
                    let mut taps = synthetic_touch(&[at; 3], dpi);
                    let mut second = synthetic_touch(&[at; 3], dpi);
                    second[0].0 = 6;
                    taps.extend(second);
                    self.queue_touch(taps);
                }
                None => tracing::warn!("script: no target {id} drawn"),
            },
            Step::DragTarget(from, to) => {
                let targets = nostalre_ui::frame::targets_of(&self.ui_state_cache);
                match (targets.get(&from), targets.get(&to)) {
                    (Some(a), Some(b)) => {
                        let (a, b) = ((a.x + a.w / 2.0, a.y + a.h / 2.0), (b.x + b.w / 2.0, b.y + b.h / 2.0));
                        tracing::info!("script: SYNTHETIC drag from target {from} ({:.0}, {:.0}) to {to} ({:.0}, {:.0})", a.0, a.1, b.0, b.1);
                        // two frames down, thirty on the way, three still at the end
                        let mut path = vec![a; 2];
                        path.extend((1..=30).map(|i| {
                            let t = i as f32 / 30.0;
                            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
                        }));
                        path.extend([b; 3]);
                        self.queue_touch(synthetic_touch(&path, dpi));
                    }
                    _ => tracing::warn!("script: drag targets {from} / {to} not drawn"),
                }
            }
            Step::HoldSlide(id, deg, dist) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let a = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let (sin, cos) = deg.to_radians().sin_cos();
                    let b = (a.0 + dist * sin, a.1 - dist * cos);
                    tracing::info!("script: SYNTHETIC hold on target {id} ({:.0}, {:.0}), slide {deg:.0} deg by {dist:.0} to ({:.0}, {:.0})", a.0, a.1, b.0, b.1);
                    let mut path = vec![a; 45];
                    path.extend((1..=15).map(|i| {
                        let t = i as f32 / 15.0;
                        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
                    }));
                    path.extend([b; 4]);
                    self.queue_touch(synthetic_touch(&path, dpi));
                }
                None => tracing::warn!("script: no target {id} drawn"),
            },
            Step::HSwipeTarget(id, dx) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let a = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    tracing::info!("script: SYNTHETIC sideways swipe on target {id} from ({:.0}, {:.0}) by {dx:.0}", a.0, a.1);
                    let mut path = vec![a; 2];
                    path.extend((1..=12).map(|i| (a.0 + dx * i as f32 / 12.0, a.1)));
                    path.extend([(a.0 + dx, a.1); 2]);
                    self.queue_touch(synthetic_touch(&path, dpi));
                }
                None => tracing::warn!("script: swipe target {id} not drawn"),
            },
            Step::SwipeTarget(id, dy) => match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                Some(r) => {
                    let a = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let b = (a.0, a.1 + dy);
                    tracing::info!("script: SYNTHETIC swipe on target {id} from ({:.0}, {:.0}) by {dy:.0}", a.0, a.1);
                    let mut path = vec![a; 2];
                    path.extend((1..=20).map(|i| (a.0, a.1 + dy * i as f32 / 20.0)));
                    path.extend([b; 3]);
                    self.queue_touch(synthetic_touch(&path, dpi));
                }
                None => tracing::warn!("script: swipe target {id} not drawn"),
            },
            Step::MockTrade(arg) => {
                use models::enums::item::ItemType;
                use nostalre_game::item::Item;
                let mut words = arg.split_whitespace();
                let trade = &mut self.game.character.trade;
                match words.next() {
                    Some("lock") => trade.lock(nostalre_game::trade::CONCLUDE_OTHER),
                    Some("lockme") => trade.lock(nostalre_game::trade::CONCLUDE_ME),
                    Some("end") => trade.reset(),
                    Some("mine") => {
                        let id: u32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                        if let Some(it) = self.game.character.inventory.find_by_item_id(id).cloned() {
                            self.game.character.trade.add_my_item(it);
                        }
                    }
                    Some(name) => {
                        let level = self.game.character.base_level as i16;
                        trade.begin(name.to_string(), 2_000_001, 77, level);
                        let mut apple = Item::from_tables(512, ItemType::Healing, &self.game.data_table);
                        apple.count = 5;
                        trade.add_other_item(apple);
                        trade.add_other_item(Item::from_tables(1201, ItemType::Weapon, &self.game.data_table));
                        trade.set_other_zeny(1200);
                    }
                    None => {}
                }
                tracing::info!("script: mock trade {arg}");
            }
            Step::DumpTargets => {
                let ppu = self.ui_context.as_ref().map_or(0.0, |c| c.points_per_unit);
                let mut targets: Vec<_> = nostalre_ui::frame::targets_of(&self.ui_state_cache).into_iter().collect();
                targets.sort_by_key(|(id, _)| *id);
                for (id, r) in targets {
                    tracing::info!(
                        "trace: target {id} at {:.0},{:.0} {:.0}x{:.0} units = {:.0}x{:.0} pt",
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        r.w * ppu,
                        r.h * ppu
                    );
                }
            }
            Step::TapTarget(id, inside) => {
                match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                    Some(r) => {
                        let (x, y) = if inside {
                            (r.x + r.w - 2.0, r.y + r.h - 2.0)
                        } else {
                            (r.x + r.w + 2.0, r.y + r.h + 2.0)
                        };
                        tracing::info!(
                            "script: SYNTHETIC touch {} target {id}'s bottom-right corner at {x:.0}, {y:.0}",
                            if inside { "just inside" } else { "just outside" }
                        );
                        self.queue_touch(synthetic_touch(&[(x, y), (x, y), (x, y)], dpi));
                    }
                    None => tracing::warn!("script: no target {id} drawn"),
                }
            }
            Step::TouchMonster => {
                let at = self.nearest_entity(EntityCategory::Monster).and_then(|gid| {
                    let (x, y) = self.game.world.entities.get(gid)?.movement.position();
                    let (sx, sy) = self.cell_on_screen(x + 0.5, y + 0.5)?;
                    Some((gid, sx, sy - 12.0))
                });
                match at {
                    Some((gid, sx, sy)) => {
                        tracing::info!("script: SYNTHETIC touch on monster {gid} at {sx:.0}, {sy:.0}");
                        self.queue_touch(synthetic_touch(&[(sx, sy), (sx, sy), (sx, sy)], dpi));
                    }
                    None => tracing::warn!("script: no monster on screen"),
                }
            }
            Step::TouchJob(job) => {
                let player = self.game.world.entities.player_id();
                let at = self.player_cell().and_then(|(px, py)| {
                    let unit = self
                        .game
                        .world
                        .entities
                        .iter()
                        .filter(|e| e.job == job && Some(e.id) != player)
                        .min_by_key(|e| {
                            let (x, y) = e.movement.cell_position();
                            (x as i32 - px).abs().max((y as i32 - py).abs())
                        })?;
                    // the middle of what is drawn (its pick box): a unit on a raised cell (a museum's case) is not
                    // where its ground cell projects
                    let entry = self.compute_render_list().into_iter().find(|e| e.id == unit.id && e.kind == nostalre_game::cursor::RenderEntryKind::Entity);
                    let Some(entry) = entry else {
                        tracing::warn!("script: job {job} unit {} is not drawn (no sprite?)", unit.id);
                        return None;
                    };
                    let [l, t, r, b] = entry.pick_bounds;
                    Some((unit.id, unit.category(), (l + r) / 2.0, (t + b) / 2.0))
                });
                match at {
                    Some((gid, category, sx, sy)) => {
                        tracing::info!("script: SYNTHETIC touch on job {job} unit {gid} ({category:?}) at {sx:.0}, {sy:.0}");
                        self.queue_touch(synthetic_touch(&[(sx, sy), (sx, sy), (sx, sy)], dpi));
                    }
                    None => tracing::warn!("script: no job {job} unit on screen"),
                }
            }
            Step::Hold(dx, dy, dx2, dy2) => {
                let points = self.player_cell().and_then(|(x, y)| {
                    let from = self.cell_on_screen((x + dx) as f32 + 0.5, (y + dy) as f32 + 0.5)?;
                    let to = self.cell_on_screen((x + dx2) as f32 + 0.5, (y + dy2) as f32 + 0.5)?;
                    Some((from, to))
                });
                match points {
                    Some((from, to)) => {
                        tracing::info!(
                            "script: SYNTHETIC hold at {:.0}, {:.0} then to {:.0}, {:.0}",
                            from.0,
                            from.1,
                            to.0,
                            to.1
                        );
                        // 45 frames still (past the long press at 60 fps), 60 frames on the way
                        let mut path = vec![from; 45];
                        path.extend((1..=60).map(|i| {
                            let t = i as f32 / 60.0;
                            (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
                        }));
                        self.queue_touch(synthetic_touch(&path, dpi));
                    }
                    None => tracing::warn!("script: hold cells not on screen"),
                }
            }
            Step::Stick(..) | Step::StickCircle(..) | Step::StickNoisy(..) => {
                let targets = nostalre_ui::frame::targets_of(&self.ui_state_cache);
                // pI: the portrait deck's stick when the HUD's is not drawn
                match targets.get(&7010).or_else(|| targets.get(&7901)) {
                    Some(r) => {
                        let (cx, cy, radius) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w / 2.0);
                        let at = |deg: f32, tilt: f32| {
                            let a = deg.to_radians();
                            (cx + a.cos() * radius * tilt, cy - a.sin() * radius * tilt)
                        };
                        let mut path = vec![(cx, cy)];
                        match step {
                            Step::Stick(deg, secs, tilt) => {
                                let frames = (secs * 60.0).round().max(1.0) as usize;
                                path.extend(std::iter::repeat_n(at(deg, tilt), frames));
                            }
                            Step::StickCircle(secs, turns, deg) => {
                                let frames = (secs * 60.0).round().max(1.0) as usize;
                                path.extend((0..=frames).map(|i| {
                                    at(deg + 360.0 * turns * i as f32 / frames as f32, 1.0)
                                }));
                            }
                            Step::StickNoisy(deg, secs, wobble) => {
                                let frames = (secs * 60.0).round().max(1.0) as usize;
                                path.extend((0..frames).map(|i| {
                                    let t = i as f32 / 60.0;
                                    let tau = std::f32::consts::TAU;
                                    let a = deg + wobble * (0.7 * (tau * 1.3 * t).sin() + 0.3 * (tau * 3.7 * t + 1.0).sin());
                                    let r = 0.75 + 0.2 * (tau * 0.8 * t + 0.5).sin();
                                    // a three-frame dip toward the centre every ~1.2 s (the thumb rolling back)
                                    let r = if i % 72 >= 69 { 0.06 } else { r };
                                    at(a, r)
                                }));
                            }
                            _ => {}
                        }
                        tracing::info!("script: SYNTHETIC stick at {cx:.0}, {cy:.0} r {radius:.0}: {} frames", path.len());
                        self.queue_touch(synthetic_touch(&path, dpi));
                    }
                    None => tracing::warn!("script: no stick (target 7010) drawn"),
                }
            }
            Step::Touch(x, y) => {
                tracing::info!("script: SYNTHETIC touch at {x}, {y}");
                script.events.extend(synthetic_touch(&[(x, y), (x, y), (x, y)], dpi));
            }
            Step::Swipe(x1, y1, x2, y2) => {
                tracing::info!("script: SYNTHETIC swipe {x1}, {y1} -> {x2}, {y2}");
                let points: Vec<(f32, f32)> = (0..=30)
                    .map(|i| {
                        let t = i as f32 / 30.0;
                        (x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
                    })
                    .collect();
                script.events.extend(synthetic_touch(&points, dpi));
            }
            Step::ImeDismiss => {
                tracing::info!("script: SYNTHETIC keyboard hidden by iOS (Ime::Disabled)");
                script.events.push_back((0, winit::event::WindowEvent::Ime(winit::event::Ime::Disabled)));
            }
            Step::Key(key) => script.key = Some(key),
            Step::TvTap => {
                tracing::info!("script: SYNTHETIC tap on the TV overlay");
                crate::tv::script_tap();
            }
            Step::FrameLoad(ms) => {
                tracing::info!("script: each frame busied {ms} ms");
                FRAME_LOAD_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
            }
            Step::Orient(portrait) => {
                tracing::info!("script: orientation {}", if portrait { "portrait" } else { "landscape" });
                self.request_orientation(portrait);
            }
            Step::Pad(pad) => {
                tracing::info!("script: SYNTHETIC pad {pad:?}");
                if let crate::input::pad::PadStep::CursorTo(id, fx, fy) = pad {
                    match nostalre_ui::frame::targets_of(&self.ui_state_cache).get(&id) {
                        Some(r) => self.gamepad.seed_cursor((r.x + r.w * fx, r.y + r.h * fy)),
                        None => tracing::warn!("script: no target {id} drawn"),
                    }
                }
                self.gamepad.console.virt.apply(&pad, now);
            }
            Step::WaitCombo(timeout) => {
                script.awaiting_combo = true;
                script.combo_since = Some(secs);
                script.until = Some(now + timeout);
            }
            Step::WaitFor(cond, timeout) => {
                script.awaiting = Some(cond);
                script.until = Some(now + timeout);
            }
            Step::WaitHit(timeout) => {
                script.awaiting_result = true;
                script.until = Some(now + timeout);
            }
            Step::Chat(text) => self.run_chat_command(&text),
            Step::Rule(key, value) => self.server_rule_set(&key, value),
            Step::Whisper(target, text) => self.whisper_quietly(&target, &text),
            Step::Caps => {
                tracing::info!("script: caps: {}", self.server_caps.summary());
                if let Some(p) = self.server_caps.playro() {
                    let mut v: Vec<String> = p.values.iter().map(|(k, v)| format!("{k}={v}")).collect();
                    v.sort();
                    tracing::info!("script: caps: rules {}", v.join(";"));
                }
            }
            Step::Walk(dx, dy) => {
                if let Some(player) = self.game.world.entities.player() {
                    let (x, y) = player.movement.cell_position();
                    self.game.combat.queued_move =
                        Some(((x as i32 + dx).max(0), (y as i32 + dy).max(0)));
                }
            }
            Step::Zoom(notches) => {
                let control = self.camera_control();
                if let Some(renderer) = &mut self.renderer {
                    renderer.camera.apply_wheel(notches, control);
                }
            }
            Step::Turn(degrees) => {
                let control = self.camera_control();
                if let Some(renderer) = &mut self.renderer {
                    renderer.camera.rotate_by(degrees, control);
                }
            }
            Step::Equip(item_id) => {
                let item = self
                    .game
                    .character
                    .inventory
                    .find_by_item_id(item_id)
                    .map(|item| (item.index, item.location));
                match item {
                    Some((index, location)) => {
                        self.channel
                            .send_packet(nostalre_network::sender::build_equip_item_packet(
                                index,
                                location,
                                self.active_packetver,
                            ))
                    }
                    None => tracing::warn!("script: no item {item_id} to equip"),
                }
            }
            Step::Attack => match self.nearest_entity(EntityCategory::Monster) {
                Some(gid) => self.initiate_attack(gid),
                None => tracing::warn!("script: no monster to attack"),
            },
            Step::AttackJob(job) => {
                let near = self.game.world.entities.player().map(|p| p.movement.cell_position());
                let gid = near.and_then(|(px, py)| {
                    self.game
                        .world
                        .entities
                        .iter()
                        .filter(|e| e.category() == EntityCategory::Monster && e.job == job)
                        .min_by_key(|e| {
                            let (x, y) = e.movement.cell_position();
                            x.abs_diff(px).max(y.abs_diff(py))
                        })
                        .map(|e| e.id)
                });
                match gid {
                    Some(gid) => self.initiate_attack(gid),
                    None => tracing::warn!("script: no monster {job} to attack"),
                }
            }
            // the controller's and the touch Talk's pick: in reach, no warp portal
            Step::Talk => {
                if !self.talk_to_nearest_npc() {
                    tracing::warn!("script: no NPC to talk to");
                }
            }
            // the window itself, as the classic layout opens it, so steps clicking into it work with either HUD
            Step::Hotkey(action) => self.run_action(action),
            Step::Menu(action) => self.dispatch_action(action),
            Step::Skill(skill, level) => self.handle_ui_events(
                vec![nostalre_game::event::GameEvent::RequestUseSkill { skill, level }],
                event_loop,
            ),
            Step::Type(text) => script.typed = Some(text),
            Step::Click(point, double) => {
                if let Some((x, y)) = on_screen(&self.ui_state_cache, point) {
                    tracing::info!("script: click at {x}, {y}");
                    script.click = Some((x, y, double));
                }
            }
            Step::Drag(from, to) => {
                if let (Some(from), Some(to)) = (
                    on_screen(&self.ui_state_cache, from),
                    on_screen(&self.ui_state_cache, to),
                ) {
                    tracing::info!("script: drag from {from:?} to {to:?}");
                    script.drag = Some(Drag { from, to, frame: 0 });
                }
            }
            Step::SkillAt(skill, level) => {
                self.handle_ui_events(
                    vec![nostalre_game::event::GameEvent::RequestUseSkill { skill, level }],
                    event_loop,
                );
                self.click_for_skill();
            }
            Step::CharSelect => self.handle_ui_events(
                vec![nostalre_game::event::GameEvent::BackToCharacterSelect],
                event_loop,
            ),
            Step::Quit => {
                tracing::info!("script done");
                event_loop.exit();
            }
        }
    }
}

/// Two fingers about (`x`, `y`), side by side, `from` apart, moved to `to` apart over thirty frames, lifted
/// (synthetic: the script's `pinch`)
/// fy3 (rv4 C3): from the interface's units to the surface's pixels
#[derive(Clone, Copy)]
struct Px {
    dpi: f64,
    origin: (f32, f32),
}

impl Px {
    fn at(self, x: f32, y: f32) -> winit::dpi::PhysicalPosition<f64> {
        winit::dpi::PhysicalPosition::new((x + self.origin.0) as f64 * self.dpi, (y + self.origin.1) as f64 * self.dpi)
    }
}

fn synthetic_pinch(x: f32, y: f32, from: f32, to: f32, dpi: Px) -> Vec<(u32, winit::event::WindowEvent)> {
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};
    let finger = |id: u64, phase, px: f32| {
        WindowEvent::Touch(Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: dpi.at(px, y),
            force: None,
            id,
        })
    };
    let mut out = Vec::new();
    for i in 0..=30 {
        let half = (from + (to - from) * i as f32 / 30.0) / 2.0;
        let phase = match i {
            0 => TouchPhase::Started,
            30 => TouchPhase::Ended,
            _ => TouchPhase::Moved,
        };
        out.push((u32::from(i > 0), finger(0xF1, phase, x - half)));
        out.push((0, finger(0xF2, phase, x + half)));
    }
    out
}

/// One finger through `points` (UI pixels), a point a frame: down at the first, up at the last (synthetic: the
/// script's touch steps)
fn synthetic_touch(points: &[(f32, f32)], dpi: Px) -> Vec<(u32, winit::event::WindowEvent)> {
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};
    let last = points.len().saturating_sub(1);
    points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let phase = match i {
                0 => TouchPhase::Started,
                i if i == last => TouchPhase::Ended,
                _ => TouchPhase::Moved,
            };
            let touch = Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: dpi.at(x, y),
                force: None,
                id: 0xC0FFEE,
            };
            (u32::from(i > 0), WindowEvent::Touch(touch))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(window: u32, dx: f32, dy: f32) -> WindowPoint {
        WindowPoint { window, dx, dy }
    }

    #[test]
    fn a_chat_step_keeps_a_char_command() {
        assert_eq!(
            parse("# a comment\nchat #option Prober 0 0 0 # its option\n").unwrap(),
            [Step::Chat("#option Prober 0 0 0".into())]
        );
    }

    #[test]
    fn only_steps_without_the_game_run_out_of_it() {
        let held: Vec<bool> =
            parse("wait 1\nshot a\ncharselect\nchat hi\nequip 1201\nattack\ntalk\nquit\n")
                .unwrap()
                .iter()
                .map(Step::needs_game)
                .collect();
        assert_eq!(held, [false, false, false, true, true, true, true, false]);
    }

    #[test]
    fn a_negative_wait_is_a_mistake_in_the_file_not_a_crash() {
        assert!(parse("wait -0.1\n").is_err());
    }

    #[test]
    fn parses_every_step_and_skips_comments() {
        let steps = parse(
            "# tour\nwait 1.5\nchat @warp prontera  # go\nwait_map prontera\nwalk 3 -2\nzoom -2\nturn 45\nshot p-0\nequip 630014\nattack\ntalk\nhotkey ToggleStatus\nskill 41 1\nskill-at 2560 5\nclick 1500 100 121.5\ndclick 800 4 5\ndrag 4900 18 39 2300 17 65\ntype 1,000\nsnap p-1\nescape\nwait_monster 2408\nwait_status 135 5\nwait_hit 2\ncharselect\nquit\norient portrait\n",
        )
        .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::Wait(Duration::from_secs_f32(1.5)),
                Step::Chat("@warp prontera".into()),
                Step::WaitMap("prontera".into()),
                Step::Walk(3, -2),
                Step::Zoom(-2.0),
                Step::Turn(45.0),
                Step::Shot("p-0".into()),
                Step::Equip(630014),
                Step::Attack,
                Step::Talk,
                Step::Hotkey(nostalre_game::keybinding::HotkeyAction::ToggleStatus),
                Step::Skill(SkillEnum::McVending, 1),
                Step::SkillAt(SkillEnum::RlCMarker, 5),
                Step::Click(point(1500, 100.0, 121.5), false),
                Step::Click(point(800, 4.0, 5.0), true),
                Step::Drag(point(4900, 18.0, 39.0), point(2300, 17.0, 65.0)),
                Step::Type("1,000".into()),
                Step::Snap("p-1".into()),
                Step::Escape,
                Step::WaitFor(Cond::Monster(2408), WAIT_FOR_TIMEOUT),
                Step::WaitFor(Cond::Status(135), Duration::from_secs(5)),
                Step::WaitHit(Duration::from_secs(2)),
                Step::CharSelect,
                Step::Quit,
                Step::Orient(true),
            ]
        );
    }

    #[test]
    fn a_bad_line_names_its_number() {
        assert_eq!(
            parse("wait 1\nwalk 3\n").unwrap_err(),
            "line 2: walk needs DX DY"
        );
        assert_eq!(parse("jump\n").unwrap_err(), "line 1: unknown step jump");
        assert_eq!(parse("wait_monster poring\n").unwrap_err(), "line 1: wait_monster needs JOB [SECS]");
        assert_eq!(parse("wait_status\n").unwrap_err(), "line 1: wait_status needs EFST [SECS]");
        assert_eq!(
            parse("hotkey Fly\n").unwrap_err(),
            "line 1: unknown hotkey action Fly"
        );
        assert_eq!(
            parse("click 1500 3\n").unwrap_err(),
            "line 1: click needs ID DX DY"
        );
    }
}
