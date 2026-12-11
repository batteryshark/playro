//! iOS HUD v1 (design/concepts-v1/concept-hud-openai.png, accepted 30 Oct 2026): frosted-glass panels with a thin
//! gold trim, round medallion buttons.
//!
//! - top left: the status card (portrait, name, level, HP / SP, weight, zeny), the buffs under it
//! - down the left edge: a rail of labelled medallions (Settings, Character, Inventory, Skills, Quest, Emotes),
//!   closed until the portrait or the handle under the status card opens it (d12); it stays open until one of them
//!   closes it again
//! - bottom left: the chat button under the rail, the stick beside it
//! - top right: the square minimap in a glass panel, the camera's zoom and reset buttons on its left, the map's
//!   name and the player's cell under it
//! - bottom right: Attack, the hotbar set's slots in an arc round it (the first four always, an outer four
//!   while they hold something), the target crosshair, Talk and the set switch. ts: the outer four show the set's
//!   slots 5-8 or 9-12, a small page toggle in the cluster's empty upper right corner switches (hs; mf had it left of
//!   the ring; d11-d57c had three outer, slots 5-7: 8-12 of each set could not be reached in landscape)
//! - along the bottom: the base and job EXP bars
//!
//! The art is the client's own (design/hud-v1, packed by ios/scripts/package.sh into the bundle's `hud/` and
//! served as `data/texture/nostalre/hud/*.png`); without it every control is drawn from shapes.
use super::style;
use super::touch::{centred, unit, Pointer, TouchControls, TouchInput, TouchSlots};
use crate::BuildCtx;

use crate::helper::format::format_thousands;
use nostalre_game::status_icon::status_icon_info;
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// The HUD's art: the bundle's `hud/<name>.png`, served as `data/texture/nostalre/hud/<name>.png` (`ART_PATHS`)
pub const ART_FILES: [&str; 13] = [
    "settings", "character", "inventory", "skills", "quest", "emotes", "attack", "talk", "chat", "target",
    "portrait", "slot", "map",
];
pub(super) const fn art(i: usize) -> &'static str {
    ART_PATHS[i]
}
/// `ART_DIR` + each of `ART_FILES` + ".png"
pub const ART_PATHS: [&str; 13] = [
    "data/texture/nostalre/hud/settings.png",
    "data/texture/nostalre/hud/character.png",
    "data/texture/nostalre/hud/inventory.png",
    "data/texture/nostalre/hud/skills.png",
    "data/texture/nostalre/hud/quest.png",
    "data/texture/nostalre/hud/emotes.png",
    "data/texture/nostalre/hud/attack.png",
    "data/texture/nostalre/hud/talk.png",
    "data/texture/nostalre/hud/chat.png",
    "data/texture/nostalre/hud/target.png",
    "data/texture/nostalre/hud/portrait.png",
    "data/texture/nostalre/hud/slot.png",
    "data/texture/nostalre/hud/map.png",
];
pub(super) const ATTACK_ART: usize = 6;
pub(super) const TALK_ART: usize = 7;
const CHAT_ART: usize = 8;
const TARGET_ART: usize = 9;
const PORTRAIT_ART: usize = 10;
pub(super) const SLOT_ART: usize = 11;
/// d14: the collapsed map's medallion, a folded map (d13's compass looked as if it should turn with the camera)
const MAP_ART: usize = 12;

// widget ids (touch.rs's block): the old controls' where the control is the same (tap_target in the sim scripts)
use super::touch::{
    ATTACK_ID, CHAT_ID, MAP_HANDLE_ID, MAP_MEDALLION_ID, PAGE_ID, PORTRAIT_ID, RAIL_BASE_ID, RESET_ID, SET_ID, STICK_ID, TARGET_ID, ZOOM_IN_ID,
    ZOOM_OUT_ID,
};

/// The rail's buttons, top to bottom
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailButton {
    Settings,
    Character,
    Inventory,
    Skills,
    Quest,
    Emotes,
    /// d60j (playtest: the quick menu under a held Chat "has no affordance ... stick it in that side panel"): the
    /// quick menu's wheel
    More,
}

/// d60j: Settings left the rail for More (Settings is the Menu's tab); each button's art by [`rail_art`]
pub const RAIL: [(RailButton, &str); 6] = [
    (RailButton::Character, "Character"),
    (RailButton::Inventory, "Items"),
    (RailButton::Skills, "Skills"),
    (RailButton::Quest, "Quest"),
    (RailButton::Emotes, "Emotes"),
    (RailButton::More, "More"),
];

/// d60j: a rail button's painted art (More has none: three dots on the plain medallion)
fn rail_art(b: RailButton) -> Option<&'static str> {
    match b {
        RailButton::Settings => Some(art(0)),
        RailButton::Character => Some(art(1)),
        RailButton::Inventory => Some(art(2)),
        RailButton::Skills => Some(art(3)),
        RailButton::Quest => Some(art(4)),
        RailButton::Emotes => Some(art(5)),
        RailButton::More => None,
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}
const GLASS_TOP: [f32; 4] = rgba(255, 255, 255, 0.82);
const GLASS_BOTTOM: [f32; 4] = rgba(222, 236, 250, 0.74);
const GOLD_LIGHT: [f32; 4] = rgba(240, 214, 150, 1.0);
const GOLD: [f32; 4] = rgba(196, 152, 72, 1.0);
pub(super) const SHADOW: [f32; 4] = [0.0, 0.0, 0.0, 0.22];
pub(super) const INK: [f32; 4] = rgba(34, 44, 74, 1.0);
pub(super) const INK_SOFT: [f32; 4] = rgba(72, 86, 118, 1.0);
const LEVEL: [f32; 4] = rgba(176, 116, 34, 1.0);
pub(super) const HP_INK: [f32; 4] = rgba(38, 150, 64, 1.0);
pub(super) const SP_INK: [f32; 4] = rgba(40, 96, 206, 1.0);
const WARN_INK: [f32; 4] = rgba(200, 80, 40, 1.0);
const TRACK: [f32; 4] = rgba(70, 92, 128, 0.28);
const SKY_TOP: [f32; 4] = rgba(238, 247, 255, 0.95);
const SKY_BOTTOM: [f32; 4] = rgba(140, 190, 236, 0.95);
pub(super) const KNOB_TOP: [f32; 4] = rgba(214, 234, 255, 0.95);
pub(super) const KNOB_BOTTOM: [f32; 4] = rgba(72, 138, 220, 0.95);
const PRESSED: [f32; 4] = [0.78, 0.82, 0.9, 1.0];
pub(super) const OUTLINE: [f32; 4] = [0.05, 0.08, 0.18, 0.85];

const EDGE: f32 = 8.0;
const PORTRAIT: f32 = 86.0;
/// The live portrait's gold ring, from its edge to the glass face
const PORTRAIT_RIM: f32 = 4.0;
const CARD_W: f32 = 300.0;
const BUFF: f32 = 26.0;
const BUFF_GAP: f32 = 4.0;
/// The least a control's tap target is: 44 points (`touch_min`), and never less than this
const MIN_TARGET: f32 = 58.0;
const STICK_R: f32 = 84.0;
const KNOB_R: f32 = 32.0;
const STICK_BOTTOM: f32 = 22.0;
const ATTACK: f32 = 116.0;
/// Attack's centre from the screen's right and bottom edges
const ATTACK_RIGHT: f32 = 140.0;
const ATTACK_BOTTOM: f32 = 112.0;
/// The arc's four, the crosshair, Talk: (degrees from Attack's right, anticlockwise; distance)
const ARC: [(f32, f32); 4] = [(180.0, 112.0), (140.0, 112.0), (100.0, 112.0), (60.0, 112.0)];
/// ts: four (d11-d57c three); the fourth over the arc's top, under the map's panel
const OUTER: [(f32, f32); 4] = [(165.0, 196.0), (140.0, 196.0), (115.0, 196.0), (91.0, 196.0)];
/// ts: the outer four's pages: the set's slots 5-8, then 9-12 (`set_index`)
pub(super) const OUTER_PAGES: u8 = 2;
/// ts: the page switch, its tap target the touch minimum. mf (playtest: "kind of out there taking up more screen real
/// estate"): a small round toggle in the outer ring's gap between slots 5 and 6. hs (playtest: "on the right of the
/// slots like in that blank upper corner of them so it's out of the way not on the left"): the empty corner right of
/// slot 8, above slot 4, left of and below the map's handle; d57p: as near as fits to the spot right beside slot 8
/// (`page_spot`); a finger where its tap square meets theirs goes to the nearest centre (`Layout::page_owns`)
/// mf's spot (between slots 5 and 6, left of the ring): hs's fallback when a screen has no room in the corner
const PAGE_LEFT: (f32, f32) = (152.5, 248.0);
/// mf: the toggle's face (its tap target stays the touch minimum round it): two page dots, the page's lit
const PAGE_DOT: f32 = 32.0;
const OUTER_SIZE: f32 = 56.0;
const CROSSHAIR: (f32, f32) = (20.0, 104.0);
/// Left of the arc's first slot and clear above the EXP strip (d12; d11's sat on the strip)
const TALK: (f32, f32) = (186.0, 191.0);
/// The rail opening or closing, seconds
const RAIL_SLIDE: f32 = 0.15;
/// d16: the set switch is a small quiet pill in the screen's bottom-right corner (right of and below Attack, under
/// the crosshair); its tap target stays the touch minimum around it. d11–d15 had a round button over the arc.
const SET_PILL: (f32, f32) = (46.0, 26.0);
const ICON: f32 = 40.0;
const EXP_H: f32 = 6.0;
/// The level-up pills' least width ("Skill points" at the HUD's text scale, its star, padding)
pub(super) const LEVELUP_W: f32 = 150.0;

/// The arc's four and the four outside them (ts: d11-d57c three)
const SLOTS: usize = 8;

/// ts: the set's slot (0 to 11, `TouchSlots::faces`) the `button`th slot button shows on outer page `page`: the arc
/// the set's first four, the outer four its 5-8 or 9-12
pub(super) fn set_index(button: usize, page: u8) -> usize {
    if button < ARC.len() {
        button
    } else {
        ARC.len() + (page % OUTER_PAGES) as usize * OUTER.len() + (button - ARC.len())
    }
}

/// ts: an outer button is drawn (and takes taps) while its slot holds something, every one of them on the second
/// page (so 9-12 can be filled by holding one)
fn outer_shown(faces: &[Option<super::SlotFace>], button: usize, page: u8) -> bool {
    button < ARC.len() || page % OUTER_PAGES != 0 || faces.get(set_index(button, page)).is_some_and(|f| f.is_some())
}

/// hs: a tap square's point the sim scripts' `tap_target ID in` touches: just inside its bottom-right corner
fn script_point(r: &Rect) -> (f32, f32) {
    (r.x + r.w - 2.0, r.y + r.h - 2.0)
}

/// hs: the page toggle's spot in the Attack cluster's empty upper right corner (right of slot 8, above slot 4, left of
/// and below the map's handle): searched on a 2-unit grid for the centre nearest the spot right beside slot 8 (d57p),
/// its face 8 units clear of every face round it, its square off every control's but the slots' and the
/// handle's (those it meets at the corners, `Layout::page_owns`), on no other square's script point and its own
/// script point on no other square. `None`: no such spot on this screen
#[allow(clippy::too_many_arguments)]
fn page_spot(w: f32, h: f32, t: f32, attack: Rect, slots: &[Rect; SLOTS], handle: Rect, below: f32, blocked: &[Rect], faces: &[(Rect, f32)]) -> Option<Rect> {
    let centre = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
    let (ax, ay) = centre(&attack);
    let shared: Vec<Rect> = slots.iter().copied().chain([handle]).collect();
    // right beside slot 8 (the outer ring's top slot), at its height: a slot's width plus a gap to its right
    let s8 = centre(&slots[SLOTS - 1]);
    let want = (s8.0 + slots[SLOTS - 1].w / 2.0 + PAGE_DOT / 2.0 + 14.0, s8.1);
    let mut best: Option<(f32, Rect)> = None;
    // left of the handle's centre: the corner under the map's panel, not the column down the screen's edge
    // fx1: the map's handle sits on the plate's lower left corner now: the bound is the set pill's column (the
    // screen's right edge less a target), not the handle
    let _ = centre(&handle);
    let (mut x, x_end) = (ax.floor(), (w - PAGE_DOT / 2.0).min(w - EDGE - t));
    while x <= x_end {
        let mut y = (below + t / 2.0).ceil();
        while y <= ay {
            let r = centred(x, y, t);
            y += 2.0;
            let on_screen = r.x >= 0.0 && r.y >= below && r.x + r.w <= w && r.y + r.h <= h;
            if !on_screen || blocked.iter().any(|b| meets(&r, b)) {
                continue;
            }
            let c = centre(&r);
            if faces.iter().any(|(f, radius)| {
                let fc = centre(f);
                (c.0 - fc.0).hypot(c.1 - fc.1) < PAGE_DOT / 2.0 + radius + 8.0
            }) {
                continue;
            }
            let (px, py) = script_point(&r);
            if shared.iter().chain(blocked).any(|o| o.contains(px, py))
                || shared.iter().chain(blocked).any(|o| {
                    let (ox, oy) = script_point(o);
                    r.contains(ox, oy)
                })
            {
                continue;
            }
            // d57p (playtest: "super far away from everything... not to the right of the tornado stance button"): as
            // near as it fits to the spot just right of slot 8 (the ring's top slot), not as far from everything
            // a finger's room: every neighbour's centre three quarters of a target away (`page_owns`)
            if shared.iter().any(|o| (centre(o).0 - c.0).hypot(centre(o).1 - c.1) < 0.75 * t) {
                continue;
            }
            let off = (c.0 - want.0).hypot(c.1 - want.1);
            if best.is_none_or(|(n, _)| off < n) {
                best = Some((off, r));
            }
        }
        x += 2.0;
    }
    best.map(|(_, r)| r)
}

