//! The frameless HUD (`docs/nostalre-hud.md`): text and bars straight on the world, laid out as FF14
//! places things. `HudLayout::Classic` keeps kRO's windows instead.
pub mod boss;
mod camera;
mod combo;
pub use combo::REFUSED_SECS;
mod corner;
pub mod deck;
pub(crate) mod mobile;
mod pad;
pub mod pad_bar;
mod party;
mod player;
pub mod style;
pub mod target;
mod touch;
pub mod transition;
pub mod loot;
pub mod quest;
pub mod instance;
pub mod toast;
pub mod slot_picker;
/// mH-4: use best potion (touch)
pub mod potion;

use crate::BuildCtx;
use crate::game::hotkey_bar::{DOCK_W, HotkeyDock};
pub use camera::CameraReadout;
use nostalre_game::data_table::DataTable;
pub use nostalre_game::display::HudLayout;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
pub use mobile::{ART_PATHS as MOBILE_ART_PATHS, ART_FILES as MOBILE_ART_FILES, RAIL as MOBILE_RAIL, RailButton, RailState};
pub use pad::{DPAD_GLYPHS as PAD_DPAD_GLYPHS, PadAim, PadHud, PadWheel, PadWheelIcon, PadWheelSlice, PadTarget, PadTargetKind, SKILL_GLYPHS as PAD_SKILL_GLYPHS};
pub use touch::{LEFT_COLUMN_H as TOUCH_LEFT_COLUMN_H, SlotFace, TouchInput, TouchSlots};
pub use deck::{DECK_SLOTS, DeckButton, DeckInput, DeckLayout};

/// A cast in progress, read from the caster's entity
#[derive(Debug, Clone, PartialEq)]
pub struct CastInfo {
    pub name: String,
    pub remaining: f32,
    pub total: f32,
}

impl CastInfo {
    pub fn progress(&self) -> f32 {
        if self.total <= 0.0 {
            1.0
        } else {
            (1.0 - self.remaining / self.total).clamp(0.0, 1.0)
        }
    }
}

/// Another unit as the HUD names it: its HP as a ratio when the server has told us
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub name: String,
    pub hp: Option<f32>,
}

/// The HUD's target (`docs/nostalre-hud.md`, "The target")
#[derive(Debug, Clone, PartialEq)]
pub struct TargetInfo {
    /// Its id: a new target starts its HP trail afresh
    pub id: u32,
    pub unit: Unit,
    pub level: Option<u16>,
    pub boss: bool,
    pub cast: Option<CastInfo>,
    /// Whom it is attacking or casting on
    pub target: Option<Unit>,
    /// d27: a monster's level, element, race and size, and how the attack meets it (the map server's answer)
    pub matchup: Option<MatchupView>,
    /// d27c: its HP as numbers (current, max) when the server gave them: the HP packet, else the matchup's answer
    pub hp_numbers: Option<(u32, u32)>,
}

/// d27 (TODO 15b): a target's matchup as the plates show it
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MatchupView {
    /// "Lv 3 · Earth 1 · Plant · Small"
    pub summary: String,
    /// The same without the level (the touch plate names the level beside the name)
    pub kind: String,
    /// The attack's element ("Fire")
    pub attack: String,
    /// attr_fix: the attack's element against the monster's, percent
    pub rate: i32,
    /// The weapon's size modifier, percent
    pub size: i32,
    /// Element × size: the verdict chip
    pub total: i32,
    /// The breakdown (the controller's expanded plate)
    pub lines: Vec<String>,
}

impl MatchupView {
    pub fn of(m: &nostalre_game::server_query::MatchupResult) -> Self {
        use nostalre_game::server_query::{element_name, race_name, size_name, weapon_name};
        let mut kind = format!("{} {} · {} · {}", element_name(m.def_ele), m.ele_lv, race_name(m.race), size_name(m.size));
        if m.boss {
            kind.push_str(" · Boss");
        }
        // fx1 (rv1 D2): as factors ("Element: Neutral → Poison 1 ×1"), not a debug line of percents
        let x = |p: i32| {
            let k = format!("{:.2}", f64::from(p) / 100.0);
            format!("×{}", k.trim_end_matches('0').trim_end_matches('.'))
        };
        let lines = vec![
            format!("Element: {} vs {} {} {}", element_name(m.atk_ele), element_name(m.def_ele), m.ele_lv, x(m.attr_rate)),
            format!("Size: {} vs {} {}", weapon_name(m.weapon), size_name(m.size), x(m.size_rate)),
            format!("Total {}", x(m.total())),
        ];
        Self {
            summary: format!("Lv {} · {kind}", m.level),
            kind,
            attack: element_name(m.atk_ele).to_string(),
            rate: m.attr_rate,
            size: m.size_rate,
            total: m.total(),
            lines,
        }
    }
}

/// Where the player stands
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub map: String,
    pub x: u16,
    pub y: u16,
}

/// A map's name as the player reads it, else its file name
pub fn place_name<'a>(data: &'a DataTable, map: &'a str) -> &'a str {
    let display = data.map_name.as_ref().and_then(|t| t.display_name(map));
    // ux (from wm): the warper's name where it only adds to kRO's ("Hugel Field 6", as the World Map says it)
    if let Some(d) = display
        && let Some(w) = nostalre_game::navigation::world::World::refined_name(map, d)
    {
        return w;
    }
    display.unwrap_or(map)
}

/// fx1 (rv1 A3): the map's name on the minimap's plate: without its subtitle ("Prontera, Capital of Rune Midgard" is
/// "Prontera"; the area banner and the World Map keep the whole name), so the plate's coordinates are never cut
pub fn plate_name<'a>(data: &'a DataTable, map: &'a str) -> &'a str {
    short_plate(place_name(data, map))
}

fn short_plate(name: &str) -> &str {
    match name.split_once(", ") {
        Some((head, _)) if !head.is_empty() => head,
        _ => name,
    }
}

/// fx1 (rv1 A8): how strongly the screen's edges glow red at this HP (0: none): from under 30%, pulsing, faster under
/// 15%
pub fn low_hp_pulse(hp: u32, max: u32, t: f32) -> f32 {
    if max == 0 || hp == 0 {
        return 0.0;
    }
    let r = hp as f32 / max as f32;
    if r >= 0.3 {
        return 0.0;
    }
    let speed = if r < 0.15 { 9.0 } else { 5.0 };
    0.55 + 0.45 * (t * speed).sin()
}

/// fx1 (rv1 A8): the red glow round the screen's edges at low HP (the game's part, `h` tall), under the HUD
fn low_hp_vignette(ui: &mut UiFrame, ctx: &BuildCtx, h: f32) {
    let k = low_hp_pulse(ctx.character.hp, ctx.character.max_hp, ui.elapsed_secs);
    if k <= 0.0 {
        return;
    }
    let w = ui.ctx.screen_width;
    let steps = 10;
    let depth = (w.min(h) * 0.12).floor();
    for i in 0..steps {
        let d = depth * i as f32 / steps as f32;
        let band = depth / steps as f32;
        let a = 0.42 * k * (1.0 - i as f32 / steps as f32).powi(2);
        let c = [0.85, 0.05, 0.05, a];
        crate::glass::fill(ui, Rect::new(d, d, w - 2.0 * d, band), c);
        crate::glass::fill(ui, Rect::new(d, h - d - band, w - 2.0 * d, band), c);
        crate::glass::fill(ui, Rect::new(d, d + band, band, h - 2.0 * d - 2.0 * band), c);
        crate::glass::fill(ui, Rect::new(w - d - band, d + band, band, h - 2.0 * d - 2.0 * band), c);
    }
}

/// d23: the controller's minimap, this much of the touch HUD's
const PAD_MAP_SCALE: f32 = 0.75;

/// tw: the touch wheel's slices as targets (7040 + slice), its middle and its page arrows
pub const WHEEL_SLICE_BASE: u32 = 7040;
pub const WHEEL_CENTRE_ID: WidgetId = WidgetId(7053);
pub const WHEEL_PREV_ID: WidgetId = WidgetId(7054);
pub const WHEEL_NEXT_ID: WidgetId = WidgetId(7055);
/// kbm: the wheel up by mouse: the whole screen is its (a click outside closes it, none reaches the world)
pub const WHEEL_COVER_ID: WidgetId = WidgetId(7056);

/// tw: Chat's one-time hint: a small dark pill over it, "Hold for quick menu" (fe: was "Hold: wheel"), kept on `screen`.
/// fx3 (rv3 F12): its tail points at Chat. Landscape it is two short lines starting at Chat's left (it lay across the
/// stick); upright it sits over the world just above the deck (it covered the target plate)
fn wheel_hint(ui: &mut UiFrame, chat: Rect, screen: (f32, f32, f32, f32), ceiling: Option<f32>) {
    let (r, scale, lines) = wheel_hint_rect(ui, chat, screen, ceiling);
    let pulse = 0.85 + 0.15 * (ui.elapsed_secs * 3.0).sin();
    let fill = [0.02, 0.04, 0.1, 0.72 * pulse];
    crate::glass::push(ui, crate::glass::rounded(r, 12.0, fill));
    // the tail, down towards Chat
    let tx = (chat.x + chat.w / 2.0).clamp(r.x + 14.0, r.x + r.w - 14.0);
    // a short tail only: lifted over the quest card the pill is far from Chat, and a long spike would cross the card
    let tip = (chat.y - 4.0).max(r.y + r.h + 4.0).min(r.y + r.h + 12.0);
    crate::glass::push(ui, crate::glass::triangle([tx - 7.0, r.y + r.h], [tx + 7.0, r.y + r.h], [tx, tip], fill));
    let lh = crate::glass::line(ui, scale);
    let top = r.y + ((r.h - lh * lines.len() as f32) / 2.0).floor();
    for (k, l) in lines.iter().enumerate() {
        let tw = crate::glass::measure_bold(ui, l, scale);
        crate::glass::text_bold(ui, (r.x + (r.w - tw) / 2.0).floor(), crate::glass::baseline(ui, top + k as f32 * lh, scale), l, [1.0, 0.92, 0.7, 1.0], scale);
    }
}

