//! d18: controller button glyphs, drawn from shapes so they stay crisp at a phone's and a TV's scale. Xbox's by
//! default (coloured face buttons with white letters, dark shoulder and trigger caps, the D-pad's cross, View and
//! Menu); PlayStation's shapes when the controller is one (the client reads GCController's productCategory).
use crate::glass::{self, rgba};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadGlyph {
    A,
    B,
    X,
    Y,
    LB,
    RB,
    LT,
    RT,
    /// The D-pad with one arm lit, or none (`Dpad`)
    Up,
    Down,
    Left,
    Right,
    Dpad,
    LStick,
    RStick,
    /// The right stick pressed in
    R3,
    /// The left stick pressed in
    L3,
    View,
    Menu,
}

/// Whose glyphs: Xbox (the default) or PlayStation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadStyle {
    #[default]
    Xbox,
    PlayStation,
    /// d21: Nintendo Switch Pro / Joy-Con: letters by position (B bottom, A right, Y left, X top), grey caps
    Nintendo,
}

/// d21: the controller in hand (the client sets it each frame): every glyph is drawn its way
static STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// d21: Swap A/B: the bottom and right buttons trade roles, so A's glyph names the right button and B's the bottom
static SWAP_AB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// d21: the controller's style and whether A and B are swapped, for every glyph drawn after
pub fn set_controller(style: PadStyle, swap_ab: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    STYLE.store(style as u8, Relaxed);
    SWAP_AB.store(swap_ab, Relaxed);
}

fn current() -> (PadStyle, bool) {
    use std::sync::atomic::Ordering::Relaxed;
    let style = match STYLE.load(Relaxed) {
        1 => PadStyle::PlayStation,
        2 => PadStyle::Nintendo,
        _ => PadStyle::Xbox,
    };
    (style, SWAP_AB.load(Relaxed))
}

const CAP_TOP: [f32; 4] = rgba(78, 84, 100, 1.0);
const CAP_BOTTOM: [f32; 4] = rgba(32, 36, 46, 1.0);
const RIM: [f32; 4] = rgba(14, 16, 24, 0.9);
const LIGHT: [f32; 4] = rgba(250, 252, 255, 1.0);

fn a(c: [f32; 4], alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * alpha]
}

/// A face button's colours (top, bottom of its gradient) on Xbox
fn face_colours(g: PadGlyph) -> ([f32; 4], [f32; 4]) {
    match g {
        PadGlyph::A => (rgba(120, 206, 76, 1.0), rgba(52, 140, 34, 1.0)),
        PadGlyph::B => (rgba(246, 96, 86, 1.0), rgba(196, 36, 36, 1.0)),
        PadGlyph::X => (rgba(84, 156, 255, 1.0), rgba(20, 92, 214, 1.0)),
        _ => (rgba(255, 214, 72, 1.0), rgba(222, 156, 10, 1.0)),
    }
}

/// How wide `g` draws at `size` (its height): round ones are `size`, shoulder and trigger caps wider
pub fn width(g: PadGlyph, size: f32) -> f32 {
    match g {
        PadGlyph::LB | PadGlyph::RB | PadGlyph::LT | PadGlyph::RT => (size * 1.42).round(),
        _ => size,
    }
}

/// Text in the glyph: bold, white, sized to `h` (the letter's cap height, roughly)
fn label(ui: &mut UiFrame, cx: f32, cy: f32, h: f32, text: &str, color: [f32; 4]) {
    let scale = (h / (ui.atlas.hud_ascent.max(1.0) * 0.74)).max(0.4);
    let w = glass::measure_bold(ui, text, scale);
    let line = glass::line(ui, scale);
    let top = cy - line / 2.0;
    glass::text_bold(ui, (cx - w / 2.0).round(), glass::baseline(ui, top, scale), text, color, scale);
}

fn disc(ui: &mut UiFrame, r: Rect, top: [f32; 4], bottom: [f32; 4]) {
    glass::push(ui, glass::rounded_grad(r, r.w / 2.0, top, bottom));
}

