//! The iOS interface's look (design/concepts-v1, accepted 30 Oct 2026): frosted-glass sheets with a thin gold trim,
//! a sky-blue header band, warm-white faces, round blue medallions, large clean type. Shared by the HUD
//! (`hud/mobile.rs`) and every window restyled to it, so they read as one system.
//!
//! Text comes in the HUD's size scaled by `scale` (1.0 = the HUD's text, `TITLE` for headings, `BODY` for reading
//! text). Every control takes its tap on at least 44 points (`UiFrame::touch_hit`).
use nostalre_renderer::font_atlas::{hud_bold_char, hud_char};
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::draw::{self, DrawCall, TextOutline, TextureRef};
use nostalre_ui::frame::{Response, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

pub const GLASS_TOP: [f32; 4] = rgba(255, 255, 255, 0.86);
pub const GLASS_BOTTOM: [f32; 4] = rgba(226, 238, 251, 0.80);
/// A sheet's face, where text is read: warmer and more opaque than the glass
pub const FACE_TOP: [f32; 4] = rgba(255, 253, 247, 0.97);
pub const FACE_BOTTOM: [f32; 4] = rgba(246, 242, 232, 0.97);
pub const HEADER_TOP: [f32; 4] = rgba(214, 233, 252, 0.98);
pub const HEADER_BOTTOM: [f32; 4] = rgba(244, 249, 255, 0.98);
pub const GOLD_LIGHT: [f32; 4] = rgba(240, 214, 150, 1.0);
pub const GOLD: [f32; 4] = rgba(196, 152, 72, 1.0);
pub const SHADOW: [f32; 4] = [0.0, 0.0, 0.0, 0.22];
pub const INK: [f32; 4] = rgba(34, 44, 74, 1.0);
pub const INK_SOFT: [f32; 4] = rgba(86, 98, 128, 1.0);
pub const INK_FAINT: [f32; 4] = rgba(140, 150, 172, 1.0);
pub const WARN: [f32; 4] = rgba(200, 80, 40, 1.0);
pub const GOOD: [f32; 4] = rgba(38, 150, 64, 1.0);
pub const BLUE_TOP: [f32; 4] = rgba(110, 168, 246, 1.0);
pub const BLUE_BOTTOM: [f32; 4] = rgba(46, 102, 212, 1.0);
pub const NAVY_TOP: [f32; 4] = rgba(70, 102, 168, 1.0);
pub const NAVY_BOTTOM: [f32; 4] = rgba(40, 66, 128, 1.0);
pub const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// Behind a sheet: the world dimmed
/// fx2 (rv2 F9): dark enough that the world and the HUD around a sheet rest (was 0.35: the bright world read through)
pub const VEIL: [f32; 4] = rgba(10, 16, 34, 0.5);
const OUTLINE: [f32; 4] = [0.05, 0.08, 0.18, 0.85];

/// Text scales: headings and the text one reads (NPC talk, descriptions)
pub const TITLE: f32 = 1.35;
pub const BODY: f32 = 1.15;

pub type Mesh = (Vec<UiVertex>, Vec<u32>);

pub fn push(ui: &mut UiFrame, (vertices, indices): Mesh) {
    ui.draw_calls.push(DrawCall {
        vertices: vertices.into(),
        indices: indices.into(),
        texture: TextureRef::White,
    });
}

pub fn fill(ui: &mut UiFrame, r: Rect, color: [f32; 4]) {
    let (v, i) = draw::quad_vertices(r.x, r.y, r.w, r.h, color);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::White,
    });
}

pub fn inset(r: Rect, by: f32) -> Rect {
    Rect::new(r.x + by, r.y + by, r.w - 2.0 * by, r.h - 2.0 * by)
}

pub fn centred(cx: f32, cy: f32, w: f32, h: f32) -> Rect {
    Rect::new((cx - w / 2.0).floor(), (cy - h / 2.0).floor(), w, h)
}

pub fn centred_in(r: Rect, w: f32, h: f32) -> Rect {
    centred(r.x + r.w / 2.0, r.y + r.h / 2.0, w, h)
}

pub fn rounded(r: Rect, radius: f32, color: [f32; 4]) -> Mesh {
    draw::rounded_rect(r.x, r.y, r.w, r.h, radius, color)
}

pub fn rounded_grad(r: Rect, radius: f32, top: [f32; 4], bottom: [f32; 4]) -> Mesh {
    draw::rounded_rect_vgrad(r.x, r.y, r.w, r.h, radius, top, bottom)
}

fn scaled(c: [f32; 4], alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * alpha]
}

/// fy3 (rv4 M1): a motion key for the code that draws a surface (its place in the source): the same while it is up
#[track_caller]
pub fn here() -> u64 {
    let at = std::panic::Location::caller();
    key_of(at.file(), at.line() as u64 * 1000 + at.column() as u64)
}

/// fy3 (rv4 M1): a motion key from a name and a number (a window's id, a tab's index)
pub fn key_of(name: &str, n: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut h);
    n.hash(&mut h);
    h.finish() | 1
}

/// The world dimmed behind a sheet; fy3 (rv4 M1): it fades up (the veil drawn from one place stays up between the
/// sheets it is under)
#[track_caller]
pub fn veil(ui: &mut UiFrame) {
    ui.motion(here(), nostalre_ui::motion::Motion::Veil);
    // fx2 (rv2 F9, F11): upright the deck too (the sheet covers it)
    // fy3 (rv4 C3): out to the screen's edges (the world is drawn past the safe area)
    let full = ui.ctx.full_rect();
    let bottom = crate::glass_sheet::full_height(ui.ctx.screen_height) + (full.y + full.h - ui.ctx.screen_height);
    let r = Rect::new(full.x, full.y, full.w, bottom - full.y);
    fill(ui, r, VEIL);
}

/// A frosted-glass panel with a thin gold trim and a soft shadow, `alpha` of its usual strength
pub fn panel(ui: &mut UiFrame, r: Rect, radius: f32, alpha: f32) {
    push(ui, rounded(Rect::new(r.x, r.y + 3.0, r.w, r.h), radius, scaled(SHADOW, alpha)));
    push(ui, rounded_grad(r, radius, scaled(GOLD_LIGHT, alpha), scaled(GOLD, alpha)));
    push(ui, rounded_grad(inset(r, 1.5), radius - 1.5, scaled(GLASS_TOP, alpha), scaled(GLASS_BOTTOM, alpha)));
}

/// A sheet: the glass panel, a sky-blue header band with `title` large in the middle; returns
/// the body under the header
/// ul: the largest sheet drawn in the latest frame (screen rect) and that frame's clock: the toasts go over its foot
static LAST_SHEET: std::sync::Mutex<(u64, Rect)> = std::sync::Mutex::new((0, Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }));

/// ul: the largest glass sheet on screen (drawn within the last frames), if any
pub fn sheet_on_screen(ui: &UiFrame) -> Option<Rect> {
    let (at, r) = *LAST_SHEET.lock().ok()?;
    (at != 0 && ui.ctx.now_ms >= at && ui.ctx.now_ms - at <= 120 && r.w > 0.0).then_some(r)
}

/// fy3 (rv4 M1): eases in (from 96%, a small one from 92%: a question) and out; keyed by where it is drawn from
#[track_caller]
pub fn sheet(ui: &mut UiFrame, r: Rect, title: &str) -> Rect {
    let motion = sheet_motion(ui, r);
    sheet_moving(ui, r, title, here(), motion)
}

/// fy3 (rv4 M1): a sheet a third of the screen or less is a question (it scales from 92%)
pub fn sheet_motion(ui: &UiFrame, r: Rect) -> nostalre_ui::motion::Motion {
    use nostalre_ui::motion::Motion;
    let screen = (ui.ctx.screen_width * ui.ctx.screen_height).max(1.0);
    if r.w * r.h <= screen / 3.0 { Motion::Question } else { Motion::Sheet }
}