/// Where each control goes on this screen
pub(super) struct Layout {
    pub(super) card: Rect,
    pub(super) portrait: Rect,
    rail: [Rect; 6],
    /// The rail's open/close handle, under the status card right of the rail's column
    handle: Rect,
    chat: Rect,
    stick: (f32, f32),
    pub(super) minimap: Rect,
    pub(super) map_panel: Rect,
    zoom_in: Rect,
    zoom_out: Rect,
    reset: Rect,
    /// The map's collapse handle, under the map's panel at its right end (d13)
    pub(super) map_handle: Rect,
    /// The map collapsed: a round compass medallion in the panel's top right corner that brings it back, the
    /// camera's three buttons in a column under it, a glass strip behind them (d13)
    pub(super) map_medallion: Rect,
    camera_collapsed: [Rect; 3],
    map_column: Rect,
    /// Where the level-up buttons go: under the target's plate, between the chat's lines and the map's panel
    pub(super) levelup: Rect,
    attack: Rect,
    slots: [Rect; SLOTS],
    /// ts: the outer four's page switch
    page: Rect,
    crosshair: Rect,
    talk: Rect,
    set: Rect,
    /// The EXP bars' strip along the bottom
    exp: Rect,
    /// The chat's lines and input, right of the rail under the card
    pub(super) chat_area: Rect,
}

impl Layout {
    /// `target`: the least tap target (`UiFrame::touch_min`); `line`: the HUD's line height
    pub(super) fn new(w: f32, h: f32, target: f32, line: f32) -> Self {
        let t = target.max(MIN_TARGET);
        let card_h = (4.0 * line + 18.0).max(PORTRAIT - 4.0);
        // mJ: wider with a larger text size (its numbers were cut)
        let card = Rect::new(EDGE + PORTRAIT / 2.0, EDGE + 2.0, CARD_W.max((line * 11.0).floor()), card_h);
        let portrait = Rect::new(EDGE, EDGE, PORTRAIT, PORTRAIT);
        let rail_w = t.max(64.0);
        let pitch = t.max(62.0);
        let rail_top = (card.y + card.h).max(portrait.y + portrait.h) + 6.0;
        let rail = std::array::from_fn(|i| Rect::new(EDGE, rail_top + i as f32 * pitch, rail_w, pitch));
        let chat = Rect::new(EDGE, rail_top + 6.0 * pitch + 4.0, rail_w, t);
        let handle = Rect::new(EDGE + rail_w + 6.0, card.y + card.h + 4.0, t, t);
        let stick = (EDGE + rail_w + 16.0 + STICK_R, h - STICK_BOTTOM - STICK_R);

        // top right: the map, three buttons tall, the buttons on its left
        let small = t;
        let side = 3.0 * small;
        let minimap = Rect::new(w - EDGE - 6.0 - side, EDGE + 6.0, side, side);
        // fx1 (rv1 A4): no camera buttons beside the map any more (+ / − / locate read as the map's zoom, and held a
        // column the target frame needs): pinch zooms the camera, the wheel's Minimap page resets it
        let button = |_: f32| Rect::new(0.0, 0.0, 0.0, 0.0);
        let map_panel = Rect::new(
            minimap.x - 8.0,
            EDGE,
            w - EDGE - (minimap.x - 8.0),
            side + 12.0 + 2.0 * line + 4.0,
        );

        // fx1 (rv1 B5): the fold arrow on the plate's own lower left corner, not under it in the skill cluster
        let map_handle = Rect::new(
            (map_panel.x - small * 0.45).floor(),
            (map_panel.y + map_panel.h - small).floor(),
            small,
            small,
        );
        let map_medallion = Rect::new(w - EDGE - 6.0 - small, EDGE + 6.0, small, small);
        // d60e (playtest: "stuck on the one where I don't have a button to reset the camera"), d60h (playtest: not "out in
        // the middle of nowhere ... not take up more screen real estate than it needs"): the reset is a compass in the
        // map's own top left corner, there only while the view is off its start (turned, tilted, zoomed): its needle
        // shows where the camera faces, a tap brings the view back and it goes. Folded, under the medallion
        let zero = Rect::new(0.0, 0.0, 0.0, 0.0);
        let camera_collapsed = [zero, zero, Rect::new(map_medallion.x, (map_medallion.y + small + 8.0).floor(), small, small)];
        let reset = Rect::new(minimap.x, minimap.y, small, small);
        let map_column = Rect::new(map_medallion.x - 4.0, EDGE, small + 8.0, small + 12.0);

        let (ax, ay) = (w - ATTACK_RIGHT, h - ATTACK_BOTTOM);
        let round = |(deg, r): (f32, f32), size: f32| {
            let (sin, cos) = deg.to_radians().sin_cos();
            centred(ax + r * cos, ay - r * sin, size)
        };
        let slot_size = t.max(64.0);
        let mut slots = [Rect::new(0.0, 0.0, 0.0, 0.0); SLOTS];
        for (slot, at) in slots.iter_mut().zip(ARC) {
            *slot = round(at, slot_size);
        }
        for (slot, at) in slots[ARC.len()..].iter_mut().zip(OUTER) {
            *slot = round(at, OUTER_SIZE.max(t));
        }
        let talk = round(TALK, t.max(64.0));
        let stick_right = stick.0 + STICK_R + 16.0;
        let exp = Rect::new(stick_right, h - 30.0, (talk.x - 12.0 - stick_right).max(0.0), 26.0);
        let chat_area = Rect::new(
            handle.x + handle.w + 12.0,
            card.y + card.h + BUFF + 2.0 * BUFF_GAP + 6.0,
            // fy1 (rv4 H8): at most 30% of the width and three lines (it grew toward the character's head); the
            // bottom left is the stick's and the bottom middle the pickups'
            (w * 0.3).min(380.0).max(240.0),
            (3.0 * line + 40.0).min(h * 0.4),
        );
        // the level-up buttons: two pills stacked under the target's plate (its name, HP and a cast line), right of
        // the chat's lines and left of the map's panel, wide enough for their labels
        let levelup_right = map_panel.x - (small * 0.45).ceil() - 12.0;
        let levelup_left = (chat_area.x + chat_area.w + 12.0).min(levelup_right - LEVELUP_W);
        let levelup_w = (levelup_right - levelup_left).min(LEVELUP_W + 40.0);
        let levelup = Rect::new(
            levelup_right - levelup_w,
            (14.0 + 3.0 * line + 24.0).floor(),
            levelup_w,
            2.0 * t + 8.0,
        );
        let attack = centred(ax, ay, ATTACK);
        let crosshair = round(CROSSHAIR, t);
        let set = Rect::new(w - EDGE - t, h - EDGE - t, t, t);
        // hs: the page toggle in the cluster's empty upper right corner (mf's spot in the ring's gap on the left if a
        // screen has no room there)
        let page = {
            let mut blocked = vec![attack, crosshair, talk, set, exp, chat_area, levelup, map_panel, map_column, map_medallion];
            blocked.extend(camera_collapsed);
            blocked.extend([button(0.0), button(1.0), button(2.0)]);
            let mut faces: Vec<(Rect, f32)> =
                slots.iter().enumerate().map(|(i, r)| (*r, if i < ARC.len() { r.w } else { r.w * 0.92 } / 2.0)).collect();
            faces.extend([(map_handle, map_handle.w * 0.31), (attack, ATTACK / 2.0), (crosshair, crosshair.w * 0.42), (talk, talk.w * 0.46)]);
            let below = map_panel.y + map_panel.h;
            // the search (a few thousand spots) once per screen size, target and text size, not every frame (a few kept:
            // portrait lays out its game part at another height)
            thread_local! {
                static PAGE_SPOTS: std::cell::RefCell<Vec<([u32; 4], Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
            }
            let key = [w.to_bits(), h.to_bits(), t.to_bits(), line.to_bits()];
            let known = PAGE_SPOTS.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, r)| *r));
            known.unwrap_or_else(|| {
                let r = page_spot(w, h, t, attack, &slots, map_handle, below, &blocked, &faces).unwrap_or_else(|| round(PAGE_LEFT, t));
                PAGE_SPOTS.with(|c| {
                    let mut c = c.borrow_mut();
                    if c.len() >= 4 {
                        c.remove(0);
                    }
                    c.push((key, r));
                });
                r
            })
        };
        Self {
            card,
            portrait,
            rail,
            handle,
            chat,
            stick,
            minimap,
            map_panel,
            zoom_in: button(0.0),
            zoom_out: button(1.0),
            reset,
            map_handle,
            map_medallion,
            camera_collapsed,
            map_column,
            levelup,
            attack,
            slots,
            page,
            crosshair,
            talk,
            set,
            exp,
            chat_area,
        }
    }

    /// d19: the map's panel's top and height (the controller's narrower panel keeps them)
    pub(super) fn map_top(&self) -> f32 {
        self.map_panel.y
    }

    pub(super) fn map_panel_h(&self) -> f32 {
        self.map_panel.h
    }

    fn stick_base(&self) -> Rect {
        centred(self.stick.0, self.stick.1, 2.0 * STICK_R)
    }

    /// hs: a finger at (x, y) is the page toggle's: on its tap square and nearer its centre than the centre of each
    /// neighbour whose square it is on too (the slots, the map's handle while the map is shown: slot 4's, slot 8's
    /// and the handle's meet it at their corners, slot 3's at a larger text size); the faces stay apart
    pub(super) fn page_owns(&self, x: f32, y: f32, map_collapsed: bool) -> bool {
        let d = |r: &Rect| (r.x + r.w / 2.0 - x).hypot(r.y + r.h / 2.0 - y);
        let handle = (!map_collapsed).then_some(&self.map_handle);
        self.page.contains(x, y) && self.slots.iter().chain(handle).all(|r| !r.contains(x, y) || d(&self.page) <= d(r))
    }

    /// The span (left, right) along the screen's bottom between the stick and the Attack cluster's controls (its
    /// slots, Talk, the crosshair): where a window docks clear of them (the NPC dialog)
    pub(super) fn lane(&self, h: f32) -> (f32, f32) {
        let right = self
            .slots
            .iter()
            .chain([&self.talk, &self.attack, &self.crosshair, &self.set, &self.page])
            .copied()
            .chain(self.potions())
            .filter(|r| r.w > 0.0 && r.y + r.h > h * 0.5)
            .map(|r| r.x)
            .fold(self.exp.x + self.exp.w + 12.0, f32::min);
        (self.exp.x, right - 12.0)
    }

    /// pH: what the touch HUD covers, for the damage numbers to keep off: the status card with its portrait, the map's
    /// panel (or its folded column), the Attack cluster with its slots, the stick, the EXP strip, the rail while open
    pub(super) fn keep_clear(&self, faces: &[Option<super::SlotFace>], page: u8, rail_open: bool, map_collapsed: bool) -> Vec<Rect> {
        use crate::glass::union;
        let card = union(self.card, self.portrait);
        let map = if map_collapsed {
            self.map_column
        } else {
            union(self.map_panel, self.map_handle)
        };
        let cluster = self
            .slots
            .iter()
            .enumerate()
            .filter(|(i, r)| r.w > 0.0 && outer_shown(faces, *i, page))
            .map(|(_, r)| *r)
            .chain([self.attack, self.crosshair, self.talk, self.set, self.page])
            .reduce(union)
            .unwrap_or(self.attack);
        let [hp, sp] = self.potions();
        let mut out = vec![card, map, cluster, self.stick_base(), self.exp, crate::glass::union(hp, sp)];
        if rail_open {
            out.push(self.rail.iter().copied().fold(self.chat, union));
        }
        out
    }

    /// fx1 (rv1 A6): the potion buttons' places: HP where Talk was (the cluster's lower left), SP left of it, a
    /// touch target each (drawn at 48 or the target's size)
    pub(super) fn potions(&self) -> [Rect; 2] {
        let s = self.talk.w.min(64.0).max(48.0).floor();
        let hp = centred(self.talk.x + self.talk.w / 2.0, self.talk.y + self.talk.h / 2.0, s);
        let sp = Rect::new(hp.x - s - 10.0, hp.y, s, s);
        [hp, sp]
    }

    /// fx1 (rv1 B2): the armed skill's pill (and its ✕'s disc in it): over the EXP bars in the lane between the stick
    /// and the cluster, a touch tall
    pub(super) fn armed_pill(&self, ui: &UiFrame, name: &str) -> (Rect, Rect) {
        let scale = crate::glass::BODY;
        let h = ui.touch_min().max(44.0);
        let tw = crate::glass::measure_bold(ui, name, scale) + crate::glass::measure(ui, ARMED_PROMPT, scale);
        let (l, r) = self.lane(self.exp.y + self.exp.h);
        let w = (tw + h / 2.0 + 8.0 + h).min((r - l).max(h * 3.0)).ceil();
        let x = ((l + r) / 2.0 - w / 2.0).floor();
        let pill = Rect::new(x, (self.exp.y - 10.0 - h).floor(), w, h);
        let d = (h - 10.0).floor();
        (pill, Rect::new(pill.x + pill.w - d - 5.0, pill.y + 5.0, d, d))
    }

    /// The span (left, right) along the screen's top between the status card and the map's panel
    pub(super) fn top_lane(&self) -> (f32, f32) {
        (self.card.x + self.card.w + 12.0, self.map_panel.x - 12.0)
    }

    /// The camera's three buttons: beside the map, or under its medallion while it is collapsed
    fn camera_buttons(&self, map_collapsed: bool) -> [Rect; 3] {
        if map_collapsed {
            self.camera_collapsed
        } else {
            [self.zoom_in, self.zoom_out, self.reset]
        }
    }

    /// Every control's tap target, the outer slots only while they hold something, the rail only while open
    fn zones<'a>(
        &'a self,
        faces: &'a [Option<super::SlotFace>],
        page: u8,
        rail_open: bool,
        map_collapsed: bool,
    ) -> impl Iterator<Item = Rect> + 'a {
        let [zoom_in, zoom_out, reset] = self.camera_buttons(map_collapsed);
        let map_toggle = if map_collapsed { self.map_medallion } else { self.map_handle };
        let fixed = [
            self.stick_base(),
            zoom_in,
            zoom_out,
            reset,
            map_toggle,
            self.attack,
            self.crosshair,
            self.set,
            self.page,
            self.portrait,
        ];
        let outer = self.slots[ARC.len()..]
            .iter()
            .enumerate()
            .filter(move |(i, _)| outer_shown(faces, ARC.len() + i, page))
            .map(|(_, r)| *r);
        fixed
            .into_iter()
            // fx1: the camera's buttons are gone (zero rects)
            .filter(|r| r.w > 0.0)
            .chain(self.rail.into_iter().filter(move |_| rail_open))
            .chain(self.slots[..ARC.len()].iter().copied())
            .chain(outer)
    }
}