/// Draws `g` centred on (cx, cy), `size` high, `alpha` of its strength; returns its width
pub fn draw(ui: &mut UiFrame, _style: PadStyle, g: PadGlyph, cx: f32, cy: f32, size: f32, alpha: f32) -> f32 {
    // d21: the role's physical button: A and B trade places when swapped (the glyph then names the button that does
    // it); the controller in hand's own look
    let (style, swap) = current();
    let g = match g {
        PadGlyph::A if swap => PadGlyph::B,
        PadGlyph::B if swap => PadGlyph::A,
        g => g,
    };
    let size = size.round();
    let w = width(g, size);
    let r = glass::centred(cx, cy, w, size);
    let shadow = Rect::new(r.x, r.y + (size * 0.06).max(1.0), r.w, r.h);
    match g {
        PadGlyph::A | PadGlyph::B | PadGlyph::X | PadGlyph::Y => {
            glass::push(ui, glass::rounded(shadow, size / 2.0, a(glass::SHADOW, alpha)));
            disc(ui, r, a(RIM, alpha), a(RIM, alpha));
            if style == PadStyle::PlayStation {
                let f = glass::inset(r, (size * 0.08).max(1.0));
                disc(ui, f, a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha));
                ps_shape(ui, g, cx, cy, size, alpha);
            } else if style == PadStyle::Nintendo {
                // the button in that position (GCController's buttonA is the bottom one): Nintendo prints B there
                let f = glass::inset(r, (size * 0.07).max(1.0));
                disc(ui, f, a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha));
                let letter = match g {
                    PadGlyph::A => "B",
                    PadGlyph::B => "A",
                    PadGlyph::X => "Y",
                    _ => "X",
                };
                label(ui, cx, cy, size * 0.5, letter, a(LIGHT, alpha));
            } else {
                let (top, bottom) = face_colours(g);
                let f = glass::inset(r, (size * 0.07).max(1.0));
                disc(ui, f, a(top, alpha), a(bottom, alpha));
                // a soft gloss on the upper half
                let gloss = Rect::new(f.x + f.w * 0.18, f.y + f.h * 0.08, f.w * 0.64, f.h * 0.4);
                glass::push(ui, glass::rounded(gloss, gloss.h / 2.0, [1.0, 1.0, 1.0, 0.18 * alpha]));
                let letter = match g {
                    PadGlyph::A => "A",
                    PadGlyph::B => "B",
                    PadGlyph::X => "X",
                    _ => "Y",
                };
                label(ui, cx, cy, size * 0.5, letter, a(LIGHT, alpha));
            }
        }
        PadGlyph::LB | PadGlyph::RB | PadGlyph::LT | PadGlyph::RT => {
            let trigger = matches!(g, PadGlyph::LT | PadGlyph::RT);
            let radius = if trigger { size * 0.3 } else { size / 2.0 };
            glass::push(ui, glass::rounded(shadow, radius, a(glass::SHADOW, alpha)));
            glass::push(ui, glass::rounded(r, radius, a(RIM, alpha)));
            let f = glass::inset(r, (size * 0.07).max(1.0));
            glass::push(ui, glass::rounded_grad(f, radius - 1.0, a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha)));
            if trigger {
                // a trigger's rounded top: a lighter band along it
                let band = Rect::new(f.x + 2.0, f.y + 1.0, f.w - 4.0, (f.h * 0.22).max(2.0));
                glass::push(ui, glass::rounded(band, band.h / 2.0, [1.0, 1.0, 1.0, 0.16 * alpha]));
            }
            let text = match (style, g) {
                (PadStyle::PlayStation, PadGlyph::LB) => "L1",
                (PadStyle::PlayStation, PadGlyph::RB) => "R1",
                (PadStyle::PlayStation, PadGlyph::LT) => "L2",
                (PadStyle::PlayStation, PadGlyph::RT) => "R2",
                (PadStyle::Nintendo, PadGlyph::LB) => "L",
                (PadStyle::Nintendo, PadGlyph::RB) => "R",
                (PadStyle::Nintendo, PadGlyph::LT) => "ZL",
                (PadStyle::Nintendo, PadGlyph::RT) => "ZR",
                (_, PadGlyph::LB) => "LB",
                (_, PadGlyph::RB) => "RB",
                (_, PadGlyph::LT) => "LT",
                _ => "RT",
            };
            label(ui, cx, cy + if trigger { size * 0.04 } else { 0.0 }, size * 0.42, text, a(LIGHT, alpha));
        }
        // fx1 (rv1 J2): a direction is a round badge with its arrow (▲ ▶ ▼ ◀), as the face buttons' badges: four
        // crosses each with one arm lit looked alike at the bar's size
        PadGlyph::Up | PadGlyph::Down | PadGlyph::Left | PadGlyph::Right => {
            glass::push(ui, glass::rounded(shadow, size / 2.0, a(glass::SHADOW, alpha)));
            disc(ui, r, a(RIM, alpha), a(RIM, alpha));
            disc(ui, glass::inset(r, (size * 0.07).max(1.0)), a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha));
            let (dx, dy) = match g {
                PadGlyph::Up => (0.0, -1.0),
                PadGlyph::Down => (0.0, 1.0),
                PadGlyph::Left => (-1.0, 0.0),
                _ => (1.0, 0.0),
            };
            let k = size * 0.26;
            let tip = [cx + dx * k, cy + dy * k];
            let base = [cx - dx * k * 0.75, cy - dy * k * 0.75];
            let (px, py) = (-dy * k, dx * k);
            let gold = a(rgba(255, 206, 84, 1.0), alpha);
            glass::push(ui, glass::triangle(tip, [base[0] + px, base[1] + py], [base[0] - px, base[1] - py], gold));
        }
        PadGlyph::Dpad => {
            let arm = (size * 0.36).round();
            let h = Rect::new(r.x, (cy - arm / 2.0).round(), size, arm);
            let v = Rect::new((cx - arm / 2.0).round(), r.y, arm, size);
            for bar in [h, v] {
                glass::push(ui, glass::rounded(Rect::new(bar.x, bar.y + 1.0, bar.w, bar.h), arm * 0.25, a(glass::SHADOW, alpha)));
                glass::push(ui, glass::rounded(bar, arm * 0.25, a(RIM, alpha)));
            }
            for bar in [glass::inset(h, 1.0), glass::inset(v, 1.0)] {
                glass::push(ui, glass::rounded_grad(bar, arm * 0.2, a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha)));
            }
            let lit = match g {
                PadGlyph::Up => Some((0.0, -1.0)),
                PadGlyph::Down => Some((0.0, 1.0)),
                PadGlyph::Left => Some((-1.0, 0.0)),
                PadGlyph::Right => Some((1.0, 0.0)),
                _ => None,
            };
            if let Some((dx, dy)) = lit {
                // the pressed arm lit gold over the cross
                let arm = (size * 0.36).round();
                let lit = if dx != 0.0 {
                    Rect::new(if dx > 0.0 { cx + arm / 2.0 } else { r.x + 1.0 }, (cy - arm / 2.0).round() + 1.0, size / 2.0 - arm / 2.0 - 1.0, arm - 2.0)
                } else {
                    Rect::new((cx - arm / 2.0).round() + 1.0, if dy > 0.0 { cy + arm / 2.0 } else { r.y + 1.0 }, arm - 2.0, size / 2.0 - arm / 2.0 - 1.0)
                };
                glass::push(ui, glass::rounded(lit, arm * 0.2, a(rgba(255, 206, 84, 1.0), alpha)));
            } else {
                for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                    let reach = size * 0.31;
                    glass::chevron(ui, cx + dx * reach, cy + dy * reach, dx, dy, size * 0.18, a(LIGHT, 0.7 * alpha));
                }
            }
        }
        PadGlyph::LStick | PadGlyph::RStick | PadGlyph::R3 | PadGlyph::L3 => {
            glass::push(ui, glass::rounded(shadow, size / 2.0, a(glass::SHADOW, alpha)));
            disc(ui, r, a(RIM, alpha), a(RIM, alpha));
            disc(ui, glass::inset(r, (size * 0.07).max(1.0)), a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha));
            // the stick's concave top: a lighter ring inside
            let top = glass::inset(r, size * 0.2);
            glass::push(ui, glass::rounded(top, top.w / 2.0, [1.0, 1.0, 1.0, 0.14 * alpha]));
            let text = match g {
                PadGlyph::LStick => "L",
                PadGlyph::RStick => "R",
                PadGlyph::L3 => "L3",
                _ => "R3",
            };
            label(ui, cx, cy, size * if matches!(g, PadGlyph::R3 | PadGlyph::L3) { 0.38 } else { 0.46 }, text, a(LIGHT, alpha));
        }
        PadGlyph::View | PadGlyph::Menu => {
            glass::push(ui, glass::rounded(shadow, size / 2.0, a(glass::SHADOW, alpha)));
            disc(ui, r, a(RIM, alpha), a(RIM, alpha));
            disc(ui, glass::inset(r, (size * 0.07).max(1.0)), a(CAP_TOP, alpha), a(CAP_BOTTOM, alpha));
            let t = (size * 0.075).max(1.2);
            if g == PadGlyph::Menu {
                // three bars
                let bw = size * 0.44;
                for i in -1..=1 {
                    let y = cy + i as f32 * size * 0.15;
                    glass::fill(ui, Rect::new((cx - bw / 2.0).round(), (y - t / 2.0).round(), bw.round(), t.ceil()), a(LIGHT, alpha));
                }
            } else {
                // two overlapping windows
                let s = size * 0.3;
                for (ox, oy) in [(-0.09, -0.09), (0.09, 0.09)] {
                    let x0 = cx + ox * size - s / 2.0;
                    let y0 = cy + oy * size - s / 2.0;
                    let c = a(LIGHT, alpha);
                    glass::push(ui, glass::line_mesh([x0, y0], [x0 + s, y0], t, c));
                    glass::push(ui, glass::line_mesh([x0 + s, y0], [x0 + s, y0 + s], t, c));
                    glass::push(ui, glass::line_mesh([x0 + s, y0 + s], [x0, y0 + s], t, c));
                    glass::push(ui, glass::line_mesh([x0, y0 + s], [x0, y0], t, c));
                }
            }
        }
    }
    w
}

