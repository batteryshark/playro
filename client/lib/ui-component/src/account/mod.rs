pub mod char_create_window;
pub mod char_select_window;
// fe: the game files missing
pub mod game_files;
pub mod login_server_list_window;
pub mod login_window;
pub mod remote_window;
pub mod server_list_window;
// fx3 (L1): the title screen
pub mod title;

use nostalre_ui::draw::{self, DrawCall, TexturePath, TextureRef};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

use crate::glass;

/// Draws a full-screen stretched background behind an account-flow screen. When
/// `texture` is `None` nothing is drawn and the renderer's clear color shows.
pub fn draw_background(ui: &mut UiFrame, texture: Option<TexturePath>) {
    let Some(name) = texture else {
        return;
    };
    // fx3 (L2): filled, not stretched, its foot (the publisher's strip) cut off, as the title shows it
    let (uv0, uv1) = title::cover_uv(ui.ctx.screen_width, ui.ctx.screen_height);
    let (verts, indices) = draw::quad_vertices_uv(
        0.0,
        0.0,
        ui.ctx.screen_width,
        ui.ctx.screen_height,
        uv0,
        uv1,
        [1.0, 1.0, 1.0, 1.0],
    );
    ui.draw_calls.push(DrawCall {
        vertices: verts.into(),
        indices: indices.into(),
        texture: TextureRef::Named(name),
    });
}

/// The account-flow screen while Ragnarok Solo's hub has already chosen the character: the background and a line
/// naming who is entering, in place of the login, server and character windows the client goes through by itself.
pub fn draw_entering(ui: &mut UiFrame, texture: Option<TexturePath>, line: &str) {
    draw_background(ui, texture);
    let x = ((ui.ctx.screen_width - ui.atlas.measure_text(line)) / 2.0).max(0.0);
    let y = ui.ctx.screen_height * 0.85;
    ui.text_with_outline(
        x,
        y,
        line,
        [1.0, 1.0, 1.0, 1.0],
        &draw::TextOutline::cross([0.0, 0.0, 0.0, 0.85]),
    );
}

/// iOS: the account screens (character select, New Character) as glass sheets at the HUD's scale (design/concepts-v1),
/// not kRO's windows magnified: where the sheet and its ✕ go, and a control's least size (44 points)
pub(crate) struct GlassLayout {
    pub sheet: Rect,
    pub close: Rect,
    pub touch: f32,
}

/// The sheet as large as the menu's (`menu::frame::Sheet`): clear of the phone's rounded corners and its camera,
/// no wider than `max_w`
pub(crate) fn glass_layout(ui: &UiFrame, max_w: f32) -> GlassLayout {
    let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let touch = ui.touch_min().max(44.0).ceil();
    let overhang = (touch * 0.25).ceil();
    let side = (touch * 0.9).max(16.0) + overhang;
    let w = (sw - 2.0 * side).min(max_w).max(320.0).floor();
    let h = (sh - 16.0 - 2.0 * overhang).min(640.0).max(240.0).floor();
    let sheet = glass::centred(sw / 2.0, sh / 2.0, w, h);
    let close = glass::close_rect(sheet, touch);
    GlassLayout { sheet, close, touch }
}

/// Behind the account screens' sheets (they have no world to dim): a soft sky, deep blue at the top. fx3 (L2): see-
/// through, so the title's art (drawn under it) shows dimmed behind every account screen instead of a flat gradient
pub(crate) fn glass_backdrop(ui: &mut UiFrame) {
    // fy3 (rv4 C3): to the screen's edges
    let r = ui.ctx.full_rect();
    glass::push(
        ui,
        draw::rounded_rect_vgrad(r.x, r.y, r.w, r.h, 0.0, glass::rgba(30, 50, 104, 0.80), glass::rgba(96, 140, 204, 0.84)),
    );
}