/// What the controls asked this frame, besides the game's [`TouchInput`]
#[derive(Debug, Clone, Copy, Default)]
pub struct MobileTaps {
    pub rail: Option<RailButton>,
    pub chat: bool,
    /// The portrait or the handle opened or closed the rail
    pub rail_toggled: bool,
    /// The map's handle or medallion collapsed or brought back the map
    pub map_toggled: bool,
}

/// nm: the bag's new items counted on the rail's Inventory medallion (the rail open), else on the portrait
pub(super) fn new_badge(ui: &mut UiFrame, layout: &Layout, rail: &RailState, n: usize) {
    if n == 0 {
        return;
    }
    let at = RAIL.iter().position(|(b, _)| *b == RailButton::Inventory).unwrap_or(0);
    match layout.rail.get(at) {
        Some(r) if rail.shown >= 1.0 => {
            let d = (r.h - style::line(ui) - 2.0).min(r.w).floor();
            let m = Rect::new((r.x + (r.w - d) / 2.0).floor(), r.y, d, d);
            crate::item_marks::count_badge(ui, m.x + m.w + 6.0, m.y + 6.0, n, 0.7);
        }
        _ if rail.shown <= 0.0 => {
            // d60r: on the portrait (it opens the wheel, whose Items is the bag; the handle is gone)
            let h = layout.portrait;
            crate::item_marks::count_badge(ui, h.x + h.w - 4.0, h.y + 6.0, n, 0.7);
        }
        _ => {}
    }
}

/// The rail's state between frames
#[derive(Debug, Default)]
pub struct RailState {
    /// Open (the client keeps it in config.json across launches)
    pub open: bool,
    /// How far it is drawn open, 0 to 1 (the slide)
    shown: f32,
    /// `elapsed_secs` at the last frame
    clock: f32,
}

impl TouchControls {
    /// The iOS HUD's controls: draws them, returns what they ask. `art`: the HUD's art is loaded
    pub(super) fn build_mobile(
        &mut self,
        ui: &mut UiFrame,
        layout: &Layout,
        slots: &TouchSlots,
        art_loaded: bool,
        rail: &mut RailState,
        map_collapsed: &mut bool,
        busy: bool,
    ) -> (TouchInput, MobileTaps) {
        // d17: while an NPC talks (dialog, deal, prompt, shop) the controls that open another window or act in the
        // world (rail buttons, chat, Attack, its slots, crosshair, Talk) are drawn faint and take no taps: their
        // presses still swallow the finger, so it does not reach the world under them
        let inert = |p: super::touch::Press| if busy { super::touch::Press::default() } else { p };
        let dim = if busy { BUSY_ALPHA } else { 1.0 };
        self.zones.clear();
        let page = self.outer_page % OUTER_PAGES;
        self.zones.extend(layout.zones(&slots.faces, page, rail.open, *map_collapsed));
        // fx1 (rv1 B2): the armed skill's pill (its ✕ cancels), a finger on it the HUD's
        let armed_pill = slots.armed.as_ref().filter(|_| !busy).map(|(name, _)| layout.armed_pill(ui, name));
        if let Some((r, _)) = armed_pill {
            self.zones.push(r);
        }
        let (ptrs, count) = self.pointers(ui);
        let ptrs = &ptrs[..count];
        // hs: where the page toggle's tap square meets slot 4's, slot 8's or the map handle's, the nearest centre
        // takes the finger
        let collapsed = *map_collapsed;
        let (mine, rest): (Vec<_>, Vec<_>) = ptrs.iter().copied().partition(|p| layout.page_owns(p.x, p.y, collapsed));
        let mut out = TouchInput::default();
        let mut taps = MobileTaps::default();

        // d60r (playtest: "the down arrow button isn't useful ... just click on the portrait"): the portrait opens the
        // quick menu's wheel; the ▼ Menu handle is gone (d60p: the side panel, the rail, went before it)
        let portrait = self.press(ui, PORTRAIT_ID, layout.portrait, ptrs);
        rail.open = false;
        if portrait.tapped {
            self.wheel = Some(nostalre_game::touch_wheel::TouchWheel::sticky(None));
            self.wheel_opened = true;
        }
        // the slide: 0 closed to 1 open over RAIL_SLIDE, from the frame's clock
        let now = ui.elapsed_secs;
        let dt = (now - rail.clock).clamp(0.0, 0.1);
        rail.clock = now;
        let step = dt / RAIL_SLIDE;
        rail.shown = if rail.open { (rail.shown + step).min(1.0) } else { (rail.shown - step).max(0.0) };

        // the rail, under its glass strip, sliding down from under the portrait while it opens
        let k = rail.shown;
        if k > 0.0 {
            let ease = 1.0 - (1.0 - k) * (1.0 - k);
            let (first, last) = (layout.rail[0], layout.rail[layout.rail.len() - 1]);
            let full = last.y + last.h - first.y;
            let strip = Rect::new(first.x, first.y, first.w, (full * ease).max(1.0));
            // fx1 (rv1 A10): a fuller glass behind the column (its labels read as text on the world)
            glass(ui, Rect::new(strip.x - 4.0, strip.y - 2.0, strip.w + 8.0, strip.h + 6.0), 22.0, 0.72 * k);
            for (i, ((button, label), r)) in RAIL.iter().zip(layout.rail).enumerate() {
                let slide = (1.0 - ease) * (r.y - first.y + r.h);
                let r = Rect::new(r.x, r.y - slide, r.w, r.h);
                let p = if rail.open {
                    inert(self.press(ui, WidgetId(RAIL_BASE_ID + i as u32), r, ptrs))
                } else {
                    super::touch::Press::default()
                };
                let d = (r.h - style::line(ui) - 2.0).min(r.w).floor();
                let m = Rect::new((r.x + (r.w - d) / 2.0).floor(), r.y, d, d);
                let ka = k * dim;
                let painted = rail_art(*button).filter(|_| art_loaded);
                medallion_a(ui, m, painted, p.held, if *button == RailButton::More { "" } else { &label[..1] }, ka);
                if *button == RailButton::More {
                    // three dots: more
                    let dot = (m.w * 0.12).max(4.0).floor();
                    let (cx, cy) = (m.x + m.w / 2.0, m.y + m.h / 2.0);
                    for k in [-1.0f32, 0.0, 1.0] {
                        let c = Rect::new((cx + k * dot * 1.9 - dot / 2.0).floor(), (cy - dot / 2.0).floor(), dot, dot);
                        style::push_white(ui, disc(c, rgba(46, 72, 120, ka)));
                    }
                }
                let baseline = style::baseline(ui, r.y + d - 3.0);
                let lw = style::measure_bold(ui, label);
                let (text, outline) = ([1.0, 1.0, 1.0, ka], [OUTLINE[0], OUTLINE[1], OUTLINE[2], OUTLINE[3] * ka]);
                style::text_outlined(ui, (r.x + (r.w - lw) / 2.0).floor(), baseline, label, text, outline);
                if p.tapped && k >= 1.0 {
                    taps.rail = Some(*button);
                    // d60j: More opens the quick menu's wheel (the client opens it as it did for a held Chat)
                    if *button == RailButton::More {
                        self.wheel = Some(nostalre_game::touch_wheel::TouchWheel::sticky(None));
                        self.wheel_opened = true;
                    }
                }
            }
        }
        // tw: a tap is the chat (on its lift); d60j: a hold no longer opens the wheel (the rail's More does)
        // d60t (playtest: "this chat button is kind of out in the middle of nowhere ... stick that into the radial
        // menu"): no Chat medallion in landscape; the wheel's Chat opens the chat bar
        let _ = (CHAT_ID, CHAT_ART, busy);

        out.stick = self.stick_mobile(ui, layout, ptrs);

        // the map's handle (shown) or its medallion (collapsed) collapses or brings it back
        if *map_collapsed {
            glass(ui, layout.map_column, layout.map_column.w / 2.0, 0.55);
            let p = self.press(ui, MAP_MEDALLION_ID, layout.map_medallion, ptrs);
            folded_map(ui, layout.map_medallion, art_loaded, p.held);
            if p.tapped {
                *map_collapsed = false;
                taps.map_toggled = true;
            }
        } else {
            let p = self.press(ui, MAP_HANDLE_ID, layout.map_handle, &rest);
            let d = (layout.map_handle.w * 0.62).floor();
            let c = centred_in(layout.map_handle, d);
            round_glass(ui, c, p.held);
            let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
            chevron(ui, cx, cy - 1.0, 0.0, -1.0, (d * 0.42).floor(), rgba(46, 72, 120, 1.0));
            if p.tapped {
                *map_collapsed = true;
                taps.map_toggled = true;
            }
        }

        // the camera's buttons beside the map, or under its medallion. d60h: the reset only while the view is off its
        // start, as a compass
        let [zoom_in_r, zoom_out_r, reset_r] = layout.camera_buttons(*map_collapsed);
        let zoom_in = self.press(ui, ZOOM_IN_ID, zoom_in_r, ptrs);
        let zoom_out = self.press(ui, ZOOM_OUT_ID, zoom_out_r, ptrs);
        // open, the minimap window draws it and takes its tap (the map is a window over the HUD)
        let reset_r = if slots.camera_turn.is_some() && *map_collapsed { reset_r } else { Rect::new(0.0, 0.0, 0.0, 0.0) };
        let reset = self.press(ui, RESET_ID, reset_r, ptrs);
        if let Some(turn) = slots.camera_turn
            && reset_r.w > 0.0
        {
            let d = (reset_r.w * 0.56).floor();
            // tucked into the corner (the map's own top left), the finger's square around it
            let c = Rect::new(reset_r.x + 4.0, reset_r.y + 4.0, d, d);
            round_glass(ui, c, reset.held);
            compass(ui, c, turn);
        }
        for (r, p, glyph) in [
            (zoom_in_r, zoom_in, Glyph::Plus),
            (zoom_out_r, zoom_out, Glyph::Minus),
        ] {
            // fx1 (rv1 A4): none drawn (zero rects); kept for a layout that brings one back
            if r.w <= 0.0 {
                continue;
            }
            // d60e: the fold arrow's size
            let d = (r.w * 0.62).floor();
            let c = centred_in(r, d);
            round_glass(ui, c, p.held);
            glyph.draw(ui, c);
        }
        out.zoom = f32::from(zoom_out.held) - f32::from(zoom_in.held);
        out.reset = reset.tapped;

        // Attack and its arc
        let attack = inert(self.press(ui, ATTACK_ID, layout.attack, ptrs));
        // fx1 (rv1 B4, playtest): one action button: it shows what a press does (the sword and "Attack", or a plain
        // medallion with "Talk" / "Pick up"); the separate Talk button is gone
        let act = slots.act.unwrap_or(nostalre_game::context_action::Act::Attack);
        let fights = act == nostalre_game::context_action::Act::Attack;
        // fy1 (rv4 U1, C2): Talk wears the speech bubble with its word at the foot, as Attack wears the sword
        let talks = act.label() == "Talk";
        let face = if fights { ATTACK_ART } else if talks { TALK_ART } else { SLOT_ART };
        medallion_a(ui, layout.attack, art_loaded.then(|| art(face)), attack.held, "", dim);
        if !art_loaded || !(fights || talks) {
            let scale = if fights { crate::glass::BODY } else { crate::glass::TITLE };
            let label = act.label();
            let lw = crate::glass::measure_bold(ui, label, scale);
            let a = layout.attack;
            crate::glass::text_bold(ui, (a.x + (a.w - lw) / 2.0).floor(), crate::glass::baseline_in(ui, a, scale), label, [1.0, 1.0, 1.0, dim], scale);
        } else {
            let a = layout.attack;
            let label = act.label();
            let lw = style::measure_bold(ui, label);
            let text = [1.0, 1.0, 1.0, dim];
            let outline = [OUTLINE[0], OUTLINE[1], OUTLINE[2], OUTLINE[3] * dim];
            style::text_outlined(ui, (a.x + (a.w - lw) / 2.0).floor(), a.y + a.h - 10.0, label, text, outline);
        }
        out.attack = attack.tapped;
        for (i, r) in layout.slots.iter().enumerate() {
            let at = set_index(i, page);
            let face = slots.faces[at].as_ref();
            if !outer_shown(&slots.faces, i, page) {
                continue;
            }
            let p = inert(self.press(ui, super::touch::slot_id(i), *r, &rest));
            let d = if i < ARC.len() { r.w } else { r.w * 0.92 }.floor();
            let m = centred_in(*r, d);
            // d43: a combo skill's window (a Taekwon kick, a Monk combo): the halo behind, faint while shut
            let combo = face.map(|f| f.combo).unwrap_or_default();
            super::combo::halo(ui, m, m.w / 2.0, combo, dim);
            // fx1 (rv1 B10): an empty set shows one "+" slot (Hold to add), not eight ghost discs
            let set_empty = slots.faces.iter().all(Option::is_none);
            if face.is_some() {
                medallion_a(ui, m, art_loaded.then(|| art(SLOT_ART)), p.held, "", dim);
            } else if !busy && (!set_empty || i == 0) {
                empty_slot(ui, m, p.held);
            }
            if let Some(face) = face {
                let size = (ICON * d / 64.0).floor();
                let ia = dim * super::combo::icon_alpha(combo);
                image(ui, centred_in(m, size), TextureRef::Named(face.icon.clone().into()), [1.0, 1.0, 1.0, ia]);
                face.element_corner(ui, centred_in(m, size), dim);
                super::combo::timer(ui, m, combo, dim);
                super::combo::delay(ui, inset(m, 3.0), true, face.cooldown, face.refused, dim);
                if let Some(count) = &face.count {
                    let cw = style::measure_bold(ui, count);
                    let baseline = m.y + m.h - 6.0;
                    let text = [style::TEXT[0], style::TEXT[1], style::TEXT[2], style::TEXT[3] * dim];
                    let outline = [OUTLINE[0], OUTLINE[1], OUTLINE[2], OUTLINE[3] * dim];
                    style::text_outlined(ui, (m.x + (m.w - cw) / 2.0).floor(), baseline, count, text, outline);
                }
            }
            // fx1 (rv1 B2): the armed skill's slot ringed in gold, pulsing
            if slots.armed.as_ref().is_some_and(|(_, s)| *s == Some(at)) {
                let pulse = 0.65 + 0.35 * (ui.elapsed_secs * 5.0).sin();
                let ring = inset(m, -4.0);
                crate::glass::push(ui, crate::glass::rounded_ring(ring, ring.w / 2.0, 4.0, [1.0, 0.82, 0.3, pulse]));
            }
            if p.tapped && out.slot.is_none() {
                out.slot = Some(at);
                if face.is_none() && !busy {
                    // pH: the finger that landed: held on, it opens the slot picker
                    let finger = ptrs.iter().find(|f| f.landed && r.contains(f.x, f.y)).map(|f| f.id);
                    self.slot_hold = finger.map(|id| (id, i, ui.ctx.now_ms));
                }
            }
        }
        // pH: an empty slot held down: the picker opens for it (the finger must stay on the slot, the slot empty)
        if let Some((id, i, since)) = self.slot_hold {
            let r = layout.slots[i];
            let still = !busy
                && slots.faces[set_index(i, page)].is_none()
                && ptrs.iter().any(|f| f.id == id && r.contains(f.x, f.y));
            if !still {
                self.slot_hold = None;
            } else if ui.ctx.now_ms.saturating_sub(since) >= super::touch::SLOT_HOLD_MS {
                self.slot_hold = None;
                out.slot_hold = Some(set_index(i, page));
            }
        }
        // wz: no "Hold to set" bubble any more (playtest: useless); an empty slot held still opens its picker
        let cross = inert(self.press(ui, TARGET_ID, layout.crosshair, ptrs));
        let d = (layout.crosshair.w * 0.84).floor();
        medallion_a(ui, centred_in(layout.crosshair, d), art_loaded.then(|| art(TARGET_ART)), cross.held, "", dim);
        if !art_loaded {
            Glyph::Locate.draw(ui, centred_in(layout.crosshair, d));
        }
        out.cycle_target = cross.tapped;

        // Talk: lit while an NPC is in reach (faint while a conversation is under way). ta: not drawn at all while none
        // is (a faint Talk sat in the field all the time); its place stays its own, so nothing else moves, and a
        // finger there walks
        // fx1 (rv1 B4, playtest): no separate Talk by touch (it was a tenth button with Chat's icon): the action button
        // talks; its place stays free

        let set = self.press(ui, SET_ID, layout.set, ptrs);
        let s = layout.set;
        let pill = Rect::new(
            (s.x + (s.w - SET_PILL.0) / 2.0).floor(),
            (s.y + (s.h - SET_PILL.1) / 2.0).floor(),
            SET_PILL.0,
            SET_PILL.1,
        );
        // fx1 (rv1 B5): the pill says what it is ("Set 1/3"), as wide as that, against the screen's corner
        let label = SET_LABELS[slots.set as usize % SET_LABELS.len()];
        let pw = (style::measure_bold(ui, label) + 18.0).ceil().max(SET_PILL.0);
        let pill = Rect::new((s.x + s.w - pw).floor(), pill.y, pw, pill.h);
        glass(ui, pill, SET_PILL.1 / 2.0, if set.held { 0.95 } else { 0.7 });
        label_dark(ui, pill, label);
        out.next_set = set.tapped;

        // fx1 (rv1 B2): "Cold Bolt · Tap a target  ✕" over the bottom middle, by the right thumb
        if let (Some((r, x_r)), Some((name, _))) = (armed_pill, slots.armed.as_ref()) {
            let p = self.press(ui, ARMED_CANCEL_ID, r, ptrs);
            let g = crate::glass::rounded(r, r.h / 2.0, [0.03, 0.06, 0.13, 0.86]);
            crate::glass::push(ui, g);
            crate::glass::push(ui, crate::glass::rounded_ring(r, r.h / 2.0, 2.0, [1.0, 0.82, 0.3, 0.95]));
            let scale = crate::glass::BODY;
            let bl = crate::glass::baseline_in(ui, r, scale);
            let x = r.x + r.h / 2.0;
            crate::glass::text_bold(ui, x, bl, name, [1.0, 0.86, 0.45, 1.0], scale);
            let nw = crate::glass::measure_bold(ui, name, scale);
            crate::glass::text(ui, x + nw, bl, ARMED_PROMPT, crate::glass::WHITE, scale);
            let held = if p.held { 0.5 } else { 0.28 };
            style::push_white(ui, disc(x_r, [1.0, 1.0, 1.0, held]));
            let (cx, cy, k) = (x_r.x + x_r.w / 2.0, x_r.y + x_r.h / 2.0, x_r.w * 0.22);
            crate::glass::push(ui, crate::glass::line_mesh([cx - k, cy - k], [cx + k, cy + k], 2.5, crate::glass::WHITE));
            crate::glass::push(ui, crate::glass::line_mesh([cx - k, cy + k], [cx + k, cy - k], 2.5, crate::glass::WHITE));
            out.cancel_armed = p.tapped;
        }

        // ts: the outer four's page. mf: a small round glass toggle, two dots stacked (the first page's the upper
        // one), the page's dot lit gold. hs: in the cluster's upper right corner
        let flip = inert(self.press(ui, PAGE_ID, layout.page, &mine));
        let pr = centred_in(layout.page, PAGE_DOT);
        page_toggle(ui, pr, page, flip.held, dim);
        // fy1 (rv4 H11): the two dots say what they are: the outer slots' page
        small_caption(ui, pr.x + pr.w / 2.0, pr.y + pr.h + 1.0, &format!("Page {}", page % OUTER_PAGES + 1), dim);
        if flip.tapped {
            self.outer_page = (page + 1) % OUTER_PAGES;
            self.slot_hold = None;
        }
        (out, taps)
    }

