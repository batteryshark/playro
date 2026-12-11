//! d20: the controller HUD's "Bottom vitals" layout (design/concepts-d20/concept-bottom-bar-openai.png, the playtest's
//! Diablo 3 bar): one straight bar along the bottom centre: the HP globe, the D-pad's four quick slots, the level
//! badge, X Y B RT of the set held, A's action, the SP globe; under the slots the EXP, weight and zeny. Each slot
//! carries its button's glyph in its corner. The status card is folded away (hud/mod.rs).
use super::mobile::{self, art, centred_in, image, inset, OUTLINE};
use super::pad::{PadHud, PadTargetKind, DPAD_GLYPHS, SKILL_GLYPHS};
use super::style;
use super::touch::SlotFace;
use crate::BuildCtx;
use crate::glass as g;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::draw::{TextOutline, TextureRef};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

const SLOT: f32 = 52.0;
const GAP: f32 = 6.0;
const GLOBE: f32 = 86.0;
const LEVEL: f32 = 46.0;
const EXP_H: f32 = 22.0;
/// How long the skills take to pop in after a set change, seconds (as the diamond's)
const SET_POP: f32 = 0.16;
const GOLD_RIM: [f32; 4] = [0.94, 0.82, 0.52, 0.9];

/// d39: the globes' art (design/hud-globes/c-final, pre-scaled to 320 px wide: ~3.5 px a unit), the bundle's hud/
pub const GLOBE_FILES: [&str; 5] = ["globe-glass-back", "globe-liquid-red", "globe-liquid-blue", "globe-front-hp", "globe-front-sp"];
pub const GLOBE_PATHS: [&str; 5] = [
    "data/texture/nostalre/hud/globe-glass-back.png",
    "data/texture/nostalre/hud/globe-liquid-red.png",
    "data/texture/nostalre/hud/globe-liquid-blue.png",
    "data/texture/nostalre/hud/globe-front-hp.png",
    "data/texture/nostalre/hud/globe-front-sp.png",
];
/// d39: every globe layer loaded (set by the client); otherwise the globes are drawn from shapes as before
pub static GLOBE_ART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// d39: the art's canvas in UI units (1088 x 1349 px at 12 px a unit), the globe's centre in it and the glass radius
/// (design/hud-globes/c-final/layers/geometry.txt)
const ART_W: f32 = 1088.0 / 12.0;
const ART_H: f32 = 1349.0 / 12.0;
const ART_CX: f32 = 544.0 / 12.0;
const ART_CY: f32 = 707.5 / 12.0;
const ART_GLASS_R: f32 = 454.5 / 12.0;
const DIM_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.4];

/// Where the bar's parts go on this screen
pub(super) struct BarLayout {
    pub(super) hp: Rect,
    pub(super) sp: Rect,
    /// D-pad Up, Right, Down, Left
    pub(super) dpad: [Rect; 4],
    pub(super) level: Rect,
    /// X, Y, B, RT
    pub(super) skills: [Rect; 4],
    pub(super) a: Rect,
    /// The bar's glass behind the slots
    pub(super) panel: Rect,
    /// The EXP line under the slots
    pub(super) exp: Rect,
}

impl BarLayout {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let slot_y = (h - EXP_H - 10.0 - SLOT).floor();
        let slots_w = 9.0 * SLOT + 8.0 * GAP + LEVEL + 4.0 * GAP;
        let total = slots_w + 2.0 * (GLOBE + GAP);
        let x0 = ((w - total) / 2.0).floor();
        // d39: 5 units higher than before: the art's scroll hangs 10 units below the globe and stays on screen
        let globe_y = h - GLOBE - 11.0;
        let hp = Rect::new(x0, globe_y, GLOBE, GLOBE);
        let mut x = x0 + GLOBE + GAP;
        let mut take = |wd: f32| {
            let r = Rect::new(x.floor(), slot_y, wd, SLOT);
            x += wd + GAP;
            r
        };
        let dpad = [take(SLOT), take(SLOT), take(SLOT), take(SLOT)];
        x += GAP;
        let level = Rect::new(x.floor(), slot_y + ((SLOT - LEVEL) / 2.0).floor(), LEVEL, LEVEL);
        x += LEVEL + 2.0 * GAP;
        let mut take = |wd: f32| {
            let r = Rect::new(x.floor(), slot_y, wd, SLOT);
            x += wd + GAP;
            r
        };
        let skills = [take(SLOT), take(SLOT), take(SLOT), take(SLOT)];
        let a = take(SLOT);
        let sp = Rect::new((a.x + a.w + 2.0).floor(), globe_y, GLOBE, GLOBE);
        let panel_x = hp.x + GLOBE / 2.0;
        let panel = Rect::new(panel_x, slot_y - 8.0, sp.x + GLOBE / 2.0 - panel_x, SLOT + 12.0 + EXP_H);
        let exp = Rect::new(dpad[0].x, slot_y + SLOT + 4.0, a.x + a.w - dpad[0].x, EXP_H);
        Self { hp, sp, dpad, level, skills, a, panel, exp }
    }

    /// Everything the bar covers (the plate keeps off it)
    pub(super) fn reach(&self) -> Rect {
        let top = self.hp.y.min(self.panel.y - 16.0);
        Rect::new(self.hp.x, top, self.sp.x + self.sp.w - self.hp.x, self.hp.y + self.hp.h - top)
    }
}