/// fx3 (rv3 F12): where the hint goes, its text size and lines
/// `ceiling`: the landscape stick's top (the pill stays above it, its tail reaching down to Chat)
fn wheel_hint_rect(ui: &UiFrame, chat: Rect, screen: (f32, f32, f32, f32), ceiling: Option<f32>) -> (Rect, f32, Vec<&'static str>) {
    let scale = 0.82;
    let upright = screen.3 > screen.2;
    let lines: Vec<&'static str> = if upright { vec!["Hold for quick menu"] } else { vec!["Hold for", "quick menu"] };
    let tw = lines.iter().map(|l| crate::glass::measure_bold(ui, l, scale)).fold(0.0, f32::max);
    let lh = crate::glass::line(ui, scale);
    let (w, h) = ((tw + 20.0).ceil(), (lh * lines.len() as f32 + 8.0).ceil().max(26.0));
    let min_x = screen.0 + 4.0;
    let max_x = (screen.0 + screen.2 - w - 4.0).max(min_x);
    let (x, bottom) = if upright {
        // over the world, clear of the deck's vitals and target strip
        ((chat.x + (chat.w - w) / 2.0).clamp(min_x, max_x), chat.y - deck::ABOVE_BUTTONS - 10.0)
    } else {
        ((chat.x - 4.0).clamp(min_x, max_x), (chat.y - 10.0).min(ceiling.map_or(f32::MAX, |c| c - 6.0)))
    };
    (Rect::new(x.floor(), (bottom - h).floor(), w, h), scale, lines)
}

/// What the client knows that `BuildCtx` does not carry, set each frame before `build`
#[derive(Debug, Default)]
pub struct HudInput {
    /// Round trip to the server, once the clock is synced
    pub ping_ms: Option<u32>,
    pub place: Option<Place>,
    /// Where the chat was drawn last frame, for the shade behind it
    pub chat: Option<Rect>,
    pub player_cast: Option<CastInfo>,
    pub target: Option<TargetInfo>,
    /// Monsters whose last attack went at the player
    pub attackers: Vec<Unit>,
    /// The camera, while a controller or the on-screen controls move it
    pub camera: Option<CameraReadout>,
    /// What the on-screen controls' slot buttons show, while they are on screen
    pub touch_slots: TouchSlots,
    /// iOS HUD (d17): an NPC conversation is under way (its dialog, deal, prompt or shop): the controls that would
    /// open another window or act in the world wait, the level-up pills are not drawn
    pub talking: bool,
    /// au: auto-potion is on for HP, for SP (the potion buttons wear a gold "A")
    pub auto_potion: [bool; 2],
    /// ta: how wide the level-up pills beside the status card were drawn last frame (0: none): the target's plate
    /// starts after them
    pub levelup_w: f32,
    /// iOS HUD (d17): the colours of the marks the server put on the minimap (`viewpoint`), for the collapsed
    /// map's medallion
    pub map_marks: Vec<[f32; 3]>,
    /// d18 (iOS): controller mode: the controller's HUD (bar, glyphs, the target's ring) instead of the touch
    /// controls
    pub pad: Option<PadHud>,
    /// d27b: the area banner is up (the target frame waits for it)
    pub banner: bool,
    /// d27b: the controller asked for the target frame's breakdown (R3 held); taken by the frame
    pub toggle_breakdown: bool,
    /// d28: the drops on the ground, their rings projected by the client
    pub loot_glows: Vec<loot::LootGlow>,
    /// d28: the tracked quest, its next step and the way to it
    pub quest: Option<quest::QuestTracker>,
    /// mD: "take me there" under way: the strip in the upper middle
    pub travel: Option<quest::TravelBanner>,
    /// sx: a memorial dungeon's name and state: a strip under "take me there"'s
    pub instance: Option<quest::TravelBanner>,
    /// d56b: a boss's warned cast (mG-6): the large card in the upper middle, over everything
    pub boss: Option<boss::BossBanner>,
    /// d29: the chat's line is being typed (its input row, under the lines, is in use)
    pub chat_typing: bool,
    /// pI: the portrait deck's slots: the hotbar set's twelve (`touch_slots.set`)
    pub deck_faces: [Option<SlotFace>; DECK_SLOTS],
    /// tw: the wheel opened by touch (Chat held), drawn over the touch HUD or the portrait game; the client fills it
    /// from the same pages as the controller's
    pub touch_wheel: Option<PadWheel>,
    /// tw: the one-time hint by Chat ("Hold for quick menu"), while the client shows it
    pub wheel_hint: bool,
    /// fx1 (rv1 F4): a modal is up (the death dialog): the toasts wait for it
    pub modal: bool,
    /// fx1: the touch Target button's pick, ringed and named (an NPC or item has no target frame)
    pub touch_target: Option<PadTarget>,
    /// fx1 (rv1 B3): a skill with no target in reach: its slot shakes a moment (the skill, when)
    pub shake: Option<(nostalre_game::hotkey::HotkeySlotContent, std::time::Instant)>,
    /// fx3 (rv3 F10): an NPC is talking (its dialog is up): reward toasts and the level banner wait for it to end
    pub npc_dialog: bool,
}

/// The windows the HUD draws in its own places: the skill rows (`hotkey_rows` of them), the minimap; a tap on
/// its menu line
#[derive(Debug, Clone, Copy)]
pub struct HudPlacement {
    pub hotkeys: HotkeyDock,
    pub minimap: Rect,
    /// "Esc  Menu" (iOS: the Menu button) was tapped
    pub menu_tapped: bool,
    /// iOS: the Items button was tapped
    pub items_tapped: bool,
    /// iOS HUD: a rail button was tapped
    pub rail: Option<RailButton>,
    /// iOS HUD: the chat button was tapped
    pub chat_tapped: bool,
    /// iOS HUD: where the chat's lines and input go (right of the rail, under the status card)
    pub chat_area: Option<Rect>,
    /// iOS HUD: the map is collapsed to its medallion (the minimap window is not drawn)
    pub map_collapsed: bool,
    /// iOS HUD: where the level-up buttons go
    pub levelup_area: Option<Rect>,
    /// pI: a portrait deck button was tapped
    pub deck_button: Option<DeckButton>,
}

#[derive(Debug, Default)]
pub struct Hud {
    pub layout: HudLayout,
    pub input: HudInput,
    /// Draw the on-screen controls while no controller was used last (a handheld)
    pub touch_controls: bool,
    /// The iOS HUD (`mobile.rs`): status card, rail, medallions. Set by the client
    pub mobile: bool,
    /// kbm (playtest: "keep the touch UI and just remove some of the overlay stuff"): mouse & keyboard mode, set by the
    /// client each frame: no touch controls; the key bar along the bottom, the portrait's wheel by mouse
    pub kbm: bool,
    /// kbm: the key bar's set, faces and click
    pub key_bar: pad_bar::KeyBar,
    /// kbm: the mouse's left button last frame (the wheel reads it as a finger)
    kbm_mouse_down: bool,
    /// The iOS HUD's art is loaded (else its controls are drawn from shapes)
    pub mobile_art: bool,
    /// The iOS HUD's rail: open or closed (the client keeps it across launches), its slide
    pub rail: RailState,
    /// The iOS HUD's map: collapsed to a compass medallion (the client keeps it across launches, d13)
    pub map_collapsed: bool,
    /// Portrait mode: shrink minimap before collapsing/hiding
    pub portrait_map_compact: bool,
    /// d19: controller mode: the map see-through over the world (L3 cycles full, see-through, collapsed)
    pub map_clear: bool,
    /// The iOS HUD: the client has the player's sprite to draw into the status card's portrait (d13)
    pub live_portrait: bool,
    /// Where the portrait's face was drawn this frame: (draw call index, face rect); the client puts the player's
    /// head there
    portrait_face: Option<(usize, Rect)>,
    touch: touch::TouchControls,
    touch_input: TouchInput,
    hp_trail: style::Trail,
    /// d27b: the top-centre target frame (its fade, its breakdown)
    target_frame: target::Frame,
    /// d27b: the target the frame shows first (the controller's soft-locked monster), set by the client
    pub focus_target: Option<u32>,
    /// d28: what came into the bag lately (the left feed)
    pub loot_feed: loot::LootFeed,
    /// d28/d29: a finger on the quest tracker this frame (a tap: open it or walk; held: untrack), taken by the client
    pub quest_taps: quest::TrackerTaps,
    /// mH-4: a potion button tapped this frame (HP or SP), taken by the client
    pub potion_tap: Option<nostalre_game::best_potion::Pool>,
    /// au: a potion button held long: auto-potion for that pool on or off, taken by the client
    pub potion_long: Option<nostalre_game::best_potion::Pool>,
    /// au: the potion buttons' long press
    potion_hold: potion::PotionHold,
    /// fx1 (rv1 D7): the potion button last tapped and when (a green flash on it)
    potion_flash: Option<(nostalre_game::best_potion::Pool, f32)>,
    /// mH-2: a pickup feed's equipment or card line tapped (its bag index), taken by the client
    pub feed_tap: Option<u16>,
    /// mD: the travel strip was tapped (stop), taken by the client
    pub travel_stop: bool,
    /// bw: the memorial dungeon's strip was tapped (its card), taken by the client
    pub instance_tap: bool,
    /// rt: the travel strip's height when the HUD drew it this frame (under the windows); the toasts go under it
    travel_h: Option<f32>,
    /// pB2: the feedback toasts (level up, quest done, stored, saved)
    pub toasts: toast::Toasts,
    /// pH: the picker a long press on an empty slot opens (the client opens it and feeds the controller's keys)
    pub slot_picker: slot_picker::SlotPicker,
    /// pH: what the HUD covered in the last frame it drew (the iOS HUD's blocks, the target frame), for the damage
    /// numbers to keep off
    keep_clear: Vec<Rect>,
    /// pI: the DS-style portrait layout (the client sets it: an upright iPhone, Settings › Display › Portrait
    /// layout on): the game on top with the controller-style HUD, the control deck below (`deck.rs`)
    pub portrait: bool,
    /// pI: what the deck asked in the last frame it was drawn
    deck_input: DeckInput,
    /// pI: the game's share of the screen's height in the last portrait frame (the world's projection keeps to it)
    region: Option<f32>,
}

