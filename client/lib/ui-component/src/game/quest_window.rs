use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::helper::window_chrome::fill;
use crate::helper::window_chrome::{
    FOOTER_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_footer, draw_sys_button,
    draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::data_table::DataTable;
use nostalre_game::event::GameEvent;
use nostalre_game::quest::Quest;
use nostalre_game::quest::QuestLog;
use nostalre_ui::draw::{self, DrawCall, TexturePath, TextureRef, strip_color_codes, word_wrap};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// Default top, under the basic info window and its menu
const DEFAULT_Y: f32 = 240.0;
pub const QUEST_WINDOW_ID: WidgetId = WidgetId(3700);
const CLOSE_BTN_ID: WidgetId = WidgetId(3701);
const VIEW_BTN_ID: WidgetId = WidgetId(3702);
const FOOTER_CLOSE_BTN_ID: WidgetId = WidgetId(3703);
const TAB_BASE_ID: u32 = 3710;
const ROW_BASE_ID: u32 = 3720;
const LIST_SCROLL: ScrollbarIds = ScrollbarIds {
    up: WidgetId(3704),
    down: WidgetId(3705),
    thumb: WidgetId(3706),
};

/// iOS: the glass quest sheet's description arrows and its On/Off button
const DESC_SCROLL_UP_ID: WidgetId = WidgetId(3760);
const DESC_SCROLL_DOWN_ID: WidgetId = WidgetId(3761);
const ACTIVE_BTN_ID: WidgetId = WidgetId(3762);
/// d29: the picked quest's Track / Untrack (the HUD's quest tracker)
const TRACK_BTN_ID: WidgetId = WidgetId(3763);
/// fx3 (rv3 Q3): Go (walk to the quest's next step) and Show on map
const GO_BTN_ID: WidgetId = WidgetId(3764);
const MAP_BTN_ID: WidgetId = WidgetId(3765);

pub const QUEST_DETAIL_WINDOW_ID: WidgetId = WidgetId(3750);
const DETAIL_CLOSE_BTN_ID: WidgetId = WidgetId(3751);

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;
const TAB_QUE_TEX: [&str; 3] = [
    nostalre_resources::ui::basic::TAB_QUE_01,
    nostalre_resources::ui::basic::TAB_QUE_02,
    nostalre_resources::ui::basic::TAB_QUE_03,
];
const DETAIL_BG_TEX: &str = nostalre_resources::ui::basic::QUEST_WINDOW;

const VIEW_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_VIEW,
    hover: nostalre_resources::ui::BTN_VIEW_A,
    pressed: nostalre_resources::ui::BTN_VIEW_B,
};
const CLOSE_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CLOSE,
    hover: nostalre_resources::ui::BTN_CLOSE_A,
    pressed: nostalre_resources::ui::BTN_CLOSE_B,
};

const WIN_W: f32 = 280.0;
const WIN_H: f32 = 200.0;
const TITLE_H: f32 = 17.0;
const FOOTER_H: f32 = 24.0;
const CLOSE_BTN_SIZE: f32 = 11.0;
const TAB_STRIP_W: f32 = 20.0;
const TAB_STRIP_H: f32 = 94.0;
const TAB_COUNT: usize = 3;
const ROW_H: f32 = 36.0;
const ICON: f32 = 24.0;

const DETAIL_W: f32 = 350.0;
const DETAIL_H: f32 = 375.0;
const DETAIL_IMG_W: f32 = 90.0;
const DETAIL_IMG_H: f32 = 60.0;
const DESC_W: f32 = 300.0;

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const PANEL_BG: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BORDER: [f32; 4] = [0.761, 0.761, 0.761, 1.0];
const SELECTION_COLOR: [f32; 4] = [0.451, 0.62, 0.937, 1.0];
const TAB_BAR_BG: [f32; 4] = [0.71, 0.714, 0.71, 1.0];
const TAB_INACTIVE: [f32; 4] = [0.808, 0.808, 0.808, 1.0];
const TEXT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const LABEL_COLOR: [f32; 4] = [0.14, 0.20, 0.38, 1.0];

const TAB_LABELS: [&str; TAB_COUNT] = ["Active", "Hidden", "All"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuestTab {
    On = 0,
    Off = 1,
    All = 2,
}

impl QuestTab {
    fn from_index(i: usize) -> Self {
        match i {
            0 => Self::On,
            1 => Self::Off,
            _ => Self::All,
        }
    }

    fn matches(self, quest: &Quest) -> bool {
        match self {
            Self::On => quest.active,
            Self::Off => !quest.active,
            Self::All => true,
        }
    }
}

fn textured(ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32, path: impl Into<TexturePath>) {
    let (v, i) = draw::quad_vertices(x, y, w, h, WHITE);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::Named(path.into()),
    });
}

fn quest_title(data: &DataTable, id: u32) -> String {
    data.quest_display
        .as_ref()
        .map(|t| t.title(id))
        .unwrap_or_else(|| format!("Quest {id}"))
}

impl QuestWindow {
    /// fy2 (rv4 W7): the tracked quest in a line, "Getting started: Visit the Criatura Academy" (the menu's home)
    pub fn tracked_line(&self, data: &DataTable) -> Option<String> {
        let id = self.tracked?;
        let title = strip_color_codes(&quest_title(data, id));
        let step = self.step_now.as_ref().filter(|(q, _)| *q == id).map(|(_, s)| s.clone()).or_else(|| quest_step(data, id));
        Some(match step {
            Some(step) => format!("{title}: {step}"),
            None => title,
        })
    }
}