/// Draws the bar
pub(super) fn build(ui: &mut UiFrame, ctx: &BuildCtx, pad: &PadHud, art_loaded: bool) {
    let b = BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
    let c = &*ctx.character;
    let p = b.panel;
    g::push(ui, g::rounded(Rect::new(p.x, p.y + 2.0, p.w, p.h), 14.0, [0.0, 0.0, 0.0, 0.2]));
    g::push(ui, g::rounded(p, 14.0, [g::GOLD[0], g::GOLD[1], g::GOLD[2], 0.75]));
    g::push(ui, g::rounded(inset(p, 1.5), 12.5, [0.03, 0.06, 0.13, 0.5]));

    // cl: the D-pad follows the set (LT + D-pad is set 2's, LT + LB + D-pad set 3's): both halves pop as it changes
    let set = (pad.set as usize).min(2);
    let k = (pad.set_age / SET_POP).clamp(0.0, 1.0);
    let alpha = 0.35 + 0.65 * (1.0 - (1.0 - k) * (1.0 - k));
    for (i, r) in b.dpad.iter().enumerate() {
        let held = pad.pressed & (1 << (4 + i)) != 0;
        slot(ui, *r, pad.dpad[set][i].as_ref(), held, alpha);
        set_tint(ui, *r, set, alpha);
        corner_glyph(ui, pad.style, DPAD_GLYPHS[i], *r);
    }
    for (i, r) in b.skills.iter().enumerate() {
        let held = pad.pressed & (1 << i) != 0;
        slot(ui, *r, pad.faces[set][i].as_ref(), held, alpha);
        set_tint(ui, *r, set, alpha);
        corner_glyph(ui, pad.style, SKILL_GLYPHS[i], *r);
    }
    set_marker(ui, pad.style, &b, set);
    // cl: LT held: set 3's eight, small and faint over the bar (LB adds them)
    if pad.lt_held && set == 1 {
        preview(ui, pad, &b, 2);
    }
    a_slot(ui, pad, b.a, art_loaded);
    level_badge(ui, b.level, c.base_level);
    vitals(ui, &b, c, Some(pad.style));
    exp_line(ui, ctx, b.exp);
}

/// kbm (playtest: "Bottom bar, key labels"): the key bar's slots as targets (7070 + slot), its set pill
pub const KEY_SLOT_BASE: u32 = 7070;
pub const KEY_SET_ID: nostalre_ui::frame::WidgetId = nostalre_ui::frame::WidgetId(7080);

/// kbm: the key bar's slots: F1 to F9 over the set's first nine
pub const KEY_SLOTS: usize = 9;

/// kbm: mouse & keyboard's hotbar: the controller's bar along the bottom (the same place, the same sets of twelve),
/// each slot labelled with its key (F1 to F9) and clicked by the mouse; F12 or a click on its pill turns the set
#[derive(Debug, Default)]
pub struct KeyBar {
    /// The set shown and fired (0 to 2)
    pub set: u8,
    /// The set's first nine slots, refreshed by the client each frame
    pub faces: [Option<SlotFace>; KEY_SLOTS],
    /// A slot clicked this frame (the hotbar's slot, 0 to 35), taken by the client
    pub tapped: Option<usize>,
}

impl KeyBar {
    /// The hotbar slot (0 to 35) of the set's `i`th key (0: F1)
    pub fn slot(set: u8, i: usize) -> usize {
        nostalre_game::hotkey::PAD_SET_SLOTS * (set as usize % nostalre_game::hotkey::PAD_SETS as usize) + i
    }

    /// The set after this one (F12, a click on the pill)
    pub fn next_set(&mut self) {
        self.set = (self.set + 1) % nostalre_game::hotkey::PAD_SETS;
    }
}

/// kbm: each key slot's label: the keyboard's own name for F1 to F9 (as the desktop bar's tooltips)
pub fn key_labels(labels: &nostalre_ui::key_layout::KeyLabels) -> [String; KEY_SLOTS] {
    std::array::from_fn(|i| crate::game::hotkey_bar::slot_key(i).map(|code| labels.display(code)).unwrap_or_default())
}

/// kbm: where the key bar's parts go: the controller bar's slots (its four left, its four right and A's place), no
/// globes (the status card stays), its level badge and EXP line
pub(super) struct KeyBarLayout {
    pub(super) slots: [Rect; KEY_SLOTS],
    pub(super) level: Rect,
    pub(super) panel: Rect,
    pub(super) exp: Rect,
    pub(super) pill: Rect,
}

impl KeyBarLayout {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let b = BarLayout::new(w, h);
        let slots = [b.dpad[0], b.dpad[1], b.dpad[2], b.dpad[3], b.skills[0], b.skills[1], b.skills[2], b.skills[3], b.a];
        let (l, r) = (b.dpad[0].x - 12.0, b.a.x + b.a.w + 12.0);
        let panel = Rect::new(l, b.panel.y, r - l, b.panel.h);
        let pill_w = 104.0;
        let pill = Rect::new((b.level.x + b.level.w / 2.0 - pill_w / 2.0).floor(), (panel.y - 20.0 + 4.0).floor(), pill_w, 20.0);
        Self { slots, level: b.level, panel, exp: b.exp, pill }
    }

    /// Everything the bar covers (the plate, the toasts and the damage numbers keep off it)
    pub(super) fn reach(&self) -> Rect {
        let top = self.pill.y.min(self.panel.y);
        Rect::new(self.panel.x, top, self.panel.w, self.panel.y + self.panel.h - top)
    }
}

