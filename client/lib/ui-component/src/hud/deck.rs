//! pI: the DS-style portrait layout (iPhone held upright). The screen splits: the game on top, drawn with the
//! controller-style HUD (no touch buttons over the world: the map, the soft target's ring, the chat's lines), and a
//! fixed control deck below in the glass look: HP / SP and the target, the menu's buttons (Items, Equip, Skills,
//! Map, Chat, Quests, Menu), two rows of the hotbar (a hotbar set's twelve; a hold on an empty one opens the slot
//! picker), the move stick and A.
//!
//! The deck's stick and A are a touch controller (as pF's TV pad is): the client merges them into the controller
//! snapshot (`input/pad.rs`), so they walk and act as a controller's do (A: the soft target's attack, talk or pick
//! up; Enter in a dialog). Its slots and buttons act directly.
use super::mobile::{self, art, centred_in, disc, glass, image, inset, ATTACK_ART, SLOT_ART, TALK_ART};
use super::style;
use super::touch::{unit, Pointer, TouchControls, SLOT_HOLD_MS};
use crate::BuildCtx;
use nostalre_game::hotkey::PAD_SETS;
use nostalre_ui::draw::{self, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// The deck's hotbar slots: one set's twelve, two rows of six
pub const DECK_SLOTS: usize = 12;
const ROW: usize = 6;
/// The deck's buttons, left to right
pub const BUTTONS: [(DeckButton, &str); 7] = [
    (DeckButton::Items, "Items"),
    (DeckButton::Equip, "Gear"),
    (DeckButton::Skills, "Skills"),
    (DeckButton::Map, "Map"),
    (DeckButton::Chat, "Chat"),
    (DeckButton::Quests, "Quests"),
    (DeckButton::Menu, "Menu"),
];

pub const DECK_ID: WidgetId = WidgetId(7900);
pub const STICK_ID: WidgetId = WidgetId(7901);
pub const A_ID: WidgetId = WidgetId(7902);
pub const SET_ID: WidgetId = WidgetId(7904);
/// The buttons 7910..7916, the slots 7920..7931 (the sim scripts' tap_target)
pub const BUTTON_BASE_ID: u32 = 7910;
pub const SLOT_BASE_ID: u32 = 7920;

/// The game's part of the screen is at least this tall (units), the deck at least this
const GAME_MIN: f32 = 300.0;
const DECK_MIN: f32 = 430.0;
/// The deck's share of an upright screen
const DECK_SHARE: f32 = 0.5;
const PAD: f32 = 10.0;
const GAP: f32 = 8.0;
const VITALS_H: f32 = 58.0;
/// fx3 (rv3 F12): from the top of the deck's buttons to the deck's top (the vitals and target strip above them)
pub const ABOVE_BUTTONS: f32 = PAD + VITALS_H + GAP;
const SLOT_MAX: f32 = 74.0;
const STICK_MAX_R: f32 = 108.0;
const A_MAX: f32 = 124.0;

/// A deck button
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckButton {
    Items,
    Equip,
    Skills,
    Map,
    Chat,
    Quests,
    Menu,
}

/// The game's height on an upright screen `w` × `h` (units): the deck takes [`DECK_SHARE`], at least
/// [`DECK_MIN`], leaving the game at least [`GAME_MIN`]
pub fn game_height(_w: f32, h: f32) -> f32 {
    let deck = (h * DECK_SHARE).round().max(DECK_MIN).min((h - GAME_MIN).max(0.0));
    (h - deck).floor()
}

/// The portrait split applies to this screen: upright and tall enough for the game and the deck
pub fn fits(w: f32, h: f32) -> bool {
    h > w && h >= GAME_MIN + DECK_MIN
}

/// Where the deck's parts go
#[derive(Debug, Clone)]
pub struct DeckLayout {
    /// The game's part (top), the world and its HUD
    pub game: Rect,
    /// The deck (bottom)
    pub deck: Rect,
    /// HP / SP (left half) and the target (right half)
    pub vitals: Rect,
    pub target: Rect,
    pub buttons: [Rect; 7],
    pub slots: [Rect; DECK_SLOTS],
    /// The hotbar set's switch, right of the slots
    pub set: Rect,
    /// The stick: centre and reach
    pub stick: (f32, f32, f32),
    pub a: Rect,
    /// le: use best potion, HP over SP, between the stick and A (as the landscape HUD's two by the status card)
    pub potions: [Rect; 2],
}

impl DeckLayout {
    /// `touch`: the least tap target (`UiFrame::touch_min`)
    pub fn new(w: f32, h: f32, touch: f32) -> Self {
        let t = touch.max(44.0);
        let gh = game_height(w, h);
        let game = Rect::new(0.0, 0.0, w, gh);
        let deck = Rect::new(0.0, gh, w, h - gh);
        let (x0, inner) = (PAD, w - 2.0 * PAD);
        // HP / SP and the target in one glass strip, split in half
        let vitals_all = Rect::new(x0, deck.y + PAD, inner, VITALS_H);
        let half = ((inner - GAP) / 2.0).floor();
        let vitals = Rect::new(x0, vitals_all.y, half, VITALS_H);
        let target = Rect::new(x0 + half + GAP, vitals_all.y, inner - half - GAP, VITALS_H);
        // the buttons: seven across, the touch minimum tall
        let by = vitals_all.y + VITALS_H + GAP;
        let bw = ((inner - 6.0 * 6.0) / 7.0).floor();
        let buttons = std::array::from_fn(|i| Rect::new((x0 + i as f32 * (bw + 6.0)).floor(), by, bw, t));
        // the slots: two rows of six, the set's switch at their right
        let sy = by + t + GAP + 2.0;
        let set_w = t;
        let room = inner - set_w - GAP;
        let s = ((room - (ROW as f32 - 1.0) * GAP) / ROW as f32).floor().min(SLOT_MAX).max(t);
        let row_w = ROW as f32 * s + (ROW as f32 - 1.0) * GAP;
        let left = (x0 + (room - row_w) / 2.0).floor();
        let slots = std::array::from_fn(|i| {
            let (r, c) = ((i / ROW) as f32, (i % ROW) as f32);
            Rect::new(left + c * (s + GAP), sy + r * (s + GAP), s, s)
        });
        let set = Rect::new(x0 + inner - set_w, sy, set_w, 2.0 * s + GAP);
        // the controls, at the thumbs: the stick left, A right
        let top = sy + 2.0 * s + GAP + GAP + 4.0;
        let bottom = deck.y + deck.h - PAD;
        let area = (bottom - top).max(2.0 * t);
        // across: the stick's margin and width, A, their gaps; the stick takes what is left
        let a_size = (area * 0.72).min(A_MAX).min(inner * 0.3).max(t).floor();
        // le: the potions' column (a finger wide, two stacked) comes out of the stick's room
        let p = t.min(((area - GAP) / 2.0).floor()).max(44.0).floor();
        let room_r = (inner - 12.0 - a_size - 2.0 * GAP - 16.0 - p - GAP) / 2.0;
        let r = (area / 2.0 - 4.0).min(room_r).min(STICK_MAX_R).max(t * 0.8).floor();
        let stick = ((x0 + 12.0 + r).floor(), (top + area / 2.0).floor(), r);
        let a = Rect::new((x0 + inner - 16.0 - a_size).floor(), (top + area / 2.0 - a_size / 2.0 + area * 0.08).floor(), a_size, a_size);
        // centred between the stick's edge and A's
        let (from, to) = (stick.0 + r, a.x);
        let px = (from + (to - from - p) / 2.0).floor();
        let py = (top + (area - (2.0 * p + GAP)) / 2.0).floor();
        let potions = [Rect::new(px, py, p, p), Rect::new(px, py + p + GAP, p, p)];
        Self { game, deck, vitals, target, buttons, slots, set, stick, a, potions }
    }

    /// The game's share of the screen's height: the world's projection keeps to it
    pub fn region(&self) -> f32 {
        self.game.h / (self.game.h + self.deck.h)
    }

    fn stick_base(&self) -> Rect {
        let (cx, cy, r) = self.stick;
        Rect::new((cx - r).floor(), (cy - r).floor(), 2.0 * r, 2.0 * r)
    }

    /// Every control, for the tests
    pub fn controls(&self) -> Vec<Rect> {
        let mut out = vec![self.vitals, self.target, self.set, self.stick_base(), self.a, self.potions[0], self.potions[1]];
        out.extend(self.buttons);
        out.extend(self.slots);
        out
    }
}

/// What the deck asks this frame
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DeckInput {
    /// The stick, -1 to 1 each way, y down
    pub stick: (f32, f32),
    /// A held
    pub a: bool,
    /// The `i`th slot (of the set's twelve) tapped
    pub slot: Option<usize>,
    /// The `i`th slot, empty, held past [`SLOT_HOLD_MS`]: the slot picker
    pub slot_hold: Option<usize>,
    pub next_set: bool,
    pub button: Option<DeckButton>,
    /// le: a potion button tapped (HP or SP)
    pub potion: Option<nostalre_game::best_potion::Pool>,
    /// au: a potion button a finger is on (its long press turns auto-potion on or off)
    pub potion_held: Option<nostalre_game::best_potion::Pool>,
}

/// Draws the deck and reads the fingers on it. `faces`: the set's twelve slots; `set`: the hotbar set shown;
/// `a_verb`: what A does now ("Attack", "Talk", "Pick up"); `busy`: an NPC talks (the buttons and slots wait)
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    ui: &mut UiFrame,
    ctx: &BuildCtx,
    l: &DeckLayout,
    input: &super::HudInput,
    touch: &mut TouchControls,
    art_loaded: bool,
    a_verb: Option<&str>,
    busy: bool,
) -> DeckInput {
    let mut out = DeckInput::default();
    // the whole deck is the controls': no finger on it reaches the world
    touch.zones.clear();
    touch.zones.push(l.deck);
    let (ptrs, count) = touch.pointers(ui);
    let ptrs = &ptrs[..count];
    let now = ui.ctx.now_ms;
    // fy1 (rv4 U5): dead, the whole deck is ghosted as landscape's HUD is (Talk and the stick stayed lit)
    let dead = ctx.character.max_hp > 0 && ctx.character.hp == 0;
    let busy = busy || dead;
    let dim = if busy { mobile::BUSY_ALPHA } else { 1.0 };

    // the deck's ground: opaque (the world under it is the projection's spill), a gold rule along its top
    let d = l.deck;
    // fy3 (rv4 C3): the ground reaches the screen's edges (under the home indicator, past the rounded corners); the
    // controls stay in the safe area
    let full = ui.ctx.full_rect();
    let ground = Rect::new(full.x, d.y, full.w, full.y + full.h - d.y);
    style::push_white(ui, draw::rounded_rect_vgrad(ground.x, ground.y, ground.w, ground.h, 0.0, rgba(34, 50, 86, 1.0), rgba(14, 20, 38, 1.0)));
    style::fill(ui, Rect::new(d.x, d.y, d.w, 2.0), rgba(196, 152, 72, 1.0));
    style::fill(ui, Rect::new(d.x, d.y + 2.0, d.w, 1.0), rgba(240, 214, 150, 0.6));
    ui.interact(DECK_ID, d);

    // fx1 (rv1 L1): with no target the vitals take the whole row (an empty "No target" box was half of it)
    match input.target.as_ref() {
        Some(t) => {
            vitals(ui, ctx, l.vitals);
            target(ui, Some(t), l.target);
        }
        None => vitals(ui, ctx, crate::glass::union(l.vitals, l.target)),
    }

    // the buttons
    for (i, ((button, label), r)) in BUTTONS.iter().zip(l.buttons).enumerate() {
        let id = WidgetId(BUTTON_BASE_ID + i as u32);
        // tw: Chat: a tap is the chat (on its lift), a hold opens the wheel
        let p = if *button == DeckButton::Chat { touch.chat_press(ui, id, r, ptrs, busy, true) } else { touch.press(ui, id, r, ptrs) };
        let held = p.held && !busy;
        glass(ui, r, 12.0, if held { 0.7 } else { 1.0 } * dim.max(0.6));
        let ink = if busy { [0.3, 0.35, 0.45, 0.6] } else { mobile::INK };
        // fx1 (rv1 L4): the rail's icons over small labels, as landscape and the menu show them
        let icon = match button {
            DeckButton::Items => Some(2),
            DeckButton::Equip => Some(1),
            DeckButton::Skills => Some(3),
            DeckButton::Map => Some(12),
            DeckButton::Chat => Some(8),
            DeckButton::Quests => Some(4),
            DeckButton::Menu => Some(0),
        };
        let scale = if art_loaded && icon.is_some() && r.h >= 44.0 { 0.72 } else { 0.9 };
        let text = crate::glass::fit(ui, label, r.w - 6.0, scale);
        let tw = crate::glass::measure_bold(ui, &text, scale);
        if let Some(i) = icon.filter(|_| art_loaded && r.h >= 44.0) {
            let lh = crate::glass::line(ui, scale);
            let d = (r.h - lh - 6.0).min(r.w - 10.0).floor();
            let ic = Rect::new((r.x + (r.w - d) / 2.0).floor(), r.y + 3.0, d, d);
            image(ui, ic, TextureRef::Named(art(i).into()), [1.0, 1.0, 1.0, if busy { 0.5 } else { 1.0 }]);
            crate::glass::text_bold(ui, (r.x + (r.w - tw) / 2.0).floor(), crate::glass::baseline(ui, r.y + r.h - lh - 2.0, scale), &text, ink, scale);
        } else {
            crate::glass::text_bold(ui, (r.x + (r.w - tw) / 2.0).floor(), crate::glass::baseline_in(ui, r, scale), &text, ink, scale);
        }
        if p.tapped && !busy && out.button.is_none() {
            out.button = Some(*button);
        }
    }

    // the slots
    for (i, r) in l.slots.iter().enumerate() {
        let face = input.deck_faces[i].as_ref();
        let p = touch.press(ui, WidgetId(SLOT_BASE_ID + i as u32), *r, ptrs);
        // fx1 (rv1 B3): a skill with no target shakes its slot (with the toast "No target in reach")
        let dx = shake_offset(face.map(|f| f.content), input.shake);
        let moved = Rect::new(r.x + dx, r.y, r.w, r.h);
        let r = &moved;
        let p = if busy { super::touch::Press::default() } else { p };
        let combo = face.map(|f| f.combo).unwrap_or_default();
        super::combo::halo(ui, *r, r.w / 2.0, combo, dim);
        if face.is_some() {
            mobile::medallion_a(ui, *r, art_loaded.then(|| art(SLOT_ART)), p.held, "", dim);
        } else {
            mobile::empty_slot(ui, *r, p.held);
        }
        // fx1 (rv1 K1): with a controller each slot a button reaches wears its glyph (X Y B RT, then the D-pad's)
        if ui.ctx.pad_labels {
            let glyph = match i {
                0..=3 => Some(super::pad::SKILL_GLYPHS[i]),
                4..=7 => Some(super::pad::DPAD_GLYPHS[i - 4]),
                _ => None,
            };
            if let Some(gl) = glyph {
                let gs = (r.w * 0.34).floor().max(16.0);
                let style_ = input.pad.as_ref().map(|p| p.style).unwrap_or_default();
                crate::pad_glyph::draw(ui, style_, gl, r.x + gs / 2.0 - 2.0, r.y + gs / 2.0 - 2.0, gs, dim);
            }
        }
        if let Some(face) = face {
            let size = (r.w * 0.6).floor();
            let ia = dim * super::combo::icon_alpha(combo);
            image(ui, centred_in(*r, size), TextureRef::Named(face.icon.clone().into()), [1.0, 1.0, 1.0, ia]);
            face.element_corner(ui, centred_in(*r, size), dim);
            super::combo::timer(ui, *r, combo, dim);
            super::combo::delay(ui, inset(*r, 3.0), true, face.cooldown, face.refused, dim);
            if let Some(count) = &face.count {
                let cw = style::measure_bold(ui, count);
                style::text_outlined(ui, (r.x + (r.w - cw) / 2.0).floor(), r.y + r.h - 6.0, count, style::TEXT, mobile::OUTLINE);
            }
        }
        if p.tapped && out.slot.is_none() {
            out.slot = Some(i);
            if face.is_none() {
                let finger = ptrs.iter().find(|f| f.landed && r.contains(f.x, f.y)).map(|f| f.id);
                touch.slot_hold = finger.map(|id| (id, i, now));
            }
        }
    }
    // an empty slot held: the picker
    if let Some((id, i, since)) = touch.slot_hold
        && i < DECK_SLOTS
    {
        let r = l.slots[i];
        let still = !busy && input.deck_faces[i].is_none() && ptrs.iter().any(|f| f.id == id && r.contains(f.x, f.y));
        if !still {
            touch.slot_hold = None;
        } else if now.saturating_sub(since) >= SLOT_HOLD_MS {
            touch.slot_hold = None;
            out.slot_hold = Some(i);
        }
    }
    // the set's switch
    let p = touch.press(ui, SET_ID, l.set, ptrs);
    let p = if busy { super::touch::Press::default() } else { p };
    glass(ui, l.set, 12.0, if p.held { 0.7 } else { 1.0 } * dim.max(0.6));
    let label = format!("{}/{}", input.touch_slots.set + 1, PAD_SETS);
    let scale = 0.9;
    let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * dim];
    let tw = crate::glass::measure_bold(ui, &label, scale);
    crate::glass::text_bold(ui, (l.set.x + (l.set.w - tw) / 2.0).floor(), crate::glass::baseline_in(ui, l.set, scale), &label, fade(mobile::INK), scale);
    let sw = crate::glass::measure(ui, "Set", 0.75);
    crate::glass::text(ui, (l.set.x + (l.set.w - sw) / 2.0).floor(), crate::glass::baseline_in(ui, l.set, scale) - crate::glass::line(ui, scale), "Set", fade(mobile::INK_SOFT), 0.75);
    out.next_set = p.tapped;

    // le: use best potion (shown only while something carried heals that pool, as in landscape)
    let faces = super::potion::faces(ctx.character, input.auto_potion);
    for (face, (r, id)) in faces.iter().zip([(l.potions[0], super::potion::DECK_HP_ID), (l.potions[1], super::potion::DECK_SP_ID)]) {
        let Some(face) = face else { continue };
        let p = touch.press(ui, id, r, ptrs);
        super::potion::button(ui, r, face, p.held && !busy, dim);
        // fy1 (rv4 U4): low HP rings the HP potion red, pulsing, as landscape does
        let low = super::low_hp_pulse(ctx.character.hp, ctx.character.max_hp, ui.elapsed_secs);
        if face.pool == nostalre_game::best_potion::Pool::Hp && low > 0.0 && !busy {
            let ring = crate::glass::inset(r, -4.0);
            crate::glass::push(ui, crate::glass::rounded_ring(ring, ring.w / 2.0, 3.5, crate::glass::rgba(255, 60, 60, low)));
        }
        if p.held && !busy {
            out.potion_held = Some(face.pool);
        }
        if p.tapped && !busy && out.potion.is_none() {
            out.potion = Some(face.pool);
        }
    }

    // the stick (fy1 rv4 U5, U6: ghosted and still while an NPC talks or the character is down)
    let v = stick(ui, touch, l.stick, ptrs, dim);
    out.stick = if busy { (0.0, 0.0) } else { v };

    // A: what it does now under it
    let p = touch.press(ui, A_ID, l.a, ptrs);
    let p = if busy { super::touch::Press::default() } else { p };
    // fy1 (rv4 U1): an icon inside (the sword, the speech bubble), one label under it, always; a verb with no icon of
    // its own ("Pick up") inside a plain medallion and not repeated under it
    let verb = a_verb.unwrap_or("Attack");
    let (face, inside) = match verb {
        "Attack" => (ATTACK_ART, false),
        "Talk" => (TALK_ART, false),
        _ => (SLOT_ART, true),
    };
    mobile::medallion_a(ui, l.a, art_loaded.then(|| art(face)), p.held, if art_loaded { "" } else { verb }, dim);
    if inside && art_loaded {
        let scale = crate::glass::BODY;
        let vw = crate::glass::measure_bold(ui, verb, scale);
        let bl = crate::glass::baseline_in(ui, l.a, scale);
        crate::glass::text_bold(ui, (l.a.x + (l.a.w - vw) / 2.0).floor(), bl, verb, [1.0, 1.0, 1.0, dim], scale);
    }
    // fy1 (rv4 U2): the controller's A only with a controller (as landscape)
    if ui.ctx.pad_labels {
        mobile::label_in(ui, Rect::new(l.a.x, l.a.y + l.a.h * 0.62, l.a.w, l.a.h * 0.4), "A");
    }
    if !inside || !art_loaded {
        let scale = 0.85;
        let vw = crate::glass::measure_bold(ui, verb, scale);
        let bl = crate::glass::baseline(ui, l.a.y + l.a.h + 2.0, scale);
        if bl < d.y + d.h {
            crate::glass::text_bold(ui, (l.a.x + (l.a.w - vw) / 2.0).floor(), bl, verb, [1.0, 1.0, 1.0, 0.85 * dim], scale);
        }
    }
    out.a = p.held;
    out
}

