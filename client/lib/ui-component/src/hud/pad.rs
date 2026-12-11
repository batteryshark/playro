//! d19: the iOS HUD in controller mode, Diablo 3's console HUD: no panel across the screen, two small clusters in
//! the bottom corners on faint dark-glass discs and a thin strip between them, the screen's middle left clear.
//! (d18's single cream bar was "a giant box" in playtest.)
//!
//! - bottom left: the D-pad's four quick-use slots in a cross round the D-pad glyph (hotbar set 1, slots 5 to 8)
//! - bottom right: the skills as the Xbox face buttons sit, X left, Y top, B right, with A at the bottom showing
//!   what it does now (Attack, Talk, Pick up); RT a smaller slot outside the diamond, up and right
//! - between them, low: the set pips (1, LT 2, LT+LB 3) and thin base / job EXP bars
//! - for a few seconds after the controller takes over: a small hint line (LB RB target, View cursor, Menu)
//!
//! In the world: a ring under the soft-locked target (the nearest monster, NPC or item the way the player faces)
//! and a plate beside it naming it with A's action ("Ⓐ Attack  Poring").
use super::mobile::{self, art, centred_in, image, inset};
use super::style;
use super::touch::SlotFace;
use crate::BuildCtx;
use crate::glass as g;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// What the soft-locked target is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadTargetKind {
    Monster,
    Npc,
    Item,
    /// d57: another player: A opens its menu (Deal, Invite to Party...) or its shop
    Player,
}

impl PadTargetKind {
    /// A's action on it
    pub fn verb(self) -> &'static str {
        match self {
            Self::Monster => "Attack",
            Self::Npc => "Talk",
            Self::Item => "Pick up",
            Self::Player => "Menu",
        }
    }

    fn colour(self) -> [f32; 4] {
        match self {
            Self::Monster => g::rgba(255, 96, 72, 1.0),
            Self::Npc => g::rgba(96, 178, 255, 1.0),
            Self::Item => g::rgba(255, 210, 84, 1.0),
            Self::Player => g::rgba(120, 220, 140, 1.0),
        }
    }
}

/// The soft-locked target as the HUD draws it: its ring on the ground, projected by the client
#[derive(Debug, Clone, PartialEq)]
pub struct PadTarget {
    pub kind: PadTargetKind,
    pub name: String,
    /// Where its feet are on screen
    pub centre: [f32; 2],
    /// A circle round its feet (`RING_CELLS` in the client) on the ground, projected: an ellipse on screen
    pub ring: Vec<[f32; 2]>,
    /// Picked with LB/RB: it stays until it is gone
    pub locked: bool,
    /// d19: where the plate's bottom centre goes (over the target's head, eased by the client)
    pub plate: [f32; 2],
    /// d27b: a monster's HP (0-1): the plate's thin bar
    pub hp: Option<f32>,
    /// d27c: its HP numbers under the bar (Settings → Controller → Monster HP numbers; off by default)
    pub hp_numbers: Option<(u32, u32)>,
    /// fx1: the touch Target button's pick: no controller glyph on its tag
    pub touch: bool,
}

/// cl: a slice's picture
#[derive(Debug, Clone, PartialEq)]
pub enum PadWheelIcon {
    None,
    /// The HUD's chat art
    Chat,
    /// An emote's action in emotion.act
    Emote(usize),
    /// A texture (an item's or a skill's icon)
    Texture(String),
    /// qk: the quest tracker's gold "!" (the touch wheel's Quest slice)
    Quest,
    /// ul: an empty slot: the hotbar's faint "+" (its set and number show in the centre when pointed)
    Empty,
}

/// d21: a slice of the View wheel (cl: any page's)
#[derive(Debug, Clone, PartialEq)]
pub struct PadWheelSlice {
    pub label: String,
    pub icon: PadWheelIcon,
    /// It opens a submenu
    pub sub: bool,
    /// Faint (an empty gear set or slot)
    pub enabled: bool,
}

/// d21: the View wheel: its slices clockwise from the top, the one the right stick points at; cl: the page's path
/// ("Wheel › Emotes"), its page of how many, left open on a submenu (sticky: A picks)
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PadWheel {
    pub slices: Vec<PadWheelSlice>,
    pub picked: Option<usize>,
    pub title: String,
    pub page: (usize, usize),
    pub sticky: bool,
    pub depth: usize,
    /// tw: opened by touch (Chat held): its hints are a finger's, its page turns by arrows or a swipe
    pub touch: bool,
    /// tw: the finger that held Chat is still sliding: where it slid, as a fraction of the middle's reach
    pub thumb: Option<(f32, f32)>,
}

/// d21: a ground skill's reticle on screen: its area's four corners and the aimed cell's (projected ground quads)
#[derive(Debug, Clone, PartialEq)]
pub struct PadAim {
    pub area: [[f32; 2]; 4],
    pub cell: [[f32; 2]; 4],
    /// The aiming button is B: A cancels instead
    pub cancel_on_a: bool,
}

/// The controller's HUD, set by the client each frame while it is in controller mode
#[derive(Debug, Clone, Default)]
pub struct PadHud {
    pub style: PadStyle,
    /// The set the skill buttons fire now: 0 (none held), 1 (LT), 2 (LT+LB)
    pub set: u8,
    /// Each set's four: X, Y, B, RT
    pub faces: [[Option<SlotFace>; 4]; 3],
    /// cl: each set's D-pad four: Up, Right, Down, Left (the D-pad follows the set: LT + D-pad is set 2's)
    pub dpad: [[Option<SlotFace>; 4]; 3],
    /// cl: LT physically held (the bar previews set 3 over it: LB adds it)
    pub lt_held: bool,
    /// Held buttons: bits 0-3 the skill buttons (X, Y, B, RT), 4-7 the D-pad (Up, Right, Down, Left), 8 A
    pub pressed: u16,
    /// The hint line's strength, 1 to 0: shown as the controller takes over, fading a few seconds later
    pub hint: f32,
    /// d20: seconds since the active set last changed (the diamond's icons swap with a short pop)
    pub set_age: f32,
    /// d20: the "Bottom vitals" layout (pad_bar.rs): one straight bar, the status card folded away
    pub bar: bool,
    /// d21: a ground skill being aimed: its reticle
    pub aim: Option<PadAim>,
    /// d21: the View wheel (chat, sit, emotes) while View is held
    pub wheel: Option<PadWheel>,
    pub target: Option<PadTarget>,
    /// View toggled the free cursor on
    pub cursor: bool,
}

