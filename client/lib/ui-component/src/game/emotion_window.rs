use crate::helper::window_chrome::{
    SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_sys_button,
    draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::emotion::EMOTION_TABLE;
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, EMOTION_ICON_PREFIX, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const EMOTION_WINDOW_ID: WidgetId = WidgetId(3500);
const CLOSE_BTN_ID: WidgetId = WidgetId(3501);
const CELL_BASE_ID: u32 = 3510;

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;

const COLS: usize = 6;
const CELL: f32 = 32.0;
const ICON_PAD: f32 = 3.0;
const PAD: f32 = 8.0;
const TITLE_H: f32 = 17.0;
const CLOSE_BTN_SIZE: f32 = 11.0;

fn grid_rows() -> usize {
    EMOTION_TABLE.len().div_ceil(COLS)
}
fn win_w() -> f32 {
    PAD * 2.0 + COLS as f32 * CELL
}
fn win_h() -> f32 {
    TITLE_H + PAD * 2.0 + grid_rows() as f32 * CELL
}

pub struct EmotionWindow {
    has_grf_textures: bool,
    open: bool,
    icon_sizes: Vec<Option<(f32, f32)>>,
    /// iOS: when the server takes the next emote (`EMOTE_GAP` after the last sent)
    ready_at: Option<std::time::Instant>,
    /// iOS: the panel's "wait" notice shows until then
    notice_until: Option<std::time::Instant>,
}

impl Default for EmotionWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl EmotionWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            open: false,
            icon_sizes: vec![None; EMOTION_TABLE.len()],
            ready_at: None,
            notice_until: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

impl Window for EmotionWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        for (i, entry) in EMOTION_TABLE.iter().enumerate() {
            self.icon_sizes[i] = size_fn(&format!("{EMOTION_ICON_PREFIX}{}", entry.sprite_action))
                .map(|(w, h)| (w as f32, h as f32));
        }
    }
    fn window_size(&self) -> (f32, f32) {
        (win_w(), win_h())
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        vec![
            TITLEBAR_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            // Sentinel: loading it registers every @emo/<action> icon at once.
            "@emo/0",
        ]
    }
}

/// iOS: Sit / Stand and the common emotes as a glass panel right of the HUD's rail (d12, TODO 10)
const SIT_BTN_ID: WidgetId = WidgetId(3502);
const TOUCH_COLS: usize = 6;
/// The panel's emotes in the order drawn, as indices into `EMOTION_TABLE` (a tile's widget id is
/// `CELL_BASE_ID` + its index, as on the desktop window): d12's first 18 plus both kisses, /omg and /gg (d13), in
/// four rows of six with Sit / Stand over the first row's first two cells
pub const TOUCH_EMOTES: [usize; 22] = [
    0, 1, 3, 4, // ! ? and the two hearts (lv, lv2)
    29, 30, 2, 5, 6, 7, // kis kis2 ho swt ic an
    8, 9, 10, 14, 16, 15, // ag $ ... thx sry wah
    17, 22, 28, 11, 12, 13, // heh omg gg rock scissors paper
];
/// The cells Sit / Stand takes at the grid's start
const SIT_CELLS: usize = 2;
/// The iOS HUD's stick top over the screen's bottom
const STICK_TOP: f32 = 190.0;

/// rAthena's emote flood rule (map/clif.cpp `clif_parse_Emotion`: `sd->emotionlasttime + 1 >= time(nullptr)`
/// refuses an emote and restarts the clock, in whole seconds, not configurable): one emote is taken only two
/// clock seconds after the last one sent, so the client waits this long between them (a little over two seconds)
pub const EMOTE_GAP: std::time::Duration = std::time::Duration::from_millis(2050);
/// How long the "wait" notice shows after a tap the client held back
const NOTICE: std::time::Duration = std::time::Duration::from_millis(1600);
pub const EMOTE_WAIT_TEXT: &str = "One emote every 2 seconds";

impl EmotionWindow {
    /// An emote is about to be sent at `now`: true when the server will take it (and the gap starts again), false
    /// while the last one's gap runs (the client holds it back and the panel says so)
    pub fn try_emote(&mut self, now: std::time::Instant) -> bool {
        if self.ready_at.is_some_and(|t| now < t) {
            self.notice_until = Some(now + NOTICE);
            return false;
        }
        self.ready_at = Some(now + EMOTE_GAP);
        true
    }

