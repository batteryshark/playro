//! sx (d57m): the memorial dungeon's strip: the instance's name and its state ("Ready · enter within 4:12 · 3:59:10
//! left", "3:42:05 left" inside) in the upper middle, where "take me there"'s strip goes (under it when both show),
//! in that strip's look. The client feeds it from `nostalre_game::instance`. bw: a tap on it (touch) opens the
//! memorial dungeon's card (game/instance_card.rs: Destroy); a controller opens it from the menu's Dungeon tile.
use super::quest::TravelBanner;
use crate::glass as g;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// bw: the strip's tap
pub const INSTANCE_STRIP_ID: WidgetId = WidgetId(16950);

/// bw: the strip in `r` was tapped (touch; not through a window over it)
pub fn tapped(ui: &mut UiFrame, r: Rect) -> bool {
    !ui.ctx.pad_labels && ui.interact(INSTANCE_STRIP_ID, r).clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y)
}

const S: f32 = 0.82;

/// The strip's size for `b`, at most `max_w` wide
pub fn size(ui: &UiFrame, b: &TravelBanner, max_w: f32) -> (f32, f32) {
    let lh = g::line(ui, S);
    let dot = (lh * 0.9).floor();
    let text_w = g::measure_bold(ui, &b.title, S).max(g::measure(ui, &b.step, S));
    ((12.0 + dot + 10.0 + text_w + 14.0).min(max_w).ceil(), (2.0 * lh + 10.0).ceil())
}

/// Draws the strip in `r`
pub fn draw(ui: &mut UiFrame, b: &TravelBanner, r: Rect) {
    g::push(ui, g::rounded(r, 12.0, [0.02, 0.04, 0.1, 0.62]));
    g::push(ui, g::rounded(g::inset(r, 1.5), 10.5, g::rgba(180, 140, 255, 0.18)));
    let lh = g::line(ui, S);
    let dot = (lh * 0.9).floor();
    let x = r.x + 12.0;
    let cy = r.y + r.h / 2.0;
    // a violet gem: the memorial dungeon's
    g::push(ui, g::rounded(Rect::new(x, cy - dot / 2.0, dot, dot), dot * 0.3, g::rgba(186, 150, 255, 1.0)));
    let tx = x + dot + 10.0;
    let tw = (r.x + r.w - 10.0 - tx).max(20.0);
    let top = r.y + (r.h - 2.0 * lh) / 2.0;
    let title = g::fit(ui, &b.title, tw, S);
    g::text_bold(ui, tx, g::baseline(ui, top, S), &title, g::rgba(232, 214, 255, 1.0), S);
    let step = g::fit(ui, &b.step, tw, S);
    g::text(ui, tx, g::baseline(ui, top + lh, S), &step, g::rgba(220, 228, 242, 1.0), S);
}