/// fy3 (rv4 M1): [`sheet`] eased in by `motion` under `key` (the same while it is up: a window's id)
pub fn sheet_moving(ui: &mut UiFrame, r: Rect, title: &str, key: u64, motion: nostalre_ui::motion::Motion) -> Rect {
    ui.motion(key, motion);
    if ui.ctx.now_ms > 0
        && let Ok(mut last) = LAST_SHEET.lock()
    {
        let sr = ui.to_screen(r);
        if last.0 != ui.ctx.now_ms || sr.w * sr.h > last.1.w * last.1.h {
            *last = (ui.ctx.now_ms, sr);
        }
    }
    let radius = 18.0;
    panel(ui, r, radius, 1.0);
    let header_h = header_height(ui);
    let band = Rect::new(r.x + 1.5, r.y + 1.5, r.w - 3.0, header_h);
    push(
        ui,
        draw::rounded_rect_corners_vgrad(
            band.x,
            band.y,
            band.w,
            band.h,
            [radius - 1.5, radius - 1.5, 0.0, 0.0],
            HEADER_TOP,
            HEADER_BOTTOM,
        ),
    );
    fill(ui, Rect::new(band.x + 12.0, band.y + band.h - 1.0, band.w - 24.0, 1.0), scaled(GOLD, 0.6));
    if !title.is_empty() {
        let w = measure_bold(ui, title, TITLE);
        let cx = r.x + r.w / 2.0;
        let baseline = baseline_in(ui, band, TITLE);
        // ux (X8): no gold leaves beside the title: they read as LB / RB page arrows on sheets without pages
        text_bold(ui, (cx - w / 2.0).floor(), baseline, title, INK, TITLE);
    }
    Rect::new(r.x, r.y + header_h + 1.5, r.w, r.h - header_h - 1.5)
}

/// The header band's height
pub fn header_height(ui: &UiFrame) -> f32 {
    (line(ui, TITLE) + 18.0).floor()
}

/// The face where a sheet's text is read: warm white, rounded, a gold hairline
pub fn face(ui: &mut UiFrame, r: Rect, radius: f32) {
    push(ui, rounded(r, radius, scaled(GOLD_LIGHT, 0.9)));
    push(ui, rounded_grad(inset(r, 1.0), radius - 1.0, FACE_TOP, FACE_BOTTOM));
}

/// A name tab: a navy pill with white bold text (the NPC's name over its talk); fy3 (rv4 C1): the one [`pill`]
pub fn name_tab(ui: &mut UiFrame, x: f32, y: f32, label: &str) -> Rect {
    let h = (line(ui, 1.0) + 12.0).floor();
    let w = (measure_bold(ui, label, 1.0) + 36.0).ceil();
    let r = Rect::new(x, y, w, h);
    pill_surface(ui, r, Tone::Name, 1.0);
    let baseline = baseline_in(ui, r, 1.0);
    text_bold(ui, (r.x + 18.0).floor(), baseline, label, WHITE, 1.0);
    r
}

/// kg: a name tab no wider than `max_w`: a longer name slides inside it (marquee, keyed by `id`)
pub fn name_tab_max(ui: &mut UiFrame, id: WidgetId, x: f32, y: f32, label: &str, max_w: f32) -> Rect {
    name_tab_in(ui, id, x, y, label, max_w, false)
}

/// fx3 (rv3 F4): the name tab, `gold` for a page of tips (gold inside, dark ink) rather than a speaker (navy)
pub fn name_tab_in(ui: &mut UiFrame, id: WidgetId, x: f32, y: f32, label: &str, max_w: f32, gold: bool) -> Rect {
    let h = (line(ui, 1.0) + 12.0).floor();
    let w = (measure_bold(ui, label, 1.0) + 36.0).ceil().min(max_w.max(60.0));
    let r = Rect::new(x, y, w, h);
    let tone = if gold { Tone::Gold } else { Tone::Name };
    pill_surface(ui, r, tone, 1.0);
    let ink = tone.ink();
    let baseline = baseline_in(ui, r, 1.0);
    crate::marquee::glass_text(ui, id, (r.x + 18.0).floor(), baseline, label, r.w - 36.0, ink, 1.0, true);
    r
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Blue, white text: the step forward (Next, Use, Buy, OK)
    Primary,
    /// Warm white, dark text: the others (Cancel, Back)
    Secondary,
    /// fx2 (rv2 F37): red, white text: a verb that loses something (Drop, Delete, Destroy)
    Danger,
}

/// fx2 (rv2 F37): the button kind for an action's verb: red for the ones that lose something
pub fn kind_for_verb(verb: &str) -> Kind {
    if is_destructive(verb) { Kind::Danger } else { Kind::Primary }
}

/// fx2 (rv2 F37): Drop, Delete, Destroy, Discard (the first word of a label: "Drop 3")
pub fn is_destructive(verb: &str) -> bool {
    matches!(verb.split_whitespace().next(), Some("Drop" | "Delete" | "Destroy" | "Discard"))
}

/// A large pill button; the tap counts on at least 44 points about it; true when tapped
pub fn button(ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, kind: Kind) -> bool {
    button_enabled(ui, id, r, label, kind, true)
}

/// [`button`], drawn faint and taking no tap while `enabled` is false
pub fn button_enabled(ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, kind: Kind, enabled: bool) -> bool {
    let scale = if r.h >= 44.0 { TITLE } else { 1.0 };
    button_scaled(ui, id, r, label, kind, enabled, scale)
}

/// [`button_enabled`] with its label at `scale` (a narrow pill whose label would not fit at the title's)
pub fn button_scaled(ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, kind: Kind, enabled: bool, scale: f32) -> bool {
    let hit = ui.touch_hit(r);
    let response = ui.interact(id, hit);
    let held = enabled && response.hovered() && ui.ctx.mouse_down;
    let a = if enabled { 1.0 } else { 0.45 };
    let radius = (r.h / 2.0).floor();
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, scaled(SHADOW, a)));
    push(ui, rounded_grad(r, radius, scaled(GOLD_LIGHT, a), scaled(GOLD, a)));
    let f = inset(r, 1.5);
    let (top, bottom, ink) = match kind {
        Kind::Primary => (BLUE_TOP, BLUE_BOTTOM, WHITE),
        Kind::Secondary => (FACE_TOP, rgba(232, 226, 210, 0.97), INK),
        Kind::Danger => (rgba(232, 110, 92, 1.0), rgba(186, 52, 40, 1.0), WHITE),
    };
    let (top, bottom) = if held { (bottom, top) } else { (top, bottom) };
    push(ui, rounded_grad(f, radius - 1.5, scaled(top, a), scaled(bottom, a)));
    // gloss on the upper half
    push(
        ui,
        rounded(Rect::new(f.x + 4.0, f.y + 2.0, f.w - 8.0, (f.h * 0.42).floor()), radius - 4.0, [1.0, 1.0, 1.0, 0.18 * a]),
    );
    // d25: a label too wide drops a step or two before it would be cut (no ellipsis on an action); ta: touch too
    // (upright the death dialog's "Return to save po...", "Wait for resurrect...")
    let scale = fit_scale(ui, label, r.w - 16.0, scale);
    let label = fit_bold(ui, label, r.w - 16.0, scale);
    let w = measure_bold(ui, &label, scale);
    text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline_in(ui, r, scale), &label, scaled(ink, a), scale);
    // fy3 (rv4 M2, M3): heard and felt: a primary or destructive one firmer, a greyed one refuses
    if response.clicked() {
        use nostalre_ui::cue::{Cue, cue};
        cue(match (enabled, kind) {
            (false, _) => Cue::Refuse,
            (true, Kind::Primary | Kind::Danger) => Cue::Confirm,
            (true, Kind::Secondary) => Cue::Tap,
        });
    }
    enabled && response.clicked()
}

/// d25: `scale`, or the first of two smaller steps (0.88, 0.78 of it) at which `label` fits `max` in bold
pub fn fit_scale(ui: &UiFrame, label: &str, max: f32, scale: f32) -> f32 {
    for k in [1.0, 0.88, 0.78] {
        if measure_bold(ui, label, scale * k) <= max {
            return scale * k;
        }
    }
    scale * 0.78
}

/// ca: the ids drawn as a sheet's ✕ ([`close`]), so the controller's first focus in a window goes to its content
#[derive(Default)]
pub struct CloseIds(pub std::collections::HashSet<u32>);

/// ca: where [`CloseIds`] is kept in the UI's state
pub const CLOSE_IDS_STATE_ID: WidgetId = WidgetId(u32::MAX - 40);

/// ca: the ✕ ids drawn so far (any window)
pub fn close_ids(state: &nostalre_ui::state::StateCache) -> std::collections::HashSet<u32> {
    state.get::<CloseIds>(CLOSE_IDS_STATE_ID).map(|c| c.0.clone()).unwrap_or_default()
}