pub struct QuestWindow {
    open: bool,
    has_grf_textures: bool,
    tab: QuestTab,
    scroll: usize,
    selected: Option<u32>,
    pending_toggle: Option<(u32, bool)>,
    /// d29: the HUD tracker's quest (set by the client each frame) and a Track / Untrack pressed
    pub tracked: Option<u32>,
    pending_track: Option<Option<u32>>,
    pending_go: Option<QuestGo>,
    /// fx3 (rv3 Q3): set by the client each frame: the picked quest's Go cannot walk there, and why
    pub go_block: Option<(u32, String)>,
    /// fx3: set by the client each frame: the picked quest's curated step where it has one (the card's words,
    /// "Get Wood from Porings 1 / 2", not the quest db's "Collect Wood from Poring")
    pub step_now: Option<(u32, String)>,
    /// sx: opened at a quest (`open_quest_ui`): the list scrolls to it once
    reveal: bool,
    /// iOS: the picked quest's text wrapped for the glass pane (which quest, how wide) and its first line in sight
    touch_desc: Option<((u32, u32), Vec<String>, usize)>,
    /// iOS: the quests' icons and pictures the sheet drew, asked of the client once each (`take_wanted_textures`)
    asked: std::collections::HashSet<String>,
    wanted: Vec<String>,
    /// ta: drawn in the menu's frame (its Quests tab), in this rect: no sheet, veil or ✕ of its own; LT / RT turn
    /// its tabs (LB / RB are the menu's)
    pub embed: Option<Rect>,
}

impl Default for QuestWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl QuestWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            has_grf_textures: false,
            tab: QuestTab::On,
            scroll: 0,
            selected: None,
            pending_toggle: None,
            tracked: None,
            pending_track: None,
            pending_go: None,
            go_block: None,
            step_now: None,
            reveal: false,
            touch_desc: None,
            asked: std::collections::HashSet::new(),
            wanted: Vec::new(),
            embed: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// ta: the quests in the menu's frame at `r` (its Quests tab up), or out of it (None: closed if they were in it)
    pub fn embed_in(&mut self, r: Option<Rect>) {
        match r {
            Some(r) => {
                self.embed = Some(r);
                self.open = true;
            }
            None if self.embed.take().is_some() => self.open = false,
            None => {}
        }
    }

    /// ta: the open tab and how many, for the menu's controller paging
    pub fn tab_at(&self) -> (usize, usize) {
        (self.tab as usize, TAB_LABELS.len())
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// sx: ZC_UI_OPEN type 6 (`open_quest_ui`): the window open at `quest_id` (All, so a hidden one shows too; 0 or a
    /// quest not in the log: as it was)
    pub fn open_at(&mut self, quest_id: u32) {
        self.open = true;
        if quest_id != 0 {
            self.tab = QuestTab::All;
            self.selected = Some(quest_id);
            self.reveal = true;
        }
    }

    /// sx: the quest picked (tests, the client's log line)
    pub fn selected(&self) -> Option<u32> {
        self.selected
    }

    /// iOS: art the glass sheet drew that the client has not been asked to load yet
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    fn want(&mut self, path: &str) {
        if !path.is_empty() && self.asked.insert(path.to_string()) {
            self.wanted.push(path.to_string());
        }
    }

    fn tab_strip(&mut self, ui: &mut UiFrame, x: f32, y: f32, grf: bool) {
        if grf {
            textured(
                ui,
                x,
                y,
                TAB_STRIP_W,
                TAB_STRIP_H,
                TAB_QUE_TEX[self.tab as usize],
            );
        } else {
            fill(ui, x, y, TAB_STRIP_W, TAB_STRIP_H, TAB_BAR_BG);
        }
        let tab_h = TAB_STRIP_H / TAB_COUNT as f32;
        for i in 0..TAB_COUNT {
            let ty = y + i as f32 * tab_h;
            let rect = Rect::new(x, ty, TAB_STRIP_W, tab_h);
            let selected = self.tab as usize == i;
            if !grf {
                fill(
                    ui,
                    x + 1.0,
                    ty + 1.0,
                    TAB_STRIP_W - 2.0,
                    tab_h - 2.0,
                    if selected { WHITE } else { TAB_INACTIVE },
                );
                ui.text(x + 2.0, ty + tab_h / 2.0 + 4.0, TAB_LABELS[i], TEXT);
            }
            let resp = ui.interact(WidgetId(TAB_BASE_ID + i as u32), rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() && !selected {
                self.tab = QuestTab::from_index(i);
                self.scroll = 0;
            }
        }
    }

    fn list_panel(
        &mut self,
        ui: &mut UiFrame,
        quest_log: &QuestLog,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        data: &DataTable,
    ) {
        fill(ui, x, y, w, h, PANEL_BG);

        let ids: Vec<u32> = quest_log
            .quests
            .iter()
            .filter(|q| self.tab.matches(q))
            .map(|q| q.id)
            .collect();

        let visible = (h / ROW_H).max(1.0) as usize;
        let max_scroll = ids.len().saturating_sub(visible);
        let has_bar = max_scroll > 0;
        let bar_w = if has_bar { SCROLLBAR_W } else { 0.0 };
        if has_bar {
            let content_rect = Rect::new(x, y, w, h);
            self.scroll = scrollbar::scrollbar(
                ui,
                LIST_SCROLL,
                self.scroll,
                visible,
                max_scroll,
                content_rect,
                x + w - SCROLLBAR_W,
                y,
                h,
            );
        } else {
            self.scroll = 0;
        }

        for row in 0..visible {
            let Some(&id) = ids.get(self.scroll + row) else {
                break;
            };
            let row_y = y + row as f32 * ROW_H;
            let row_rect = Rect::new(x, row_y, w - bar_w, ROW_H);
            if self.selected == Some(id) {
                fill(
                    ui,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    SELECTION_COLOR,
                );
            }
            fill(ui, x, row_y + ROW_H - 1.0, w - bar_w, 1.0, BORDER);

            let icon_y = row_y + (ROW_H - ICON) / 2.0;
            let icon = data
                .quest_display
                .as_ref()
                .map(|t| t.icon_texture(id))
                .unwrap_or_default();
            if self.has_grf_textures && !icon.is_empty() {
                textured(ui, x + 4.0, icon_y, ICON, ICON, icon);
            } else {
                fill(ui, x + 4.0, icon_y, ICON, ICON, TAB_INACTIVE);
            }

            let title = quest_title(data, id);
            ui.text(
                x + 4.0 + ICON + 6.0,
                row_y + ROW_H / 2.0 + 4.0,
                &title,
                TEXT,
            );

            let resp = ui.interact(WidgetId(ROW_BASE_ID + row as u32), row_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() {
                self.selected = Some(id);
            }
            if resp.right_clicked() {
                self.selected = Some(id);
                let active = quest_log
                    .quests
                    .iter()
                    .find(|q| q.id == id)
                    .map(|q| q.active)
                    .unwrap_or(false);
                self.pending_toggle = Some((id, !active));
            }
        }
    }
}

impl Window for QuestWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, WIN_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            TAB_QUE_TEX[0],
            TAB_QUE_TEX[1],
            TAB_QUE_TEX[2],
            VIEW_BTN.normal,
            VIEW_BTN.hover,
            VIEW_BTN.pressed,
            CLOSE_BTN.normal,
            CLOSE_BTN.hover,
            CLOSE_BTN.pressed,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths
    }
}