/// The stick: a finger that lands on it holds it until lifted; where it points (y down)
fn stick(ui: &mut UiFrame, touch: &mut TouchControls, (cx, cy, r): (f32, f32, f32), ptrs: &[Pointer], dim: f32) -> (f32, f32) {
    let base = Rect::new((cx - r).floor(), (cy - r).floor(), 2.0 * r, 2.0 * r);
    ui.interact(STICK_ID, base);
    let held = touch
        .stick
        .and_then(|id| ptrs.iter().find(|p| p.id == id))
        .or_else(|| ptrs.iter().find(|p| p.landed && base.contains(p.x, p.y)));
    touch.stick = held.map(|p| p.id);
    let v = held.map_or((0.0, 0.0), |p| unit((p.x - cx) / r, (p.y - cy) / r));
    style::push_white(ui, disc(base, [1.0, 1.0, 1.0, 0.42 * dim]));
    style::push_white(ui, disc(inset(base, 2.0), [0.62, 0.74, 0.95, 0.22 * dim]));
    let arm = r - 16.0;
    for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        mobile::chevron(ui, cx + dx * arm, cy + dy * arm, dx, dy, 9.0, [1.0, 1.0, 1.0, 0.8 * dim]);
    }
    let knob_r = (r * 0.38).floor();
    let travel = r - knob_r;
    let k = Rect::new((cx + v.0 * travel - knob_r).floor(), (cy + v.1 * travel - knob_r).floor(), 2.0 * knob_r, 2.0 * knob_r);
    style::push_white(ui, disc(Rect::new(k.x, k.y + 2.0, k.w, k.h), [mobile::SHADOW[0], mobile::SHADOW[1], mobile::SHADOW[2], mobile::SHADOW[3] * dim]));
    style::push_white(ui, disc(k, [1.0, 1.0, 1.0, 0.9 * dim]));
    let (top, bottom) = if held.is_some() { (mobile::KNOB_BOTTOM, mobile::KNOB_TOP) } else { (mobile::KNOB_TOP, mobile::KNOB_BOTTOM) };
    let f = inset(k, 2.0);
    style::push_white(ui, draw::rounded_rect_vgrad(f.x, f.y, f.w, f.h, f.w / 2.0, [top[0], top[1], top[2], top[3] * dim], [bottom[0], bottom[1], bottom[2], bottom[3] * dim]));
    v
}