/// The round blue ✕ with a gold rim, top right of a sheet; true when tapped
pub fn close(ui: &mut UiFrame, id: WidgetId, r: Rect) -> bool {
    ui.state.get_or_default::<CloseIds>(CLOSE_IDS_STATE_ID).0.insert(id.0);
    let response = ui.interact(id, ui.touch_hit(r));
    let held = response.hovered() && ui.ctx.mouse_down;
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), r.w / 2.0, SHADOW));
    push(ui, rounded_grad(r, r.w / 2.0, GOLD_LIGHT, GOLD));
    let f = inset(r, (r.w * 0.08).max(2.0));
    let (top, bottom) = if held { (BLUE_BOTTOM, BLUE_TOP) } else { (BLUE_TOP, BLUE_BOTTOM) };
    push(ui, rounded_grad(f, f.w / 2.0, top, bottom));
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let arm = r.w * 0.2;
    let width = (r.w * 0.09).max(2.5);
    push(ui, line_mesh([cx - arm, cy - arm], [cx + arm, cy + arm], width, WHITE));
    push(ui, line_mesh([cx - arm, cy + arm], [cx + arm, cy - arm], width, WHITE));
    // fx1 (rv1 H2): with a controller the ✕ wears B's glyph (B closes)
    if ui.ctx.pad_labels {
        let gs = (r.w * 0.42).max(14.0).floor();
        crate::pad_glyph::draw(ui, crate::pad_glyph::PadStyle::default(), crate::pad_glyph::PadGlyph::B, r.x + r.w - gs * 0.3, r.y + r.h - gs * 0.3, gs, 1.0);
    }
    response.clicked()
}

/// The ✕'s place at a sheet's top right corner, overhanging it a little, `size` across
pub fn close_rect(sheet: Rect, size: f32) -> Rect {
    Rect::new(sheet.x + sheet.w - size * 0.75, sheet.y - size * 0.25, size, size)
}

/// A text field on a warm face; the field takes its tap on at least 44 points. fx3 (rv3 N7): its text, caret and
/// selection in the UI's font at body size (as the labels and placeholders around it), not the input's own (kRO's
/// atlas font, thinner); the caret, a tap's place and the selection are measured with that same font
pub fn field(ui: &mut UiFrame, id: WidgetId, r: Rect, input: &mut TextInput) -> Response {
    face(ui, r, (r.h * 0.3).min(12.0).floor());
    // the input's keys, focus and the iOS keyboard's field; its drawing is replaced below
    let cursor_before = input.cursor_pos;
    let first = ui.draw_calls.len();
    let inner = Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h);
    let response = ui.text_input(id, inner, input, TextInputBg::Transparent);
    ui.draw_calls.truncate(first);
    let shown = input.display_text();
    let left = r.x + FIELD_INSET;
    let room = (r.w - 2.0 * FIELD_INSET).max(1.0);
    let prefix = |n: usize| -> String { shown.chars().take(n).collect() };
    // a tap puts the caret at the nearest letter boundary as drawn (the scroll as it was before the tap)
    if response.clicked() {
        let scroll = field_scroll(measure(ui, &prefix(cursor_before), BODY), room);
        let x = ui.ctx.mouse_x - left + scroll;
        input.cursor_pos = caret_index(&shown, x, |s| measure(ui, s, BODY));
        input.clear_selection();
    }
    let scroll = field_scroll(measure(ui, &prefix(input.cursor_pos), BODY), room);
    let base = baseline_in(ui, r, BODY);
    let lh = line(ui, BODY);
    let span = Rect::new(left, (r.y + (r.h - lh) / 2.0).floor(), room, lh);
    if let Some((a, b)) = input.selection_range() {
        let x0 = (left + measure(ui, &prefix(a), BODY) - scroll).clamp(left, left + room);
        let x1 = (left + measure(ui, &prefix(b), BODY) - scroll).clamp(left, left + room);
        if x1 > x0 {
            fill(ui, Rect::new(x0, span.y + 2.0, x1 - x0, span.h - 4.0), rgba(150, 190, 242, 0.9));
        }
    }
    // the letters wholly inside the field (no glyph drawn past its edges)
    let (from, to) = visible_chars(&shown, scroll, room, |s| measure(ui, s, BODY));
    if to > from {
        let part: String = shown.chars().skip(from).take(to - from).collect();
        let x = left + measure(ui, &prefix(from), BODY) - scroll;
        text(ui, x, base, &part, INK, BODY);
    }
    if response.has_focus() && (ui.elapsed_secs % 1.0) < 0.5 {
        let x = (left + measure(ui, &prefix(input.cursor_pos), BODY) - scroll).clamp(left, left + room);
        fill(ui, Rect::new(x.floor(), span.y + 3.0, 2.0, span.h - 6.0), INK);
    }
    response
}

/// fx3 (N7): where a glass field's text starts inside it (the placeholders drawn over empty fields use it too)
pub const FIELD_INSET: f32 = 14.0;

/// fx3 (N7): how far the text slides left so the caret (`caret_x` from the text's start) stays in `room`
pub fn field_scroll(caret_x: f32, room: f32) -> f32 {
    (caret_x - room).max(0.0)
}

/// fx3 (N7): the caret's index for a point `x` from the text's start: the nearest boundary between letters
pub fn caret_index(text: &str, x: f32, width: impl Fn(&str) -> f32) -> usize {
    let mut prev = 0.0;
    let mut prefix = String::new();
    for (i, ch) in text.chars().enumerate() {
        prefix.push(ch);
        let w = width(&prefix);
        if x < (prev + w) / 2.0 {
            return i;
        }
        prev = w;
    }
    text.chars().count()
}

/// fx3 (N7): the letters [from, to) wholly inside `room` once the text is slid left by `scroll`
pub fn visible_chars(text: &str, scroll: f32, room: f32, width: impl Fn(&str) -> f32) -> (usize, usize) {
    let mut prefix = String::new();
    let (mut from, mut to) = (None, 0);
    let mut start = 0.0;
    for (i, ch) in text.chars().enumerate() {
        prefix.push(ch);
        let end = width(&prefix);
        if from.is_none() && start >= scroll - 0.5 {
            from = Some(i);
        }
        if from.is_some() && end - scroll <= room + 0.5 {
            to = i + 1;
        }
        start = end;
    }
    let from = from.unwrap_or(0);
    (from, to.max(from))
}

/// A tab: the picked one blue with white text, the others glass with dark text
pub fn tab(ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, picked: bool) -> bool {
    tab_capped(ui, id, r, label, picked, 1.0)
}

/// ta: a row of tabs `w` wide with `gap` between: each as wide as its label asks (in proportion), never wider than
/// `max_each`, so a long one ("Achievements", "Quality of life") is not shrunk to a tiny size beside short ones
/// upright; (x offset, width) of each
pub fn tab_widths(ui: &UiFrame, labels: &[&str], w: f32, gap: f32, max_each: f32) -> Vec<(f32, f32)> {
    let n = labels.len().max(1) as f32;
    let room = (w - (n - 1.0) * gap).max(0.0);
    let natural: Vec<f32> = labels.iter().map(|l| measure_bold(ui, l, 1.0) + 28.0).collect();
    let sum: f32 = natural.iter().sum::<f32>().max(1.0);
    let even = (room / n).min(max_each);
    // with room for every label at full size, the even row (as before)
    let widths: Vec<f32> = if natural.iter().all(|&nw| nw <= even) {
        vec![even.floor(); labels.len()]
    } else {
        natural.iter().map(|&nw| (room * nw / sum).floor()).collect()
    };
    let mut x = 0.0;
    widths
        .into_iter()
        .map(|wi| {
            let at = (x, wi);
            x += wi + gap;
            at
        })
        .collect()
}

/// ta: the text size a row of tabs `w` wide shares: the step at which its longest label fits (a row whose labels
/// each shrank on their own mixed sizes: the warper's "Favourites" and "Dungeons" smaller than "Towns")
pub fn tabs_scale(ui: &UiFrame, labels: &[&str], w: f32) -> f32 {
    labels
        .iter()
        .map(|l| TAB_STEPS.iter().copied().find(|&k| measure_bold(ui, l, k) <= w - 12.0).unwrap_or(TAB_STEPS[TAB_STEPS.len() - 1]))
        .fold(1.0, f32::min)
}

/// ta: `tab` with its label no larger than `cap` (`tabs_scale`'s, so a row's labels share one size)
pub fn tab_capped(ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, picked: bool, cap: f32) -> bool {
    let response = ui.interact(id, ui.touch_hit(r));
    tab_face(ui, r, label, picked, cap);
    // fy3 (rv4 M2): another tab picked is heard
    if response.clicked() && !picked {
        nostalre_ui::cue::cue(nostalre_ui::cue::Cue::Tab);
    }
    response.clicked()
}

/// fx2 (rv2 F42): a tab drawn but not a target: with a controller LB / RB turn a window's tabs, so its first focus
/// lands on the content (a row, the empty state's action), not on a tab whose A does nothing
pub fn tab_face(ui: &mut UiFrame, r: Rect, label: &str, picked: bool, cap: f32) {
    let radius = (r.h / 2.0).floor();
    push(ui, rounded_grad(r, radius, GOLD_LIGHT, GOLD));
    let f = inset(r, if picked { 1.5 } else { 1.0 });
    let (top, bottom, ink) = if picked {
        (BLUE_TOP, BLUE_BOTTOM, WHITE)
    } else {
        (rgba(255, 255, 255, 0.95), rgba(236, 242, 250, 0.95), INK)
    };
    push(ui, rounded_grad(f, radius - 1.0, top, bottom));
    tab_label(ui, r, label, ink, cap);
}