impl Hud {
    /// d38c: the top target panel's rect (UI units) and fade this frame, for its frosted backdrop
    pub fn target_backdrop(&self) -> Option<(Rect, f32)> {
        self.target_frame.backdrop
    }

    pub fn is_modern(&self) -> bool {
        self.layout == HudLayout::Modern
    }

    /// The iOS HUD: the span (left, right) along the screen's bottom between the stick and the Attack cluster,
    /// where a window can dock clear of the controls (the NPC dialog); `None` with another HUD
    /// playtest (17 Nov, Windows pad): the controller bar's top (with room for its hint line), so the tip card and
    /// the like stay off the hotbar; None without the bar
    pub fn pad_bar_top(&self, ui: &UiFrame) -> Option<f32> {
        // kbm: the key bar's top
        if self.mobile && self.kbm && self.is_modern() && !self.portrait {
            return Some(pad_bar::KeyBarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y - 8.0);
        }
        let bar = self.input.pad.as_ref().is_some_and(|p| p.bar) && !self.shows_touch(ui.ctx.pad_labels);
        bar.then(|| pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y - 46.0)
    }

    pub fn bottom_lane(&self, ui: &UiFrame) -> Option<(f32, f32)> {
        if !self.mobile || !self.is_modern() {
            return None;
        }
        // pI: portrait: the game's part has no controls along its bottom (the deck is under it)
        if self.portrait {
            return Some((8.0, ui.ctx.screen_width - 8.0));
        }
        let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let layout = mobile::Layout::new(w, h, ui.touch_min(), style::line(ui));
        Some(layout.lane(h))
    }

    /// fx1 (rv1 F1, F2): where the area banner goes so it lies on no part of the HUD: by touch in landscape between
    /// the status card and the map, at 28% of the height; upright under the map in the game's part; else None (high
    /// in the middle, the controller's HUD leaves it clear)
    pub fn banner_place(&self, ui: &UiFrame) -> Option<transition::BannerPlace> {
        if !self.mobile || !self.is_modern() {
            return None;
        }
        let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        // fy1 (rv4 H2): in the top third, ending above the character's head (the character stands in the game's
        // middle, its head about a fifth of the height above it): upright left of the map from its top (the banner
        // lay across the character and the subtitle through its HP bar), landscape in the lane between the status
        // card and the map from under the target frame
        let head = |gh: f32| (gh * 0.30).floor();
        if self.portrait {
            let gh = self.region.map_or(h, |r| (h * r).floor());
            let layout = mobile::Layout::new(w, gh, ui.touch_min(), style::line(ui));
            let m = layout.minimap;
            let map_left = m.x + m.w - (m.w * PAD_MAP_SCALE).round() - 8.0;
            let top = (layout.map_top() + 4.0).floor();
            let (l, r) = (8.0, (map_left - 12.0).floor());
            return Some(transition::BannerPlace { top, cx: ((l + r) / 2.0).floor(), max_w: r - l, max_h: (head(gh) - top).max(60.0) });
        }
        if !self.shows_touch(ui.ctx.pad_labels) {
            return None;
        }
        let layout = mobile::Layout::new(w, h, ui.touch_min(), style::line(ui));
        let (l, r) = layout.top_lane();
        let frame_bottom = self.target_frame.backdrop.filter(|b| b.1 > 0.05).map_or(0.0, |b| b.0.y + b.0.h);
        let top = (frame_bottom + 6.0).max(10.0);
        Some(transition::BannerPlace { top: top.floor(), cx: ((l + r) / 2.0).floor(), max_w: (r - l).max(200.0), max_h: (head(h) - top).max(56.0) })
    }

    /// tw: Chat was held long enough: the client opens the wheel (once)
    pub fn take_wheel_opened(&mut self) -> bool {
        self.touch.take_wheel_opened()
    }

    /// tw: what the fingers asked of the touch wheel since the last take
    pub fn take_wheel_events(&mut self) -> Vec<nostalre_game::touch_wheel::TouchWheelEvent> {
        self.touch.take_wheel_events()
    }

    /// The iOS HUD: the span (left, right) along the screen's top between the status card and the map, where a
    /// window rises clear of them (a prompt above the on-screen keyboard); `None` with another HUD
    pub fn top_lane(&self, ui: &UiFrame) -> Option<(f32, f32)> {
        if !self.mobile || !self.is_modern() {
            return None;
        }
        if self.portrait {
            return Some((8.0, ui.ctx.screen_width - 8.0));
        }
        let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        Some(mobile::Layout::new(w, h, ui.touch_min(), style::line(ui)).top_lane())
    }

    /// The on-screen controls are drawn: a frameless HUD on a touch screen, no controller used last
    pub fn shows_touch(&self, pad_labels: bool) -> bool {
        // kbm: none in mouse & keyboard mode
        self.is_modern() && self.touch_controls && !pad_labels && !self.portrait && !self.kbm
    }

    /// fx1: the touch controls (landscape) were drawn last frame (the zones they own are there)
    pub fn touch_input_shown(&self) -> bool {
        !self.portrait && !self.touch.zones().is_empty()
    }

    /// pI: what the portrait deck asked in the last frame it was drawn (nothing once it is not)
    pub fn deck_input(&self) -> DeckInput {
        self.deck_input
    }

    /// pI: the game's share of the screen's height while the portrait deck is up (None: the whole screen)
    pub fn scene_region(&self) -> Option<f32> {
        self.region.filter(|_| self.portrait)
    }

    /// What the on-screen controls asked in the last frame the HUD was drawn; nothing once it is not
    pub fn touch_input(&self) -> TouchInput {
        self.touch_input
    }

    /// Where the on-screen controls were last drawn: a finger landing there is theirs, not the mouse
    pub fn touch_zones(&self) -> &[Rect] {
        self.touch.zones()
    }

    /// The iOS HUD: where this frame's status card wants the player's head (draw call index, the round face's
    /// rect); none while the HUD is not drawn or the bundle's art stands in
    pub fn portrait_face(&self) -> Option<(usize, Rect)> {
        self.portrait_face
    }

    /// pB2: notices a level or a quest done, then draws the toasts in the upper middle (under the
    /// target frame's row, clear of the area banner's name); called after every window, so they show over them.
    /// Never takes a tap
    pub fn toasts(&mut self, ui: &mut UiFrame, ctx: &BuildCtx) {
        self.toasts.watch(ctx);
        // fx1 (rv1 D1): a boss's arrival is a moment: its name as a banner, once
        if let Some(t) = self.input.target.as_ref().filter(|t| t.boss) {
            self.toasts.boss_arrived(t.id, &t.unit.name);
        }
        // d56b: a boss's warned cast first, over every window and control, high up and clear of the player in the
        // middle; the strip and the toasts under it
        if let Some(b) = &self.input.boss {
            let (bt, cx, max_w) = boss_place(ui, b, &self.keep_clear);
            boss::draw(ui, b, bt, cx, max_w);
        }
        let mut top = self.strip_top(ui);
        // mD: "take me there": its strip where the toasts start, the toasts under it. rt: the HUD draws it, under
        // the windows (`travel_strip`); here only with the classic layout (no HUD of ours), and a tap on a window
        // over it is the window's
        if let Some(h) = self.travel_h.take() {
            top += h + 8.0;
        } else if let Some(b) = &self.input.travel
            && !self.is_modern()
        {
            let r = travel_rect(ui, b, top);
            if quest::travel_banner(ui, b, r) {
                self.travel_stop = true;
            }
            top += r.h + 8.0;
        }
        // fx1 (rv1 F5): a level up's banner, where the area's goes (after it, never over a modal)
        if self.toasts.level_banner.is_some() && !self.input.banner && !self.input.modal && !self.input.npc_dialog {
            let place = self.banner_place(ui);
            let now = ui.elapsed_secs;
            if let Some((title, sub, born)) = &mut self.toasts.level_banner {
                let t = now - *born.get_or_insert(now);
                if t >= transition::BANNER_SECS {
                    self.toasts.banner_done();
                } else {
                    transition::banner_at(ui, title, Some(sub.as_str()), t, place);
                }
            }
        }
        if self.toasts.is_empty() {
            return;
        }
        // fx1 (rv1 F2, F4): a toast waits while the area banner is up (they piled on each other upright) and while
        // the death dialog is (it lay across the dialog's edge); its time starts when it is first drawn
        if self.input.banner || self.input.modal || self.input.npc_dialog {
            return;
        }
        // the iOS HUD: clear of the level-up pills at the right of the middle
        let right = (self.mobile && self.is_modern()).then(|| {
            mobile::Layout::new(ui.ctx.screen_width, ui.ctx.screen_height, ui.touch_min(), style::line(ui)).levelup.x - 12.0
        });
        self.toasts.draw(ui, top, right);
    }