/// HP and SP: the name and level over two bars with their numbers
fn vitals(ui: &mut UiFrame, ctx: &BuildCtx, r: Rect) {
    let c = &*ctx.character;
    glass(ui, r, 14.0, 1.0);
    // fx1 (rv1 L2): larger type (it was the game's smallest), taller bars, the figures grouped
    let scale = 0.95;
    let num = 0.9;
    let lh = crate::glass::line(ui, scale);
    let (x, w) = (r.x + 10.0, r.w - 20.0);
    let level = format!("Lv {}", c.base_level);
    let lw = crate::glass::measure_bold(ui, &level, scale);
    let top = r.y + 4.0;
    // kg: a long name slides (marquee)
    crate::marquee::glass_text(ui, crate::marquee::DECK_NAME_ID, x, crate::glass::baseline(ui, top, scale), &c.name, w - lw - 8.0, mobile::INK, scale, true);
    crate::glass::text_bold(ui, x + w - lw, crate::glass::baseline(ui, top, scale), &level, mobile::INK_SOFT, scale);
    let bars_top = top + lh + 2.0;
    let bar_h = ((r.y + r.h - 5.0 - bars_top - 3.0) / 2.0).floor().max(6.0);
    let low = mobile::low_hp(c.hp, c.max_hp);
    let label_w = 0.42 * w;
    for (k, (cur, max, fill, ink)) in [
        // fy1 (rv4 U5): at zero the HP figures are red too (they stayed green dead)
        (c.hp, c.max_hp, if low { mobile::LOW_HP } else { style::HP }, if low || (c.hp == 0 && c.max_hp > 0) { mobile::LOW_HP_INK } else { mobile::HP_INK }),
        (c.sp, c.max_sp, style::SP, mobile::SP_INK),
    ]
    .into_iter()
    .enumerate()
    {
        let y = bars_top + k as f32 * (bar_h + 3.0);
        let bh = bar_h.min(10.0);
        let bar = Rect::new(x, y + (bar_h - bh).max(0.0) / 2.0, w - label_w, bh);
        mobile::glass_bar(ui, bar, style::ratio(cur, max), fill);
        let group = |n: u32| crate::helper::format::format_thousands(i64::from(n));
        let text = format!("{} {} / {}", if k == 0 { "HP" } else { "SP" }, group(cur), group(max));
        let t = crate::glass::fit(ui, &text, label_w - 6.0, num);
        crate::glass::text_right(ui, x + w, crate::glass::baseline(ui, y + (bar_h - crate::glass::line(ui, num)) / 2.0, num), &t, ink, num);
    }
}