impl InGameWindow for QuestWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        // ta: in the menu's frame Escape (B) is the menu's
        self.open && self.embed.is_none()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let data = ctx.data;
        let quest_log = ctx.quest_log;
        if !self.open {
            return Vec::new();
        }
        if let Some(sel) = self.selected
            && !quest_log.quests.iter().any(|q| q.id == sel)
        {
            self.selected = None;
        }
        if nostalre_resources::platform::handheld() {
            return self.build_touch(ui, ctx);
        }
        let mut events = Vec::new();
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);
        self.pending_toggle = None;

        let win = ui.window_at(QUEST_WINDOW_ID, WIN_W, WIN_H, TITLE_H, 0.0, DEFAULT_Y);
        let (x, y) = (win.x, win.y);
        ui.interact(QUEST_WINDOW_ID, Rect::new(x, y, WIN_W, WIN_H));

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        ui.text(x + 16.0, y + TITLE_H - 3.0, "Quest List", tc);

        let close_rect = Rect::new(
            x + WIN_W - CLOSE_BTN_SIZE - 3.0,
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
            self.open = false;
            ui.has_grf_textures = prev_grf;
            return events;
        }

        let body_y = y + TITLE_H;
        let body_h = WIN_H - TITLE_H - FOOTER_H;
        self.tab_strip(ui, x, body_y, grf);
        let list_x = x + TAB_STRIP_W;
        let list_w = WIN_W - TAB_STRIP_W;
        self.list_panel(ui, quest_log, list_x, body_y, list_w, body_h, data);
        fill(ui, x + TAB_STRIP_W, body_y, 1.0, body_h, BORDER);

        let footer_y = y + WIN_H - FOOTER_H;
        draw_footer(ui, x, footer_y, WIN_W, FOOTER_H, grf);
        let view_rect = Rect::new(x + 6.0, footer_y + 2.0, 42.0, 20.0);
        if ui
            .button(VIEW_BTN_ID, view_rect, &VIEW_BTN, "View")
            .clicked()
        {
            if let Some(id) = self.selected {
                events.push(GameEvent::OpenQuestDetail { quest_id: id });
            }
        }
        let close2_rect = Rect::new(x + WIN_W - 48.0, footer_y + 2.0, 42.0, 20.0);
        if ui
            .button(FOOTER_CLOSE_BTN_ID, close2_rect, &CLOSE_BTN, "Close")
            .clicked()
        {
            self.open = false;
            ui.has_grf_textures = prev_grf;
            return events;
        }

        if let Some((quest_id, active)) = self.pending_toggle.take() {
            events.push(GameEvent::RequestToggleQuestActive { quest_id, active });
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl QuestWindow {
    /// iOS: the quests as one glass sheet in the screen's middle, at the HUD's scale (not magnified): On, Off and All
    /// as tabs over the list of quests (large rows with their icons), the picked quest on a warm pane at the right
    /// (its picture, title, time left, summary, description and what to hunt) with a button that turns it on or
    /// off, the round ✕ (3703, the old footer Close) on the corner. The window's rect takes in the ✕, so a tap
    /// on it never reaches the HUD under it.
    fn build_touch(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        let data = ctx.data;
        let quest_log = ctx.quest_log;
        let mut events = Vec::new();
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let touch = ui.touch_min().max(44.0).ceil();
        let overhang = (touch * 0.25).ceil();
        // ta: in the menu's frame (its Quests tab) the menu's content is the sheet: no veil, title or ✕ of ours
        let embedded = self.embed;
        let (rect, x_rect, body, pad) = if let Some(r) = embedded {
            let sheet = crate::glass_sheet::embedded(ui, QUEST_WINDOW_ID, r);
            (sheet.rect, sheet.x_rect, sheet.rect, 0.0)
        } else {
            let w = (sw - 2.0 * (touch + overhang)).min(980.0).floor();
            let h = (sh - 16.0 - 2.0 * overhang).min(560.0).floor();
            let rect = glass::centred(sw / 2.0, sh / 2.0, w, h);
            let x_rect = glass::close_rect(rect, touch);
            let window = glass::union(rect, ui.touch_hit(x_rect));
            // the HUD under it dimmed: the sheet is the one thing to read
            glass::veil(ui);
            ui.ensure_in_z_order_with(QUEST_WINDOW_ID, nostalre_ui::frame::WindowOrder::Foreground);
            ui.window_fixed(QUEST_WINDOW_ID, window.w, window.h, window.x, window.y);
            ui.interact(QUEST_WINDOW_ID, window);
            let body = glass::sheet(ui, rect, "Quests");
            // fy2 (rv4 S1): a full sheet: the HUD waits under it
            crate::glass_sheet::cover_screen();
            (rect, x_rect, body, 16.0)
        };
        let w = rect.w;
        let gap = 14.0;
        let top = body.y + pad;
        // hb: a controller's hint bar along the sheet's foot (sp's look); LB / RB turn the tabs (as the other glass
        // sheets with tabs), R3 on a quest turns it on or off (its right click)
        let bottom = {
            use crate::pad_glyph::PadGlyph as G;
            if embedded.is_some() {
                // ta: in the menu its one hint row says ours (LT / RT "Pages": LB / RB are the menu's Tabs)
                crate::glass_sheet::set_embedded_hints(vec![(vec![G::LT, G::RT], "Pages"), (vec![G::RStick], "Scroll"), (vec![G::R3], "Hide / Show")]);
                rect.y + rect.h
            } else {
                let hints: [(&[G], &str); 4] = [(&[G::LB, G::RB], "Tabs"), (&[G::RStick], "Scroll"), (&[G::A], "Choose"), (&[G::R3], "Hide / Show")];
                crate::glass_sheet::foot_bar(ui, rect.x + pad, rect.y + rect.h - pad, w - 2.0 * pad, &hints, 2)
            }
        };
        // ta: in the menu's frame LT / RT (PageUp / PageDown) turn them, as the menu's screens' own tabs
        let step = if embedded.is_some() {
            use nostalre_ui::context::PhysicalKeyCode as KeyCode;
            let c = &ui.ctx.pressed_codes;
            i32::from(c.contains(&KeyCode::PageDown)) - i32::from(c.contains(&KeyCode::PageUp))
        } else {
            crate::glass_sheet::offer_shoulder_tabs(ui, QUEST_WINDOW_ID);
            crate::glass_sheet::shoulder_step(ui, QUEST_WINDOW_ID)
        };
        if step != 0 {
            let n = TAB_LABELS.len() as i32;
            self.tab = QuestTab::from_index((self.tab as i32 + step).rem_euclid(n) as usize);
            self.scroll = 0;
        }
        let left_w = ((w - 2.0 * pad - gap) * 0.46).floor();
        let lx = rect.x + pad;

        // the tabs
        let tab_w = ((left_w - 2.0 * 8.0) / 3.0).floor();
        for (i, label) in TAB_LABELS.iter().enumerate() {
            let r = Rect::new(lx + i as f32 * (tab_w + 8.0), top, tab_w, touch);
            if glass::tab(ui, WidgetId(TAB_BASE_ID + i as u32), r, label, self.tab as usize == i) && self.tab as usize != i {
                self.tab = QuestTab::from_index(i);
                self.scroll = 0;
            }
        }

        // the list
        let ids: Vec<u32> = quest_log.quests.iter().filter(|q| self.tab.matches(q)).map(|q| q.id).collect();
        if self.selected.is_none_or(|s| !ids.contains(&s)) {
            self.selected = ids.first().copied();
        }
        let list = Rect::new(lx, top + touch + gap, left_w, bottom - top - touch - gap);
        let rgap = 6.0;
        let rh = touch.max(52.0);
        let rows = (((list.h + rgap) / (rh + rgap)).floor() as usize).max(1);
        if !ids.is_empty() && (ui.ctx.key_up || ui.ctx.key_down) {
            let cur = self.selected.and_then(|s| ids.iter().position(|&id| id == s)).unwrap_or(0);
            let next = if ui.ctx.key_down {
                (cur + 1).min(ids.len() - 1)
            } else {
                cur.saturating_sub(1)
            };
            self.selected = Some(ids[next]);
            if next < self.scroll {
                self.scroll = next;
            } else if next >= self.scroll + rows {
                self.scroll = next + 1 - rows;
            }
        }
        if std::mem::take(&mut self.reveal)
            && let Some(i) = self.selected.and_then(|s| ids.iter().position(|&id| id == s))
            && (i < self.scroll || i >= self.scroll + rows)
        {
            self.scroll = i.saturating_sub(rows / 2);
        }
        self.scroll = glass::scroll(ui, (LIST_SCROLL.up, LIST_SCROLL.down), list, touch, (self.scroll, rows, ids.len()));
        let row_w = if ids.len() > rows { list.w - touch - 10.0 } else { list.w };
        for row in 0..rows {
            let Some(&id) = ids.get(self.scroll + row) else {
                break;
            };
            let r = Rect::new(lx, list.y + row as f32 * (rh + rgap), row_w, rh);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + row as u32), r);
            glass::row(ui, r, self.selected == Some(id));
            let t = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            glass::tile(ui, t, false);
            // fy2 (rv4 W6, C2): the quest's kind in the interface's own painted set (a hunt's sword, a talk's bubble,
            // a journey's map, else the quest scroll), not kRO's one icon for every quest
            let hunts = quest_log.get(id).is_some_and(|q| !q.objectives.is_empty());
            let icon = crate::hud::MOBILE_ART_PATHS[quest_kind(hunts, quest_step(data, id).as_deref()).art()].to_string();
            self.want(&icon);
            let s = (t.w * 0.82).floor().min(44.0);
            glass::image(ui, glass::centred_in(t, s, s), TextureRef::Named(icon.into()), WHITE);
            let tx = t.x + t.w + 12.0;
            let title = strip_color_codes(&quest_title(data, id));
            // ta: a step smaller, then two lines, before it is cut (upright "Job Change to Ac…")
            let (lines, k) = row_title(ui, &title, r.x + r.w - 12.0 - tx, r.h - 6.0);
            let lh = glass::line(ui, k);
            let top = r.y + ((r.h - lh * lines.len() as f32) / 2.0).floor();
            for (n, l) in lines.iter().enumerate() {
                glass::text(ui, tx, glass::baseline(ui, top + n as f32 * lh, k), l, glass::INK, k);
            }
            if resp.clicked() {
                self.selected = Some(id);
            }
            if resp.right_clicked() {
                self.selected = Some(id);
                let active = quest_log.quests.iter().find(|q| q.id == id).is_some_and(|q| q.active);
                self.pending_toggle = Some((id, !active));
            }
        }
        if ids.is_empty() {
            let note = match self.tab {
                QuestTab::Off => "No quests turned off.",
                // fx3 (rv3 Q6): one empty state that says where quests come from
                _ => "No quests yet. NPCs with a yellow ! have one for you.",
            };
            for (n, row) in glass::wrap(ui, note, list.w - 24.0, glass::BODY).iter().enumerate() {
                let y = list.y + 10.0 + n as f32 * glass::line(ui, glass::BODY);
                glass::text(ui, lx + 12.0, glass::baseline(ui, y, glass::BODY), row, glass::INK_FAINT, glass::BODY);
            }
        }

        // the picked quest
        let px0 = lx + left_w + gap;
        let pane = Rect::new(px0, top, rect.x + rect.w - pad - px0, bottom - top);
        glass::face(ui, pane, 16.0);
        if let Some(quest) = self.selected.and_then(|id| quest_log.get(id)) {
            let id = quest.id;
            let ip = 16.0;
            let (px, pw) = (pane.x + ip, pane.w - 2.0 * ip);
            let mut y = pane.y + ip;
            let img = data.quest_display.as_ref().and_then(|t| t.own_image_texture(id)).unwrap_or_default();
            if !img.is_empty() {
                self.want(&img);
            }
            let mut tx = px;
            if self.has_grf_textures && !img.is_empty() {
                let r = Rect::new(px, y, DETAIL_IMG_W, DETAIL_IMG_H);
                glass::push(ui, glass::rounded(glass::inset(r, -2.0), 8.0, glass::GOLD_LIGHT));
                glass::image(ui, r, TextureRef::Named(img.into()), WHITE);
                tx = r.x + r.w + 14.0;
            }
            let title = strip_color_codes(&quest_title(data, id));
            let mut ty = y;
            for row in glass::wrap(ui, &title, px + pw - tx, glass::TITLE).iter().take(2) {
                glass::text_bold(ui, tx, glass::baseline(ui, ty, glass::TITLE), row, glass::INK, glass::TITLE);
                ty += glass::line(ui, glass::TITLE);
            }
            // ux: the time left only (the tab says whether it is active or hidden)
            if let Some(end) = quest.end_time {
                glass::text(ui, tx, glass::baseline(ui, ty, 1.0), &format_end_time(end), glass::INK_SOFT, 1.0);
                ty += glass::line(ui, 1.0);
            }
            y = ty.max(if tx > px { y + DETAIL_IMG_H } else { y }) + 10.0;

            // fx3 (rv3 Q3): the objective under the title, short ("Talk to Sailor in Remote Island"), and who gave it
            let from = quest_giver(data, id);
            let step_shown: Option<String>;
            let step = self.step_now.as_ref().filter(|(q, _)| *q == id).map(|(_, s)| s.clone()).or_else(|| quest_step(data, id));
            step_shown = step.clone();
            if let Some(step) = step {
                for row in glass::wrap(ui, &step, px + pw - tx, 1.0).iter().take(2) {
                    glass::text_bold(ui, tx, glass::baseline(ui, ty, 1.0), row, glass::INK, 1.0);
                    ty += glass::line(ui, 1.0);
                }
            }
            if let Some(from) = &from {
                let line = glass::fit(ui, from, px + pw - tx, 1.0);
                glass::text(ui, tx, glass::baseline(ui, ty, 1.0), &line, glass::INK_SOFT, 1.0);
                ty += glass::line(ui, 1.0);
            }
            y = ty.max(if tx > px { y + DETAIL_IMG_H } else { y }) + 10.0;
            // the buttons, at the bottom. fx3 (rv3 Q3): an active quest's Go (walk to its next step), Show on map and
            // Track / Untrack (d29: the tracker hidden until one is tracked again); Hide is the row's long press (R3);
            // a hidden quest's one button shows it again
            let button = Rect::new(px, pane.y + pane.h - ip - touch, ((pw - 10.0) / 2.0).min(220.0).floor(), touch);
            if quest.active {
                let bw = ((pw - 20.0) / 3.0).floor();
                // one label size for the row: the longest's that fits ("Go" was drawn smaller than its neighbours)
                let tracked = self.tracked == Some(id);
                let track_label = if tracked { "Untrack" } else { "Track" };
                let base = if touch >= 44.0 { glass::TITLE } else { 1.0 };
                let k = ["Go", "Show on map", track_label].iter().map(|l| glass::fit_scale(ui, l, bw - 20.0, base)).fold(base, f32::min);
                let go = Rect::new(px, button.y, bw, touch);
                // fx3 (rv3 Q3): greyed with its reason over it when there is no way from here
                let blocked = self.go_block.as_ref().filter(|(q, _)| *q == id).map(|(_, why)| why.clone());
                let go_clicked = glass::button_scaled(ui, GO_BTN_ID, go, "Go", glass::Kind::Primary, blocked.is_none(), k) && blocked.is_none();
                if go_clicked || (ui.ctx.key_enter && blocked.is_none()) {
                    self.pending_go = Some(QuestGo::Walk(id));
                } else if ui.ctx.key_enter {
                    self.pending_go = Some(QuestGo::Map(id));
                }
                if let Some(why) = &blocked {
                    let line = glass::fit(ui, why, pw, 1.0);
                    glass::text(ui, px, glass::baseline(ui, button.y - 6.0 - glass::line(ui, 1.0), 1.0), &line, glass::INK_SOFT, 1.0);
                }
                let map = Rect::new(px + bw + 10.0, button.y, bw, touch);
                if glass::button_scaled(ui, MAP_BTN_ID, map, "Show on map", glass::Kind::Secondary, true, k) {
                    self.pending_go = Some(QuestGo::Map(id));
                }
                let tr = Rect::new(px + 2.0 * (bw + 10.0), button.y, bw, touch);
                if glass::button_scaled(ui, TRACK_BTN_ID, tr, track_label, glass::Kind::Secondary, true, k) {
                    self.pending_track = Some(if tracked { None } else { Some(id) });
                }
            } else if glass::button(ui, ACTIVE_BTN_ID, button, "Show", glass::Kind::Primary) {
                self.pending_toggle = Some((id, true));
            }
            // what to hunt, over the button
            let lh = glass::line(ui, 1.0);
            let objectives: Vec<_> = quest.objectives.iter().take(3).collect();
            let obj_top = button.y - 10.0 - objectives.len() as f32 * lh;
            for (i, obj) in objectives.iter().enumerate() {
                let b = glass::baseline(ui, obj_top + i as f32 * lh, 1.0);
                let done = obj.current >= obj.required;
                glass::text(ui, px, b, &obj.name, glass::INK, 1.0);
                let count = format!("{} / {}", obj.current, obj.required);
                glass::text_right(ui, px + pw, b, &count, if done { glass::GOOD } else { glass::INK }, 1.0);
            }
            glass::rule(ui, px, y, pw);
            y += 8.0;
            // the summary and description
            let text = Rect::new(px, y, pw, (obj_top - 8.0 - y).max(0.0));
            // ul (X10): the pane's thin bar, not a column of arrows
            let width = (pw - glass::PANE_BAR - 6.0).max(40.0);
            let key = (id, width as u32);
            if self.touch_desc.as_ref().map(|(k, _, _)| *k) != Some(key) {
                let summary = data.quest_display.as_ref().map(|t| t.summary(id)).unwrap_or_default();
                let full = data.quest_display.as_ref().map(|t| t.description(id)).unwrap_or_default();
                // fy2 (rv4 W6): the objective once: the bold line over the rule says it, so a summary (or a
                // description line) that only repeats it is left out here
                let said = step_shown.as_deref().map(same_words).unwrap_or_default();
                let all = format!("{}\n{}", strip_color_codes(&summary), strip_color_codes(&full));
                let lines: Vec<String> = all
                    .lines()
                    .filter(|l| said.is_empty() || same_words(l) != said)
                    .flat_map(|l| {
                        let w = glass::wrap(ui, l, width, 1.0);
                        if w.is_empty() { vec![String::new()] } else { w }
                    })
                    .collect();
                self.touch_desc = Some((key, lines, 0));
            }
            if text.h >= lh
                && let Some((_, lines, offset)) = &mut self.touch_desc
            {
                *offset = glass::scrolled_lines(ui, (DESC_SCROLL_UP_ID, DESC_SCROLL_DOWN_ID), text, lines, *offset, glass::INK_SOFT, 1.0);
            }
        } else if !ids.is_empty() {
            let note = "Pick a quest to read it.";
            glass::text(ui, pane.x + 16.0, glass::baseline(ui, pane.y + 16.0, glass::BODY), note, glass::INK_FAINT, glass::BODY);
        }

        // the ✕ last, over the header's corner (ta: the menu's in its frame)
        if embedded.is_none() && glass::close(ui, FOOTER_CLOSE_BTN_ID, x_rect) {
            self.open = false;
        }
        if let Some(track) = self.pending_track.take() {
            events.push(GameEvent::TrackQuest { quest_id: track });
        }
        match self.pending_go.take() {
            Some(QuestGo::Walk(quest_id)) => events.push(GameEvent::QuestGo { quest_id }),
            Some(QuestGo::Map(quest_id)) => events.push(GameEvent::QuestShowOnMap { quest_id }),
            None => {}
        }
        if let Some((quest_id, active)) = self.pending_toggle.take() {
            events.push(GameEvent::RequestToggleQuestActive { quest_id, active });
        }
        events
    }
}

