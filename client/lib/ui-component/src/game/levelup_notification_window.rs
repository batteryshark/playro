use crate::Window;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const LEVELUP_NOTIFY_WINDOW_ID: WidgetId = WidgetId(2710);
const BASE_BTN_ID: WidgetId = WidgetId(2711);
const JOB_BTN_ID: WidgetId = WidgetId(2712);

const LV_UP_OFF: &str = nostalre_resources::ui::basic::LV_UP_OFF;
const LV_UP_ON: &str = nostalre_resources::ui::basic::LV_UP_ON;

const MARGIN: f32 = 0.0;
const BOTTOM_MARGIN: f32 = 8.0;
const DEFAULT_SIZE: (f32, f32) = (52.0, 20.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelUpClick {
    None,
    Base,
    Job,
}

pub struct LevelUpNotificationWindow {
    pub has_grf_textures: bool,
    show_base: bool,
    show_job: bool,
    icon_size: (f32, f32),
    /// iOS HUD: where its glass pills go (set each frame by the client from the HUD's layout); kRO's squares at the
    /// screen's bottom corners otherwise
    pub area: Option<Rect>,
    /// d20 (iOS HUD): the points left buy something (set by the client): a pill whose points cannot be spent waits
    pub stat_spendable: bool,
    pub skill_spendable: bool,
    /// ta: how wide the touch pills were drawn last (0: none), for the HUD to keep its target plate after them
    pub drawn_w: f32,
    /// fx1 (rv1 A7): the points waiting (set by the client): the status card's chips name them ("+15 Stats")
    pub stat_points: u32,
    pub skill_points: u32,
}

impl Default for LevelUpNotificationWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl LevelUpNotificationWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            show_base: false,
            show_job: false,
            icon_size: DEFAULT_SIZE,
            area: None,
            stat_spendable: true,
            skill_spendable: true,
            drawn_w: 0.0,
            stat_points: 0,
            skill_points: 0,
        }
    }

    pub fn notify_base_level_up(&mut self) {
        self.show_base = true;
    }

    pub fn notify_job_level_up(&mut self) {
        self.show_job = true;
    }

    fn draw_icon(&self, ui: &mut UiFrame, rect: Rect, hovered: bool) {
        let path = if hovered { LV_UP_ON } else { LV_UP_OFF };
        let (v, idx) = draw::quad_vertices(rect.x, rect.y, rect.w, rect.h, [1.0, 1.0, 1.0, 1.0]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: idx.into(),
            texture: TextureRef::Named(path.into()),
        });
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> LevelUpClick {
        if nostalre_resources::platform::handheld()
            && let Some(area) = self.area
        {
            return self.build_touch(ui, area);
        }
        let (icon_w, icon_h) = self.icon_size;
        let y = ui.ctx.screen_height - icon_h - BOTTOM_MARGIN;
        let mut result = LevelUpClick::None;

        if self.show_job {
            let rect = Rect::new(MARGIN, y, icon_w, icon_h);
            if self.icon(ui, JOB_BTN_ID, rect) {
                self.show_job = false;
                result = LevelUpClick::Job;
            }
        }

        if self.show_base {
            let rect = Rect::new(ui.ctx.screen_width - icon_w - MARGIN, y, icon_w, icon_h);
            if self.icon(ui, BASE_BTN_ID, rect) {
                self.show_base = false;
                result = LevelUpClick::Base;
            }
        }

        result
    }

    /// iOS HUD (d13): glass pills stacked in `area` (under the target's plate, left of the map), the stat points'
    /// first; each opens the menu's screen for them, as kRO's squares do. hg: the client builds them with the HUD,
    /// before the windows, so a window over them covers them
    fn build_touch(&mut self, ui: &mut UiFrame, area: Rect) -> LevelUpClick {
        use crate::glass;
        let h = ui.touch_min().max(44.0).ceil();
        // fx1 (rv1 A7): an area a line tall (the status card's bottom line) takes the small chips
        if area.h < h * 0.75 {
            return self.build_chips(ui, area);
        }
        let mut result = LevelUpClick::None;
        let mut y = area.y;
        // ta: an area one pill tall (beside the status card's "Lv") takes them side by side
        let row = area.h < 2.0 * h;
        let mut x = area.x;
        self.drawn_w = 0.0;
        for (show, id, label, click) in [
            (self.show_base && self.stat_spendable, BASE_BTN_ID, "+ Stats", LevelUpClick::Base),
            (self.show_job && self.skill_spendable, JOB_BTN_ID, "+ Skills", LevelUpClick::Job),
        ] {
            if !show {
                continue;
            }
            // ux: a compact chip (the pad HUD's "+ Stats"), not a pill the area's width
            let w = (glass::measure_bold(ui, label, glass::BODY) + 36.0).ceil().min(area.w);
            let r = Rect::new(x, y, w, h);
            // hg: drawn with the HUD, under the windows (a World Map opened over it covers it), and a tap on a window
            // over it is the window's
            let covered = ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y);
            if glass::button_scaled(ui, id, r, label, glass::Kind::Primary, true, glass::BODY) && !covered {
                result = click;
            }
            if row {
                x += w + 8.0;
                self.drawn_w = x - 8.0 - area.x;
            } else {
                y += h + 8.0;
                self.drawn_w = self.drawn_w.max(w);
            }
        }
        match result {
            LevelUpClick::Base => self.show_base = false,
            LevelUpClick::Job => self.show_job = false,
            LevelUpClick::None => {}
        }
        result
    }

    /// fx1 (rv1 A1, A7): the points to spend as small chips in `area` (the status card's bottom line): a gold "+15
    /// Stats", a blue "+3 Skills", while they buy something (the controller's badges' wording and count); a tap (on a
    /// target a touch tall round the chip) opens their screen. They take none of the target frame's room
    fn build_chips(&mut self, ui: &mut UiFrame, area: Rect) -> LevelUpClick {
        use crate::glass;
        self.drawn_w = 0.0;
        let scale = 0.86;
        let mut x = area.x;
        let mut result = LevelUpClick::None;
        let touch = ui.touch_min().max(44.0);
        for (n, show, id, what, colour, click) in [
            (self.stat_points, self.stat_spendable, BASE_BTN_ID, "Stats", glass::rgba(214, 150, 36, 1.0), LevelUpClick::Base),
            (self.skill_points, self.skill_spendable, JOB_BTN_ID, "Skills", glass::rgba(52, 120, 214, 1.0), LevelUpClick::Job),
        ] {
            if n == 0 || !show {
                continue;
            }
            let label = chip_label(n, what);
            let w = (glass::measure_bold(ui, &label, scale) + 14.0).ceil();
            if x + w > area.x + area.w {
                break;
            }
            let r = Rect::new(x, area.y, w, area.h);
            glass::push(ui, glass::rounded(r, area.h / 2.0, colour));
            glass::text_bold(ui, r.x + 7.0, glass::baseline_in(ui, r, scale), &label, glass::WHITE, scale);
            let target = Rect::new(r.x - 2.0, r.y + r.h / 2.0 - touch / 2.0, r.w + 4.0, touch);
            let covered = ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y);
            if ui.interact(id, target).clicked() && !covered {
                result = click;
            }
            x += w + 6.0;
            self.drawn_w = x - 6.0 - area.x;
        }
        result
    }

    /// Drawn in a popup layer so the icon stays clickable over any window it
    /// overlaps, and swallows the click instead of sharing it with that window.
    fn icon(&self, ui: &mut UiFrame, id: WidgetId, rect: Rect) -> bool {
        ui.begin_popup_layer(rect);
        let resp = ui.interact(id, rect);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        self.draw_icon(ui, rect, resp.hovered());
        ui.end_popup_layer();
        resp.clicked()
    }
}