    fn build_touch(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        let now = std::time::Instant::now();
        let cooling = self.ready_at.is_some_and(|t| now < t);
        let notice = self.notice_until.is_some_and(|t| now < t);
        let mut events = Vec::new();
        let cell = ui.touch_min().max(58.0).ceil();
        let pad = 14.0;
        let header = glass::header_height(ui);
        let rows = (TOUCH_EMOTES.len() + SIT_CELLS).div_ceil(TOUCH_COLS) as f32;
        let w = 2.0 * pad + TOUCH_COLS as f32 * cell;
        let h = header + pad + rows * cell + pad;
        // right of the rail (over its handle), above the stick, left of the player in the screen's centre
        let x = 80.0_f32.min(ui.ctx.screen_width - w - 8.0).max(8.0);
        // and clear above the HUD's stick (hud/mobile.rs: its top is STICK_BOTTOM + 2 STICK_R = 190 over the
        // screen's bottom), rising over the status card on a short screen
        let y = 64.0_f32.min(ui.ctx.screen_height - STICK_TOP - 6.0 - h).max(8.0);
        let rect = Rect::new(x, y, w, h);
        ui.ensure_in_z_order(EMOTION_WINDOW_ID);
        ui.window_fixed(EMOTION_WINDOW_ID, w, h, x, y);
        ui.interact(EMOTION_WINDOW_ID, rect);
        let body = glass::sheet(ui, rect, "Emotes");
        let close = glass::close_rect(rect, ui.touch_min().max(44.0));
        let grid_y = body.y + pad;
        let cell_rect = |n: usize| {
            let (col, row) = ((n % TOUCH_COLS) as f32, (n / TOUCH_COLS) as f32);
            Rect::new(x + pad + col * cell, grid_y + row * cell, cell, cell)
        };
        let sit = glass::inset(
            Rect::new(x + pad, grid_y, SIT_CELLS as f32 * cell, cell),
            3.0,
        );
        if glass::button_scaled(ui, SIT_BTN_ID, sit, "Sit / Stand", glass::Kind::Primary, true, glass::BODY) {
            events.push(GameEvent::RunHotkeyAction {
                action: nostalre_game::keybinding::HotkeyAction::SitStand,
            });
        }
        for (n, &i) in TOUCH_EMOTES.iter().enumerate() {
            let entry = &EMOTION_TABLE[i];
            let r = cell_rect(n + SIT_CELLS);
            let resp = ui.interact(WidgetId(CELL_BASE_ID + i as u32), r);
            let held = !cooling && resp.hovered() && ui.ctx.mouse_down;
            glass::tile(ui, glass::inset(r, 3.0), held);
            let size = cell - 16.0;
            let (iw, ih) = match self.icon_sizes[i] {
                Some((tw, th)) if tw > 0.0 && th > 0.0 => {
                    let s = (size / tw).min(size / th);
                    (tw * s, th * s)
                }
                _ => (size, size),
            };
            // greyed while the server's gap runs: a tap then is held back (and says so) instead of lost
            let tint = if cooling { [0.55, 0.58, 0.64, 0.4] } else { [1.0; 4] };
            glass::image(
                ui,
                glass::centred_in(r, iw.floor(), ih.floor()),
                TextureRef::Named(format!("{EMOTION_ICON_PREFIX}{}", entry.sprite_action).into()),
                tint,
            );
            if resp.clicked() {
                events.push(GameEvent::RequestEmotion {
                    emote_type: entry.emote_type,
                });
            }
        }
        if notice {
            let tab_w = (glass::measure_bold(ui, EMOTE_WAIT_TEXT, 1.0) + 36.0).ceil();
            let tab_h = (glass::line(ui, 1.0) + 12.0).floor();
            let grid_mid = grid_y + rows * cell / 2.0;
            glass::name_tab(ui, (x + (w - tab_w) / 2.0).floor(), (grid_mid - tab_h / 2.0).floor(), EMOTE_WAIT_TEXT);
        }
        // the ✕ last: over the header's corner
        if glass::close(ui, CLOSE_BTN_ID, close) {
            self.close();
        }
        events
    }
}