/// fy2 (rv4 W6): a quest's kind, for its icon in the list
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuestKind {
    /// monsters to hunt (the server's counts)
    Hunt,
    /// someone to talk to
    Talk,
    /// things to gather or bring
    Collect,
    /// a place to reach
    Journey,
    /// anything else: the story's scroll
    Story,
}

impl QuestKind {
    /// The painted HUD art (`hud::art`) it wears
    fn art(self) -> usize {
        match self {
            QuestKind::Hunt => 6,    // attack
            QuestKind::Talk => 7,    // talk
            QuestKind::Collect => 2, // inventory
            QuestKind::Journey => 12, // map
            QuestKind::Story => 4,   // quest
        }
    }
}

/// fy2 (rv4 W6): a quest with monsters to count is a hunt; else its step says it ("Talk to...", "Bring...", "Go
/// to...")
fn quest_kind(hunts: bool, step: Option<&str>) -> QuestKind {
    if hunts {
        return QuestKind::Hunt;
    }
    let step = step.unwrap_or("").trim().to_lowercase();
    let starts = |words: &[&str]| words.iter().any(|w| step.starts_with(w));
    if starts(&["hunt", "kill", "defeat", "slay"]) {
        QuestKind::Hunt
    } else if starts(&["collect", "gather", "bring", "deliver", "get "]) {
        QuestKind::Collect
    } else if starts(&["talk", "speak", "give", "report", "ask", "meet", "return to"]) {
        QuestKind::Talk
    } else if starts(&["go to", "go ", "visit", "travel", "head", "reach", "find the way", "walk", "to "]) {
        QuestKind::Journey
    } else {
        QuestKind::Story
    }
}