/// d56b: a tab's label in `r`: smaller steps until it fits (Comfort's Large and Huge text), then two lines when it
/// has two words and the tab is tall enough, cut with an ellipsis only after that
const TAB_STEPS: [f32; 5] = [1.0, 0.92, 0.84, 0.76, 0.68];

fn tab_label(ui: &mut UiFrame, r: Rect, label: &str, ink: [f32; 4], cap: f32) {
    let max = r.w - 12.0;
    let capped: Vec<f32> = TAB_STEPS.iter().copied().filter(|&k| k <= cap + 0.001).collect();
    let steps: &[f32] = if capped.is_empty() { &TAB_STEPS[TAB_STEPS.len() - 1..] } else { &capped };
    if let Some(&k) = steps.iter().find(|&&k| measure_bold(ui, label, k) <= max) {
        let w = measure_bold(ui, label, k);
        text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline_in(ui, r, k), label, ink, k);
        return;
    }
    if let Some((a, b)) = label.split_once(' ') {
        for &k in steps {
            let lh = line(ui, k);
            if 2.0 * lh > r.h - 2.0 {
                continue;
            }
            if measure_bold(ui, a, k) <= max && measure_bold(ui, b, k) <= max {
                let top = r.y + ((r.h - 2.0 * lh) / 2.0).floor();
                for (i, part) in [a, b].iter().enumerate() {
                    let w = measure_bold(ui, part, k);
                    text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline(ui, top + lh * i as f32, k), part, ink, k);
                }
                return;
            }
        }
    }
    let k = steps[steps.len() - 1];
    let label = fit_bold(ui, label, max, k);
    let w = measure_bold(ui, &label, k);
    text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline_in(ui, r, k), &label, ink, k);
}

/// A slot tile (an item's square): frosted, rounded; gold-lit when picked
pub fn tile(ui: &mut UiFrame, r: Rect, picked: bool) {
    let radius = (r.w * 0.16).floor();
    // d21: the menu's own focus; in a window the generic focus frame is the one (the picked tile stays gold)
    if picked && ui.ctx.pad_labels && ui.ctx.pad_focus.is_none() {
        pad_focus(ui, r, radius + 2.0);
    }
    if picked {
        push(ui, rounded(inset(r, -2.0), radius + 2.0, rgba(255, 214, 92, 1.0)));
        push(ui, rounded_grad(r, radius, rgba(255, 250, 228, 1.0), rgba(250, 236, 196, 1.0)));
    } else {
        push(ui, rounded(r, radius, rgba(255, 255, 255, 0.85)));
        push(ui, rounded_grad(inset(r, 1.0), radius - 1.0, rgba(246, 249, 253, 0.92), rgba(226, 234, 245, 0.92)));
    }
}

/// d19: a controller's focus: a blue ring just outside the picked row or tile (the D-pad moves it)
pub fn pad_focus(ui: &mut UiFrame, r: Rect, radius: f32) {
    let pulse = 0.75 + 0.25 * (ui.elapsed_secs * 5.0).sin();
    push(ui, rounded(inset(r, -5.0), radius + 5.0, rgba(40, 110, 236, 0.9 * pulse)));
    push(ui, rounded(inset(r, -2.5), radius + 2.5, rgba(255, 255, 255, 0.95)));
}

/// d20: the controller's focus over a window's target (drawn over everything): a pulsing blue frame with a white
/// edge inside, a little outside the target
/// ux (X13): rounded as the controls it rings (a pill's ends, a row's corners), not a square box
pub fn focus_outline(ui: &mut UiFrame, r: Rect) {
    let pulse = 0.7 + 0.3 * (ui.elapsed_secs * 5.0).sin();
    let o = inset(r, -4.0);
    let radius = (r.h / 2.0).min(16.0) + 4.0;
    push(ui, rounded_ring(o, radius, 3.0, rgba(40, 110, 236, 0.95 * pulse)));
    push(ui, rounded_ring(inset(o, 3.0), radius - 3.0, 1.5, rgba(255, 255, 255, 0.95)));
}

/// ux: the band `width` thick just inside the rounded rectangle `r` (corners `radius`): an outline
pub fn rounded_ring(r: Rect, radius: f32, width: f32, color: [f32; 4]) -> Mesh {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let inner = (radius - width).max(0.0);
    let steps = 8;
    // the corners' centres, clockwise from the top left, each with its quarter's start angle
    let corners = [
        (r.x + radius, r.y + radius, std::f32::consts::PI),
        (r.x + r.w - radius, r.y + radius, 1.5 * std::f32::consts::PI),
        (r.x + r.w - radius, r.y + r.h - radius, 0.0),
        (r.x + radius, r.y + r.h - radius, 0.5 * std::f32::consts::PI),
    ];
    let v = |x: f32, y: f32| UiVertex { position: [x, y], tex_coord: [0.5, 0.5], color };
    let mut vertices = Vec::new();
    for (cx, cy, start) in corners {
        for k in 0..=steps {
            let a = start + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
            let (c, s) = (a.cos(), a.sin());
            vertices.push(v(cx + c * radius, cy + s * radius));
            vertices.push(v(cx + c * inner, cy + s * inner));
        }
    }
    let n = vertices.len() as u32;
    let mut indices = Vec::new();
    for i in (0..n).step_by(2) {
        let (o0, i0, o1, i1) = (i, i + 1, (i + 2) % n, (i + 3) % n);
        indices.extend([o0, i0, o1, o1, i0, i1]);
    }
    (vertices, indices)
}

/// A list row's face: white glass, gold-lit when picked
pub fn row(ui: &mut UiFrame, r: Rect, picked: bool) {
    let radius = (r.h * 0.3).min(12.0).floor();
    if picked && ui.ctx.pad_labels && ui.ctx.pad_focus.is_none() {
        pad_focus(ui, r, radius);
    }
    if picked {
        push(ui, rounded(r, radius, rgba(255, 214, 92, 1.0)));
        push(ui, rounded_grad(inset(r, 1.5), radius - 1.5, rgba(255, 250, 228, 1.0), rgba(250, 236, 196, 1.0)));
    } else {
        push(ui, rounded(r, radius, rgba(255, 255, 255, 0.9)));
        push(ui, rounded_grad(inset(r, 1.0), radius - 1.0, rgba(250, 252, 255, 0.95), rgba(232, 239, 248, 0.95)));
    }
}

/// A thin gold rule
pub fn rule(ui: &mut UiFrame, x: f32, y: f32, w: f32) {
    fill(ui, Rect::new(x.floor(), y.floor(), w, 1.0), scaled(GOLD, 0.55));
}

/// A thin bar, `ratio` filled with `top`→`bottom`
pub fn bar(ui: &mut UiFrame, r: Rect, ratio: f32, top: [f32; 4], bottom: [f32; 4]) {
    let radius = r.h / 2.0;
    push(ui, rounded(r, radius, rgba(70, 92, 128, 0.28)));
    let w = (r.w * ratio.clamp(0.0, 1.0)).round();
    if w >= 2.0 {
        push(ui, draw::rounded_rect_vgrad(r.x, r.y, w, r.h, radius, top, bottom));
    }
}

/// A gold coin, `size` across (zeny)
pub fn coin(ui: &mut UiFrame, r: Rect) {
    push(ui, rounded(r, r.w / 2.0, GOLD));
    push(ui, rounded(inset(r, 1.5), r.w / 2.0 - 1.5, rgba(255, 214, 92, 1.0)));
}

pub fn triangle(a: [f32; 2], b: [f32; 2], c: [f32; 2], color: [f32; 4]) -> Mesh {
    let v = |p: [f32; 2]| UiVertex {
        position: p,
        tex_coord: [0.5, 0.5],
        color,
    };
    (vec![v(a), v(b), v(c)], vec![0, 1, 2])
}

/// A straight stroke from `a` to `b`, `width` thick
pub fn line_mesh(a: [f32; 2], b: [f32; 2], width: f32, color: [f32; 4]) -> Mesh {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    let v = |x: f32, y: f32| UiVertex {
        position: [x, y],
        tex_coord: [0.5, 0.5],
        color,
    };
    (
        vec![v(a[0] + nx, a[1] + ny), v(b[0] + nx, b[1] + ny), v(b[0] - nx, b[1] - ny), v(a[0] - nx, a[1] - ny)],
        vec![0, 1, 2, 0, 2, 3],
    )
}

