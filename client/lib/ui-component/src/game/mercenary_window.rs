use crate::game::homun_window::{GaugeKind, bar};
use crate::helper::window_chrome::{
    GZE_BLUE_LEFT, TITLEBAR_TEX, draw_container, draw_hline, draw_sys_button, draw_titlebar,
    gauge_texture_paths, label_color, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::companion::{MercenaryState, aspd_display};
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const MERCENARY_WINDOW_ID: WidgetId = WidgetId(3000);
const CLOSE_BTN_ID: WidgetId = WidgetId(3001);
const DISMISS_BTN_ID: WidgetId = WidgetId(3002);
const SKILL_BTN_ID: WidgetId = WidgetId(3003);
// pE (handheld): the glass mercenary's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8460);
const G_ACTION_BASE: u32 = 8461; // 8461..8462

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;

const FIRED_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_FIRED,
    hover: nostalre_resources::ui::BTN_FIRED_A,
    pressed: nostalre_resources::ui::BTN_FIRED_B,
};
const SKILL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_SKILL,
    hover: nostalre_resources::ui::BTN_SKILL_A,
    pressed: nostalre_resources::ui::BTN_SKILL_B,
};

const WIN_W: f32 = 236.0;
const TITLE_H: f32 = 17.0;
const WIN_H: f32 = 190.0;
const PANEL_H: f32 = WIN_H - TITLE_H;
const LEFT_W: f32 = 88.0;
const PAD: f32 = 6.0;
const CELL_H: f32 = 21.0;
const BASELINE: f32 = 10.0;

const EXPIRE_COLOR: [f32; 4] = crate::helper::colors::RED;

pub struct MercenaryWindow {
    pub has_grf_textures: bool,
    visible: bool,
    bar_cap_w: f32,
    fired_size: (f32, f32),
    skill_size: (f32, f32),
    /// ul: the client has the mercenary's sprite: its head goes in the medallion (else the initial)
    live_face: bool,
    /// ul: where the head goes this frame: (draw call index, the medallion's face)
    face: Option<(usize, nostalre_ui::rect::Rect)>,
}