/// The target: its name, level and HP, or a quiet "No target"
fn target(ui: &mut UiFrame, t: Option<&super::TargetInfo>, r: Rect) {
    glass(ui, r, 14.0, 1.0);
    let scale = 0.95;
    let (x, w) = (r.x + 10.0, r.w - 20.0);
    let top = r.y + 4.0;
    let Some(t) = t else {
        crate::glass::text(ui, x, crate::glass::baseline_in(ui, r, scale), "No target", mobile::INK_SOFT, scale);
        return;
    };
    let level = t.level.map(|l| format!("Lv {l}")).unwrap_or_default();
    // fx1 (rv1 D1): a boss is marked, its plate trimmed in gold
    let level = if t.boss { format!("BOSS {level}") } else { level };
    if t.boss {
        crate::glass::push(ui, crate::glass::rounded_ring(r, 14.0, 2.0, rgba(232, 184, 80, 1.0)));
    }
    let lw = crate::glass::measure_bold(ui, &level, scale);
    let ink = if t.boss { rgba(176, 40, 40, 1.0) } else { mobile::INK };
    // kg: a long name (an NPC's) slides (marquee)
    crate::marquee::glass_text(ui, crate::marquee::DECK_TARGET_ID, x, crate::glass::baseline(ui, top, scale), &t.unit.name, w - lw - 8.0, ink, scale, true);
    crate::glass::text_bold(ui, x + w - lw, crate::glass::baseline(ui, top, scale), &level, mobile::INK_SOFT, scale);
    let lh = crate::glass::line(ui, scale);
    let y = top + lh + 6.0;
    // fy1 (rv4 U3): a monster's bar from the start (full until the server says otherwise), as landscape's plate;
    // an NPC (no level, no HP) has none
    let hp = t.unit.hp.or(t.hp_numbers.map(|(c, m)| if m > 0 { c as f32 / m as f32 } else { 1.0 })).or(t.level.map(|_| 1.0));
    if let Some(hp) = hp {
        mobile::glass_bar(ui, Rect::new(x, y, w, 7.0), hp.clamp(0.0, 1.0), style::ENEMY_HP);
        // fx1 (rv1 L1): the figures grouped and larger, the kind (element, race, size) beside them
        let group = |n: u32| crate::helper::format::format_thousands(i64::from(n));
        let text = match (t.hp_numbers, t.unit.hp) {
            (Some((cur, max)), _) => format!("{} / {}", group(cur), group(max)),
            (None, Some(hp)) => format!("{:.0}%", hp * 100.0),
            (None, None) => String::new(),
        };
        let num = 0.88;
        crate::glass::text(ui, x, crate::glass::baseline(ui, y + 9.0, num), &text, mobile::INK_SOFT, num);
        if let Some(m) = &t.matchup {
            let tw = crate::glass::measure(ui, &text, num) + 10.0;
            let kind = crate::glass::fit(ui, &m.kind, (w - tw).max(0.0), 0.8);
            crate::glass::text_right(ui, x + w, crate::glass::baseline(ui, y + 9.0, 0.8), &kind, mobile::INK_SOFT, 0.8);
        }
    } else if let Some(cast) = &t.cast {
        crate::glass::text(ui, x, crate::glass::baseline(ui, y, 0.72), &format!("Casting {}", cast.name), mobile::INK_SOFT, 0.72);
    }
}

