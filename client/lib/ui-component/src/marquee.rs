//! kg (playtest: "NPC name pills that are too long could just scroll. They come up, and after a second or so just
//! scroll"): a name too long for its pill shows its start for [`HOLD`] seconds, slides at [`SPEED`] to its end,
//! rests there [`HOLD`] seconds and starts over. A name that fits stays still. Settings › Comfort › Reduce motion
//! cuts it with an ellipsis instead.
//!
//! Cheap: the text is laid out as it always is; only its x moves, and the glyph quads outside the pill are
//! trimmed ([`clip_x`]). Each pill keeps when its text came up (keyed by its id), so a pill that comes up again,
//! or shows another name, starts from the start.

use nostalre_ui::frame::{UiFrame, WidgetId};

/// The pills that slide (their state's keys)
pub const TARGET_NAME_ID: WidgetId = WidgetId(15800);
pub const DECK_TARGET_ID: WidgetId = WidgetId(15801);
pub const DECK_NAME_ID: WidgetId = WidgetId(15802);
pub const PAD_PLATE_ID: WidgetId = WidgetId(15803);
pub const NPC_TAB_ID: WidgetId = WidgetId(15804);

/// Seconds the start (and the end) is held
pub const HOLD: f32 = 1.0;
/// The slide's speed, units a second
pub const SPEED: f32 = 36.0;
/// A pill not drawn for this long came up anew when drawn again
const GONE: f32 = 0.3;

/// How far (units) text `overflow` wider than its pill is slid, `t` seconds after it came up: 0 for the first
/// [`HOLD`], then at [`SPEED`] to `overflow`, held there [`HOLD`], and around again
pub fn offset(overflow: f32, t: f32) -> f32 {
    if overflow <= 0.5 {
        return 0.0;
    }
    let travel = overflow / SPEED;
    let t = t.max(0.0) % (HOLD + travel + HOLD);
    if t < HOLD {
        0.0
    } else if t < HOLD + travel {
        ((t - HOLD) * SPEED).min(overflow)
    } else {
        overflow
    }
}

/// When a pill's text came up and when it was last drawn
#[derive(Default, Clone)]
struct Shown {
    text: String,
    since: f32,
    last: f32,
}

/// What a pill does with text `text_w` wide in `max`
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// It fits: drawn as is
    Still,
    /// Drawn this far to the left, trimmed to the pill
    Slide(f32),
    /// Reduce motion: cut with an ellipsis
    Cut,
}

/// The pill `id`'s fit this frame for `text` (`text_w` wide) in `max`
pub fn fit(ui: &mut UiFrame, id: WidgetId, text: &str, text_w: f32, max: f32) -> Fit {
    if text_w <= max + 0.5 {
        return Fit::Still;
    }
    if ui.ctx.reduce_motion {
        return Fit::Cut;
    }
    let now = ui.elapsed_secs;
    let s = ui.state.get_or_default::<Shown>(id);
    if s.text != text || now - s.last > GONE || now < s.since {
        s.text = text.to_string();
        s.since = now;
    }
    s.last = now;
    Fit::Slide(offset(text_w - max, now - s.since))
}

/// Trims the glyph quads of the draw calls from `from` on to `left..right` (a quad wholly outside goes; one across
/// an edge is cut there, its texture with it)
pub fn clip_x(ui: &mut UiFrame, from: usize, left: f32, right: f32) {
    for call in ui.draw_calls.iter_mut().skip(from) {
        for q in call.vertices.chunks_exact_mut(4) {
            let (x0, x1) = (q[0].position[0], q[1].position[0]);
            let (u0, u1) = (q[0].tex_coord[0], q[1].tex_coord[0]);
            if x1 <= left || x0 >= right || x1 <= x0 {
                for v in q.iter_mut() {
                    v.position[0] = left;
                    v.color[3] = 0.0;
                }
                continue;
            }
            let at = |x: f32| u0 + (u1 - u0) * (x - x0) / (x1 - x0);
            let (nx0, nx1) = (x0.max(left), x1.min(right));
            let (nu0, nu1) = (at(nx0), at(nx1));
            for (i, v) in q.iter_mut().enumerate() {
                // tl, tr, bl, br
                let right_side = i % 2 == 1;
                v.position[0] = if right_side { nx1 } else { nx0 };
                v.tex_coord[0] = if right_side { nu1 } else { nu0 };
            }
        }
    }
}