impl Default for MercenaryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl MercenaryWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            visible: false,
            bar_cap_w: 4.0,
            fired_size: (42.0, 20.0),
            skill_size: (42.0, 20.0),
            live_face: false,
            face: None,
        }
    }

    /// ul: whether the client can draw the mercenary's head (its sprite is loaded), set each frame
    pub fn set_live_face(&mut self, live: bool) {
        self.live_face = live;
    }

    /// ul: where the client draws the mercenary's head this frame (draw call index, the medallion's face)
    pub fn portrait_face(&self) -> Option<(usize, nostalre_ui::rect::Rect)> {
        self.face
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }
    pub fn is_visible(&self) -> bool {
        self.visible
    }
    pub fn set_visible(&mut self, value: bool) {
        self.visible = value;
    }

    fn build_body(&mut self, ui: &mut UiFrame, merc: Option<&MercenaryState>) -> Vec<GameEvent> {
        if !self.visible {
            return Vec::new();
        }
        let Some(merc) = merc else {
            return Vec::new();
        };
        if crate::glass_sheet::glass_look() {
            return self.build_glass(ui, merc);
        }
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let mut events = Vec::new();
        let tc = text_color(grf);
        let lc = label_color(grf);

        let win = ui.window_at(MERCENARY_WINDOW_ID, WIN_W, WIN_H, TITLE_H, 240.0, 140.0);
        let x = win.x;
        let y = win.y;
        ui.interact(MERCENARY_WINDOW_ID, Rect::new(x, y, WIN_W, WIN_H));

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        ui.text(x + 16.0, y + 13.0, "Mercenary Info", tc);

        let sys_w = 11.0;
        let close_rect = Rect::new(x + WIN_W - 3.0 - sys_w, y + 3.0, sys_w, sys_w);
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if close_resp.clicked() {
            self.visible = false;
        }
        draw_sys_button(
            ui,
            close_rect,
            (sys_w, sys_w),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );

        draw_container(ui, x, y + TITLE_H, WIN_W, PANEL_H, grf);

        // Left stat column (boxed cells).
        let stats = [
            ("Atk", merc.atk),
            ("Matk", merc.matk),
            ("Hit", merc.hit),
            ("Critical", merc.critical),
            ("Def", merc.def),
            ("Mdef", merc.mdef),
            ("Flee", merc.flee),
            ("Aspd", aspd_display(merc.aspd)),
        ];
        let cell_x = x + PAD;
        let cell_w = LEFT_W - PAD;
        let mut ly = y + TITLE_H + 2.0;
        for (label, value) in stats {
            let by = ly + BASELINE + 2.0;
            ui.text_bold(cell_x + 4.0, by, label, lc);
            ui.text_right(cell_x + cell_w - 4.0, by, &value.to_string(), tc);
            draw_hline(ui, cell_x, ly + CELL_H - 6.0, cell_w);
            ly += CELL_H;
        }

        // Right info panel.
        let rx = x + LEFT_W + PAD;
        let right_edge = x + WIN_W - PAD;
        let mut ry = y + TITLE_H + 4.0;

        ui.text(rx, ry + BASELINE, "Name", tc);
        ui.text_bold(rx + 34.0, ry + BASELINE, &merc.name, lc);
        ry += 20.0;

        ui.text(rx, ry + BASELINE, &format!("lvl {}", merc.level), tc);
        let (sw, sh) = self.skill_size;
        let (fw, fh) = self.fired_size;
        let skill_rect = Rect::new(right_edge - sw, ry, sw, sh);
        let dismiss_rect = Rect::new(right_edge - sw - 4.0 - fw, ry, fw, fh);
        if ui
            .button(DISMISS_BTN_ID, dismiss_rect, &FIRED_BTN, "Dismiss")
            .clicked()
        {
            events.push(GameEvent::RequestMercenaryCommand { command: 2 });
        }
        if ui
            .button(SKILL_BTN_ID, skill_rect, &SKILL_BTN, "Skill")
            .clicked()
        {
            events.push(GameEvent::ToggleMercenarySkillWindow);
        }
        ry += 24.0;

        let bar_w = right_edge - rx;
        ry = bar(
            ui,
            rx,
            ry,
            bar_w,
            "HP",
            merc.hp,
            merc.max_hp,
            GaugeKind::Hp,
            self.bar_cap_w,
            tc,
            lc,
            grf,
        );
        ry = bar(
            ui,
            rx,
            ry,
            bar_w,
            "SP",
            merc.sp,
            merc.max_sp,
            GaugeKind::Sp,
            self.bar_cap_w,
            tc,
            lc,
            grf,
        );
        ry += 6.0;

        ui.text(rx, ry + BASELINE, "Expiration", tc);
        ui.text(
            rx + 60.0,
            ry + BASELINE,
            &format_expire(merc.expire_date),
            EXPIRE_COLOR,
        );
        ry += 22.0;

        let mid = rx + (right_edge - rx) * 0.5;
        ui.text(rx, ry + BASELINE, "Loyalty", tc);
        ui.text(rx + 52.0, ry + BASELINE, &merc.faith.to_string(), tc);
        ui.text(mid + 8.0, ry + BASELINE, "Kill", tc);
        ry += 16.0;
        ui.text(rx, ry + BASELINE, "Summons", tc);
        ui.text(rx + 52.0, ry + BASELINE, &merc.calls.to_string(), tc);
        ui.text_right(right_edge, ry + BASELINE, &merc.kills.to_string(), tc);

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl MercenaryWindow {
    /// pE (handheld): the mercenary as a companion glass sheet (companion_glass.rs): name, level, HP and SP as
    /// bars, its numbers, loyalty, summons, kills and the contract's end; Dismiss, Skills (as kRO's buttons)
    fn build_glass(&mut self, ui: &mut UiFrame, merc: &MercenaryState) -> Vec<GameEvent> {
        use super::companion_glass::{Card, Gauge, Ids, sheet};
        let mut events = Vec::new();
        let ratio = |a: u32, b: u32| if b > 0 { a as f32 / b as f32 } else { 0.0 };
        let card = Card {
            window: MERCENARY_WINDOW_ID,
            title: "Mercenary",
            name: merc.name.clone(),
            level: format!("Lv {}", merc.level),
            picture: None,
            live_face: self.live_face,
            gauges: vec![
                Gauge { label: "HP", value: format!("{} / {}", merc.hp, merc.max_hp), ratio: ratio(merc.hp, merc.max_hp), alarm: true },
                Gauge { label: "SP", value: format!("{} / {}", merc.sp, merc.max_sp), ratio: ratio(merc.sp, merc.max_sp), alarm: false },
            ],
            stats: vec![
                // ul (audit): the names as Character spells them
                ("ATK", merc.atk.to_string()),
                ("MATK", merc.matk.to_string()),
                ("HIT", merc.hit.to_string()),
                ("CRIT", merc.critical.to_string()),
                ("DEF", merc.def.to_string()),
                ("MDEF", merc.mdef.to_string()),
                ("FLEE", merc.flee.to_string()),
                ("ASPD", aspd_display(merc.aspd).to_string()),
                ("Loyalty", merc.faith.to_string()),
                ("Summons · kills", format!("{} · {}", merc.calls, merc.kills)),
                ("Contract ends", format_expire(merc.expire_date)),
            ],
        };
        let ids = Ids { close: G_CLOSE_ID, name_field: WidgetId(G_ACTION_BASE + 2), name_button: WidgetId(G_ACTION_BASE + 3) };
        let actions = [(WidgetId(G_ACTION_BASE), "Dismiss", false, true), (WidgetId(G_ACTION_BASE + 1), "Skills", true, true)];
        let taps = sheet(ui, &card, &ids, None, &actions, "");
        self.face = taps.face;
        match taps.action {
            Some(0) => events.push(GameEvent::RequestMercenaryCommand { command: 2 }),
            Some(1) => events.push(GameEvent::ToggleMercenarySkillWindow),
            _ => {}
        }
        if taps.closed {
            self.visible = false;
        }
        events
    }
}

impl InGameWindow for MercenaryWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.visible
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.visible = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.face = None;
        self.build_body(ui, ctx.mercenary)
    }
}