    /// The stick: a finger that lands on it holds it until lifted; returns where it points
    fn stick_mobile(&mut self, ui: &mut UiFrame, layout: &Layout, ptrs: &[Pointer]) -> (f32, f32) {
        let (cx, cy) = layout.stick;
        let base = layout.stick_base();
        ui.interact(STICK_ID, base);
        let held = self
            .stick
            .and_then(|id| ptrs.iter().find(|p| p.id == id))
            .or_else(|| ptrs.iter().find(|p| p.landed && base.contains(p.x, p.y)));
        self.stick = held.map(|p| p.id);
        let v = held.map_or((0.0, 0.0), |p| unit((p.x - cx) / STICK_R, (p.y - cy) / STICK_R));
        style::push_white(ui, disc(base, [1.0, 1.0, 1.0, 0.55]));
        style::push_white(ui, disc(inset(base, 2.0), [0.86, 0.92, 1.0, 0.26]));
        style::push_white(
            ui,
            draw::radial_gradient(cx, cy, STICK_R - 2.0, STICK_R - 2.0, [1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 0.18]),
        );
        // the four ways, as chevrons inside the rim
        let arm = STICK_R - 16.0;
        for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            chevron(ui, cx + dx * arm, cy + dy * arm, dx, dy, 9.0, [1.0, 1.0, 1.0, 0.85]);
        }
        let travel = STICK_R - KNOB_R;
        let knob = centred(cx + v.0 * travel, cy + v.1 * travel, 2.0 * KNOB_R);
        style::push_white(ui, disc(Rect::new(knob.x, knob.y + 2.0, knob.w, knob.h), SHADOW));
        style::push_white(ui, disc(knob, [1.0, 1.0, 1.0, 0.9]));
        let (top, bottom) = if held.is_some() {
            (KNOB_BOTTOM, KNOB_TOP)
        } else {
            (KNOB_TOP, KNOB_BOTTOM)
        };
        let face = inset(knob, 2.0);
        style::push_white(ui, draw::rounded_rect_vgrad(face.x, face.y, face.w, face.h, face.w / 2.0, top, bottom));
        v
    }
}

const SET_LABELS: [&str; 3] = ["Set 1/3", "Set 2/3", "Set 3/3"];

/// fx1 (rv1 B2): the armed pill's words after the skill's name, and its ✕'s target
const ARMED_PROMPT: &str = " · Tap a target";
pub const ARMED_CANCEL_ID: WidgetId = WidgetId(7060);

/// How faint the controls that wait are drawn while an NPC talks (d17)
pub(super) const BUSY_ALPHA: f32 = 0.38;

impl Layout {
    /// d29: the stick's top edge (the quest tracker keeps above it)
    pub(super) fn stick_top(&self) -> f32 {
        self.stick.1 - STICK_R
    }
}

