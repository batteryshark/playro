//! d18: console-style controller play (Diablo 3's philosophy: no cursor for nine tenths of the game), iOS's
//! controller scheme. The Android scheme (roBrowser's, gamepad.rs) is unchanged.
//!
//! cl (d57m): the field's bindings are one registry, `nostalre_game::pad_layout` (the presses dispatch through its
//! `lookup`; a unit test fails on two actions on one binding). In short:
//!
//! | Button               | In the world                                                                  |
//! |----------------------|-------------------------------------------------------------------------------|
//! | Left stick           | walk (d14/d15 smooth movement, stops on release)                              |
//! | A                    | the soft-locked target: attack a monster, talk to an NPC, pick up an item     |
//! | X Y B RT, D-pad      | hotbar set 1: slots 1-4 and 5-8 (Up, Right, Down, Left)                       |
//! | hold LT + those      | set 2 (slots 13-20); LT tapped with Comfort's Toggle latches it               |
//! | hold LT+LB + those   | set 3 (slots 25-32)                                                           |
//! | LB / RB              | previous / next target (LB is set 3's modifier only while LT is *held*)       |
//! | LB + RB together     | d37: clear the target                                                         |
//! | Right stick          | camera: turns, zooms; LT + right stick tilts                                  |
//! | R3                   | tap: the starting view; hold: the target's breakdown                          |
//! | L3                   | tap: free (the minimap moved to the wheel); hold: the quest tracker peeks     |
//! | Menu (Start)         | the menu (again: closes it)                                                   |
//! | View (Select)        | tap: the free cursor; hold: the wheel (Actions, Emotes, Shortcuts, Gear sets, Items, Minimap) |
//! | View + A / B         | mH-4: the best HP / SP potion (before the wheel is up)                        |
//! | View + Up / Down     | Sit / Stand; au: auto-potion off / on                                         |
//! | View + Left / Right  | the previous / next gear set                                                  |
//! | View + Y / R3 / L3   | quest tracker; le: newest pickup; sg: mark it junk                            |
//!
//! In a dialog A goes on or confirms and B closes or cancels; while a window is up A is Enter and B Escape; in the
//! menu gamepad.rs's `menu_press` keys apply.
//!
//! The soft-locked target: among the monsters, NPCs and items in reach, the one with the least distance plus a
//! penalty for its angle off the way the player faces (the stick's way, else the walk's, else the last); the pick
//! holds until another is clearly better. LB/RB lock one; attacking holds its target.
//!
//! mG (combat feel): LB/RB cycle as a modern lock-on does. With nothing locked, the first press locks the nearest
//! monster (the nearest anything when there is none); then RB steps to the next target to the right on screen, LB to
//! the left, wrapping round at the edges (the bearing round the player when the camera can't place them). A locked
//! target shows four brackets round its ring. The buttons themselves are as before (no chord changed).

use std::collections::HashSet;

use winit::event::{ElementState, MouseButton};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::gamepad::Button;
use super::pad::{PadKind, PadSnapshot, VirtualPad};
use crate::App;
use models::enums::skill_enums::SkillEnum;
use nostalre_game::app_state::AppState;
use nostalre_game::cursor::PendingSkillTarget;
use nostalre_game::entity::EntityType;
use nostalre_game::pad_layout::{self as layout, Gesture, Held, PadAction, PadButton};
use nostalre_game::pad_wheel::{Outcome, WheelAction, WheelEnv, WheelItem, WheelNav};
use nostalre_game::targeting::{TargetClass, skill_target_class};
use nostalre_ui_component::hud::{PadHud, PadTarget, PadTargetKind};
use nostalre_ui_component::pad_glyph::PadStyle;

/// d44: the skills that lay a trap (a unit no character may stand next to)
fn is_trap(skill: SkillEnum) -> bool {
    matches!(
        skill,
        SkillEnum::HtSkidtrap
            | SkillEnum::HtLandmine
            | SkillEnum::HtAnklesnare
            | SkillEnum::HtShockwave
            | SkillEnum::HtSandman
            | SkillEnum::HtFlasher
            | SkillEnum::HtFreezingtrap
            | SkillEnum::HtBlastmine
            | SkillEnum::HtClaymoretrap
            | SkillEnum::HtTalkiebox
            | SkillEnum::RaElectricshocker
            | SkillEnum::RaClusterbomb
            | SkillEnum::RaMagentatrap
            | SkillEnum::RaCobalttrap
            | SkillEnum::RaMaizetrap
            | SkillEnum::RaVerduretrap
            | SkillEnum::RaFiringtrap
            | SkillEnum::RaIceboundtrap
    )
}

/// d44: a second A on the same window target within this is a double-click
const NAV_DOUBLE_TAP: std::time::Duration = std::time::Duration::from_millis(700);
/// d27b: R3 held this long opens the top target frame's breakdown (cl: the one hold time)
const R3_HOLD: std::time::Duration = layout::HOLD;
/// The ring's radius round a target's feet, cells
pub(crate) const RING_CELLS: f32 = 0.8;
/// Points round the ring
const RING_POINTS: usize = 40;
/// How far each kind is picked from, cells (straight-line)
const MONSTER_REACH: f32 = 11.0;
const NPC_REACH: f32 = 7.0;
const ITEM_REACH: f32 = 7.0;
/// A target locked with LB/RB is let go beyond this
const LOCK_KEEP: f32 = 15.0;
/// A target straight behind costs this many cells more than one straight ahead (90° off: half)
const ANGLE_COST: f32 = 6.0;
/// The angle's penalty grows to its full size over this many cells
const ANGLE_FULL_CELLS: f32 = 4.0;
/// An NPC or an item costs this many cells more than a monster as far (fighting comes first, as in Diablo 3)
const NPC_COST: f32 = 2.0;
const ITEM_COST: f32 = 0.5;
/// d57: another player, picked by LB / RB only (never by itself)
const PLAYER_COST: f32 = 2.5;
const PLAYER_REACH: f32 = 9.0;
/// Another target replaces the soft-locked one only when it costs this much less
const HYSTERESIS: f32 = 2.0;
/// d21: View held this long opens the wheel (cl: the one hold time)
const WHEEL_DELAY: std::time::Duration = layout::HOLD;
/// d37b: A in the world is ignored this long after an NPC dialog closed: the A that closed it (or one pressed again
/// as it closed) became an attack on the soft target, a Marin of poring_w01's OnTouch dialog
const AFTER_DIALOG: std::time::Duration = std::time::Duration::from_millis(700);
/// d37: a target given up on or cleared stays out of the automatic pick this long (seconds)
const DISMISS_SECS: f32 = 10.0;
/// d35: L3 held this long alone: the quest tracker peeks
const PEEK_HOLD: std::time::Duration = layout::HOLD;

/// cl: a console button as the layout registry names it
pub(crate) fn pad_button(b: Button) -> Option<PadButton> {
    Some(match b {
        Button::A => PadButton::A,
        Button::B => PadButton::B,
        Button::X => PadButton::X,
        Button::Y => PadButton::Y,
        Button::L1 => PadButton::LB,
        Button::R1 => PadButton::RB,
        Button::L2 => PadButton::LT,
        Button::R2 => PadButton::RT,
        Button::L3 => PadButton::L3,
        Button::R3 => PadButton::R3,
        Button::Start => PadButton::Menu,
        Button::Select => PadButton::View,
        Button::Up => PadButton::Up,
        Button::Right => PadButton::Right,
        Button::Down => PadButton::Down,
        Button::Left => PadButton::Left,
    })
}

/// d21: the reticle moves this fast at full tilt, at most this far from the player; a press shorter than AIM_TAP that
/// never moved it is a tap (cast on the target's cell)
const AIM_CELLS_PER_SEC: f32 = 9.0;
const AIM_MAX_CELLS: f32 = 9.0;
const AIM_TAP: std::time::Duration = std::time::Duration::from_millis(250);

/// d21: a ground skill being aimed
#[derive(Clone, Copy, Debug)]
pub(crate) struct Aim {
    skill: SkillEnum,
    level: i16,
    /// The button held (its release casts)
    button: Button,
    /// The reticle's cell (fractional while the stick moves it), and where it started
    at: (f32, f32),
    from: (f32, f32),
    since: std::time::Instant,
    moved: bool,
}

/// d21: half the side of a ground skill's area, cells (rAthena's splash: 0 one cell, 1 a 3x3...)
fn aim_half(skill: SkillEnum) -> i32 {
    match skill {
        SkillEnum::MgSafetywall => 0,
        SkillEnum::WzStormgust | SkillEnum::WzMeteor => 3,
        SkillEnum::WzVermilion => 5,
        SkillEnum::MgThunderstorm | SkillEnum::WzQuagmire | SkillEnum::WzHeavendrive => 2,
        _ => 1,
    }
}

/// The camera on the right stick: degrees a second at full tilt, wheel notches a second
const TURN_DEG_PER_SEC: f32 = 140.0;
const ZOOM_NOTCHES_PER_SEC: f32 = 7.0;
/// d23: LT + right stick up / down: degrees of tilt a second at full tilt
const TILT_DEG_PER_SEC: f32 = 45.0;

/// The hint line (LB RB target, View cursor, Menu) shows this long after the controller takes over, then fades
const HINT_SECS: f32 = 5.0;
/// d19: the target's plate sits this far over its head; a head this high when the sprite is not drawn yet; it eases
/// toward its place at this rate (1/s)
const PLATE_GAP: f32 = 6.0;
const PLATE_FALLBACK_HEAD: f32 = 70.0;
const PLATE_EASE: f32 = 14.0;
/// d19: a held direction in a menu: first repeat after NAV_DELAY, then every NAV_REPEAT
const NAV_DELAY: std::time::Duration = std::time::Duration::from_millis(380);
const NAV_REPEAT: std::time::Duration = std::time::Duration::from_millis(130);
const HINT_FADE: f32 = 1.5;