/// A chevron at (x, y) pointing (dx, dy), `size` across
pub fn chevron(ui: &mut UiFrame, x: f32, y: f32, dx: f32, dy: f32, size: f32, color: [f32; 4]) {
    let (px, py) = (-dy, dx);
    let tip = [x + dx * size * 0.5, y + dy * size * 0.5];
    let a = [x - dx * size * 0.3 + px * size * 0.6, y - dy * size * 0.3 + py * size * 0.6];
    let b = [x - dx * size * 0.3 - px * size * 0.6, y - dy * size * 0.3 - py * size * 0.6];
    push(ui, triangle(tip, a, b, color));
}

/// An image (a texture the client loads) in `r`
pub fn image(ui: &mut UiFrame, r: Rect, texture: TextureRef, color: [f32; 4]) {
    let (v, i) = draw::quad_vertices(r.x, r.y, r.w, r.h, color);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture,
    });
}

// --- text: the HUD's glyphs (crisp at 1.0), scaled

fn hud(content: &str) -> String {
    content.chars().map(hud_char).collect()
}

fn bold(content: &str) -> String {
    content.chars().map(hud_bold_char).collect()
}

fn draw_text(ui: &mut UiFrame, x: f32, baseline: f32, glyphs: &str, color: [f32; 4], scale: f32) {
    let color = crate::palette::colour(color);
    if (scale - 1.0).abs() < 0.01 {
        ui.text(x, baseline, glyphs, color);
        return;
    }
    // the atlas's glyph offsets are from the baseline: scaled about it
    let (v, i) = draw::text_vertices_scaled(glyphs, x, baseline, color, ui.atlas, scale);
    if !v.is_empty() {
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::FontAtlas,
        });
    }
}

/// `content` in the HUD-size glyphs: plain chars and the atlas's bold ones (`bold_char`, rich text's bold words)
/// alike; draw it with [`glyphs`]
pub fn hud_glyphs(content: &str) -> String {
    content
        .chars()
        .map(|c| match c as u32 {
            u @ 0xF020..0xF07F => hud_bold_char(char::from_u32(u - 0xF000).unwrap_or(c)),
            _ => hud_char(c),
        })
        .collect()
}

/// Glyphs already mapped ([`hud_glyphs`]), their baseline at `baseline`
pub fn glyphs(ui: &mut UiFrame, x: f32, baseline: f32, glyphs: &str, color: [f32; 4], scale: f32) {
    draw_text(ui, x, baseline, glyphs, color, scale);
}

/// Plain text, its baseline at `baseline`
pub fn text(ui: &mut UiFrame, x: f32, baseline: f32, content: &str, color: [f32; 4], scale: f32) {
    draw_text(ui, x, baseline, &hud(content), color, scale);
}

pub fn text_bold(ui: &mut UiFrame, x: f32, baseline: f32, content: &str, color: [f32; 4], scale: f32) {
    draw_text(ui, x, baseline, &bold(content), color, scale);
}

/// White bold text with a dark outline, readable on the world (labels under medallions)
pub fn text_on_world(ui: &mut UiFrame, x: f32, baseline: f32, content: &str, alpha: f32) {
    ui.text_with_outline(
        x,
        baseline,
        &bold(content),
        [1.0, 1.0, 1.0, alpha],
        &TextOutline::cross(scaled(OUTLINE, alpha)),
    );
}

pub fn text_right(ui: &mut UiFrame, right: f32, baseline: f32, content: &str, color: [f32; 4], scale: f32) {
    let w = measure(ui, content, scale);
    text(ui, right - w, baseline, content, color, scale);
}

pub fn text_centered(ui: &mut UiFrame, centre: f32, baseline: f32, content: &str, color: [f32; 4], scale: f32) {
    let w = measure(ui, content, scale);
    text(ui, (centre - w / 2.0).floor(), baseline, content, color, scale);
}

pub fn measure(ui: &UiFrame, content: &str, scale: f32) -> f32 {
    ui.atlas.measure_text(&hud(content)) * scale
}

pub fn measure_bold(ui: &UiFrame, content: &str, scale: f32) -> f32 {
    ui.atlas.measure_text(&bold(content)) * scale
}

/// A line's height at `scale`
pub fn line(ui: &UiFrame, scale: f32) -> f32 {
    (ui.atlas.hud_line_height * scale).ceil()
}

/// The baseline of a line whose box starts at `top`
pub fn baseline(ui: &UiFrame, top: f32, scale: f32) -> f32 {
    (top + ui.atlas.hud_ascent * scale).round()
}

/// The baseline that centres one line in `r`
pub fn baseline_in(ui: &UiFrame, r: Rect, scale: f32) -> f32 {
    baseline(ui, r.y + ((r.h - line(ui, scale)) / 2.0).floor(), scale)
}

/// `content` cut with an ellipsis to fit `max` wide
pub fn fit(ui: &UiFrame, content: &str, max: f32, scale: f32) -> String {
    fit_with(content, max, |s| measure(ui, s, scale))
}

pub fn fit_bold(ui: &UiFrame, content: &str, max: f32, scale: f32) -> String {
    fit_with(content, max, |s| measure_bold(ui, s, scale))
}

fn fit_with(content: &str, max: f32, width: impl Fn(&str) -> f32) -> String {
    if width(content) <= max {
        return content.to_string();
    }
    let mut cut: String = content.to_string();
    while !cut.is_empty() && width(&format!("{cut}…")) > max {
        cut.pop();
    }
    format!("{}…", cut.trim_end())
}

/// `content` wrapped to lines no wider than `max` at `scale` (words kept whole where they fit); the lines are plain
/// text, to draw with `text` (the spaces are found before the HUD's glyphs replace them)
pub fn wrap(ui: &UiFrame, content: &str, max: f32, scale: f32) -> Vec<String> {
    let atlas = ui.atlas;
    draw::word_wrap(content, max / scale, |t| atlas.measure_text(&hud(t)), false)
}

/// [`wrap`] for text drawn with `text_bold` (its wider glyphs measured)
pub fn wrap_bold(ui: &UiFrame, content: &str, max: f32, scale: f32) -> Vec<String> {
    let atlas = ui.atlas;
    draw::word_wrap(content, max / scale, |t| atlas.measure_text(&bold(t)), false)
}

/// A round warm face with a gold ring (an item's or a skill's picture shown large)
pub fn medallion(ui: &mut UiFrame, r: Rect) {
    let radius = r.w.min(r.h) / 2.0;
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, scaled(SHADOW, 0.6)));
    push(ui, rounded_grad(r, radius, GOLD_LIGHT, GOLD));
    let f = inset(r, 2.0);
    push(ui, rounded_grad(f, radius - 2.0, FACE_TOP, rgba(240, 232, 212, 1.0)));
    let ring = inset(r, (r.w * 0.09).max(5.0));
    push(ui, rounded(ring, ring.w / 2.0, scaled(GOLD_LIGHT, 0.55)));
    push(ui, rounded_grad(inset(ring, 1.0), ring.w / 2.0 - 1.0, rgba(255, 253, 246, 1.0), rgba(246, 240, 226, 1.0)));
}

/// An on/off switch in `r` (its height the track's): blue with the knob right when on, glass when off
pub fn switch(ui: &mut UiFrame, r: Rect, on: bool) {
    let radius = r.h / 2.0;
    push(ui, rounded_grad(r, radius, GOLD_LIGHT, GOLD));
    let (top, bottom) = if on { (BLUE_TOP, BLUE_BOTTOM) } else { (rgba(236, 240, 247, 1.0), rgba(214, 222, 234, 1.0)) };
    push(ui, rounded_grad(inset(r, 1.5), radius - 1.5, top, bottom));
    let knob = r.h - 6.0;
    let kx = if on { r.x + r.w - 3.0 - knob } else { r.x + 3.0 };
    let k = Rect::new(kx, r.y + 3.0, knob, knob);
    push(ui, rounded(Rect::new(k.x, k.y + 1.5, k.w, k.h), knob / 2.0, scaled(SHADOW, 0.8)));
    push(ui, rounded_grad(k, knob / 2.0, WHITE, rgba(236, 240, 246, 1.0)));
}

/// A round glass button with a chevron (a list's scroll), (dx, dy) its direction; true when tapped
pub fn arrow(ui: &mut UiFrame, id: WidgetId, r: Rect, dx: f32, dy: f32) -> bool {
    arrow_enabled(ui, id, r, dx, dy, true)
}

/// [`arrow`], faint and taking no tap while `enabled` is false
pub fn arrow_enabled(ui: &mut UiFrame, id: WidgetId, r: Rect, dx: f32, dy: f32, enabled: bool) -> bool {
    let clicked = button_enabled(ui, id, r, "", Kind::Secondary, enabled);
    let ink = if enabled { INK } else { INK_FAINT };
    chevron(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, dx, dy, (r.h.min(r.w) * 0.36).floor(), ink);
    clicked
}