/// kbm: draws the key bar: its slots with their keys, the set's pill, the level, the EXP line; a click on a slot is
/// `bar.tapped`, on the pill the next set
pub(super) fn build_keys(ui: &mut UiFrame, ctx: &BuildCtx, bar: &mut KeyBar) {
    let k = KeyBarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
    let p = k.panel;
    g::push(ui, g::rounded(Rect::new(p.x, p.y + 2.0, p.w, p.h), 14.0, [0.0, 0.0, 0.0, 0.2]));
    g::push(ui, g::rounded(p, 14.0, [g::GOLD[0], g::GOLD[1], g::GOLD[2], 0.75]));
    g::push(ui, g::rounded(inset(p, 1.5), 12.5, [0.03, 0.06, 0.13, 0.5]));
    let set = (bar.set as usize).min(2);
    let labels = key_labels(&ui.ctx.key_labels);
    for (i, r) in k.slots.iter().enumerate() {
        let resp = ui.interact(nostalre_ui::frame::WidgetId(KEY_SLOT_BASE + i as u32), *r);
        let held = resp.hovered() && ui.ctx.mouse_down;
        slot(ui, *r, bar.faces[i].as_ref(), held, 1.0);
        set_tint(ui, *r, set, 1.0);
        if resp.hovered() {
            g::push(ui, g::rounded_ring(*r, 9.0, 1.5, [1.0, 1.0, 1.0, 0.55]));
        }
        key_corner(ui, &labels[i], *r);
        if resp.clicked() {
            bar.tapped = Some(KeyBar::slot(bar.set, i));
            ui.ctx.mouse_clicked = false;
        }
    }
    // the set's pill: "Set 2  F12", its colour, a click turns it
    let pill = ui.interact(KEY_SET_ID, k.pill);
    let c = SET_COLOURS[set];
    let r = k.pill;
    g::push(ui, g::rounded(r, r.h / 2.0, [c[0], c[1], c[2], if pill.hovered() { 1.0 } else if set == 0 { 0.55 } else { 0.95 }]));
    g::push(ui, g::rounded(inset(r, 1.5), r.h / 2.0 - 1.5, [0.02, 0.04, 0.1, 0.88]));
    let scale = 0.78;
    let label = format!("Set {}", set + 1);
    let key = ui.ctx.key_labels.display(nostalre_ui::context::PhysicalKeyCode::F12);
    let (lw, kw) = (g::measure_bold(ui, &label, scale), g::measure(ui, &key, 0.7));
    let x = (r.x + (r.w - lw - 6.0 - kw) / 2.0).floor();
    g::text_bold(ui, x, g::baseline_in(ui, r, scale), &label, [c[0], c[1], c[2], 1.0], scale);
    g::text(ui, x + lw + 6.0, g::baseline_in(ui, r, 0.7), &key, [1.0, 1.0, 1.0, 0.7], 0.7);
    if pill.clicked() {
        bar.next_set();
        ui.ctx.mouse_clicked = false;
    }
    level_badge(ui, k.level, ctx.character.base_level);
    exp_line(ui, ctx, k.exp);
}

/// kbm: a key's name in a slot's top right corner, small, on a dark tab
fn key_corner(ui: &mut UiFrame, key: &str, r: Rect) {
    if key.is_empty() {
        return;
    }
    let scale = 0.62;
    let w = (g::measure_bold(ui, key, scale) + 8.0).ceil();
    let tab = Rect::new(r.x + r.w - w + 3.0, r.y - 5.0, w, 16.0);
    g::push(ui, g::rounded(tab, 5.0, [0.02, 0.04, 0.1, 0.9]));
    g::push(ui, g::rounded_ring(tab, 5.0, 1.0, [GOLD_RIM[0], GOLD_RIM[1], GOLD_RIM[2], 0.7]));
    g::text_bold(ui, tab.x + 4.0, g::baseline_in(ui, tab, scale), key, g::WHITE, scale);
}

/// While an NPC talks: the globes and the EXP only (its dialog docks between them)
pub(super) fn build_busy(ui: &mut UiFrame, ctx: &BuildCtx) {
    let b = BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
    let c = &*ctx.character;
    vitals(ui, &b, c, None);
}

/// A slot: dark glass, a gold rim when it holds something, the icon and its count
fn slot(ui: &mut UiFrame, r: Rect, face: Option<&SlotFace>, held: bool, alpha: f32) {
    let rad = 9.0;
    let a = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    // d43: a combo skill's window (a Taekwon kick, a Monk combo): the halo behind, faint while shut
    let combo = face.map(|f| f.combo).unwrap_or_default();
    super::combo::halo(ui, r, rad, combo, alpha);
    g::push(ui, g::rounded(r, rad, a(if face.is_some() { GOLD_RIM } else { DIM_RIM })));
    let fill = if held { [0.30, 0.45, 0.75, 0.72] } else { [0.02, 0.04, 0.1, 0.62] };
    g::push(ui, g::rounded(inset(r, 1.5), rad - 1.5, a(fill)));
    if face.is_none() {
        // pB: a faint "+": a slot to fill (Menu, Skills or Items, X: to bar)
        let size = (r.w * 0.3).floor().max(8.0);
        let (cx, cy) = ((r.x + r.w / 2.0).floor(), (r.y + r.h / 2.0).floor());
        let ink = a([1.0, 1.0, 1.0, if held { 0.7 } else { 0.38 }]);
        g::push(ui, g::rounded(Rect::new(cx - size / 2.0, cy - 1.0, size, 2.0), 1.0, ink));
        g::push(ui, g::rounded(Rect::new(cx - 1.0, cy - size / 2.0, 2.0, size), 1.0, ink));
    }
    if let Some(face) = face {
        let icon = (r.w * 0.66).floor();
        let ia = alpha * super::combo::icon_alpha(combo);
        image(ui, centred_in(r, icon), TextureRef::Named(face.icon.clone().into()), [1.0, 1.0, 1.0, ia]);
        face.element_corner(ui, centred_in(r, icon), alpha);
        super::combo::timer(ui, r, combo, alpha);
        super::combo::delay(ui, inset(r, 1.5), false, face.cooldown, face.refused, alpha);
        if let Some(count) = &face.count {
            style::text_outlined(ui, (r.x + 4.0).floor(), r.y + r.h - 4.0, count, [1.0, 1.0, 1.0, alpha], OUTLINE);
        }
    }
}