/// fy2 (rv4 W6): a sentence's words for comparing (case, spaces and the end's full stop left out)
fn same_words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(['.', '!']).to_lowercase()
}

/// fx3 (rv3 Q3): what a quest's Go / Show on map asked for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuestGo {
    Walk(u32),
    Map(u32),
}

/// fx3 (rv3 Q3): "From: Captain Carocc · Remote Island": the NPC that gives the quest (the server's scripts) and
/// where, when known
fn quest_giver(data: &DataTable, id: u32) -> Option<String> {
    use nostalre_game::data_table::quest_target_table::QuestTargets;
    let npcs = QuestTargets::shipped().npcs(id);
    let gives = |n: &&nostalre_game::data_table::quest_target_table::QuestNpc| n.role == 's' && n.name != "Marked Spot";
    let giver = npcs.iter().filter(|n| n.mod_id.is_none()).find(gives).or_else(|| npcs.iter().find(gives))?;
    let place = crate::hud::place_name(data, &giver.map);
    Some(format!("From: {} · {place}", giver.name))
}

/// fx3 (rv3 Q1, Q3): a quest's objective in a line: a curated one, the quest db's step, else the summary's first
/// sentence
fn quest_step(data: &DataTable, id: u32) -> Option<String> {
    let table = data.quest_display.as_ref()?;
    let step = nostalre_game::quest_steps::short_step(id)
        .or_else(|| table.step(id))
        .map(str::to_string)
        .unwrap_or_else(|| nostalre_game::quest_steps::first_sentence(&strip_color_codes(&table.summary(id))));
    (!step.trim().is_empty()).then_some(step)
}