/// Glass text (bold or not) at `x` in a pill `max` wide: still, sliding, or cut (Reduce motion)
#[allow(clippy::too_many_arguments)]
pub fn glass_text(ui: &mut UiFrame, id: WidgetId, x: f32, baseline: f32, text: &str, max: f32, color: [f32; 4], scale: f32, bold: bool) {
    use crate::glass;
    let w = if bold { glass::measure_bold(ui, text, scale) } else { glass::measure(ui, text, scale) };
    let draw = |ui: &mut UiFrame, x: f32, t: &str| {
        if bold {
            glass::text_bold(ui, x, baseline, t, color, scale);
        } else {
            glass::text(ui, x, baseline, t, color, scale);
        }
    };
    match fit(ui, id, text, w, max) {
        Fit::Still => draw(ui, x, text),
        Fit::Cut => {
            let t = if bold { glass::fit_bold(ui, text, max, scale) } else { glass::fit(ui, text, max, scale) };
            draw(ui, x, &t);
        }
        Fit::Slide(off) => {
            let from = ui.draw_calls.len();
            draw(ui, (x - off).round(), text);
            clip_x(ui, from, x, x + max);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_holds_its_start_slides_to_its_end_holds_and_starts_over() {
        let over = 72.0; // two seconds of slide
        assert_eq!(offset(over, 0.0), 0.0);
        assert_eq!(offset(over, 0.9), 0.0);
        assert!((offset(over, 1.5) - 18.0).abs() < 0.01);
        assert!((offset(over, 2.0) - 36.0).abs() < 0.01);
        assert_eq!(offset(over, 3.2), over);
        assert_eq!(offset(over, 3.9), over);
        // around: the start again after 1 + 2 + 1 s
        assert_eq!(offset(over, 4.1), 0.0);
        // a name that fits never moves
        assert_eq!(offset(0.0, 2.0), 0.0);
        assert_eq!(offset(-10.0, 2.0), 0.0);
    }

    fn frame<'a>(ctx: &'a mut nostalre_ui::context::UiContext, state: &'a mut nostalre_ui::state::StateCache, t: f32) -> UiFrame<'a> {
        let mut ui = nostalre_ui::test_support::test_frame(ctx, state);
        ui.elapsed_secs = t;
        ui
    }

    #[test]
    fn each_pill_starts_from_the_start_when_it_comes_up_or_its_name_changes_and_reduce_motion_cuts() {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut state = StateCache::new();
        let id = NPC_TAB_ID;
        // fits: still
        assert_eq!(fit(&mut frame(&mut ctx, &mut state, 5.0), id, "Kafra", 40.0, 100.0), Fit::Still);
        // comes up at 10 s, drawn every frame
        let f = |ctx: &mut UiContext, state: &mut StateCache, t: f32, name: &str| fit(&mut frame(ctx, state, t), id, name, 172.0, 100.0);
        assert_eq!(f(&mut ctx, &mut state, 10.0, "Kafra Employee of Prontera"), Fit::Slide(0.0));
        let mut t = 10.0;
        while t < 11.5 {
            t += 0.1;
            f(&mut ctx, &mut state, t, "Kafra Employee of Prontera");
        }
        let Fit::Slide(o) = f(&mut ctx, &mut state, 11.6, "Kafra Employee of Prontera") else { panic!() };
        assert!(o > 15.0, "{o}");
        // another name in the same pill: from its start
        assert_eq!(f(&mut ctx, &mut state, 11.7, "Guide of the Prontera Culvert"), Fit::Slide(0.0));
        // gone a second, then up again: from its start
        assert_eq!(f(&mut ctx, &mut state, 13.0, "Guide of the Prontera Culvert"), Fit::Slide(0.0));
        ctx.reduce_motion = true;
        assert_eq!(f(&mut ctx, &mut state, 14.0, "Guide of the Prontera Culvert"), Fit::Cut);
    }

    #[test]
    fn the_quads_outside_the_pill_are_trimmed() {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut state = StateCache::new();
        let mut ui = frame(&mut ctx, &mut state, 0.0);
        let from = ui.draw_calls.len();
        crate::glass::text_bold(&mut ui, 40.0, 100.0, "A long name for a pill", [0.0, 0.0, 0.0, 1.0], 1.0);
        clip_x(&mut ui, from, 60.0, 120.0);
        for call in &ui.draw_calls[from..] {
            for v in call.vertices.iter().filter(|v| v.color[3] > 0.0) {
                assert!((60.0..=120.0).contains(&v.position[0]), "{:?}", v.position);
            }
        }
    }
}