/// PlayStation's face shapes: cross (A), circle (B), square (X), triangle (Y)
fn ps_shape(ui: &mut UiFrame, g: PadGlyph, cx: f32, cy: f32, size: f32, alpha: f32) {
    let t = (size * 0.09).max(1.5);
    let s = size * 0.2;
    match g {
        PadGlyph::A => {
            let c = a(rgba(128, 170, 255, 1.0), alpha);
            glass::push(ui, glass::line_mesh([cx - s, cy - s], [cx + s, cy + s], t, c));
            glass::push(ui, glass::line_mesh([cx + s, cy - s], [cx - s, cy + s], t, c));
        }
        PadGlyph::B => {
            let c = a(rgba(255, 102, 112, 1.0), alpha);
            let ring = glass::centred(cx, cy, 2.4 * s, 2.4 * s);
            glass::push(ui, glass::rounded(ring, ring.w / 2.0, c));
            let hole = glass::inset(ring, t);
            glass::push(ui, glass::rounded(hole, hole.w / 2.0, a(CAP_BOTTOM, alpha)));
        }
        PadGlyph::X => {
            let c = a(rgba(240, 130, 220, 1.0), alpha);
            let (x0, y0, x1, y1) = (cx - s, cy - s, cx + s, cy + s);
            for (p, q) in [([x0, y0], [x1, y0]), ([x1, y0], [x1, y1]), ([x1, y1], [x0, y1]), ([x0, y1], [x0, y0])] {
                glass::push(ui, glass::line_mesh(p, q, t, c));
            }
        }
        _ => {
            let c = a(rgba(96, 220, 170, 1.0), alpha);
            let (p, q, r) = ([cx, cy - s * 1.15], [cx + s * 1.1, cy + s * 0.8], [cx - s * 1.1, cy + s * 0.8]);
            for (u, v) in [(p, q), (q, r), (r, p)] {
                glass::push(ui, glass::line_mesh(u, v, t, c));
            }
        }
    }
}