/// A button's glyph in a slot's top right corner
fn corner_glyph(ui: &mut UiFrame, style_: PadStyle, gl: PadGlyph, r: Rect) {
    let size = 20.0;
    let w = pad_glyph::width(gl, size);
    pad_glyph::draw(ui, style_, gl, r.x + r.w - w / 2.0 + 4.0, r.y + 5.0, size, 1.0);
}

/// cl: each set's colour: set 1 the bar's gold, set 2 teal, set 3 violet
pub(super) const SET_COLOURS: [[f32; 4]; 3] = [[0.94, 0.82, 0.52, 1.0], [0.36, 0.86, 0.84, 1.0], [0.76, 0.56, 1.0, 1.0]];

/// cl: sets 2 and 3 draw a coloured line along each slot's foot, so the set held reads at a glance
fn set_tint(ui: &mut UiFrame, r: Rect, set: usize, alpha: f32) {
    if set == 0 {
        return;
    }
    let c = SET_COLOURS[set];
    g::push(ui, g::rounded(Rect::new(r.x + 6.0, r.y + r.h - 4.0, r.w - 12.0, 3.0), 1.5, [c[0], c[1], c[2], 0.95 * alpha]));
}

/// cl: the set held, clearly: a pill over the bar's middle (over the level badge): "Set 2" in the set's colour with
/// the modifier's glyphs, and three pips
fn set_marker(ui: &mut UiFrame, style_: PadStyle, b: &BarLayout, set: usize) {
    let c = SET_COLOURS[set];
    let label = format!("Set {}", set + 1);
    let scale = 0.78;
    let gs = 16.0;
    let mods: &[PadGlyph] = match set {
        1 => &[PadGlyph::LT],
        2 => &[PadGlyph::LT, PadGlyph::LB],
        _ => &[],
    };
    let gw: f32 = mods.iter().map(|&gl| pad_glyph::width(gl, gs) + 3.0).sum();
    let d = 6.0;
    let pips = 3.0 * d + 2.0 * 3.0;
    let w = (8.0 + gw + g::measure_bold(ui, &label, scale) + 6.0 + pips + 8.0).ceil();
    let h = 20.0;
    let cx = b.level.x + b.level.w / 2.0;
    let r = Rect::new((cx - w / 2.0).floor(), (b.panel.y - h + 4.0).floor(), w, h);
    g::push(ui, g::rounded(r, h / 2.0, [c[0], c[1], c[2], if set == 0 { 0.55 } else { 0.95 }]));
    g::push(ui, g::rounded(inset(r, 1.5), h / 2.0 - 1.5, [0.02, 0.04, 0.1, 0.88]));
    let mut x = r.x + 8.0;
    for &gl in mods {
        let gw1 = pad_glyph::width(gl, gs);
        pad_glyph::draw(ui, style_, gl, x + gw1 / 2.0, r.y + h / 2.0, gs, 1.0);
        x += gw1 + 3.0;
    }
    g::text_bold(ui, x, g::baseline_in(ui, r, scale), &label, [c[0], c[1], c[2], 1.0], scale);
    x += g::measure_bold(ui, &label, scale) + 6.0;
    for i in 0..3 {
        let p = Rect::new(x + i as f32 * (d + 3.0), r.y + (h - d) / 2.0, d, d);
        let col = if i == set { SET_COLOURS[i] } else { [1.0, 1.0, 1.0, 0.35] };
        style::push_white(ui, mobile::disc(p, col));
    }
}

/// cl: a set's eight as small faint icons in a row over the bar, with the button that brings it (LB with LT held)
fn preview(ui: &mut UiFrame, pad: &PadHud, b: &BarLayout, set: usize) {
    let s = 26.0;
    let gap = 4.0;
    let c = SET_COLOURS[set];
    let faces: Vec<Option<&SlotFace>> = pad.dpad[set].iter().chain(pad.faces[set].iter()).map(|f| f.as_ref()).collect();
    let gs = 16.0;
    let lead = pad_glyph::width(PadGlyph::LB, gs) + 6.0;
    let w = lead + 8.0 * s + 7.0 * gap + 12.0;
    let cx = b.level.x + b.level.w / 2.0;
    // over the hint line's place (it shows a few seconds after the controller takes over)
    let r = Rect::new((cx - w / 2.0).floor(), (b.reach().y - 34.0 - 8.0 - s - 6.0).floor(), w.ceil(), s + 6.0);
    g::push(ui, g::rounded(r, 8.0, [0.02, 0.04, 0.1, 0.5]));
    pad_glyph::draw(ui, pad.style, PadGlyph::LB, r.x + 6.0 + lead / 2.0 - 3.0, r.y + r.h / 2.0, gs, 0.9);
    let mut x = r.x + 6.0 + lead;
    for f in faces {
        let cell = Rect::new(x, r.y + 3.0, s, s);
        g::push(ui, g::rounded(cell, 5.0, [c[0], c[1], c[2], 0.35]));
        g::push(ui, g::rounded(inset(cell, 1.0), 4.0, [0.02, 0.04, 0.1, 0.7]));
        if let Some(f) = f {
            image(ui, centred_in(cell, s - 6.0), TextureRef::Named(f.icon.clone().into()), [1.0, 1.0, 1.0, 0.7]);
        }
        x += s + gap;
    }
}