/// fx2 (rv2 F12): lists on a handheld's touch screen scroll by finger, so [`scroll_by`] draws no ▲▼ arrows there (a
/// thin bar instead); with a controller (its D-pad and stick) and on desktop (a mouse) the arrows stay
pub fn finger_lists(ui: &UiFrame) -> bool {
    crate::glass_sheet::glass_look() && !ui.ctx.pad_labels
}

/// fx2 (rv2 F12): the width a list leaves on its right for its scroll: the thin bar's on touch, an arrow's otherwise
pub fn list_gutter(ui: &UiFrame) -> f32 {
    if finger_lists(ui) { PANE_BAR } else { ui.touch_min().max(44.0).ceil() }
}

/// A list's scroll for `rows` of `total` shown in `area`: the wheel over it, and round arrows at the top and bottom
/// of a gutter `gutter` wide on its right while it is longer than shown (a page at a time); the offset kept in
/// range. Returns the offset
pub fn scroll(
    ui: &mut UiFrame,
    ids: (WidgetId, WidgetId),
    area: Rect,
    gutter: f32,
    (offset, rows, total): (usize, usize, usize),
) -> usize {
    scroll_by(ui, ids, area, gutter, (offset, rows, total), rows.saturating_sub(1).max(1))
}

/// fy2 (rv4 S3): a list's scroll with no arrows at all, by touch and by controller alike (the D-pad and the stick move
/// its pick): the wheel (a finger's drag) and a thin bar at the right edge; the gutter it needs is [`PANE_BAR`]
pub fn scroll_bar_only(ui: &mut UiFrame, area: Rect, (offset, rows, total): (usize, usize, usize)) -> usize {
    let max = total.saturating_sub(rows);
    let mut offset = offset.min(max);
    let wheel = ui.take_scroll(area);
    if wheel > 0.0 {
        offset = offset.saturating_sub(1);
    } else if wheel < 0.0 {
        offset = (offset + 1).min(max);
    }
    if total <= rows {
        return 0;
    }
    let offset = finger_drag(ui, area, (offset, rows, total));
    thin_bar(ui, area, (offset, rows, total))
}

/// d60e: a list's finger drag (one per screen at a time, keyed by the list's area)
#[derive(Default)]
struct ListDrag(Option<(f32, f32, usize, bool)>);
const LIST_DRAG_STATE: WidgetId = WidgetId(u32::MAX - 42);

/// d60e (playtest: Settings "I can't scroll ... I can't get down"): fx2 / fy2 took the lists' arrows away by touch for a
/// thin bar and "the finger's drag", but no drag reached a list (a finger is the left button, not the wheel). A finger
/// pressed in `area` and moved up or down scrolls it a row per row's height. Its tap waits for the lift (a press is a
/// click at once otherwise: a drag begun on a switch flipped it): lifted without moving past a small slop, the click
/// is given back on that frame, to the rows drawn after this call
fn finger_drag(ui: &mut UiFrame, area: Rect, (offset, rows, total): (usize, usize, usize)) -> usize {
    let max = total.saturating_sub(rows);
    let row_h = (area.h / rows.max(1) as f32).max(1.0);
    let (mx, my, down, pressed) = (ui.ctx.mouse_x, ui.ctx.mouse_y, ui.ctx.mouse_down, ui.ctx.mouse_pressed);
    let inside = area.contains(mx, my) && ui.pointer_available();
    let key = area.x + area.w * 0.5 + area.y * 4096.0;
    let drag = ui.state.get_or_default::<ListDrag>(LIST_DRAG_STATE);
    let mut swallow = false;
    if pressed && inside {
        drag.0 = Some((key, my, offset, false));
        swallow = true;
    }
    let mut out = offset;
    let mut give_back = false;
    if let Some((k, y0, from, moved)) = &mut drag.0
        && *k == key
    {
        if (my - *y0).abs() > (row_h * 0.25).max(8.0) {
            *moved = true;
        }
        if *moved {
            let rows_moved = ((*y0 - my) / row_h).round() as isize;
            out = from.saturating_add_signed(rows_moved).min(max);
        }
        if !down {
            give_back = !*moved;
            drag.0 = None;
        }
    }
    if swallow {
        ui.ctx.mouse_clicked = false;
    } else if give_back {
        ui.ctx.mouse_clicked = true;
    }
    out
}

/// fx2 (rv2 F12): the thin bar at a list's right edge with the thumb where the list is
fn thin_bar(ui: &mut UiFrame, area: Rect, (offset, rows, total): (usize, usize, usize)) -> usize {
    let max = total.saturating_sub(rows);
    let track = Rect::new(area.x + area.w - 5.0, area.y + 2.0, 4.0, (area.h - 4.0).max(0.0));
    push(ui, rounded(track, 2.0, rgba(70, 92, 128, 0.18)));
    let thumb_h = (track.h * rows as f32 / total as f32).max(14.0).min(track.h);
    let thumb_y = track.y + (track.h - thumb_h) * offset as f32 / max.max(1) as f32;
    push(ui, rounded(Rect::new(track.x, thumb_y, track.w, thumb_h), 2.0, INK_FAINT));
    offset
}

/// [`scroll`] whose arrows move `step` rows a tap (kg: a pick list's one row, as the wheel)
pub fn scroll_by(
    ui: &mut UiFrame,
    ids: (WidgetId, WidgetId),
    area: Rect,
    gutter: f32,
    (offset, rows, total): (usize, usize, usize),
    step: usize,
) -> usize {
    let max = total.saturating_sub(rows);
    let mut offset = offset.min(max);
    let wheel = ui.take_scroll(area);
    if wheel > 0.0 {
        offset = offset.saturating_sub(1);
    } else if wheel < 0.0 {
        offset = (offset + 1).min(max);
    }
    if total <= rows {
        return 0;
    }
    if finger_lists(ui) {
        let offset = finger_drag(ui, area, (offset, rows, total));
        return thin_bar(ui, area, (offset, rows, total));
    }
    let up = Rect::new(area.x + area.w - gutter, area.y, gutter, gutter);
    let down = Rect::new(up.x, area.y + area.h - gutter, gutter, gutter);
    let page = step.max(1);
    if arrow_enabled(ui, ids.0, up, 0.0, -1.0, offset > 0) {
        offset = offset.saturating_sub(page);
    }
    if arrow_enabled(ui, ids.1, down, 0.0, 1.0, offset < max) {
        offset = (offset + page).min(max);
    }
    let track = Rect::new(up.x + gutter / 2.0 - 2.0, up.y + gutter + 6.0, 4.0, (down.y - up.y - gutter - 12.0).max(0.0));
    if track.h > 8.0 {
        push(ui, rounded(track, 2.0, rgba(70, 92, 128, 0.22)));
        let thumb_h = (track.h * rows as f32 / total as f32).max(12.0);
        let thumb_y = track.y + (track.h - thumb_h) * offset as f32 / max.max(1) as f32;
        push(ui, rounded(Rect::new(track.x, thumb_y, track.w, thumb_h), 2.0, INK_FAINT));
    }
    offset
}

/// hb: [`scroll`] for a text pane (a description, a letter): the controller's right stick scrolls it a line at a time
/// too while it is the topmost pane ([`crate::glass_sheet::stick_lines`])
pub fn text_scroll(ui: &mut UiFrame, ids: (WidgetId, WidgetId), area: Rect, gutter: f32, (offset, rows, total): (usize, usize, usize)) -> usize {
    let lines = crate::glass_sheet::stick_lines(ui, ids.0);
    let offset = stick_step(offset, lines, rows, total);
    scroll(ui, ids, area, gutter, (offset, rows, total))
}

/// ul (X10): a description pane's thin bar (no arrows): the room a pane leaves on its right for it
pub const PANE_BAR: f32 = 10.0;

/// ul: a finger pressed on a text pane: where (y) and the offset then
#[derive(Default)]
struct PaneDrag(Option<(f32, usize)>);