/// The status card: the round portrait over the card's left end, name and level, HP and SP with their numbers,
/// weight and zeny; the buffs in a row under it. With `live_portrait` (the client has the player's sprite) the
/// portrait is a gold ring round a sky-blue glass face, and the returned (draw call index, face rect) is where the
/// client puts the player's head (d13); else the bundle's art
pub(super) fn status_card(
    ui: &mut UiFrame,
    ctx: &BuildCtx,
    layout: &Layout,
    art_loaded: bool,
    live_portrait: bool,
) -> (Option<(usize, Rect)>, Rect) {
    let c = &*ctx.character;
    let card = layout.card;
    glass(ui, card, 16.0, 1.0);
    let line = style::line(ui);
    let left = layout.portrait.x + layout.portrait.w + 8.0;
    let right = card.x + card.w - 12.0;
    let mut top = card.y + 7.0;

    let level = format!("Lv {}", c.base_level);
    let level_w = style::measure_bold(ui, &level);
    let name = style::fit(ui, &c.name, right - left - level_w - 10.0);
    style::text_plain_bold(ui, left, style::baseline(ui, top), &name, INK);
    style::text_plain_bold(ui, right - level_w, style::baseline(ui, top), &level, LEVEL);
    top += line + 2.0;

    for (label, cur, max, fill, ink) in [
        ("HP", c.hp, c.max_hp, style::HP, HP_INK),
        ("SP", c.sp, c.max_sp, style::SP, SP_INK),
    ] {
        let numbers = format!("{} / {}", format_thousands(i64::from(cur)), format_thousands(i64::from(max)));
        let numbers_w = style::measure(ui, &numbers).max(style::measure(ui, "000 / 000"));
        let label_w = style::measure_bold(ui, "HP") + 6.0;
        let baseline = style::baseline(ui, top);
        // pB: HP under 25%: the bar, its label and numbers red, the bar pulsing
        let low = label == "HP" && low_hp(cur, max);
        let pulse = 0.5 + 0.5 * (ui.elapsed_secs * 6.0).sin();
        let (fill, ink, num_ink) = if low { (LOW_HP, LOW_HP_INK, LOW_HP_INK) } else { (fill, ink, INK_SOFT) };
        style::text_plain_bold(ui, left, baseline, label, ink);
        style::text_plain(ui, right - style::measure(ui, &numbers), baseline, &numbers, num_ink);
        let bar_h = 9.0;
        let bar = Rect::new(
            left + label_w,
            (top + (line - bar_h) / 2.0).floor(),
            (right - numbers_w - 8.0 - left - label_w).max(10.0),
            bar_h,
        );
        if low {
            let glow = inset(bar, -3.0);
            style::push_white(ui, draw::rounded_rect(glow.x, glow.y, glow.w, glow.h, glow.h / 2.0, rgba(255, 40, 40, 0.18 + 0.4 * pulse)));
        }
        glass_bar(ui, bar, style::ratio(cur, max), fill);
        top += line;
    }
    top += 2.0;

    let inv = &c.inventory;
    let percent = if inv.max_weight > 0 { inv.weight * 100 / inv.max_weight } else { 0 };
    let weight = format!("Wt {percent}%");
    // d46: 90% (no attacks or skills) in red; the server's own threshold (50%: no natural recovery) in orange
    let color = if inv.load() == nostalre_game::inventory::WeightLoad::Over { rgba(210, 30, 30, 1.0) } else if inv.is_overweight() { WARN_INK } else { INK };
    let baseline = style::baseline(ui, top);
    // fx1 (rv1 A9): the weight only once it matters (from 50%, amber; 90%, red); the line is zeny's otherwise
    let weight_w = if weight_shown(percent, inv.is_overweight()) {
        style::text_plain(ui, left, baseline, &weight, color);
        style::measure(ui, &weight) + 10.0
    } else {
        0.0
    };
    let zeny = format!("{} z", format_thousands(i64::from(inv.zeny)));
    let zeny_w = style::measure(ui, &zeny);
    style::text_plain(ui, right - zeny_w, baseline, &zeny, INK);
    let coin = (line * 0.62).floor();
    let coin_r = Rect::new(right - zeny_w - coin - 5.0, (top + (line - coin) / 2.0).floor(), coin, coin);
    style::push_white(ui, disc(coin_r, GOLD));
    style::push_white(ui, disc(inset(coin_r, 1.5), rgba(255, 214, 92, 1.0)));
    // fx1 (rv1 A1, A7): the points to spend as small chips in this line ("+15 Stats", "+3 Skills"), on the card
    // rather than big pills beside it that took the target frame's room
    let chips = Rect::new(left + weight_w, top - 2.0, (coin_r.x - 8.0 - left - weight_w).max(0.0), line + 4.0);

    // the portrait: the player's own head (the client draws it into the face), else the art, else the
    // character's initial on the medallion
    let p = layout.portrait;
    style::push_white(ui, disc(Rect::new(p.x, p.y + 2.0, p.w, p.h), SHADOW));
    let mut face = None;
    if live_portrait {
        style::push_white(ui, draw::rounded_rect_vgrad(p.x, p.y, p.w, p.h, p.w / 2.0, GOLD_LIGHT, GOLD));
        let rim = inset(p, PORTRAIT_RIM);
        style::push_white(ui, disc(rim, rgba(255, 250, 236, 0.95)));
        let f = inset(rim, 1.5);
        style::push_white(ui, draw::rounded_rect_vgrad(f.x, f.y, f.w, f.h, f.w / 2.0, SKY_TOP, SKY_BOTTOM));
        face = Some((ui.draw_calls.len(), f));
    } else if art_loaded {
        image(ui, p, TextureRef::Named(art(PORTRAIT_ART).into()), [1.0; 4]);
    } else {
        let initial: String = c.name.chars().take(1).collect();
        medallion(ui, p, None, false, &initial);
    }

    // buffs
    let y = (card.y + card.h + BUFF_GAP).max(p.y + p.h - BUFF);
    // d60r: from where the ▼ Menu handle was (it is gone)
    let x0 = left.max(layout.handle.x);
    buffs_row(ui, ctx, x0, y, right - x0);
    (face, chips)
}

/// fx1 (rv1 A9): the card names the weight from 50% (or the server's own overweight mark)
pub(super) fn weight_shown(percent: i32, overweight: bool) -> bool {
    percent >= 50 || overweight
}

/// The player's buffs in a row from (`x0`, `y`), as many as fit in `w` (d20: also the bottom-bar layout's).
/// d44: every status the server shows: one the client's table has no art for is a tile with its initials (named by
/// the skill it comes from: Fury, Soul Link, Esma's ready...); more than fit end in "+N"; a tap shows a status's
/// name, what it does and its time left under the row (a tap on "+N" lists the rest)
pub(super) fn buffs_row(ui: &mut UiFrame, ctx: &BuildCtx, x0: f32, y: f32, w: f32) {
    use crate::game::status_icon_bar::{category_colour, draw_status_face};
    use nostalre_game::status_icon::{StatusCategory, status_fallback, status_hidden};
    let c = &*ctx.character;
    let now = ui.ctx.now_ms;
    // mf: no weight pill (rw/ow): the server's Weight50/90 statuses are drawn with their own icons like any other
    let per_row = (((w + BUFF_GAP) / (BUFF + BUFF_GAP)).floor() as usize).max(1);
    // (status, art, name, what it does, category)
    let mut rows = Vec::new();
    // d46: spirit spheres (or a Gunslinger's coins) first: Asura, Finger Offensive, Fling need them
    let spheres = nostalre_game::character::ActiveStatus { efst: -3, val1: i32::from(c.spirits), start_ms: 0, end_ms: None, icon_loaded: false };
    if c.spirits > 0 {
        // Gunslinger 24, Rebellion 4215, their baby forms 4239 and 4240
        let gunslinger = matches!(ctx.job_class, 24 | 4215 | 4239 | 4240);
        let name = if gunslinger { format!("{} coins", c.spirits) } else { format!("{} spirit spheres", c.spirits) };
        rows.push((&spheres, None, name, String::new(), StatusCategory::Buff));
    }
    for status in &c.active_statuses {
        // hf: the server's bookkeeping (the mail's daily counter: "Dailysendmailcnt" after opening the mail)
        if status_hidden(status.efst) {
            continue;
        }
        if let Some(info) = status_icon_info(status.efst) {
            // mf: an endow's or a converter's element after its name (its icon has the element's corner)
            let name = match nostalre_game::element_mark::status_element(status.efst, status.val1) {
                Some(e) => format!("{} · {}", info.name, nostalre_game::element_mark::element_name(e)),
                None => info.name.to_string(),
            };
            rows.push((status, Some(info), name, info.description.to_string(), info.category));
        } else if let Some((name, skill, _)) = status_fallback(status.efst) {
            let skill = skill
                .and_then(|id| nostalre_game::skill::SkillEnum::try_from_value(u32::from(id)).ok())
                .map(|s| ctx.data.skill_name_for(s).to_string());
            // named by its skill (Explosion Spirits, Frenzy...), else by rAthena's status name; no description
            // exists for these (kRO's stateiconinfo is not in our data)
            let name = skill.unwrap_or_else(|| name.to_string());
            let what = String::new();
            rows.push((status, None, name, what, StatusCategory::Toggle));
        }
    }
    // mf: the server's overweight icons (Weight50 / Weight90) first, so a full row never folds them into "+N"
    rows.sort_by_key(|r| !matches!(r.0.efst, 35 | 36));
    let room = if w < BUFF { 0 } else if rows.len() > per_row { per_row.saturating_sub(1) } else { rows.len() };
    // rt: a tap on a window over the row (a sheet opened over the status card) is the window's, not the note's
    let tapped_id = WidgetId(BUFF_NOTE_ID);
    let mut tapped: Option<(i16, u64)> = ui.state.get::<Option<(i16, u64)>>(tapped_id).copied().flatten();
    if tapped.is_some_and(|(_, at)| now.saturating_sub(at) > BUFF_NOTE_MS) {
        tapped = None;
    }
    for (k, (status, info, name, _, category)) in rows.iter().take(room).enumerate() {
        let r = Rect::new(x0 + k as f32 * (BUFF + BUFF_GAP), y, BUFF, BUFF);
        let label = tile_label(status, *info, name);
        draw_status_face(ui, r, status, *info, *category, &label, now);
        if ui.interact(WidgetId(BUFF_NOTE_ID + 1 + k as u32), r).clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            ui.any_interactive_hovered = true;
            tapped = if tapped.is_some_and(|(e, _)| e == status.efst) { None } else { Some((status.efst, now)) };
        }
    }
    if rows.len() > room && w >= BUFF {
        let r = Rect::new(x0 + room as f32 * (BUFF + BUFF_GAP), y, BUFF, BUFF);
        style::fill(ui, r, rgba(20, 28, 44, 0.75));
        let more = format!("+{}", rows.len() - room);
        style::text_centered(ui, r.x + r.w / 2.0, style::baseline(ui, r.y + (r.h - style::line(ui)) / 2.0), &more, style::TEXT);
        // mf: the taps on "+N" are the HUD's (not a walk), and the note lists the rest with their icons
        if ui.interact(WidgetId(BUFF_NOTE_ID + 45), r).clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            ui.any_interactive_hovered = true;
            tapped = if tapped.is_some_and(|(e, _)| e == -2) { None } else { Some((-2, now)) };
        }
    }
    ui.state.set(tapped_id, tapped);
    // the note under the row
    let Some((efst, _)) = tapped else {
        return;
    };
    // (text, colour, bold, the row's status drawn before it: the "+N" list)
    let mut lines: Vec<(String, [f32; 4], bool, Option<usize>)> = Vec::new();
    if efst == -2 {
        for (k, (status, _, name, _, category)) in rows.iter().enumerate().skip(room) {
            lines.push((with_time(name, status, now), category_colour(*category), false, Some(k)));
        }
    } else if let Some((status, _, name, what, category)) = rows.iter().find(|r| r.0.efst == efst) {
        lines.push((with_time(name, status, now), category_colour(*category), true, None));
        for l in what.split('\n').filter(|l| !l.is_empty()) {
            lines.push((l.to_string(), style::DIM, false, None));
        }
    } else {
        return;
    }
    let line = style::line(ui);
    let pad = 8.0;
    let max_w = (ui.ctx.screen_width * 0.45).max(200.0);
    // mf: a line with a status gets its icon (line high) before the words
    let icon = if lines.iter().any(|l| l.3.is_some()) { line + 6.0 } else { 0.0 };
    let line_h = line.max(icon - 2.0);
    let width = lines
        .iter()
        .map(|(t, _, bold, _)| if *bold { style::measure_bold(ui, t) } else { style::measure(ui, t) })
        .fold(0.0f32, f32::max)
        .min(max_w);
    let note = Rect::new(x0, y + BUFF + BUFF_GAP, width + icon + 2.0 * pad, lines.len() as f32 * line_h + 2.0 * pad);
    style::fill(ui, note, rgba(14, 20, 34, 0.86));
    for (n, (t, color, bold, row)) in lines.iter().enumerate() {
        let top = note.y + pad + n as f32 * line_h;
        if let Some((status, info, name, _, category)) = row.and_then(|k| rows.get(k)) {
            let r = Rect::new(note.x + pad, top + (line_h - (icon - 6.0)) / 2.0, icon - 6.0, icon - 6.0);
            draw_status_face(ui, r, status, *info, *category, &tile_label(status, *info, name), now);
        }
        let baseline = style::baseline(ui, top + (line_h - line) / 2.0);
        let t = style::fit(ui, t, max_w);
        if *bold {
            style::text_bold(ui, note.x + pad + icon, baseline, &t, *color);
        } else {
            style::text(ui, note.x + pad + icon, baseline, &t, *color);
        }
    }
}

/// d44: what a status tile says over its face: a sphere count; nothing on the client's own art; else the initials of
/// its name (mf: also when the client's table names an icon the data does not have, rather than a blank tile)
fn tile_label(status: &nostalre_game::character::ActiveStatus, info: Option<&nostalre_game::status_icon::StatusIconInfo>, name: &str) -> String {
    if status.efst == -3 {
        format!("{}", status.val1)
    } else if info.is_some() && status.icon_loaded {
        String::new()
    } else {
        nostalre_game::status_icon::status_initials(name)
    }
}

/// d44: a status's name with its time left ("Blessing · 1:45")
fn with_time(name: &str, status: &nostalre_game::character::ActiveStatus, now: u64) -> String {
    match status.end_ms {
        Some(end) => {
            let secs = end.saturating_sub(now) / 1000;
            if secs >= 60 { format!("{name} · {}:{:02}", secs / 60, secs % 60) } else { format!("{name} · {secs} s") }
        }
        None => name.to_string(),
    }
}

/// d44: the buff row's tap note (its state, and the ids of the row's taps after it)
const BUFF_NOTE_ID: u32 = 7200;
const BUFF_NOTE_MS: u64 = 5000;