pub const SKILL_GLYPHS: [PadGlyph; 4] = [PadGlyph::X, PadGlyph::Y, PadGlyph::B, PadGlyph::RT];
pub const DPAD_GLYPHS: [PadGlyph; 4] = [PadGlyph::Up, PadGlyph::Right, PadGlyph::Down, PadGlyph::Left];

/// A face slot (X, Y, B, A) and its distance from the diamond's centre
const FACE: f32 = 60.0;
const FACE_ARM: f32 = 60.0;
/// RT's slot, smaller, up and right of the diamond
const RT_SLOT: f32 = 50.0;
const DSLOT: f32 = 46.0;
const DARM: f32 = 50.0;
/// The corners' clusters from the screen's edges (their centres)
const WING_SIDE: f32 = 116.0;
const WING_BOTTOM: f32 = 108.0;
/// The centre strip: EXP bars and the set pips, low between the clusters
const STRIP_MAX_W: f32 = 560.0;
const PIP_H: f32 = 24.0;

const DISC_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.45];
const GOLD_RIM: [f32; 4] = [0.94, 0.82, 0.52, 0.9];

/// Where each part goes on this screen
#[allow(dead_code)] // d29: the clusters' places stay as the geometry the chat and the hints are placed from
pub(super) struct PadLayout {
    dpad_centre: (f32, f32),
    dpad: [Rect; 4],
    face_centre: (f32, f32),
    /// X, Y, B, RT (the hotbar's order), then A
    skills: [Rect; 4],
    a: Rect,
    /// The clusters' reach (the plate keeps off them)
    pub(super) left_wing: Rect,
    pub(super) right_wing: Rect,
    /// The strip between them: pips over the EXP bars
    pub(super) strip: Rect,
    /// d20: the bar layout: the hint line and the cursor banner go over the bar's top
    bar: bool,
    bar_top: f32,
}

impl PadLayout {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let dc = (WING_SIDE, h - WING_BOTTOM);
        let at = |c: (f32, f32), dx: f32, dy: f32, arm: f32, size: f32| {
            Rect::new((c.0 + dx * arm - size / 2.0).floor(), (c.1 + dy * arm - size / 2.0).floor(), size, size)
        };
        let dpad = [at(dc, 0.0, -1.0, DARM, DSLOT), at(dc, 1.0, 0.0, DARM, DSLOT), at(dc, 0.0, 1.0, DARM, DSLOT), at(dc, -1.0, 0.0, DARM, DSLOT)];
        let fc = (w - WING_SIDE - 10.0, h - WING_BOTTOM - 4.0);
        let x = at(fc, -1.0, 0.0, FACE_ARM, FACE);
        let y = at(fc, 0.0, -1.0, FACE_ARM, FACE);
        let b = at(fc, 1.0, 0.0, FACE_ARM, FACE);
        let a = at(fc, 0.0, 1.0, FACE_ARM, FACE);
        let rt = Rect::new((b.x + b.w / 2.0 + 4.0).floor(), (y.y - 6.0).floor(), RT_SLOT, RT_SLOT);
        let left_wing = Rect::new(dpad[3].x - 6.0, dpad[0].y - 6.0, dpad[1].x + DSLOT - dpad[3].x + 12.0, dpad[2].y + DSLOT - dpad[0].y + 18.0);
        let right_wing = Rect::new(x.x - 6.0, rt.y - 4.0, rt.x + RT_SLOT - x.x + 10.0, a.y + FACE - rt.y + 16.0);
        let left = left_wing.x + left_wing.w + 18.0;
        let right = right_wing.x - 18.0;
        let sw = (right - left).min(STRIP_MAX_W).max(0.0);
        let strip = Rect::new(((left + right - sw) / 2.0).floor(), h - 12.0 - PIP_H - 26.0, sw, PIP_H + 26.0);
        Self { dpad_centre: dc, dpad, face_centre: fc, skills: [x, y, b, rt], a, left_wing, right_wing, strip, bar: false, bar_top: h }
    }
}

/// Draws the controller's HUD: the target's ring and plate, the corner clusters, the strip
pub(super) fn build(ui: &mut UiFrame, ctx: &BuildCtx, pad: &PadHud, art_loaded: bool, busy: bool, avoid: &[Rect]) {
    build_inner(ui, ctx, pad, art_loaded, busy, avoid);
    // d21: the aim's reticle and the wheel over everything the HUD drew
    if let Some(aim) = &pad.aim {
        reticle(ui, pad.style, aim);
    }
    // tw: a wheel opened by touch is drawn by the touch HUD (`Hud::touch_wheel`)
    if let Some(w) = pad.wheel.as_ref().filter(|w| !w.touch) {
        let g = nostalre_game::touch_wheel::WheelGeom::new(w.slices.len(), (0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height), None);
        wheel(ui, pad.style, w, art_loaded, &g);
    }
}

fn build_inner(ui: &mut UiFrame, ctx: &BuildCtx, pad: &PadHud, art_loaded: bool, busy: bool, avoid: &[Rect]) {
    // d29: one controller HUD, the Bottom bar (pad_bar.rs, d20's Diablo-style bar), the same on iOS, the Deck and the
    // TV; d18-d19's corner clusters (a gamepad's shape) are gone
    let mut l = PadLayout::new(ui.ctx.screen_width, ui.ctx.screen_height);
    l.bar = true;
    l.bar_top = super::pad_bar::BarLayout::new(ui.ctx.screen_width, ui.ctx.screen_height).reach().y;
    // d21: the target's plate gives way to the wheel and the aim's reticle (both drawn last, over the HUD)
    let overlay = pad.wheel.is_some() || pad.aim.is_some();
    if let Some(t) = &pad.target
        && !busy
        && !overlay
    {
        target(ui, pad.style, t, avoid);
    }
    // an NPC talking (dialog, shop): its window docks at the bottom; only the globes stay
    if busy {
        super::pad_bar::build_busy(ui, ctx);
        return;
    }
    super::pad_bar::build(ui, ctx, pad, art_loaded);
    if pad.hint > 0.01 && !pad.cursor && !overlay {
        hint_line(ui, pad.style, &l, pad.hint);
    }
    if pad.cursor {
        cursor_banner(ui, pad.style, &l);
    }
}