impl InGameWindow for EmotionWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        if nostalre_resources::platform::handheld() {
            return self.build_touch(ui);
        }
        let mut events = Vec::new();

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);

        let (w, h) = (win_w(), win_h());
        let win = ui.window_at(EMOTION_WINDOW_ID, w, h, TITLE_H, 500.0, 200.0);
        let (x, y) = (win.x, win.y);
        ui.interact(EMOTION_WINDOW_ID, Rect::new(x, y, w, h));

        draw_titlebar(ui, x, y, w, TITLE_H, grf);
        ui.text(x + 16.0, y + TITLE_H - 3.0, "Emoticon", tc);

        let close_rect = Rect::new(
            x + w - CLOSE_BTN_SIZE - 3.0,
            y + (TITLE_H - CLOSE_BTN_SIZE) / 2.0,
            CLOSE_BTN_SIZE,
            CLOSE_BTN_SIZE,
        );
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        draw_sys_button(
            ui,
            close_rect,
            (CLOSE_BTN_SIZE, CLOSE_BTN_SIZE),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );
        if close_resp.clicked() {
            self.close();
            ui.has_grf_textures = prev_grf;
            return events;
        }

        let body_y = y + TITLE_H;
        draw_container(ui, x, body_y, w, h - TITLE_H, grf);

        let grid_x = x + PAD;
        let grid_y = body_y + PAD;
        for (i, entry) in EMOTION_TABLE.iter().enumerate() {
            let col = i % COLS;
            let row = i / COLS;
            let cell_x = grid_x + col as f32 * CELL;
            let cell_y = grid_y + row as f32 * CELL;
            let cell_rect = Rect::new(cell_x, cell_y, CELL, CELL);
            let resp = ui.interact(WidgetId(CELL_BASE_ID + i as u32), cell_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
                let (v, idx) =
                    draw::quad_vertices(cell_x, cell_y, CELL, CELL, [1.0, 1.0, 1.0, 0.25]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: idx.into(),
                    texture: TextureRef::White,
                });
                ui.tooltip(cell_x, cell_y, &format!("/{}", entry.command));
            }

            let box_size = CELL - ICON_PAD * 2.0;
            let (iw, ih) = match self.icon_sizes[i] {
                Some((tw, th)) if tw > 0.0 && th > 0.0 => {
                    let s = (box_size / tw).min(box_size / th).min(1.0);
                    (tw * s, th * s)
                }
                _ => (box_size, box_size),
            };
            let ix = cell_x + (CELL - iw) / 2.0;
            let iy = cell_y + (CELL - ih) / 2.0;
            let (v, idx) = draw::quad_vertices_uv(ix, iy, iw, ih, [0.0, 0.0], [1.0, 1.0], [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: idx.into(),
                texture: TextureRef::Named(
                    format!("{EMOTION_ICON_PREFIX}{}", entry.sprite_action).into(),
                ),
            });

            if resp.clicked() {
                events.push(GameEvent::RequestEmotion {
                    emote_type: entry.emote_type,
                });
            }
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_touch_panel_keeps_d12s_emotes_and_adds_the_kisses() {
        let commands: Vec<&str> = TOUCH_EMOTES.iter().map(|&i| EMOTION_TABLE[i].command).collect();
        for i in 0..18 {
            assert!(TOUCH_EMOTES.contains(&i), "d12's emote {} dropped", EMOTION_TABLE[i].command);
        }
        for c in ["kis", "kis2", "lv", "lv2"] {
            assert!(commands.contains(&c), "{c} missing");
        }
        let mut seen = TOUCH_EMOTES.to_vec();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), TOUCH_EMOTES.len(), "an emote twice");
        // the grid is full: four rows of six with Sit / Stand
        assert_eq!((TOUCH_EMOTES.len() + SIT_CELLS) % TOUCH_COLS, 0);
        // both kisses are the server's ET_CHUP (30) and ET_CHUPCHUP (31)
        assert_eq!(EMOTION_TABLE[29].emote_type, 30);
        assert_eq!(EMOTION_TABLE[30].emote_type, 31);
    }

    #[test]
    fn emotes_wait_the_servers_gap() {
        let mut w = EmotionWindow::new();
        let t = Instant::now();
        assert!(w.try_emote(t));
        assert!(!w.try_emote(t + Duration::from_millis(400)), "held back inside the gap");
        assert!(w.notice_until.is_some());
        // a held-back tap does not restart the gap (the server never saw it)
        assert!(w.try_emote(t + EMOTE_GAP));
        assert!(!w.try_emote(t + EMOTE_GAP + Duration::from_secs(1)));
        assert!(w.try_emote(t + EMOTE_GAP * 2));
    }
}