/// fx3 (S2): a red pill for a destructive step (Delete), `progress` 0..1 of a hold drawn as a lighter fill sweeping
/// in from the left; `focused` adds the controller's ring. Returns the tap's response (hovered / clicked) so the
/// caller can time a hold
pub(crate) fn danger_button(
    ui: &mut UiFrame,
    id: nostalre_ui::frame::WidgetId,
    r: Rect,
    label: &str,
    progress: f32,
) -> nostalre_ui::frame::Response {
    let response = ui.interact(id, ui.touch_hit(r));
    let held = response.hovered() && ui.ctx.mouse_down;
    let radius = (r.h / 2.0).floor();
    glass::push(ui, glass::rounded(Rect::new(r.x, r.y + 2.0, r.w, r.h), radius, glass::SHADOW));
    glass::push(ui, glass::rounded_grad(r, radius, glass::rgba(236, 150, 140, 1.0), glass::rgba(150, 40, 36, 1.0)));
    let f = glass::inset(r, 1.5);
    let (top, bottom) = (glass::rgba(226, 84, 70, 1.0), glass::rgba(178, 38, 32, 1.0));
    let (top, bottom) = if held { (bottom, top) } else { (top, bottom) };
    glass::push(ui, glass::rounded_grad(f, radius - 1.5, top, bottom));
    if progress > 0.0 {
        let w = (f.w * progress.min(1.0)).max(f.h.min(f.w));
        glass::push(ui, glass::rounded(Rect::new(f.x, f.y, w, f.h), radius - 1.5, [1.0, 1.0, 1.0, 0.28]));
    }
    let scale = if r.h >= 44.0 { glass::TITLE } else { 1.0 };
    let scale = glass::fit_scale(ui, label, r.w - 16.0, scale);
    let w = glass::measure_bold(ui, label, scale);
    glass::text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), glass::baseline_in(ui, r, scale), label, glass::WHITE, scale);
    response
}

/// fx3: a small question sheet over an account screen (Quit game?, Delete character?): the veil, the sheet `w` by
/// `h` centred on `over`, its title; returns the sheet and its body
pub(crate) fn question_sheet(ui: &mut UiFrame, over: Rect, w: f32, h: f32, title: &str) -> (Rect, Rect) {
    glass::veil(ui);
    let w = w.min(over.w - 24.0).min(ui.ctx.screen_width - 24.0).max(260.0);
    let h = h.min(ui.ctx.screen_height - 12.0);
    let r = glass::centred(over.x + over.w / 2.0, over.y + over.h / 2.0, w, h);
    let body = glass::sheet(ui, r, title);
    (r, body)
}

/// A soft oval shadow on the floor under a character, centred on `(cx, y)`, `w` across
pub(crate) fn floor_shadow(ui: &mut UiFrame, cx: f32, y: f32, w: f32) {
    let h = (w * 0.28).floor();
    glass::push(ui, glass::rounded(glass::centred(cx, y, w, h), h / 2.0, glass::rgba(40, 52, 84, 0.22)));
    let w2 = (w * 0.6).floor();
    let h2 = (h * 0.6).floor();
    glass::push(ui, glass::rounded(glass::centred(cx, y, w2, h2), h2 / 2.0, glass::rgba(40, 52, 84, 0.18)));
}

#[cfg(test)]
mod tests {
    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn draw_background_pushes_fullscreen_quad_or_nothing() {
        let mut ctx = UiContext::new(1024.0, 768.0);
        let mut state = StateCache::new();

        let mut ui = test_frame(&mut ctx, &mut state);
        draw_background(&mut ui, None);
        assert!(ui.draw_calls.is_empty());

        let mut ui = test_frame(&mut ctx, &mut state);
        draw_background(&mut ui, Some("bg.bmp".into()));
        assert_eq!(ui.draw_calls.len(), 1);
        let call = &ui.draw_calls[0];
        match &call.texture {
            TextureRef::Named(n) => {
                assert_eq!(n, "bg.bmp");
                assert!(
                    matches!(n, std::borrow::Cow::Borrowed(_)),
                    "a constant name, not copied"
                );
            }
            _ => panic!("expected named texture"),
        }
        // a widget quad allocates nothing: vertices inline, indices the shared slice
        assert!(matches!(
            call.vertices,
            nostalre_renderer::Vertices::Quad(_)
        ));
        assert!(matches!(call.indices, std::borrow::Cow::Borrowed(_)));
        let xs: Vec<f32> = ui.draw_calls[0]
            .vertices
            .iter()
            .map(|v| v.position[0])
            .collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) >= 1024.0);
    }
}