/// d19: points waiting to be spent, as small badges under the portrait (the touch HUD's big pills are not drawn
/// with a controller): a coloured "+", the count, what they are, and the Menu glyph that opens their screen
pub(super) fn points_badges(ui: &mut UiFrame, ctx: &BuildCtx, style_: PadStyle, portrait: Rect, busy: bool) {
    if busy {
        return;
    }
    let c = &*ctx.character;
    let mut y = portrait.y + portrait.h + 8.0;
    let scale = 0.86;
    let h = 26.0;
    // d20: only while the points buy something (1 point left when every stat costs 2 is no badge)
    for (n, spendable, what, colour) in [
        (c.status_point, c.can_raise_a_stat(), "Stats", g::rgba(240, 176, 52, 1.0)),
        (c.skill_point, c.can_learn_a_skill(), "Skills", g::rgba(70, 150, 240, 1.0)),
        // playtest (17 Nov): no "N New items" pill on the HUD (loot comes all the time); the count stays on the menu's
        // Items tab and tile
    ] {
        if n == 0 || !spendable {
            continue;
        }
        let count = if n > 999 { "999+".to_string() } else { n.to_string() };
        // fx1 (rv1 E2): "1 New item", "1 Skill" (it said "1 New items")
        let what = if n == 1 { what.trim_end_matches('s') } else { what };
        let tw = g::measure_bold(ui, &count, scale) + 5.0 + g::measure(ui, what, scale);
        let gsize = 18.0;
        let w = (6.0 + 18.0 + 6.0 + tw + 8.0 + gsize + 5.0).ceil();
        let r = Rect::new(portrait.x, y, w, h);
        g::push(ui, g::rounded(Rect::new(r.x, r.y + 1.5, r.w, r.h), h / 2.0, [0.0, 0.0, 0.0, 0.22]));
        g::push(ui, g::rounded(r, h / 2.0, [colour[0], colour[1], colour[2], 0.95]));
        g::push(ui, g::rounded(inset(r, 1.5), h / 2.0 - 1.5, [0.03, 0.06, 0.13, 0.72]));
        // the "+"
        let d = Rect::new(r.x + 5.0, r.y + 4.0, 18.0, 18.0);
        g::push(ui, g::rounded(d, 9.0, colour));
        g::fill(ui, Rect::new(d.x + 4.0, d.y + 8.0, 10.0, 2.0), g::WHITE);
        g::fill(ui, Rect::new(d.x + 8.0, d.y + 4.0, 2.0, 10.0), g::WHITE);
        let x = d.x + d.w + 6.0;
        let baseline = g::baseline_in(ui, r, scale);
        g::text_bold(ui, x, baseline, &count, g::WHITE, scale);
        let cw = g::measure_bold(ui, &count, scale);
        g::text(ui, x + cw + 5.0, baseline, what, [0.86, 0.9, 1.0, 1.0], scale);
        pad_glyph::draw(ui, style_, PadGlyph::Menu, r.x + r.w - 5.0 - gsize / 2.0, r.y + h / 2.0, gsize, 1.0);
        y += h + 6.0;
    }
}



/// For a few seconds after the controller takes over: what the buttons beyond the clusters do, over the strip
fn hint_line(ui: &mut UiFrame, style_: PadStyle, l: &PadLayout, alpha: f32) {
    // fx1 (rv1 J1): four hints at most, larger (eight at 8 pt came back at every map change); Tilt, the quest's hold
    // and the cursor live in Settings › Controls
    let rows: [(&[PadGlyph], &str); 4] = [
        (&[PadGlyph::LB, PadGlyph::RB], "Target"),
        // cl: LT and LT + LB swap the face buttons and the D-pad to sets 2 and 3
        (&[PadGlyph::LT], "Sets"),
        // fx3's word for the wheel
        (&[PadGlyph::View], "hold: Quick menu"),
        (&[PadGlyph::Menu], "Menu"),
    ];
    let mut scale = 1.0;
    let mut gsize = 22.0;
    // ux: one row that fits the screen (a step smaller rather than off its edges)
    let room = ui.ctx.screen_width - 16.0;
    let natural: f32 = rows
        .iter()
        .map(|(glyphs, text)| glyphs.iter().map(|&gl| pad_glyph::width(gl, gsize) + 3.0).sum::<f32>() + 4.0 + g::measure_bold(ui, text, scale) + 18.0)
        .sum::<f32>()
        + 24.0
        - 18.0;
    if natural > room {
        let k = (room / natural).max(0.7);
        scale *= k;
        gsize = (gsize * k).floor();
    }
    let widths: Vec<f32> = rows
        .iter()
        .map(|(glyphs, text)| glyphs.iter().map(|&gl| pad_glyph::width(gl, gsize) + 3.0).sum::<f32>() + 4.0 + g::measure_bold(ui, text, scale))
        .collect();
    let gap = 18.0;
    // ul: a gap between every two hints (it counted two: "Menu" ran past the pill's end)
    let total: f32 = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0) + 24.0;
    let sw = ui.ctx.screen_width;
    let r = Rect::new(((sw - total) / 2.0).floor(), (l.left_wing.y.min(l.right_wing.y) - 38.0).floor(), total.ceil(), 30.0);
    let r = if l.bar { Rect::new(r.x, (l.bar_top - 38.0).floor(), r.w, r.h) } else { r };
    g::push(ui, g::rounded(r, 15.0, [0.02, 0.04, 0.1, 0.5 * alpha]));
    let mut x = r.x + 12.0;
    for ((glyphs, text), w) in rows.iter().zip(&widths) {
        pad_glyph::hint(ui, style_, glyphs, x, r.y + r.h / 2.0, gsize, text, [1.0, 1.0, 1.0, 1.0], scale, alpha);
        x += w + gap;
    }
}

/// d23: where the chat's fading lines go in controller mode (its input too, when the wheel opens it): Bottom bar:
/// the gap left of the HP globe, as tall as the globe; Clusters: over the D-pad cross, under the hint line's height
/// and left of it. Newest line at the bottom; the chat wraps to the width
pub(super) fn chat_area(w: f32, h: f32, bar: bool) -> Rect {
    let input = 22.0;
    if bar {
        let b = super::pad_bar::BarLayout::new(w, h);
        let right = b.hp.x - 10.0;
        let height = b.hp.h;
        Rect::new(8.0, h - 4.0 - height, (right - 8.0).max(80.0), height)
    } else {
        let l = PadLayout::new(w, h);
        let lines = 5.0 * 14.0 + 8.0;
        let height = lines + input;
        // over the cross and clear of the hint line (centred, at the wings' top less 34)
        let bottom = l.left_wing.y.min(l.right_wing.y) - 40.0;
        Rect::new(8.0, (bottom - height).floor(), CHAT_W, height)
    }
}

/// d23: the chat's width over the D-pad cross (left of the centred hint line at the phone's and the TV's widths)
const CHAT_W: f32 = 240.0;