    /// Where the strip and the toasts start: the upper middle, under a boss's warned cast
    fn strip_top(&self, ui: &UiFrame) -> f32 {
        let mut top = (ui.ctx.screen_height * 0.24).max(96.0).floor();
        // fx1 (rv1 F6): one home for the toasts: landscape by touch right under the target frame's row (the middle
        // of the screen is the fight's); upright under the map's row
        if self.mobile && self.is_modern() {
            if self.portrait {
                let gh = self.region.map_or(ui.ctx.screen_height, |r| (ui.ctx.screen_height * r).floor());
                let l = mobile::Layout::new(ui.ctx.screen_width, gh, ui.touch_min(), style::line(ui));
                top = (l.map_top() + (l.minimap.w * PAD_MAP_SCALE).round() + 12.0 + 3.0 * style::line(ui) + 10.0).floor();
            } else if self.shows_touch(ui.ctx.pad_labels) {
                let frame_bottom = self.target_frame.backdrop.filter(|b| b.1 > 0.05).map_or(0.0, |b| b.0.y + b.0.h);
                top = (frame_bottom.max(10.0 + 3.0 * style::line(ui)) + 10.0).floor();
            }
        }
        if let Some(b) = &self.input.boss
            && b.alpha > 0.0
        {
            let (bt, _, max_w) = boss_place(ui, b, &self.keep_clear);
            top = top.max(bt + boss::size(ui, b, max_w).1 + 10.0);
        }
        top
    }

    /// rt: "take me there"'s strip, drawn with the HUD (after its other parts, before every window): a sheet or a
    /// window opened over it covers it and keeps its taps, as with the quest tracker. Not drawn while the HUD is
    /// not (the menu covers the HUD)
    fn travel_strip(&mut self, ui: &mut UiFrame) {
        self.travel_h = None;
        let mut top = self.strip_top(ui);
        if let Some(b) = &self.input.travel {
            let r = travel_rect(ui, b, top);
            if quest::travel_banner(ui, b, r) {
                self.travel_stop = true;
            }
            self.travel_h = Some(r.h);
            top += r.h + 8.0;
        }
        // sx: the memorial dungeon's strip, under it; the toasts start under both
        if let Some(b) = &self.input.instance {
            let sw = ui.ctx.screen_width;
            let (w, h) = instance::size(ui, b, (sw * 0.6).max(280.0).min(sw - 16.0));
            let r = Rect::new(((sw - w) / 2.0).floor(), top, w, h);
            if instance::tapped(ui, r) {
                self.instance_tap = true;
            }
            instance::draw(ui, b, r);
            self.travel_h = Some(self.travel_h.map_or(h, |t| t + 8.0 + h));
        }
    }

    /// pH: the screen's parts the HUD covered in the last frame it drew (UI units): the status card, the map, the
    /// hotbar (the touch arc or the controller's bar), the stick, the target frame. Empty while it is not drawn
    pub fn keep_clear(&self) -> &[Rect] {
        &self.keep_clear
    }

    /// The HUD is not drawn this frame (the menu covers it, the classic layout): no control stays held
    pub fn hidden(&mut self) {
        self.keep_clear.clear();
        self.travel_h = None;
        self.deck_input = DeckInput::default();
        self.portrait_face = None;
        self.touch_input = TouchInput::default();
        self.touch.hide();
    }

    /// Draws the HUD and returns where the windows it places go
    pub fn build(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, hotkey_rows: usize) -> HudPlacement {
        let placement = self.build_parts(ui, ctx, hotkey_rows);
        self.travel_strip(ui);
        placement
    }

    fn build_parts(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, hotkey_rows: usize) -> HudPlacement {
        self.portrait_face = None;
        if self.mobile && self.portrait && deck::fits(ui.ctx.screen_width, ui.ctx.screen_height) {
            return self.build_portrait(ui, ctx);
        }
        self.deck_input = DeckInput::default();
        if self.mobile {
            return self.build_mobile(ui, ctx);
        }
        if let Some(chat) = self.input.chat {
            style::corner_scrim(ui, chat);
        }
        party::build(ui, ctx, &self.input.attackers);
        let plate = target::build(ui, self.input.target.as_ref(), &mut self.target_frame);
        let minimap = corner::build(ui, ctx, &self.input);
        let (menu_tapped, items_tapped) = corner::wallet(ui, ctx);
        let hotkeys = player::build(ui, ctx, &self.input, hotkey_rows, &mut self.hp_trail);
        if let Some(readout) = &self.input.camera {
            camera::readout(ui, readout, plate);
        }
        // the skill rows and the gauges under them, down to the screen's bottom
        let dock_h = ui.ctx.screen_height - hotkeys.y;
        let dock = Rect::new(hotkeys.x, hotkeys.y, DOCK_W, dock_h);
        self.touch_input = TouchInput::default();
        if self.shows_touch(ui.ctx.pad_labels) {
            let slots = &self.input.touch_slots;
            self.touch_input = self.touch.build(ui, minimap, dock, slots);
        } else if self.touch_controls && !self.kbm {
            self.touch.rest(ui, minimap, dock);
        } else {
            self.touch.hide();
        }
        HudPlacement {
            hotkeys,
            minimap,
            menu_tapped,
            items_tapped,
            rail: None,
            chat_tapped: false,
            chat_area: None,
            map_collapsed: false,
            levelup_area: None,
            deck_button: None,
        }
    }