/// A: what it does now (the HUD's art for Attack and Talk, else a word)
fn a_slot(ui: &mut UiFrame, pad: &PadHud, r: Rect, art_loaded: bool) {
    let held = pad.pressed & (1 << 8) != 0;
    let (verb, art_i) = match (pad.cursor, pad.target.as_ref().map(|t| t.kind)) {
        (true, _) => ("Click", None),
        (_, Some(PadTargetKind::Monster)) => ("Attack", Some(6)),
        (_, Some(PadTargetKind::Npc)) => ("Talk", Some(7)),
        (_, Some(PadTargetKind::Item)) => ("Pick up", None),
        (_, Some(PadTargetKind::Player)) => ("Menu", None),
        (_, None) => ("", None),
    };
    let live = !verb.is_empty();
    g::push(ui, g::rounded(r, 9.0, if live { GOLD_RIM } else { DIM_RIM }));
    g::push(ui, g::rounded(inset(r, 1.5), 7.5, if held { [0.30, 0.45, 0.75, 0.72] } else { [0.02, 0.04, 0.1, 0.62] }));
    match art_i {
        Some(i) if art_loaded => image(ui, centred_in(r, (r.w * 0.92).floor()), TextureRef::Named(art(i).into()), [1.0; 4]),
        _ if live => {
            let scale = 0.8;
            let w = g::measure_bold(ui, verb, scale);
            g::text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), g::baseline_in(ui, r, scale), verb, g::WHITE, scale);
        }
        // fx1 (rv1 J3): nothing to act on: a dimmed sword (an empty dark square looked broken)
        _ if art_loaded => image(ui, centred_in(r, (r.w * 0.92).floor()), TextureRef::Named(art(6).into()), [1.0, 1.0, 1.0, 0.35]),
        _ => {}
    }
    corner_glyph(ui, pad.style, PadGlyph::A, r);
}

fn level_badge(ui: &mut UiFrame, r: Rect, level: u16) {
    g::push(ui, g::rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), r.w / 2.0, [0.0, 0.0, 0.0, 0.25]));
    g::push(ui, g::rounded_grad(r, r.w / 2.0, g::GOLD_LIGHT, g::GOLD));
    g::push(ui, g::rounded(inset(r, 2.5), r.w / 2.0 - 2.5, [0.04, 0.07, 0.15, 0.95]));
    let t = "Lv";
    let tw = g::measure(ui, t, 0.7);
    g::text(ui, (r.x + (r.w - tw) / 2.0).floor(), g::baseline(ui, r.y + 4.0, 0.7), t, [0.86, 0.9, 1.0, 1.0], 0.7);
    let n = level.to_string();
    let nw = g::measure_bold(ui, &n, 1.1);
    g::text_bold(ui, (r.x + (r.w - nw) / 2.0).floor(), g::baseline(ui, r.y + r.h - 6.0 - g::line(ui, 1.1), 1.1), &n, g::WHITE, 1.1);
}

/// d39: the HP and SP globes: the art when it loaded, else the shapes
fn vitals(ui: &mut UiFrame, b: &BarLayout, c: &nostalre_game::character::Character, pad: Option<PadStyle>) {
    let hp = (style::ratio(c.hp, c.max_hp), format!("{}/{}", c.hp, c.max_hp));
    let sp = (style::ratio(c.sp, c.max_sp), format!("{}/{}", c.sp, c.max_sp));
    // pB: HP under 25%: a red glow pulsing round the HP globe
    if mobile::low_hp(c.hp, c.max_hp) {
        let pulse = 0.5 + 0.5 * (ui.elapsed_secs * 6.0).sin();
        let r = b.hp;
        let o = 5.0 + 3.0 * pulse;
        style::push_white(ui, mobile::disc(Rect::new(r.x - o, r.y - o, r.w + 2.0 * o, r.h + 2.0 * o), [1.0, 0.12, 0.1, 0.22 + 0.33 * pulse]));
    }
    // fy1 (rv4 H9): under 30% a call to action over the HP globe: how to drink by controller (View + A, the HP
    // potion's chord), pulsing under 15%
    if let Some(style_) = pad
        && c.max_hp > 0
        && c.hp > 0
        && (c.hp as f32) < 0.3 * c.max_hp as f32
    {
        let urgent = (c.hp as f32) < 0.15 * c.max_hp as f32;
        let a = if urgent { 0.65 + 0.35 * (ui.elapsed_secs * 6.0).sin() } else { 1.0 };
        let (gs, scale) = (18.0, 0.8);
        let glyphs = [PadGlyph::View, PadGlyph::A];
        let tw = pad_glyph::hint_width(ui, &glyphs, gs, "Potion", scale);
        let pr = Rect::new((b.hp.x + (b.hp.w - tw - 20.0) / 2.0).floor(), (b.hp.y - 34.0).floor(), (tw + 20.0).ceil(), 28.0);
        g::info_surface(ui, pr, 14.0, a);
        g::push(ui, g::rounded_ring(pr, 14.0, 1.5, [1.0, 0.35, 0.3, 0.9 * a]));
        pad_glyph::hint(ui, style_, &glyphs, pr.x + 10.0, pr.y + pr.h / 2.0, gs, "Potion", [1.0, 1.0, 1.0, 1.0], scale, a);
    }
    if GLOBE_ART.load(std::sync::atomic::Ordering::Relaxed) {
        globe_art(ui, b.hp, hp.0, 1, 3, &HP_SURFACE, &hp.1);
        globe_art(ui, b.sp, sp.0, 2, 4, &SP_SURFACE, &sp.1);
    } else {
        globe(ui, b.hp, hp.0, [0.96, 0.3, 0.26, 1.0], [0.55, 0.05, 0.06, 1.0], &hp.1);
        globe(ui, b.sp, sp.0, [0.4, 0.6, 1.0, 1.0], [0.06, 0.16, 0.62, 1.0], &sp.1);
    }
}