/// Cursor mode: a small pill over the strip saying so
fn cursor_banner(ui: &mut UiFrame, style_: PadStyle, l: &PadLayout) {
    // ux: glyph hints, not a sentence: RS Move · A Click · B Right-click · View Done
    let scale = 0.9;
    let gsize = 20.0;
    let rows: [(&[PadGlyph], &str); 4] =
        [(&[PadGlyph::RStick], "Move"), (&[PadGlyph::A], "Click"), (&[PadGlyph::B], "Right-click"), (&[PadGlyph::View], "Done")];
    let gap = 16.0;
    let widths: Vec<f32> = rows
        .iter()
        .map(|(glyphs, text)| glyphs.iter().map(|&gl| pad_glyph::width(gl, gsize) + 3.0).sum::<f32>() + 4.0 + g::measure_bold(ui, text, scale))
        .collect();
    let w = (widths.iter().sum::<f32>() + gap * (rows.len() as f32 - 1.0) + 28.0).ceil();
    let y = if l.bar { l.bar_top - 40.0 } else { l.strip.y - 38.0 };
    let r = Rect::new(((ui.ctx.screen_width - w) / 2.0).floor(), y, w, 30.0);
    g::push(ui, g::rounded(r, 15.0, [0.02, 0.04, 0.1, 0.55]));
    let mut x = r.x + 14.0;
    for ((glyphs, text), w) in rows.iter().zip(&widths) {
        pad_glyph::hint(ui, style_, glyphs, x, r.y + r.h / 2.0, gsize, text, [1.0, 1.0, 1.0, 1.0], scale, 1.0);
        x += w + gap;
    }
}

/// mG: a locked target's mark: four arrowheads outside its ring pointing in, turning slowly and breathing in and
/// out, so a lock reads at a glance from the soft pick
fn lock_brackets(ui: &mut UiFrame, c: [f32; 2], ring: &[[f32; 2]], colour: [f32; 4], t: f32) {
    let n = ring.len();
    if n < 4 {
        return;
    }
    let breathe = 1.32 + 0.06 * (t * 5.0).sin();
    let turn = ((t * 0.35) % 1.0 * n as f32) as usize;
    for k in 0..4 {
        let i = (turn + k * n / 4) % n;
        let p = ring[i];
        let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
        let tip = [c[0] + dx * 1.12, c[1] + dy * 1.12];
        let back = [c[0] + dx * breathe, c[1] + dy * breathe];
        // the arrowhead's width along the ring
        let q = ring[(i + 1) % n];
        let (tx, ty) = (q[0] - p[0], q[1] - p[1]);
        let len = (tx * tx + ty * ty).sqrt().max(1e-3);
        let half = 7.0;
        let (ux, uy) = (tx / len * half, ty / len * half);
        let a = [back[0] + ux, back[1] + uy];
        let b = [back[0] - ux, back[1] - uy];
        g::push(ui, g::triangle([tip[0], tip[1] + 1.5], [a[0], a[1] + 1.5], [b[0], b[1] + 1.5], [0.0, 0.0, 0.0, 0.35]));
        g::push(ui, g::triangle(tip, a, b, [1.0, 1.0, 1.0, 0.95]));
        let inner = |p: [f32; 2]| [tip[0] + (p[0] - tip[0]) * 0.6, tip[1] + (p[1] - tip[1]) * 0.6];
        g::push(ui, g::triangle(tip, inner(a), inner(b), [colour[0], colour[1], colour[2], 1.0]));
    }
}

/// The ring under the target and its plate
/// The plate keeps off the player, the corner clusters and the strip
/// `avoid`: the status card and the map: a plate that would cover them goes just under them instead (they never
/// move, so it stays put)
/// fy1 (rv4 H7): returns the tag's rect (the damage numbers keep off it)
pub(super) fn target(ui: &mut UiFrame, style: PadStyle, t: &PadTarget, avoid: &[Rect]) -> Option<Rect> {
    if t.ring.len() < 3 {
        return None;
    }
    let colour = t.kind.colour();
    let pulse = 0.82 + 0.18 * (ui.elapsed_secs * 4.0).sin();
    let c = t.centre;
    // a soft glow outside, the coloured band, a light edge inside
    band(ui, c, &t.ring, 1.16, 1.0, [colour[0], colour[1], colour[2], 0.28 * pulse]);
    let inner = if t.locked { 0.84 } else { 0.9 };
    band(ui, c, &t.ring, 1.0, inner, [colour[0], colour[1], colour[2], 0.95]);
    band(ui, c, &t.ring, inner, inner - 0.04, [1.0, 1.0, 1.0, 0.6]);
    band(ui, c, &t.ring, inner - 0.04, 0.0, [colour[0], colour[1], colour[2], 0.08 * pulse]);
    if t.locked {
        lock_brackets(ui, c, &t.ring, colour, ui.elapsed_secs);
    }

    // d19: the plate, pinned over the target's head: a small A and the name (A's action shows in the diamond); d27b:
    // a thin HP bar under the name for a monster, nothing more (its matchup is the top frame's)
    let scale = 0.86;
    let name = if t.name.is_empty() { t.kind.verb().to_string() } else { t.name.clone() };
    let gsize = 16.0;
    // kg: past 180 units the name slides (marquee) instead of being cut
    let nw = g::measure_bold(ui, &name, scale).min(180.0);
    let w = (5.0 + gsize + 5.0 + nw + 10.0).ceil();
    let row_h = 22.0;
    let bar_h = if t.hp.is_some() { 4.0 } else { 0.0 };
    let nums = t.hp.and(t.hp_numbers).map(|(hp, max)| {
        format!("{} / {}", crate::helper::format::format_thousands(i64::from(hp)), crate::helper::format::format_thousands(i64::from(max)))
    });
    let small = 0.62;
    let num_h = if nums.is_some() { g::line(ui, small) } else { 0.0 };
    let w = nums.as_ref().map_or(w, |n| w.max((g::measure(ui, n, small) + 16.0).ceil()));
    let h = row_h + if bar_h > 0.0 { bar_h + 4.0 } else { 0.0 } + num_h;
    let sw = ui.ctx.screen_width;
    let mut r = Rect::new((t.plate[0] - w / 2.0).clamp(4.0, sw - w - 4.0).floor(), (t.plate[1] - h).max(4.0).floor(), w, h);
    // fx1 (rv1 D3): off the HUD's parts: under one (or over it near the screen's foot), twice round so a move off
    // one never lands on another; never off the screen
    let sh = ui.ctx.screen_height;
    for _ in 0..2 {
        for a in avoid {
            if r.x < a.x + a.w && a.x < r.x + r.w && r.y < a.y + a.h && a.y < r.y + r.h {
                let below = (a.y + a.h + 4.0).floor();
                r.y = if below + h > sh - 4.0 { (a.y - h - 4.0).floor() } else { below };
            }
        }
    }
    r.y = r.y.clamp(4.0, (sh - h - 4.0).max(4.0));
    let radius = 11.0f32.min(h / 2.0);
    g::push(ui, g::rounded(Rect::new(r.x, r.y + 1.5, r.w, r.h), radius, [0.0, 0.0, 0.0, 0.22]));
    g::push(ui, g::rounded(r, radius, [colour[0], colour[1], colour[2], 0.85]));
    g::push(ui, g::rounded(inset(r, 1.5), radius - 1.5, [0.03, 0.06, 0.13, 0.7]));
    let row = Rect::new(r.x, r.y, r.w, row_h);
    // fy1 (rv4 U2): the controller's A only with a controller (upright by touch it showed on every tag)
    let glyph = !t.touch && ui.ctx.pad_labels;
    if glyph {
        pad_glyph::draw(ui, style, PadGlyph::A, r.x + 5.0 + gsize / 2.0, r.y + row_h / 2.0, gsize, 1.0);
    }
    let name_x = if glyph { r.x + 5.0 + gsize + 5.0 } else { r.x + 5.0 + (gsize + 5.0) / 2.0 };
    crate::marquee::glass_text(ui, crate::marquee::PAD_PLATE_ID, name_x, g::baseline_in(ui, row, scale), &name, nw, [1.0, 1.0, 1.0, 1.0], scale, true);
    if let Some(hp) = t.hp {
        let bar = Rect::new(r.x + 8.0, r.y + row_h, r.w - 16.0, bar_h);
        g::push(ui, g::rounded(bar, bar_h / 2.0, [1.0, 1.0, 1.0, 0.18]));
        let hp = hp.clamp(0.0, 1.0);
        if hp > 0.0 {
            g::push(ui, g::rounded(Rect::new(bar.x, bar.y, (bar.w * hp).max(bar_h), bar_h), bar_h / 2.0, g::rgba(255, 96, 96, 1.0)));
        }
        if let Some(n) = &nums {
            let nw = g::measure(ui, n, small);
            g::text(ui, (r.x + (r.w - nw) / 2.0).floor(), g::baseline(ui, bar.y + bar_h + 1.0, small), n, [0.9, 0.92, 0.98, 1.0], small);
        }
    }
    Some(r)
}