pub struct QuestDetailWindow {
    open: bool,
    has_grf_textures: bool,
    quest_id: Option<u32>,
    wrapped_desc: Vec<String>,
    desc_source: u32,
}

impl Default for QuestDetailWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl QuestDetailWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            has_grf_textures: false,
            quest_id: None,
            wrapped_desc: Vec::new(),
            desc_source: u32::MAX,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn quest_id(&self) -> Option<u32> {
        self.quest_id
    }

    pub fn open(&mut self, quest_id: u32) {
        self.quest_id = Some(quest_id);
        self.open = true;
        self.wrapped_desc.clear();
        self.desc_source = u32::MAX;
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

impl Window for QuestDetailWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn window_size(&self) -> (f32, f32) {
        (DETAIL_W, DETAIL_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        vec![DETAIL_BG_TEX, CLOSE_OFF_TEX, CLOSE_ON_TEX]
    }
}

impl InGameWindow for QuestDetailWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        let Some(quest) = self.quest_id.and_then(|id| ctx.quest_log.get(id)) else {
            self.open = false;
            return Vec::new();
        };
        let events = Vec::new();
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;

        let win = ui.window_at(
            QUEST_DETAIL_WINDOW_ID,
            DETAIL_W,
            DETAIL_H,
            20.0,
            370.0,
            60.0,
        );
        let (x, y) = (win.x, win.y);
        ui.interact(QUEST_DETAIL_WINDOW_ID, Rect::new(x, y, DETAIL_W, DETAIL_H));

        if grf {
            textured(ui, x, y, DETAIL_W, DETAIL_H, DETAIL_BG_TEX);
        } else {
            fill(ui, x, y, DETAIL_W, DETAIL_H, PANEL_BG);
            fill(ui, x, y, DETAIL_W, 1.0, BORDER);
        }

        let close_rect = Rect::new(x + DETAIL_W - 14.0, y + 4.0, CLOSE_BTN_SIZE, CLOSE_BTN_SIZE);
        let close_resp = ui.interact(DETAIL_CLOSE_BTN_ID, close_rect);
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
            self.open = false;
            ui.has_grf_textures = prev_grf;
            return events;
        }

        let id = quest.id;
        if grf {
            let img = data
                .quest_display
                .as_ref()
                .map(|t| t.image_texture(id))
                .unwrap_or_default();
            textured(ui, x + 15.0, y + 30.0, DETAIL_IMG_W, DETAIL_IMG_H, img);
        } else {
            fill(
                ui,
                x + 15.0,
                y + 30.0,
                DETAIL_IMG_W,
                DETAIL_IMG_H,
                TAB_INACTIVE,
            );
        }

        ui.text(x + 120.0, y + 70.0, &quest_title(data, id), TEXT);

        if let Some(end) = quest.end_time {
            ui.text(x + 120.0, y + 68.0, &format_end_time(end), LABEL_COLOR);
        }

        let summary = data
            .quest_display
            .as_ref()
            .map(|t| t.summary(id))
            .unwrap_or_default();
        ui.colored_text(x + 25.0, y + 154.0, &summary, TEXT);

        if self.desc_source != id {
            let full = data
                .quest_display
                .as_ref()
                .map(|t| t.description(id))
                .unwrap_or_default();
            self.wrapped_desc = word_wrap(
                &full,
                DESC_W,
                |t| ui.atlas.measure_text(&strip_color_codes(t)),
                false,
            );
            self.desc_source = id;
        }
        for (i, line) in self.wrapped_desc.iter().enumerate() {
            ui.colored_text(x + 25.0, y + 160.0 + i as f32 * 14.0, line, TEXT);
        }

        for (i, obj) in quest.objectives.iter().take(3).enumerate() {
            let oy = y + 338.0 + i as f32 * 14.0;
            ui.text(x + 25.0, oy, &obj.name, TEXT);
            ui.text(
                x + 180.0,
                oy,
                &format!("{}/{}", obj.current, obj.required),
                TEXT,
            );
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

fn format_end_time(end: u32) -> String {
    let secs = end as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };

    format!("~ {year:04}/{month:02}/{day:02} {hour:02}:{minute:02}")
}

