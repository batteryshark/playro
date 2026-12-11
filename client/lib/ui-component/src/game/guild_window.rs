use crate::helper::CHECKBOX;
use crate::helper::dropdown::{self, Dropdown};
use crate::helper::format::truncate_to_width;
use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::helper::window_chrome::fill;
use crate::helper::window_chrome::{
    FOOTER_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_footer, draw_sys_button,
    draw_titlebar,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::character::job_class_name;
use nostalre_game::data_table::DataTable;
use nostalre_game::event::GameEvent;
use nostalre_game::guild::{GUILD_PERM_EXPEL, GUILD_PERM_INVITE, Guild, GuildPosition};
use nostalre_game::skill::{SkillEnum, skill_icon_path};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const GUILD_WINDOW_ID: WidgetId = WidgetId(3400);
const CLOSE_BTN_ID: WidgetId = WidgetId(3401);
// pE (handheld): the glass guild's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8120);
const G_TAB_BASE: u32 = 8121; // 8121..8126
const G_SCROLL: (WidgetId, WidgetId) = (WidgetId(8127), WidgetId(8128));
const G_ACTION_BASE: u32 = 8129; // 8129..8133
const G_SUBJECT_ID: WidgetId = WidgetId(8134);
const G_BODY_ID: WidgetId = WidgetId(8135);
const G_ROW_BASE: u32 = 8140; // 8140..8159
const G_SECOND_BASE: u32 = 8160; // 8160..8179: a row's "+" or tax field
const G_NAME_FIELD_BASE: u32 = 8180; // 8180..8199
const G_ROWS_MAX: usize = 20;
const G_TABS: [&str; 6] = ["Info", "Members", "Positions", "Skills", "Expelled", "Notice"];
const TAB_BASE_ID: u32 = 3402;
const NOTICE_SUBJECT_INPUT: WidgetId = WidgetId(3410);
const NOTICE_BODY_INPUT: WidgetId = WidgetId(3411);
const EMBLEM_EDIT_BTN: WidgetId = WidgetId(3416);
const FOOTER_OK_BTN: WidgetId = WidgetId(3417);
const SKILL_APPLY_BTN: WidgetId = WidgetId(3418);
const SKILL_RESET_BTN: WidgetId = WidgetId(3419);
const MEMBERS_SCROLL: ScrollbarIds = ScrollbarIds {
    up: WidgetId(3430),
    down: WidgetId(3431),
    thumb: WidgetId(3432),
};
const SKILL_SCROLL: ScrollbarIds = ScrollbarIds {
    up: WidgetId(3433),
    down: WidgetId(3434),
    thumb: WidgetId(3435),
};
const POSITION_SCROLL: ScrollbarIds = ScrollbarIds {
    up: WidgetId(3436),
    down: WidgetId(3437),
    thumb: WidgetId(3438),
};
const MEMBER_ROW_BASE: u32 = 5200;
const RELATION_ROW_BASE: u32 = 5300;
const POS_TITLE_INPUT_BASE: u32 = 5400;
const POS_TAX_INPUT_BASE: u32 = 5420;
const POS_INVITE_BASE: u32 = 5440;
const POS_PUNISH_BASE: u32 = 5460;
const SKILL_UP_BASE: u32 = 5500;
const SKILL_DOWN_BASE: u32 = 5520;
const MEMBER_POS_DROPDOWN_BASE: u32 = 5600;
const MEMBER_POS_OPTION_BASE: u32 = 5700;

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;
const GRP_ONLINE_TEX: &str = nostalre_resources::ui::basic::GRP_ONLINE;

const EDIT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_EDIT,
    hover: nostalre_resources::ui::BTN_EDIT_A,
    pressed: nostalre_resources::ui::BTN_EDIT_B,
};
const OK_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_OK,
    hover: nostalre_resources::ui::BTN_OK_A,
    pressed: nostalre_resources::ui::BTN_OK_B,
};
const APPLY_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_APPLY,
    hover: nostalre_resources::ui::BTN_APPLY_A,
    pressed: nostalre_resources::ui::BTN_APPLY_B,
};
const RESET_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_RESET,
    hover: nostalre_resources::ui::BTN_RESET_A,
    pressed: nostalre_resources::ui::BTN_RESET_B,
};
const SKILL_UP_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::basic::SKILL_UP_A,
    hover: nostalre_resources::ui::basic::SKILL_UP_B,
    pressed: nostalre_resources::ui::basic::SKILL_UP_C,
};

const WIN_W: f32 = 500.0;
const TITLE_H: f32 = 17.0;
const TAB_H: f32 = 23.0;
const CONTENT_H: f32 = 244.0;
const FOOTER_H: f32 = 27.0;
const CLOSE_BTN_SIZE: f32 = 11.0;
const TAB_COUNT: usize = 6;

const MEMBER_ROW_H: f32 = 35.0;
const POS_ROW_H: f32 = 20.0;
const SKILL_ROW_H: f32 = 28.0;
const HEADER_H: f32 = 18.0;
const POSITION_TITLE_MAX: usize = 24;

const TAB_BAR_BG: [f32; 4] = [0.71, 0.714, 0.71, 1.0]; // #b5b6b5
const TAB_INACTIVE: [f32; 4] = [0.808, 0.808, 0.808, 1.0]; // #cecece
const TAB_ACTIVE: [f32; 4] = [1.0, 1.0, 1.0, 1.0]; // #fff
const BORDER: [f32; 4] = [0.761, 0.761, 0.761, 1.0]; // #c2c2c2
const SELECTION_COLOR: [f32; 4] = [0.451, 0.62, 0.937, 1.0]; // #739eef
const ONLINE_ROW_BG: [f32; 4] = [0.933, 1.0, 0.933, 1.0]; // #efe
const LISTBOX_BG: [f32; 4] = [0.808, 0.808, 0.808, 1.0]; // #cecece
const INPUT_BG: [f32; 4] = [0.933, 0.933, 0.933, 1.0]; // #eee
const EMBLEM_BG: [f32; 4] = [0.439, 0.612, 0.906, 1.0]; // #709ce7
const TENDENCY_BORDER: [f32; 4] = [0.808, 0.812, 0.808, 1.0]; // #cecfce
const TENDENCY_AXIS: [f32; 4] = [0.259, 0.38, 0.647, 1.0]; // #4261a5
const TEXT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const OFFLINE_COLOR: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

const TAB_LABELS: [&str; TAB_COUNT] = [
    "Guild Info",
    "Guildsmen Info",
    "Position",
    "Guild Skill",
    "Expel History",
    "Guild Notice",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GuildTab {
    Info = 0,
    Members = 1,
    Position = 2,
    Skill = 3,
    Expel = 4,
    Notice = 5,
}

impl GuildTab {
    fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Members,
            2 => Self::Position,
            3 => Self::Skill,
            4 => Self::Expel,
            5 => Self::Notice,
            _ => Self::Info,
        }
    }

    /// `type` field for a `CZ_REQ_GUILD_MENU` (0x14f) refresh of this tab's data,
    /// or `None` for tabs the server doesn't answer through that request.
    fn request_type(self) -> Option<i32> {
        match self {
            Self::Info => Some(0),
            Self::Members => Some(1),
            Self::Position => Some(2),
            Self::Skill => Some(3),
            Self::Expel => Some(4),
            Self::Notice => None,
        }
    }
}

struct PosEdit {
    id: i32,
    ranking: i32,
    right: i32,
    title: TextInput,
    tax: TextInput,
}

pub struct GuildWindow {
    pub open: bool,
    pub has_grf_textures: bool,
    just_opened: bool,
    tab: GuildTab,
    members_scroll: usize,
    positions_scroll: usize,
    skills_scroll: usize,
    selected_member: Option<u32>,
    notice_subject_input: TextInput,
    notice_body_input: TextInput,
    last_notice: (String, String),
    pos_edits: Vec<PosEdit>,
    pos_dirty: bool,
    skill_pending: Vec<(SkillEnum, i16)>,
    member_head_slots: Vec<(u32, [f32; 2])>,
    head_insert_index: Option<usize>,
    open_member_dropdown: Option<u32>,
    member_pos_overlay: Option<(u32, u32, Rect, Vec<(i32, String)>)>,
    member_pos_dropdown: Dropdown,
    /// pE (handheld): the glass list's first row shown
    glass_offset: usize,
}