/// d17: the minimap's marks (`viewpoint`, an NPC's guide) while the map is collapsed: up to three dots of their
/// colours along the medallion's lower right, so a guide's marks are not lost with the map folded away
pub(super) fn marks_badge(ui: &mut UiFrame, r: Rect, colors: &[[f32; 3]]) {
    let d = (r.w * 0.22).clamp(10.0, 16.0).floor();
    let (cx, cy, rad) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w / 2.0 - d * 0.35);
    for (i, c) in colors.iter().take(3).enumerate() {
        // from the right (0°) down round the rim, 28° apart
        let a = (i as f32 * 28.0 + 20.0).to_radians();
        let dot = centred(cx + rad * a.cos(), cy + rad * a.sin(), d);
        style::push_white(ui, disc(Rect::new(dot.x, dot.y + 1.0, dot.w, dot.h), SHADOW));
        style::push_white(ui, disc(dot, [1.0, 1.0, 1.0, 1.0]));
        style::push_white(ui, disc(inset(dot, 2.0), [c[0], c[1], c[2], 1.0]));
    }
}

/// The collapsed map's medallion (d14): a folded map (hud/map.png, design/hud-v1/prompt-map.txt), never turning;
/// without the art, the plain medallion with "Map" on it
pub(super) fn folded_map(ui: &mut UiFrame, r: Rect, art_loaded: bool, held: bool) {
    medallion(ui, r, art_loaded.then(|| art(MAP_ART)), held, "Map");
}

/// The map's glass panel (the minimap window draws the map in `layout.minimap`), the map's name and the
/// player's cell under it
pub(super) fn map_panel(ui: &mut UiFrame, ctx: &BuildCtx, input: &super::HudInput, layout: &Layout) {
    map_panel_in(ui, ctx, input, layout, layout.map_panel, true, false);
}

/// d19: the map's panel over `panel` (controller mode: just round the map, no room for the camera's buttons); without
/// `framed` (see-through) no glass, the name and cell in outlined white
/// d24: the map's name in at most two lines of `max` and the text scale for them: one line when it fits; else two
/// (broken where the longer line is shortest); else two a step smaller (0.85); cut only past that
pub(super) fn name_lines_scaled(ui: &UiFrame, name: &str, max: f32) -> (Vec<String>, f32) {
    use crate::glass as g;
    if g::measure_bold(ui, name, 1.0) <= max {
        return (vec![name.to_string()], 1.0);
    }
    let words: Vec<&str> = name.split(' ').collect();
    for scale in [1.0, 0.85] {
        let best = (1..words.len())
            .map(|k| (words[..k].join(" "), words[k..].join(" ")))
            .min_by(|a, b| {
                let wa = g::measure_bold(ui, &a.0, scale).max(g::measure_bold(ui, &a.1, scale));
                let wb = g::measure_bold(ui, &b.0, scale).max(g::measure_bold(ui, &b.1, scale));
                wa.total_cmp(&wb)
            });
        if let Some((a, b)) = best {
            let fits = g::measure_bold(ui, &a, scale).max(g::measure_bold(ui, &b, scale)) <= max;
            if fits || scale < 1.0 {
                return (vec![g::fit_bold(ui, &a, max, scale), g::fit_bold(ui, &b, max, scale)], scale);
            }
        }
    }
    (vec![g::fit_bold(ui, name, max, 0.85)], 0.85)
}

/// d24: the controller's map panel width: as wide as its map, or wider (leftward, up to `cap`) when the name's two
/// lines need it, so a long name ("Prontera, Capital of Rune-Midgarts") is not cut
pub(super) fn pad_panel_w(ui: &UiFrame, ctx: &BuildCtx, input: &super::HudInput, base: f32, cap: f32) -> f32 {
    use crate::glass as g;
    let Some(place) = &input.place else {
        return base;
    };
    let name = super::plate_name(ctx.data, &place.map);
    let line = style::line(ui);
    let extra = 28.0 + (line * 0.55).floor() + 6.0 + 4.0;
    if g::measure_bold(ui, name, 1.0) + extra <= base {
        return base;
    }
    let words: Vec<&str> = name.split(' ').collect();
    let two = (1..words.len())
        .map(|k| g::measure_bold(ui, &words[..k].join(" "), 1.0).max(g::measure_bold(ui, &words[k..].join(" "), 1.0)))
        .fold(f32::MAX, f32::min);
    let need = if two == f32::MAX { g::measure_bold(ui, name, 1.0) } else { two };
    (need + extra).ceil().clamp(base, cap.max(base))
}

/// d24: the lines the map's name takes under a map `map_w` wide in controller mode (the panel grows to fit)
pub(super) fn pad_name_lines(ui: &UiFrame, ctx: &BuildCtx, input: &super::HudInput, panel_w: f32) -> usize {
    let line = style::line(ui);
    let pin = (line * 0.55).floor();
    input.place.as_ref().map_or(1, |p| name_lines_scaled(ui, super::plate_name(ctx.data, &p.map), panel_w - 28.0 - pin - 6.0).0.len())
}

/// `wrap` (d24, controller mode): the name in up to two lines (the panel was made tall enough) instead of cut
pub(super) fn map_panel_in(ui: &mut UiFrame, ctx: &BuildCtx, input: &super::HudInput, layout: &Layout, panel: Rect, framed: bool, wrap: bool) {
    if !framed {
        let Some(place) = &input.place else {
            return;
        };
        let m = layout.minimap;
        let line = style::line(ui);
        let centre = m.x + m.w / 2.0;
        let full = super::plate_name(ctx.data, &place.map);
        let room = if wrap { panel.w - 16.0 } else { m.w + 20.0 };
        let (names, scale) = if wrap { name_lines_scaled(ui, full, room) } else { (vec![fit_bold(ui, full, room)], 1.0) };
        let centre = if wrap { panel.x + panel.w / 2.0 } else { centre };
        let mut top = m.y + m.h + 6.0;
        for name in &names {
            if scale < 1.0 {
                let w = crate::glass::measure_bold(ui, name, scale);
                let bl = crate::glass::baseline(ui, top + (line - crate::glass::line(ui, scale)) / 2.0, scale);
                crate::glass::text_bold(ui, (centre - w / 2.0).floor(), bl, name, style::TEXT, scale);
            } else {
                let w = style::measure_bold(ui, name);
                style::text_outlined(ui, (centre - w / 2.0).floor(), style::baseline(ui, top), name, style::TEXT, OUTLINE);
            }
            top += line;
        }
        // fx3 (rv3 T17): the numbers only with Show coordinates
        let coords = if nostalre_game::comfort::show_coordinates() { format!("{}, {}", place.x, place.y) } else { String::new() };
        let cw = style::measure(ui, &coords);
        style::text_outlined(ui, (centre - cw / 2.0).floor(), style::baseline(ui, top), &coords, [1.0, 1.0, 1.0, 0.8], OUTLINE);
        return;
    }
    glass(ui, panel, 16.0, 1.0);
    let m = layout.minimap;
    style::push_white(ui, draw::rounded_rect(m.x - 2.0, m.y - 2.0, m.w + 4.0, m.h + 4.0, 10.0, GOLD));
    style::push_white(ui, draw::rounded_rect(m.x, m.y, m.w, m.h, 8.0, rgba(20, 28, 48, 0.9)));
    let Some(place) = &input.place else {
        return;
    };
    let line = style::line(ui);
    let centre = panel.x + panel.w / 2.0;
    let top = m.y + m.h + 6.0;
    let full = super::plate_name(ctx.data, &place.map);
    let pin = (line * 0.55).floor();
    let max = panel.w - 28.0 - pin - 6.0;
    let (names, scale) = if wrap { name_lines_scaled(ui, full, max) } else { (vec![fit_bold(ui, full, max)], 1.0) };
    let mut top = top;
    for (i, name) in names.iter().enumerate() {
        let w = if scale < 1.0 { crate::glass::measure_bold(ui, name, scale) } else { style::measure_bold(ui, name) };
        let x = (centre - (w + pin + 6.0) / 2.0).floor();
        if i == 0 {
            // a map pin: a gold drop with a light dot
            let pin_r = Rect::new(x, (top + (line - pin) / 2.0 - 1.0).floor(), pin, pin);
            style::push_white(ui, disc(pin_r, rgba(222, 150, 40, 1.0)));
            style::push_white(ui, disc(centred_in(pin_r, (pin * 0.4).floor()), [1.0, 1.0, 1.0, 0.95]));
        }
        if scale < 1.0 {
            let bl = crate::glass::baseline(ui, top + (line - crate::glass::line(ui, scale)) / 2.0, scale);
            crate::glass::text_bold(ui, x + pin + 6.0, bl, name, INK, scale);
        } else {
            style::text_plain_bold(ui, x + pin + 6.0, style::baseline(ui, top), name, INK);
        }
        top += line;
    }
    // fx3 (rv3 T17): the numbers only with Show coordinates
    let coords = if nostalre_game::comfort::show_coordinates() { format!("{}, {}", place.x, place.y) } else { String::new() };
    let cw = style::measure(ui, &coords);
    style::text_plain(ui, (centre - cw / 2.0).floor(), style::baseline(ui, top), &coords, INK_SOFT);
}

/// `text` cut with an ellipsis to `max` wide in bold
fn fit_bold(ui: &UiFrame, text: &str, max: f32) -> String {
    if style::measure_bold(ui, text) <= max {
        return text.to_string();
    }
    let mut cut: String = text.to_string();
    while !cut.is_empty() && style::measure_bold(ui, &format!("{cut}…")) > max {
        cut.pop();
    }
    format!("{}…", cut.trim_end())
}

/// The base and job EXP bars along the bottom edge, in a glass strip
pub(super) fn exp_bars(ui: &mut UiFrame, ctx: &BuildCtx, layout: &Layout) {
    exp_bars_in(ui, ctx, layout.exp);
}

/// The EXP bars in `r` (d18: the controller's HUD puts them under its hotbar)
pub(super) fn exp_bars_in(ui: &mut UiFrame, ctx: &BuildCtx, r: Rect) {
    if r.w < 120.0 {
        return;
    }
    let c = &*ctx.character;
    glass(ui, r, r.h / 2.0, 0.85);
    let line = style::line(ui);
    let pad = 14.0;
    let gap = 30.0;
    let half = ((r.w - 2.0 * pad - gap) / 2.0).floor();
    // fy1 (rv4 H11): each half on one row, label | bar | percent ("Job Lv 40" sat on the end of the base bar, the
    // labels over the bars' ends)
    let baseline = style::baseline(ui, r.y + (r.h - line) / 2.0);
    let bar_y = (r.y + (r.h - EXP_H) / 2.0).floor();
    for (i, (label, ratio, fill)) in [
        (format!("Base Lv {}", c.base_level), c.base_exp_percentage(), style::EXP),
        (format!("Job Lv {}", c.job_level), c.job_exp_percentage(), style::JOB_EXP),
    ]
    .into_iter()
    .enumerate()
    {
        let x = r.x + pad + i as f32 * (half + gap);
        let percent = format!("{:.1}%", (ratio * 1000.0).floor() * 0.1);
        let lw = style::measure_bold(ui, &label);
        let pw = style::measure(ui, &percent);
        style::text_plain_bold(ui, x, baseline, &label, INK);
        style::text_plain(ui, x + half - pw, baseline, &percent, INK_SOFT);
        let bx = (x + lw + 10.0).floor();
        let bw = (x + half - pw - 10.0 - bx).max(0.0);
        if bw >= 24.0 {
            glass_bar(ui, Rect::new(bx, bar_y, bw, EXP_H), ratio, fill);
        }
    }
    // a gold star between the two
    let sx = r.x + pad + half + gap / 2.0;
    let sy = r.y + r.h / 2.0;
    diamond(ui, sx, sy, 6.0, GOLD_LIGHT);
}

/// A frosted-glass panel with a thin gold trim, `alpha` of its usual strength
pub(super) fn glass(ui: &mut UiFrame, r: Rect, radius: f32, alpha: f32) {
    let a = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    style::push_white(ui, draw::rounded_rect(r.x, r.y + 2.0, r.w, r.h, radius, a(SHADOW)));
    style::push_white(ui, draw::rounded_rect_vgrad(r.x, r.y, r.w, r.h, radius, a(GOLD_LIGHT), a(GOLD)));
    let i = inset(r, 1.5);
    style::push_white(
        ui,
        draw::rounded_rect_vgrad(i.x, i.y, i.w, i.h, radius - 1.5, a(GLASS_TOP), a(GLASS_BOTTOM)),
    );
}

/// A thin bar on the glass: its track, its fill, a gloss line
/// pB: under a quarter of the Max HP (and alive)
pub(super) fn low_hp<T: Into<u64>>(cur: T, max: T) -> bool {
    let (cur, max) = (cur.into(), max.into());
    max > 0 && cur > 0 && cur * 4 < max
}

/// pB: the low-HP bar and its ink
pub(super) const LOW_HP: style::Fill = style::Fill(rgba(255, 110, 100, 1.0), rgba(200, 20, 24, 1.0));
pub(super) const LOW_HP_INK: [f32; 4] = rgba(205, 24, 28, 1.0);