/// ul (X10): [`text_scroll`] for a description pane (an item's, a skill's, a quest's, a letter): no round arrows; while
/// longer than shown a thin bar at its right edge (the thumb where it is), and a finger dragged up or down on it
/// scrolls it a line at a time, as the wheel and the controller's right stick do. Lists keep their arrows ([`scroll`]).
/// Target `ids.0` is the pane (for the scripts' swipe_target)
pub fn pane_scroll(ui: &mut UiFrame, ids: (WidgetId, WidgetId), area: Rect, (offset, rows, total): (usize, usize, usize)) -> usize {
    let lines = crate::glass_sheet::stick_lines(ui, ids.0);
    let max = total.saturating_sub(rows);
    let mut offset = stick_step(offset, lines, rows, total).min(max);
    let wheel = ui.take_scroll(area);
    if wheel > 0.0 {
        offset = offset.saturating_sub(1);
    } else if wheel < 0.0 {
        offset = (offset + 1).min(max);
    }
    if total <= rows {
        ui.state.get_or_default::<PaneDrag>(ids.0).0 = None;
        return 0;
    }
    ui.note_target(ids.0, area);
    // the finger: pressed on the pane, each line's height moved is a line the other way
    let line_h = (area.h / rows.max(1) as f32).max(1.0);
    let (mx, my, down, pressed) = (ui.ctx.mouse_x, ui.ctx.mouse_y, ui.ctx.mouse_down, ui.ctx.mouse_pressed);
    let inside = area.contains(mx, my) && ui.pointer_available();
    let drag = ui.state.get_or_default::<PaneDrag>(ids.0);
    if pressed && inside {
        drag.0 = Some((my, offset));
    } else if !down {
        drag.0 = None;
    }
    if let Some((y0, from)) = drag.0
        && down
    {
        let moved = ((y0 - my) / line_h).round() as isize;
        offset = from.saturating_add_signed(moved).min(max);
    }
    let track = Rect::new(area.x + area.w - 5.0, area.y + 2.0, 4.0, (area.h - 4.0).max(0.0));
    push(ui, rounded(track, 2.0, rgba(70, 92, 128, 0.18)));
    let thumb_h = (track.h * rows as f32 / total as f32).max(14.0).min(track.h);
    let thumb_y = track.y + (track.h - thumb_h) * offset as f32 / max.max(1) as f32;
    push(ui, rounded(Rect::new(track.x, thumb_y, track.w, thumb_h), 2.0, INK_FAINT));
    offset
}

/// hb: `offset` moved `lines` (down positive), never above the first line nor past the last screenful
pub fn stick_step(offset: usize, lines: i32, rows: usize, total: usize) -> usize {
    let max = total.saturating_sub(rows);
    offset.min(max).saturating_add_signed(lines as isize).min(max)
}

/// Wrapped text (`lines`, from [`wrap`]) in `area` from line `offset`, as many as fit, with a thin bar on the right
/// while there are more than fit (ul: [`pane_scroll`]: a finger drags it, the wheel and the right stick scroll it);
/// returns the offset kept in range
pub fn scrolled_lines(
    ui: &mut UiFrame,
    ids: (WidgetId, WidgetId),
    area: Rect,
    lines: &[String],
    offset: usize,
    color: [f32; 4],
    scale: f32,
) -> usize {
    let lh = line(ui, scale);
    let fit = ((area.h / lh).floor() as usize).max(1);
    let offset = pane_scroll(ui, ids, area, (offset, fit, lines.len()));
    for (i, row) in lines.iter().skip(offset).take(fit).enumerate() {
        text(ui, area.x, baseline(ui, area.y + i as f32 * lh, scale), row, color, scale);
    }
    offset
}

/// `a` and `b` in one rect (a window's rect with the ✕ that overhangs its corner)
pub fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
}

/// st: [`scrolled_lines`] with a colour a line (an item's set: worn pieces lit, a complete set gold); the right stick
/// scrolls it too (hb's [`text_scroll`])
pub fn scrolled_tinted_lines(
    ui: &mut UiFrame,
    ids: (WidgetId, WidgetId),
    area: Rect,
    lines: &[(String, [f32; 4])],
    offset: usize,
    scale: f32,
) -> usize {
    let lh = line(ui, scale);
    let fit = ((area.h / lh).floor() as usize).max(1);
    let offset = pane_scroll(ui, ids, area, (offset, fit, lines.len()));
    for (i, (row, color)) in lines.iter().skip(offset).take(fit).enumerate() {
        text(ui, area.x, baseline(ui, area.y + i as f32 * lh, scale), row, *color, scale);
    }
    offset
}

#[cfg(test)]
mod field_tests {
    /// fx3 (N7): a glass field's caret and visible letters, measured with one font (10 a letter here)
    #[test]
    fn a_fields_caret_and_letters_are_measured_alike() {
        let w = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(super::caret_index("Novice", 0.0, w), 0);
        assert_eq!(super::caret_index("Novice", 6.0, w), 1, "past half the first letter");
        assert_eq!(super::caret_index("Novice", 26.0, w), 3);
        assert_eq!(super::caret_index("Novice", 400.0, w), 6);
        assert_eq!(super::field_scroll(60.0, 100.0), 0.0);
        assert_eq!(super::field_scroll(130.0, 100.0), 30.0);
        assert_eq!(super::visible_chars("Novice", 0.0, 100.0, w), (0, 6));
        // slid by 30: letters 3.. shown, ten fit
        assert_eq!(super::visible_chars("abcdefghijklm", 30.0, 100.0, w), (3, 13));
        assert_eq!(super::visible_chars("abcdefghijklm", 0.0, 55.0, w), (0, 5));
        assert_eq!(super::visible_chars("", 0.0, 55.0, w), (0, 0));
    }

    /// fx3 (N7): a tap in a glass field puts the caret where the UI font draws the letters; the text is drawn in
    /// the HUD's glyphs (not the input's atlas font) and stays inside the field
    #[test]
    fn a_tap_in_a_field_puts_the_caret_by_the_ui_font() {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::frame::WidgetId;
        use nostalre_ui::rect::Rect;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        use nostalre_ui::text_input::TextInput;
        let mut input = TextInput::new(23, false);
        input.text = "Friendly".into();
        input.cursor_pos = 8;
        let r = Rect::new(100.0, 100.0, 400.0, 44.0);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1125.0, 603.0);
        let x;
        {
            let ui = test_frame(&mut ctx, &mut state);
            x = r.x + super::FIELD_INSET + super::measure(&ui, "Frie", super::BODY) + 1.0;
        }
        ctx.mouse_x = x;
        ctx.mouse_y = r.y + r.h / 2.0;
        ctx.mouse_clicked = true;
        ctx.mouse_pressed = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let calls = ui.draw_calls.len();
        super::field(&mut ui, WidgetId(9100), r, &mut input);
        assert_eq!(input.cursor_pos, 4);
        for call in &ui.draw_calls[calls..] {
            for v in call.vertices.iter() {
                assert!(v.position[0] >= r.x - 0.5 && v.position[0] <= r.x + r.w + 0.5, "{:?}", v.position);
            }
        }
    }
}

// ---- fy3 (rv4 C1, C2): the interface's shared language ------------------------------------------------------------
//
// Two surfaces only:
// - **Own** (cream glass: [`panel`], [`sheet`], [`button`], [`medallion`]): what the player owns or presses: the
//   status card, the minimap, the slots, every sheet and dialog.
// - **Info** (navy glass: [`info_surface`]): transient information over the world: chat, loot lines, hints, the
//   armed skill, the target's tag, a banner's ribbon. Text on it is [`INFO_INK`] (white), soft lines
//   [`INFO_INK_SOFT`]; chat prefixes take the [`CHAT_*`](CHAT_PARTY) accents, not all kRO green.
//
// One pill ([`pill`]: a capsule with a gold hairline; tones [`Tone`]), one banner ([`banner_ribbon`] behind the
// title: navy fading at both ends between two gold hairlines), one icon treatment ([`icon_disc`]: the painted set's
// round navy medallion with a gold ring, the icon inside at 70%; kRO's art stays for items and skills).
// The HUD (track fy1) and the sheets (track fy2) draw their pills, banners and icons with these.

/// The info surface's glass (top, bottom), its gold hairline and its ink
pub const INFO_TOP: [f32; 4] = rgba(34, 50, 92, 0.84);
pub const INFO_BOTTOM: [f32; 4] = rgba(18, 28, 60, 0.88);
pub const INFO_TRIM: [f32; 4] = rgba(240, 214, 150, 0.55);
pub const INFO_INK: [f32; 4] = rgba(252, 250, 244, 1.0);
pub const INFO_INK_SOFT: [f32; 4] = rgba(196, 208, 232, 1.0);
/// Chat's prefixes on the info surface (the line itself [`INFO_INK`])
pub const CHAT_PARTY: [f32; 4] = rgba(150, 220, 255, 1.0);
pub const CHAT_GUILD: [f32; 4] = rgba(170, 236, 150, 1.0);
pub const CHAT_WHISPER: [f32; 4] = rgba(255, 200, 120, 1.0);
pub const CHAT_SYSTEM: [f32; 4] = rgba(240, 214, 150, 1.0);
pub const CHAT_ALERT: [f32; 4] = rgba(255, 140, 120, 1.0);

/// The one pill's tones
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Navy glass, white text: information (a loot line, a hint, the armed skill)
    Info,
    /// The NPC's or a target's name: navy, opaque
    Name,
    /// Cream glass, dark text: something the player owns or presses
    Own,
    /// Warm gold, dark text: a tip, a reward
    Gold,
    /// Red, white text: a hostile target, a warning
    Alert,
}