/// fy1 (rv4 H4, C2): the painted art a word slice wears (the interface's own set), by its label; art: every root
/// slice and the Shortcuts / Actions pages' (`painted::for_slice`)
/// (only art that loaded: the HUD's set with `art_loaded`, the interface's own with `painted::loaded`)
fn slice_art(label: &str, art_loaded: bool) -> Option<&'static str> {
    crate::painted::for_slice(label).filter(|p| art_loaded && (crate::painted::loaded() || !crate::painted::PATHS.contains(p)))
}

/// d21: the View wheel in the screen's middle: a dark ring of discs (the first at the top), the picked one lit, its
/// name in the centre; cl: any page (8 or 12 slices), a submenu's slice with a small arrow out, faint slices, the
/// page's path over the name, its page ("2 / 6" between LB and RB) and the buttons under it
/// tw: where it goes is `g` (the controller's: the screen's middle; touch: where Chat was held, `touch_wheel.rs`)
pub(super) fn wheel(ui: &mut UiFrame, style_: PadStyle, w: &PadWheel, art_loaded: bool, g: &nostalre_game::touch_wheel::WheelGeom) {
    let (cx, cy, rad, d) = (g.cx, g.cy, g.rad, g.disc);
    // tw: by touch the HUD's controls stay drawn under it (and take no finger): the screen dims, so the wheel reads
    // as the one thing up and a tap outside it as closing it
    // fy1 (rv4 H4): the world and the HUD under it dimmed 35% (by controller too: nothing behind was dimmed);
    // fy3 (rv4 C3): to the screen's edges
    g::push(ui, g::rounded(ui.ctx.full_rect(), 0.0, [0.01, 0.02, 0.05, 0.35]));
    style::push_white(ui, nostalre_ui::draw::radial_gradient(cx, cy, rad + 80.0, rad + 80.0, [0.02, 0.04, 0.1, 0.6], [0.02, 0.04, 0.1, 0.0]));
    let n = w.slices.len().max(1) as f32;
    // fx1 (rv1 J5): every word slice at one size (each shrank on its own: "Sit" large, "Shortcuts" tiny), the
    // largest at which the longest fits
    let one_scale = w
        .slices
        .iter()
        .filter(|sl| matches!(sl.icon, PadWheelIcon::None) || matches!(sl.icon, PadWheelIcon::Chat) && !art_loaded)
        .filter(|sl| slice_art(&sl.label, art_loaded).is_none())
        .map(|sl| {
            let words: Vec<&str> = sl.label.splitn(2, ' ').collect();
            let widest = if words.len() == 2 && g::measure_bold(ui, &sl.label, 0.8) > d - 8.0 {
                words.iter().map(|l| g::measure_bold(ui, l, 1.0)).fold(1.0f32, f32::max)
            } else {
                g::measure_bold(ui, &sl.label, 1.0)
            };
            ((d - 10.0) / widest).min(0.9)
        })
        .fold(0.9f32, f32::min)
        .max(0.62);
    for (i, slice) in w.slices.iter().enumerate() {
        let a = i as f32 / n * std::f32::consts::TAU;
        let (sx, sy) = (cx + rad * a.sin(), cy - rad * a.cos());
        let picked = w.picked == Some(i);
        let r = Rect::new((sx - d / 2.0).floor(), (sy - d / 2.0).floor(), d, d);
        let r = if picked { inset(r, -6.0) } else { r };
        let k = if slice.enabled { 1.0 } else { 0.45 };
        // fx1 (rv1 J5): every slice a medallion as the HUD's buttons are (a gold rim round a blue face), the picked
        // one lit
        let _ = DISC_RIM;
        let rim = GOLD_RIM;
        style::push_white(ui, mobile::disc(r, [rim[0], rim[1], rim[2], rim[3] * k * if picked { 1.0 } else { 0.75 }]));
        let face = inset(r, 2.5);
        let (top, bottom) = if picked { ([0.3, 0.5, 0.86, 0.95], [0.12, 0.24, 0.55, 0.95]) } else { ([0.12, 0.2, 0.4, 0.9], [0.03, 0.06, 0.15, 0.9]) };
        style::push_white(ui, nostalre_ui::draw::rounded_rect_vgrad(face.x, face.y, face.w, face.h, face.w / 2.0, top, bottom));
        if slice.sub {
            // a small arrow on the rim, pointing out: it opens a page
            let (ux, uy) = (a.sin(), -a.cos());
            let o = r.w / 2.0 + 7.0;
            let tip = [sx + ux * (o + 6.0), sy + uy * (o + 6.0)];
            let (px, py) = (-uy * 5.0, ux * 5.0);
            let base = [sx + ux * o, sy + uy * o];
            g::push(ui, g::triangle(tip, [base[0] + px, base[1] + py], [base[0] - px, base[1] - py], [1.0, 0.84, 0.36, 0.95 * k]));
        }
        let icon_alpha = [1.0, 1.0, 1.0, k];
        let drew = match &slice.icon {

            PadWheelIcon::Emote(sprite_action) => {
                let s = (r.w * 0.62).floor();
                image(ui, centred_in(r, s), TextureRef::Named(format!("{}{sprite_action}", nostalre_ui::draw::EMOTION_ICON_PREFIX).into()), icon_alpha);
                true
            }
            PadWheelIcon::Texture(t) => {
                image(ui, centred_in(r, (r.w * 0.6).floor()), TextureRef::Named(t.clone().into()), icon_alpha);
                true
            }
            PadWheelIcon::Quest if slice_art(&slice.label, art_loaded).is_none() => {
                // fx3 (rv3 Q4): the "!" with its word under it (an unlabelled "!" said nothing to a newcomer)
                let s = (r.w / 64.0 * 1.5).max(1.0);
                let mw = g::measure_bold(ui, "!", s);
                let top = Rect::new(r.x, r.y + r.h * 0.06, r.w, r.h * 0.62);
                g::text_bold(ui, (r.x + (r.w - mw) / 2.0).floor(), g::baseline_in(ui, top, s), "!", [1.0, 0.84, 0.36, k], s);
                let ls = ((r.w - 12.0) / g::measure_bold(ui, &slice.label, 1.0)).min(0.72);
                let lw = g::measure_bold(ui, &slice.label, ls);
                g::text_bold(ui, (r.x + (r.w - lw) / 2.0).floor(), g::baseline(ui, r.y + r.h * 0.62, ls), &slice.label, [1.0, 1.0, 1.0, k], ls);
                true
            }
            // fy1 (rv4 H4, C2): a word slice with an interface icon of its own wears it over its word (seven of the
            // root's discs were words only)
            // art: Chat and the touch wheel's Quest too, so the root is one family (Chat was the medallion alone,
            // Quest a bare "!")
            PadWheelIcon::None | PadWheelIcon::Chat | PadWheelIcon::Quest if slice_art(&slice.label, art_loaded).is_some() => {
                let p = slice_art(&slice.label, art_loaded).unwrap_or_default();
                let s = (r.w * 0.62).floor();
                let ic = Rect::new((r.x + (r.w - s) / 2.0).floor(), (r.y + r.h * 0.05).floor(), s, s);
                image(ui, ic, TextureRef::Named(p.into()), icon_alpha);
                let ls = ((r.w - 12.0) / g::measure_bold(ui, &slice.label, 1.0)).min(0.66);
                let lw = g::measure_bold(ui, &slice.label, ls);
                let bl = g::baseline(ui, r.y + r.h * 0.66, ls);
                g::text_bold(ui, (r.x + (r.w - lw) / 2.0 + 1.0).floor(), bl + 1.0, &slice.label, [0.0, 0.0, 0.0, 0.6 * k], ls);
                g::text_bold(ui, (r.x + (r.w - lw) / 2.0).floor(), bl, &slice.label, [1.0, 1.0, 1.0, k], ls);
                true
            }
            PadWheelIcon::Chat if art_loaded => {
                image(ui, centred_in(r, (r.w * 0.86).floor()), TextureRef::Named(art(8).into()), icon_alpha);
                true
            }
            PadWheelIcon::Empty => {
                let size = (r.w * 0.3).floor();
                let (px, py) = ((r.x + r.w / 2.0).floor(), (r.y + r.h / 2.0).floor());
                let ink = [1.0, 1.0, 1.0, if picked { 0.85 } else { 0.5 }];
                style::push_white(ui, nostalre_ui::draw::rounded_rect(px - size / 2.0, py - 1.0, size, 2.0, 1.0, ink));
                style::push_white(ui, nostalre_ui::draw::rounded_rect(px - 1.0, py - size / 2.0, 2.0, size, 1.0, ink));
                true
            }
            _ => false,
        };
        if !drew {
            // the word, as large as fits the disc (two words on two lines)
            let words: Vec<&str> = slice.label.splitn(2, ' ').collect();
            let lines: Vec<&str> = if words.len() == 2 && g::measure_bold(ui, &slice.label, 0.8) > r.w - 8.0 { words } else { vec![slice.label.as_str()] };
            let widest = lines.iter().map(|l| g::measure_bold(ui, l, 1.0)).fold(1.0f32, f32::max);
            let scale = one_scale.min((r.w - 10.0) / widest);
            let lh = g::line(ui, scale);
            let top = r.y + (r.h - lh * lines.len() as f32) / 2.0;
            for (k2, l) in lines.iter().enumerate() {
                let lw = g::measure_bold(ui, l, scale);
                g::text_bold(ui, (r.x + (r.w - lw) / 2.0).floor(), g::baseline(ui, top + lh * k2 as f32, scale), l, [1.0, 1.0, 1.0, k], scale);
            }
        }
    }
    // the centre: the page's path, the picked slice's name, the page
    // fx1 (rv1 J5): no title at the root (a grey "Wheel" sat over the centre's own words); a page's path stays
    if w.depth > 0 {
        let title_scale = 0.8;
        let tw = g::measure(ui, &w.title, title_scale);
        g::text(ui, (cx - tw / 2.0).floor(), g::baseline(ui, cy - 46.0, title_scale), &w.title, [0.86, 0.9, 1.0, 1.0], title_scale);
    }
    let centre = w.picked.and_then(|i| w.slices.get(i)).map(|s| if s.sub { format!("{} >", s.label) } else { s.label.clone() });
    // fy1 (rv4 H4): the centre names the highlighted slice; with none, the page's name, soft (the prompt "Tap one"
    // said nothing a lit slice does not)
    let idle = if w.depth > 0 { String::new() } else { "Quick menu".to_string() };
    let (text, ink) = match centre {
        Some(c) => (c, g::WHITE),
        None => (idle, [0.86, 0.9, 1.0, 0.7]),
    };
    let text = g::fit(ui, &text, 2.0 * rad - d - 16.0, 1.1);
    let tw = g::measure_bold(ui, &text, 1.1);
    g::text_bold(ui, (cx - tw / 2.0).floor(), g::baseline(ui, cy - g::line(ui, 1.1) / 2.0 - 6.0, 1.1), &text, ink, 1.1);
    // tw: the sliding finger's thumb in the middle, the way it points
    if let Some((tx, ty)) = w.thumb {
        let reach = g.inner() - 18.0;
        let (px, py) = ((cx + tx * reach).floor(), (cy + ty * reach).floor());
        style::push_white(ui, mobile::disc(Rect::new(px - 13.0, py - 13.0, 26.0, 26.0), [1.0, 1.0, 1.0, 0.5]));
        style::push_white(ui, mobile::disc(Rect::new(px - 10.0, py - 10.0, 20.0, 20.0), [0.94, 0.82, 0.52, 0.85]));
    }
    if w.page.1 > 1 && w.touch {
        // tw: the page between two small arrows (their taps turn it; so does a swipe across the wheel)
        let p = format!("{} / {}", w.page.0 + 1, w.page.1);
        let pw = g::measure_bold(ui, &p, 0.8);
        let y = cy + 16.0;
        g::text_bold(ui, (cx - pw / 2.0).floor(), g::baseline(ui, y - g::line(ui, 0.8) / 2.0, 0.8), &p, g::WHITE, 0.8);
        for (k, (ax, ay, aw, ah)) in g.arrows().into_iter().enumerate() {
            let r = Rect::new(ax, ay, aw, ah);
            let c = inset(r, 8.0);
            style::push_white(ui, mobile::disc(c, [0.03, 0.06, 0.13, 0.82]));
            let dir = if k == 0 { -1.0 } else { 1.0 };
            let (mx, my) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
            g::push(ui, g::triangle([mx + dir * 7.0, my], [mx - dir * 5.0, my - 8.0], [mx - dir * 5.0, my + 8.0], [1.0, 0.84, 0.36, 0.95]));
        }
    } else if w.page.1 > 1 {
        let p = format!("{} / {}", w.page.0 + 1, w.page.1);
        let pw = g::measure_bold(ui, &p, 0.8);
        let gs = 16.0;
        let y = cy + 16.0;
        pad_glyph::draw(ui, style_, PadGlyph::LB, (cx - pw / 2.0 - 8.0 - pad_glyph::width(PadGlyph::LB, gs) / 2.0).floor(), y, gs, 1.0);
        g::text_bold(ui, (cx - pw / 2.0).floor(), g::baseline(ui, y - g::line(ui, 0.8) / 2.0, 0.8), &p, g::WHITE, 0.8);
        pad_glyph::draw(ui, style_, PadGlyph::RB, (cx + pw / 2.0 + 8.0 + pad_glyph::width(PadGlyph::RB, gs) / 2.0).floor(), y, gs, 1.0);
    }
    // d60r (playtest: "no back button to go back to the previous radial menu"): by touch in a submenu the middle wears
    // a Back button (the whole middle was Back already, unmarked)
    if w.touch && w.depth > 0 {
        let scale = 0.85;
        let tw = g::measure_bold(ui, "Back", scale);
        let (bw, bh) = ((tw + 40.0).floor(), 30.0);
        let y = if w.page.1 > 1 { cy + 44.0 } else { cy + 22.0 };
        let r = Rect::new((cx - bw / 2.0).floor(), y.floor(), bw, bh);
        style::push_white(ui, nostalre_ui::draw::rounded_rect(r.x, r.y, r.w, r.h, bh / 2.0, [1.0, 0.84, 0.36, 0.9]));
        let f = inset(r, 2.0);
        style::push_white(ui, nostalre_ui::draw::rounded_rect(f.x, f.y, f.w, f.h, f.h / 2.0, [0.05, 0.1, 0.22, 0.95]));
        let (mx, my) = (r.x + 15.0, r.y + bh / 2.0);
        g::push(ui, g::triangle([mx - 5.0, my], [mx + 4.0, my - 7.0], [mx + 4.0, my + 7.0], [1.0, 0.84, 0.36, 1.0]));
        g::text_bold(ui, (r.x + 26.0).floor(), g::baseline(ui, r.y + (bh - g::line(ui, scale)) / 2.0, scale), "Back", g::WHITE, scale);
    }
    // tw: by touch, what a finger does, in one pill under the ring. ta: without "Tap one", which the middle says
    if w.touch {
        let text = if w.thumb.is_some() {
            "Let go to pick · back to the middle: cancel"
        } else if w.page.1 > 1 {
            "Swipe: page · outside: close"
        } else if w.depth > 0 {
            "Tap outside to close"
        } else {
            "Tap outside to close"
        };
        let scale = 0.82;
        let tw = g::measure_bold(ui, &text, scale);
        let y = (cy + rad + d / 2.0 + nostalre_game::touch_wheel::HINT_GAP).min(ui.ctx.screen_height - 34.0);
        let r = Rect::new((cx - tw / 2.0 - 14.0).floor(), y.floor(), (tw + 28.0).ceil(), nostalre_game::touch_wheel::HINT_H);
        g::push(ui, g::rounded(r, 14.0, [0.02, 0.04, 0.1, 0.62]));
        g::text_bold(ui, r.x + 14.0, g::baseline_in(ui, r, scale), &text, g::WHITE, scale);
        return;
    }
    // the buttons, under the ring
    let pick = if w.sticky { "Pick" } else { "Let go: pick" };
    let pick_glyph: &[PadGlyph] = if w.sticky { &[PadGlyph::A] } else { &[PadGlyph::View] };
    let back = if w.depth > 0 { "Back" } else { "Close" };
    let hints: [(&[PadGlyph], &str); 4] = [(&[PadGlyph::RStick], "Point"), (pick_glyph, pick), (&[PadGlyph::A], "Open"), (&[PadGlyph::B], back)];
    let hints: Vec<(&[PadGlyph], &str)> = hints.into_iter().filter(|h| !(w.sticky && h.1 == "Open")).collect();
    let (gsize, scale, gap) = (18.0, 0.82, 16.0);
    let widths: Vec<f32> = hints
        .iter()
        .map(|(glyphs, text)| glyphs.iter().map(|&gl| pad_glyph::width(gl, gsize) + 3.0).sum::<f32>() + 4.0 + g::measure_bold(ui, text, scale))
        .collect();
    let total = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0) + 28.0;
    let y = (cy + rad + d / 2.0 + 16.0).min(ui.ctx.screen_height - 34.0);
    let r = Rect::new((cx - total / 2.0).floor(), y.floor(), total.ceil(), 28.0);
    g::push(ui, g::rounded(r, 14.0, [0.02, 0.04, 0.1, 0.62]));
    let mut x = r.x + 14.0;
    for ((glyphs, text), wd) in hints.iter().zip(&widths) {
        pad_glyph::hint(ui, style_, glyphs, x, r.y + r.h / 2.0, gsize, text, [1.0, 1.0, 1.0, 1.0], scale, 1.0);
        x += wd + gap;
    }
}