    /// pI: the portrait layout: the game's part on top laid out as a screen of its own (the map top right as the
    /// controller's, the soft target's ring and plate, the buffs, the quest tracker, the pickups, the cast, the
    /// chat's lines bottom left), then the deck under it
    fn build_portrait(&mut self, ui: &mut UiFrame, ctx: &BuildCtx) -> HudPlacement {
        self.keep_clear.clear();
        let (w, full_h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let deck = DeckLayout::new(w, full_h, ui.touch_min());
        self.region = Some(deck.region());
        let gh = deck.game.h;
        ui.ctx.screen_height = gh;
        let line = style::line(ui);
        let mut layout = mobile::Layout::new(w, gh, ui.touch_min(), line);
        low_hp_vignette(ui, ctx, gh);
        loot::glows(ui, &self.input.loot_glows);
        // Portrait: interactive minimap with normal -> compact -> collapsed/hidden cycle
        let m = layout.minimap;
        let scale = if self.portrait_map_compact {
            PAD_MAP_SCALE * 0.68
        } else {
            PAD_MAP_SCALE
        };
        let side = (m.w * scale).round().max(48.0);
        layout.minimap = Rect::new(m.x + m.w - side, m.y, side, side);
        let base = layout.minimap.w + 16.0 + (w - 8.0 - (layout.minimap.x + layout.minimap.w + 8.0)).max(0.0);
        let panel_w = mobile::pad_panel_w(ui, ctx, &self.input, base, layout.map_panel.w);
        let name_lines = mobile::pad_name_lines(ui, ctx, &self.input, panel_w) as f32;
        let panel_h = layout.minimap.h + 12.0 + (1.0 + name_lines) * line + 4.0;

        let (map, portrait_zone, portrait_zones, portrait_tap_medallion, portrait_tap_shrink, portrait_tap_handle) =
            if self.map_collapsed {
                let med = layout.map_medallion;
                let back_r = Rect::new(
                    (med.x - 12.0).max(2.0),
                    (med.y - 12.0).max(2.0),
                    med.w + 24.0,
                    med.h + 24.0,
                );
                let hit_r = ui.touch_hit(back_r);
                let finger_hit = ui.ctx.fingers.iter().any(|f| f.landed && hit_r.contains(f.x, f.y));
                let mouse_hit = ui.ctx.mouse_clicked && hit_r.contains(ui.ctx.mouse_x, ui.ctx.mouse_y);
                let held = ui.ctx.fingers.iter().any(|f| !f.lifted && hit_r.contains(f.x, f.y))
                    || (ui.ctx.mouse_down && hit_r.contains(ui.ctx.mouse_x, ui.ctx.mouse_y));
                mobile::glass(ui, back_r, back_r.w / 2.0, 0.72);
                mobile::folded_map(ui, med, self.mobile_art, held);
                (
                    back_r,
                    hit_r,
                    vec![med, back_r, hit_r],
                    finger_hit || mouse_hit,
                    false,
                    false,
                )
            } else {
                let mm = layout.minimap;
                let right = mm.x + mm.w + 8.0 + (w - 8.0 - (mm.x + mm.w + 8.0)).max(0.0);
                let panel = Rect::new(right - panel_w, layout.map_top(), panel_w, panel_h);
                mobile::map_panel_in(ui, ctx, &self.input, &layout, panel, !self.map_clear, true);

                let handle_sz = ui.touch_min().max(36.0).min(44.0);
                let handle_r = Rect::new(
                    (panel.x - handle_sz * 0.45).max(4.0),
                    (panel.y + panel.h - handle_sz * 0.85).min(gh - handle_sz - 4.0),
                    handle_sz,
                    handle_sz,
                );
                let handle_hit = ui.touch_hit(handle_r);

                let handle_tap = ui.ctx.fingers.iter().any(|f| f.landed && handle_hit.contains(f.x, f.y))
                    || (ui.ctx.mouse_clicked && handle_hit.contains(ui.ctx.mouse_x, ui.ctx.mouse_y));
                let handle_held = ui.ctx.fingers.iter().any(|f| !f.lifted && handle_hit.contains(f.x, f.y))
                    || (ui.ctx.mouse_down && handle_hit.contains(ui.ctx.mouse_x, ui.ctx.mouse_y));

                let d = (handle_r.w * 0.68).floor();
                let c = mobile::centred_in(handle_r, d);
                mobile::round_glass(ui, c, handle_held);
                let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
                let dy = if self.portrait_map_compact { 1.0 } else { -1.0 };
                mobile::chevron(
                    ui,
                    cx,
                    cy + if self.portrait_map_compact { 1.0 } else { -1.0 },
                    0.0,
                    dy,
                    (d * 0.44).floor(),
                    [46.0 / 255.0, 72.0 / 255.0, 120.0 / 255.0, 1.0],
                );
                (
                    panel,
                    handle_hit,
                    vec![handle_r, handle_hit],
                    false,
                    false,
                    handle_tap,
                )
            };
        self.keep_clear.push(map);
        // the soft target's ring and plate, a ground skill's reticle
        if let Some(pad) = &self.input.pad {
            // fy1 (rv4 H7): the damage numbers keep off the target's tag (its name sat on the "700")
            // fy1: off the level-up chips under the map too (the tag's name sat under "+45 Stats")
            let chips_w = 210.0f32.min(w - 16.0);
            let chips = Rect::new((w - 8.0 - chips_w).floor(), (map.y + map.h + 8.0).floor(), chips_w, (line + 4.0).floor());
            if let Some(t) = &pad.target
                && let Some(tag) = pad::target(ui, pad.style, t, &[map, chips])
            {
                self.keep_clear.push(tag);
            }
            if let Some(aim) = &pad.aim {
                pad::reticle(ui, pad.style, aim);
            }
        }
        // fx1 (rv1 K1): the controller's wheel (View held) in the game's part (it was opened and not drawn)
        let pad_wheel = self.input.pad.as_ref().and_then(|p| p.wheel.clone().filter(|w| !w.touch).map(|w| (p.style, w)));
        if let Some(readout) = &self.input.camera {
            camera::readout(ui, readout, None);
        }
        // the buffs along the top left, clear of the map
        mobile::buffs_row(ui, ctx, 8.0, 8.0, (map.x - 24.0).max(80.0));
        // the chat's lines at the bottom left of the game's part
        let chat_h = (5.0 * line + crate::game::chat_window::INPUT_H).min(gh * 0.42).floor();
        // fx1 (rv1 E3): the chat bottom left, the pickups bottom right: they no longer share the strip
        let chat_area = Rect::new(8.0, (gh - 8.0 - chat_h).floor(), (w * 0.56).floor(), chat_h);
        // the quest tracker, the left edge between the buffs and the chat
        // fy1 (rv4 H2): upright the level-up / quest banner takes the top left: the card waits under it
        if let Some(q) = &self.input.quest
            && !self.input.banner
            && self.toasts.level_banner.is_none()
            && !self.input.chat_typing
        {
            let (top, bottom) = (8.0 + 2.0 * 30.0, chat_area.y - 4.0);
            // qk: compact (it was up to 280)
            let tw = (w * 0.5).clamp(180.0, 250.0).floor();
            let mut q = q.clone();
            let mut h = 0.0;
            for n in [3usize, 2] {
                q.max_lines = n;
                h = quest::card_height(ui, &q, tw);
                if h <= bottom - top {
                    break;
                }
            }
            if q.expanded && h > bottom - top {
                q.expanded = false;
            }
            let rw = if q.expanded { tw } else { quest::icon_size(ui) };
            if !q.expanded {
                h = rw;
            }
            // qk: by touch no folded icon: the card or nothing
            if bottom - top >= h && (q.expanded || ui.ctx.pad_labels) {
                let r = Rect::new(8.0, top, rw, h);
                let taps = quest::tracker(ui, &q, r);
                if taps.tap || taps.hold {
                    self.quest_taps = taps;
                }
            }
        }
        // the pickups and the cast at the bottom middle of the game's part
        if !self.loot_feed.is_empty() {
            let fw = (w * 0.4).min(320.0).floor();
            let pad = self.input.pad.as_ref().map(|p| p.style).filter(|_| ui.ctx.pad_labels);
            if let Some(i) = loot::feed(ui, &mut self.loot_feed, (w - fw - 8.0).floor(), gh - 12.0, fw, pad) {
                self.feed_tap = Some(i);
            }
        }
        if let Some(cast) = &self.input.player_cast {
            player::cast_bar(ui, cast, gh - 16.0);
        }
        // the level-up pills under the map
        // fx1 (rv1 L6): the points as the small chips ("+15 Stats") under the map, not a big blue button
        let chip_h = (line + 4.0).floor();
        let chips_w = 210.0f32.min(w - 16.0);
        let levelup = Rect::new((w - 8.0 - chips_w).floor(), (map.y + map.h + 8.0).floor(), chips_w, chip_h);
        if let Some((r, fade)) = self.target_frame.backdrop
            && fade > 0.05
        {
            self.keep_clear.push(r);
        }
        ui.ctx.screen_height = full_h;
        // the deck
        self.touch_input = TouchInput::default();
        let a_verb = self.input.pad.as_ref().and_then(|p| p.target.as_ref()).map(|t| t.kind.verb());
        self.deck_input = deck::build(ui, ctx, &deck, &self.input, &mut self.touch, self.mobile_art, a_verb, self.input.talking);
        for zr in portrait_zones.into_iter().chain(std::iter::once(portrait_zone)) {
            if !self.touch.zones.iter().any(|r| {
                (r.x - zr.x).abs() < 0.5
                    && (r.y - zr.y).abs() < 0.5
                    && (r.w - zr.w).abs() < 0.5
                    && (r.h - zr.h).abs() < 0.5
            }) {
                self.touch.zones.push(zr);
            }
        }
        if portrait_tap_medallion {
            self.map_collapsed = false;
            self.portrait_map_compact = false;
            ui.ctx.mouse_clicked = false;
        }
        if portrait_tap_shrink {
            self.portrait_map_compact = !self.portrait_map_compact;
            ui.ctx.mouse_clicked = false;
        }
        if portrait_tap_handle {
            if !self.portrait_map_compact {
                self.portrait_map_compact = true;
            } else {
                self.portrait_map_compact = false;
                self.map_collapsed = true;
            }
            ui.ctx.mouse_clicked = false;
        }
        // tw: the touch wheel in the game's part, over the deck too (a tap there closes it)
        self.touch_wheel(ui, (0.0, 0.0, w, gh), (0.0, 0.0, w, full_h), None);
        if let Some((style_, pw)) = pad_wheel {
            let g = nostalre_game::touch_wheel::WheelGeom::new(pw.slices.len(), (0.0, 0.0, w, gh), None);
            pad::wheel(ui, style_, &pw, self.mobile_art, &g);
        }
        // le: the deck's potion buttons go the landscape ones' way (client: use_best_potion)
        // ux (from au): a tap drinks on its release, so holding a button to turn auto-potion on or off drinks nothing
        self.potion_hold.finger(ui.ctx.mouse_down);
        if let Some(pool) = self.potion_hold.frame(self.deck_input.potion_held, ui.elapsed_secs) {
            self.potion_long = Some(pool);
        }
        if let Some(pool) = self.potion_hold.take_tap() {
            self.potion_tap = Some(pool);
        }
        self.keep_clear.push(deck.deck);
        HudPlacement {
            hotkeys: HotkeyDock { x: w, y: full_h },
            minimap: layout.minimap,
            menu_tapped: false,
            items_tapped: false,
            rail: None,
            chat_tapped: false,
            chat_area: Some(chat_area),
            map_collapsed: self.map_collapsed,
            levelup_area: Some(levelup),
            deck_button: self.deck_input.button,
        }
    }

    /// tw: the wheel by touch (Chat held: `touch_wheel.rs`): drawn in `area` where the finger opened it, the fingers
    /// on it turned into events for the client; while it is up every finger on `screen` is its (the controls and the
    /// world take none). Also Chat's one-time hint
    fn touch_wheel(&mut self, ui: &mut UiFrame, area: (f32, f32, f32, f32), screen: (f32, f32, f32, f32), hint_ceiling: Option<f32>) {
        use nostalre_game::touch_wheel::{TouchPoint, TouchWheel, WheelGeom, WheelHit};
        if self.input.wheel_hint && self.touch.wheel.is_none() && !self.input.talking {
            if let Some(chat) = self.touch.chat_at {
                wheel_hint(ui, chat, screen, hint_ceiling);
            }
        }
        let Some(mut w) = self.input.touch_wheel.clone() else {
            // closed by the client (a pick, a window came up); opened this frame: it waits for the client
            if !self.touch.wheel_opened {
                self.touch.wheel = None;
            }
            return;
        };
        let tw = self.touch.wheel.get_or_insert_with(|| TouchWheel::sticky(None));
        // fy1 (rv4 H4): in the middle of the game's view, not where Chat was held (it opened on the stick, under the
        // level-up chips upright); a slide still points from where the finger is
        let g = WheelGeom::new(w.slices.len(), area, None);
        let paged = w.page.1 > 1;
        // kbm: by mouse its left button is the finger (a click a tap)
        let fingers: Vec<TouchPoint> = if self.kbm {
            TouchPoint::from_mouse(self.kbm_mouse_down, ui.ctx.mouse_down, ui.ctx.mouse_pressed, ui.ctx.mouse_x, ui.ctx.mouse_y)
                .into_iter()
                .collect()
        } else {
            ui.ctx.fingers.iter().map(|f| TouchPoint { id: f.id, x: f.x, y: f.y, landed: f.landed, lifted: f.lifted }).collect()
        };
        let events = tw.frame(&g, paged, &fingers);
        w.touch = true;
        w.thumb = tw.thumb(g.inner() - 18.0);
        if w.thumb.is_some() {
            // the slide points before the client hears of it: drawn at once
            if let Some(WheelHit::Slice(i)) = events.iter().rev().find_map(|e| match e {
                nostalre_game::touch_wheel::TouchWheelEvent::Point(p) => Some(p.map_or(WheelHit::Centre, WheelHit::Slice)),
                _ => None,
            }) {
                w.picked = Some(i);
            }
        }
        self.touch.wheel_events.extend(events);
        let style_ = self.input.pad.as_ref().map(|p| p.style).unwrap_or_default();
        pad::wheel(ui, style_, &w, self.mobile_art, &g);
        // the slices, the middle and the arrows as targets (the sim scripts tap them by id)
        for i in 0..g.n {
            let (x, y) = g.slice_centre(i);
            ui.interact(WidgetId(WHEEL_SLICE_BASE + i as u32), touch::centred(x, y, g.disc));
        }
        ui.interact(WHEEL_CENTRE_ID, touch::centred(g.cx, g.cy - 30.0, 40.0));
        if self.kbm {
            // kbm: the world under the wheel takes no click
            ui.interact(WHEEL_COVER_ID, Rect::new(screen.0, screen.1, screen.2, screen.3));
        }
        if paged {
            for (id, (x, y, aw, ah)) in [WHEEL_PREV_ID, WHEEL_NEXT_ID].into_iter().zip(g.arrows()) {
                ui.interact(id, Rect::new(x, y, aw, ah));
            }
        }
        self.touch.zones.push(Rect::new(screen.0, screen.1, screen.2, screen.3));
    }

    /// The iOS HUD (`mobile.rs`); no skill rows (the arc holds the hotbar's slots)
    fn build_mobile(&mut self, ui: &mut UiFrame, ctx: &BuildCtx) -> HudPlacement {
        self.keep_clear.clear();
        low_hp_vignette(ui, ctx, ui.ctx.screen_height);
        let line = style::line(ui);
        let layout = mobile::Layout::new(ui.ctx.screen_width, ui.ctx.screen_height, ui.touch_min(), line);
        // d28: the drops' rarity rings, under everything the HUD draws
        loot::glows(ui, &self.input.loot_glows);
        // mH-4: touch: the best potions right of the status card (the target frame starts after them)
        let touch_mode = !(self.input.pad.is_some() && !self.shows_touch(ui.ctx.pad_labels));
        let bar_mode = self.input.pad.as_ref().is_some_and(|p| p.bar) && !self.shows_touch(ui.ctx.pad_labels);
        // fx1 (rv1 A6): the potions by the right thumb (where Talk was), not a hand away at the top left; A8: the HP
        // button rings red at low HP
        let (potion_w, tapped, held) = if touch_mode && !bar_mode && self.shows_touch(ui.ctx.pad_labels) {
            let low = low_hp_pulse(ctx.character.hp, ctx.character.max_hp, ui.elapsed_secs);
            let dim = if self.input.talking { mobile::BUSY_ALPHA } else { 1.0 };
            let flash = self.potion_flash.filter(|(_, at)| ui.elapsed_secs - at < 0.5).map(|(p, at)| (p, 1.0 - (ui.elapsed_secs - at) / 0.5));
            let (t, h) = potion::pair(ui, layout.potions(), &potion::faces(ctx.character, self.input.auto_potion), low, dim, flash);
            (0.0, t, h)
        } else if touch_mode && !bar_mode && !self.kbm {
            potion::column(ui, layout.card, layout.card.x + layout.card.w + 8.0, &potion::faces(ctx.character, self.input.auto_potion))
        } else {
            (0.0, None, None)
        };
        // au: a long press turns auto-potion on or off for its pool; its release is then no drink
        // ux (from au): a tap drinks on its release (it drank on touch-down, so a hold to toggle auto-potion drank too)
        let _ = tapped;
        self.potion_hold.finger(ui.ctx.mouse_down);
        if let Some(pool) = self.potion_hold.frame(held, ui.elapsed_secs) {
            self.potion_long = Some(pool);
        }
        if let Some(pool) = self.potion_hold.take_tap() {
            self.potion_tap = Some(pool);
            self.potion_flash = Some((pool, ui.elapsed_secs));
        }
        let left = layout.card.x + layout.card.w + 16.0 + potion_w;
        // d27b: the target frame between the status card and the map's panel; it waits while the area banner shows
        let right = layout.map_panel.x - 12.0;
        // ta: the level-up pills beside the card's "Lv" (right of it and the potions, level with its top; they sat
        // mid-screen under the target's plate); the plate starts after them while they show
        // fx1 (rv1 A1, A7): the points' chips go on the status card (set below where the card is drawn); the target
        // frame keeps its whole width
        let mut levelup_area = Rect::new(left, layout.card.y, (right - left).max(0.0), ui.touch_min().max(44.0).ceil());
        let toggle = std::mem::take(&mut self.input.toggle_breakdown);
        let plate = target::build_from(ui, self.input.target.as_ref(), &mut self.target_frame, left, right, self.input.banner, toggle);
        let plate = plate;
        if let Some(readout) = &self.input.camera {
            camera::readout(ui, readout, plate);
        }
        // d19: controller mode: the map's panel only round the map (no room kept for the touch camera buttons), or
        // no panel when the map is see-through
        let pad_mode = self.input.pad.is_some() && !self.shows_touch(ui.ctx.pad_labels);
        // d23: the controller's map smaller (three quarters), still in the top right corner; touch keeps its size
        let mut layout = layout;
        // d29: touch: the map's name wraps to two lines as in controller mode; the panel (and the handle under it)
        // grow by the second line
        if !pad_mode && !self.map_collapsed {
            let pin = (line * 0.55).floor();
            let max = layout.map_panel.w - 28.0 - pin - 6.0;
            let lines = self.input.place.as_ref().map_or(1, |p| mobile::name_lines_scaled(ui, plate_name(ctx.data, &p.map), max).0.len());
            if lines > 1 {
                // fx1 (rv1 A3): and a little more: the second line's coordinates sat on the plate's edge
                let extra = (lines - 1) as f32 * line + 6.0;
                layout.map_panel.h += extra;
                layout.map_handle.y += extra;
            }
        }
        if pad_mode {
            let m = layout.minimap;
            let side = (m.w * PAD_MAP_SCALE).round();
            layout.minimap = Rect::new(m.x + m.w - side, m.y, side, side);
        }
        let pad_panel_w = {
            let m = layout.minimap;
            let base = m.w + 16.0 + (ui.ctx.screen_width - 8.0 - (m.x + m.w + 8.0)).max(0.0);
            // d24: wider (leftward, up to the touch panel's width) when a long name's two lines need it
            if pad_mode { mobile::pad_panel_w(ui, ctx, &self.input, base, layout.map_panel.w) } else { base }
        };
        // d24: the name may take two lines under the smaller map: the panel grows for it
        let name_lines = if pad_mode { mobile::pad_name_lines(ui, ctx, &self.input, pad_panel_w) as f32 } else { 1.0 };
        let pad_panel_h = layout.minimap.h + 12.0 + (1.0 + name_lines) * line + 4.0;
        if !self.map_collapsed && pad_mode {
            let m = layout.minimap;
            let right = m.x + m.w + 8.0 + (ui.ctx.screen_width - 8.0 - (m.x + m.w + 8.0)).max(0.0);
            let panel = Rect::new(right - pad_panel_w, layout.map_top(), pad_panel_w, pad_panel_h);
            mobile::map_panel_in(ui, ctx, &self.input, &layout, panel, !self.map_clear, true);
        } else if !self.map_collapsed {
            mobile::map_panel_in(ui, ctx, &self.input, &layout, layout.map_panel, true, true);
            // d60a: no "! Quest" pill under the map (playtest: "you tap on it, it just disappears": its card showed at the
            // far left, and its row overlapped the slots' Page button); the card shows on a quest change and from the
            // Chat wheel's Quest slice
        }
        // d20: the bottom-vitals layout folds the status card away (HP / SP are the bar's globes); the buffs go over
        // the bar's left
        let bar = self.input.pad.as_ref().is_some_and(|p| p.bar) && !self.shows_touch(ui.ctx.pad_labels);
        if bar {
            let b = pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
            mobile::buffs_row(ui, ctx, b.panel.x + 40.0, b.reach().y - 30.0, b.panel.w * 0.45);
        } else {
            let (face, chips) = mobile::status_card(ui, ctx, &layout, self.mobile_art, self.live_portrait);
            self.portrait_face = face;
            levelup_area = chips;
        }
        // d29 (TODO 17c): the quest tracker's home: the left edge, in the band between the chat's lines and the stick
        // (touch), or between the status card and the chat about mid-height (controller); the card when open, else
        // (controller) a round icon; left out when the band has no room
        // qk (playtest: "kind of right in the middle of the screen"): by touch no folded icon (the card shows on a
        // change, a tap, the wheel's Quest slice, then is gone), and the card tucked against the screen's left edge
        // right over the stick (under the chat's lines), compact, by the Chat button that opens the wheel; not drawn
        // while the rail (in that column) is open
        // d34: where the tracker was drawn: the touch chat's lines are kept above it
        let mut tracker_at: Option<Rect> = None;
        if let Some(q) = &self.input.quest
            && !self.input.banner
            && !self.input.chat_typing
            && (pad_mode || (q.expanded && !self.rail.open))
        {
            let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
            let (x0, top, bottom) = if pad_mode {
                let chat = pad::chat_area(sw, sh, bar);
                // under the card's badges (stat / skill points), over the chat's lines
                let card_bottom = if bar { 8.0 } else { layout.card.y + layout.card.h + 26.0 };
                (layout.card.x, card_bottom, chat.y - 4.0)
            } else {
                // under the chat's lines: its input row (the area's last 40) is free while nobody types, and the
                // tracker is not drawn while someone does
                let c = layout.chat_area;
                (layout.portrait.x, c.y + c.h - 40.0 + 4.0, layout.stick_top() - 10.0)
            };
            let w = if pad_mode { (sw * 0.3).clamp(200.0, 300.0) } else { (sw * 0.22).clamp(200.0, 250.0) }.floor();
            let mut q = q.clone();
            // the most lines that fit the band (3, else 2, else the icon)
            let mut h = 0.0;
            for n in [3usize, 2] {
                q.max_lines = n;
                h = quest::card_height(ui, &q, w);
                if h <= bottom - top {
                    break;
                }
            }
            if q.expanded && h > bottom - top {
                q.expanded = false;
            }
            if std::env::var_os("NOSTALRE_TRACE").is_some() {
                static ONCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                if ONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 1800 == 0 {
                    eprintln!("hud: quest band x {x0:.0} top {top:.0} bottom {bottom:.0} card h {h:.0} w {w:.0} screen {sw:.0}x{sh:.0} pad {pad_mode}");
                }
            }
            let rw = if q.expanded { w } else { quest::icon_size(ui) };
            if !q.expanded {
                h = rw;
            }
            if bottom - top >= h && (pad_mode || q.expanded) {
                // the controller's about mid-height; touch's at the band's foot, right over the stick, by the Chat
                // button that opens the wheel (its Quest slice brings the card back)
                let y = if pad_mode { (sh * 0.45 - h / 2.0).clamp(top, bottom - h) } else { bottom - h }.floor();
                tracker_at = Some(Rect::new(x0, y, rw, h));
                let taps = quest::tracker(ui, &q, Rect::new(x0, y, rw, h));
                if taps.tap || taps.hold {
                    self.quest_taps = taps;
                }
            }
        }
        // d28: the pickup feed at the bottom middle, over the EXP bars (the Bottom bar's top), stacking upward
        if !self.loot_feed.is_empty() {
            let w = (ui.ctx.screen_width * 0.34).min(360.0).floor();
            let bottom = if bar {
                // d33: above the hint line (26 high, 34 over the bar) or the cursor banner while they show, else
                // right over the bar
                let top = pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y;
                let lift = match &self.input.pad {
                    Some(p) if p.cursor => 46.0,
                    Some(p) if p.hint > 0.01 => 40.0,
                    _ => 8.0,
                };
                top - lift
            } else if self.kbm {
                // kbm: over the key bar
                pad_bar::KeyBarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y - 8.0
            } else {
                ui.ctx.screen_height - 2.6 * style::line(ui) - 12.0
            };
            let pad = self.input.pad.as_ref().map(|p| p.style).filter(|_| ui.ctx.pad_labels);
            if let Some(i) = loot::feed(ui, &mut self.loot_feed, ((ui.ctx.screen_width - w) / 2.0).floor(), bottom, w, pad) {
                self.feed_tap = Some(i);
            }
        }
        // kbm: the key bar has its EXP line
        if (self.input.pad.is_none() || self.shows_touch(ui.ctx.pad_labels)) && !self.kbm {
            mobile::exp_bars(ui, ctx, &layout);
        }
        if let Some(cast) = &self.input.player_cast {
            // d18: over the controller's bar and its tabs in controller mode
            let y = if self.input.pad.is_some() && !self.shows_touch(ui.ctx.pad_labels) {
                pad::PadLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).strip.y - 44.0
            } else if self.kbm {
                pad_bar::KeyBarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y - 40.0
            } else {
                ui.ctx.screen_height - 40.0
            };
            player::cast_bar(ui, cast, y);
        }
        self.touch_input = TouchInput::default();
        let mut taps = mobile::MobileTaps::default();
        // fx1 (rv1 C4): while the chat's line is typed the on-screen keyboard covers the controls: none drawn (the
        // stick's disc showed as a ghost beside the field, the arc's top slots by the send button)
        if self.shows_touch(ui.ctx.pad_labels) && self.input.chat_typing {
            self.touch.hide();
        } else if self.shows_touch(ui.ctx.pad_labels) {
            let slots = &self.input.touch_slots;
            (self.touch_input, taps) =
                self.touch.build_mobile(
                ui,
                &layout,
                slots,
                self.mobile_art,
                &mut self.rail,
                &mut self.map_collapsed,
                self.input.talking,
            );
            if self.map_collapsed && !self.input.map_marks.is_empty() {
                mobile::marks_badge(ui, layout.map_medallion, &self.input.map_marks);
            }
            // fx1: the Target button's pick ringed, its tag off the HUD
            let mut tag = None;
            if let Some(t) = &self.input.touch_target {
                let frame = self.target_frame.backdrop.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |b| b.0);
                tag = pad::target(ui, crate::pad_glyph::PadStyle::default(), t, &[layout.card, layout.map_panel, frame]);
            }
            mobile::new_badge(ui, &layout, &self.rail, crate::item_marks::new_in_bag(ctx.character));
            self.keep_clear = layout.keep_clear(&self.input.touch_slots.faces, self.touch.outer_page, self.rail.open, self.map_collapsed);
            // fy1 (rv4 H7): the damage numbers keep off the target's tag
            self.keep_clear.extend(tag);
            let screen = (0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
            // fx3 (rv3 F12): the hint over Chat stays above the stick
            // and above the quest card when it is out (the card sits right over the stick: they lay on each other)
            let ceiling = tracker_at.map_or(layout.stick_top(), |t| t.y.min(layout.stick_top()));
            self.touch_wheel(ui, screen, screen, Some(ceiling));
        } else if self.kbm && self.input.pad.is_none() {
            // kbm (playtest: "keep the touch UI and just remove some of the overlay stuff"): no stick, Attack, its arc,
            // crosshair, set pill, page toggle, potions, rail or map buttons; the status card, the map, the EXP, the
            // chat's lines and the buffs stay. The portrait opens the quick menu's wheel by mouse; the key bar runs
            // along the bottom (not while an NPC talks: its dialog docks there)
            let wheel = self.touch.wheel.take();
            self.touch.hide();
            self.touch.wheel = wheel;
            // the map folded away by touch: its medallion, a click brings the map back
            if self.map_collapsed {
                let hit = ui.interact(touch::MAP_MEDALLION_ID, layout.map_medallion);
                mobile::folded_map(ui, layout.map_medallion, self.mobile_art, hit.hovered());
                if hit.clicked() {
                    self.map_collapsed = false;
                    ui.ctx.mouse_clicked = false;
                }
            }
            if ui.interact(touch::PORTRAIT_ID, layout.portrait).clicked() && !self.input.talking {
                self.touch.wheel = Some(nostalre_game::touch_wheel::TouchWheel::sticky(None));
                self.touch.wheel_opened = true;
                ui.ctx.mouse_clicked = false;
            }
            if !self.input.talking {
                pad_bar::build_keys(ui, ctx, &mut self.key_bar);
                self.keep_clear.push(pad_bar::KeyBarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach());
            }
            self.keep_clear.push(layout.card);
            let screen = (0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
            self.touch_wheel(ui, screen, screen, None);
            self.kbm_mouse_down = ui.ctx.mouse_down;
        } else {
            self.touch.hide();
            if let Some(pad) = &self.input.pad {
                // the map folded away stays a (still) medallion: the controller has no finger to open it
                if self.map_collapsed {
                    mobile::folded_map(ui, layout.map_medallion, self.mobile_art, false);
                    if !self.input.map_marks.is_empty() {
                        mobile::marks_badge(ui, layout.map_medallion, &self.input.map_marks);
                    }
                }
                // d20: the plate keeps off the status card (with its badges) and the map
                let card = layout.card;
                let p = layout.portrait;
                let top_left = Rect::new(p.x, p.y, card.x + card.w - p.x, (card.y + card.h).max(p.y + p.h) + 2.0 * 32.0 - p.y);
                let map = if self.map_collapsed {
                    layout.map_medallion
                } else {
                    Rect::new(ui.ctx.screen_width - pad_panel_w - 8.0, layout.map_top(), pad_panel_w + 8.0, pad_panel_h)
                };
                // pH: the damage numbers keep off the map, the bar (or the wings and the card)
                self.keep_clear.push(map);
                if pad.bar {
                    let b = pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
                    self.keep_clear.push(b.reach());
                } else {
                    let p = pad::PadLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
                    self.keep_clear.extend([top_left, p.left_wing, p.right_wing, p.strip]);
                }
                if pad.bar {
                    let b = pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
                    // fx1 (rv1 D3): the target's tag keeps off the top frame too
                    let frame = self.target_frame.backdrop.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |b| b.0);
                    pad::build(ui, ctx, pad, self.mobile_art, self.input.talking, &[map, b.reach(), frame]);
                    // the points' badges in the top left corner the card left
                    pad::points_badges(ui, ctx, pad.style, Rect::new(layout.portrait.x, 0.0, 0.0, 0.0), self.input.talking);
                } else {
                    let frame = self.target_frame.backdrop.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |b| b.0);
                    let p = pad::PadLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
                    pad::build(ui, ctx, pad, self.mobile_art, self.input.talking, &[top_left, map, frame, p.strip]);
                    pad::points_badges(ui, ctx, pad.style, layout.portrait, self.input.talking);
                }
            }
        }
        if let Some((r, fade)) = self.target_frame.backdrop
            && fade > 0.05
        {
            self.keep_clear.push(r);
        }
        HudPlacement {
            // off the screen: the skill rows are not drawn with this HUD
            hotkeys: HotkeyDock {
                x: ui.ctx.screen_width,
                y: ui.ctx.screen_height,
            },
            minimap: layout.minimap,
            menu_tapped: false,
            items_tapped: false,
            rail: taps.rail,
            chat_tapped: taps.chat,
            // d23: controller mode: the chat's fading lines in the bottom left corner (beside the bar's HP globe, or
            // over the D-pad cross), clear of the HUD
            chat_area: Some(if pad_mode {
                pad::chat_area(ui.ctx.screen_width, ui.ctx.screen_height, self.input.pad.as_ref().is_some_and(|p| p.bar))
            } else {
                // d34: the lines end above the quest tracker (a full chat ran into it: the tracker's band assumed a
                // 40-unit input row, the chat's is INPUT_H); the input row only shows while typing, when the tracker
                // is not drawn
                let c = layout.chat_area;
                match tracker_at {
                    Some(t) if t.y < c.y + c.h && t.x < c.x + c.w => {
                        let lines = (t.y - 6.0 - c.y).max(0.0);
                        Rect::new(c.x, c.y, c.w, (lines + crate::game::chat_window::INPUT_H).min(c.h))
                    }
                    _ => c,
                }
            }),
            map_collapsed: self.map_collapsed,
            levelup_area: Some(levelup_area),
            deck_button: None,
        }
    }
}