pub(super) fn glass_bar(ui: &mut UiFrame, r: Rect, ratio: f32, fill: style::Fill) {
    let fill = crate::palette::fill(fill);
    let radius = r.h / 2.0;
    style::push_white(ui, draw::rounded_rect(r.x, r.y, r.w, r.h, radius, TRACK));
    let w = (r.w * ratio.clamp(0.0, 1.0)).round();
    if w >= 2.0 {
        style::push_white(ui, draw::rounded_rect_vgrad(r.x, r.y, w, r.h, radius, fill.0, fill.1));
        if w > 2.0 * radius {
            style::fill(ui, Rect::new(r.x + radius, r.y + 1.0, w - 2.0 * radius, 1.0), [1.0, 1.0, 1.0, 0.45]);
        }
    }
}

/// A round button: its art, else a gold ring round a sky-blue face with `fallback` on it; darker while held
fn medallion(ui: &mut UiFrame, r: Rect, art: Option<&'static str>, held: bool, fallback: &str) {
    medallion_a(ui, r, art, held, fallback, 1.0);
}

pub(super) fn medallion_a(ui: &mut UiFrame, r: Rect, art: Option<&'static str>, held: bool, fallback: &str, alpha: f32) {
    let r = if held { inset(r, (r.w * 0.04).floor()) } else { r };
    let tint = if held { PRESSED } else { [1.0; 4] };
    let tint = [tint[0], tint[1], tint[2], alpha];
    match art {
        Some(path) => image(ui, r, TextureRef::Named(path.into()), tint),
        None => {
            let a = |c: [f32; 4]| [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], c[3] * alpha];
            style::push_white(ui, disc(Rect::new(r.x, r.y + 2.0, r.w, r.h), a(SHADOW)));
            style::push_white(ui, draw::rounded_rect_vgrad(r.x, r.y, r.w, r.h, r.w / 2.0, a(GOLD_LIGHT), a(GOLD)));
            let f = inset(r, (r.w * 0.06).max(2.0));
            style::push_white(ui, draw::rounded_rect_vgrad(f.x, f.y, f.w, f.h, f.w / 2.0, a(SKY_TOP), a(SKY_BOTTOM)));
            if !fallback.is_empty() {
                label_dark(ui, r, fallback);
            }
        }
    }
}

/// An empty quick slot: a faint frosted ring, so the filled ones stand out (d12; d11 drew the full blue medallion)
pub(super) fn empty_slot(ui: &mut UiFrame, r: Rect, held: bool) {
    let r = inset(r, (r.w * 0.06).floor());
    // fx1 (rv1 B10): more contrast on stone (a dark face under the light rim, a clear "+")
    style::push_white(ui, disc(r, [1.0, 1.0, 1.0, if held { 0.8 } else { 0.62 }]));
    style::push_white(ui, disc(inset(r, 2.0), rgba(20, 30, 54, 0.62)));
    style::push_white(ui, disc(inset(r, 3.0), [0.86, 0.92, 1.0, if held { 0.32 } else { 0.12 }]));
    // pB: a "+": a slot to fill
    let size = (r.w * 0.28).floor().max(8.0);
    let (cx, cy) = ((r.x + r.w / 2.0).floor(), (r.y + r.h / 2.0).floor());
    let ink = [1.0, 1.0, 1.0, if held { 0.9 } else { 0.8 }];
    style::push_white(ui, draw::rounded_rect(cx - size / 2.0, cy - 1.0, size, 2.0, 1.0, ink));
    style::push_white(ui, draw::rounded_rect(cx - 1.0, cy - size / 2.0, 2.0, size, 1.0, ink));
}

/// A small round glass button (the camera's)
pub(super) fn round_glass(ui: &mut UiFrame, r: Rect, held: bool) {
    style::push_white(ui, disc(Rect::new(r.x, r.y + 2.0, r.w, r.h), SHADOW));
    style::push_white(ui, disc(r, GOLD));
    let f = inset(r, 1.5);
    let (top, bottom) = if held { (SKY_BOTTOM, SKY_TOP) } else { (SKY_TOP, SKY_BOTTOM) };
    style::push_white(ui, draw::rounded_rect_vgrad(f.x, f.y, f.w, f.h, f.w / 2.0, top, bottom));
}

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Plus,
    Minus,
    Locate,
}

impl Glyph {
    fn draw(self, ui: &mut UiFrame, r: Rect) {
        self.draw_ink(ui, r, rgba(46, 72, 120, 1.0), rgba(222, 236, 250, 1.0));
    }

    /// ux: the same glyph in `ink` (the world map's zoom and locate buttons share the HUD map's), `notch` the
    /// button's own face under the locate arrow's notch
    pub(crate) fn draw_ink(self, ui: &mut UiFrame, r: Rect, ink: [f32; 4], notch_ink: [f32; 4]) {
        let size = (r.w * 0.42).floor();
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let bar = |ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32| style::fill(ui, Rect::new(x.floor(), y.floor(), w, h), ink);
        match self {
            Glyph::Plus => {
                bar(ui, cx - size / 2.0, cy - 1.5, size, 3.0);
                bar(ui, cx - 1.5, cy - size / 2.0, 3.0, size);
            }
            Glyph::Minus => bar(ui, cx - size / 2.0, cy - 1.5, size, 3.0),
            Glyph::Locate => {
                // a navigation arrow pointing up and right
                let s = size * 0.6;
                let mesh = triangle([cx + s, cy - s], [cx - s, cy - s * 0.1], [cx + s * 0.1, cy + s], ink);
                style::push_white(ui, mesh);
                let notch = triangle([cx + s * 0.1, cy + s], [cx - s, cy - s * 0.1], [cx, cy], notch_ink);
                style::push_white(ui, notch);
            }
        }
    }
}

/// d60h: the camera's compass as a glass disc in `c` (the minimap window draws it over the map's corner)
pub(crate) fn camera_compass(ui: &mut UiFrame, c: Rect, turn: f32, held: bool) {
    round_glass(ui, c, held);
    compass(ui, c, turn);
}

/// d60h: the camera's compass in `c`: a needle turned by the view's `turn` (degrees clockwise from its start), its
/// north half red, its south half pale
fn compass(ui: &mut UiFrame, c: Rect, turn: f32) {
    let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    let len = c.w * 0.34;
    let half = c.w * 0.11;
    // the needle points where the start view's "up" now is: against the turn
    let a = (-turn).to_radians();
    let (sin, cos) = a.sin_cos();
    let tip = [cx + len * sin, cy - len * cos];
    let tail = [cx - len * sin, cy + len * cos];
    let left = [cx - half * cos, cy - half * sin];
    let right = [cx + half * cos, cy + half * sin];
    style::push_white(ui, triangle(tip, left, right, rgba(214, 64, 52, 1.0)));
    style::push_white(ui, triangle(tail, right, left, rgba(120, 136, 164, 1.0)));
}

/// mf: the outer page's toggle in `r`: a glass disc with a dot for each page, `page`'s lit
fn page_toggle(ui: &mut UiFrame, r: Rect, page: u8, held: bool, dim: f32) {
    style::push_white(ui, disc(Rect::new(r.x, r.y + 1.5, r.w, r.h), [SHADOW[0], SHADOW[1], SHADOW[2], SHADOW[3] * dim]));
    glass(ui, r, r.w / 2.0, if held { 0.95 } else { 0.75 } * dim);
    let d = (r.w * 0.26).floor();
    let gap = (r.w * 0.1).floor();
    let cx = r.x + r.w / 2.0;
    let top = r.y + (r.h - (OUTER_PAGES as f32 * d + (OUTER_PAGES as f32 - 1.0) * gap)) / 2.0;
    for p in 0..OUTER_PAGES {
        let dot = Rect::new((cx - d / 2.0).floor(), (top + p as f32 * (d + gap)).floor(), d, d);
        if p == page % OUTER_PAGES {
            style::push_white(ui, disc(inset(dot, -1.5), [GOLD[0], GOLD[1], GOLD[2], dim]));
            style::push_white(ui, disc(dot, [GOLD_LIGHT[0], GOLD_LIGHT[1], GOLD_LIGHT[2], dim]));
        } else {
            style::push_white(ui, disc(dot, [INK_SOFT[0], INK_SOFT[1], INK_SOFT[2], 0.45 * dim]));
        }
    }
}

/// fy1 (rv4 H11): a small outlined caption centred on `cx` from `top` (a control's word under it)
fn small_caption(ui: &mut UiFrame, cx: f32, top: f32, text: &str, alpha: f32) {
    let k = 0.62;
    let w = crate::glass::measure_bold(ui, text, k);
    let x = (cx - w / 2.0).floor();
    let bl = crate::glass::baseline(ui, top, k);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        crate::glass::text_bold(ui, x + dx, bl + dy, text, [0.05, 0.08, 0.16, 0.7 * alpha], k);
    }
    crate::glass::text_bold(ui, x, bl, text, [1.0, 1.0, 1.0, 0.95 * alpha], k);
}

/// `text` in dark bold in the middle of `r`
pub(super) fn label_dark(ui: &mut UiFrame, r: Rect, text: &str) {
    let w = style::measure_bold(ui, text);
    let baseline = style::baseline(ui, r.y + ((r.h - style::line(ui)) / 2.0).floor());
    style::text_plain_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline, text, INK);
}

/// `text` in white outlined bold in the middle of `r`
pub(super) fn label_in(ui: &mut UiFrame, r: Rect, text: &str) {
    let w = style::measure_bold(ui, text);
    let baseline = style::baseline(ui, r.y + ((r.h - style::line(ui)) / 2.0).floor());
    style::text_outlined(ui, (r.x + (r.w - w) / 2.0).floor(), baseline, text, style::TEXT, OUTLINE);
}

pub(super) fn image(ui: &mut UiFrame, r: Rect, texture: TextureRef, color: [f32; 4]) {
    let (v, i) = draw::quad_vertices(r.x, r.y, r.w, r.h, color);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture,
    });
}

pub(super) fn centred_in(r: Rect, size: f32) -> Rect {
    centred(r.x + r.w / 2.0, r.y + r.h / 2.0, size)
}

pub(super) fn inset(r: Rect, by: f32) -> Rect {
    Rect::new(r.x + by, r.y + by, r.w - 2.0 * by, r.h - 2.0 * by)
}

pub(super) fn disc(r: Rect, color: [f32; 4]) -> style::Mesh {
    draw::rounded_rect(r.x, r.y, r.w, r.h, r.w * 0.5, color)
}

fn triangle(a: [f32; 2], b: [f32; 2], c: [f32; 2], color: [f32; 4]) -> style::Mesh {
    let v = |p: [f32; 2]| UiVertex {
        position: p,
        tex_coord: [0.5, 0.5],
        color,
    };
    (vec![v(a), v(b), v(c)], vec![0, 1, 2])
}

/// A chevron at (x, y) pointing (dx, dy), `size` across
pub(super) fn chevron(ui: &mut UiFrame, x: f32, y: f32, dx: f32, dy: f32, size: f32, color: [f32; 4]) {
    let (px, py) = (-dy, dx);
    let tip = [x + dx * size * 0.5, y + dy * size * 0.5];
    let a = [x - dx * size * 0.3 + px * size * 0.6, y - dy * size * 0.3 + py * size * 0.6];
    let b = [x - dx * size * 0.3 - px * size * 0.6, y - dy * size * 0.3 - py * size * 0.6];
    style::push_white(ui, triangle(tip, a, b, color));
}