/// A textured quad: `r` on screen showing the texture's `v0..v1` rows (the full width)
fn art_quad(ui: &mut UiFrame, r: Rect, v0: f32, v1: f32, path: &'static str, color: [f32; 4]) {
    let v = |x: f32, y: f32, u: f32, t: f32| UiVertex { position: [x, y], tex_coord: [u, t], color };
    let verts = vec![v(r.x, r.y, 0.0, v0), v(r.x + r.w, r.y, 1.0, v0), v(r.x + r.w, r.y + r.h, 1.0, v1), v(r.x, r.y + r.h, 0.0, v1)];
    ui.draw_calls.push(nostalre_ui::draw::DrawCall {
        vertices: verts.into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        texture: TextureRef::Named(path.into()),
    });
}

/// d39: a globe from the art (design/hud-globes/c-final, README's order): the glass back, the liquid cut at the fill
/// level (linear with the value, as before), the surface's meniscus, the value, the front (rim, crest, gem, highlight)
fn globe_art(ui: &mut UiFrame, r: Rect, ratio: f32, liquid: usize, front: usize, surface: &Surface, value: &str) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let canvas = Rect::new(cx - ART_CX, cy - ART_CY, ART_W, ART_H);
    let white = [1.0, 1.0, 1.0, 1.0];
    art_quad(ui, canvas, 0.0, 1.0, GLOBE_PATHS[0], white);
    let gr = ART_GLASS_R;
    let ratio = ratio.clamp(0.0, 1.0);
    let level = cy + gr - 2.0 * gr * ratio;
    if ratio > 0.0 {
        let v0 = (level - canvas.y) / canvas.h;
        art_quad(ui, Rect::new(canvas.x, level, canvas.w, canvas.y + canvas.h - level), v0, 1.0, GLOBE_PATHS[liquid], white);
    }
    if ratio > 0.01 && ratio < 0.985 {
        liquid_surface(ui, cx, cy, gr, level, surface);
    }
    globe_value(ui, cx, cy, 2.0 * gr * 0.82, value);
    art_quad(ui, canvas, 0.0, 1.0, GLOBE_PATHS[front], white);
}

/// d39b: a liquid's surface colours: the far edge's highlight (a light tint of the liquid), the body, the line under
/// the near edge
struct Surface {
    light: [f32; 3],
    body: [f32; 3],
    dark: [f32; 3],
}
const HP_SURFACE: Surface = Surface { light: [1.0, 0.70, 0.66], body: [0.78, 0.12, 0.12], dark: [0.32, 0.02, 0.04] };
const SP_SURFACE: Surface = Surface { light: [0.74, 0.96, 1.0], body: [0.16, 0.44, 0.90], dark: [0.03, 0.12, 0.38] };

/// d39b: the liquid's surface seen from a little above (playtest: d39's grey band "looks fake"): an ellipse 0.18 of the
/// chord tall, each row clipped to the glass; its far edge a soft highlight in a light tint of the liquid, a gradient
/// into the body's colour, a faint darker line just under the near edge; the edges feathered (no hard outline)
fn liquid_surface(ui: &mut UiFrame, cx: f32, cy: f32, gr: f32, level: f32, s: &Surface) {
    let chord = 2.0 * (gr * gr - (level - cy).powi(2)).max(0.0).sqrt();
    let (a, b) = (chord / 2.0, (chord * 0.11).max(0.8));
    let glass_half = |y: f32| (gr * gr - (y - cy).powi(2)).max(0.0).sqrt();
    // v: 0 at the far (top) edge, 1 at the near (bottom) edge
    let colour = |v: f32| -> [f32; 4] {
        let mix = |p: [f32; 3], q: [f32; 3], t: f32| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t];
        let (c, alpha) = if v < 0.1 {
            // the far rim catching the light: brightest, a soft edge above it (the feather row)
            (s.light, 0.92)
        } else if v < 0.55 {
            let t = ((v - 0.1) / 0.45).powf(0.7);
            (mix(s.light, s.body, t), 0.92 - 0.3 * t)
        } else if v < 0.86 {
            (s.body, 0.6)
        } else {
            let t = ((v - 0.86) / 0.14).clamp(0.0, 1.0);
            (mix(s.body, s.dark, t), 0.6 - 0.2 * t)
        };
        [c[0], c[1], c[2], alpha]
    };
    let rows = 16;
    let feather = 0.9;
    let mut verts: Vec<UiVertex> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut row = |y: f32, v: f32, verts: &mut Vec<UiVertex>| {
        let e = (1.0 - ((y - level) / b).powi(2)).max(0.0).sqrt() * a;
        let half = e.min(glass_half(y));
        let c = colour(v);
        let clear = [c[0], c[1], c[2], 0.0];
        let base = verts.len() as u32;
        // outer feather, core, core, outer feather
        for (x, col) in [(cx - half - feather, clear), (cx - half, c), (cx + half, c), (cx + half + feather, clear)] {
            verts.push(UiVertex { position: [x, y], tex_coord: [0.5, 0.5], color: col });
        }
        base
    };
    // rows spaced by angle round the ellipse (evenly spaced ones made its top a point); the two tips (zero width)
    // carry no colour, so nothing pokes out above the far edge or below the near one
    let mut prev: Option<u32> = None;
    for k in 0..=rows {
        let th = std::f32::consts::PI * k as f32 / rows as f32;
        let (y, v) = (level - b * th.cos(), (1.0 - th.cos()) / 2.0);
        let base = row(y, v, &mut verts);
        if k == 0 || k == rows {
            for i in 0..4 {
                verts[base as usize + i].color[3] = 0.0;
            }
        }
        if let Some(p) = prev {
            for i in 0..3 {
                idx.extend([p + i, p + i + 1, base + i + 1, p + i, base + i + 1, base + i]);
            }
        }
        prev = Some(base);
    }
    style::push_white(ui, (verts, idx));
}