/// d21: a ground skill's reticle: the area tinted with a bright edge, the aimed cell solid, "release: cast, B: cancel"
pub(super) fn reticle(ui: &mut UiFrame, style_: PadStyle, aim: &PadAim) {
    let quad = |ui: &mut UiFrame, q: &[[f32; 2]; 4], c: [f32; 4]| {
        let v = |p: [f32; 2]| UiVertex { position: p, tex_coord: [0.5, 0.5], color: c };
        g::push(ui, (vec![v(q[0]), v(q[1]), v(q[2]), v(q[3])], vec![0, 1, 2, 0, 2, 3]));
    };
    let pulse = 0.8 + 0.2 * (ui.elapsed_secs * 6.0).sin();
    quad(ui, &aim.area, [1.0, 0.45, 0.08, 0.36 * pulse]);
    for i in 0..4 {
        let (a, b) = (aim.area[i], aim.area[(i + 1) % 4]);
        g::push(ui, g::line_mesh(a, b, 3.5, [0.15, 0.06, 0.0, 0.5]));
        g::push(ui, g::line_mesh(a, b, 2.0, [1.0, 0.8, 0.3, 1.0]));
    }
    quad(ui, &aim.cell, [1.0, 0.7, 0.2, 0.75]);
    // the prompt over it
    let top = aim.area.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let cx = aim.area.iter().map(|p| p[0]).sum::<f32>() / 4.0;
    let cancel = if aim.cancel_on_a { PadGlyph::A } else { PadGlyph::B };
    let text = "Let go: cast";
    let scale = 0.86;
    let w = (g::measure_bold(ui, text, scale) + g::measure_bold(ui, "Cancel", scale) + 18.0 + 3.0 * 6.0 + 36.0).ceil();
    let r = Rect::new((cx - w / 2.0).floor(), (top - 34.0).floor(), w, 26.0);
    g::push(ui, g::rounded(r, 13.0, [0.02, 0.04, 0.1, 0.8]));
    let x = g::measure_bold(ui, text, scale);
    g::text_bold(ui, r.x + 12.0, g::baseline_in(ui, r, scale), text, g::WHITE, scale);
    pad_glyph::hint(ui, style_, &[cancel], r.x + 12.0 + x + 14.0, r.y + r.h / 2.0, 18.0, "Cancel", g::WHITE, scale, 1.0);
}