fn diamond(ui: &mut UiFrame, x: f32, y: f32, r: f32, color: [f32; 4]) {
    style::push_white(ui, triangle([x, y - r], [x + r * 0.7, y], [x - r * 0.7, y], color));
    style::push_white(ui, triangle([x, y + r], [x - r * 0.7, y], [x + r * 0.7, y], color));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_full() -> Vec<Option<super::super::SlotFace>> {
        vec![None; nostalre_game::hotkey::PAD_SET_SLOTS]
    }

    fn check(w: f32, h: f32, target: f32) {
        let l = Layout::new(w, h, target, 17.0);
        // every control on the screen, and its target at least the touch minimum
        let mut all: Vec<Rect> = l.zones(&faces_full(), 0, true, false).collect();
        all.extend(l.zones(&faces_full(), 1, true, true));
        // ts: page 1 draws all four outer slots, page 0 none of them while empty; the page pill always
        assert_eq!(l.zones(&faces_full(), 1, false, false).count(), l.zones(&faces_full(), 0, false, false).count() + OUTER.len());
        assert!(l.zones(&faces_full(), 0, false, false).any(|r| (r.x, r.y, r.w, r.h) == (l.page.x, l.page.y, l.page.w, l.page.h)));
        all.extend(l.slots[ARC.len()..].iter().copied());
        for r in &all {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h, "{r:?} off a {w}x{h} screen");
            assert!(r.w >= target - 0.5 && r.h >= target - 0.5, "{r:?} under {target}");
        }
        // the round ones' circles apart: the arc, the crosshair, Talk, Attack, the set (hs: the page toggle has its
        // own check, `page_toggle_in_the_upper_right_corner`: its square meets slot 4's, 8's and the handle's at the
        // corners, the nearest centre takes the finger)
        let mut round = vec![l.attack, l.crosshair, l.talk, l.set];
        round.extend(l.slots);
        let centre = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        for (i, a) in round.iter().enumerate() {
            for b in &round[i + 1..] {
                let ((ax, ay), (bx, by)) = (centre(a), centre(b));
                let apart = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
                assert!(apart + 0.5 >= (a.w + b.w) / 2.0, "{a:?} meets {b:?}");
            }
        }
        // the left column and the map's panel keep off each other and off the bottom right
        let stick = l.stick_base();
        for r in l.rail.iter().chain([&l.chat]) {
            assert!(r.x + r.w <= stick.x, "{r:?} meets the stick");
        }
        assert!(l.chat.y + l.chat.h <= h);
        let map_bottom = l.map_panel.y + l.map_panel.h;
        for r in round.iter().chain([&l.page]) {
            assert!(r.y >= map_bottom, "{r:?} under the map's panel ({map_bottom})");
        }
        assert!(l.exp.x >= stick.x + stick.w && l.exp.x + l.exp.w <= l.talk.x);
        // ts: the page pill clear of the EXP strip, the chat's lines and the level-up buttons
        for r in [&l.exp, &l.chat_area, &l.levelup] {
            let meets = l.page.x < r.x + r.w && r.x < l.page.x + l.page.w && l.page.y < r.y + r.h && r.y < l.page.y + l.page.h;
            assert!(!meets, "the page pill {:?} meets {r:?}", l.page);
        }
        assert!(PAGE_DOT <= l.page.w && PAGE_DOT <= l.page.h);
        page_toggle_in_the_upper_right_corner(&l, w, target);
        // Talk clear above the EXP strip, the handle right of the rail's column and clear of the stick and chat
        assert!(l.talk.y + l.talk.h + 4.0 <= l.exp.y, "{:?} meets the EXP strip {:?}", l.talk, l.exp);
        assert!(l.handle.x >= l.rail[0].x + l.rail[0].w && l.handle.y + l.handle.h <= stick.y);
        assert!(l.chat_area.x >= l.handle.x + l.handle.w);
        assert!(l.card.x + l.card.w <= l.map_panel.x);
        // the map's handle and the collapsed map's column clear of the round controls and of each other's state
        let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        for r in &round {
            assert!(!meets(&l.map_handle, r), "the map's handle {:?} meets {r:?}", l.map_handle);
            assert!(!meets(&l.map_column, r), "the collapsed map {:?} meets {r:?}", l.map_column);
        }
        for (i, a) in l.camera_collapsed.iter().enumerate() {
            assert!(!meets(a, &l.map_medallion));
            for b in &l.camera_collapsed[i + 1..] {
                assert!(!meets(a, b));
            }
        }
        // the level-up buttons: under the plate, clear of the chat's lines, the map's panel and its handle, the
        // round controls; wide enough for their labels
        let lv = l.levelup;
        assert!(lv.w >= LEVELUP_W - 0.5, "{lv:?} narrower than {LEVELUP_W}");
        // d16: the set switch in the bottom-right corner: right of Attack's centre, below the crosshair, clear of
        // the EXP strip, Talk, the slots, the level-up pills and the map (shown or collapsed)
        let set = l.set;
        assert!(set.x + set.w <= w && set.y + set.h <= h);
        assert!(set.x > l.attack.x + l.attack.w / 2.0 && set.y >= l.crosshair.y + l.crosshair.h);
        for r in l.slots.iter().chain([&l.exp, &l.talk, &l.attack, &l.crosshair, &l.levelup, &l.map_panel, &l.map_handle, &l.map_column]) {
            assert!(!meets(&set, r), "the set switch {set:?} meets {r:?}");
        }
        assert!(SET_PILL.0 <= set.w && SET_PILL.1 <= set.h);
        assert!(lv.h >= 2.0 * target);
        for r in round.iter().chain([&l.map_panel, &l.map_handle, &l.chat_area, &l.map_column]) {
            assert!(!meets(&lv, r), "the level-up buttons {lv:?} meet {r:?}");
        }
    }

    /// hs (playtest: "on the right of the slots like in that blank upper corner of them so it's out of the way not on
    /// the left"): the page toggle right of slot 8, above slot 4, left of and below the map's handle; its face clear
    /// of every other control's face; the fingers on it its own for most of its tap target
    fn page_toggle_in_the_upper_right_corner(l: &Layout, w: f32, target: f32) {
        let centre = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let dist = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
        let p = centre(&l.page);
        let (s4, s8, handle, attack) = (centre(&l.slots[ARC.len() - 1]), centre(&l.slots[SLOTS - 1]), centre(&l.map_handle), centre(&l.attack));
        assert!(p.0 > s8.0 && p.0 > attack.0 && p.1 < s4.1 && p.1 >= s8.1 - 2.0, "the page toggle {p:?} not in the corner right of slot 8 {s8:?} above slot 4 {s4:?}");
        // fx1: the handle is on the map plate's corner, away from the cluster: only below it
        assert!(p.1 > handle.1, "the page toggle {p:?} not below the map's handle {handle:?}");
        assert!(p.0 + PAGE_DOT / 2.0 <= w, "the page toggle's face off the screen");
        // the faces (each control's drawn disc) apart, with room to spare
        let face = PAGE_DOT / 2.0;
        let mut faces: Vec<(Rect, f32)> = l.slots.iter().enumerate().map(|(i, r)| (*r, if i < ARC.len() { r.w } else { r.w * 0.92 } / 2.0)).collect();
        faces.extend([(l.map_handle, l.map_handle.w * 0.31), (l.attack, l.attack.w / 2.0), (l.crosshair, l.crosshair.w * 0.42), (l.talk, l.talk.w * 0.46)]);
        for (r, radius) in &faces {
            let apart = dist(p, centre(r));
            assert!(apart >= face + radius + 8.0, "the page toggle's face {p:?} within {apart} of {r:?}'s");
        }
        // no other control's square anywhere on its square but the slots' and the handle's (`page_owns` shares those)
        let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        let others = [l.attack, l.crosshair, l.talk, l.set, l.exp, l.chat_area, l.levelup, l.map_panel, l.map_column, l.map_medallion];
        for r in others.iter().chain(l.camera_collapsed.iter()).chain([&l.zoom_in, &l.zoom_out, &l.reset]) {
            assert!(!meets(&l.page, r), "the page toggle {:?} meets {r:?}", l.page);
        }
        // the nearest neighbour's centre three quarters of a target away (0.87 at the default text size; a larger
        // text lowers the handle), so a ring 0.37 targets round its centre is all its own (the map shown or folded),
        // and the neighbours' centres are theirs
        let near = l.slots.iter().map(centre).chain([handle]).map(|c| dist(p, c)).fold(f32::MAX, f32::min);
        assert!(near >= 0.75 * target, "the page toggle {p:?} only {near} from a neighbour");
        for k in 0..32 {
            let a = k as f32 * std::f32::consts::TAU / 32.0;
            let (x, y) = (p.0 + 0.37 * target * a.cos(), p.1 + 0.37 * target * a.sin());
            assert!(l.page_owns(x, y, false) && l.page_owns(x, y, true), "({x}, {y}) on the page toggle not its own");
        }
        for c in l.slots.iter().map(centre).chain([handle]) {
            assert!(!l.page_owns(c.0, c.1, false), "{c:?} taken from its control");
        }
        // the sim scripts' tap_target (just inside the bottom-right corner): the toggle's its own, every other
        // control's not the toggle's (ts-a taps slot 8, 7028, right after the toggle)
        let (x, y) = script_point(&l.page);
        assert!(l.page_owns(x, y, false) && l.page_owns(x, y, true), "the toggle's script point ({x}, {y}) not its own");
        let all: Vec<Rect> = l.zones(&faces_full(), 1, true, false).chain(l.zones(&faces_full(), 1, true, true)).collect();
        for r in all.iter().filter(|r| (r.x, r.y) != (l.page.x, l.page.y)) {
            let (x, y) = script_point(r);
            assert!(!l.page_owns(x, y, false), "{r:?}'s script point ({x}, {y}) the toggle's");
        }
    }

    #[test]
    fn the_page_toggle_keeps_its_corner_at_other_text_sizes() {
        for line in [15.0, 17.0, 20.0, 22.0] {
            for (w, h, t) in [(1134.0, 603.0, 66.0), (1109.0, 587.0, 58.7), (1100.0, 580.0, 58.7)] {
                let l = Layout::new(w, h, t, line);
                page_toggle_in_the_upper_right_corner(&l, w, t);
            }
        }
    }

    #[test]
    fn every_slot_of_a_set_has_a_button_in_landscape() {
        // ts (playtest: "I only have seven showing up"): the arc's four and the outer four on two pages reach all twelve
        let mut reached: Vec<usize> = (0..OUTER_PAGES).flat_map(|p| (0..SLOTS).map(move |b| set_index(b, p))).collect();
        reached.sort_unstable();
        reached.dedup();
        assert_eq!(reached, (0..nostalre_game::hotkey::PAD_SET_SLOTS).collect::<Vec<_>>());
        // the eighth (Fire Wall in ts-state.sql) on the first page, beside 5-7 as before
        assert_eq!(set_index(7, 0), 7);
        assert_eq!(set_index(4, 1), 8);
        assert_eq!(set_index(7, 1), 11);
        // the slot buttons' ids are their own (7027 is the map's medallion)
        let ids: Vec<u32> = (0..SLOTS).map(|i| super::super::touch::slot_id(i).0).collect();
        assert!(!ids.contains(&MAP_MEDALLION_ID.0) && !ids.contains(&PAGE_ID.0));
        assert_eq!(ids[7], 7028);
    }

    #[test]
    fn a_filled_outer_slot_shows_on_its_page() {
        let mut faces = faces_full();
        let face = super::super::SlotFace {
            icon: String::new(),
            count: None,
            content: nostalre_game::hotkey::HotkeySlotContent::Empty,
            amount: 0,
            combo: Default::default(),
            cooldown: None,
            refused: None,
        };
        faces[7] = Some(face);
        assert!(outer_shown(&faces, 7, 0));
        assert!(!outer_shown(&faces, 6, 0));
        // the second page shows its four, empty or not
        assert!((ARC.len()..SLOTS).all(|b| outer_shown(&faces, b, 1)));
    }

    /// mf (playtest: "just use the original heavy icons"): overweight, the row draws the server's Weight90 status with
    /// its own art among the buffs (no pill, no words), and five buffs with it all fit the row on the phone
    #[test]
    fn overweight_shows_the_weight_icon_in_the_row_and_no_pill() {
        use nostalre_game::character::{ActiveStatus, Character};
        use nostalre_ui::state::StateCache;
        let mut c = Character { name: "Hero".into(), ..Default::default() };
        c.inventory.max_weight = 10_000;
        c.inventory.overweight_percent = 70;
        c.inventory.weight = 9_200;
        // Weight90, Blessing, Increase AGI, Angelus, Endure, Aspersio
        for efst in [36, 10, 12, 9, 1, 17] {
            c.active_statuses.push(ActiveStatus { efst, val1: 1, start_ms: 0, end_ms: None, icon_loaded: true });
        }
        let data = nostalre_game::data_table::DataTable::default();
        let mut state = StateCache::new();
        let mut ui_ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
        let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
        let mut ctx = BuildCtx::test(&mut c, &data);
        // the touch status card's row on the 17 Pro Max: from the rail's handle to the card's right
        let l = Layout::new(1109.0, 587.0, 58.7, 17.0);
        let x0 = l.handle.x + l.handle.w + 8.0;
        let right = l.card.x + l.card.w - 12.0;
        buffs_row(&mut ui, &ctx, x0, 100.0, right - x0);
        let named: Vec<String> = ui
            .draw_calls
            .iter()
            .filter_map(|d| match &d.texture {
                TextureRef::Named(n) => Some(n.to_string()),
                _ => None,
            })
            .collect();
        assert!(named.iter().any(|n| n.contains("무게90이상")), "the Weight90 icon's art: {named:?}");
        assert_eq!(named.len(), 6, "all six statuses drawn as icons, no '+N': {named:?}");
        // a full row: Weight90 (last to start) is drawn first, not folded into "+N"
        for efst in [19, 20, 21, 66, 67] {
            ctx.character.active_statuses.push(ActiveStatus { efst, val1: 1, start_ms: 0, end_ms: None, icon_loaded: true });
        }
        ctx.character.active_statuses.retain(|s| s.efst != 36);
        ctx.character.active_statuses.push(ActiveStatus { efst: 36, val1: 1, start_ms: 0, end_ms: None, icon_loaded: true });
        let before = ui.draw_calls.len();
        buffs_row(&mut ui, &ctx, x0, 100.0, right - x0);
        let first = ui.draw_calls[before..].iter().find_map(|d| match &d.texture {
            TextureRef::Named(n) => Some(n.to_string()),
            _ => None,
        });
        assert!(first.as_ref().is_some_and(|n| n.contains("무게90이상")), "{first:?}");
    }

    #[test]
    fn the_layout_fits_the_simulator_and_the_phone() {
        // simulator iPhone 18 Pro at 200% (44 pt = 66 units), a 17 Pro Max at 225% (58.7)
        check(1134.0, 603.0, 66.0);
        check(1109.0, 587.0, 58.7);
        // the host's smallest screen
        check(1100.0, 580.0, 58.7);
    }
}