/// d56b: where the boss banner goes: under what the HUD keeps in the top middle (the target frame), between the
/// HUD's side parts at that height (the map, the status card); when that gap is too narrow for the skill's name (the
/// upright game's top right map leaves most of it: the name steps down to fit), under them at the full width. (top, centre x, max width)
/// rt: the travel strip's rect at `top`, centred
fn travel_rect(ui: &UiFrame, b: &quest::TravelBanner, top: f32) -> Rect {
    let sw = ui.ctx.screen_width;
    let (w, h) = quest::travel_size(ui, b, (sw * 0.6).max(280.0).min(sw - 16.0));
    Rect::new(((sw - w) / 2.0).floor(), top, w, h)
}

fn boss_place(ui: &UiFrame, b: &boss::BossBanner, clear: &[Rect]) -> (f32, f32, f32) {
    let sw = ui.ctx.screen_width;
    let sh = ui.ctx.screen_height;
    let mid = |r: &Rect| (r.x + r.w / 2.0 - sw / 2.0).abs() < sw * 0.2;
    let mut top: f32 = 12.0;
    for r in clear.iter().filter(|r| mid(r) && r.y < sh * 0.4) {
        top = top.max(r.y + r.h + 8.0);
    }
    let full = (sw - 24.0).min(760.0);
    let (natural, h, _) = boss::size(ui, b, full);
    let sides: Vec<&Rect> = clear.iter().filter(|r| !mid(r) && r.y < top + h && r.y + r.h > top).collect();
    let (mut lo, mut hi) = (12.0_f32, sw - 12.0);
    for r in &sides {
        if r.x + r.w / 2.0 < sw / 2.0 {
            lo = lo.max(r.x + r.w + 8.0);
        } else {
            hi = hi.min(r.x - 8.0);
        }
    }
    if hi - lo >= natural.min(full) * 0.6 {
        return (top.floor(), ((lo + hi) / 2.0).floor(), (hi - lo).min(full));
    }
    let below = sides.iter().map(|r| r.y + r.h + 8.0).fold(top, f32::max);
    (below.floor(), (sw / 2.0).floor(), full)
}