/// ta: a quest's name in a list row `max` wide and `h` tall: one line at the body size or a step smaller, else two
/// lines (broken at a space) at a size where both fit the row, the second cut only if still too long; (lines, scale)
pub(crate) fn row_title(ui: &UiFrame, text: &str, max: f32, h: f32) -> (Vec<String>, f32) {
    use crate::glass;
    for k in [glass::BODY, glass::BODY * 0.88] {
        if glass::measure(ui, text, k) <= max {
            return (vec![text.to_string()], k);
        }
    }
    for k in [glass::BODY * 0.88, glass::BODY * 0.78, 0.8] {
        if 2.0 * glass::line(ui, k) > h {
            continue;
        }
        let words: Vec<&str> = text.split(' ').collect();
        let mut first = String::new();
        let mut n = 0;
        for (i, w) in words.iter().enumerate() {
            let next = if first.is_empty() { w.to_string() } else { format!("{first} {w}") };
            if glass::measure(ui, &next, k) > max {
                break;
            }
            first = next;
            n = i + 1;
        }
        if n == 0 || n == words.len() {
            continue;
        }
        let rest = words[n..].join(" ");
        return (vec![first, glass::fit(ui, &rest, max, k)], k);
    }
    let k = glass::BODY * 0.78;
    (vec![glass::fit(ui, text, max, k)], k)
}