impl Default for GuildWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl GuildWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            has_grf_textures: false,
            just_opened: false,
            tab: GuildTab::Info,
            members_scroll: 0,
            positions_scroll: 0,
            skills_scroll: 0,
            selected_member: None,
            notice_subject_input: TextInput::new(60, false),
            notice_body_input: TextInput::new(120, false),
            last_notice: (String::new(), String::new()),
            pos_edits: Vec::new(),
            pos_dirty: false,
            skill_pending: Vec::new(),
            member_head_slots: Vec::new(),
            head_insert_index: None,
            open_member_dropdown: None,
            member_pos_overlay: None,
            member_pos_dropdown: Dropdown::default(),
            glass_offset: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Screen-space (gid, cell-center) pairs for visible member rows, so the
    /// client can composite each member's head sprite into the roster.
    pub fn member_head_slots(&self) -> &[(u32, [f32; 2])] {
        &self.member_head_slots
    }

    /// Draw-call index, within this window's own stream, where the client must
    /// splice the member head sprites so they layer at the window's depth
    /// instead of on top of every other window.
    pub fn head_insert_index(&self) -> Option<usize> {
        self.head_insert_index
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.reset_view();
        }
    }

    pub fn open(&mut self) {
        self.open = true;
        self.reset_view();
    }

    fn reset_view(&mut self) {
        self.just_opened = true;
        self.tab = GuildTab::Info;
        self.pos_dirty = false;
        self.skill_pending.clear();
        self.open_member_dropdown = None;
    }

    fn seed_from_guild(&mut self, guild: Option<&Guild>) {
        if let Some(g) = guild {
            let current = (g.notice_subject.clone(), g.notice_body.clone());
            if current != self.last_notice {
                self.notice_subject_input.text = current.0.clone();
                self.notice_subject_input.cursor_pos =
                    self.notice_subject_input.text.chars().count();
                self.notice_body_input.text = current.1.clone();
                self.notice_body_input.cursor_pos = self.notice_body_input.text.chars().count();
                self.last_notice = current;
            }
        }
        if !self.pos_dirty {
            self.rebuild_pos_edits(guild);
        }
    }

    fn rebuild_pos_edits(&mut self, guild: Option<&Guild>) {
        let Some(g) = guild else {
            self.pos_edits.clear();
            return;
        };
        let mut positions = g.positions.clone();
        positions.sort_by_key(|p| p.id);
        self.pos_edits = positions
            .iter()
            .map(|p| {
                let mut title = TextInput::new(POSITION_TITLE_MAX, false);
                title.text = p.name.clone();
                title.cursor_pos = title.text.chars().count();
                let mut tax = TextInput::new(3, false).with_numeric_only(true);
                tax.text = p.pay_rate.to_string();
                tax.cursor_pos = tax.text.chars().count();
                PosEdit {
                    id: p.id,
                    ranking: p.ranking,
                    right: p.right,
                    title,
                    tax,
                }
            })
            .collect();
    }

    fn staged_positions(&self) -> Vec<GuildPosition> {
        self.pos_edits
            .iter()
            .map(|e| GuildPosition {
                id: e.id,
                name: e
                    .title
                    .text
                    .trim()
                    .chars()
                    .take(POSITION_TITLE_MAX - 1)
                    .collect(),
                right: e.right,
                ranking: e.ranking,
                pay_rate: e.tax.text.trim().parse().unwrap_or(0),
            })
            .collect()
    }

    fn is_master(&self, guild: Option<&Guild>, local_gid: u32, local_name: &str) -> bool {
        let Some(g) = guild else {
            return false;
        };
        g.am_i_master
            || (!g.master_name.is_empty() && !local_name.is_empty() && g.master_name == local_name)
            || g.member_by_gid(local_gid)
                .map(|m| m.position_id == 0)
                .unwrap_or(false)
    }
}

impl Window for GuildWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, TITLE_H + TAB_H + CONTENT_H + FOOTER_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            GRP_ONLINE_TEX,
            EDIT_BTN.normal,
            EDIT_BTN.hover,
            EDIT_BTN.pressed,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            APPLY_BTN.normal,
            APPLY_BTN.hover,
            APPLY_BTN.pressed,
            RESET_BTN.normal,
            RESET_BTN.hover,
            RESET_BTN.pressed,
            SKILL_UP_BTN.normal,
            SKILL_UP_BTN.hover,
            SKILL_UP_BTN.pressed,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths.extend(dropdown::grf_texture_paths());
        paths
    }
}

impl InGameWindow for GuildWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        let guild = ctx.guild;
        let local_gid = ctx.local_gid;
        let is_master = self.is_master(guild, local_gid, &ctx.character.name);
        self.seed_from_guild(guild);

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let mut events = Vec::new();
        self.member_head_slots.clear();
        self.head_insert_index = None;
        self.member_pos_overlay = None;
        self.member_pos_dropdown.begin_frame();

        if self.just_opened {
            self.just_opened = false;
            events.push(GameEvent::RequestGuildInfoBurst);
        }
        if crate::glass_sheet::glass_look() {
            ui.has_grf_textures = prev_grf;
            events.extend(self.build_glass(ui, ctx, is_master));
            return events;
        }

        let win_h = TITLE_H + TAB_H + CONTENT_H + FOOTER_H;
        let win = ui.window_at(GUILD_WINDOW_ID, WIN_W, win_h, TITLE_H, 80.0, 50.0);
        let x = win.x;
        let y = win.y;
        ui.interact(GUILD_WINDOW_ID, Rect::new(x, y, WIN_W, win_h));

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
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

        let tab_y = y + TITLE_H;
        if let Some(tab) = self.build_tab_strip(ui, x, tab_y) {
            if let Some(atype) = tab.request_type() {
                events.push(GameEvent::RequestGuildMenu { atype });
            }
        }

        let content_y = tab_y + TAB_H;
        fill(ui, x, content_y, WIN_W, CONTENT_H, TAB_ACTIVE);
        fill(ui, x, content_y, WIN_W, 1.0, TAB_INACTIVE);

        match self.tab {
            GuildTab::Info => {
                events.extend(self.build_info_tab(ui, guild, is_master, x, content_y))
            }
            GuildTab::Members => {
                events.extend(self.build_members_tab(ui, guild, is_master, x, content_y))
            }
            GuildTab::Position => {
                self.build_position_tab(ui, guild.is_some(), is_master, x, content_y)
            }
            GuildTab::Skill => {
                events.extend(self.build_skill_tab(ui, guild, is_master, x, content_y, data))
            }
            GuildTab::Expel => self.build_expel_tab(ui, guild, x, content_y),
            GuildTab::Notice => self.build_notice_tab(ui, guild, is_master, x, content_y),
        }

        let footer_y = content_y + CONTENT_H;
        draw_footer(ui, x, footer_y, WIN_W, FOOTER_H, grf);
        events.extend(self.build_footer(ui, guild.is_some(), is_master, x, footer_y));

        self.head_insert_index = Some(ui.draw_calls.len());
        events.extend(self.render_member_pos_overlay(ui));

        ui.has_grf_textures = prev_grf;
        events
    }
}

/// fx2 (rv2 F5): the guild window's empty state: what a guild is for and how to get one
const NO_GUILD_HELP: &str = "A guild is a lasting group with its own storage, skills and emblem. Join one when a guild master invites you, or found one with an Emperium by typing /guild and a name in chat.";