/// A glyph and a label side by side, centred together in `r` (a dialog's button: "Ⓐ Next"); `color` the label's
pub fn button_label(ui: &mut UiFrame, style: PadStyle, g: PadGlyph, r: Rect, text: &str, color: [f32; 4], scale: f32) {
    let size = (r.h * 0.5).clamp(18.0, 30.0).round();
    let gw = width(g, size);
    let gap = (size * 0.35).round();
    // d25: the glyph and the label inside the button: the label a step or two smaller before it would spill over
    let scale = glass::fit_scale(ui, text, r.w - 20.0 - gw - gap, scale);
    let tw = glass::measure_bold(ui, text, scale);
    let x = (r.x + (r.w - gw - gap - tw) / 2.0).round();
    draw(ui, style, g, x + gw / 2.0, r.y + r.h / 2.0, size, 1.0);
    glass::text_bold(ui, x + gw + gap, glass::baseline_in(ui, r, scale), text, color, scale);
}

/// kg: how wide [`hint`] draws `glyphs` and `text`
pub fn hint_width(ui: &UiFrame, glyphs: &[PadGlyph], size: f32, text: &str, scale: f32) -> f32 {
    glyphs.iter().map(|&g| width(g, size) + 3.0).sum::<f32>() + 4.0 + glass::measure_bold(ui, text, scale)
}

/// A row of glyphs and a label, left-aligned from `x`, centred on `cy`; returns its right end
pub fn hint(ui: &mut UiFrame, style: PadStyle, glyphs: &[PadGlyph], x: f32, cy: f32, size: f32, text: &str, color: [f32; 4], scale: f32, alpha: f32) -> f32 {
    let mut at = x;
    for &g in glyphs {
        let w = width(g, size);
        draw(ui, style, g, at + w / 2.0, cy, size, alpha);
        at += w + 3.0;
    }
    at += 4.0;
    let line = glass::line(ui, scale);
    glass::text_bold(ui, at.round(), glass::baseline(ui, cy - line / 2.0, scale), text, a(color, alpha), scale);
    at + glass::measure_bold(ui, text, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_are_wider_than_round_buttons() {
        assert_eq!(width(PadGlyph::A, 24.0), 24.0);
        assert!(width(PadGlyph::RT, 24.0) > 24.0);
    }
}