#[cfg(test)]
mod tests {
    /// fy2 (rv4 W6): a quest's icon by its kind; the objective not printed twice
    #[test]
    fn a_quest_wears_its_kind_and_says_its_objective_once() {
        use super::{QuestKind, quest_kind, same_words};
        assert_eq!(quest_kind(true, Some("Talk to Emily")), QuestKind::Hunt);
        assert_eq!(quest_kind(false, Some("Talk to Emily in Prontera Field")), QuestKind::Talk);
        assert_eq!(quest_kind(false, Some("Go to Payon")), QuestKind::Journey);
        assert_eq!(quest_kind(false, Some("Hunt 10 Porings")), QuestKind::Hunt);
        assert_eq!(quest_kind(false, Some("Visit the Criatura Academy")), QuestKind::Journey);
        assert_eq!(quest_kind(false, Some("Collect 10 Jellopy")), QuestKind::Collect);
        assert!(crate::hud::MOBILE_ART_PATHS[QuestKind::Collect.art()].ends_with("inventory.png"));
        assert_eq!(quest_kind(false, None), QuestKind::Story);
        assert_eq!(crate::hud::MOBILE_ART_PATHS[QuestKind::Talk.art()], "data/texture/nostalre/hud/talk.png");
        assert_eq!(crate::hud::MOBILE_ART_PATHS[QuestKind::Hunt.art()], "data/texture/nostalre/hud/attack.png");
        assert_eq!(crate::hud::MOBILE_ART_PATHS[QuestKind::Story.art()], "data/texture/nostalre/hud/quest.png");
        assert!(crate::hud::MOBILE_ART_PATHS[QuestKind::Journey.art()].ends_with("map.png"));
        assert_eq!(same_words("Talk to Emily  in Prontera Field."), same_words("talk to emily in prontera field"));
    }

    /// fx3 (rv3 Q3): who gave the quest and where, a marked spot never named as the giver
    #[test]
    fn a_quest_says_who_gave_it() {
        let data = DataTable::new();
        assert_eq!(super::quest_giver(&data, 21001).as_deref(), Some("From: Wounded Swordsman · iz_int"));
        assert_eq!(super::quest_giver(&data, 7711).as_deref(), Some("From: Vigilante Ajegna · lasa_fild01"));
        assert_eq!(super::quest_giver(&data, 1), None);
    }

    #[test]
    fn a_long_quest_name_takes_two_lines_rather_than_a_cut() {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(603.0, 1300.0);
        let ui = test_frame(&mut ctx, &mut state);
        let name = "Job Change to Acolyte";
        let w = crate::glass::measure(&ui, name, crate::glass::BODY);
        // room for all of it: one line at the body size
        assert_eq!(super::row_title(&ui, name, w + 2.0, 60.0), (vec![name.to_string()], crate::glass::BODY));
        // two thirds of it: two whole lines, nothing cut
        let (lines, _) = super::row_title(&ui, name, w * 0.6, 60.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines.join(" "), name);
    }

    use super::*;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::quest::{Quest, QuestObjective};

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn right_click_row_requests_active_toggle() {
        let mut log = QuestLog::default();
        log.replace(vec![Quest {
            id: 500,
            active: true,
            end_time: None,
            objectives: vec![QuestObjective {
                hunt_id: 500_000,
                mob_id: 1002,
                name: "Poring".into(),
                current: 1,
                required: 5,
            }],
        }]);

        let mut win = QuestWindow::new();
        win.toggle();

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        // First row, inside the list panel (below the 17px titlebar).
        ctx.mouse_x = TAB_STRIP_W + 40.0;
        ctx.mouse_y = DEFAULT_Y + TITLE_H + ROW_H / 2.0;
        ctx.mouse_right_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
        build_ctx.quest_log = &log;
        let events = win.build(&mut ui, &mut build_ctx);

        assert!(
            events.iter().any(|e| matches!(
                e,
                GameEvent::RequestToggleQuestActive {
                    quest_id: 500,
                    active: false
                }
            )),
            "expected toggle-active event, got {events:?}"
        );
    }
}