/// A vitals globe: a dark orb in a gold ring, filled from the bottom to `ratio`, a gloss, the value over it
fn globe(ui: &mut UiFrame, r: Rect, ratio: f32, top: [f32; 4], bottom: [f32; 4], value: &str) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    style::push_white(ui, mobile::disc(Rect::new(r.x, r.y + 3.0, r.w, r.h), [0.0, 0.0, 0.0, 0.25]));
    style::push_white(ui, mobile::disc(r, [g::GOLD_LIGHT[0], g::GOLD_LIGHT[1], g::GOLD_LIGHT[2], 0.95]));
    style::push_white(ui, mobile::disc(inset(r, 2.0), [g::GOLD[0], g::GOLD[1], g::GOLD[2], 1.0]));
    style::push_white(ui, mobile::disc(inset(r, 4.0), [0.03, 0.05, 0.1, 0.72]));
    let ir = r.w / 2.0 - 4.0;
    let level = cy + ir - 2.0 * ir * ratio.clamp(0.0, 1.0);
    let strips = 30;
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    let half = |y: f32| (ir * ir - (y - cy).powi(2)).max(0.0).sqrt();
    let colour = |y: f32| {
        let u = ((y - (cy - ir)) / (2.0 * ir)).clamp(0.0, 1.0);
        let m = |a: f32, b: f32| a + (b - a) * u;
        [m(top[0], bottom[0]), m(top[1], bottom[1]), m(top[2], bottom[2]), 0.9]
    };
    for k in 0..strips {
        let y0 = cy - ir + 2.0 * ir * k as f32 / strips as f32;
        let y1 = cy - ir + 2.0 * ir * (k + 1) as f32 / strips as f32;
        if y1 <= level {
            continue;
        }
        let y0 = y0.max(level);
        let base = verts.len() as u32;
        for (x, y) in [(cx - half(y0), y0), (cx + half(y0), y0), (cx + half(y1), y1), (cx - half(y1), y1)] {
            verts.push(UiVertex { position: [x, y], tex_coord: [0.5, 0.5], color: colour(y) });
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    if !verts.is_empty() {
        g::push(ui, (verts, idx));
    }
    // the liquid's surface, a light line
    if ratio > 0.02 && ratio < 0.98 {
        let w = half(level) * 2.0;
        g::fill(ui, Rect::new(cx - w / 2.0, level, w, 1.5), [1.0, 1.0, 1.0, 0.35]);
    }
    let gloss = Rect::new(cx - ir * 0.55, cy - ir * 0.88, ir * 1.1, ir * 0.55);
    g::push(ui, g::rounded(gloss, gloss.h / 2.0, [1.0, 1.0, 1.0, 0.18]));
    globe_value(ui, cx, cy, 2.0 * ir * 0.82, value);
}

/// d56b: a globe's "hp/max" centred on (cx, cy) and no wider than `max_w` (Comfort's Large and Huge text grow the
/// atlas past the glass): one line when it fits, else the value over "/max", each step smaller as needed
fn globe_value(ui: &mut UiFrame, cx: f32, cy: f32, max_w: f32, value: &str) {
    let lines: Vec<String> = match globe_lines(value, ui.atlas.measure_text(&g::hud_glyphs(value)), max_w) {
        GlobeText::One => vec![value.to_string()],
        GlobeText::Two(a, b) => vec![a, b],
    };
    let glyphs: Vec<String> = lines.iter().map(|l| g::hud_glyphs(l)).collect();
    let widest = glyphs.iter().map(|l| ui.atlas.measure_text(l)).fold(0.0_f32, f32::max);
    let scale = if widest > max_w { (max_w / widest).max(0.5) } else { 1.0 };
    let lh = g::line(ui, scale);
    let top = cy - lh * glyphs.len() as f32 / 2.0;
    if glyphs.len() == 2 {
        // ux: a fraction's rule between the value and the max
        let rw = (widest * scale * 0.8).floor();
        g::fill(ui, Rect::new((cx - rw / 2.0).floor(), (top + lh - 1.0).floor(), rw, 1.5), [1.0, 1.0, 1.0, 0.85]);
    }
    for (i, l) in glyphs.iter().enumerate() {
        let w = ui.atlas.measure_text(l) * scale;
        let x = (cx - w / 2.0).floor();
        let bl = g::baseline(ui, top + lh * i as f32, scale);
        if (scale - 1.0).abs() < 0.01 {
            ui.text_with_outline(x, bl, l, [1.0; 4], &TextOutline::cross([0.0, 0.0, 0.0, 0.85]));
        } else {
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                outlined_part(ui, x + dx, bl + dy, l, [0.0, 0.0, 0.0, 0.85], scale);
            }
            outlined_part(ui, x, bl, l, [1.0; 4], scale);
        }
    }
}