const TAB_WIDTH: [f32; 6] = [60.0, 100.0, 75.0, 90.0, 80.0, 95.0];
const TAB_PAD: [f32; 6] = [0.0, 10.0, 15.0, 15.0, 5.0, 10.0];
impl GuildWindow {
    /// pE (handheld): the guild as a glass sheet with kRO's six pages as tabs. Info: name, level and
    /// experience, master, members, average level, territory, tax points, the emblem (the master's Emblem).
    /// Members: rows (online, name, level and job, position, map or last login); Whisper, and the master's
    /// Position (the next title) and Options (kRO's member menu: expel...). Positions: title and tax as fields
    /// (the master's Save). Skills: rows with "+" while points are left (the master's Apply / Reset). Expelled:
    /// names and reasons. Notice: title and text (the master's Save). The same requests as kRO's window
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx, is_master: bool) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let guild = ctx.guild;
        let data = ctx.data;
        let title = guild.map_or("Guild".to_string(), |g| g.name.clone());
        let s = glass_sheet::open(ui, GUILD_WINDOW_ID, &title, (1100.0, 620.0));
        let c = s.content;
        let touch = s.touch;
        // fx2 (rv2 F5, F16): no guild: no tabs, the empty state says what a guild is and how to get one (the menu's
        // Guild tile opened the window and it closed in the same frame)
        if guild.is_none() {
            glass::face(ui, glass::inset(c, -4.0), 14.0);
            glass_sheet::empty_state(ui, glass::inset(c, 8.0), Some(glass_sheet::icons::GUILD), "You are not in a guild", NO_GUILD_HELP, None);
            let (_, start) = s.actions(ui, &[]);
            s.hints(ui, start, &[], "");
            if s.close(ui, G_CLOSE_ID) {
                self.open = false;
            }
            return events;
        }
        // mC: LB / RB the next tab; upright (too narrow for six across) the tabs in two rows of three
        crate::glass_sheet::offer_shoulder_tabs(ui, GUILD_WINDOW_ID);
        let step = crate::glass_sheet::shoulder_step(ui, GUILD_WINDOW_ID);
        if step != 0 {
            let n = G_TABS.len() as i32;
            let i = (self.tab as i32 + step).rem_euclid(n) as usize;
            self.tab = GuildTab::from_index(i);
            self.pos_dirty = false;
            self.glass_offset = 0;
            self.selected_member = None;
            if let Some(atype) = self.tab.request_type() {
                events.push(GameEvent::RequestGuildMenu { atype });
            }
        }
        let mut tw = ((c.w - 5.0 * 8.0) / 6.0).min(150.0).floor();
        let per_row = if tw < 110.0 { 3 } else { 6 };
        if per_row == 3 {
            tw = ((c.w - 2.0 * 8.0) / 3.0).floor();
        }
        let tab_rows = G_TABS.len().div_ceil(per_row) as f32;
        for (i, label) in G_TABS.iter().enumerate() {
            let on = self.tab as usize == i;
            let r = Rect::new(c.x + (i % per_row) as f32 * (tw + 8.0), c.y + (i / per_row) as f32 * (touch + 8.0), tw, touch);
            if glass::tab(ui, WidgetId(G_TAB_BASE + i as u32), r, label, on) && !on {
                self.tab = GuildTab::from_index(i);
                self.pos_dirty = false;
                self.glass_offset = 0;
                self.selected_member = None;
                if let Some(atype) = self.tab.request_type() {
                    events.push(GameEvent::RequestGuildMenu { atype });
                }
            }
        }
        let tabs_h = tab_rows * touch + (tab_rows - 1.0) * 8.0;
        let area = Rect::new(c.x, c.y + tabs_h + glass_sheet::GAP, c.w, c.h - tabs_h - glass_sheet::GAP);
        glass::face(ui, glass::inset(area, -4.0), 14.0);
        let inner = glass::inset(area, 8.0);
        let lh = glass::line(ui, 1.0);
        let mut acts: Vec<(&str, bool, bool)> = Vec::new();
        let mut touch_hint = "";
        let Some(g) = guild else {
            return events;
        };
        let row_h = (2.0 * lh + 16.0).max(touch).ceil();
        match self.tab {
            GuildTab::Info => {
                let colw = ((inner.w - 24.0) / 2.0).floor();
                let online = g.members.iter().filter(|m| m.online).count();
                let land = if g.manage_land.is_empty() { "-".to_string() } else { g.manage_land.clone() };
                let left: [(&str, String); 5] = [
                    ("Level", g.level.to_string()),
                    ("Master", g.master_name.clone()),
                    ("Members", format!("{} / {} ({online} online)", g.member_num, g.max_member_num)),
                    ("Average level", g.avg_level.to_string()),
                    ("Territory", land),
                ];
                let step = (glass::line(ui, glass::BODY) + 14.0).floor();
                for (k, (label, value)) in left.iter().enumerate() {
                    glass_sheet::stat(ui, inner.x + 8.0, inner.x + colw, inner.y + 8.0 + k as f32 * step, label, value, glass::BODY);
                }
                let rx = inner.x + colw + 24.0;
                glass_sheet::stat(ui, rx, inner.x + inner.w - 8.0, inner.y + 8.0, "Experience", &format!("{} / {}", g.exp, g.max_exp), glass::BODY);
                let ratio = if g.max_exp > 0 { g.exp as f32 / g.max_exp as f32 } else { 0.0 };
                glass_sheet::meter(ui, Rect::new(rx, inner.y + 8.0 + step - 6.0, colw - 8.0, 8.0), ratio, false);
                glass_sheet::stat(ui, rx, inner.x + inner.w - 8.0, inner.y + 8.0 + 2.0 * step, "Tax points", &g.point.to_string(), glass::BODY);
                let ring = Rect::new(rx, inner.y + 8.0 + 3.0 * step, (touch * 1.3).floor(), (touch * 1.3).floor());
                glass::medallion(ui, ring);
                if g.emblem_loaded {
                    let key = nostalre_game::guild::emblem_texture_key(g.gdid, g.emblem_version);
                    glass::image(ui, glass::centred_in(ring, 24.0 * 1.4, 24.0 * 1.4), TextureRef::Named(key.into()), glass::WHITE);
                }
                glass::text(ui, ring.x + ring.w + 14.0, glass::baseline_in(ui, ring, glass::BODY), "Emblem", glass::INK_SOFT, glass::BODY);
                if is_master {
                    acts.push(("Emblem", false, true));
                }
                // mC: the guild's storage (rAthena: Guild Storage skill learned, the position allowed to)
                acts.push(("Storage", true, true));
            }
            GuildTab::Members => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let keep = self.selected_member.and_then(|gid| g.members.iter().position(|m| m.gid == gid));
                let mut offset = self.glass_offset;
                let shown = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, inner, row_h, &mut offset, g.members.len(), keep);
                self.glass_offset = offset;
                for (i, r, tapped, _, _) in shown {
                    let m = &g.members[i];
                    glass::row(ui, r, self.selected_member == Some(m.gid));
                    if tapped {
                        self.selected_member = Some(m.gid);
                    }
                    glass::push(ui, glass::rounded(Rect::new(r.x + 14.0, r.y + (r.h - 12.0) / 2.0, 12.0, 12.0), 6.0, if m.online { glass::GOOD } else { glass::INK_FAINT }));
                    let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
                    let ink = if m.online { glass::INK } else { glass::INK_SOFT };
                    let name = glass::fit_bold(ui, &m.name, r.w * 0.5, 1.0);
                    glass::text_bold(ui, r.x + 36.0, glass::baseline(ui, t, 1.0), &name, ink, 1.0);
                    let detail = format!("Lv {} {} · {}", m.level, job_class_name(m.job as u16), m.position_name);
                    let detail = glass::fit(ui, &detail, r.w * 0.6, 1.0);
                    glass::text(ui, r.x + 36.0, glass::baseline(ui, t + lh + 4.0, 1.0), &detail, glass::INK_SOFT, 1.0);
                    let right = if m.online { m.cur_map.trim_end_matches(".gat").to_string() } else { last_login_text(false, m.last_login, now) };
                    glass::text_right(ui, r.x + r.w - 14.0, glass::baseline(ui, t, 1.0), if m.online { "Online" } else { "Offline" }, if m.online { glass::GOOD } else { glass::INK_FAINT }, 1.0);
                    glass::text_right(ui, r.x + r.w - 14.0, glass::baseline(ui, t + lh + 4.0, 1.0), &right, glass::INK_SOFT, 1.0);
                }
                let picked = self.selected_member.and_then(|gid| g.members.iter().find(|m| m.gid == gid));
                let me = &ctx.character.name;
                let other = picked.is_some_and(|m| m.gid != ctx.local_gid && m.name != *me);
                let managed = is_master && picked.is_some_and(|m| m.position_id != 0);
                acts.push(("Whisper", false, other));
                if is_master {
                    acts.push(("Position", false, managed));
                    acts.push(("Options", true, managed));
                }
                touch_hint = if picked.is_none() { "" } else { "" };
            }
            GuildTab::Position => {
                let mut offset = self.glass_offset;
                let fh = touch;
                let shown = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, inner, fh + 8.0, &mut offset, self.pos_edits.len(), None);
                self.glass_offset = offset;
                for (slot, (i, r, _, _, _)) in shown.into_iter().enumerate() {
                    let e = &mut self.pos_edits[i];
                    let label = format!("{}", e.id + 1);
                    glass::text_bold(ui, r.x + 8.0, glass::baseline_in(ui, r, 1.0), &label, glass::INK_SOFT, 1.0);
                    let name_r = Rect::new(r.x + 50.0, r.y + 4.0, (r.w * 0.6).floor(), fh);
                    let tax_x = name_r.x + name_r.w + 20.0;
                    glass::text(ui, tax_x, glass::baseline_in(ui, r, 1.0), "Tax %", glass::INK_SOFT, 1.0);
                    let tax_r = Rect::new(tax_x + 70.0, r.y + 4.0, (r.x + r.w - tax_x - 80.0).max(60.0), fh);
                    if is_master {
                        let a = glass::field(ui, WidgetId(G_NAME_FIELD_BASE + slot as u32), name_r, &mut e.title);
                        let b = glass::field(ui, WidgetId(G_SECOND_BASE + slot as u32), tax_r, &mut e.tax);
                        if a.clicked() || b.clicked() {
                            self.pos_dirty = true;
                        }
                    } else {
                        glass::text_bold(ui, name_r.x + 8.0, glass::baseline_in(ui, r, 1.0), &e.title.text, glass::INK, 1.0);
                        glass::text_bold(ui, tax_r.x + 8.0, glass::baseline_in(ui, r, 1.0), &format!("{}", e.tax.text), glass::INK, 1.0);
                    }
                }
                if is_master {
                    acts.push(("Save", true, true));
                }
            }
            GuildTab::Skill => {
                let pending_total: i16 = self.skill_pending.iter().map(|(_, n)| *n).sum();
                let remaining = g.skill_point - pending_total;
                let skills = g.skills.clone();
                let note = format!("{remaining} skill point{} to spend", if remaining == 1 { "" } else { "s" });
                let y = glass_sheet::caption(ui, inner.x + 6.0, inner.y, &note);
                let list = Rect::new(inner.x, y, inner.w, inner.y + inner.h - y);
                let mut offset = self.glass_offset;
                let shown = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, list, row_h, &mut offset, skills.len(), None);
                self.glass_offset = offset;
                let mut up = None;
                for (slot, (i, r, _, _, _)) in shown.into_iter().enumerate() {
                    let sk = &skills[i];
                    let pending = self.skill_pending.iter().find(|(x, _)| *x == sk.skill).map_or(0, |(_, n)| *n);
                    let lv = sk.level + pending;
                    glass::row(ui, r, pending > 0);
                    let ic = (r.h - 16.0).min(36.0).floor();
                    glass::image(ui, Rect::new(r.x + 10.0, r.y + (r.h - ic) / 2.0, ic, ic), TextureRef::Named(skill_icon_path(sk.skill).into()), if lv > 0 { glass::WHITE } else { [1.0, 1.0, 1.0, 0.45] });
                    let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
                    glass::text_bold(ui, r.x + ic + 22.0, glass::baseline(ui, t, 1.0), &data.skill_name_for(sk.skill), if lv > 0 { glass::INK } else { glass::INK_SOFT }, 1.0);
                    let kind = if sk.passive { "Passive" } else { "Active" };
                    glass::text(ui, r.x + ic + 22.0, glass::baseline(ui, t + lh + 4.0, 1.0), &format!("Lv {lv} · {kind}"), glass::INK_SOFT, 1.0);
                    if is_master && remaining > 0 && sk.upgradable {
                        let pr = Rect::new(r.x + r.w - 12.0 - touch * 1.4, r.y + (r.h - touch) / 2.0, (touch * 1.4).floor(), touch);
                        if glass::button(ui, WidgetId(G_SECOND_BASE + slot as u32), pr, "+", glass::Kind::Primary) {
                            up = Some(sk.skill);
                        }
                    }
                }
                if let Some(skill) = up {
                    self.adjust_pending(skill, 1);
                }
                if skills.is_empty() {
                    glass_sheet::empty(ui, inner, "No guild skills yet.");
                }
                if is_master {
                    acts.push(("Reset", false, pending_total > 0));
                    acts.push(("Apply", true, pending_total > 0));
                }
                touch_hint = if remaining > 0 && is_master { "" } else { "" };
            }
            GuildTab::Expel => {
                let mut offset = self.glass_offset;
                let shown = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, inner, row_h, &mut offset, g.ban_list.len(), None);
                self.glass_offset = offset;
                for (i, r, _, _, _) in shown {
                    let b = &g.ban_list[i];
                    glass::row(ui, r, false);
                    let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
                    glass::text_bold(ui, r.x + 14.0, glass::baseline(ui, t, 1.0), &b.char_name, glass::INK, 1.0);
                    let reason = glass::fit(ui, &b.reason, r.w - 28.0, 1.0);
                    glass::text(ui, r.x + 14.0, glass::baseline(ui, t + lh + 4.0, 1.0), &reason, glass::INK_SOFT, 1.0);
                }
                if g.ban_list.is_empty() {
                    glass_sheet::empty(ui, inner, "No one has been expelled.");
                }
            }
            GuildTab::Notice => {
                let mut y = inner.y + 8.0;
                glass::text_bold(ui, inner.x + 8.0, glass::baseline(ui, y, 1.0), "Title", glass::INK_SOFT, 1.0);
                y += lh + 6.0;
                if is_master {
                    glass::field(ui, G_SUBJECT_ID, Rect::new(inner.x + 8.0, y, inner.w - 16.0, touch), &mut self.notice_subject_input);
                    y += touch + 14.0;
                    glass::text_bold(ui, inner.x + 8.0, glass::baseline(ui, y, 1.0), "Text", glass::INK_SOFT, 1.0);
                    y += lh + 6.0;
                    glass::field(ui, G_BODY_ID, Rect::new(inner.x + 8.0, y, inner.w - 16.0, touch), &mut self.notice_body_input);
                    acts.push(("Save", true, true));
                } else {
                    let subject = if g.notice_subject.is_empty() { "No notice." } else { &g.notice_subject };
                    glass::text_bold(ui, inner.x + 8.0, glass::baseline(ui, y, glass::TITLE), subject, glass::INK, glass::TITLE);
                    y += glass::line(ui, glass::TITLE) + 12.0;
                    for (k, l) in glass::wrap(ui, &g.notice_body, inner.w - 16.0, glass::BODY).iter().enumerate() {
                        glass::text(ui, inner.x + 8.0, glass::baseline(ui, y + k as f32 * glass::line(ui, glass::BODY), glass::BODY), l, glass::INK, glass::BODY);
                    }
                }
            }
        }

        let labels: Vec<(WidgetId, &str, bool, bool)> = acts.iter().enumerate().map(|(k, (l, p, e))| (WidgetId(G_ACTION_BASE + k as u32), *l, *p, *e)).collect();
        let (tapped, start) = s.actions(ui, &labels);
        if let Some(k) = tapped {
            let picked = self.selected_member.and_then(|gid| g.members.iter().find(|m| m.gid == gid)).cloned();
            match acts[k].0 {
                "Emblem" => events.push(GameEvent::RequestSelectEmblem),
                "Storage" => {
                    events.push(GameEvent::RequestGuildStorage);
                    self.open = false;
                }
                "Whisper" => {
                    if let Some(m) = picked {
                        events.push(GameEvent::RequestWhisper { name: m.name });
                    }
                }
                "Position" => {
                    if let Some(m) = picked {
                        let mut ids: Vec<i32> = g.positions.iter().map(|p| p.id).filter(|&id| id != 0).collect();
                        ids.sort_unstable();
                        if let Some(next) = ids.iter().copied().find(|&id| id > m.position_id).or(ids.first().copied()) {
                            events.push(GameEvent::RequestChangeMemberPosition { aid: m.aid, gid: m.gid, position_id: next });
                        }
                    }
                }
                "Options" => {
                    if let Some(m) = picked {
                        let (x, y) = (s.foot.x + s.foot.w * 0.5, s.foot.y);
                        events.push(GameEvent::ShowGuildMemberMenu { aid: m.aid, gid: m.gid, name: m.name, x, y });
                    }
                }
                "Save" if self.tab == GuildTab::Position => {
                    events.push(GameEvent::RequestChangePositionInfo { positions: self.staged_positions() });
                    self.pos_dirty = false;
                }
                "Save" => events.push(GameEvent::RequestSetGuildNotice {
                    subject: self.notice_subject_input.text.trim().to_string(),
                    body: self.notice_body_input.text.trim().to_string(),
                }),
                "Reset" => self.skill_pending.clear(),
                "Apply" => {
                    for (skill, n) in self.skill_pending.drain(..) {
                        for _ in 0..n {
                            events.push(GameEvent::RequestUpgradeGuildSkill { skill });
                        }
                    }
                }
                _ => {}
            }
        }
        s.hints(ui, start, &[(&[G::LB, G::RB], "Tabs"), (&[G::A], "Pick")], touch_hint);
        if s.close(ui, G_CLOSE_ID) {
            self.open = false;
        }
        events
    }

    fn build_tab_strip(&mut self, ui: &mut UiFrame, x: f32, tab_y: f32) -> Option<GuildTab> {
        fill(ui, x, tab_y, WIN_W, TAB_H, TAB_BAR_BG);
        let mut clicked_tab = None;
        let mut start_x = x;
        for (i, label) in TAB_LABELS.iter().enumerate() {
            let tx = start_x;
            let rect = Rect::new(tx, tab_y + 1.0, TAB_WIDTH[i], TAB_H - 2.0);
            let selected = self.tab as usize == i;
            fill(
                ui,
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                if selected { TAB_ACTIVE } else { TAB_INACTIVE },
            );
            let resp = ui.interact(WidgetId(TAB_BASE_ID + i as u32), rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() && !selected {
                self.tab = GuildTab::from_index(i);
                self.pos_dirty = false;
                self.open_member_dropdown = None;
                clicked_tab = Some(self.tab);
            }
            ui.text(tx + 4.0 + TAB_PAD[i], tab_y + TAB_H - 7.0, label, TEXT);
            start_x = start_x + TAB_WIDTH[i];
        }
        clicked_tab
    }

    fn build_footer(
        &mut self,
        ui: &mut UiFrame,
        guild_present: bool,
        is_master: bool,
        x: f32,
        footer_y: f32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if !guild_present || !is_master {
            return events;
        }
        let show_ok = matches!(self.tab, GuildTab::Position | GuildTab::Notice);
        if !show_ok {
            return events;
        }
        let ok_rect = Rect::new(x + WIN_W - 46.0, footer_y + 4.0, 42.0, 20.0);
        let resp = ui.button(FOOTER_OK_BTN, ok_rect, &OK_BTN, "OK");
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if resp.clicked() {
            match self.tab {
                GuildTab::Position => {
                    events.push(GameEvent::RequestChangePositionInfo {
                        positions: self.staged_positions(),
                    });
                    self.pos_dirty = false;
                }
                GuildTab::Notice => {
                    events.push(GameEvent::RequestSetGuildNotice {
                        subject: self.notice_subject_input.text.trim().to_string(),
                        body: self.notice_body_input.text.trim().to_string(),
                    });
                }
                _ => {}
            }
        }
        events
    }

    fn build_info_tab(
        &self,
        ui: &mut UiFrame,
        guild: Option<&Guild>,
        is_master: bool,
        x: f32,
        cy: f32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(g) = guild else {
            ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
            return events;
        };
        let grf = ui.has_grf_textures;
        let lx = x + 9.0;
        let online = g.members.iter().filter(|m| m.online).count();

        ui.text(lx, cy + 20.0, &format!("Guild Name : {}", g.name), TEXT);
        ui.text(lx, cy + 36.0, &format!("Guild lvl : {}", g.level), TEXT);
        ui.text(
            lx,
            cy + 52.0,
            &format!("Guild Master : {}", g.master_name),
            TEXT,
        );
        let members_text = format!("Members : {} / {}", g.member_num, g.max_member_num);
        ui.text(lx, cy + 68.0, &members_text, TEXT);
        let online_icon_x = lx + ui.atlas.measure_text(&members_text) + 6.0;
        if grf {
            let (v, i) = draw::quad_vertices(online_icon_x, cy + 57.0, 15.0, 15.0, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(GRP_ONLINE_TEX.into()),
            });
        }
        ui.text(online_icon_x + 18.0, cy + 68.0, &online.to_string(), TEXT);
        ui.text(
            lx,
            cy + 84.0,
            &format!("Avg.lvl of Members : {}", g.avg_level),
            TEXT,
        );
        let land = if g.manage_land.is_empty() {
            "-"
        } else {
            &g.manage_land
        };
        ui.text(lx, cy + 100.0, &format!("Territory : {land}"), TEXT);

        ui.text(lx, cy + 137.0, "Tendency :", TEXT);
        Self::draw_tendency(ui, lx + 5.0, cy + 150.0);

        // Right column.
        let rx = x + 301.0;
        ui.text(
            rx,
            cy + 20.0,
            &format!("EXP : {} / {}", g.exp, g.max_exp),
            TEXT,
        );

        ui.text(rx, cy + 52.0, "emblem", TEXT);
        fill(ui, x + 400.0, cy + 32.0, 24.0, 24.0, EMBLEM_BG);
        if g.emblem_loaded {
            let key = nostalre_game::guild::emblem_texture_key(g.gdid, g.emblem_version);
            let (v, i) = draw::quad_vertices(x + 400.0, cy + 32.0, 24.0, 24.0, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(key.into()),
            });
        }
        if is_master {
            let edit_rect = Rect::new(x + 444.0, cy + 36.0, 42.0, 20.0);
            let resp = ui.button(EMBLEM_EDIT_BTN, edit_rect, &EDIT_BTN, "Edit");
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() {
                events.push(GameEvent::RequestSelectEmblem);
            }
        }

        ui.text(rx, cy + 68.0, &format!("Tax Point : {}", g.point), TEXT);

        events.extend(self.build_relation_box(ui, g, rx, cy + 98.0, "Alliance", 0, is_master));
        events.extend(self.build_relation_box(ui, g, rx, cy + 178.0, "Antagonist", 1, is_master));
        events
    }

    fn draw_tendency(ui: &mut UiFrame, gx: f32, gy: f32) {
        let size = 90.0;
        fill(ui, gx, gy, size, size, TENDENCY_BORDER);
        fill(
            ui,
            gx + 1.0,
            gy + 1.0,
            size - 2.0,
            size - 2.0,
            SELECTION_COLOR,
        );
        fill(
            ui,
            gx + size / 2.0 - 1.0,
            gy + 1.0,
            2.0,
            size - 2.0,
            TENDENCY_AXIS,
        );
        fill(
            ui,
            gx + 1.0,
            gy + size / 2.0 - 1.0,
            size - 2.0,
            2.0,
            TENDENCY_AXIS,
        );
        fill(
            ui,
            gx + size / 2.0 - 1.0,
            gy + size / 2.0 - 1.0,
            2.0,
            2.0,
            [1.0; 4],
        );
        let black = [0.0, 0.0, 0.0, 1.0];
        ui.text(gx + size / 2.0 - 3.0, gy - 3.0, "R", black);
        ui.text(gx + size / 2.0 - 3.0, gy + size + 6.0, "W", black);
        ui.text(gx - 9.0, gy + size / 2.0 + 3.0, "V", black);
        ui.text(gx + size + 3.0, gy + size / 2.0 + 3.0, "F", black);
    }

    fn build_relation_box(
        &self,
        ui: &mut UiFrame,
        g: &Guild,
        rx: f32,
        top: f32,
        label: &str,
        relation: i32,
        is_master: bool,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        ui.text(rx, top - 4.0, label, TEXT);
        let box_y = top;
        let box_w = 168.0;
        let box_h = 54.0;
        fill(ui, rx, box_y, box_w, box_h, LISTBOX_BG);
        let want_ally = relation == 0;
        let rows: Vec<(u32, &str)> = g
            .relations
            .iter()
            .filter(|r| (r.relation == 0) == want_ally)
            .map(|r| (r.gdid as u32, r.name.as_str()))
            .collect();
        let id_off = if want_ally { 0 } else { 3 };
        for (i, (gdid, name)) in rows.iter().take(3).enumerate() {
            let ry = box_y + 2.0 + i as f32 * 14.0;
            ui.text(rx + 4.0, ry + 10.0, name, TEXT);
            if is_master {
                let rect = Rect::new(rx, ry, box_w, 13.0);
                if ui
                    .interact(WidgetId(RELATION_ROW_BASE + id_off + i as u32), rect)
                    .right_clicked()
                {
                    events.push(GameEvent::RequestDeleteGuildRelation {
                        gdid: *gdid,
                        relation,
                    });
                }
            }
        }
        events
    }

    fn build_members_tab(
        &mut self,
        ui: &mut UiFrame,
        guild: Option<&Guild>,
        is_master: bool,
        x: f32,
        cy: f32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(g) = guild else {
            ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
            return events;
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let name_x = x + 34.0;
        let pos_x = x + 92.0;
        let job_x = x + 158.0;
        let lv_x = x + 232.0;
        let login_x = x + 260.0;
        let dev_x = x + WIN_W - SCROLLBAR_W - 96.0;
        let tax_x = x + WIN_W - SCROLLBAR_W - 6.0;
        // each cell ends where the next column starts
        let atlas = ui.atlas;
        let cell = |from: f32, to: f32| to - from - 4.0;

        ui.text(name_x, cy + 12.0, "Name", TEXT);
        ui.text(pos_x, cy + 12.0, "Position", TEXT);
        ui.text(job_x, cy + 12.0, "Job", TEXT);
        ui.text(lv_x, cy + 12.0, "Lv", TEXT);
        ui.text(login_x, cy + 12.0, "Last Login", TEXT);
        ui.text(dev_x, cy + 12.0, "Devotion", TEXT);
        ui.text_right(tax_x, cy + 12.0, "Tax", TEXT);
        fill(ui, x + 2.0, cy + HEADER_H, WIN_W - 4.0, 1.0, BORDER);

        let total_exp: i64 = g.members.iter().map(|m| m.contribution_exp as i64).sum();
        let members = g.sorted_members();
        let mut positions_list: Vec<(i32, String)> =
            g.positions.iter().map(|p| (p.id, p.name.clone())).collect();
        positions_list.sort_by_key(|(id, _)| *id);
        let mut overlay: Option<(u32, u32, Rect, Rect)> = None;
        let list_top = cy + HEADER_H + 1.0;
        let list_h = CONTENT_H - HEADER_H - 1.0;
        let visible = (list_h / MEMBER_ROW_H) as usize;
        let max_scroll = members.len().saturating_sub(visible);
        let has_bar = max_scroll > 0;
        let bar_w = if has_bar { SCROLLBAR_W } else { 0.0 };

        if has_bar {
            let content_rect = Rect::new(x, list_top, WIN_W, list_h);
            self.members_scroll = scrollbar::scrollbar(
                ui,
                MEMBERS_SCROLL,
                self.members_scroll,
                visible,
                max_scroll,
                content_rect,
                x + WIN_W - SCROLLBAR_W,
                list_top,
                list_h,
            );
        } else {
            self.members_scroll = 0;
        }

        for row in 0..visible {
            let idx = self.members_scroll + row;
            let Some(m) = members.get(idx) else { break };
            let row_y = list_top + row as f32 * MEMBER_ROW_H;
            let row_rect = Rect::new(x + 2.0, row_y, WIN_W - 4.0 - bar_w, MEMBER_ROW_H);

            if self.selected_member == Some(m.gid) {
                fill(
                    ui,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    SELECTION_COLOR,
                );
            } else if m.online {
                fill(
                    ui,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    ONLINE_ROW_BG,
                );
            }
            fill(
                ui,
                x + 2.0,
                row_y + MEMBER_ROW_H - 1.0,
                WIN_W - 4.0 - bar_w,
                1.0,
                BORDER,
            );

            // Head-sprite cell filled by the client's roster pass.
            self.member_head_slots
                .push((m.gid, [x + 18.0, row_y + 17.0]));

            let (mx, my) = (ui.ctx.mouse_x, ui.ctx.mouse_y);
            let color = if m.online { TEXT } else { OFFLINE_COLOR };
            let baseline = row_y + 22.0;
            ui.text(
                name_x,
                baseline,
                &truncate_to_width(&m.name, cell(name_x, pos_x), atlas),
                color,
            );
            let mut pos_cell_rect: Option<Rect> = None;
            if is_master && m.position_id != 0 {
                let cell = Rect::new(pos_x - 2.0, row_y + 9.0, 62.0, 16.0);
                let dd_blocked = overlay
                    .map(|(_, _, _, lr)| lr.contains(mx, my))
                    .unwrap_or(false);
                self.member_pos_dropdown.open = self.open_member_dropdown == Some(m.gid);
                let dr = self.member_pos_dropdown.show(
                    ui,
                    WidgetId(MEMBER_POS_DROPDOWN_BASE + row as u32),
                    cell,
                    &m.position_name,
                    positions_list.len(),
                    Rect::new(x, cy, WIN_W, CONTENT_H),
                    dd_blocked,
                );
                if dr.toggled {
                    self.open_member_dropdown = self.member_pos_dropdown.open.then_some(m.gid);
                }
                if let Some(list_rect) = dr.overlay_rect {
                    overlay = Some((m.aid, m.gid, cell, list_rect));
                }
                pos_cell_rect = Some(cell);
            } else {
                ui.text(
                    pos_x,
                    baseline,
                    &truncate_to_width(&m.position_name, cell(pos_x, job_x), atlas),
                    color,
                );
            }
            ui.text(
                job_x,
                baseline,
                &truncate_to_width(job_class_name(m.job as u16), cell(job_x, lv_x), atlas),
                color,
            );
            ui.text(lv_x, baseline, &m.level.to_string(), color);
            ui.text(
                login_x,
                baseline,
                &last_login_text(m.online, m.last_login, now),
                color,
            );
            let devotion = if total_exp > 0 {
                (m.contribution_exp as i64 * 100 / total_exp) as i64
            } else {
                0
            };
            ui.text(dev_x, baseline, &format!("{devotion} %"), color);
            ui.text_right(tax_x, baseline, &m.contribution_exp.to_string(), color);

            let target_master = m.position_id == 0;
            let resp = ui.interact(WidgetId(MEMBER_ROW_BASE + row as u32), row_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            let suppress = pos_cell_rect.map(|c| c.contains(mx, my)).unwrap_or(false)
                || overlay
                    .map(|(_, _, _, lr)| lr.contains(mx, my))
                    .unwrap_or(false);
            if resp.clicked() && !suppress {
                self.open_member_dropdown = None;
                self.selected_member = Some(m.gid);
                if is_master && !target_master {
                    events.push(GameEvent::ShowGuildMemberMenu {
                        aid: m.aid,
                        gid: m.gid,
                        name: m.name.clone(),
                        x: mx,
                        y: my,
                    });
                }
            }
            if resp.right_clicked() && !suppress {
                events.push(GameEvent::ShowGuildMemberMenu {
                    aid: m.aid,
                    gid: m.gid,
                    name: m.name.clone(),
                    x: mx,
                    y: my,
                });
            }
        }

        if let Some((aid, gid, _cell, list_rect)) = overlay {
            self.member_pos_overlay = Some((aid, gid, list_rect, positions_list));
        }
        events
    }

    fn render_member_pos_overlay(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some((aid, gid, list_rect, positions)) = self.member_pos_overlay.take() else {
            return events;
        };
        let labels: Vec<&str> = positions.iter().map(|(_, name)| name.as_str()).collect();
        if let Some(idx) =
            self.member_pos_dropdown
                .show_overlay(ui, list_rect, MEMBER_POS_OPTION_BASE, &labels)
        {
            events.push(GameEvent::RequestChangeMemberPosition {
                aid,
                gid,
                position_id: positions[idx].0,
            });
            self.open_member_dropdown = None;
        }
        events
    }

    fn build_position_tab(
        &mut self,
        ui: &mut UiFrame,
        guild_present: bool,
        is_master: bool,
        x: f32,
        cy: f32,
    ) {
        if !guild_present {
            ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
            return;
        }

        let id_x = x + 8.0;
        let title_x = x + 58.0;
        let inv_x = x + 226.0;
        let pun_x = x + 294.0;
        let tax_x = x + WIN_W - SCROLLBAR_W - 60.0;
        ui.text(id_x, cy + 12.0, "Rank", TEXT);
        ui.text(title_x, cy + 12.0, "Position Title", TEXT);
        ui.text(inv_x, cy + 12.0, "Invite", TEXT);
        ui.text(pun_x, cy + 12.0, "Punish", TEXT);
        ui.text(tax_x, cy + 12.0, "Tax", TEXT);
        fill(ui, x + 2.0, cy + HEADER_H, WIN_W - 4.0, 1.0, BORDER);

        let list_top = cy + HEADER_H + 1.0;
        let list_h = CONTENT_H - HEADER_H - 1.0;
        let visible = (list_h / POS_ROW_H) as usize;
        let count = self.pos_edits.len();
        let max_scroll = count.saturating_sub(visible);
        if max_scroll > 0 {
            let content_rect = Rect::new(x, list_top, WIN_W, list_h);
            self.positions_scroll = scrollbar::scrollbar(
                ui,
                POSITION_SCROLL,
                self.positions_scroll,
                visible,
                max_scroll,
                content_rect,
                x + WIN_W - SCROLLBAR_W,
                list_top,
                list_h,
            );
        } else {
            self.positions_scroll = 0;
        }

        for row in 0..visible {
            let idx = self.positions_scroll + row;
            if idx >= count {
                break;
            }
            let row_y = list_top + row as f32 * POS_ROW_H;
            let baseline = row_y + 14.0;
            let pos_id = self.pos_edits[idx].id;
            let is_rank0 = pos_id == 0;

            if is_rank0 {
                fill(
                    ui,
                    x + 2.0,
                    row_y,
                    WIN_W - 2.0 - SCROLLBAR_W,
                    POS_ROW_H - 1.0,
                    SELECTION_COLOR,
                );
            }
            fill(
                ui,
                x + 2.0,
                row_y + POS_ROW_H - 1.0,
                WIN_W - 4.0,
                1.0,
                BORDER,
            );
            ui.text(id_x, baseline, &pos_id.to_string(), TEXT);

            let editable = is_master;
            let right = self.pos_edits[idx].right;
            if editable {
                let title_rect = Rect::new(title_x, row_y + 1.0, 158.0, POS_ROW_H - 2.0);
                let e = &mut self.pos_edits[idx];
                let r = ui.text_input(
                    WidgetId(POS_TITLE_INPUT_BASE + idx as u32),
                    title_rect,
                    &mut e.title,
                    TextInputBg::Gray,
                );
                if r.has_focus() {
                    self.pos_dirty = true;
                }
            } else {
                let name = self.pos_edits[idx].title.text.clone();
                ui.text(title_x, baseline, &name, TEXT);
            }

            let invite_on = right & GUILD_PERM_INVITE != 0;
            let punish_on = right & GUILD_PERM_EXPEL != 0;
            let inv_rect = Rect::new(inv_x, row_y + 4.0, 11.0, 11.0);
            let pun_rect = Rect::new(pun_x, row_y + 4.0, 11.0, 11.0);

            // Rank 0 permissions are fixed; only lower ranks toggle.
            if is_master && !is_rank0 {
                let mut inv = invite_on;
                if ui
                    .checkbox(
                        WidgetId(POS_INVITE_BASE + idx as u32),
                        inv_rect,
                        &mut inv,
                        &CHECKBOX,
                    )
                    .clicked()
                {
                    self.pos_edits[idx].right ^= GUILD_PERM_INVITE;
                    self.pos_dirty = true;
                }
                let mut pun = punish_on;
                if ui
                    .checkbox(
                        WidgetId(POS_PUNISH_BASE + idx as u32),
                        pun_rect,
                        &mut pun,
                        &CHECKBOX,
                    )
                    .clicked()
                {
                    self.pos_edits[idx].right ^= GUILD_PERM_EXPEL;
                    self.pos_dirty = true;
                }
            } else {
                ui.checkbox_display(inv_rect, invite_on, &CHECKBOX);
                ui.checkbox_display(pun_rect, punish_on, &CHECKBOX);
            }

            if editable {
                let tax_rect = Rect::new(tax_x, row_y + 1.0, 30.0, POS_ROW_H - 2.0);
                let e = &mut self.pos_edits[idx];
                let r = ui.text_input(
                    WidgetId(POS_TAX_INPUT_BASE + idx as u32),
                    tax_rect,
                    &mut e.tax,
                    TextInputBg::Gray,
                );
                if r.has_focus() {
                    self.pos_dirty = true;
                }
                ui.text(tax_x + 33.0, baseline, "%", TEXT);
            } else {
                let tax_text = self.pos_edits[idx].tax.text.clone();
                ui.text(tax_x, baseline, &format!("{tax_text} %"), TEXT);
            }
        }
    }

    fn build_skill_tab(
        &mut self,
        ui: &mut UiFrame,
        guild: Option<&Guild>,
        is_master: bool,
        x: f32,
        cy: f32,
        data: &DataTable,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let (skills, skill_point) = match guild {
            Some(g) => (g.skills.clone(), g.skill_point),
            None => {
                ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
                return events;
            }
        };
        if skills.is_empty() {
            ui.text(x + 10.0, cy + 20.0, "No guild skills.", OFFLINE_COLOR);
            return events;
        }

        let footer_h = 27.0;
        let list_h = CONTENT_H - footer_h;
        let visible = (list_h / SKILL_ROW_H) as usize;
        let max_scroll = skills.len().saturating_sub(visible);
        if max_scroll > 0 {
            let content_rect = Rect::new(x, cy, WIN_W, list_h);
            self.skills_scroll = scrollbar::scrollbar(
                ui,
                SKILL_SCROLL,
                self.skills_scroll,
                visible,
                max_scroll,
                content_rect,
                x + WIN_W - SCROLLBAR_W,
                cy + 2.0,
                list_h,
            );
        } else {
            self.skills_scroll = 0;
        }

        let pending_total: i16 = self.skill_pending.iter().map(|(_, n)| *n).sum();
        let remaining = skill_point - pending_total;

        for row in 0..visible {
            let idx = self.skills_scroll + row;
            let Some(s) = skills.get(idx) else { break };
            let row_y = cy + 4.0 + row as f32 * SKILL_ROW_H;
            let pending = self
                .skill_pending
                .iter()
                .find(|(skill, _)| *skill == s.skill)
                .map(|(_, n)| *n)
                .unwrap_or(0);
            let shown_level = s.level + pending;

            let icon_path = skill_icon_path(s.skill);
            let dim = shown_level <= 0;
            let alpha = if dim { 0.5 } else { 1.0 };
            let (v, i) = draw::quad_vertices(x + 15.0, row_y, 24.0, 24.0, [alpha; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(icon_path.into()),
            });

            let name_color = if dim { OFFLINE_COLOR } else { TEXT };
            let display = data.skill_name_for(s.skill);
            ui.text(x + 45.0, row_y + 12.0, &display, name_color);
            ui.text(
                x + 45.0,
                row_y + 25.0,
                &format!("Lv : {shown_level}"),
                name_color,
            );

            if remaining > 0 && s.upgradable {
                let up_rect = Rect::new(x + WIN_W - 76.0, row_y + 4.0, 18.0, 18.0);
                let up = ui.button(
                    WidgetId(SKILL_UP_BASE + row as u32),
                    up_rect,
                    &SKILL_UP_BTN,
                    "+",
                );
                if up.hovered() {
                    ui.any_interactive_hovered = true;
                }
                if up.clicked() {
                    self.adjust_pending(s.skill, 1);
                }
            }
        }

        let footer_y = cy + CONTENT_H - footer_h;
        fill(ui, x + 2.0, footer_y, WIN_W - 4.0, 1.0, BORDER);
        ui.text(
            x + 10.0,
            footer_y + 17.0,
            &format!("Skill Points: {remaining}"),
            TEXT,
        );
        if is_master && pending_total > 0 {
            let apply_rect = Rect::new(x + WIN_W - 100.0, footer_y + 4.0, 42.0, 20.0);
            let apply = ui.button(SKILL_APPLY_BTN, apply_rect, &APPLY_BTN, "Apply");
            if apply.hovered() {
                ui.any_interactive_hovered = true;
            }
            if apply.clicked() {
                for (skill, n) in self.skill_pending.drain(..) {
                    for _ in 0..n {
                        events.push(GameEvent::RequestUpgradeGuildSkill { skill });
                    }
                }
            }
            let reset_rect = Rect::new(x + WIN_W - 50.0, footer_y + 4.0, 42.0, 20.0);
            let reset = ui.button(SKILL_RESET_BTN, reset_rect, &RESET_BTN, "Reset");
            if reset.hovered() {
                ui.any_interactive_hovered = true;
            }
            if reset.clicked() {
                self.skill_pending.clear();
            }
        }
        events
    }

    fn adjust_pending(&mut self, skill: SkillEnum, delta: i16) {
        if let Some(entry) = self.skill_pending.iter_mut().find(|(s, _)| *s == skill) {
            entry.1 += delta;
            if entry.1 <= 0 {
                self.skill_pending.retain(|(s, _)| *s != skill);
            }
        } else if delta > 0 {
            self.skill_pending.push((skill, delta));
        }
    }

    fn build_expel_tab(&self, ui: &mut UiFrame, guild: Option<&Guild>, x: f32, cy: f32) {
        let Some(g) = guild else {
            ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
            return;
        };
        let name_x = x + 8.0;
        let reason_x = x + 110.0;
        ui.text(name_x, cy + 12.0, "Name", TEXT);
        ui.text(reason_x, cy + 12.0, "The Reason of Expulsion", TEXT);
        fill(ui, x + 2.0, cy + HEADER_H, WIN_W - 4.0, 1.0, BORDER);
        fill(ui, reason_x - 4.0, cy, 1.0, CONTENT_H, BORDER);

        if g.ban_list.is_empty() {
            ui.text(
                x + 10.0,
                cy + HEADER_H + 18.0,
                "No expelled members.",
                OFFLINE_COLOR,
            );
            return;
        }
        let row_h = 18.0;
        let visible = ((CONTENT_H - HEADER_H) / row_h) as usize;
        for (i, b) in g.ban_list.iter().take(visible).enumerate() {
            let row_y = cy + HEADER_H + 1.0 + i as f32 * row_h;
            ui.text(name_x, row_y + 13.0, &b.char_name, TEXT);
            ui.text(reason_x, row_y + 13.0, &b.reason, TEXT);
            fill(ui, x + 2.0, row_y + row_h - 1.0, WIN_W - 4.0, 1.0, BORDER);
        }
    }

    fn build_notice_tab(
        &mut self,
        ui: &mut UiFrame,
        guild: Option<&Guild>,
        is_master: bool,
        x: f32,
        cy: f32,
    ) {
        if guild.is_none() {
            ui.text(x + 10.0, cy + 20.0, "Not in a guild.", OFFLINE_COLOR);
            return;
        }
        ui.text(x + 9.0, cy + 23.0, "Title", TEXT);
        let subj_rect = Rect::new(x + 50.0, cy + 13.0, WIN_W - 60.0, 16.0);
        ui.text(x + 9.0, cy + 46.0, "Contents", TEXT);
        let body_rect = Rect::new(x + 9.0, cy + 52.0, WIN_W - 18.0, CONTENT_H - 68.0);

        if is_master {
            ui.text_input(
                NOTICE_SUBJECT_INPUT,
                subj_rect,
                &mut self.notice_subject_input,
                TextInputBg::Gray,
            );
            self.multiline_input(ui, body_rect);
        } else {
            let (subject, body) = {
                let g = guild.unwrap();
                (g.notice_subject.clone(), g.notice_body.clone())
            };
            fill(
                ui,
                subj_rect.x,
                subj_rect.y,
                subj_rect.w,
                subj_rect.h,
                INPUT_BG,
            );
            ui.text(subj_rect.x + 4.0, subj_rect.y + 12.0, &subject, TEXT);
            fill(
                ui,
                body_rect.x,
                body_rect.y,
                body_rect.w,
                body_rect.h,
                INPUT_BG,
            );
            for (i, line) in wrap_text(&body, 60).iter().enumerate() {
                ui.text(
                    body_rect.x + 4.0,
                    body_rect.y + 13.0 + i as f32 * 14.0,
                    line,
                    TEXT,
                );
            }
        }
    }

    fn multiline_input(&mut self, ui: &mut UiFrame, rect: Rect) {
        fill(ui, rect.x, rect.y, rect.w, rect.h, INPUT_BG);
        let resp = ui.interact(NOTICE_BODY_INPUT, rect);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if resp.has_focus() {
            self.notice_body_input.process_keys(ui.ctx);
        }
        let focused = resp.has_focus();
        let lines = wrap_text(&self.notice_body_input.text, 60);
        let line_count = lines.len().max(1);
        for (i, line) in lines.iter().enumerate() {
            ui.text(rect.x + 4.0, rect.y + 13.0 + i as f32 * 14.0, line, TEXT);
        }
        if focused && (ui.elapsed_secs % 1.0) < 0.5 {
            let last = lines.last().map(|s| s.as_str()).unwrap_or("");
            let caret_x = rect.x + 4.0 + ui.atlas.measure_text(last);
            let caret_y = rect.y + 3.0 + (line_count - 1) as f32 * 14.0;
            fill(ui, caret_x, caret_y, 1.0, 12.0, TEXT);
        }
    }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.chars().count() <= max_chars {
            lines.push(raw_line.to_string());
            continue;
        }
        let mut current = String::new();
        for word in raw_line.split(' ') {
            if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars
            {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

/// A member's last login for the member list: "Online", "Today", "1 day ago", "N days ago", or "" when unknown.
fn last_login_text(online: bool, last_login: u32, now: u64) -> String {
    const DAY: u64 = 24 * 60 * 60;
    if online {
        return "Online".into();
    }
    if last_login == 0 {
        return String::new();
    }
    match now.saturating_sub(last_login as u64) / DAY {
        0 => "Today".into(),
        1 => "1 day ago".into(),
        days => format!("{days} days ago"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_login_reads_in_days() {
        let now = 1_760_000_000;
        assert_eq!(last_login_text(true, 0, now), "Online");
        assert_eq!(last_login_text(false, 0, now), "");
        assert_eq!(last_login_text(false, 1_760_000_000 - 3600, now), "Today");
        assert_eq!(
            last_login_text(false, 1_760_000_000 - 30 * 3600, now),
            "1 day ago"
        );
        assert_eq!(
            last_login_text(false, 1_760_000_000 - 10 * 86400, now),
            "10 days ago"
        );
    }
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::guild::GuildRelation;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn right_click_alliance_row_requests_delete() {
        let mut win = GuildWindow::new();
        win.open();
        let mut guild = Guild::default();
        guild.gdid = 1;
        guild.master_name = "Me".to_string();
        guild.relations = vec![GuildRelation {
            gdid: 42,
            name: "Allies".to_string(),
            relation: 0,
        }];
        let mut character = Character::new();
        character.name = "Me".to_string();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let win_x = 80.0;
        let win_y = 50.0;
        let content_y = win_y + TITLE_H + TAB_H;
        let alliance_row_y = content_y + 98.0 + 2.0;
        ctx.mouse_x = win_x + 301.0 + 168.0 / 2.0;
        ctx.mouse_y = alliance_row_y + 13.0 / 2.0;
        ctx.mouse_right_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
        build_ctx.guild = Some(&guild);
        build_ctx.local_gid = 1;
        let events = win.build(&mut ui, &mut build_ctx);

        assert!(
            events.iter().any(|e| matches!(
                e,
                GameEvent::RequestDeleteGuildRelation {
                    gdid: 42,
                    relation: 0
                }
            )),
            "expected delete-relation event, got {events:?}"
        );
    }

    #[test]
    fn allocating_a_point_to_a_passive_guild_skill_requests_the_upgrade() {
        let mut win = GuildWindow::new();
        win.open();
        win.tab = GuildTab::Skill;
        let mut guild = Guild::default();
        guild.gdid = 1;
        guild.master_name = "Me".to_string();
        guild.skill_point = 1;
        guild.skills = vec![nostalre_game::guild::GuildSkill {
            skill: SkillEnum::GdApproval,
            level: 0,
            sp_cost: 0,
            attack_range: 0,
            upgradable: true,
            passive: true,
        }];
        let mut character = Character::new();
        character.name = "Me".to_string();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let win_x = 80.0;
        let win_y = 50.0;
        let content_y = win_y + TITLE_H + TAB_H;

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = win_x + WIN_W - 76.0 + 9.0;
        ctx.mouse_y = content_y + 4.0 + 4.0 + 9.0;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
        build_ctx.guild = Some(&guild);
        build_ctx.local_gid = 1;
        win.build(&mut ui, &mut build_ctx);
        assert_eq!(win.skill_pending, vec![(SkillEnum::GdApproval, 1)]);

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = win_x + WIN_W - 100.0 + 21.0;
        ctx.mouse_y = content_y + CONTENT_H - 27.0 + 4.0 + 10.0;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
        build_ctx.guild = Some(&guild);
        build_ctx.local_gid = 1;
        let events = win.build(&mut ui, &mut build_ctx);

        assert!(
            events.iter().any(|e| matches!(
                e,
                GameEvent::RequestUpgradeGuildSkill {
                    skill: SkillEnum::GdApproval
                }
            )),
            "expected upgrade event, got {events:?}"
        );
    }

    /// fx2 (rv2 F5): no guild: the glass sheet stays open with its empty state and no tabs
    #[test]
    fn no_guild_shows_an_empty_state_without_tabs() {
        let mut win = GuildWindow::new();
        win.open();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.pad_targets = true;
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
            win.build_glass(&mut ui, &mut build_ctx, false);
        }
        nostalre_ui::frame::finish_pad_targets(&mut state);
        assert!(win.is_open());
        let ids: Vec<u32> = nostalre_ui::frame::pad_targets_of(&state).iter().map(|t| t.id).collect();
        assert!(!ids.iter().any(|&id| (G_TAB_BASE..G_TAB_BASE + 6).contains(&id)), "{ids:?}");
    }
}
