//! fx3 (L1): the title screen, the game's front door: the login art (its bottom strip, kRO's publisher line, cut
//! off; filled, not stretched), the PlayRO logo, "Tap to start" / "Press Ⓐ to start" once the game is ready
//! ("Starting…" while the servers come up behind it), the build in small print at the bottom right. A tap, A or
//! Enter goes on; the screen behind fades in.
use nostalre_ui::draw::{self, DrawCall, TexturePath, TextureRef};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

use crate::glass;

/// How long the art fades off the screen behind after the start
pub const FADE_SECS: f32 = 0.45;
/// The share of the art's height cut off at its foot (the publisher's logo and copyright line)
const CROP_FOOT: f32 = 0.13;
/// The art's own shape (kRO's login pictures are 1024x768) once its foot is cut
const ART_ASPECT: f32 = 1024.0 / (768.0 * (1.0 - CROP_FOOT));

/// The art's texture coordinates to fill a `w` by `h` screen without stretching it (centred, the foot cut)
pub fn cover_uv(w: f32, h: f32) -> ([f32; 2], [f32; 2]) {
    let screen = w / h.max(1.0);
    let v_max = 1.0 - CROP_FOOT;
    if screen >= ART_ASPECT {
        // wider than the art: its top and foot cropped
        let seen = ART_ASPECT / screen * v_max;
        let top = (v_max - seen) / 2.0;
        ([0.0, top], [1.0, top + seen])
    } else {
        // taller (upright): its sides cropped
        let seen = screen / ART_ASPECT;
        let left = (1.0 - seen) / 2.0;
        ([left, 0.0], [left + seen, v_max])
    }
}

/// The art filling the screen at `alpha`, a soft dark band at the foot for the words
pub fn draw_art(ui: &mut UiFrame, art: Option<TexturePath>, alpha: f32) {
    // fy3 (rv4 C3): to the screen's edges (the words stay in the safe area)
    let f = ui.ctx.full_rect();
    match art {
        Some(name) => {
            let (uv0, uv1) = cover_uv(f.w, f.h);
            let (v, i) = draw::quad_vertices_uv(f.x, f.y, f.w, f.h, uv0, uv1, [1.0, 1.0, 1.0, alpha]);
            ui.draw_calls.push(DrawCall { vertices: v.into(), indices: i.into(), texture: TextureRef::Named(name) });
        }
        None => glass::push(
            ui,
            draw::rounded_rect_vgrad(f.x, f.y, f.w, f.h, 0.0, glass::rgba(30, 48, 96, alpha), glass::rgba(110, 160, 220, alpha)),
        ),
    }
}

/// The title this frame; true when the player started (a tap, A or Enter) while `ready`
pub fn build(ui: &mut UiFrame, art: Option<TexturePath>, ready: bool, small_print: &str) -> bool {
    let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
    draw_art(ui, art, 1.0);
    // the foot darkened for the words
    let f = ui.ctx.full_rect();
    glass::push(ui, draw::rounded_rect_vgrad(f.x, h * 0.55, f.w, f.y + f.h - h * 0.55, 0.0, [0.02, 0.04, 0.1, 0.0], [0.02, 0.04, 0.1, 0.7]));
    // the logo: the name large in the HUD's bold face, gold on a dark outline, and its line under it
    let upright = h > w * 1.15;
    let logo_scale = if upright { 4.2 } else { 5.0 };
    let logo = "PlayRO";
    let lw = glass::measure_bold(ui, logo, logo_scale);
    let logo_y = h * if upright { 0.62 } else { 0.58 };
    for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (2.0, 4.0)] {
        glass::text_bold(ui, ((w - lw) / 2.0 + dx).floor(), (logo_y + dy).floor(), logo, [0.03, 0.05, 0.12, 0.85], logo_scale);
    }
    glass::text_bold(ui, ((w - lw) / 2.0).floor(), logo_y.floor(), logo, glass::GOLD_LIGHT, logo_scale);
    let sub = "Ragnarok Online, your way";
    let sw = glass::measure(ui, sub, glass::BODY);
    glass::text(ui, ((w - sw) / 2.0).floor(), (logo_y + glass::line(ui, glass::BODY) + 10.0).floor(), sub, glass::WHITE, glass::BODY);
    // the call to start, pulsing softly once the game is ready
    let call = match (ready, ui.ctx.pad_labels) {
        (false, _) => "Starting…",
        (true, true) => "Press A to start",
        (true, false) => "Tap to start",
    };
    let pulse = if ready { 0.65 + 0.35 * (ui.elapsed_secs * 2.4).sin().abs() } else { 0.7 };
    let cw = glass::measure_bold(ui, call, glass::TITLE);
    let cy = (h * if upright { 0.8 } else { 0.84 }).floor();
    let pill = Rect::new(((w - cw) / 2.0 - 28.0).floor(), cy - glass::line(ui, glass::TITLE) * 0.78 - 10.0, cw + 56.0, glass::line(ui, glass::TITLE) + 18.0);
    glass::push(ui, glass::rounded(pill, (pill.h / 2.0).floor(), [0.02, 0.04, 0.1, 0.45 * pulse]));
    glass::text_bold(ui, ((w - cw) / 2.0).floor(), cy, call, [1.0, 1.0, 1.0, pulse], glass::TITLE);
    // the build, small, bottom right
    let pw = glass::measure(ui, small_print, 0.85);
    glass::text(ui, (w - pw - 18.0).floor(), (h - 14.0).floor(), small_print, [1.0, 1.0, 1.0, 0.7], 0.85);
    ready && (ui.ctx.mouse_clicked || ui.ctx.key_enter)
}

/// The fade off the title after the start: the art over the screen behind at the fade's alpha (`since`: seconds
/// since the start); false once it is gone
pub fn fade(ui: &mut UiFrame, art: Option<TexturePath>, since: f32) -> bool {
    let alpha = 1.0 - (since / FADE_SECS).clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return false;
    }
    draw_art(ui, art, alpha);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// The art fills any screen without stretching, its publisher strip never shown
    #[test]
    fn the_art_covers_the_screen_and_keeps_its_foot_cut() {
        for (w, h) in [(1125.0, 603.0), (603.0, 1240.0), (1280.0, 800.0), (800.0, 600.0)] {
            let (a, b) = cover_uv(w, h);
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && b[0] <= 1.0 && b[1] <= 1.0 - CROP_FOOT + 1e-4, "{w}x{h}: {a:?} {b:?}");
            // the shown part has the screen's shape (in the art's pixels)
            let shown = (b[0] - a[0]) * 1024.0 / ((b[1] - a[1]) * 768.0);
            assert!((shown - w / h).abs() < 0.01, "{w}x{h}: {shown}");
        }
    }

    /// A tap starts only once the game is ready; A (Enter) too
    #[test]
    fn a_tap_starts_once_ready() {
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(!build(&mut ui, None, false, "PlayRO dev"));
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(build(&mut ui, Some("bg.bmp".into()), true, "PlayRO dev"));
        let mut ctx = UiContext::new(603.0, 1240.0);
        ctx.key_enter = true;
        ctx.pad_labels = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(build(&mut ui, None, true, "PlayRO dev"));
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(fade(&mut ui, None, 0.1) && !fade(&mut ui, None, FADE_SECS + 0.01));
    }
}