/// fx1 (rv1 A7): a chip's words: "+15 Stats", "+1 Skill"
pub fn chip_label(n: u32, what: &str) -> String {
    let what = if n == 1 { what.trim_end_matches('s') } else { what };
    if n > 999 { format!("+999 {what}") } else { format!("+{n} {what}") }
}

impl Window for LevelUpNotificationWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(LV_UP_OFF) {
            self.icon_size = (w as f32, h as f32);
        }
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        vec![LV_UP_OFF, LV_UP_ON]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn the_chips_name_the_points_as_the_controller_does() {
        assert_eq!(chip_label(15, "Stats"), "+15 Stats");
        assert_eq!(chip_label(1, "Skills"), "+1 Skill");
        assert_eq!(chip_label(1, "Stats"), "+1 Stat");
        assert_eq!(chip_label(2000, "Stats"), "+999 Stats");
    }

    #[test]
    fn beside_the_card_the_two_pills_go_side_by_side() {
        // ta: the iOS HUD's area beside the status card is one pill tall: "+ Stats" then "+ Skills" in a row
        let mut win = LevelUpNotificationWindow::new();
        win.notify_base_level_up();
        win.notify_job_level_up();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1167.0, 603.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        assert_eq!(win.build_touch(&mut ui, Rect::new(400.0, 10.0, 500.0, 58.0)), LevelUpClick::None);
        let one = (crate::glass::measure_bold(&ui, "+ Stats", crate::glass::BODY) + 36.0).ceil();
        assert!(win.drawn_w > one + 8.0, "two across: {}", win.drawn_w);
        // a tall area (upright, under the map) stacks them: one pill wide
        win.build_touch(&mut ui, Rect::new(400.0, 10.0, 500.0, 200.0));
        assert!(win.drawn_w <= one.max((crate::glass::measure_bold(&ui, "+ Skills", crate::glass::BODY) + 36.0).ceil()) + 0.5);
    }

    #[test]
    fn clicking_base_icon_returns_base_and_dismisses() {
        let mut win = LevelUpNotificationWindow::new();
        win.notify_base_level_up();

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let (w, h) = DEFAULT_SIZE;
        ctx.mouse_x = 800.0 - w - MARGIN + w / 2.0;
        ctx.mouse_y = 600.0 - h - BOTTOM_MARGIN + h / 2.0;
        ctx.mouse_clicked = true;

        let mut ui = test_frame(&mut ctx, &mut state);
        assert_eq!(win.build(&mut ui), LevelUpClick::Base);
        assert_eq!(win.build(&mut ui), LevelUpClick::None);
    }

    #[test]
    fn job_icon_is_clickable_over_another_window() {
        const CHAT_ID: WidgetId = WidgetId(9000);
        const MINIMAP_ID: WidgetId = WidgetId(9001);
        let chat_rect = Rect::new(0.0, 400.0, 500.0, 200.0);
        let minimap_rect = Rect::new(700.0, 0.0, 100.0, 100.0);
        let z_order = [CHAT_ID, MINIMAP_ID];

        let mut win = LevelUpNotificationWindow::new();
        win.notify_job_level_up();

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let (w, h) = DEFAULT_SIZE;
        ctx.mouse_x = MARGIN + w / 2.0;
        ctx.mouse_y = 600.0 - h - BOTTOM_MARGIN + h / 2.0;

        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.compute_hovered_window(&z_order);
            ui.enter_window(CHAT_ID, chat_rect);
            ui.enter_window(MINIMAP_ID, minimap_rect);
            win.build(&mut ui);
        }

        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.compute_hovered_window(&z_order);
        assert_eq!(ui.hovered_window(), Some(CHAT_ID));
        ui.enter_window(CHAT_ID, chat_rect);
        ui.enter_window(MINIMAP_ID, minimap_rect);
        assert_eq!(win.build(&mut ui), LevelUpClick::Job);
    }
}

#[cfg(test)]
mod pill_tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// A tap on the "+ Stat points" pill, with or without a window (the World Map) over it
    fn tap_pill(window_over: bool) -> LevelUpClick {
        const SHEET: WidgetId = WidgetId(3900);
        let sheet = Rect::new(0.0, 0.0, 600.0, 400.0);
        let area = Rect::new(150.0, 100.0, 200.0, 200.0);
        let mut win = LevelUpNotificationWindow::new();
        win.notify_base_level_up();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        // ux: the chip is as wide as its label, at the area's left
        ctx.mouse_x = 170.0;
        ctx.mouse_y = 120.0;
        let z = if window_over { vec![SHEET] } else { Vec::new() };
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.compute_hovered_window(&z);
            win.build_touch(&mut ui, area);
            if window_over {
                ui.enter_window(SHEET, sheet);
            }
        }
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.compute_hovered_window(&z);
        win.build_touch(&mut ui, area)
    }

    #[test]
    fn the_stat_points_pill_opens_its_screen_but_not_through_a_window_over_it() {
        // hg (d57i): the pill drew over the World Map and took its taps
        assert_eq!(tap_pill(false), LevelUpClick::Base);
        assert_eq!(tap_pill(true), LevelUpClick::None);
    }
}