/// The ring between `k_in` and `k_out` of the projected circle `ring` about `c`
fn band(ui: &mut UiFrame, c: [f32; 2], ring: &[[f32; 2]], k_out: f32, k_in: f32, color: [f32; 4]) {
    let at = |p: [f32; 2], k: f32| [c[0] + (p[0] - c[0]) * k, c[1] + (p[1] - c[1]) * k];
    let n = ring.len() as u32;
    let mut vertices = Vec::with_capacity(ring.len() * 2);
    let mut indices = Vec::with_capacity(ring.len() * 6);
    // the far half (up the screen) fainter: it lies behind the target, which is drawn under the HUD
    let ry = ring.iter().map(|p| (p[1] - c[1]).abs()).fold(1.0, f32::max);
    for p in ring {
        let front = ((p[1] - c[1]) / ry * 0.5 + 0.5).clamp(0.0, 1.0);
        let fade = 0.3 + 0.7 * front.powf(0.7);
        let color = [color[0], color[1], color[2], color[3] * fade];
        for k in [k_out, k_in] {
            vertices.push(UiVertex { position: at(*p, k), tex_coord: [0.5, 0.5], color });
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (o0, i0, o1, i1) = (2 * i, 2 * i + 1, 2 * j, 2 * j + 1);
        indices.extend([o0, o1, i1, o0, i1, i0]);
    }
    g::push(ui, (vertices, indices));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chat_keeps_off_the_cross_the_bar_and_the_hint_line() {
        let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        for (w, h) in [(1134.0, 603.0), (1109.0, 587.0), (1280.0, 720.0), (1000.0, 536.0)] {
            let l = PadLayout::new(w, h);
            let c = chat_area(w, h, false);
            assert!(c.x >= 0.0 && c.y >= 0.0 && c.y + c.h <= h);
            assert!(!meets(&c, &l.left_wing), "{w}x{h}: {c:?} meets the cross {:?}", l.left_wing);
            // the hint line: centred, at least 600 wide, at the wings' top less 34
            let hint = Rect::new((w - 600.0) / 2.0, l.left_wing.y.min(l.right_wing.y) - 34.0, 600.0, 26.0);
            assert!(!meets(&c, &hint), "{w}x{h}: {c:?} meets the hint line");
            let b = super::super::pad_bar::BarLayout::new(w, h);
            let c = chat_area(w, h, true);
            assert!(c.x + c.w <= b.hp.x && c.y + c.h <= h, "{w}x{h}: {c:?} meets the HP globe {:?}", b.hp);
        }
    }

    #[test]
    fn the_clusters_keep_the_middle_clear() {
        for (w, h) in [(1134.0, 603.0), (1109.0, 587.0), (1100.0, 580.0), (1000.0, 536.0)] {
            let l = PadLayout::new(w, h);
            let all: Vec<Rect> = l.dpad.iter().chain(&l.skills).chain([&l.a, &l.left_wing, &l.right_wing, &l.strip]).copied().collect();
            for r in &all {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h, "{w}x{h}: {r:?} off screen");
            }
            // the clusters stay in the outer quarters and the lower part; the strip is low and thin
            assert!(l.left_wing.x + l.left_wing.w < w * 0.25, "{:?}", l.left_wing);
            assert!(l.right_wing.x > w * 0.72, "{:?}", l.right_wing);
            assert!(l.left_wing.y > h * 0.6 && l.right_wing.y > h * 0.6, "{:?} {:?}", l.left_wing, l.right_wing);
            assert!(l.strip.y > h - 70.0 && l.strip.h <= 52.0, "{:?}", l.strip);
            assert!(l.strip.x >= l.left_wing.x + l.left_wing.w && l.strip.x + l.strip.w <= l.right_wing.x);
            // the face slots apart
            let face = [l.skills[0], l.skills[1], l.skills[2], l.skills[3], l.a];
            let meets = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
            for (i, a) in face.iter().enumerate() {
                for b in &face[i + 1..] {
                    assert!(!meets(a, b), "{a:?} meets {b:?}");
                }
            }
        }
    }
}