/// d56b: how a globe's value is laid out
#[derive(Debug, PartialEq)]
enum GlobeText {
    One,
    /// the value over the max (ux: a thin rule between, no "/" starting the second line)
    Two(String, String),
}

/// d56b: one line while `width` (the whole value's) fits `max_w` (or a little over: it is scaled), else split at '/'
fn globe_lines(value: &str, width: f32, max_w: f32) -> GlobeText {
    match value.split_once('/') {
        Some((a, b)) if width > max_w * 1.15 => GlobeText::Two(a.to_string(), b.to_string()),
        _ => GlobeText::One,
    }
}

fn outlined_part(ui: &mut UiFrame, x: f32, baseline: f32, glyphs: &str, color: [f32; 4], scale: f32) {
    let (v, i) = nostalre_ui::draw::text_vertices_scaled(glyphs, x, baseline, color, ui.atlas, scale);
    if !v.is_empty() {
        ui.draw_calls.push(nostalre_ui::draw::DrawCall { vertices: v.into(), indices: i.into(), texture: TextureRef::FontAtlas });
    }
}

/// The EXP line under the slots: base and job with their bars, weight and zeny at its end
fn exp_line(ui: &mut UiFrame, ctx: &BuildCtx, e: Rect) {
    let c = &*ctx.character;
    let scale = 0.8;
    let bl = g::baseline_in(ui, e, scale);
    let inv = &c.inventory;
    let percent = if inv.max_weight > 0 { inv.weight * 100 / inv.max_weight } else { 0 };
    let tail = format!("Wt {percent}%  ·  {} z", crate::helper::format::format_thousands(i64::from(inv.zeny)));
    let tail_w = g::measure(ui, &tail, scale);
    let bars_w = e.w - tail_w - 18.0;
    let half = ((bars_w - 16.0) / 2.0).floor();
    let ink = [0.92, 0.94, 1.0, 1.0];
    for (i, (label, ratio, fill)) in [
        (format!("Base {}", c.base_level), c.base_exp_percentage(), style::EXP),
        (format!("Job {}", c.job_level), c.job_exp_percentage(), style::JOB_EXP),
    ]
    .into_iter()
    .enumerate()
    {
        let x = e.x + i as f32 * (half + 16.0);
        let lw = g::measure_bold(ui, &label, scale);
        g::text_bold(ui, x, bl, &label, ink, scale);
        let pct = format!("{:.1}%", (ratio * 1000.0).floor() * 0.1);
        let pw = g::measure(ui, &pct, scale);
        g::text(ui, x + half - pw, bl, &pct, ink, scale);
        let track = Rect::new(x + lw + 6.0, (e.y + e.h / 2.0 - 2.0).floor(), (half - lw - pw - 12.0).max(10.0), 4.0);
        g::push(ui, g::rounded(track, 2.0, [1.0, 1.0, 1.0, 0.18]));
        let fw = (track.w * ratio.clamp(0.0, 1.0)).round();
        if fw >= 2.0 {
            g::push(ui, g::rounded_grad(Rect::new(track.x, track.y, fw, track.h), 2.0, fill.0, fill.1));
        }
    }
    // rw: the weight red from 90% (no skills; ow: no attacks), orange from the server's no-regen line
    let wt_ink = match inv.load() {
        nostalre_game::inventory::WeightLoad::Over => [1.0, 0.36, 0.32, 1.0],
        nostalre_game::inventory::WeightLoad::Heavy => [1.0, 0.68, 0.3, 1.0],
        nostalre_game::inventory::WeightLoad::Light => ink,
    };
    let wt = format!("Wt {percent}%");
    g::text(ui, e.x + e.w - tail_w, bl, &wt, wt_ink, scale);
    let rest = &tail[wt.len()..];
    g::text(ui, e.x + e.w - g::measure(ui, rest, scale), bl, rest, ink, scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_globe_value_too_wide_splits_at_the_slash() {
        assert_eq!(globe_lines("120/450", 50.0, 60.0), GlobeText::One);
        assert_eq!(globe_lines("120/450", 66.0, 60.0), GlobeText::One);
        assert_eq!(globe_lines("12345/12345", 110.0, 60.0), GlobeText::Two("12345".into(), "12345".into()));
    }

    #[test]
    fn the_bar_fits_low_and_centred() {
        for (w, h) in [(1134.0, 603.0), (1109.0, 587.0), (1100.0, 580.0), (1000.0, 536.0)] {
            let b = BarLayout::new(w, h);
            let reach = b.reach();
            assert!(reach.x >= 0.0 && reach.x + reach.w <= w, "{w}x{h}: {reach:?}");
            assert!(reach.y > h * 0.78, "{w}x{h}: the bar reaches {reach:?}");
            let slots: Vec<Rect> = b.dpad.iter().chain(&b.skills).chain([&b.a, &b.level]).copied().collect();
            let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
            for (i, a) in slots.iter().enumerate() {
                assert!(!meets(a, &b.hp) && !meets(a, &b.sp), "{a:?} meets a globe");
                for o in &slots[i + 1..] {
                    assert!(!meets(a, o), "{a:?} meets {o:?}");
                }
            }
        }
    }
}
