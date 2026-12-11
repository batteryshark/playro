//! cl (d57m): Settings › Comfort › Controls: the controller's layout drawn from the registry
//! (`nostalre_game::pad_layout`): a pad in the middle with every button's job beside it, the three sets, the wheel's
//! pages and the View chords under it.
use crate::glass;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_game::pad_layout::{self as layout, Layer, PadButton as P};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

fn glyph(b: P) -> PadGlyph {
    match b {
        P::A => PadGlyph::A,
        P::B => PadGlyph::B,
        P::X => PadGlyph::X,
        P::Y => PadGlyph::Y,
        P::LB => PadGlyph::LB,
        P::RB => PadGlyph::RB,
        P::LT => PadGlyph::LT,
        P::RT => PadGlyph::RT,
        P::L3 => PadGlyph::L3,
        P::R3 => PadGlyph::R3,
        P::Menu => PadGlyph::Menu,
        P::View => PadGlyph::View,
        P::Up => PadGlyph::Up,
        P::Right => PadGlyph::Right,
        P::Down => PadGlyph::Down,
        P::Left => PadGlyph::Left,
    }
}

/// The page in `area` (the Settings sheet's rows)
pub(super) fn draw(ui: &mut UiFrame, area: Rect) {
    let style = PadStyle::Xbox;
    let scale = 0.78;
    let lh = glass::line(ui, scale) + 4.0;
    let gs = 20.0;
    // the pad: a rounded body in the middle
    let body_w = (area.w * 0.22).clamp(170.0, 240.0);
    let body_h = (area.h * 0.5).clamp(110.0, 170.0);
    let cx = area.x + area.w / 2.0;
    let top = area.y + 8.0;
    let body = Rect::new((cx - body_w / 2.0).floor(), top + 2.0 * lh, body_w, body_h);
    glass::push(ui, glass::rounded(body, body_h * 0.4, [0.86, 0.89, 0.95, 1.0]));
    glass::push(ui, glass::rounded(glass::inset(body, 2.0), body_h * 0.4 - 2.0, [0.95, 0.96, 0.99, 1.0]));
    // where the buttons sit on it
    let at = |fx: f32, fy: f32| (body.x + body.w * fx, body.y + body.h * fy);
    let spots: [(P, (f32, f32)); 12] = [
        (P::LT, (body.x + body.w * 0.18, top + lh * 0.5)),
        (P::LB, (body.x + body.w * 0.2, top + lh * 1.5)),
        (P::RT, (body.x + body.w * 0.82, top + lh * 0.5)),
        (P::RB, (body.x + body.w * 0.8, top + lh * 1.5)),
        (P::L3, at(0.2, 0.32)),
        (P::View, at(0.42, 0.3)),
        (P::Menu, at(0.58, 0.3)),
        (P::Y, at(0.8, 0.2)),
        (P::X, at(0.72, 0.38)),
        (P::B, at(0.88, 0.38)),
        (P::A, at(0.8, 0.56)),
        (P::R3, at(0.66, 0.74)),
    ];
    for (b, (x, y)) in spots {
        pad_glyph::draw(ui, style, glyph(b), x, y, gs, 1.0);
    }
    let (dx, dy) = at(0.33, 0.66);
    pad_glyph::draw(ui, style, PadGlyph::Dpad, dx, dy, gs * 1.6, 1.0);
    // the jobs: the left hand's on the left, the right hand's on the right, each a row with its glyph
    let left: [(P, &str); 7] = [(P::LT, ""), (P::LB, ""), (P::L3, "Walk (left stick)"), (P::Up, ""), (P::Left, ""), (P::Down, ""), (P::View, "")];
    let right: [(P, &str); 8] = [(P::RT, ""), (P::RB, ""), (P::Y, ""), (P::X, ""), (P::B, ""), (P::A, ""), (P::R3, "Camera (right stick)"), (P::Menu, "")];
    let col_w = body.x - area.x - 16.0;
    // tw: every line wraps between words (an upright screen is narrow): each returns how many lines it took
    let row = |ui: &mut UiFrame, b: P, extra: &str, x: f32, y: f32, right_side: bool| -> usize {
        let mut text = match b {
            P::Up => "D-pad: slots 5-8 of the set (Up 5, Right 6, Down 7, Left 8)".to_string(),
            P::Left | P::Down => String::new(),
            _ => layout::describe(b),
        };
        if b == P::LT {
            text.push_str(" · with right stick: tilt");
        }
        if text.is_empty() {
            return 0;
        }
        let gw = pad_glyph::width(glyph(b), gs);
        let lines = wrap(&text, col_w - gs - 8.0, |t| glass::measure(ui, t, scale));
        let gx = if right_side { x + gw / 2.0 } else { x - gw / 2.0 };
        pad_glyph::draw(ui, style, glyph(b), gx, y + lh / 2.0, gs, 1.0);
        let mut ly = y;
        for (l, ink) in lines.iter().map(|l| (l.as_str(), glass::INK)).chain((!extra.is_empty()).then_some((extra, glass::INK_SOFT))) {
            let tw = glass::measure(ui, l, scale);
            let tx = if right_side { x + gw + 6.0 } else { x - gw - 6.0 - tw };
            glass::text(ui, tx, glass::baseline(ui, ly, scale), l, ink, scale);
            ly += lh;
        }
        lines.len() + usize::from(!extra.is_empty())
    };
    let mut y = top;
    for (b, extra) in left {
        let n = row(ui, b, extra, body.x - 10.0, y, false);
        // Left / Down share the D-pad's row (none of their own)
        y += lh * n as f32;
    }
    let left_end = y;
    let mut y = top;
    for (b, extra) in right {
        y += lh * row(ui, b, extra, body.x + body.w + 10.0, y, true) as f32;
    }
    // under it: the sets, the wheel, the View chords
    let mut y = (body.y + body.h + 12.0).max(top + 9.0 * lh).max(left_end).max(y);
    let line = |ui: &mut UiFrame, head: &str, text: &str, y: f32| -> f32 {
        let hw = glass::measure_bold(ui, head, scale);
        glass::text_bold(ui, area.x + 8.0, glass::baseline(ui, y, scale), head, glass::INK, scale);
        let x = area.x + 8.0 + hw + 8.0;
        let mut ly = y;
        for l in wrap(text, area.x + area.w - 16.0 - x, |t| glass::measure(ui, t, scale)) {
            glass::text(ui, x, glass::baseline(ui, ly, scale), &l, glass::INK_SOFT, scale);
            ly += lh;
        }
        ly
    };
    y = line(ui, "Sets", "X Y B RT and the D-pad are 8 slots: bare set 1, hold LT set 2, hold LT + LB set 3 (24 in all; slots 9-12 on the wheel's Items)", y);
    let pages: Vec<String> = nostalre_game::pad_wheel::entries(nostalre_game::pad_wheel::WheelMenu::Root, &Default::default())
        .into_iter()
        .map(|e| e.label)
        .collect();
    y = line(ui, "Hold View: wheel", &format!("{}. Right stick points, let go picks; A opens, B back, LB / RB pages", pages.join(", ")), y);
    let chords: Vec<String> = layout::layer_presses(Layer::View)
        .into_iter()
        .filter(|(_, a)| *a != layout::PadAction::LabMode)
        .map(|(b, a)| format!("{} {}", b.label(), a.label()))
        .collect();
    y = line(ui, "View +", &chords.join(", "), y);
    y = line(ui, "Hold timing", "every hold is 0.4 s (wheel, quest peek, breakdown, an empty slot's picker); LT let go sooner is a tap", y);
    // tw: touch, under the controller (no heading line of its own: the heads say it; a landscape page has no room)
    y += lh * 0.3;
    for (head, text) in TOUCH {
        y = line(ui, head, text, y);
    }
}

/// tw: `text` in lines no wider than `w` (by `measure`), split between words
fn wrap(text: &str, w: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if measure(&next) > w && !cur.is_empty() {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn touch_lines_wrap_between_words() {
        let m = |t: &str| t.len() as f32;
        assert_eq!(super::wrap("tap one, middle: back", 10.0, m), ["tap one,", "middle:", "back"]);
        assert_eq!(super::wrap("short", 10.0, m), ["short"]);
        for (_, text) in super::TOUCH {
            assert_eq!(super::wrap(text, 30.0, m).join(" "), text);
        }
    }
}

/// tw: the Controls page's touch lines: (what, how)
pub(super) const TOUCH: [(&str, &str); 2] = [
    ("Touch: hold Chat", "the wheel, its same pages. Slide to one and let go, or let go and tap one; middle: back, swipe: page"),
    ("Touch: hotbar", "the two dots by the ring: outer slots 5-8 / 9-12 · Set pill: sets 1-3 (upright: Set) · hold an empty slot: fill it"),
];