#[cfg(test)]
mod tests {
    /// fx3 (rv3 F12): landscape the quick menu's hint starts at Chat and stays narrow (clear of the stick right of
    /// it); upright it sits above the deck's vitals and target strip
    #[test]
    fn the_quick_menu_hint_keeps_clear_of_the_stick_and_the_target() {
        use nostalre_ui::state::StateCache;
        let mut state = StateCache::new();
        let mut ctx = nostalre_ui::context::UiContext::new(1125.0, 603.0);
        let ui = nostalre_ui::test_support::test_frame(&mut ctx, &mut state);
        let chat = Rect::new(60.0, 500.0, 46.0, 46.0);
        let (r, _, lines) = super::wheel_hint_rect(&ui, chat, (0.0, 0.0, 1125.0, 603.0), Some(420.0));
        assert_eq!(lines.len(), 2);
        assert!(r.x >= chat.x - 4.0 && r.x + r.w <= chat.x + 110.0 && r.y + r.h <= 414.0, "{r:?}");
        let deck_chat = Rect::new(300.0, 900.0, 70.0, 50.0);
        let (r, _, _) = super::wheel_hint_rect(&ui, deck_chat, (0.0, 0.0, 603.0, 1240.0), None);
        assert!(r.y + r.h <= deck_chat.y - super::deck::ABOVE_BUTTONS, "{r:?}");
    }