/// fx1 (rv1 B3): how far a slot is shaken sideways now: its skill refused for want of a target less than 0.45 s ago
pub(super) fn shake_offset(
    content: Option<nostalre_game::hotkey::HotkeySlotContent>,
    shake: Option<(nostalre_game::hotkey::HotkeySlotContent, std::time::Instant)>,
) -> f32 {
    use nostalre_game::hotkey::HotkeySlotContent as C;
    let (Some(C::Skill { skill: a, .. }), Some((C::Skill { skill: b, .. }, at))) = (content, shake) else {
        return 0.0;
    };
    let t = at.elapsed().as_secs_f32();
    if a != b || t >= 0.45 {
        return 0.0;
    }
    (t * 45.0).sin() * 5.0 * (1.0 - t / 0.45)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (units wide, tall, the least tap target): the simulator's iPhone 18 Pro at 200% less the insets, a playtester's
    /// iPhone Duo at 225%, a small phone at 200%, a tall one at 250%
    const SCREENS: [(f32, f32, f32); 4] = [(603.0, 1167.0, 66.0), (587.0, 1147.0, 59.0), (375.0, 760.0, 44.0), (520.0, 1100.0, 53.0)];

    #[test]
    fn the_split_fills_the_screen_and_keeps_both_parts() {
        for (w, h, t) in SCREENS {
            let l = DeckLayout::new(w, h, t);
            assert_eq!(l.game.h + l.deck.h, h, "{w}x{h}");
            assert_eq!(l.deck.y, l.game.h);
            assert!(l.game.h >= GAME_MIN.min(h - DECK_MIN), "{w}x{h}: game {}", l.game.h);
            assert!(l.deck.h >= DECK_MIN, "{w}x{h}: deck {}", l.deck.h);
            // the game's view no narrower than square-ish on a phone: its aspect is what the camera uses
            let aspect = l.game.w / l.game.h;
            assert!((0.6..=1.4).contains(&aspect), "{w}x{h}: aspect {aspect}");
            assert!((l.region() - l.game.h / h).abs() < 1e-6);
        }
    }

    #[test]
    fn every_control_is_on_the_deck_and_none_overlap() {
        for (w, h, t) in SCREENS {
            let l = DeckLayout::new(w, h, t);
            let controls = l.controls();
            for r in &controls {
                assert!(r.x >= 0.0 && r.x + r.w <= w, "{w}x{h}: {r:?} off the sides");
                assert!(r.y >= l.deck.y && r.y + r.h <= h, "{w}x{h}: {r:?} off the deck {:?}", l.deck);
            }
            for (i, a) in controls.iter().enumerate() {
                for b in &controls[i + 1..] {
                    let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                    assert!(apart, "{w}x{h}: {a:?} meets {b:?}");
                }
            }
        }
    }

    #[test]
    fn controls_are_at_least_a_finger_wide() {
        for (w, h, t) in SCREENS {
            let l = DeckLayout::new(w, h, t);
            let min = t.max(44.0);
            for r in l.slots.iter().chain([&l.a, &l.set]).chain(&l.potions) {
                assert!(r.w >= min - 0.5 && r.h >= min - 0.5, "{w}x{h}: {r:?} under {min}");
            }
            for r in &l.buttons {
                assert!(r.h >= min - 0.5 && r.w >= 44.0, "{w}x{h}: button {r:?}");
            }
            assert!(l.stick.2 >= min * 0.8, "{w}x{h}: stick reach {}", l.stick.2);
        }
    }

    #[test]
    fn two_rows_of_six_in_order() {
        let l = DeckLayout::new(603.0, 1167.0, 66.0);
        for i in 0..ROW {
            assert_eq!(l.slots[i].y, l.slots[0].y);
            assert_eq!(l.slots[ROW + i].y, l.slots[ROW].y);
            assert!(l.slots[ROW].y > l.slots[0].y);
            if i > 0 {
                assert!(l.slots[i].x > l.slots[i - 1].x);
            }
        }
    }

    #[test]
    fn only_an_upright_tall_screen_splits() {
        assert!(fits(603.0, 1167.0));
        assert!(!fits(1167.0, 603.0));
        assert!(!fits(400.0, 600.0));
    }
}