/// Window ids drawn with the HUD at all times (chat, hotbar, minimap, buffs, level-up pills, the HUD's own): not
/// "a window up" for B
const PERMANENT_WINDOWS: [(u32, u32); 6] = [(300, 399), (1300, 1399), (1600, 1699), (1900, 1999), (2710, 2799), (7000, 7099)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SoftKind {
    Monster,
    Npc,
    Item,
    /// d57: another player (not one to fight): only LB / RB pick it, while no monster is in reach; A opens its
    /// menu (Deal, Invite to Party...), or its shop when it keeps one
    Player,
}

impl SoftKind {
    /// fx1: the playtest action rules' order (`context_action::rank`): monsters, then items and NPCs, then players
    fn rank(self) -> u8 {
        use nostalre_game::context_action::{Act, rank};
        rank(match self {
            Self::Monster => Some(Act::Attack),
            Self::Item => Some(Act::PickUp),
            Self::Npc => Some(Act::Talk),
            Self::Player => None,
        })
    }

    /// fx1: on a tie in distance an item before an NPC (a pickup is instant; the next press talks)
    fn tie(self) -> u8 {
        u8::from(self != Self::Item)
    }

    fn hud(self) -> PadTargetKind {
        match self {
            Self::Monster => PadTargetKind::Monster,
            Self::Npc => PadTargetKind::Npc,
            Self::Item => PadTargetKind::Item,
            Self::Player => PadTargetKind::Player,
        }
    }
}

/// One thing the soft lock could pick
#[derive(Clone, Copy, Debug)]
struct Candidate {
    kind: SoftKind,
    id: u32,
    dist: f32,
    cost: f32,
    /// Its bearing from the player on the map, radians (anticlockwise, as on screen)
    bearing: f32,
    /// mG: where it stands (map cells)
    at: (f32, f32),
}

/// mG: the first lock: the nearest monster, else the nearest of anything
fn nearest_first(cands: &[Candidate]) -> Option<Candidate> {
    let near = |kind: Option<SoftKind>| {
        cands.iter().filter(|c| kind.is_none_or(|k| c.kind == k)).min_by(|a, b| a.dist.total_cmp(&b.dist)).copied()
    };
    near(Some(SoftKind::Monster)).or_else(|| near(None))
}

/// ca: what LB / RB cycle through, and from where. With a monster in reach only the monsters (a lock-on picks
/// enemies, as a console game's: in a fight it stepped onto the NPC beside the player, Server Settings, and A talked
/// to it); the cycle steps from the locked target, else from the one being attacked; with neither (the soft pick
/// only follows the stick) the first press locks the nearest monster, as mG meant
/// playtest (17 Nov, Windows): only while attacking — monsters merely nearby (Porings by the boat's captain) kept LB/RB
/// off every NPC, so a controller could not talk to them
fn cycle_pool(mut cands: Vec<Candidate>, locked: Option<(SoftKind, u32)>, attacking: Option<u32>) -> (Vec<Candidate>, Option<(SoftKind, u32)>) {
    if attacking.is_some() && cands.iter().any(|c| c.kind == SoftKind::Monster) {
        cands.retain(|c| c.kind == SoftKind::Monster);
    }
    let from = locked.or(attacking.map(|id| (SoftKind::Monster, id))).filter(|t| cands.iter().any(|c| (c.kind, c.id) == *t));
    (cands, from)
}

/// d20: a window's first focus: top left. d45: on its content (a row, a button), not on its title bar's small
/// buttons (the cart's minimize took the first A); ca: nor on the sheet's ✕ (`closes`), which overhangs the top and
/// so came first (the Quests window opened from the menu started on its ✕)
fn first_focus(targets: &[nostalre_ui::frame::PadTarget], closes: &std::collections::HashSet<u32>) -> Option<nostalre_ui::frame::PadTarget> {
    let first = |pool: &mut dyn Iterator<Item = nostalre_ui::frame::PadTarget>| {
        pool.min_by(|a, b| {
            let row = |t: &nostalre_ui::frame::PadTarget| (t.rect.y / 12.0).floor();
            row(a).total_cmp(&row(b)).then(a.rect.x.total_cmp(&b.rect.x))
        })
    };
    let content = |t: &nostalre_ui::frame::PadTarget| !closes.contains(&t.id);
    first(&mut targets.iter().copied().filter(|t| content(t) && t.rect.w.min(t.rect.h) >= 18.0))
        .or_else(|| first(&mut targets.iter().copied().filter(content)))
        .or_else(|| first(&mut targets.iter().copied()))
}

/// mG: the index of the next target across the screen from `at` (screen x `xs`, distances `dist`): to the right
/// (`right`) the nearest x beyond it, else round to the leftmost; to the left the mirror. Ties (the same x) go by
/// distance, then index
fn screen_step(xs: &[f32], dist: &[f32], at: usize, right: bool) -> usize {
    let sign = if right { 1.0 } else { -1.0 };
    let key = |i: usize| (xs[i] * sign, dist[i], i);
    let here = key(at);
    let later = (0..xs.len()).filter(|&i| i != at && key(i) > here).min_by(|&a, &b| key(a).partial_cmp(&key(b)).unwrap());
    later.or_else(|| (0..xs.len()).filter(|&i| i != at).min_by(|&a, &b| key(a).partial_cmp(&key(b)).unwrap())).unwrap_or(at)
}

/// The cost of a candidate `d` away (map cells, x/y) from a player facing `facing` (a unit vector)
fn cost(d: (f32, f32), facing: (f32, f32)) -> f32 {
    let dist = (d.0 * d.0 + d.1 * d.1).sqrt();
    if dist < 0.3 {
        return dist;
    }
    let cos = ((d.0 * facing.0 + d.1 * facing.1) / dist).clamp(-1.0, 1.0);
    // the angle matters less the nearer it is: a monster at the player's back is still the one to hit
    dist + ANGLE_COST * (1.0 - cos) / 2.0 * (dist / ANGLE_FULL_CELLS).min(1.0)
}

/// The console scheme's state between frames
impl ConsoleState {
    /// d27: the soft-locked monster (its matchup is asked each frame)
    pub(crate) fn soft_monster_id(&self) -> Option<u32> {
        match self.soft {
            Some((SoftKind::Monster, id)) => Some(id),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct ConsoleState {
    /// The controller last frame (its changes are this frame's presses)
    pub(crate) prev: PadSnapshot,
    pub(crate) virt: VirtualPad,
    pub(crate) connected: bool,
    pub(crate) kind: PadKind,
    pub(crate) soft: Option<(SoftKind, u32)>,
    /// Locked with LB/RB
    pub(crate) locked: Option<(SoftKind, u32)>,
    /// The way the player faces on the map (unit), for the soft lock
    facing: Option<(f32, f32)>,
    /// View toggled the free cursor on
    pub(crate) cursor_mode: bool,
    /// A and B presses sent as mouse buttons (their releases go as the mouse's too)
    pub(crate) mouse_presses: HashSet<Button>,
    /// The soft target last logged (NOSTALRE_TRACE)
    traced: Option<(SoftKind, u32)>,
    traced_windows: Vec<u32>,
    /// d21: View held since (its release: a tap toggles the cursor, after the wheel opened it picks)
    pub(crate) view_down: Option<std::time::Instant>,
    /// kg: a shoulder or trigger pressed while View was held in Items or storage (a sub-filter step): View's
    /// release is then no tap (no cursor)
    pub(crate) view_chord: bool,
    /// kg: the right stick's next scroll step in the glass item list
    pub(crate) list_scroll_at: Option<std::time::Instant>,
    pub(crate) wheel: bool,
    /// tw: the wheel up was opened by touch (Chat held): the touch HUD draws it and its fingers drive it
    pub(crate) wheel_touch: bool,
    /// tw: how long Chat's one-time hint has shown (seconds)
    pub(crate) wheel_hint_secs: f32,
    /// cl: the wheel's page, pointer and stickiness while it is up
    wheel_nav: WheelNav,
    /// cl: the gear set View + Left / Right last put on
    gear_at: Option<u8>,
    /// cl: the To bar picker's set (LB / RB step it; LT / LT+LB held still pick theirs)
    pub(crate) picker_set: u8,
    /// d21: a ground skill being aimed (held)
    pub(crate) aim: Option<Aim>,
    /// d20: L3 zoomed the map while held (its release is then no tap)
    pub(crate) l3_used: bool,
    /// d35: when L3 went down, and whether this hold already peeked the quest tracker
    pub(crate) l3_down: Option<std::time::Instant>,
    l3_peeked: bool,
    /// d27: R3 held since (a tap resets the camera on its release; held past R3_HOLD it opens or closes the target
    /// plate's matchup breakdown), whether the hold fired, and the plate open
    r3_down: Option<std::time::Instant>,
    r3_fired: bool,
    /// d27b: R3's hold asked for the top target frame's breakdown (taken by the HUD's input each frame)
    pub(crate) toggle_breakdown: bool,
    /// d21: the kept map zoom is applied (controller mode); undone when touch takes over
    pub(crate) zoom_applied: bool,
    /// d21: A/B were swapped last frame
    pub(crate) swapped: bool,
    /// d20: the set the diamond showed last frame, and when it changed
    pub(crate) last_set: u8,
    pub(crate) set_changed: Option<std::time::Instant>,
    /// d20: the generic focus in a window: (window, target id)
    focus: Option<(u32, u32)>,
    /// d44: the last A on a window's target, and when: a second A on the same target soon after is its double-click
    /// (storage withdraw, an item list's amount, the cart's moves: rows that act on a double-click or a drag)
    last_tap: Option<((u32, u32), std::time::Instant, nostalre_ui::rect::Rect)>,
    /// d19: the soft target as drawn last frame: id, feet on screen, head height; the plate's eased place
    anchor: Option<(u32, [f32; 2], f32)>,
    plate: Option<(u32, [f32; 2])>,
    /// d19: the direction repeating in a menu or window, and when it moves next
    nav: Option<(Button, std::time::Instant)>,
    /// When controller mode began (the hint line shows for a few seconds after)
    pub(crate) mode_since: Option<std::time::Instant>,
    /// d30: the host's start-in-controller-mode was applied
    pub(crate) launch_mode_done: bool,
    /// kbm: a desktop host's launch controls (mouse & keyboard) were applied, once the UI existed
    pub(crate) kbm_launch_done: bool,
    /// kbm: a touchscreen's real finger last landed (Windows may follow a finger with a mouse move of its own)
    pub(crate) finger_at: Option<std::time::Instant>,
    /// d37b: an NPC dialog was up last frame, and when the last one closed (A in the world waits `AFTER_DIALOG`)
    dialog_up: bool,
    dialog_closed: Option<std::time::Instant>,
    /// ux (cb conflict 6): a window, the menu or a dialog was up last frame, and when the last one went: B in the
    /// world waits `AFTER_DIALOG` (B mashed out of a window fired hotbar slot 3 once it was gone)
    ui_up: bool,
    ui_closed: Option<std::time::Instant>,
    /// d37b: entities typed Monster (by their job) that the map server says are no monster: NPCs with a monster's
    /// sprite. Kept here: the matchup's answers are dropped once nobody asks for them, and the pick then swapped
    /// between two of them every frame
    pub(crate) not_monsters: HashSet<u32>,
    /// d37: targets given up on (out of reach) or cleared (LB + RB), and since when: the automatic pick leaves
    /// them out for `DISMISS_SECS`
    dismissed: Vec<(u32, std::time::Instant)>,
    /// pH: a hotbar button pressed on an empty slot: (button, slot, since); held past SLOT_HOLD the slot picker opens
    slot_hold: Option<(Button, usize, std::time::Instant)>,
    /// mJ: Comfort's LT as a toggle: set 2 latched by a tap; LT down since, and whether this hold was used (a slot,
    /// a tilt) so its release is no tap
    pub(crate) lt_latched: bool,
    pub(crate) lt_down: Option<std::time::Instant>,
    pub(crate) lt_used: bool,
    /// mJ: the controller's physical buttons last frame, and those pressed while the map waited (kept from the game
    /// until let go)
    pub(crate) raw_buttons: u32,
    pub(crate) pad_swallow: u32,
}

/// pH: a button held this long on an empty hotbar slot opens the slot picker (cl: the one hold time)
const SLOT_HOLD: std::time::Duration = layout::HOLD;

impl App {
    /// Whether the console scheme reads the controller (iOS)
    pub(crate) fn console_scheme(&self) -> bool {
        nostalre_resources::platform::handheld()
    }

    /// The things in reach the soft lock could pick, with their costs
    fn soft_candidates(&self) -> Vec<Candidate> {
        self.soft_candidates_with(false)
    }

    /// d57: with `players`, other players (not ones to fight) too: LB / RB's cycle while no monster is in reach
    fn soft_candidates_with(&self, players: bool) -> Vec<Candidate> {
        let entities = &self.game.world.entities;
        let Some(player) = entities.player() else {
            return Vec::new();
        };
        let me = player.movement.position();
        let facing = self.console().facing.unwrap_or((0.0, 1.0));
        let mut out = Vec::new();
        let mut push = |kind, id, at: (f32, f32), reach: f32| {
            let d = (at.0 - me.0, at.1 - me.1);
            let dist = (d.0 * d.0 + d.1 * d.1).sqrt();
            if dist <= reach {
                let extra = match kind {
                    SoftKind::Monster => 0.0,
                    SoftKind::Npc => NPC_COST,
                    SoftKind::Item => ITEM_COST,
                    SoftKind::Player => PLAYER_COST,
                };
                out.push(Candidate { kind, id, dist, cost: cost(d, facing) + extra, bearing: d.1.atan2(d.0), at });
            }
        };
        for e in entities.iter() {
            if Some(e.id) == entities.player_id() || nostalre_game::sprite_path::is_hidden(e.effect_state) {
                continue;
            }
            match e.entity_type {
                // d37b: an NPC drawn with a monster's sprite (job 1000+: poring_w01's "Deviling Side Marin"s) is
                // typed Monster; once the map server says it is no monster (matchup status 2) it is picked as an
                // NPC: no HP plate, NPC reach and cost. Picked as monsters, two of them side by side swapped the
                // ring and the plate back and forth (a playtester's "flicker")
                EntityType::Monster
                    if !e.is_pet
                        && e.is_alive()
                        && (e.server_npc || self.console().not_monsters.contains(&e.id)) =>
                {
                    push(SoftKind::Npc, e.id, e.movement.position(), NPC_REACH)
                }
                EntityType::Monster if !e.is_pet && e.is_alive() => push(SoftKind::Monster, e.id, e.movement.position(), MONSTER_REACH),
                EntityType::Npc if !nostalre_game::sprite_path::is_undrawn_actor(e.job) => {
                    push(SoftKind::Npc, e.id, e.movement.position(), NPC_REACH)
                }
                EntityType::Player
                    if players
                        && e.is_alive()
                        && !nostalre_game::targeting::can_attack(e, &self.game.session.map_properties, entities.player_id()) =>
                {
                    push(SoftKind::Player, e.id, e.movement.position(), PLAYER_REACH)
                }
                _ => {}
            }
        }
        for item in self.game.world.floor_items.values() {
            push(SoftKind::Item, item.id, (item.x as f32, item.y as f32), ITEM_REACH);
        }
        // fx1 (the playtest action rules, as by touch): monsters first (by their cost: near and ahead); then items and
        // NPCs by distance, an item first on a tie; other players last
        out.sort_by(|a, b| {
            let (ra, rb) = (a.kind.rank(), b.kind.rank());
            ra.cmp(&rb)
                .then_with(|| if ra == 1 { a.dist.round().total_cmp(&b.dist.round()).then(a.kind.tie().cmp(&b.kind.tie())) } else { a.cost.total_cmp(&b.cost) })
                .then(a.id.cmp(&b.id))
        });
        out
    }

    pub(crate) fn console(&self) -> &ConsoleState {
        &self.gamepad.console
    }

    /// Once a frame in the game: the way the player faces, then the soft-locked target
    pub(crate) fn update_soft_target(&mut self) {
        let in_game = self.game.session.app_state == AppState::InGame;
        let dialog = self.windows.npc_dialog.dialog.is_open();
        // d38d: only a living one (a dead monster's answer is "no such monster" too: s91's Pupa was picked as an NPC)
        if let Some(id) = self.gamepad.console.soft_monster_id()
            && self.game.world.entities.get(id).is_some_and(|e| e.is_alive() && !e.is_fading())
            && self.game.character.matchup.last(id).is_some_and(|m| m.status == 2)
            && self.gamepad.console.not_monsters.insert(id)
        {
            tracing::info!("pad: {id} is no monster (the map server): picked as an NPC");
        }
        if std::mem::replace(&mut self.gamepad.console.dialog_up, dialog) && !dialog {
            self.gamepad.console.dialog_closed = Some(std::time::Instant::now());
        }
        let ui_up = dialog
            || self.windows.menu.is_open()
            || self.windows.npc_shop.shop.is_open()
            || self.world_map_up()
            || self.storage_glass_up()
            || self.item_list_glass_up()
            || !self.open_windows().is_empty();
        if std::mem::replace(&mut self.gamepad.console.ui_up, ui_up) && !ui_up {
            self.gamepad.console.ui_closed = Some(std::time::Instant::now());
        }
        let Some(player) = self.game.world.entities.player().filter(|_| in_game) else {
            self.gamepad.console.soft = None;
            self.gamepad.console.locked = None;
            return;
        };
        // the stick's way, else the walk's way
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw);
        let stick = self.gamepad.left_stick();
        let facing = if stick != (0.0, 0.0) {
            Some(super::gamepad::map_direction(stick, yaw))
        } else if player.movement.is_moving() {
            let (x, y) = player.movement.position();
            let (nx, ny) = player.movement.next_node();
            let d = (nx as f32 - x, ny as f32 - y);
            let n = (d.0 * d.0 + d.1 * d.1).sqrt();
            (n > 0.05).then(|| (d.0 / n, d.1 / n))
        } else {
            None
        };
        if let Some(f) = facing {
            self.gamepad.console.facing = Some(f);
        } else if self.gamepad.console.facing.is_none() {
            // up the screen at the start
            self.gamepad.console.facing = Some(super::gamepad::map_direction((0.0, -1.0), yaw));
        }

        let cands = self.soft_candidates();
        let find = |t: (SoftKind, u32)| cands.iter().find(|c| (c.kind, c.id) == t).copied();
        let console = &mut self.gamepad.console;
        console.locked = console.locked.filter(|&t| {
            // a locked monster, NPC or item is kept further than it is picked
            find(t).is_some() || self.game.world.entities.get(t.1).is_some_and(|e| {
                let (x, y) = e.movement.position();
                let me = player.movement.position();
                ((x - me.0).powi(2) + (y - me.1).powi(2)).sqrt() <= LOCK_KEEP && e.is_alive()
            })
        });
        let attacking = self
            .game
            .combat
            .attack_target_id
            .filter(|&id| find((SoftKind::Monster, id)).is_some())
            .map(|id| (SoftKind::Monster, id));
        // d37: a target given up on or cleared is not picked again by itself for a while (LB/RB still can)
        console.dismissed.retain(|(_, at)| at.elapsed().as_secs_f32() < DISMISS_SECS);
        let gone: Vec<u32> = console.dismissed.iter().map(|&(d, _)| d).collect();
        let dismissed = |id: u32| gone.contains(&id);
        let best = cands.iter().find(|c| !dismissed(c.id)).copied();
        let current = console.soft.and_then(find).filter(|c| !dismissed(c.id));
        let auto = match (current, best) {
            // fx1: a monster coming into reach takes over from an item or NPC at once; among items and NPCs the rule's
            // pick (nearest, an item on a tie)
            (Some(c), Some(b)) if b.kind.rank() < c.kind.rank() || (b.kind.rank() == 1 && c.kind.rank() == 1) => Some((b.kind, b.id)),
            (Some(c), Some(b)) if b.cost + HYSTERESIS < c.cost => Some((b.kind, b.id)),
            (Some(c), _) => Some((c.kind, c.id)),
            (None, b) => b.map(|b| (b.kind, b.id)),
        };
        console.soft = console.locked.or(attacking).or(auto);
        let soft = console.soft;
        if crate::script::trace() && soft != console.traced {
            console.traced = soft;
            let c = soft.and_then(find);
            tracing::info!(
                "trace: pad soft target {:?} ({} candidates, {:.1} cells, cost {:.1}, locked {})",
                soft,
                cands.len(),
                c.map_or(-1.0, |c| c.dist),
                c.map_or(-1.0, |c| c.cost),
                console.locked.is_some()
            );
        }
        // its name, as a hover asks for it
        if let Some((kind, id)) = soft
            && kind != SoftKind::Item
            && let Some(e) = self.game.world.entities.get_mut(id)
            && !e.name_requested
        {
            e.name_requested = true;
            self.channel
                .send_packet(nostalre_network::build_reqname_packet(id, self.active_packetver));
        }
    }

    /// LB (-1) or RB (+1): the previous or next target by cost, locked
    pub(crate) fn cycle_soft_target(&mut self, step: i32) {
        let mut cands = self.soft_candidates();
        // d57: no monster in reach: other players join the cycle (a controller had no way to their menu: trade,
        // party invite, their shop)
        if !cands.iter().any(|c| c.kind == SoftKind::Monster) {
            cands = self.soft_candidates_with(true);
        }
        let (cands, current) = cycle_pool(cands, self.gamepad.console.locked, self.game.combat.attack_target_id);
        if cands.is_empty() {
            return;
        }
        let from = current.and_then(|t| cands.iter().find(|c| (c.kind, c.id) == t));
        // mG: across the screen from the current one (RB right, LB left, wrapping); the first press: the nearest
        let on_screen: Option<Vec<f32>> = cands.iter().map(|c| self.ground_on_screen(c.at.0 + 0.5, c.at.1 + 0.5).map(|p| p.0)).collect();
        let pick = match (from, on_screen) {
            (None, _) => nearest_first(&cands),
            (Some(f), Some(xs)) if cands.len() > 1 => {
                let at = cands.iter().position(|c| (c.kind, c.id) == (f.kind, f.id)).unwrap_or(0);
                Some(cands[screen_step(&xs, &cands.iter().map(|c| c.dist).collect::<Vec<_>>(), at, step > 0)])
            }
            // round the player: RB clockwise, LB anticlockwise, from the current target's bearing (an order by cost
            // would shuffle as the monsters move)
            (Some(f), None) if cands.len() > 1 => {
                let tau = std::f32::consts::TAU;
                cands
                    .iter()
                    .filter(|c| (c.kind, c.id) != (f.kind, f.id))
                    .min_by(|a, b| {
                        let turn = |c: &Candidate| {
                            let d = if step > 0 { f.bearing - c.bearing } else { c.bearing - f.bearing };
                            let d = d.rem_euclid(tau);
                            if d < 1e-4 { tau } else { d }
                        };
                        turn(a).total_cmp(&turn(b)).then(a.dist.total_cmp(&b.dist))
                    })
                    .copied()
            }
            (Some(f), _) => Some(*f),
        };
        let Some(pick) = pick.map(|c| (c.kind, c.id)) else {
            return;
        };
        self.gamepad.console.locked = Some(pick);
        self.gamepad.console.soft = Some(pick);
        if crate::script::trace() {
            tracing::info!("trace: pad target cycled {} to {pick:?} ({} candidates)", if step > 0 { "clockwise" } else { "anticlockwise" }, cands.len());
        }
    }

    /// d37: `id` out of the automatic pick for a while (given up on, or cleared); the lock on it goes too
    pub(crate) fn dismiss_soft_target(&mut self, id: u32) {
        let console = &mut self.gamepad.console;
        console.dismissed.retain(|&(d, _)| d != id);
        console.dismissed.push((id, std::time::Instant::now()));
        if console.locked.is_some_and(|(_, l)| l == id) {
            console.locked = None;
        }
        if console.soft.is_some_and(|(_, s)| s == id) {
            console.soft = None;
        }
    }

    /// d37: the controller's explicit clear (LB + RB): the soft or locked target is let go and left out of the
    /// automatic pick for a while; an attack, a walk to a target or an item, a pending cast's walk all stop
    pub(crate) fn clear_targets(&mut self, why: &str) {
        let soft = self.gamepad.console.soft.map(|(_, id)| id);
        let attacking = self.game.combat.attack_target_id;
        self.cancel_move_intents();
        for id in [soft, attacking].into_iter().flatten() {
            self.dismiss_soft_target(id);
        }
        self.gamepad.console.locked = None;
        self.gamepad.crosshair = None;
        tracing::info!("pad: target cleared ({why}; was {soft:?}, attacking {attacking:?})");
    }

    /// A in the world: the soft-locked target's action
    pub(crate) fn soft_target_action(&mut self) {
        // d44: a pick waiting (taming, a skill's target) takes A first
        if self.pad_modal_a() {
            return;
        }
        let Some((kind, id)) = self.gamepad.console.soft else {
            return;
        };
        if crate::script::trace() {
            tracing::info!("trace: pad A on {kind:?} {id}");
        }
        // d37: an NPC drawn with a monster's sprite (job 1000+, so the client takes it for a monster: Poring War's
        // "Deviling Side Marin" in poring_w01's stands): the map server says it is no monster (matchup status 2):
        // A talks to it, as a click on an NPC does, instead of an attack that can never land
        let kind = if kind == SoftKind::Monster
            && (self.gamepad.console.not_monsters.contains(&id)
                || self.game.character.matchup.last(id).is_some_and(|m| m.status == 2))
        {
            SoftKind::Npc
        } else {
            kind
        };
        match kind {
            SoftKind::Monster => {
                if self.game.combat.attack_target_id != Some(id) {
                    self.stop_attacking();
                }
                self.initiate_attack(id);
            }
            SoftKind::Npc => {
                self.stop_attacking();
                self.channel
                    .send_packet(nostalre_network::sender::build_contact_npc_packet(id, self.active_packetver));
                self.talk_sent(id);
            }
            SoftKind::Item => {
                // fx1 (playtest rule 4): every item in reach in one press, this one first
                self.touch_act_on_pickup(id);
            }
            SoftKind::Player => {
                self.stop_attacking();
                // the menu by the player's plate (where its name shows), as a tap on it puts it by the finger
                let at = self.gamepad.console.plate.filter(|(pid, _)| *pid == id).map(|(_, p)| (p[0], p[1] + PLATE_GAP));
                let at = at.or_else(|| {
                    let e = self.game.world.entities.get(id)?;
                    let (x, y) = e.movement.position();
                    self.ground_on_screen(x + 0.5, y + 0.5)
                });
                tracing::info!("pad: A on player {id}: its menu");
                self.open_player_action(id, at);
            }
        }
    }

    /// d21: A and B swapped: the setting, else the controller's convention (Nintendo's confirm is its right button)
    pub(crate) fn swap_ab(&self) -> bool {
        self.config.ios_pad_swap_ab.unwrap_or(self.gamepad.console.kind == PadKind::Nintendo)
    }

    /// d21: the controller rumbles `kind` (while controller mode is on, Vibration is on and the controller can)
    /// mG: scaled by Settings › Gameplay › Haptics; in touch play the phone taps for the ones that have one
    pub(crate) fn pad_rumble(&mut self, kind: super::pad::PadHaptic) {
        self.feel_haptic(kind);
    }

    /// A hotbar slot from the controller: an item is used, a skill cast at the soft-locked target (a support skill
    /// on the player; a ground skill on the target's cell, or three cells ahead without one)
    pub(crate) fn fire_slot(&mut self, slot: usize, event_loop: &ActiveEventLoop, button: Option<Button>) {
        let mut events = Vec::new();
        self.windows.hotkey_bar.execute_slot(
            slot,
            &self.game.character,
            self.game.data_table.skill_use_level.as_ref(),
            &mut events,
        );
        if crate::script::trace() {
            tracing::info!("trace: pad slot {slot} ({} events)", events.len());
        }
        self.handle_ui_events(events, event_loop);
        self.pad_resolve_pending(button);
    }

    /// d44: controller mode without the cursor: the world takes the controller's A, not a mouse
    pub(crate) fn pad_mode_active(&self) -> bool {
        self.console_scheme()
            && self.ui_context.as_ref().is_some_and(|c| c.pad_labels)
            && !self.gamepad.console.cursor_mode
    }

    /// d45: the soft-locked monster (the Companions page's "Attack my target")
    pub(crate) fn pad_soft_monster(&self) -> Option<u32> {
        self.pad_monster()
    }

    /// The monster an attack skill goes at: the soft-locked one, else the best monster in reach
    fn pad_monster(&self) -> Option<u32> {
        let soft = self.gamepad.console.soft;
        soft.filter(|(k, _)| *k == SoftKind::Monster)
            .or_else(|| {
                self.soft_candidates().into_iter().find(|c| c.kind == SoftKind::Monster).map(|c| (c.kind, c.id))
            })
            .map(|(_, id)| id)
    }

    /// The cell a ground skill goes on without aiming: the target's, else two cells ahead
    fn pad_ground_cell(&self) -> Option<(u16, u16)> {
        // a monster's cell (an NPC or an item soft-locked is no place for a ground skill), else ahead
        let target = self.pad_monster();
        target.and_then(|id| self.game.world.entities.get(id).map(|e| e.movement.cell_position())).or_else(|| {
            let p = self.game.world.entities.player()?;
            let (x, y) = p.movement.cell_position();
            let f = self.gamepad.console.facing.unwrap_or((0.0, 1.0));
            // d44: three whole cells away: rAthena refuses a trap with a character within its range of it
            // (skill_nofootset; two cells, or a diagonal rounded to one, failed with no reason given)
            let m = f.0.abs().max(f.1.abs()).max(0.001);
            let f = (f.0 / m, f.1 / m);
            Some(((x as f32 + 3.0 * f.0).round().max(0.0) as u16, (y as f32 + 3.0 * f.1).round().max(0.0) as u16))
        })
    }

    /// d44: where a trap is laid: rAthena refuses one with a character (the player, a monster) within a cell of it
    /// (skill_nofootset), so not on the monster's cell: two cells short of it, on the way from the player (it walks
    /// in); without one, three cells ahead
    fn pad_trap_cell(&self) -> Option<(u16, u16)> {
        let p = self.game.world.entities.player()?;
        let (px, py) = p.movement.cell_position();
        let Some((mx, my)) = self.pad_monster().and_then(|id| self.game.world.entities.get(id)).map(|e| e.movement.cell_position())
        else {
            return self.pad_ground_cell();
        };
        let (dx, dy) = (px as f32 - mx as f32, py as f32 - my as f32);
        let m = dx.abs().max(dy.abs());
        if m < 5.0 {
            // too close to lay one between: three cells ahead, away from it
            return self.pad_ground_cell_away(dx, dy);
        }
        let (ux, uy) = (dx / m, dy / m);
        Some(((mx as f32 + 2.0 * ux).round().max(0.0) as u16, (my as f32 + 2.0 * uy).round().max(0.0) as u16))
    }

    fn pad_ground_cell_away(&self, dx: f32, dy: f32) -> Option<(u16, u16)> {
        let p = self.game.world.entities.player()?;
        let (x, y) = p.movement.cell_position();
        let m = dx.abs().max(dy.abs()).max(0.001);
        let (ux, uy) = (dx / m, dy / m);
        Some(((x as f32 + 3.0 * ux).round().max(0.0) as u16, (y as f32 + 3.0 * uy).round().max(0.0) as u16))
    }

    /// d44: the trap a trap skill (Remove Trap, Spring Trap) goes at: the nearest to the player
    fn pad_trap(&self) -> Option<u32> {
        let p = self.game.world.entities.player()?;
        let (x, y) = p.movement.cell_position();
        self.game
            .world
            .trap_units
            .iter()
            .map(|(&id, t)| {
                let (dx, dy) = (i32::from(t.cell.0) - x as i32, i32::from(t.cell.1) - y as i32);
                (dx.abs().max(dy.abs()), id)
            })
            .min()
            .map(|(_, id)| id)
    }

    /// d44: a skill waiting for its target (a hotbar slot's, an item's or Abracadabra's ZC_AUTORUN_SKILL, a
    /// companion's) gets it the controller's way: an attack skill the soft-locked monster, a support skill the
    /// player, a ground skill the target's cell (aimed while `button` is held), a trap skill the nearest trap.
    /// Returns whether something was waiting.
    pub(crate) fn pad_resolve_pending(&mut self, button: Option<Button>) -> bool {
        if let Some(pending) = self.game.pending_casts.pending_companion_skill.take() {
            self.pad_resolve_companion(pending);
            return true;
        }
        let Some(pending) = self.game.pending_casts.pending_skill_target.take() else {
            return false;
        };
        let player = self.game.world.entities.player_id();
        // le: a stale walk-then-cast goes before this one, not after: cleared after the match it dropped the one
        // cast_skill_on_unit had just set for a target out of reach, so the walk ended in a plain blow (Bash on a
        // Poring a few cells off never landed: mG-a, le-a)
        self.game.pending_casts.pending_skill = None;
        self.game.pending_casts.pending_skill_level = None;
        match pending {
            PendingSkillTarget::Entity { skill, level } => {
                let support = self
                    .game
                    .resolve_cast_skill(skill)
                    .is_some_and(|(kind, _)| skill_target_class(kind) == TargetClass::Supportive);
                let target = if support { player } else { self.pad_monster() };
                match target {
                    Some(id) => {
                        if crate::script::trace() {
                            tracing::info!("trace: pad cast {skill:?} {level} on {id}");
                        }
                        self.cast_skill_on_unit(skill, level, id);
                        self.pad_rumble(super::pad::PadHaptic::Cast);
                    }
                    None => self.pad_no_target(skill),
                }
            }
            PendingSkillTarget::Ground { skill, level } => {
                let cell = if is_trap(skill) { self.pad_trap_cell() } else { self.pad_ground_cell() };
                if let (Some((x, y)), Some(button)) = (cell, button) {
                    // d21: held, it aims: a reticle on that cell the right stick moves; let go casts there (a quick
                    // tap casts on the target's cell as before), B cancels
                    self.gamepad.console.aim = Some(Aim {
                        skill,
                        level,
                        button,
                        at: (x as f32, y as f32),
                        from: (x as f32, y as f32),
                        since: std::time::Instant::now(),
                        moved: false,
                    });
                    if crate::script::trace() {
                        tracing::info!("trace: pad aim {skill:?} {level} from cell {x},{y}");
                    }
                } else if let Some((x, y)) = cell {
                    if crate::script::trace() {
                        tracing::info!("trace: pad cast {skill:?} {level} on cell {x},{y}");
                    }
                    self.cast_skill_on_cell(skill, level, x as i16, y as i16);
                    self.pad_rumble(super::pad::PadHaptic::Cast);
                }
            }
            PendingSkillTarget::SkillUnit { skill, level } => match self.pad_trap() {
                Some(unit_id) => {
                    if crate::script::trace() {
                        tracing::info!("trace: pad cast {skill:?} {level} on trap {unit_id}");
                    }
                    self.cast_skill_on_trap(skill, level, unit_id);
                    self.pad_rumble(super::pad::PadHaptic::Cast);
                }
                None => self.pad_no_target(skill),
            },
        }
        true
    }

    /// d44: a homunculus' or mercenary's skill waiting for its target, from the controller
    fn pad_resolve_companion(&mut self, pending: nostalre_game::cursor::PendingCompanionSkill) {
        use nostalre_game::companion::OwnerCommand;
        use nostalre_game::cursor::CompanionSkillTarget;
        let (skill, level) = (pending.skill, pending.level);
        let target = match pending.target {
            CompanionSkillTarget::Entity => {
                let support = self
                    .game
                    .resolve_cast_skill(skill)
                    .is_some_and(|(kind, _)| skill_target_class(kind) == TargetClass::Supportive);
                if support { self.game.world.entities.player_id() } else { self.pad_monster() }
            }
            CompanionSkillTarget::SkillUnit => self.pad_trap(),
            CompanionSkillTarget::Ground => {
                if let Some((x, y)) = self.pad_ground_cell() {
                    self.push_owner_command_to(
                        pending.is_mercenary,
                        OwnerCommand::skill_area(skill.id() as u16, level as u8, i32::from(x), i32::from(y)),
                        false,
                    );
                    self.pad_rumble(super::pad::PadHaptic::Cast);
                } else {
                    self.pad_no_target(skill);
                }
                return;
            }
        };
        match target {
            Some(id) => {
                if crate::script::trace() {
                    tracing::info!("trace: pad companion cast {skill:?} {level} on {id}");
                }
                self.push_owner_command_to(
                    pending.is_mercenary,
                    OwnerCommand::skill_object(skill.id() as u16, level as u8, id),
                    false,
                );
                self.pad_rumble(super::pad::PadHaptic::Cast);
            }
            None => self.pad_no_target(skill),
        }
    }

    /// d44: A in the world while something modal waits for a pick: the pet capture roulette (A tries), taming
    /// armed by ZC_START_CAPTURE (A picks the soft-locked monster), a skill waiting for its target. Returns
    /// whether A was used.
    fn pad_modal_a(&mut self) -> bool {
        if self.game.companions.pet_roulette.is_some() {
            if crate::script::trace() {
                tracing::info!("trace: pad A on the taming roulette");
            }
            return self.try_pet_modal_click();
        }
        if self.game.companions.capture_targeting {
            let pet = self.game.companions.pet.gid;
            let monster = self.pad_monster().filter(|&id| {
                pet != Some(id)
                    && self.game.world.entities.get(id).is_some_and(|e| {
                        e.entity_type == nostalre_game::entity::EntityType::Monster && !e.is_pet && !e.server_npc
                    })
            });
            match monster {
                Some(id) => {
                    if crate::script::trace() {
                        tracing::info!("trace: pad tame {id}");
                    }
                    self.open_capture_roulette(id);
                }
                None => self.notice_line("No monster in reach to tame"),
            }
            return true;
        }
        self.pad_resolve_pending(None)
    }

    /// pH: a hotbar button went down on `slot`: an empty one starts the hold that opens the slot picker
    fn note_slot_hold(&mut self, button: Button, slot: usize) {
        let empty = self.game.character.hotkeys.get_slot(slot) == nostalre_game::hotkey::HotkeySlotContent::Empty;
        self.gamepad.console.slot_hold = empty.then(|| (button, slot, std::time::Instant::now()));
    }

    /// pH: the hold on an empty slot: let go, nothing; held past SLOT_HOLD (no window up), the slot picker
    fn slot_hold_frame(&mut self) {
        let Some((button, slot, since)) = self.gamepad.console.slot_hold else {
            return;
        };
        if !self.gamepad.held(button) || self.pad_window_up() || self.windows.npc_dialog.dialog.is_open() {
            self.gamepad.console.slot_hold = None;
        } else if since.elapsed() >= SLOT_HOLD {
            self.gamepad.console.slot_hold = None;
            tracing::info!("pad: {button:?} held on empty slot {slot}: the slot picker");
            self.open_slot_picker(slot);
            // a held D-pad arm does not run on down the list
            self.gamepad.console.nav = Some((button, std::time::Instant::now() + std::time::Duration::from_secs(3600)));
        }
    }

    /// d21: View held past WHEEL_DELAY: the wheel opens; while it is open the right stick picks a slice
    pub(crate) fn wheel_frame(&mut self) {
        self.slot_hold_frame();
        // mJ: LT's tap latches its set (Toggle)
        self.lt_toggle_frame();
        // d27b: R3 held: the top target frame's breakdown opens (or closes)
        let c = &mut self.gamepad.console;
        if !c.r3_fired && c.r3_down.is_some_and(|t| t.elapsed() >= R3_HOLD) {
            c.r3_fired = true;
            c.toggle_breakdown = true;
            tracing::info!("pad: R3 held: the target frame's breakdown toggled");
        }
        // d35: L3 held alone (no map zoom) PEEK_HOLD: the quest tracker peeks; its release is then not a tap (map)
        let c = &self.gamepad.console;
        if !c.l3_peeked
            && !c.l3_used
            && c.l3_down.is_some_and(|t| t.elapsed() >= PEEK_HOLD)
            && self.gamepad.held(Button::L3)
            && !self.windows.menu.is_open()
        {
            self.gamepad.console.l3_peeked = true;
            self.gamepad.console.l3_used = true;
            // mJ: as a toggle (Settings › Comfort), shown until the next long press
            self.quest_peek_press();
        }
        // kg: View held in Items or storage: the sub-filter chip row lit, LT/RT (LB/RB) step it
        let sub_held = self.gamepad.console.view_down.is_some() && (self.windows.menu.is_open() || self.storage_glass_up());
        self.with_ui_pub(|ui| ui.pad_sub_held = sub_held);
        let c = &self.gamepad.console;
        if !c.wheel && c.view_down.is_some_and(|t| t.elapsed() >= WHEEL_DELAY) && !self.windows.menu.is_open() && !self.storage_glass_up() {
            self.open_wheel();
        }
        if !self.gamepad.console.wheel {
            return;
        }
        // cl: a window, the menu or a dialog came up over it: it closes
        if self.windows.menu.is_open() || self.windows.npc_dialog.dialog.is_open() || self.windows.chat_window.is_active() {
            self.close_wheel("a window came up");
            return;
        }
        let (x, y) = self.gamepad.right_stick();
        let n = self.wheel_shown_len();
        self.gamepad.console.wheel_nav.point(x, y, n);
    }

    /// cl: the wheel opens on its root
    fn open_wheel(&mut self) {
        self.load_loadouts();
        self.gamepad.console.wheel = true;
        self.gamepad.console.wheel_touch = false;
        self.gamepad.console.wheel_nav = WheelNav::new();
        if crate::script::trace() {
            tracing::info!("trace: pad wheel open");
        }
    }

    pub(crate) fn close_wheel(&mut self, why: &str) {
        let touch = std::mem::take(&mut self.gamepad.console.wheel_touch);
        if touch && self.gamepad.console.wheel {
            tracing::info!("touch: wheel closed ({why})");
        }
        if std::mem::take(&mut self.gamepad.console.wheel) {
            self.gamepad.console.wheel_nav = WheelNav::new();
            if crate::script::trace() {
                tracing::info!("trace: pad wheel closed ({why})");
            }
        }
    }

    /// tw: the wheel by touch. Chat held (the touch HUD's medallion, the portrait deck's button) opens it, sticky;
    /// the HUD turns the fingers on it into events (`touch_wheel.rs`): the pointer, a pick, Back, Close, a page
    pub(crate) fn touch_wheel_frame(&mut self, event_loop: &ActiveEventLoop, dt: f32) {
        use nostalre_game::touch_wheel::TouchWheelEvent as E;
        let opened = self.windows.hud.take_wheel_opened();
        let events = self.windows.hud.take_wheel_events();
        let in_game = self.game.session.app_state == AppState::InGame;
        let blocked = self.windows.menu.is_open() || self.windows.npc_dialog.dialog.is_open() || self.windows.chat_window.is_active();
        // Chat's one-time hint: thirty seconds of touch play, then never again (nor once the wheel was opened by touch)
        let touch_hud = in_game && !blocked && !self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        // d60j: no hint landscape (the wheel is the rail's More); the upright deck keeps the hold and its hint
        let upright = self.ui_context.as_ref().is_some_and(|c| c.screen_height > c.screen_width);
        let hint = upright && touch_hud && !self.config.touch_wheel_hint_seen && !self.gamepad.console.wheel;
        self.windows.hud.input.wheel_hint = hint;
        if hint {
            self.gamepad.console.wheel_hint_secs += dt;
            if self.gamepad.console.wheel_hint_secs >= 30.0 {
                self.config.touch_wheel_hint_seen = true;
                self.save_config_soon();
                tracing::info!("touch: the wheel's hint shown (once)");
            }
        }
        if opened && in_game && !blocked {
            self.open_wheel();
            self.gamepad.console.wheel_touch = true;
            self.gamepad.console.wheel_nav.sticky = true;
            tracing::info!("touch: wheel opened (the Menu button, or Chat held upright)");
            self.wheel_tick("open");
            if !self.config.touch_wheel_hint_seen {
                self.config.touch_wheel_hint_seen = true;
                self.save_config_soon();
            }
        }
        if self.gamepad.console.wheel && self.gamepad.console.wheel_touch && (!in_game || blocked) {
            self.close_wheel("a window came up");
        }
        if !(self.gamepad.console.wheel && self.gamepad.console.wheel_touch) {
            self.windows.hud.input.touch_wheel = None;
            return;
        }
        for e in events {
            if crate::script::trace() {
                tracing::info!("trace: touch wheel {e:?} ({})", self.gamepad.console.wheel_nav.path());
            }
            let env = self.wheel_env();
            match e {
                E::Point(p) => self.gamepad.console.wheel_nav.picked = p,
                E::Pick(i) => {
                    self.gamepad.console.wheel_nav.picked = Some(i);
                    self.wheel_activate(event_loop);
                }
                E::Slid(i) => {
                    self.wheel_tick("slide picked");
                    self.gamepad.console.wheel_nav.picked = Some(i);
                    self.wheel_activate(event_loop);
                }
                E::Back => {
                    if !self.gamepad.console.wheel_nav.back(&env) {
                        self.close_wheel("the middle at the root");
                    }
                }
                E::Close => self.close_wheel("let go or tapped outside"),
                E::Page(by) => {
                    self.gamepad.console.wheel_nav.turn_page(by, &env);
                    let nav = &self.gamepad.console.wheel_nav;
                    tracing::info!("touch: wheel page {} / {} ({})", nav.page() + 1, nav.pages(&env), nav.path());
                }
                E::Stay => tracing::info!("touch: wheel stays up (let go without a slide)"),
            }
            if !self.gamepad.console.wheel {
                break;
            }
        }
        self.windows.hud.input.touch_wheel = if self.gamepad.console.wheel { self.wheel_view() } else { None };
    }

    /// tw: a light haptic tick on the touch wheel (it opened, a slide picked), as strong as Settings › Gameplay ›
    /// Haptics; Off: none
    fn wheel_tick(&mut self, why: &str) {
        let scale = self.config.combat_feel.haptic_scale();
        tracing::info!("touch: wheel haptic tick ({why}){}", if scale > 0.0 { "" } else { ": off (Haptics Off)" });
        if scale > 0.0 {
            self.feel_haptic(super::pad::PadHaptic::Tick);
        }
    }

    fn wheel_shown_len(&self) -> usize {
        self.gamepad.console.wheel_nav.shown(&self.wheel_env()).len()
    }

    /// cl: what the wheel's pages depend on now
    fn wheel_env(&self) -> WheelEnv {
        let c = &self.game.character;
        let gear = (0..nostalre_game::loadout::SETS).map(|i| c.loadouts.get(i).map(|l| l.name.clone())).collect();
        let slots = layout::extra_slots()
            .into_iter()
            .map(|s| {
                let content = c.hotkeys.get_slot(s);
                let name = match content {
                    nostalre_game::hotkey::HotkeySlotContent::Item { item_id } => {
                        c.inventory.find_by_item_id(item_id).map(|i| i.name.clone()).unwrap_or_default()
                    }
                    nostalre_game::hotkey::HotkeySlotContent::Skill { skill, .. } => {
                        self.game.data_table.skill_name_for(skill).to_string()
                    }
                    nostalre_game::hotkey::HotkeySlotContent::Empty => String::new(),
                };
                (s, content != nostalre_game::hotkey::HotkeySlotContent::Empty, name)
            })
            .collect();
        WheelEnv {
            gear,
            cart: c.cart_design.is_some(),
            companions: self.game.companions.pet.gid.is_some()
                || self.game.companions.homunculus.is_some()
                || self.game.companions.mercenary.is_some(),
            mercenary: self.game.companions.mercenary.is_some(),
            storage: self.windows.menu.storage_tile.is_some(),
            porter: self.windows.menu.porter_tile.is_some(),
            slots,
            sitting: self.game.world.entities.player().is_some_and(|e| e.state() == nostalre_game::entity::EntityState::Sitting),
            map_hidden: self.windows.hud.map_collapsed,
            map_clear: self.windows.hud.map_clear,
            touch: self.gamepad.console.wheel_touch,
        }
    }

    /// d21: View let go with the wheel open: its pointed slice (cl: a submenu opens and the wheel stays up, sticky;
    /// a leaf is done; none: it closes)
    fn wheel_pick(&mut self, event_loop: &ActiveEventLoop) {
        self.wheel_activate(event_loop);
    }

    /// cl: A on the wheel, or View let go: the slice pointed at
    fn wheel_activate(&mut self, event_loop: &ActiveEventLoop) {
        let env = self.wheel_env();
        let out = self.gamepad.console.wheel_nav.activate(&env);
        if crate::script::trace() {
            tracing::info!("trace: pad wheel {out:?} ({})", self.gamepad.console.wheel_nav.path());
        }
        match out {
            // let go on a submenu: it stays up (A picks); opened with A while View is held, letting go still picks
            Outcome::Entered => self.gamepad.console.wheel_nav.sticky = self.gamepad.console.view_down.is_none(),
            Outcome::Do(a) => {
                self.close_wheel("picked");
                self.wheel_do(a, event_loop);
            }
            Outcome::Nothing if self.gamepad.console.wheel_nav.sticky => {}
            Outcome::Nothing => self.close_wheel("nothing picked"),
        }
    }

    /// cl: the wheel's keys (registry layer Wheel): A opens or picks, B back, LB / RB pages, D-pad Left / Right
    /// steps the pointer, View or Menu closes; the rest wait
    fn wheel_press(&mut self, event_loop: &ActiveEventLoop, button: Button) {
        let action = pad_button(button).and_then(|b| layout::lookup(layout::Layer::Wheel, b, Gesture::Press));
        let env = self.wheel_env();
        let n = self.gamepad.console.wheel_nav.shown(&env).len();
        let nav = &mut self.gamepad.console.wheel_nav;
        match action {
            Some(PadAction::WheelEnter) => self.wheel_activate(event_loop),
            Some(PadAction::WheelBack) => {
                if !nav.back(&env) {
                    self.close_wheel("B at the root");
                    // a held View's release must not toggle the cursor
                    self.gamepad.console.view_down = None;
                }
            }
            Some(PadAction::WheelPagePrev) => nav.turn_page(-1, &env),
            Some(PadAction::WheelPageNext) => nav.turn_page(1, &env),
            Some(PadAction::WheelStepPrev) => nav.step(-1, n),
            Some(PadAction::WheelStepNext) => nav.step(1, n),
            Some(PadAction::WheelClose) => {
                self.close_wheel("closed");
                self.gamepad.console.view_down = None;
            }
            _ => tracing::info!("pad: {button:?} held back while the wheel is up"),
        }
    }

    /// cl: a wheel leaf
    fn wheel_do(&mut self, a: WheelAction, event_loop: &ActiveEventLoop) {
        use nostalre_game::event::GameEvent;
        use nostalre_game::keybinding::HotkeyAction as H;
        tracing::info!("pad: wheel {a:?}");
        let open = |action| GameEvent::OpenWindow(Box::new(GameEvent::RunHotkeyAction { action }));
        match a {
            WheelAction::Chat => {
                self.windows.chat_window.open_input();
                tracing::info!("pad: chat opened (keyboard)");
            }
            WheelAction::SitStand => self.pending_events.push(GameEvent::RunHotkeyAction { action: H::SitStand }),
            WheelAction::Emote(k) => {
                let emote_type = nostalre_game::emotion::EMOTION_TABLE[k].emote_type;
                self.pending_events.push(GameEvent::RequestEmotion { emote_type });
            }
            WheelAction::Command(c) => self.run_chat_command(c),
            // d29: the Quest slice shows the tracker (tracking again when it was untracked) and walks there
            WheelAction::Quest => {
                if self.quest_track.hidden {
                    if let Some(id) = self.tracked_quest_id() {
                        self.track_quest(id);
                    }
                }
                self.quest_track.show();
                self.walk_to_quest();
            }
            WheelAction::QuestPeek => self.wheel_quest_peek(),
            WheelAction::Photo => self.enter_photo_mode(),
            WheelAction::AutoPotion => self.toggle_auto_potion_all(),
            WheelAction::WorldMap => self.pending_events.push(open(H::ToggleWorldMap)),
            WheelAction::Journal => self.pending_events.push(open(H::ToggleJournal)),
            // d60p: the touch wheel's menu slices
            WheelAction::Character => self.windows.menu.open_on(H::ToggleStatus),
            WheelAction::Skills => self.windows.menu.open_on(H::ToggleSkillTree),
            WheelAction::Bag => self.windows.menu.open_on(H::ToggleInventory),
            WheelAction::Menu => self.windows.menu.open(),
            WheelAction::Quests => self.pending_events.push(open(H::ToggleQuest)),
            WheelAction::Cart => self.pending_events.push(open(H::ToggleCart)),
            WheelAction::Companions => self.windows.menu.open_companions(),
            WheelAction::MercenaryFollow => self.pending_events.push(GameEvent::RunHotkeyAction { action: H::MercenaryFollow }),
            WheelAction::Storage => self.pending_events.push(GameEvent::UseStorageBell),
            WheelAction::Porter => self.pending_events.push(GameEvent::SendPorter),
            WheelAction::Gear(i) => {
                self.gamepad.console.gear_at = Some(i);
                self.pending_events.push(GameEvent::LoadoutEquip { slot: i });
            }
            WheelAction::Slot(slot) => self.fire_slot(slot, event_loop, None),
            WheelAction::CameraReset => {
                self.gamepad.reset = true;
            }
            WheelAction::MapZoomIn | WheelAction::MapZoomOut => {
                let level = self.windows.minimap_window.zoom_by(if a == WheelAction::MapZoomIn { 1 } else { -1 });
                self.config.ios_minimap_zoom = level;
                self.save_config_soon();
                if self.windows.hud.map_collapsed {
                    self.windows.hud.map_collapsed = false;
                }
                tracing::info!("pad: map zoom {level}");
            }
            WheelAction::MapSeeThrough => {
                let hud = &mut self.windows.hud;
                hud.map_collapsed = false;
                hud.map_clear = !hud.map_clear;
                tracing::info!("pad: map {}", if hud.map_clear { "see-through" } else { "full" });
            }
            WheelAction::MapShowHide => {
                let hud = &mut self.windows.hud;
                hud.map_collapsed = !hud.map_collapsed;
                tracing::info!("pad: map {}", if hud.map_collapsed { "collapsed" } else { "shown" });
            }
        }
    }

    /// cl: View + Left / Right: the previous / next saved gear set after the last one put on
    fn step_gear(&mut self, by: i32) {
        self.load_loadouts();
        let n = nostalre_game::loadout::SETS as i32;
        let filled: Vec<i32> = (0..n).filter(|&i| self.game.character.loadouts.get(i as usize).is_some()).collect();
        if filled.is_empty() {
            self.notice_line("No gear sets saved (Menu › Equipment › Sets)");
            return;
        }
        let at = self.gamepad.console.gear_at.map_or(if by > 0 { -1 } else { n }, i32::from);
        let next = (1..=n).map(|k| (at + by * k).rem_euclid(n)).find(|i| filled.contains(i)).unwrap_or(filled[0]);
        self.gamepad.console.gear_at = Some(next as u8);
        tracing::info!("pad: gear set {} (View + {})", next + 1, if by > 0 { "Right" } else { "Left" });
        self.pending_events.push(nostalre_game::event::GameEvent::LoadoutEquip { slot: next as u8 });
    }

    /// d21: the wheel as the HUD draws it
    fn wheel_view(&self) -> Option<nostalre_ui_component::hud::PadWheel> {
        if !self.gamepad.console.wheel {
            return None;
        }
        use nostalre_ui_component::hud::{PadWheelIcon as I, PadWheelSlice as S};
        let nav = &self.gamepad.console.wheel_nav;
        let env = self.wheel_env();
        let mut face = None;
        let slices = nav
            .shown(&env)
            .into_iter()
            .map(|e| {
                let icon = match e.item {
                    WheelItem::Leaf(WheelAction::Chat) => I::Chat,
                    WheelItem::Leaf(WheelAction::QuestPeek) => I::Quest,
                    WheelItem::Leaf(WheelAction::Emote(k)) => I::Emote(nostalre_game::emotion::EMOTION_TABLE[k].sprite_action),
                    WheelItem::Leaf(WheelAction::Slot(slot)) => {
                        self.windows.hotkey_bar.refresh_face(slot, &self.game.character, &mut face);
                        face.take().map_or(I::Empty, |f| I::Texture(f.icon))
                    }
                    _ => I::None,
                };
                S { label: e.label, icon, sub: matches!(e.item, WheelItem::Sub(_)), enabled: e.enabled }
            })
            .collect();
        Some(nostalre_ui_component::hud::PadWheel {
            slices,
            picked: nav.picked,
            title: nav.path(),
            page: (nav.page(), nav.pages(&env)),
            sticky: nav.sticky,
            depth: nav.depth(),
            touch: self.gamepad.console.wheel_touch,
            thumb: None,
        })
    }

    /// d21: a ground skill being aimed: the right stick moves the reticle (it has the camera's stick meanwhile)
    pub(crate) fn aim_frame(&mut self, dt: f32) {
        if self.gamepad.console.aim.is_none() {
            return;
        }
        let (x, y) = self.gamepad.right_stick();
        if x == 0.0 && y == 0.0 {
            return;
        }
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw);
        let player = self.game.world.entities.player().map(|p| p.movement.position());
        let Some(aim) = self.gamepad.console.aim.as_mut() else {
            return;
        };
        let d = super::gamepad::map_direction((x, y), yaw);
        let tilt = (x * x + y * y).sqrt().min(1.0);
        aim.at.0 += d.0 * AIM_CELLS_PER_SEC * tilt * dt;
        aim.at.1 += d.1 * AIM_CELLS_PER_SEC * tilt * dt;
        // within the skill's reach of the player (rAthena refuses it beyond), and on the map
        if let Some((px, py)) = player {
            let (vx, vy) = (aim.at.0 - px, aim.at.1 - py);
            let n = (vx * vx + vy * vy).sqrt();
            if n > AIM_MAX_CELLS {
                aim.at = (px + vx / n * AIM_MAX_CELLS, py + vy / n * AIM_MAX_CELLS);
            }
        }
        aim.at = (aim.at.0.max(0.0), aim.at.1.max(0.0));
        aim.moved = true;
    }

    /// d21: the aiming button let go: cast on the reticle's cell (a quick tap that never moved: the target's cell)
    fn aim_release(&mut self) {
        let Some(aim) = self.gamepad.console.aim.take() else {
            return;
        };
        let quick = !aim.moved && aim.since.elapsed() < AIM_TAP;
        let (x, y) = if quick { aim.from } else { aim.at };
        let (x, y) = (x.round() as i16, y.round() as i16);
        if crate::script::trace() {
            tracing::info!("trace: pad cast {:?} {} on cell {x},{y} ({})", aim.skill, aim.level, if quick { "tap" } else { "aimed" });
        }
        self.cast_skill_on_cell(aim.skill, aim.level, x, y);
        self.pad_rumble(super::pad::PadHaptic::Cast);
    }

    /// d21: the reticle as the HUD draws it: the skill's area of cells round the aimed one, projected
    fn aim_view(&self) -> Option<nostalre_ui_component::hud::PadAim> {
        let aim = self.gamepad.console.aim.as_ref()?;
        let n = aim_half(aim.skill) as f32;
        let (cx, cy) = (aim.at.0.round(), aim.at.1.round());
        let corner = |x: f32, y: f32| self.ground_on_screen(x, y).map(|(a, b)| [a, b]);
        let area = [
            corner(cx - n, cy - n)?,
            corner(cx + n + 1.0, cy - n)?,
            corner(cx + n + 1.0, cy + n + 1.0)?,
            corner(cx - n, cy + n + 1.0)?,
        ];
        let cell = [corner(cx, cy)?, corner(cx + 1.0, cy)?, corner(cx + 1.0, cy + 1.0)?, corner(cx, cy + 1.0)?];
        Some(nostalre_ui_component::hud::PadAim { area, cell, cancel_on_a: aim.button == Button::B })
    }

    fn pad_no_target(&mut self, skill: SkillEnum) {
        tracing::info!("pad: no target for {skill:?}");
        // d44: said, not only logged (a press that does nothing was the bug)
        let name = self.game.data_table.skill_name_for(skill).to_string();
        // fx1 (rv1 B3): a toast where the eyes are, not a small chat line at the screen's edge
        self.windows.hud.toasts.note("No target in reach", &name);
        // fy3 (rv4 M2, M3): refused, heard and felt
        nostalre_ui::cue::cue(nostalre_ui::cue::Cue::Refuse);
        self.windows.hud.input.shake = Some((nostalre_game::hotkey::HotkeySlotContent::Skill { skill, level: 0 }, std::time::Instant::now()));
    }

    /// d44: one line for the player in the chat feed (where the server's own refusals go)
    pub(crate) fn notice_line(&mut self, text: &str) {
        self.windows.chat_window.add_system(text.to_string());
    }

    /// The camera on the right stick (not in cursor mode): left/right turns, up/down zooms
    pub(crate) fn console_camera(&mut self, dt: f32) -> bool {
        if self.gamepad.console.cursor_mode || self.gamepad.console.aim.is_some() || self.gamepad.console.wheel {
            return false;
        }
        let (x, y) = self.gamepad.right_stick();
        if x == 0.0 && y == 0.0 {
            return false;
        }
        let tilt = self.gamepad.held(Button::L2);
        let control = self.camera_control();
        let Some(renderer) = &mut self.renderer else {
            return false;
        };
        // a light push goes slower (squared); y is down on the stick: up zooms in
        let curve = |v: f32| v * v.abs();
        if x != 0.0 {
            renderer.camera.rotate_by(curve(x) * TURN_DEG_PER_SEC * dt, control);
        }
        if y != 0.0 && tilt {
            // d23: LT held: up / down tilts (steeper / flatter) within the band kRO's Ctrl+Shift drag allows; LT never
            // takes the right stick otherwise (it is the skill set's modifier)
            let band = nostalre_renderer::camera::CameraControl { ctrl: true, ..control };
            renderer.camera.tilt_by(-curve(y) * TILT_DEG_PER_SEC * dt, band);
        } else if y != 0.0 {
            renderer.camera.apply_wheel(curve(y) * ZOOM_NOTCHES_PER_SEC * dt, control);
        }
        true
    }

    /// The windows up besides the HUD's own (drawn last frame)
    fn open_windows(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .ui_state_cache
            .drawn_windows()
            .into_iter()
            .filter(|id| !PERMANENT_WINDOWS.iter().any(|&(a, b)| (a..=b).contains(id)))
            .collect();
        ids.sort_unstable();
        ids
    }

    /// A window other than the HUD's own is up: A is Enter and B Escape
    pub(crate) fn pad_window_up(&self) -> bool {
        self.windows.menu.is_open() || !self.open_windows().is_empty()
    }

    /// NOSTALRE_TRACE: the windows up, when they change
    pub(crate) fn trace_open_windows(&mut self) {
        if !crate::script::trace() {
            return;
        }
        let ids = self.open_windows();
        if ids != self.gamepad.console.traced_windows {
            tracing::info!("trace: pad windows up {ids:?}");
            self.gamepad.console.traced_windows = ids;
        }
    }

    /// A button in the console scheme. False: not taken (gamepad.rs's generic handling, the D-pad's arrow keys
    /// in windows)
    pub(crate) fn console_press(&mut self, event_loop: &ActiveEventLoop, window: WindowId, button: Button) {
        // d29: photo mode: A or RT takes the photo, B or Start leaves; the right stick (and LT for tilt) the camera
        if self.photo_active() {
            match button {
                Button::A | Button::R2 => self.take_photo(),
                Button::B | Button::Start => self.leave_photo_mode(),
                _ => {}
            }
            return;
        }
        let in_game = self.game.session.app_state == AppState::InGame;
        let menu_open = in_game && self.windows.menu.is_open();
        // mE: the world map up: its own keys (world_map_window.rs MapPad); the triggers zoom it as axes
        if self.world_map_up() {
            use nostalre_ui_component::game::world_map_window::MapPad;
            let press = match button {
                Button::A => Some(MapPad::A),
                Button::B => Some(MapPad::B),
                Button::X => Some(MapPad::X),
                Button::Y => Some(MapPad::Y),
                Button::L1 => Some(MapPad::L1),
                Button::R1 => Some(MapPad::R1),
                Button::L3 => Some(MapPad::L3),
                Button::R3 => Some(MapPad::R3),
                Button::Start => Some(MapPad::Start),
                Button::Up => Some(MapPad::Up),
                Button::Down => Some(MapPad::Down),
                Button::Left => Some(MapPad::Left),
                Button::Right => Some(MapPad::Right),
                _ => None,
            };
            if let Some(press) = press {
                if crate::script::trace() {
                    tracing::info!("trace: world map pad {press:?}");
                }
                self.windows.world_map_window.pad_press(press);
            }
            return;
        }
        // pH: the slot picker is up: its own keys (D-pad, LB/RB the tab, LT/RT a page, A puts on, B closes)
        if in_game && !menu_open && self.windows.hud.slot_picker.is_open() {
            use nostalre_ui_component::hud::slot_picker::PickerKey;
            let key = match button {
                Button::Up => Some(PickerKey::Up),
                Button::Down => Some(PickerKey::Down),
                Button::Left | Button::Right | Button::L1 | Button::R1 => Some(PickerKey::Tab),
                Button::L2 => Some(PickerKey::PageUp),
                Button::R2 => Some(PickerKey::PageDown),
                Button::A => Some(PickerKey::Confirm),
                Button::B | Button::Start => Some(PickerKey::Cancel),
                _ => None,
            };
            if let Some(key) = key {
                self.windows.hud.slot_picker.key(key);
            }
            return;
        }
        // cl: the wheel up (View held past HOLD, or left open on a submenu): its keys (registry layer Wheel), the rest
        // wait
        if in_game && !menu_open && self.gamepad.console.wheel {
            self.wheel_press(event_loop, button);
            return;
        }
        // the View chords (registry layer View, before the wheel is up): d30 Y the quest tracker, d36 X the move lab,
        // mH-4 A / B the best HP / SP potion, au Down auto-potion, le R3 the newest pickup, sg L3 its junk mark, cl Up
        // Sit / Stand and Left / Right the gear sets. View's release then does nothing (no cursor, no wheel)
        if in_game
            && !menu_open
            && self.gamepad.console.view_down.is_some()
            && let Some(action) = pad_button(button).and_then(|b| layout::lookup(layout::Layer::View, b, Gesture::Press))
        {
            self.gamepad.console.view_down = None;
            self.close_wheel("a View chord");
            match action {
                PadAction::LabMode if self.lab_mode_enabled() => self.lab_cycle(),
                PadAction::HpPotion => self.use_best_potion(nostalre_game::best_potion::Pool::Hp, "View+A"),
                PadAction::SpPotion => self.use_best_potion(nostalre_game::best_potion::Pool::Sp, "View+B"),
                PadAction::AutoPotion => self.toggle_auto_potion_all(),
                PadAction::NewestPickup => self.open_newest_pickup("View+R3"),
                PadAction::MarkJunk => self.mark_newest_pickup_junk(),
                PadAction::QuestTracker => self.toggle_quest_tracker(),
                PadAction::SitStand => {
                    tracing::info!("pad: View+Up: sit / stand");
                    self.pending_events.push(nostalre_game::event::GameEvent::RunHotkeyAction {
                        action: nostalre_game::keybinding::HotkeyAction::SitStand,
                    });
                }
                PadAction::GearPrev => self.step_gear(-1),
                PadAction::GearNext => self.step_gear(1),
                _ => {}
            }
            return;
        }
        match button {
            // sv: the glass storage: Start is its Stash (on the bag) or Take all (on the storage)
            Button::Start if in_game && !menu_open && self.storage_glass_up() => {
                self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::Space));
                return;
            }
            // lx: the Laphine window: Start is its Combine / Upgrade
            Button::Start
                if in_game
                    && !menu_open
                    && (self.windows.laphine_window.is_open()
                        || self.windows.reform_window.is_open()
                        || self.windows.enchant_window.is_open()
                        || self.windows.grade_window.is_open()) =>
            {
                self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::Space));
                return;
            }
            Button::Start if in_game && !menu_open && self.windows.npc_shop.shop.is_open() => {
                // a shop: Start buys or sells what is in the basket (d18's shop key)
                self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::Space));
                return;
            }
            Button::Start if in_game => {
                if menu_open && self.windows.menu.start_confirms() {
                    // fx2 (rv2 F1): points staged on Character or Skills: Start confirms them
                    self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::Space));
                } else if menu_open {
                    self.windows.menu.close();
                } else {
                    // d40: always the menu's landing, on Resume (Character Select and Exit Game a press away); d19
                    // went straight to Character / Skills while points waited (the tabs' badges still say so)
                    self.windows.menu.open();
                }
                return;
            }
            Button::Start => {
                self.with_ui_pub(|ui| ui.key_enter = true);
                return;
            }
            // d21: View: a tap toggles the cursor (on its release), held it opens the wheel (chat, sit, emotes)
            Button::Select if in_game => {
                self.gamepad.console.view_down = Some(std::time::Instant::now());
                return;
            }
            _ if in_game && self.windows.chat_window.is_active() => {
                // the chat's line is being typed (the keyboard's or a Bluetooth one's keys): A sends, B cancels
                match button {
                    Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                    Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                    _ => {}
                }
                return;
            }
            _ => {}
        }
        // dd: the glass death dialog: no single press answers it. The confirm (A after mJ's map and Swap A/B) held
        // DEAD_HOLD_MS after the lockout presses the D-pad's pick (Return to save point when none); B, Menu and the
        // rest never return (B still takes back its question); the free cursor's clicks do not reach it
        if in_game && !menu_open && self.windows.system_menu.death_dialog_up() {
            use nostalre_ui_component::game::system_menu::DeathPad;
            let now = self.ui_context.as_ref().map_or(0, |c| c.now_ms);
            let key = match button {
                Button::A => Some(DeathPad::ConfirmDown),
                Button::Up => Some(DeathPad::Up),
                Button::Down => Some(DeathPad::Down),
                Button::Left => Some(DeathPad::Left),
                Button::Right => Some(DeathPad::Right),
                Button::B => {
                    self.with_ui_pub(|ui| ui.key_escape = true);
                    None
                }
                _ => None,
            };
            if let Some(key) = key {
                self.windows.system_menu.death_pad(key, now);
            }
            for line in self.windows.system_menu.log.drain(..) {
                tracing::info!("{line}");
            }
            if crate::script::trace() {
                tracing::info!("trace: death dialog pad {button:?}");
            }
            return;
        }
        // the free cursor: A and B are the mouse's buttons
        if self.gamepad.console.cursor_mode && matches!(button, Button::A | Button::B) {
            let mouse = if button == Button::A { MouseButton::Left } else { MouseButton::Right };
            self.gamepad.console.mouse_presses.insert(button);
            self.pad_click(event_loop, window, mouse, ElementState::Pressed);
            return;
        }
        // d28b: a question (the Sell junk confirm, a valuable junk mark): A answers yes, B no
        if self.windows.confirm_dialog.state.is_some() {
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.windows.confirm_dialog.cancel(),
                _ => {}
            }
            return;
        }
        // kg: View held + LT/RT in the menu (Items: Equip's slots), + LB/RB or LT/RT in storage: the kind's
        // sub-filters (Comma / Period); View's release is then no cursor tap
        if self.gamepad.console.view_down.is_some()
            && ((menu_open && matches!(button, Button::L2 | Button::R2))
                || (!menu_open && self.storage_glass_up() && matches!(button, Button::L1 | Button::R1 | Button::L2 | Button::R2)))
        {
            use winit::keyboard::KeyCode;
            self.gamepad.console.view_chord = true;
            let code = if matches!(button, Button::L1 | Button::L2) { KeyCode::Comma } else { KeyCode::Period };
            self.with_ui_pub(|ui| ui.pressed_codes.push(code));
            if crate::script::trace() {
                tracing::info!("trace: pad sub-filter {}", if code == KeyCode::Period { "next" } else { "previous" });
            }
            return;
        }
        if menu_open {
            // d19: LB / RB the menu's screens (its tabs), LT / RT a screen's own tabs or pages
            use winit::keyboard::KeyCode;
            let code = match button {
                Button::L1 => Some(KeyCode::BracketLeft),
                Button::R1 => Some(KeyCode::BracketRight),
                Button::L2 => Some(KeyCode::PageUp),
                Button::R2 => Some(KeyCode::PageDown),
                // d26: R3 the gear comparison (Items); ts: Use on Skills (the picked skill cast)
                Button::R3 => Some(KeyCode::KeyC),
                // d28: L3 marks the picked item junk (Items)
                Button::L3 => Some(KeyCode::KeyJ),
                _ => None,
            };
            // d20: the skill bar picker: X, Y, RT put it on their slot of the set shown; cl (cb conflict 10): the
            // D-pad picks any of the set's eight (B's and the D-pad's too) and A puts it there; LB / RB turn the set
            // (LT / LT+LB held still show theirs)
            if self.windows.menu.picking() {
                let action = pad_button(button).and_then(|b| layout::lookup(layout::Layer::Picker, b, Gesture::Press));
                match action {
                    Some(PadAction::PickerPut(face)) => self.with_ui_pub(|ui| ui.pad_direct = Some(face)),
                    Some(PadAction::PickerEnter) => self.with_ui_pub(|ui| ui.key_enter = true),
                    Some(PadAction::PickerBack) => self.with_ui_pub(|ui| ui.key_escape = true),
                    Some(PadAction::PickerSetPrev) | Some(PadAction::PickerSetNext) => {
                        let by = if action == Some(PadAction::PickerSetNext) { 1 } else { layout::SETS - 1 };
                        let c = &mut self.gamepad.console;
                        c.picker_set = (c.picker_set + by) % layout::SETS;
                        tracing::info!("pad: bar picker set {}", c.picker_set + 1);
                    }
                    Some(PadAction::PickerMove) => self.pad_arrow(button),
                    _ => {}
                }
                return;
            }
            if let Some(code) = code {
                self.with_ui_pub(|ui| ui.pressed_codes.push(code));
            } else if !self.pad_menu_press(button) {
                self.pad_arrow(button);
            }
            return;
        }
        if !in_game {
            // character select and the like: A Enter, B Escape, the D-pad the arrows
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                // rs: Y is Tab there: character select's Play online / Single player
                Button::Y => self.with_ui_pub(|ui| ui.key_tab = true),
                // fx3 (S5): X is Delete at character select (its hint row says so)
                Button::X if self.game.session.app_state == nostalre_game::app_state::AppState::CharacterSelect => {
                    self.with_ui_pub(|ui| ui.key_delete = true)
                }
                _ => self.pad_arrow(button),
            }
            return;
        }
        // d57: the player menu (A on a player): Up / Down its rows, A picks, B closes it
        if self.windows.context_menu.is_open() {
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                Button::Up | Button::Down => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        if self.windows.npc_dialog.dialog.is_open() {
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                // pB hook: LT / RT a page up / down in a long menu (the dialog's paging takes PageUp / PageDown)
                Button::L2 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::PageUp)),
                // mD: LB / RB the long menu's tabs (the warper's Towns, Fields, ...)
                Button::L1 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::BracketLeft)),
                Button::R1 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::BracketRight)),
                Button::R2 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::PageDown)),
                Button::Up | Button::Down | Button::Left | Button::Right => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        // s111: the glass storage (handheld): its own keys, as the shop's: A asks how many / moves, B back or close,
        // the D-pad the lists (Left/Right between them; the amount in the question), LB/RB the kinds, LT/RT a page
        // (ten in the question), X the order, Y the bag or the cart, R3 the item's information; sv: L3 the stash
        // mark, Start (above) the Stash / Take all sheet, where X toggles a rule
        if self.storage_glass_up() {
            use winit::keyboard::KeyCode;
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                Button::L1 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::BracketLeft)),
                Button::R1 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::BracketRight)),
                Button::L2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageUp)),
                Button::R2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageDown)),
                Button::X => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::KeyS)),
                Button::Y => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::KeyY)),
                Button::R3 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::KeyC)),
                // sv: L3 the picked item's stash mark (rules, always, never, restock)
                Button::L3 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::KeyM)),
                Button::Up | Button::Down | Button::Left | Button::Right => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        // kg: the glass item list (identify / Magnifier, repair, arrows, card insert, auto spell...): the D-pad moves
        // its pick (kept in view), A chooses, B cancels, LT/RT five rows; the right stick scrolls (console_frame)
        if self.item_list_glass_up() {
            use winit::keyboard::KeyCode;
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                Button::L2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageUp)),
                Button::R2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageDown)),
                Button::Up | Button::Down => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        // bw: the bank's amount question (the shared picker): the D-pad 1,000 / 100,000, LT one, RT the most, A the
        // verb, B back to the sheet
        if self.game.session.app_state == AppState::InGame && !self.windows.menu.is_open() && self.windows.bank_window.picker_up() {
            use winit::keyboard::KeyCode;
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                Button::L2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageUp)),
                Button::R2 => self.with_ui_pub(|ui| ui.pressed_codes.push(KeyCode::PageDown)),
                Button::Up | Button::Down | Button::Left | Button::Right => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        // d20: any other window (shops, storage, quests, party, the world map...): the D-pad moves a focus among its
        // targets, A taps the focused one, B is Escape; in a shop the other buttons wait
        if self.generic_nav_active() {
            match button {
                Button::A => self.nav_click(),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                // d26: R3 the focused item's information, which compares equipment with what is worn
                Button::R3 => self.nav_right_click(),
                // jx: Y in the Journal: the list's search (the focus in it brings the on-screen keyboard)
                Button::Y if self.windows.journal_window.is_open() => {
                    self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::KeyF));
                }
                // mB: a glass sheet with tabs (Party / Friends, a trade's offers / bag): LB / RB turn them
                Button::L1 | Button::R1
                    if nostalre_ui_component::glass_sheet::shoulder_tabs(self.ui_context.as_ref().map_or(0, |c| c.now_ms)) =>
                {
                    let code = if button == Button::L1 { winit::keyboard::KeyCode::BracketLeft } else { winit::keyboard::KeyCode::BracketRight };
                    self.with_ui_pub(|ui| ui.pressed_codes.push(code));
                }
                Button::Up | Button::Down | Button::Left | Button::Right => self.nav_move(button),
                // ux (cb conflict 7): the other buttons wait while a window is up (they fired hotbar slots, turned
                // targets and the map behind the Journal, quests, party or mail)
                _ => {
                    tracing::info!("pad: {button:?} held back while a window is up");
                }
            }
            let _ = event_loop;
            return;
        }
        if self.windows.npc_shop.shop.is_open() {
            match button {
                Button::A => self.with_ui_pub(|ui| ui.key_enter = true),
                Button::B => self.with_ui_pub(|ui| ui.key_escape = true),
                // d26: R3 the picked line's information and comparison
                Button::R3 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::KeyC)),
                // d28: Y while selling: Sell junk
                Button::Y => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::KeyJ)),
                // d41: LT / RT a page up / down (the amount: ten less / more)
                Button::L2 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::PageUp)),
                Button::R2 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::PageDown)),
                // fx2 (rv2 F31): LB / RB turn the glass shop's Buy | Sell tabs (npc_shop reads them as [ and ])
                Button::L1 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::BracketLeft)),
                Button::R1 => self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::BracketRight)),
                Button::Up | Button::Down | Button::Left | Button::Right => self.pad_arrow(button),
                _ => {}
            }
            return;
        }
        self.world_press(event_loop, button);
    }

    /// A button in the world (no window up): the soft target, the hotbar sets, the targets, the quick slots, the
    /// camera's reset, the map
    fn world_press(&mut self, event_loop: &ActiveEventLoop, button: Button) {
        // d21: aiming: B cancels (A when B is the button aiming); other buttons wait
        if let Some(aim) = self.gamepad.console.aim {
            let cancel = if aim.button == Button::B { Button::A } else { Button::B };
            if button == cancel {
                self.gamepad.console.aim = None;
                tracing::info!("pad: aim of {:?} cancelled", aim.skill);
            }
            return;
        }
        // cl: the layout registry: the layer (what else is held) and its binding (pad_layout::lookup)
        let Some(pb) = pad_button(button) else {
            return;
        };
        let layer = layout::layer_for(self.pad_held(), pb);
        let action = layout::lookup(layer, pb, Gesture::Press);
        if crate::script::trace() {
            tracing::info!("trace: pad {pb:?} in {layer:?}: {action:?}");
        }
        match action {
            Some(PadAction::Context) if self.gamepad.console.dialog_closed.is_some_and(|t| t.elapsed() < AFTER_DIALOG) => {
                tracing::info!("pad: A just after a dialog closed: not on the world");
            }
            Some(PadAction::Context) => self.soft_target_action(),
            // ux (cb conflict 6): B mashed out of a window waits AFTER_DIALOG before it is a slot again
            Some(PadAction::Slot(_)) if button == Button::B && self.gamepad.console.ui_closed.is_some_and(|t| t.elapsed() < AFTER_DIALOG) => {
                tracing::info!("pad: B just after a window closed: not a hotbar slot");
            }
            Some(PadAction::Slot(slot)) => {
                if self.gamepad.held(Button::L2) {
                    self.gamepad.console.lt_used = true;
                }
                // bk: the D-pad's slots go without a button to aim (as before); the faces aim a ground skill on hold
                let aim = matches!(button, Button::X | Button::Y | Button::B | Button::R2).then_some(button);
                self.fire_slot(slot, event_loop, aim);
                self.note_slot_hold(button, slot);
            }
            // d37: LB and RB together: the target is cleared (the lock, an attack or a walk to it)
            Some(PadAction::ClearTarget) => self.clear_targets("LB+RB"),
            Some(PadAction::TargetPrev) => self.cycle_soft_target(-1),
            Some(PadAction::TargetNext) => self.cycle_soft_target(1),
            Some(PadAction::Set3) => self.gamepad.console.lt_used = true,
            _ => {}
        }
        match button {
            // d27: the camera's reset on the release of a tap; held, the plate's breakdown (wheel_frame)
            Button::R3 => {
                self.gamepad.console.r3_down = Some(std::time::Instant::now());
                self.gamepad.console.r3_fired = false;
            }
            Button::L3 => {
                self.gamepad.console.l3_used = false;
                self.gamepad.console.l3_down = Some(std::time::Instant::now());
                self.gamepad.console.l3_peeked = false;
            }
            _ => {}
        }
    }

    /// cl: what is held, for the layout's layer
    pub(crate) fn pad_held(&self) -> Held {
        Held {
            lt: self.gamepad.held(Button::L2),
            lt_latched: self.gamepad.console.lt_latched,
            lb: self.gamepad.held(Button::L1),
            rb: self.gamepad.held(Button::R1),
            view: self.gamepad.console.view_down.is_some(),
            wheel: self.gamepad.console.wheel,
        }
    }

    /// cl: the set the slot buttons fire now (0-2)
    pub(crate) fn pad_active_set(&self) -> u8 {
        layout::active_set(self.pad_held())
    }

    /// d19: while the menu, a window or a dialog is up, a held D-pad or the left stick repeats its arrow (the stick's
    /// first push is one too): the focus moves on at NAV_REPEAT after NAV_DELAY
    pub(crate) fn console_nav_repeat(&mut self, now: std::time::Instant) -> bool {
        let up = self.game.session.app_state != AppState::InGame
            || self.windows.menu.is_open()
            || self.windows.npc_dialog.dialog.is_open()
            || self.windows.npc_shop.shop.is_open()
            || self.pad_window_up();
        if !up {
            self.gamepad.console.nav = None;
            return false;
        }
        let held = |b| self.gamepad.held(b);
        let dpad = [Button::Up, Button::Down, Button::Left, Button::Right].into_iter().find(|&b| held(b));
        let (sx, sy) = self.gamepad.left_stick();
        let stick = if sx.abs().max(sy.abs()) < 0.55 {
            None
        } else if sx.abs() > sy.abs() {
            Some(if sx > 0.0 { Button::Right } else { Button::Left })
        } else {
            Some(if sy > 0.0 { Button::Down } else { Button::Up })
        };
        let dir = dpad.map(|d| (d, false)).or(stick.map(|d| (d, true)));
        match (dir, self.gamepad.console.nav) {
            (None, _) => self.gamepad.console.nav = None,
            (Some((d, from_stick)), Some((last, next))) if last == d => {
                if now >= next {
                    self.pad_direction(d);
                    self.gamepad.console.nav = Some((d, now + NAV_REPEAT));
                }
                let _ = from_stick;
            }
            (Some((d, from_stick)), _) => {
                // the D-pad's own press already moved once
                if from_stick {
                    self.pad_direction(d);
                }
                self.gamepad.console.nav = Some((d, now + NAV_DELAY));
            }
        }
        true
    }

    /// d20: a direction in a menu or window: the generic focus's move where it is active, else the arrow key
    fn pad_direction(&mut self, d: Button) {
        // pH: the slot picker's list (a held D-pad repeats)
        if self.windows.hud.slot_picker.is_open() {
            use nostalre_ui_component::hud::slot_picker::PickerKey;
            match d {
                Button::Up => self.windows.hud.slot_picker.key(PickerKey::Up),
                Button::Down => self.windows.hud.slot_picker.key(PickerKey::Down),
                _ => {}
            }
            return;
        }
        if self.generic_nav_active() {
            self.nav_move(d);
        } else {
            self.pad_arrow(d);
        }
    }

    /// mE: the world map is up in game (no menu over it): it reads the controller itself
    pub(crate) fn world_map_up(&self) -> bool {
        self.game.session.app_state == AppState::InGame && !self.windows.menu.is_open() && self.windows.world_map_window.is_open()
    }

    /// d20: a window other than the menu and an NPC's dialog is up in controller mode: the generic focus drives it
    pub(crate) fn generic_nav_active(&self) -> bool {
        self.ui_context.as_ref().is_some_and(|c| c.pad_labels)
            && !self.gamepad.console.cursor_mode
            && self.game.session.app_state == AppState::InGame
            && !self.windows.menu.is_open()
            && !self.windows.npc_dialog.dialog.is_open()
            && !self.windows.npc_shop.shop.is_open()
            && !self.world_map_up()
            && !self.storage_glass_up()
            && !self.item_list_glass_up()
            && !self.windows.hud.slot_picker.is_open()
            // bw: the bank's amount question reads the arrows itself (as the storage's)
            && !self.windows.bank_window.picker_up()
            // dd: the death dialog keeps its own pick (none until the D-pad moves: no focus for A to tap)
            && !self.windows.system_menu.death_dialog_up()
            && !self.open_windows().is_empty()
    }

    /// kg: the glass item list (identify, repair, arrows, card insert...) is up in game: it reads the keys itself
    pub(crate) fn item_list_glass_up(&self) -> bool {
        self.game.session.app_state == AppState::InGame
            && !self.windows.menu.is_open()
            && self.windows.item_list_selection_window.is_open()
            && self.windows.item_list_selection_window.is_glass()
    }

    /// sp: a shop is up in game (no menu over it) while a controller is in use (the camera stays under it)
    pub(crate) fn shop_stick_up(&self) -> bool {
        self.game.session.app_state == AppState::InGame
            && !self.windows.menu.is_open()
            && self.windows.npc_shop.shop.is_open()
            && self.windows.npc_shop.touch_layout()
    }

    /// hb: a glass window's pane takes the right stick (glass_sheet::stick_lines: the topmost text pane, kg's item
    /// list, sp's shop details, the item's sheet, the quests, a letter, the menu's descriptions): the camera stays
    pub(crate) fn pane_stick_up(&self) -> bool {
        self.ui_context.as_ref().is_some_and(|c| nostalre_ui_component::glass_sheet::stick_wanted(c.now_ms))
    }

    /// kg: the right stick scrolls the glass item list, a row every 0.12 s while tilted (the pick stays); sp: the
    /// glass shop's details pane the same way; hb: any glass pane, by one mechanism (glass_sheet::stick_push: the
    /// topmost pane drawn next frame takes the line)
    pub(crate) fn pane_stick_scroll(&mut self, now: std::time::Instant) {
        if !self.pane_stick_up() {
            self.gamepad.console.list_scroll_at = None;
            return;
        }
        let (_, y) = self.gamepad.right_stick();
        if y.abs() < 0.5 {
            self.gamepad.console.list_scroll_at = None;
            return;
        }
        if self.gamepad.console.list_scroll_at.is_some_and(|at| now < at) {
            return;
        }
        self.gamepad.console.list_scroll_at = Some(now + std::time::Duration::from_millis(120));
        // the stick's y as console_nav_repeat reads it: down positive
        let rows = if y > 0.0 { 1 } else { -1 };
        nostalre_ui_component::glass_sheet::stick_push(rows);
        if crate::script::trace() {
            tracing::info!("trace: pane scrolled {rows} by the right stick");
        }
    }

    /// s111: the glass storage is up (handheld): it reads the keys itself, as the shop does
    pub(crate) fn storage_glass_up(&self) -> bool {
        self.game.session.app_state == AppState::InGame
            && !self.windows.menu.is_open()
            && self.game.character.storage.is_open()
            && nostalre_ui_component::game::storage_window::StorageWindow::glass_look()
    }

    /// d20: the targets of the topmost open window (the last drawn of them), less the window's own background
    fn nav_targets(&self) -> Vec<nostalre_ui::frame::PadTarget> {
        let all = nostalre_ui::frame::pad_targets_of(&self.ui_state_cache);
        let open = self.open_windows();
        let Some(win) = all.iter().rev().filter_map(|t| t.window).find(|w| open.contains(w)) else {
            return Vec::new();
        };
        let (sw, sh) = self.ui_context.as_ref().map_or((1.0, 1.0), |c| (c.screen_width, c.screen_height));
        all.into_iter()
            .filter(|t| t.window == Some(win) && t.id != win && t.rect.w * t.rect.h < 0.25 * sw * sh)
            .collect()
    }

    /// d20: once a frame: the focus kept on a target of the topmost window (its first, top left, when the window
    /// changed or the target went), ringed by the UI
    pub(crate) fn nav_frame(&mut self) {
        let wanted = self.windows.journal_window.take_pad_focus();
        let focus = if self.generic_nav_active() {
            let targets = self.nav_targets();
            let mut current = self.gamepad.console.focus.and_then(|(w, id)| targets.iter().find(|t| t.window == Some(w) && t.id == id).copied());
            // ju: a Journal link followed (or a lookup): the focus to the picked row, so the selection is the focus
            if let Some(id) = wanted
                && let Some(t) = targets.iter().find(|t| t.id == id.0)
            {
                current = Some(*t);
            }
            // d44: the target just tapped can be gone for a moment (a storage row starts a drag when tapped): the focus
            // stays on it for the double tap's time, so the second A lands on the same row
            let tapped_now = self.gamepad.console.last_tap.is_some_and(|(at, when, _)| {
                Some(at) == self.gamepad.console.focus && when.elapsed() <= NAV_DOUBLE_TAP
            });
            if current.is_none() && tapped_now {
                return;
            }
            let closes = nostalre_ui_component::glass::close_ids(&self.ui_state_cache);
            let pick = current.or_else(|| first_focus(&targets, &closes));
            if crate::script::trace() && pick.map(|t| t.id) != self.gamepad.console.focus.map(|f| f.1) {
                tracing::info!("trace: pad focus {:?} ({} targets)", pick.map(|t| (t.window, t.id)), targets.len());
            }
            pick
        } else {
            None
        };
        self.gamepad.console.focus = focus.and_then(|t| t.window.map(|w| (w, t.id)));
        let rect = focus.map(|t| t.rect);
        self.with_ui_pub(|ui| ui.pad_focus = rect);
    }

    /// d20: the focus moved toward `d`: the nearest target that way, an offset across the way counting double and a
    /// half
    fn nav_move(&mut self, d: Button) {
        let targets = self.nav_targets();
        let Some((w, id)) = self.gamepad.console.focus else {
            return;
        };
        let Some(from) = targets.iter().find(|t| t.window == Some(w) && t.id == id) else {
            return;
        };
        let (dx, dy) = match d {
            Button::Up => (0.0, -1.0),
            Button::Down => (0.0, 1.0),
            Button::Left => (-1.0, 0.0),
            _ => (1.0, 0.0),
        };
        let centre = |r: nostalre_ui::rect::Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let c = centre(from.rect);
        let fr = from.rect;
        let best = targets
            .iter()
            .filter(|t| t.id != id)
            .filter_map(|t| {
                let p = centre(t.rect);
                let (vx, vy) = (p.0 - c.0, p.1 - c.1);
                let along = vx * dx + vy * dy;
                let across = (vx * dy - vy * dx).abs();
                // ux (from ju): a target level with this one (its span overlaps across the move) comes first, as a
                // browser's spatial focus: Right from the Journal's Picky row went to the search's ✕ above it,
                // nearer by centres, rather than the drop links beside it
                let r = t.rect;
                let in_beam = if dx != 0.0 { r.y < fr.y + fr.h && fr.y < r.y + r.h } else { r.x < fr.x + fr.w && fr.x < r.x + r.w };
                let off_beam = if in_beam { 0.0 } else { 400.0 };
                (along > 4.0).then_some((along + 2.5 * across + off_beam, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, t)| *t);
        if let Some(t) = best {
            self.gamepad.console.focus = t.window.map(|w| (w, t.id));
            let rect = t.rect;
            self.with_ui_pub(|ui| ui.pad_focus = Some(rect));
            if crate::script::trace() {
                tracing::info!("trace: pad focus moved {d:?} to {}", t.id);
            }
        }
    }

    /// d20: A on the focused target: a tap on its centre, as a finger's
    fn nav_click(&mut self) {
        let Some((w, id)) = self.gamepad.console.focus else {
            return;
        };
        // d44: the target just tapped may be gone for a moment (a row that starts a drag): its place is kept
        let kept = self.gamepad.console.last_tap.filter(|(at, when, _)| *at == (w, id) && when.elapsed() <= NAV_DOUBLE_TAP);
        let rect = match self.nav_targets().into_iter().find(|t| t.window == Some(w) && t.id == id) {
            Some(t) => t.rect,
            None => match kept {
                Some((_, _, r)) => r,
                None => return,
            },
        };
        let (x, y) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        // d44: A again on the same target is a double-click (a finger's double tap): rows that act only on a
        // double-click or a drag (storage withdraw, an item list's amount, the cart) can be used without the cursor
        let now = std::time::Instant::now();
        let double = self
            .gamepad
            .console
            .last_tap
            .is_some_and(|(at, when, _)| at == (w, id) && now.duration_since(when) <= NAV_DOUBLE_TAP);
        self.gamepad.console.last_tap = if double { None } else { Some(((w, id), now, rect)) };
        if crate::script::trace() {
            let kind = if double { "double tap" } else { "tap" };
            tracing::info!("trace: pad {kind} on target {id} at {x:.0},{y:.0}");
        }
        // kb: on a text field that waits for its keyboard, the keyboard comes back (as for a finger's tap)
        self.pad_tap_keyboard((x, y));
        self.with_ui_pub(|ui| {
            ui.mouse_x = x;
            ui.mouse_y = y;
            ui.mouse_clicked = true;
            ui.mouse_pressed = true;
            ui.mouse_double_clicked = double;
        });
    }

    /// d26: R3 on a window's focused target: its right click (an item's information and comparison)
    fn nav_right_click(&mut self) {
        let Some((w, id)) = self.gamepad.console.focus else {
            return;
        };
        let Some(t) = self.nav_targets().into_iter().find(|t| t.window == Some(w) && t.id == id) else {
            return;
        };
        let (x, y) = (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0);
        tracing::info!("pad: R3 on target {id} at {x:.0},{y:.0} (item info, compare)");
        self.with_ui_pub(|ui| {
            ui.mouse_x = x;
            ui.mouse_y = y;
            ui.mouse_right_clicked = true;
        });
    }

    /// A press let go in the console scheme: the mouse's release for a cursor-mode click
    pub(crate) fn console_release(&mut self, event_loop: &ActiveEventLoop, window: WindowId, button: Button) {
        // dd: the death dialog's hold ends with the confirm's release
        if button == Button::A {
            let now = self.ui_context.as_ref().map_or(0, |c| c.now_ms);
            self.windows.system_menu.death_pad(nostalre_ui_component::game::system_menu::DeathPad::ConfirmUp, now);
        }
        // mE: the world map took the press (L3 pins there, R3 finds you): no minimap cycle, no camera reset
        if self.world_map_up() && matches!(button, Button::L3 | Button::R3) {
            self.gamepad.console.r3_down = None;
            self.gamepad.console.l3_used = false;
            return;
        }
        // d27: R3 let go before its hold fired: the camera's starting view, as before
        if button == Button::R3 && self.gamepad.console.r3_down.take().is_some() && !self.gamepad.console.r3_fired {
            self.gamepad.request_reset();
        }
        if button == Button::Select && self.gamepad.console.view_down.take().is_some() {
            if std::mem::take(&mut self.gamepad.console.view_chord) {
                // kg: View was a sub-filter chord's hold: no cursor toggle
            } else if self.gamepad.console.wheel {
                self.wheel_pick(event_loop);
            } else if self.storage_glass_up() {
                // kb: a View tap in the glass storage: its search (the on-screen keyboard comes up for it)
                self.with_ui_pub(|ui| ui.pressed_codes.push(winit::keyboard::KeyCode::KeyF));
                tracing::info!("pad: View in the storage: its search");
            } else {
                let on = !self.gamepad.console.cursor_mode;
                self.set_cursor_mode(on);
            }
        }
        if self.gamepad.console.aim.is_some_and(|a| a.button == button) {
            self.aim_release();
        }
        // cl: L3's tap in the field is free (it cycled the minimap's view, now on the wheel's Minimap page)
        if button == Button::L3
            && !std::mem::take(&mut self.gamepad.console.l3_used)
            && self.game.session.app_state == AppState::InGame
            && !self.windows.menu.is_open()
            && self.gamepad.console.l3_down.is_some()
        {
            tracing::info!("pad: L3 tap: free (the minimap is on the wheel)");
        }
        if self.gamepad.console.mouse_presses.remove(&button) {
            let mouse = if button == Button::A { MouseButton::Left } else { MouseButton::Right };
            self.pad_click(event_loop, window, mouse, ElementState::Released);
        }
    }

    pub(crate) fn set_cursor_mode(&mut self, on: bool) {
        if self.gamepad.console.cursor_mode == on {
            return;
        }
        self.gamepad.console.cursor_mode = on;
        if on {
            // from the middle of the screen
            if let Some(ctx) = &self.ui_context {
                let (w, h) = (ctx.screen_width, ctx.screen_height);
                self.gamepad.seed_cursor((w / 2.0, h / 2.0));
            }
        }
        tracing::info!("pad: cursor mode {}", if on { "on" } else { "off" });
    }

    /// The controller's HUD for this frame (controller mode), the target's ring projected with the camera
    pub(crate) fn pad_hud(&self) -> PadHud {
        let c = &self.gamepad.console;
        let style = match c.kind {
            PadKind::PlayStation => PadStyle::PlayStation,
            PadKind::Nintendo => PadStyle::Nintendo,
            _ => PadStyle::Xbox,
        };
        let held = |b| self.gamepad.held(b);
        let set = self.pad_active_set();
        let mut pressed = 0u16;
        for (i, b) in [Button::X, Button::Y, Button::B, Button::R2, Button::Up, Button::Right, Button::Down, Button::Left, Button::A]
            .into_iter()
            .enumerate()
        {
            if held(b) && !c.cursor_mode {
                pressed |= 1 << i;
            }
        }
        // cursor mode: A clicks where the cursor is, not the soft-locked target
        let target = if c.cursor_mode { None } else { self.pad_target_view() };
        // the hint line: HINT_SECS after the controller took over, then fading
        let hint = c.mode_since.map_or(0.0, |t| {
            let age = t.elapsed().as_secs_f32();
            (1.0 - (age - HINT_SECS) / HINT_FADE).clamp(0.0, 1.0)
        });
        let set_age = c.set_changed.map_or(1.0, |t| t.elapsed().as_secs_f32());
        // d29: the Bottom bar is the one controller HUD
        let bar = true;
        let lt_held = held(Button::L2) && !c.wheel;
        let aim = self.aim_view();
        let wheel = self.wheel_view();
        PadHud { style, set, pressed, target, cursor: c.cursor_mode, hint, set_age, bar, lt_held, aim, wheel, ..Default::default() }
    }

    fn pad_target_view(&self) -> Option<PadTarget> {
        let (kind, id) = self.gamepad.console.soft?;
        self.target_view(kind, id)
    }

    /// fx1: the touch Target button's pick (any kind: a monster, an NPC, an item) as a ring and a name tag, the
    /// controller's look without its glyph
    pub(crate) fn touch_target_view(&self) -> Option<PadTarget> {
        let id = self.gamepad.crosshair?;
        let kind = if self.game.world.floor_items.contains_key(&id) {
            SoftKind::Item
        } else {
            let e = self.game.world.entities.get(id)?;
            if e.entity_type == nostalre_game::entity::EntityType::Monster && !e.server_npc { SoftKind::Monster } else { SoftKind::Npc }
        };
        let mut t = self.target_view(kind, id)?;
        t.touch = true;
        Some(t)
    }

    fn target_view(&self, kind: SoftKind, id: u32) -> Option<PadTarget> {
        let (at, name) = match kind {
            SoftKind::Item => {
                let item = self.game.world.floor_items.get(&id)?;
                ((item.x as f32, item.y as f32), item.name.clone())
            }
            _ => {
                let e = self.game.world.entities.get(id)?;
                (e.movement.position(), e.name.clone().unwrap_or_default())
            }
        };
        let (x, y) = (at.0 + 0.5, at.1 + 0.5);
        let centre = self.ground_on_screen(x, y)?;
        let ring: Option<Vec<[f32; 2]>> = (0..RING_POINTS)
            .map(|i| {
                let a = i as f32 / RING_POINTS as f32 * std::f32::consts::TAU;
                self.decal_on_screen((x, y), x + RING_CELLS * a.cos(), y + RING_CELLS * a.sin()).map(|(sx, sy)| [sx, sy])
            })
            .collect();
        // a name the client has not got yet: what it is
        let name = if name.is_empty() {
            match kind {
                SoftKind::Monster => "Monster".to_string(),
                SoftKind::Npc => String::new(),
                SoftKind::Item => "Item".to_string(),
                SoftKind::Player => "Player".to_string(),
            }
        } else {
            name
        };
        // the plate's place: over the target's head (its sprite as drawn last frame), else a sprite's height over
        // its feet; smoothed in console_frame
        let plate = match self.gamepad.console.anchor {
            Some((aid, a, head)) if aid == id => [a[0], a[1] - head - PLATE_GAP],
            _ => [centre.0, centre.1 - PLATE_FALLBACK_HEAD - PLATE_GAP],
        };
        Some(PadTarget {
            kind: kind.hud(),
            name,
            centre: [centre.0, centre.1],
            ring: ring?,
            locked: self.gamepad.console.locked == Some((kind, id)),
            touch: false,
            plate,
            // d27c: its HP numbers under the bar, when the setting asks
            hp_numbers: (kind == SoftKind::Monster && self.config.ios_pad_hp_numbers)
                .then(|| self.game.world.entities.get(id))
                .flatten()
                .and_then(|e| crate::ui::in_game_hp_numbers(&self.game, e)),
            // d27b: a monster's HP for the plate's thin bar
            hp: (kind == SoftKind::Monster)
                .then(|| self.game.world.entities.get(id))
                .flatten()
                .and_then(|e| {
                    e.hp_percentage().or_else(|| {
                        let info = e.mob_info.as_ref()?;
                        match (info.hp, info.max_hp, info.hp_percent) {
                            (Some(hp), Some(max), _) if max > 0 => Some(hp as f32 / max as f32),
                            (_, _, Some(p)) => Some(f32::from(p) / 100.0),
                            _ => None,
                        }
                    })
                }),
        })
    }

    /// d19: the soft-locked target as this frame drew it (its feet on screen, its head's height), for the plate
    pub(crate) fn note_soft_target_drawn(&mut self, render_list: &[nostalre_game::cursor::RenderEntry]) {
        let soft = self.gamepad.console.soft.filter(|(k, _)| *k != SoftKind::Item).map(|(_, id)| id);
        self.gamepad.console.anchor = soft.and_then(|id| {
            render_list.iter().find(|e| e.id == id).map(|e| (id, e.screen_anchor, e.head_offset.clamp(20.0, 160.0)))
        });
    }

    /// d19: the plate eased toward where its target is drawn (only the target moving on screen moves it: no side
    /// flipping, no dodging); a new target puts it there at once
    pub(crate) fn settle_plate(&mut self, hud: &mut PadHud, dt: f32) {
        let Some(t) = &mut hud.target else {
            self.gamepad.console.plate = None;
            return;
        };
        let id = self.gamepad.console.soft.map(|(_, id)| id).unwrap_or(0);
        let k = 1.0 - (-PLATE_EASE * dt).exp();
        let at = match self.gamepad.console.plate {
            Some((pid, p)) if pid == id => [p[0] + (t.plate[0] - p[0]) * k, p[1] + (t.plate[1] - p[1]) * k],
            _ => t.plate,
        };
        t.plate = at;
        self.gamepad.console.plate = Some((id, at));
    }

    /// Where the camera shows a point of the ground (cells, fractional), in UI units
    pub(crate) fn ground_on_screen(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let renderer = self.renderer.as_ref()?;
        let coords = self.game.session.map_coords.as_ref()?;
        let gat = self.game.session.gat.as_ref()?;
        let (wx, _, wz) = coords.cell_to_world(x, y);
        let wy = gat.get_height(x, y);
        let sw = renderer.device.surface_config.width as f32 / renderer.dpi_scale;
        let sh = renderer.device.surface_config.height as f32 / renderer.dpi_scale;
        // fy3 (rv4 C3): in the interface's space (the safe area's corner its 0, 0)
        let (ox, oy) = self.ui_context.as_ref().map_or((0.0, 0.0), |c| c.origin());
        renderer.camera.world_to_screen(wx, wy, wz, sw, sh).map(|(x, y)| (x - ox, y - oy))
    }

    /// rw: a point of a flat mark round `centre` (the target ring, a loot glow) on screen: on the ground the centre
    /// stands on, never up a wall or a cliff beside it (`GatFile::decal_height`)
    pub(crate) fn decal_on_screen(&self, centre: (f32, f32), x: f32, y: f32) -> Option<(f32, f32)> {
        let renderer = self.renderer.as_ref()?;
        let coords = self.game.session.map_coords.as_ref()?;
        let gat = self.game.session.gat.as_ref()?;
        let (wx, _, wz) = coords.cell_to_world(x, y);
        let wy = gat.decal_height(centre.0, centre.1, x, y);
        let sw = renderer.device.surface_config.width as f32 / renderer.dpi_scale;
        let sh = renderer.device.surface_config.height as f32 / renderer.dpi_scale;
        // fy3 (rv4 C3): in the interface's space (the safe area's corner its 0, 0)
        let (ox, oy) = self.ui_context.as_ref().map_or((0.0, 0.0), |c| c.origin());
        renderer.camera.world_to_screen(wx, wy, wz, sw, sh).map(|(x, y)| (x - ox, y - oy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycling_steps_across_the_screen_and_wraps() {
        // three targets left to right at x 100, 300, 500
        let xs = [300.0, 100.0, 500.0];
        let dist = [2.0, 3.0, 4.0];
        assert_eq!(screen_step(&xs, &dist, 0, true), 2);
        assert_eq!(screen_step(&xs, &dist, 2, true), 1, "past the right edge: round to the leftmost");
        assert_eq!(screen_step(&xs, &dist, 0, false), 1);
        assert_eq!(screen_step(&xs, &dist, 1, false), 2, "past the left edge: round to the rightmost");
        // the same x: the nearer first
        let xs = [200.0, 200.0, 200.0];
        assert_eq!(screen_step(&xs, &[1.0, 2.0, 3.0], 0, true), 1);
        assert_eq!(screen_step(&[50.0], &[1.0], 0, true), 0);
    }

    #[test]
    fn the_first_lock_is_the_nearest_monster() {
        let c = |kind, id, dist| Candidate { kind, id, dist, cost: dist, bearing: 0.0, at: (0.0, 0.0) };
        let cands = [c(SoftKind::Item, 1, 0.5), c(SoftKind::Monster, 2, 5.0), c(SoftKind::Monster, 3, 3.0)];
        assert_eq!(nearest_first(&cands).map(|c| c.id), Some(3));
        assert_eq!(nearest_first(&cands[..1]).map(|c| c.id), Some(1));
    }

    #[test]
    fn a_windows_first_focus_is_its_content_not_its_close() {
        use nostalre_ui::frame::PadTarget;
        use nostalre_ui::rect::Rect;
        let t = |id, x, y, w, h| PadTarget { id, rect: Rect::new(x, y, w, h), window: Some(1) };
        // the ✕ overhangs the sheet's top right; the tabs under the title; a small title-bar button
        let targets = [t(9, 900.0, 4.0, 56.0, 56.0), t(5, 400.0, 10.0, 12.0, 12.0), t(2, 160.0, 75.0, 110.0, 54.0), t(3, 280.0, 75.0, 110.0, 54.0)];
        let closes: std::collections::HashSet<u32> = [9].into();
        assert_eq!(first_focus(&targets, &closes).map(|t| t.id), Some(2));
        // before ca (no ✕ known): the ✕
        assert_eq!(first_focus(&targets, &Default::default()).map(|t| t.id), Some(9));
        // only the ✕: it
        assert_eq!(first_focus(&targets[..1], &closes).map(|t| t.id), Some(9));
    }

    #[test]
    fn lb_rb_cycle_the_monsters_and_start_from_the_lock() {
        let c = |kind, id, dist| Candidate { kind, id, dist, cost: dist, bearing: 0.0, at: (0.0, 0.0) };
        let cands = vec![c(SoftKind::Monster, 1, 1.0), c(SoftKind::Npc, 2, 3.0), c(SoftKind::Monster, 3, 3.6), c(SoftKind::Item, 4, 2.0)];
        // attacking beside an NPC: only the monsters, from the lock, else from the monster being attacked
        let (pool, from) = cycle_pool(cands.clone(), None, Some(1));
        assert_eq!(pool.iter().map(|c| c.id).collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(from, Some((SoftKind::Monster, 1)));
        assert_eq!(cycle_pool(cands.clone(), Some((SoftKind::Monster, 3)), Some(1)).1, Some((SoftKind::Monster, 3)));
        // an NPC locked while attacking: the cycle starts afresh among the monsters
        assert_eq!(cycle_pool(cands.clone(), Some((SoftKind::Npc, 2)), Some(1)).1, None);
        // playtest: monsters near but no fight: the NPC stays reachable (the boat's captain among Porings)
        let (pool, from) = cycle_pool(cands.clone(), Some((SoftKind::Monster, 1)), None);
        assert_eq!(pool.len(), 4);
        assert_eq!(from, Some((SoftKind::Monster, 1)));
        let (pool, from) = cycle_pool(cands.clone(), Some((SoftKind::Npc, 2)), None);
        assert!(pool.iter().any(|c| c.id == 2));
        assert_eq!(from, Some((SoftKind::Npc, 2)));
        // nothing locked: the first press is still the nearest monster
        assert_eq!(nearest_first(&cycle_pool(cands, None, None).0).map(|c| c.id), Some(1));
    }

    #[test]
    fn ahead_beats_behind_at_the_same_distance() {
        let up = (0.0, 1.0);
        assert!(cost((0.0, 4.0), up) < cost((0.0, -4.0), up));
        assert!(cost((4.0, 0.0), up) < cost((0.0, -4.0), up));
        // a monster right beside the player still wins over one far ahead, and behind over an NPC ahead
        assert!(cost((0.0, -1.0), up) < cost((0.0, 8.0), up));
        assert!(cost((0.7, -0.7), up) < cost((0.0, 4.0), up) + NPC_COST);
        // a little off the line ahead beats much further on it
        assert!(cost((1.0, 3.0), up) < cost((0.0, 6.0), up));
    }
}

impl App {
    /// d28: the drops on the ground as rings by rarity (cards gold, equipment purple), for the HUD
    pub(crate) fn loot_glows(&self) -> Vec<nostalre_ui_component::hud::loot::LootGlow> {
        use nostalre_ui_component::hud::loot::{LootGlow, Rarity};
        let Some(db) = nostalre_game::item_db::ItemDb::get() else {
            return Vec::new();
        };
        // mG: the rare ones get a beam as they land (cards; equipment with slots or a level 3-4 weapon)
        let beams = self.config.combat_feel.loot_beam;
        let now = self.start_time.elapsed().as_secs_f32();
        self.game
            .world
            .floor_items
            .values()
            .filter_map(|item| {
                let entry = db.item(item.item_id);
                let rarity = match entry.map(|e| e.kind.as_str()) {
                    Some("Card") => Rarity::Card,
                    Some("Weapon" | "Armor" | "ShadowGear") => Rarity::Equipment,
                    _ => return None,
                };
                let rare = entry.is_some_and(|e| e.kind == "Card" || e.slots > 0 || e.weapon_level >= 3);
                let beam_age = (beams && rare).then(|| (now - item.drop_time).max(0.0));
                let (x, y) = (item.x as f32 + 0.5, item.y as f32 + 0.5);
                let c = self.ground_on_screen(x, y)?;
                let ring: Option<Vec<[f32; 2]>> = (0..20)
                    .map(|i| {
                        let a = i as f32 / 20.0 * std::f32::consts::TAU;
                        self.decal_on_screen((x, y), x + 0.45 * a.cos(), y + 0.45 * a.sin()).map(|(sx, sy)| [sx, sy])
                    })
                    .collect();
                Some(LootGlow { centre: [c.0, c.1], ring: ring?, rarity, beam_age })
            })
            .collect()
    }
}

impl App {
    /// d29 (TODO 17e): a window the menu opened (Quests, Party, Friends...) closed with its ✕ or B: the menu comes
    /// back on its home page
    pub(crate) fn menu_return_frame(&mut self) {
        let up = !self.open_windows().is_empty();
        match self.windows.menu.return_after {
            Some(false) if up => self.windows.menu.return_after = Some(true),
            Some(true) if !up => {
                self.windows.menu.return_after = None;
                if !self.windows.menu.is_open() && self.game.session.app_state == AppState::InGame {
                    self.windows.menu.reopen();
                    tracing::info!("menu: the window closed: back to the menu");
                }
            }
            _ => {}
        }
    }
}

impl App {
    /// cl (d57m): LT + D-pad fired set 1's D-pad slots before; now the D-pad follows the set. Once per character (on
    /// the console scheme), each empty D-pad slot of sets 2 and 3 takes set 1's (pad_layout::dpad_migration), saved
    /// on the server as any bar change is, so LT + D-pad keeps doing what it did; the ids done are kept in config.json
    pub(crate) fn pad_dpad_migration(&mut self) {
        if !self.console_scheme() {
            return;
        }
        let Some(char_id) = self.game.session.selected_character.as_ref().map(|c| c.gid) else {
            return;
        };
        if self.config.pad_dpad_migrated.contains(&char_id) {
            return;
        }
        let copies = layout::dpad_migration(&self.game.character.hotkeys);
        for &(to, from) in &copies {
            let content = self.game.character.hotkeys.get_slot(from);
            self.game.character.hotkeys.set_slot(to, content);
            let (is_skill, id, count) = self.game.character.hotkeys.to_server_format(to);
            self.pending_events.push(nostalre_game::event::GameEvent::RequestHotkeyChange {
                index: to as u16,
                is_skill: is_skill != 0,
                id,
                count,
            });
        }
        tracing::info!("pad: D-pad migration for character {char_id}: {} slot(s) copied {copies:?}", copies.len());
        self.config.pad_dpad_migrated.push(char_id);
        self.save_config_soon();
    }
}