    use super::*;

    #[test]
    fn the_edges_glow_red_only_at_low_hp() {
        assert_eq!(super::low_hp_pulse(50, 100, 0.0), 0.0);
        assert_eq!(super::low_hp_pulse(0, 100, 0.0), 0.0);
        assert!(super::low_hp_pulse(20, 100, 0.0) > 0.0);
        assert!(super::low_hp_pulse(10, 100, 0.3) > 0.0);
    }

    #[test]
    fn a_cast_fills_as_its_time_runs_out() {
        let cast = |remaining, total| CastInfo {
            name: String::new(),
            remaining,
            total,
        };
        assert_eq!(cast(1.0, 4.0).progress(), 0.75);
        assert_eq!(cast(5.0, 4.0).progress(), 0.0);
        assert_eq!(cast(0.0, 0.0).progress(), 1.0);
    }

    /// sx: the memorial dungeon's strip goes under the travel strip, and the toasts under both
    #[test]
    fn the_instance_strip_goes_under_the_travel_strip() {
        use nostalre_game::character::Character;
        use nostalre_ui::state::StateCache;
        let mut c = Character { name: "Hero".into(), ..Default::default() };
        let data = nostalre_game::data_table::DataTable::default();
        let mut state = StateCache::new();
        let mut ui_ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
        let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
        let ctx = BuildCtx::test(&mut c, &data);
        let mut hud = Hud { mobile: true, ..Default::default() };
        hud.layout = HudLayout::Modern;
        hud.input.instance = Some(quest::TravelBanner { title: "Endless Tower".into(), step: "3:59:10 left".into(), arrow: None });
        hud.build(&mut ui, &ctx, 0);
        let alone = hud.travel_h.expect("the strip is drawn with the HUD");
        hud.input.travel = Some(quest::TravelBanner { title: "To Prontera Field 6".into(), step: "On Prontera".into(), arrow: None });
        hud.build(&mut ui, &ctx, 0);
        assert!(hud.travel_h.unwrap() > alone + 8.0, "both strips, one under the other");
    }

    /// rt (jx-a2): the travel strip is the HUD's: drawn with it, under every window (the toasts, drawn over them,
    /// leave it alone), not drawn while the HUD is hidden (the menu), and the toasts start under it
    #[test]
    fn the_travel_strip_is_drawn_under_the_windows_with_the_hud() {
        use nostalre_game::character::Character;
        use nostalre_ui::state::StateCache;
        let mut c = Character { name: "Hero".into(), ..Default::default() };
        let data = nostalre_game::data_table::DataTable::default();
        let mut state = StateCache::new();
        let mut ui_ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
        let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
        let ctx = BuildCtx::test(&mut c, &data);
        let mut hud = Hud { mobile: true, ..Default::default() };
        hud.layout = HudLayout::Modern;
        hud.input.travel = Some(quest::TravelBanner { title: "To Prontera Field 6".into(), step: "On Prontera".into(), arrow: None });
        hud.build(&mut ui, &ctx, 0);
        assert!(hud.travel_h.is_some(), "drawn with the HUD");
        let after_hud = ui.draw_calls.len();
        // a window drawn now goes over it; the toasts pass (over the windows) does not draw it again
        hud.toasts(&mut ui, &ctx);
        assert_eq!(ui.draw_calls.len(), after_hud, "nothing drawn over the windows");
        // the menu covers the HUD: no strip
        hud.hidden();
        let before = ui.draw_calls.len();
        hud.toasts(&mut ui, &ctx);
        assert_eq!(ui.draw_calls.len(), before);
    }

    /// kbm (playtest: "keep the touch UI and just remove some of the overlay stuff"): mouse & keyboard mode draws no
    /// touch controls; a click on a key slot fires it, on the portrait opens the wheel; touch mode keeps its controls
    #[test]
    fn mouse_and_keyboard_has_the_key_bar_and_no_touch_controls() {
        use nostalre_game::character::Character;
        use nostalre_ui::state::StateCache;
        let (w, h) = (1280.0, 720.0);
        let data = nostalre_game::data_table::DataTable::default();
        let frame = |hud: &mut Hud, at: Option<(f32, f32)>| {
            let mut c = Character { name: "Hero".into(), ..Default::default() };
            let mut state = StateCache::new();
            let mut ui_ctx = nostalre_ui::context::UiContext::new(w, h);
            if let Some((x, y)) = at {
                (ui_ctx.mouse_x, ui_ctx.mouse_y) = (x, y);
                ui_ctx.mouse_clicked = true;
                ui_ctx.mouse_pressed = true;
                ui_ctx.mouse_down = true;
            }
            let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
            let ctx = BuildCtx::test(&mut c, &data);
            hud.build(&mut ui, &ctx, 0);
        };
        // touch: the stick, Attack, the arc
        let mut touch = Hud { mobile: true, touch_controls: true, layout: HudLayout::Modern, ..Default::default() };
        assert!(touch.shows_touch(false));
        frame(&mut touch, None);
        assert!(!touch.touch_zones().is_empty(), "the touch controls are drawn");
        // mouse & keyboard: none
        let mut kbm = Hud { mobile: true, touch_controls: true, kbm: true, layout: HudLayout::Modern, ..Default::default() };
        assert!(!kbm.shows_touch(false));
        frame(&mut kbm, None);
        assert!(kbm.touch_zones().is_empty(), "no touch controls: {:?}", kbm.touch_zones());
        // a click on the third key (F3) is set 1's slot 2; on set 2 slot 14
        let keys = pad_bar::KeyBarLayout::new(w, h);
        let at = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        frame(&mut kbm, Some(at(keys.slots[2])));
        assert_eq!(kbm.key_bar.tapped.take(), Some(2));
        kbm.key_bar.set = 1;
        frame(&mut kbm, Some(at(keys.slots[2])));
        assert_eq!(kbm.key_bar.tapped.take(), Some(nostalre_game::hotkey::PAD_SET_SLOTS + 2));
        // the set's pill turns the set
        frame(&mut kbm, Some(at(keys.pill)));
        assert_eq!(kbm.key_bar.set, 2);
        // the portrait opens the quick menu's wheel
        assert!(!kbm.take_wheel_opened());
        let portrait = {
            let mut state = StateCache::new();
            let mut ui_ctx = nostalre_ui::context::UiContext::new(w, h);
            let ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
            mobile::Layout::new(w, h, ui.touch_min(), style::line(&ui)).portrait
        };
        frame(&mut kbm, Some(at(portrait)));
        assert!(kbm.take_wheel_opened(), "a click on the portrait opens the wheel");
        assert!(kbm.key_bar.tapped.is_none());
        // kbm: Settings › Interface › Classic (no handheld HUD: the desktop's frameless one) with the hosts'
        // NOSTALRE_TOUCH_CONTROLS: no touch controls by mouse either
        let mut classic = Hud { mobile: false, touch_controls: true, kbm: true, layout: HudLayout::Modern, ..Default::default() };
        frame(&mut classic, None);
        assert!(classic.touch_zones().is_empty(), "{:?}", classic.touch_zones());
        let mut classic_touch = Hud { mobile: false, touch_controls: true, layout: HudLayout::Modern, ..Default::default() };
        frame(&mut classic_touch, None);
        assert!(!classic_touch.touch_zones().is_empty());
    }
}