impl Tone {
    /// (top, bottom) of the pill's face
    pub fn face(self) -> ([f32; 4], [f32; 4]) {
        match self {
            Self::Info => (INFO_TOP, INFO_BOTTOM),
            Self::Name => (NAVY_TOP, NAVY_BOTTOM),
            Self::Own => (FACE_TOP, rgba(232, 226, 210, 0.97)),
            Self::Gold => (rgba(255, 236, 178, 1.0), rgba(240, 200, 112, 1.0)),
            Self::Alert => (rgba(196, 70, 58, 0.92), rgba(138, 34, 30, 0.94)),
        }
    }

    pub fn ink(self) -> [f32; 4] {
        match self {
            Self::Own | Self::Gold => INK,
            Self::Info | Self::Name | Self::Alert => INFO_INK,
        }
    }

    /// The hairline: gold on the solid tones, fainter on the see-through info glass
    fn trim(self) -> ([f32; 4], [f32; 4]) {
        match self {
            Self::Info => (INFO_TRIM, scaled(INFO_TRIM, 0.6)),
            _ => (GOLD_LIGHT, GOLD),
        }
    }
}

/// The info surface: navy glass with a gold hairline, `alpha` of its strength (chat, loot, hints)
pub fn info_surface(ui: &mut UiFrame, r: Rect, radius: f32, alpha: f32) {
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, scaled(SHADOW, 0.6 * alpha)));
    push(ui, rounded_grad(r, radius, scaled(INFO_TRIM, alpha), scaled(INFO_TRIM, 0.6 * alpha)));
    push(ui, rounded_grad(inset(r, 1.0), (radius - 1.0).max(0.0), scaled(INFO_TOP, alpha), scaled(INFO_BOTTOM, alpha)));
}

/// The one pill's capsule in `tone` (no text): shadow, hairline, face
pub fn pill_surface(ui: &mut UiFrame, r: Rect, tone: Tone, alpha: f32) {
    let radius = (r.h / 2.0).floor();
    let (t0, t1) = tone.trim();
    let (f0, f1) = tone.face();
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, scaled(SHADOW, alpha)));
    push(ui, rounded_grad(r, radius, scaled(t0, alpha), scaled(t1, alpha)));
    push(ui, rounded_grad(inset(r, 1.5), radius - 1.5, scaled(f0, alpha), scaled(f1, alpha)));
}

/// The one pill's height for text at `scale`
pub fn pill_h(ui: &UiFrame, scale: f32) -> f32 {
    (line(ui, scale) + 12.0).floor()
}

/// The one pill: `label` bold at `scale` in a capsule of `tone`, `r` wide (the label cut to fit), `alpha` faded
pub fn pill(ui: &mut UiFrame, r: Rect, label: &str, tone: Tone, scale: f32, alpha: f32) {
    pill_surface(ui, r, tone, alpha);
    let room = (r.w - 24.0).max(10.0);
    let label = fit_bold(ui, label, room, scale);
    let w = measure_bold(ui, &label, scale);
    text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), baseline_in(ui, r, scale), &label, scaled(tone.ink(), alpha), scale);
}

/// The one banner's ribbon behind a title in `r`: navy glass fading out at both ends between two gold hairlines
pub fn banner_ribbon(ui: &mut UiFrame, r: Rect, alpha: f32) {
    let steps = 24;
    let seg = r.w / steps as f32;
    for k in 0..steps {
        let f = (k as f32 + 0.5) / steps as f32;
        let fall = (1.0 - (2.0 * f - 1.0).abs()).powf(0.6);
        let x = r.x + k as f32 * seg;
        fill(ui, Rect::new(x, r.y, seg + 0.5, r.h), scaled(INFO_BOTTOM, alpha * fall * 0.9));
        fill(ui, Rect::new(x, r.y, seg + 0.5, 1.5), scaled(GOLD_LIGHT, alpha * fall));
        fill(ui, Rect::new(x, r.y + r.h - 1.5, seg + 0.5, 1.5), scaled(GOLD_LIGHT, alpha * fall));
    }
}

/// The one icon treatment (the painted set's): a round navy medallion with a gold ring, `icon` inside at 70%;
/// `dim` greys it (not available)
pub fn icon_disc(ui: &mut UiFrame, r: Rect, icon: Option<TextureRef>, dim: bool) {
    let a = if dim { 0.5 } else { 1.0 };
    let radius = r.w.min(r.h) / 2.0;
    push(ui, rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, scaled(SHADOW, 0.6 * a)));
    push(ui, rounded_grad(r, radius, scaled(GOLD_LIGHT, a), scaled(GOLD, a)));
    let f = inset(r, 2.0);
    push(ui, rounded_grad(f, radius - 2.0, scaled(NAVY_TOP, a), scaled(NAVY_BOTTOM, a)));
    push(ui, rounded(Rect::new(f.x + 3.0, f.y + 2.0, f.w - 6.0, (f.h * 0.45).floor()), radius - 4.0, [1.0, 1.0, 1.0, 0.14 * a]));
    if let Some(t) = icon {
        let side = (r.w.min(r.h) * 0.7).floor();
        image(ui, centred_in(r, side, side), t, [1.0, 1.0, 1.0, a]);
    }
}

/// art (rv4 C2): a painted medallion (`painted`, the HUD's set's style: its own blue face and gold rim) filling
/// `r` over a soft shadow; `dim` fades it
pub fn painted_icon(ui: &mut UiFrame, r: Rect, painted: &str, dim: bool) {
    let a = if dim { 0.5 } else { 1.0 };
    let radius = r.w.min(r.h) / 2.0;
    push(ui, rounded(Rect::new(r.x + 1.0, r.y + 2.5, r.w - 2.0, r.h - 2.0), radius, scaled(SHADOW, 0.5 * a)));
    image(ui, r, TextureRef::Named(painted.to_string().into()), [1.0, 1.0, 1.0, a]);
}

#[cfg(test)]
mod language_tests {
    use super::*;

    #[test]
    fn the_tones_read_on_their_faces() {
        // dark ink on the light faces, white on the dark ones
        for t in [Tone::Own, Tone::Gold] {
            assert_eq!(t.ink(), INK);
        }
        for t in [Tone::Info, Tone::Name, Tone::Alert] {
            assert_eq!(t.ink(), INFO_INK);
            let (top, _) = t.face();
            assert!(top[0] + top[1] + top[2] < 1.5, "{t:?} is dark");
        }
    }
}

#[cfg(test)]
mod finger_drag_tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// d60e: a finger dragged up a long list scrolls it, and its lift is no tap; a tap still taps, on the lift
    #[test]
    fn a_finger_drags_a_list_and_a_tap_waits_for_the_lift() {
        let area = Rect::new(0.0, 0.0, 400.0, 400.0); // 10 rows of 40
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut frame = |ctx: &mut UiContext, offset: usize| {
            let mut ui = test_frame(ctx, &mut state);
            ui.compute_hovered_window(&[]);
            let o = finger_drag(&mut ui, area, (offset, 10, 30));
            (o, ui.ctx.mouse_clicked)
        };
        // pressed on a row: no click yet
        (ctx.mouse_x, ctx.mouse_y, ctx.mouse_down, ctx.mouse_pressed, ctx.mouse_clicked) = (200.0, 300.0, true, true, true);
        assert_eq!(frame(&mut ctx, 0), (0, false));
        // moved up three rows: three rows on
        (ctx.mouse_y, ctx.mouse_pressed, ctx.mouse_clicked) = (180.0, false, false);
        assert_eq!(frame(&mut ctx, 0).0, 3);
        // lifted: still three on, and no click
        ctx.mouse_down = false;
        assert_eq!(frame(&mut ctx, 3), (3, false));
        // a tap: nothing on the press, the click on the lift
        (ctx.mouse_y, ctx.mouse_down, ctx.mouse_pressed, ctx.mouse_clicked) = (100.0, true, true, true);
        assert_eq!(frame(&mut ctx, 3), (3, false));
        (ctx.mouse_down, ctx.mouse_pressed, ctx.mouse_clicked) = (false, false, false);
        assert_eq!(frame(&mut ctx, 3), (3, true));
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// d60e (playtest: "if you play with a mouse ... the scroll wheel"): the wheel over a long list still scrolls it
    #[test]
    fn the_mouse_wheel_scrolls_a_list() {
        let area = Rect::new(0.0, 0.0, 400.0, 400.0);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        (ctx.mouse_x, ctx.mouse_y, ctx.scroll_delta) = (200.0, 200.0, -1.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.compute_hovered_window(&[]);
        assert_eq!(scroll_bar_only(&mut ui, area, (0, 10, 30)), 1, "wheel down: a row on");
        ui.ctx.scroll_delta = 1.0;
        assert_eq!(scroll_bar_only(&mut ui, area, (1, 10, 30)), 0, "wheel up: a row back");
    }
}