impl Window for MercenaryWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, _)) = size_fn(GZE_BLUE_LEFT) {
            self.bar_cap_w = w as f32;
        }
        if let Some((w, h)) = size_fn(FIRED_BTN.normal) {
            self.fired_size = (w as f32, h as f32);
        }
        if let Some((w, h)) = size_fn(SKILL_BTN.normal) {
            self.skill_size = (w as f32, h as f32);
        }
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, WIN_H)
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            FIRED_BTN.normal,
            FIRED_BTN.hover,
            FIRED_BTN.pressed,
            SKILL_BTN.normal,
            SKILL_BTN.hover,
            SKILL_BTN.pressed,
        ];
        paths.extend(gauge_texture_paths());
        paths
    }
}

/// Formats a mercenary contract expiry (unix seconds, UTC) as `MM/DD HH:MM`.
fn format_expire(expire_date: i32) -> String {
    if expire_date <= 0 {
        return "-".to_string();
    }
    let secs = expire_date as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };

    format!("{month:02}/{day:02} {hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::format_expire;

    #[test]
    fn expire_date_formats_as_month_day_time() {
        // 2009-10-09 23:28:00 UTC
        assert_eq!(format_expire(1_255_130_880), "10/09 23:28");
        assert_eq!(format_expire(0), "-");
        assert_eq!(format_expire(-5), "-");
    }
}
