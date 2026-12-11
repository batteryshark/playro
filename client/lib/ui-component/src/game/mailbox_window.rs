use super::input_dialog::{InputDialog, InputDialogConfig, InputDialogLayout, InputDialogResult};
use super::inventory_window::INV_WINDOW_ID;
use crate::helper::dialog_container::DialogContainer;
use crate::helper::format::truncate_to_width;
use crate::helper::window_chrome::text_color;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::character::Character;
use nostalre_game::data_table::DataTable;
use nostalre_game::event::GameEvent;
use nostalre_game::mail::{
    ComposeItem, MAIL_BODY_MAX, MAIL_ITEMS_MAX, MAIL_ROWS_PER_PAGE, MAIL_TITLE_MAX, MAIL_TO_MAX,
    MailboxMode, format_expiry,
};
use nostalre_ui::draw::{self, DrawCall, TexturePath, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const MAILBOX_WINDOW_ID: WidgetId = WidgetId(3900);
const MAIL_CLOSE_BTN_ID: WidgetId = WidgetId(3901);
const MAIL_INBOX_BTN_ID: WidgetId = WidgetId(3902);
const MAIL_WRITE_BTN_ID: WidgetId = WidgetId(3903);
const MAIL_PREV_PAGE_ID: WidgetId = WidgetId(3904);
const MAIL_NEXT_PAGE_ID: WidgetId = WidgetId(3905);
const ROW_TITLE_BASE: u32 = 3910;
const ROW_SENDER_BASE: u32 = 3920;
const TO_INPUT_ID: WidgetId = WidgetId(3930);
const TITLE_INPUT_ID: WidgetId = WidgetId(3931);
const BODY_INPUT_ID: WidgetId = WidgetId(3932);
const ZENY_INPUT_ID: WidgetId = WidgetId(3934);
const ITEM_SLOT_ID: WidgetId = WidgetId(3935);
const SEND_BTN_ID: WidgetId = WidgetId(3936);
const CANCEL_BTN_ID: WidgetId = WidgetId(3937);
const AMOUNT_DIALOG_ID: WidgetId = WidgetId(3938);
// pE (handheld): the glass mail's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8050);
const G_TAB_INBOX_ID: WidgetId = WidgetId(8051);
const G_TAB_WRITE_ID: WidgetId = WidgetId(8052);
const G_LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(8053), WidgetId(8054));
const G_BODY_SCROLL: (WidgetId, WidgetId) = (WidgetId(8055), WidgetId(8056));
const G_BAG_SCROLL: (WidgetId, WidgetId) = (WidgetId(8057), WidgetId(8058));
const G_ROW_BASE: u32 = 8060; // 8060..8079
const G_BAG_BASE: u32 = 8080; // 8080..8099
const G_ACTION_BASE: u32 = 8100; // 8100..8104
const G_TO_ID: WidgetId = WidgetId(8105);
const G_TITLE_ID: WidgetId = WidgetId(8106);
const G_BODY_ID: WidgetId = WidgetId(8107);
const G_ZENY_ID: WidgetId = WidgetId(8108);
const G_ROWS_MAX: usize = 20;
// mC: the opened mail's attachments (the zeny and five items) and the letter's items
const G_ATTACH_BASE: u32 = 8109; // 8109..8114
const G_CHIP_BASE: u32 = 8115; // 8115..8119

/// mC: the window closes: a letter being written is cancelled with the server (writing keeps the player from
/// walking)
fn close_mailbox(character: &mut Character) -> Vec<GameEvent> {
    let writing = character.mail.compose.writing;
    character.mail.window_open = false;
    character.mail.read_open = false;
    character.mail.switch_to_inbox();
    if writing {
        vec![GameEvent::RequestMailCancelWrite]
    } else {
        Vec::new()
    }
}

/// mC: Write shown and no letter begun with the server: begin one (RODEX takes items only on a letter begun);
/// once, until the answer
fn begin_writing(character: &mut Character) -> Vec<GameEvent> {
    let mail = &mut character.mail;
    if mail.mode != MailboxMode::Compose || mail.compose.writing || mail.compose.begun {
        return Vec::new();
    }
    mail.compose.begun = true;
    vec![GameEvent::RequestMailBeginWrite { to: String::new() }]
}

/// mC: a parcel's mark (items attached): a small box with a band
fn glass_parcel(ui: &mut UiFrame, r: Rect) {
    use crate::glass;
    glass::push(ui, glass::rounded(r, 3.0, glass::rgba(196, 150, 96, 1.0)));
    glass::fill(ui, Rect::new(r.x + r.w / 2.0 - 1.5, r.y, 3.0, r.h), glass::rgba(120, 80, 40, 1.0));
    glass::fill(ui, Rect::new(r.x, r.y + r.h * 0.35, r.w, 2.0), glass::rgba(120, 80, 40, 1.0));
}

fn set_input(input: &mut TextInput, text: String) {
    input.cursor_pos = text.chars().count();
    input.text = text;
}

const BG_INBOX_TEX: &str = nostalre_resources::ui::basic::MAILLIST1_BG;
const BG_COMPOSE_TEX: &str = nostalre_resources::ui::basic::MAILLIST2_BG;
const ENVELOPE_TEX: &str = nostalre_resources::ui::basic::ENVELOP;

macro_rules! btn {
    ($normal:expr, $active:expr) => {
        ButtonTextures {
            normal: $normal,
            hover: $active,
            pressed: $active,
        }
    };
}

use nostalre_resources::ui::basic as basic_tex;

const CLOSE_BTN: ButtonTextures = btn!(basic_tex::BTN_CLOSE2, basic_tex::BTN_CLOSE2_A);
const SEND_BTN: ButtonTextures = btn!(basic_tex::BTN_SEND, basic_tex::BTN_SEND_A);
const CANCEL_BTN: ButtonTextures = btn!(basic_tex::BTN_CANCEL2, basic_tex::BTN_CANCEL2_A);

const WIN_W: f32 = 300.0;
const WIN_H: f32 = 400.0;
const TITLE_H: f32 = 16.0;

const BTN_COL_W: f32 = 22.0;
const LIST_X_OFF: f32 = BTN_COL_W + 4.0;
const LIST_TOP_OFF: f32 = TITLE_H + 6.0;
const ROW_H: f32 = 50.5;
const ENVELOPE_W: f32 = 16.0;
const ENVELOPE_H: f32 = 11.0;
const PAGER_H: f32 = 18.0;

const LABEL_COLOR: [f32; 4] = [0.48, 0.40, 0.34, 1.0];
const READ_COLOR: [f32; 4] = [0.55, 0.50, 0.46, 1.0];

fn draw_tex(ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32, tex: impl Into<TexturePath>) {
    let (v, i) = draw::quad_vertices(x, y, w, h, [1.0, 1.0, 1.0, 1.0]);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::Named(tex.into()),
    });
}

pub struct MailboxWindow {
    pub has_grf_textures: bool,
    to_input: TextInput,
    title_input: TextInput,
    body_input: TextInput,
    zeny_input: TextInput,
    container: DialogContainer,
    amount_dialog: Option<(ComposeItem, InputDialog)>,
    last_mode: MailboxMode,
    /// pE (handheld): the glass lists' first rows shown (inbox, the opened mail's lines, the bag), the mail picked
    glass_offset: [usize; 3],
    glass_picked: Option<u64>,
}

impl Default for MailboxWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl MailboxWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            to_input: TextInput::new(MAIL_TO_MAX, false),
            title_input: TextInput::new(MAIL_TITLE_MAX, false),
            body_input: TextInput::new(MAIL_BODY_MAX, false),
            zeny_input: TextInput::new(9, false).with_numeric_only(true),
            container: DialogContainer::new(),
            amount_dialog: None,
            last_mode: MailboxMode::Inbox,
            glass_offset: [0; 3],
            glass_picked: None,
        }
    }

    fn clear_compose_inputs(&mut self) {
        set_input(&mut self.to_input, String::new());
        set_input(&mut self.title_input, String::new());
        set_input(&mut self.body_input, String::new());
        set_input(&mut self.zeny_input, String::new());
        self.amount_dialog = None;
    }
}

impl Window for MailboxWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
        self.container.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        self.container.set_texture_sizes(size_fn);
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, WIN_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            BG_INBOX_TEX,
            BG_COMPOSE_TEX,
            ENVELOPE_TEX,
            CLOSE_BTN.normal,
            CLOSE_BTN.hover,
            SEND_BTN.normal,
            SEND_BTN.hover,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
        ];
        paths.extend(InputDialog::grf_texture_paths());
        paths
    }
}

impl InGameWindow for MailboxWindow {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.amount_dialog.is_some()
    }

    fn wants_escape(&self, ctx: &BuildCtx) -> bool {
        ctx.character.mail.window_open
    }

    fn on_escape(&mut self, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.amount_dialog.is_some() {
            self.amount_dialog = None;
            return Vec::new();
        }
        close_mailbox(ctx.character)
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let character = &mut *ctx.character;
        let data = ctx.data;
        if !character.mail.window_open {
            self.clear_compose_inputs();
            return Vec::new();
        }
        let mut events = Vec::new();

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);

        let mode = character.mail.mode;
        if mode != self.last_mode {
            self.last_mode = mode;
            if mode == MailboxMode::Inbox {
                self.clear_compose_inputs();
            }
        }
        // Consume a reply prefill produced by the read window.
        if let Some((to, title)) = character.mail.compose_prefill.take() {
            set_input(&mut self.to_input, to);
            set_input(&mut self.title_input, title);
        }

        if crate::glass_sheet::glass_look() {
            events.extend(self.build_glass(ui, ctx));
            return events;
        }
        let character = &mut *ctx.character;

        if let Some((_, dialog)) = &self.amount_dialog {
            ui.set_modal(&[dialog.win_id()]);
        }

        let win = ui.window_at(MAILBOX_WINDOW_ID, WIN_W, WIN_H, TITLE_H, 260.0, 60.0);
        let (x, y) = (win.x, win.y);
        ui.interact(MAILBOX_WINDOW_ID, Rect::new(x, y, WIN_W, WIN_H));

        let bg = if mode == MailboxMode::Inbox {
            BG_INBOX_TEX
        } else {
            BG_COMPOSE_TEX
        };
        if grf {
            draw_tex(ui, x, y, WIN_W, WIN_H, bg);
        } else {
            crate::helper::fallback::window_body(ui, x, y, WIN_W, WIN_H);
            crate::helper::fallback::titlebar(ui, x, y, WIN_W, TITLE_H);
        }
        let title = if mode == MailboxMode::Inbox {
            "Mail"
        } else {
            "Write mail"
        };
        ui.text(x + 25.0, y + TITLE_H - 4.0, title, tc);

        // Close button (top-right).
        let close_rect = Rect::new(x + WIN_W - 17.0, y + 3.0, 16.0, 11.0);
        if ui
            .button(MAIL_CLOSE_BTN_ID, close_rect, &CLOSE_BTN, "x")
            .clicked()
        {
            events.extend(close_mailbox(character));
            ui.has_grf_textures = prev_grf;
            return events;
        }

        // Inbox / Write tabs on the left column.
        let inbox_zone = Rect::new(x + 2.0, y + TITLE_H + 4.0, BTN_COL_W, 58.0);
        let write_zone = Rect::new(x + 2.0, y + TITLE_H + 64.0, BTN_COL_W, 58.0);
        let inbox_resp = ui.interact(MAIL_INBOX_BTN_ID, inbox_zone);
        let write_resp = ui.interact(MAIL_WRITE_BTN_ID, write_zone);
        if inbox_resp.hovered() || write_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if !grf {
            crate::helper::fallback::cell(
                ui,
                inbox_zone.x,
                inbox_zone.y,
                inbox_zone.w,
                inbox_zone.h,
                mode == MailboxMode::Inbox,
            );
            crate::helper::fallback::cell(
                ui,
                write_zone.x,
                write_zone.y,
                write_zone.w,
                write_zone.h,
                mode == MailboxMode::Compose,
            );
            ui.text(inbox_zone.x + 3.0, inbox_zone.y + 30.0, "In", tc);
            ui.text(write_zone.x + 3.0, write_zone.y + 30.0, "Wr", tc);
        }
        if inbox_resp.clicked() && mode != MailboxMode::Inbox {
            events.push(GameEvent::RequestMailCancelWrite);
            character.mail.switch_to_inbox();
            self.clear_compose_inputs();
            events.push(GameEvent::RequestMailList);
        }
        if write_resp.clicked() && mode != MailboxMode::Compose {
            character.mail.mode = MailboxMode::Compose;
        }
        events.extend(begin_writing(character));

        if mode == MailboxMode::Inbox {
            events.extend(self.build_inbox(ui, character, x, y, tc));
        } else {
            events.extend(self.build_compose(ui, character, data, x, y, grf));
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl MailboxWindow {
    /// mC (handheld): the mailbox as one glass sheet over RODEX. Inbox: the mails as rows (unread dot, sender, the
    /// title, a coin / a box where zeny or items are attached, how long the server keeps it), the one opened read
    /// beside them (from, title, the text scrolling, the zeny and each item attached; R3 / a long press an item's
    /// information) with Delete (once nothing is attached), Reply and Take (the zeny and the items). Write: To,
    /// Title, the text and zeny as fields, the letter's items as chips (up to five; a tap takes one off), the bag's
    /// items as rows (a tap attaches the whole stack), the postage; Cancel, Send. Wide, the two panes side by side;
    /// upright (taller than wide) the list over the reading pane. Controller: the D-pad walks rows, fields, chips and
    /// pills (glass_sheet), A taps, B closes, LB/RB Inbox / Write
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let data = ctx.data;
        let character = &mut *ctx.character;
        let mut mode = character.mail.mode;
        // LB / RB: the other tab
        crate::glass_sheet::offer_shoulder_tabs(ui, MAILBOX_WINDOW_ID);
        if crate::glass_sheet::shoulder_step(ui, MAILBOX_WINDOW_ID) != 0 {
            mode = if mode == MailboxMode::Inbox { MailboxMode::Compose } else { MailboxMode::Inbox };
            events.extend(self.switch_mode(character, mode));
        }
        let title = if mode == MailboxMode::Inbox { "Mail" } else { "Write mail" };
        let s = glass_sheet::open(ui, MAILBOX_WINDOW_ID, title, (1100.0, 620.0));
        let c = s.content;
        let touch = s.touch;
        let tw = 150.0_f32.min((c.w - 10.0) / 2.0).floor();
        if glass::tab(ui, G_TAB_INBOX_ID, Rect::new(c.x, c.y, tw, touch), "Inbox", mode == MailboxMode::Inbox) && mode != MailboxMode::Inbox {
            mode = MailboxMode::Inbox;
            events.extend(self.switch_mode(character, mode));
        }
        if glass::tab(ui, G_TAB_WRITE_ID, Rect::new(c.x + tw + 10.0, c.y, tw, touch), "Write", mode == MailboxMode::Compose) && mode != MailboxMode::Compose {
            mode = MailboxMode::Compose;
            events.extend(self.switch_mode(character, mode));
        }
        events.extend(begin_writing(character));
        // the unread count beside the tabs
        let unread = character.mail.inbox.iter().filter(|m| !m.read).count();
        if unread > 0 {
            let label = format!("{unread} unread");
            glass::text(ui, c.x + 2.0 * tw + 26.0, glass::baseline_in(ui, Rect::new(c.x, c.y, tw, touch), 0.9), &label, glass::INK_SOFT, 0.9);
        }
        let top = c.y + touch + glass_sheet::GAP;
        let body = Rect::new(c.x, top, c.w, c.y + c.h - top);
        // upright: the list over the pane
        let stacked = body.w < body.h * 1.1;
        let (left, right) = if stacked {
            let lh = ((body.h - glass_sheet::GAP) * 0.42).floor();
            (Rect::new(body.x, body.y, body.w, lh), Rect::new(body.x, body.y + lh + glass_sheet::GAP, body.w, body.h - lh - glass_sheet::GAP))
        } else {
            let lw = ((body.w - glass_sheet::GAP) * 0.42).floor();
            (Rect::new(body.x, body.y, lw, body.h), Rect::new(body.x + lw + glass_sheet::GAP, body.y, body.w - lw - glass_sheet::GAP, body.h))
        };
        glass::face(ui, left, 14.0);
        glass::face(ui, right, 14.0);
        let lh = glass::line(ui, 1.0);
        let row_h = (2.0 * lh + 16.0).max(touch).ceil();

        let mut acts: Vec<(&str, bool, bool)> = Vec::new();
        let mut touch_hint = String::new();
        let take_label: String;
        if mode == MailboxMode::Inbox {
            if let Some(o) = &character.mail.opened {
                self.glass_picked = Some(o.mail_id);
            }
            // fx2 (rv2 F51): nothing picked yet: the first unread letter opens (the pane was blank until a tap)
            if character.mail.opened.is_none()
                && self.glass_picked.is_none()
                && let Some(m) = first_unread(&character.mail.inbox)
            {
                self.glass_picked = Some(m.mail_id);
                self.glass_offset[1] = 0;
                events.push(GameEvent::RequestMailOpen { mail_id: m.mail_id, open_type: m.open_type });
            }
            // ux: the count only when there is mail (the empty state says it otherwise)
            let y = match character.mail.inbox.len() {
                0 => left.y + 10.0,
                1 => glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "1 mail"),
                n => glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, &format!("{n} mails")),
            };
            let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
            let total = character.mail.inbox.len();
            let mut offset = self.glass_offset[0];
            let picked_at = self.glass_picked.and_then(|id| character.mail.inbox.iter().position(|m| m.mail_id == id));
            let shown = glass_sheet::rows(ui, G_LIST_SCROLL, G_ROW_BASE, G_ROWS_MAX, area, row_h, &mut offset, total, picked_at);
            self.glass_offset[0] = offset;
            for (i, r, tapped, _, _) in shown {
                let m = &character.mail.inbox[i];
                glass::row(ui, r, self.glass_picked == Some(m.mail_id));
                if !m.read {
                    glass::push(ui, glass::rounded(Rect::new(r.x + 10.0, r.y + 14.0, 10.0, 10.0), 5.0, glass::BLUE_BOTTOM));
                }
                let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
                let expiry = format_expiry(m.expires_in);
                let dw = glass::measure(ui, &expiry, 0.85);
                glass::text(ui, r.x + r.w - 10.0 - dw, glass::baseline(ui, t, 0.85), &expiry, glass::INK_SOFT, 0.85);
                let ink = if m.read { glass::INK_SOFT } else { glass::INK };
                let sender = if m.sender.is_empty() { "(no sender)".to_string() } else { m.sender.clone() };
                let sender = glass::fit_bold(ui, &sender, r.w - 46.0 - dw, 1.0);
                glass::text_bold(ui, r.x + 28.0, glass::baseline(ui, t, 1.0), &sender, ink, 1.0);
                // what is attached, at the end of the title line
                let mut marks = 0.0;
                let my = t + lh + 4.0 + (lh - 18.0) / 2.0;
                if m.has_items() {
                    marks += 26.0;
                    glass_parcel(ui, Rect::new(r.x + r.w - 10.0 - marks + 8.0, my, 18.0, 18.0));
                }
                if m.has_zeny() {
                    marks += 26.0;
                    glass::coin(ui, Rect::new(r.x + r.w - 10.0 - marks + 8.0, my, 18.0, 18.0));
                }
                let title = glass::fit(ui, &m.title, r.w - 40.0 - marks, 1.0);
                glass::text(ui, r.x + 28.0, glass::baseline(ui, t + lh + 4.0, 1.0), &title, ink, 1.0);
                if tapped {
                    self.glass_picked = Some(m.mail_id);
                    self.glass_offset[1] = 0;
                    events.push(GameEvent::RequestMailOpen { mail_id: m.mail_id, open_type: m.open_type });
                }
            }
            if total == 0 {
                glass_sheet::empty(ui, area, "No mail");
            }
            // fx2 (rv2 F16): the reading pane's empty state (no mail at all, or none open)
            if character.mail.opened.is_none() {
                let (title, help) = if total == 0 {
                    ("No mail", "Letters from other players and from the game, with zeny or items attached, arrive here.")
                } else {
                    ("No letter open", "Pick a letter from the list to read it.")
                };
                glass_sheet::empty_state(ui, glass::inset(right, 8.0), Some(glass_sheet::icons::MAIL), title, help, None);
            }
            // the mail opened
            let px = right.x + 16.0;
            let pw = right.w - 32.0;
            match character.mail.opened.clone() {
                Some(o) => {
                    let mut y = right.y + 12.0;
                    let from = glass::fit(ui, &format!("From {}", o.sender), pw, 1.0);
                    glass::text(ui, px, glass::baseline(ui, y, 1.0), &from, glass::INK_SOFT, 1.0);
                    y += lh + 6.0;
                    let t = glass::fit_bold(ui, &o.title, pw, glass::TITLE);
                    glass::text_bold(ui, px, glass::baseline(ui, y, glass::TITLE), &t, glass::INK, glass::TITLE);
                    y += glass::line(ui, glass::TITLE) + 6.0;
                    glass::rule(ui, px, y, pw);
                    y += 10.0;
                    // the attachments: one tile each (the zeny, then the items), in rows across the pane's foot
                    let tiles = usize::from(o.zeny > 0) + o.items.len();
                    let per_row = ((pw + 10.0) / 230.0).floor().max(1.0) as usize;
                    let tile_rows = tiles.div_ceil(per_row);
                    let attach_h = if tiles > 0 { tile_rows as f32 * (touch + 8.0) + 4.0 } else { 0.0 };
                    let text_box = Rect::new(px, y, pw, (right.y + right.h - 12.0 - attach_h - y).max(lh));
                    let lines: Vec<String> = o.body.split('\n').flat_map(|l| glass::wrap(ui, l, pw - glass::PANE_BAR - 6.0, glass::BODY)).collect();
                    self.glass_offset[1] = glass::scrolled_lines(ui, G_BODY_SCROLL, text_box, &lines, self.glass_offset[1], glass::INK, glass::BODY);
                    let tile_w = ((pw - (per_row as f32 - 1.0) * 10.0) / per_row as f32).floor();
                    let ay = right.y + right.h - 12.0 - attach_h + 4.0;
                    let mut k = 0usize;
                    let place = |k: usize| Rect::new(px + (k % per_row) as f32 * (tile_w + 10.0), ay + (k / per_row) as f32 * (touch + 8.0), tile_w, touch);
                    if o.zeny > 0 {
                        let r = place(k);
                        k += 1;
                        let resp = ui.interact(WidgetId(G_ATTACH_BASE), r);
                        glass::tile(ui, r, false);
                        glass::coin(ui, Rect::new(r.x + 10.0, r.y + (r.h - 18.0) / 2.0, 18.0, 18.0));
                        let label = format!("{} z", crate::helper::format::format_thousands(o.zeny.min(i64::MAX as u64) as i64));
                        glass::text_bold(ui, r.x + 36.0, glass::baseline_in(ui, r, 1.0), &label, glass::INK, 1.0);
                        if resp.clicked() {
                            events.push(GameEvent::RequestMailTake { mail_id: o.mail_id, open_type: o.open_type, zeny: true });
                        }
                    }
                    for it in &o.items {
                        let r = place(k);
                        let resp = ui.interact(WidgetId(G_ATTACH_BASE + k as u32), r);
                        k += 1;
                        glass::tile(ui, r, false);
                        let name = data.item_name.as_ref().map(|t| t.get_name_or_id_for(it.nameid, it.identified)).unwrap_or_else(|| format!("Item #{}", it.nameid));
                        let ic = (touch - 12.0).min(32.0);
                        glass_sheet::icon(ui, Rect::new(r.x + 8.0, r.y + (r.h - ic) / 2.0, ic, ic), data.item_icon_path(it.nameid), false);
                        let label = if it.refine > 0 { format!("+{} {name}", it.refine) } else { name.clone() };
                        let label = if it.amount > 1 { format!("{label} × {}", it.amount) } else { label };
                        let label = glass::fit_bold(ui, &label, r.w - ic - 24.0, 0.9);
                        glass::text_bold(ui, r.x + ic + 16.0, glass::baseline_in(ui, r, 0.9), &label, glass::INK, 0.9);
                        if resp.right_clicked() {
                            let res = data.item_resource.as_ref().and_then(|t| t.get_resource_name_for(it.nameid, it.identified).map(|s| s.to_string()));
                            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(it.to_item(name, res)) });
                        } else if resp.clicked() {
                            events.push(GameEvent::RequestMailTake { mail_id: o.mail_id, open_type: o.open_type, zeny: false });
                        }
                    }
                    // fx2 (rv2 F51): Take says what it takes; Delete says why it waits; no Reply to the game's letters
                    take_label = take_label_for(&o);
                    let from_game = character.mail.inbox.iter().find(|m| m.mail_id == o.mail_id).is_some_and(|m| m.kind & nostalre_game::mail::MAIL_KIND_NPC != 0);
                    acts = vec![("Delete", false, !o.has_attachment())];
                    if !from_game && !o.sender.is_empty() {
                        acts.push(("Reply", false, true));
                    }
                    if o.has_attachment() {
                        acts.push((take_label.as_str(), true, true));
                        touch_hint = "Take the gift first to delete the letter".to_string();
                    }
                }
                None => {
                    // ux: nothing in the reading pane until a mail is picked (no instructions)
                }
            }
        } else {
            // the fields, their labels beside them
            let fh = touch;
            let lx = left.x + 14.0;
            let label_w = (glass::measure_bold(ui, "Title", 1.0) + 18.0).ceil();
            let fx = lx + label_w;
            let fw = left.x + left.w - 14.0 - fx;
            let step = ((left.h - 24.0 - fh) / 3.0).min(fh + 12.0).max(fh + 4.0).floor();
            let mut y = left.y + 12.0;
            for (label, id, input) in [("To", G_TO_ID, &mut self.to_input), ("Title", G_TITLE_ID, &mut self.title_input), ("Text", G_BODY_ID, &mut self.body_input)] {
                glass::text_bold(ui, lx, glass::baseline_in(ui, Rect::new(lx, y, label_w, fh), 1.0), label, glass::INK_SOFT, 1.0);
                glass::field(ui, id, Rect::new(fx, y, fw, fh), input);
                y += step;
            }
            glass::text_bold(ui, lx, glass::baseline_in(ui, Rect::new(lx, y, label_w, fh), 1.0), "Zeny", glass::INK_SOFT, 1.0);
            let zw = (fw * 0.45).floor().min(220.0);
            glass::field(ui, G_ZENY_ID, Rect::new(fx, y, zw, fh), &mut self.zeny_input);
            // the postage: 2% of the zeny and 2,500 z an item (rAthena's mail_zeny_fee, mail_attachment_price)
            let zeny: u64 = self.zeny_input.text.trim().parse().unwrap_or(0);
            let n_items = character.mail.compose.items.len() as u64;
            let postage = zeny * 2 / 100 + 2500 * n_items;
            if postage > 0 {
                let label = format!("Postage {} z", crate::helper::format::format_thousands(postage as i64));
                let label = glass::fit(ui, &label, fw - zw - 12.0, 0.85);
                glass::text(ui, fx + zw + 12.0, glass::baseline_in(ui, Rect::new(fx, y, fw, fh), 0.85), &label, glass::INK_SOFT, 0.85);
            }
            // the bag, and the letter's items above it
            let y0 = glass_sheet::caption(ui, right.x + 12.0, right.y + 10.0, &format!("On the letter ({}/{MAIL_ITEMS_MAX})", character.mail.compose.items.len()));
            let chip_h = touch;
            let chips = character.mail.compose.items.clone();
            let per_row = (((right.w - 16.0) + 8.0) / 200.0).floor().max(1.0) as usize;
            let chip_rows = chips.len().div_ceil(per_row).max(1);
            let chip_w = (((right.w - 16.0) - (per_row as f32 - 1.0) * 8.0) / per_row as f32).floor();
            for (k, a) in chips.iter().enumerate() {
                let r = Rect::new(right.x + 8.0 + (k % per_row) as f32 * (chip_w + 8.0), y0 + (k / per_row) as f32 * (chip_h + 6.0), chip_w, chip_h);
                let resp = ui.interact(WidgetId(G_CHIP_BASE + k as u32), r);
                glass::tile(ui, r, true);
                let ic = (chip_h - 12.0).min(32.0);
                glass_sheet::icon(ui, Rect::new(r.x + 8.0, r.y + (r.h - ic) / 2.0, ic, ic), data.item_icon_path(a.item_id), false);
                let name = data.item_name_for(a.item_id, a.identified);
                let label = if a.amount > 1 { format!("{name} × {}", a.amount) } else { name };
                let label = glass::fit_bold(ui, &label, r.w - ic - 24.0, 0.9);
                glass::text_bold(ui, r.x + ic + 16.0, glass::baseline_in(ui, r, 0.9), &label, glass::INK, 0.9);
                if resp.clicked() {
                    events.push(GameEvent::RequestMailRemoveItem { index: a.inv_index, amount: a.amount.min(u16::MAX as u32) as u16 });
                }
            }
            if chips.is_empty() {
                let r = Rect::new(right.x + 8.0, y0, right.w - 16.0, chip_h);
                glass::text(ui, r.x + 12.0, glass::baseline_in(ui, r, 0.9), "No items", glass::INK_FAINT, 0.9);
            }
            let y1 = y0 + chip_rows as f32 * (chip_h + 6.0) + 4.0;
            let y1 = glass_sheet::caption(ui, right.x + 12.0, y1, "Your bag");
            let area = Rect::new(right.x + 8.0, y1, right.w - 16.0, (right.y + right.h - 8.0 - y1).max(touch));
            let on_letter = |i: &nostalre_game::item::Item| character.mail.compose.item_at(i.index).is_some();
            let bag: Vec<nostalre_game::item::Item> = character.inventory.all_items().iter().filter(|i| i.count > 0 && !i.is_equipped() && !on_letter(i)).cloned().collect();
            let mut offset = self.glass_offset[2];
            let bag_row = touch.max(lh + 16.0).ceil();
            let shown = glass_sheet::rows(ui, G_BAG_SCROLL, G_BAG_BASE, G_ROWS_MAX, area, bag_row, &mut offset, bag.len(), None);
            self.glass_offset[2] = offset;
            let full = character.mail.compose.items.len() >= MAIL_ITEMS_MAX;
            let waiting = character.mail.compose.pending_item.is_some() || !character.mail.compose.writing;
            for (i, r, tapped, _, info) in shown {
                let it = &bag[i];
                glass::row(ui, r, false);
                let ic = (r.h - 14.0).min(32.0).floor();
                glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), it.icon_path(), full);
                let name = glass::fit_bold(ui, &it.name, r.w - ic - 90.0, 1.0);
                glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, r, 1.0), &name, if full { glass::INK_FAINT } else { glass::INK }, 1.0);
                glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, 1.0), &format!("× {}", it.count), glass::INK_SOFT, 1.0);
                if info {
                    events.push(GameEvent::ShowItemInfoDirect { item: Box::new(it.clone()) });
                } else if tapped && !full && !waiting {
                    let attach = ComposeItem { inv_index: it.index, item_id: it.item_id, amount: it.count.max(1) as u32, identified: it.is_identified };
                    events.push(GameEvent::RequestMailAddItem { index: it.index, amount: it.count.max(1) as u16 });
                    character.mail.compose.pending_item = Some(attach);
                }
            }
            if bag.is_empty() {
                glass_sheet::empty(ui, area, "Nothing in your bag to attach.");
            }
            let named = !self.to_input.text.trim().is_empty();
            let titled = !self.title_input.text.trim().is_empty();
            let ready = named && titled && character.mail.compose.writing && !character.mail.send_pending && character.mail.compose.pending_item.is_none();
            acts = vec![("Cancel", false, true), ("Send", true, ready)];
            touch_hint = if character.mail.send_pending {
                "Sending…".to_string()
            } else if !named || !titled {
                "Needs a name and a title".to_string()
            } else if full {
                format!("A letter carries {MAIL_ITEMS_MAX} items at most.")
            } else {
                String::new()
            };
        }

        let labels: Vec<(WidgetId, &str, bool, bool)> = acts.iter().enumerate().map(|(k, (l, p, e))| (WidgetId(G_ACTION_BASE + k as u32), *l, *p, *e)).collect();
        let (tapped, start) = s.actions(ui, &labels);
        if let Some(k) = tapped {
            match (mode, acts[k].0, character.mail.opened.clone()) {
                (MailboxMode::Inbox, l, Some(o)) if l.starts_with("Take") => {
                    if o.zeny > 0 {
                        events.push(GameEvent::RequestMailTake { mail_id: o.mail_id, open_type: o.open_type, zeny: true });
                    }
                    if !o.items.is_empty() {
                        events.push(GameEvent::RequestMailTake { mail_id: o.mail_id, open_type: o.open_type, zeny: false });
                    }
                }
                (MailboxMode::Inbox, "Delete", Some(o)) => events.push(GameEvent::RequestMailDelete { mail_id: o.mail_id, open_type: o.open_type }),
                (MailboxMode::Inbox, "Reply", Some(o)) => {
                    events.extend(self.switch_mode(character, MailboxMode::Compose));
                    events.extend(begin_writing(character));
                    let title = if o.title.starts_with("RE:") { o.title.clone() } else { format!("RE:{}", o.title) };
                    set_input(&mut self.to_input, o.sender.clone());
                    set_input(&mut self.title_input, title);
                }
                (_, "Cancel", _) => events.extend(self.switch_mode(character, MailboxMode::Inbox)),
                (_, "Send", _) => {
                    character.mail.send_pending = true;
                    events.push(GameEvent::RequestMailSend {
                        to: self.to_input.text.trim().to_string(),
                        title: self.title_input.text.clone(),
                        body: self.body_input.text.clone(),
                        zeny: self.zeny_input.text.trim().parse().unwrap_or(0),
                    });
                }
                _ => {}
            }
        }
        // hb: a letter open: the right stick scrolls it
        let reading = mode == MailboxMode::Inbox && character.mail.opened.is_some();
        let mut pad: Vec<(&[G], &str)> = vec![(&[G::LB, G::RB], "Inbox / Write"), (&[G::A], "Pick"), (&[G::R3], "Item")];
        if reading {
            pad.push((&[G::RStick], "Scroll"));
        }
        s.hints(ui, start, &pad, &touch_hint);
        if s.close(ui, G_CLOSE_ID) {
            events.extend(close_mailbox(character));
        }
        events
    }

    /// Inbox / Write: leaving the letter cancels it with the server (it would keep the player from walking) and asks
    /// for the list again; Write begins a letter (`begin_writing`)
    fn switch_mode(&mut self, character: &mut Character, mode: MailboxMode) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if mode == MailboxMode::Inbox {
            if character.mail.compose.writing {
                events.push(GameEvent::RequestMailCancelWrite);
            }
            character.mail.switch_to_inbox();
            self.clear_compose_inputs();
            events.push(GameEvent::RequestMailList);
        } else {
            character.mail.mode = MailboxMode::Compose;
        }
        events
    }

    fn build_inbox(
        &mut self,
        ui: &mut UiFrame,
        character: &mut Character,
        x: f32,
        y: f32,
        tc: [f32; 4],
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mail = &mut character.mail;
        mail.clamp_page();

        let list_x = x + LIST_X_OFF;
        let list_y = y + LIST_TOP_OFF;
        let list_w = WIN_W - LIST_X_OFF - 8.0;

        let start = mail.page * MAIL_ROWS_PER_PAGE;
        let mut open_id: Option<(u64, u8)> = None;
        let mut reply_to: Option<String> = None;

        for row in 0..MAIL_ROWS_PER_PAGE {
            let Some(entry) = mail.inbox.get(start + row) else {
                break;
            };
            let ry = list_y + row as f32 * ROW_H;

            if !entry.read && self.has_grf_textures {
                draw_tex(
                    ui,
                    list_x + 2.0,
                    ry + (ROW_H - ENVELOPE_H) / 2.0,
                    ENVELOPE_W,
                    ENVELOPE_H,
                    ENVELOPE_TEX,
                );
            }

            let row_color = if entry.read { READ_COLOR } else { tc };
            let text_x = list_x + ENVELOPE_W + 6.0;
            let sender_rect = Rect::new(text_x, ry + 4.0, 130.0, 16.0);
            let sender_str = truncate_to_width(&entry.sender, sender_rect.w, ui.atlas);
            let sender_resp = ui.interact(WidgetId(ROW_SENDER_BASE + row as u32), sender_rect);
            if sender_resp.hovered() {
                ui.any_interactive_hovered = true;
                ui.tooltip(text_x, ry - 4.0, &entry.sender);
            }
            ui.text(text_x, ry + 16.0, &sender_str, row_color);

            let date = format_expiry(entry.expires_in);
            let dw = ui.atlas.measure_text(&date);
            ui.text(list_x + list_w - dw - 4.0, ry + 16.0, &date, row_color);

            let title_rect = Rect::new(text_x, ry + 22.0, list_w - ENVELOPE_W - 10.0, 20.0);
            let title_str = truncate_to_width(&entry.title, title_rect.w, ui.atlas);
            let title_resp = ui.interact(WidgetId(ROW_TITLE_BASE + row as u32), title_rect);
            if title_resp.hovered() {
                ui.any_interactive_hovered = true;
                if title_str != entry.title {
                    ui.tooltip(text_x, ry + 6.0, &entry.title);
                }
            }
            ui.text(text_x, ry + 36.0, &title_str, row_color);

            if title_resp.clicked() {
                open_id = Some((entry.mail_id, entry.open_type));
            }
            if sender_resp.clicked() {
                reply_to = Some(entry.sender.clone());
            }
        }

        // Pager.
        let pager_y = y + WIN_H - PAGER_H - 6.0;
        let page_count = mail.page_count();
        let prev_rect = Rect::new(list_x + 20.0, pager_y, 40.0, PAGER_H);
        let next_rect = Rect::new(list_x + list_w - 60.0, pager_y, 40.0, PAGER_H);
        let prev_resp = ui.interact(MAIL_PREV_PAGE_ID, prev_rect);
        let next_resp = ui.interact(MAIL_NEXT_PAGE_ID, next_rect);
        if prev_resp.hovered() || next_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        ui.text(prev_rect.x, pager_y + 15.0, "Prev", tc);
        let page_label = format!("{}/{}", mail.page + 1, page_count);
        let plw = ui.atlas.measure_text(&page_label);
        ui.text(
            x + WIN_W / 2.0 - plw / 2.0 + 4.0,
            pager_y + 15.0,
            &page_label,
            tc,
        );
        ui.text(next_rect.x, pager_y + 15.0, "Next", tc);
        if prev_resp.clicked() && mail.page > 0 {
            mail.page -= 1;
        }
        if next_resp.clicked() && mail.page + 1 < page_count {
            mail.page += 1;
        }

        if let Some((mail_id, open_type)) = open_id {
            events.push(GameEvent::RequestMailOpen { mail_id, open_type });
        }
        if let Some(to) = reply_to {
            character.mail.mode = MailboxMode::Compose;
            set_input(&mut self.to_input, to);
        }
        events
    }

    #[allow(clippy::too_many_arguments)]
    fn build_compose(
        &mut self,
        ui: &mut UiFrame,
        character: &mut Character,
        data: &DataTable,
        x: f32,
        y: f32,
        grf: bool,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();

        let field_x = x + 55.0;
        let field_w = 150.0;

        ui.text(field_x, y + 44.0, "To", LABEL_COLOR);
        ui.text_input(
            TO_INPUT_ID,
            Rect::new(field_x + 33.0, y + 34.0, field_w, 16.0),
            &mut self.to_input,
            TextInputBg::Transparent,
        );

        ui.text(field_x, y + 74.0, "Title", LABEL_COLOR);
        ui.text_input(
            TITLE_INPUT_ID,
            Rect::new(field_x + 33.0, y + 64.0, field_w + 20.0, 16.0),
            &mut self.title_input,
            TextInputBg::Transparent,
        );

        ui.text_input(
            BODY_INPUT_ID,
            Rect::new(x + 38.0, y + 98.0, WIN_W - 56.0, 220.0),
            &mut self.body_input,
            TextInputBg::Transparent,
        );

        // Zeny attach: type an amount; it is sent with the mail (see Send below).
        ui.text_input(
            ZENY_INPUT_ID,
            Rect::new(x + 135.0, y + 340.0, 65.0, 16.0),
            &mut self.zeny_input,
            TextInputBg::Gray,
        );

        // Item attach slot.
        let slot_rect = Rect::new(x + 247.0, y + 333.0, 24.0, 24.0);
        if !grf {
            crate::helper::fallback::slot_cell(
                ui,
                slot_rect.x,
                slot_rect.y,
                slot_rect.w,
                slot_rect.h,
            );
        }
        let slot_resp = ui.interact(ITEM_SLOT_ID, slot_rect);
        if slot_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if let Some(attach) = character.mail.compose.items.first().copied() {
            if let Some(res) = data
                .item_resource
                .as_ref()
                .and_then(|t| t.get_resource_name_for(attach.item_id, attach.identified))
            {
                draw_tex(
                    ui,
                    slot_rect.x,
                    slot_rect.y,
                    24.0,
                    24.0,
                    nostalre_resources::ui::item::icon(res),
                );
            }
            if attach.amount > 1 {
                let cnt = attach.amount.to_string();
                let cw = ui.atlas.measure_text(&cnt);
                ui.text(
                    slot_rect.x + 24.0 - cw,
                    slot_rect.y + 24.0,
                    &cnt,
                    [0.0, 0.0, 0.0, 1.0],
                );
            }
            // Click the filled slot to detach.
            if slot_resp.clicked() {
                events.push(GameEvent::RequestMailRemoveItem {
                    index: attach.inv_index,
                    amount: attach.amount.min(u16::MAX as u32) as u16,
                });
            }
        }
        if let Some((source_id, item_index)) = ui.drop_zone(slot_rect)
            && source_id == INV_WINDOW_ID
        {
            let index = item_index as u16;
            if let Some(item) = character.inventory.get_item(index) {
                let count = item.count;
                let attach = ComposeItem {
                    inv_index: index,
                    item_id: item.item_id,
                    amount: 1,
                    identified: item.is_identified,
                };
                if count > 1 {
                    let mut dialog = InputDialog::new(
                        InputDialogConfig {
                            layout: InputDialogLayout::ItemCount {
                                item_name: item.name.clone(),
                            },
                            escape_cancels: true,
                            default_value: count.to_string(),
                            max_len: 6,
                            numeric_only: true,
                            max_value: Some(count as i32),
                        },
                        AMOUNT_DIALOG_ID,
                    );
                    dialog.init_container(&self.container);
                    self.amount_dialog = Some((attach, dialog));
                } else {
                    events.push(GameEvent::RequestMailAddItem { index, amount: 1 });
                    character.mail.compose.pending_item = Some(attach);
                }
            }
        }

        // Attachment amount dialog.
        if let Some((attach, dialog)) = &mut self.amount_dialog {
            match dialog.build(ui) {
                InputDialogResult::Submitted => {
                    let amount = dialog.value_i16().unwrap_or(0).max(0) as u32;
                    let mut attach = *attach;
                    let index = attach.inv_index;
                    self.amount_dialog = None;
                    if amount > 0 {
                        attach.amount = amount;
                        events.push(GameEvent::RequestMailAddItem { index, amount: amount.min(u16::MAX as u32) as u16 });
                        character.mail.compose.pending_item = Some(attach);
                    }
                }
                InputDialogResult::Cancel => self.amount_dialog = None,
                InputDialogResult::None => {}
            }
        }

        // Send / Cancel.
        let send_rect = Rect::new(x + WIN_W - 100.0, y + WIN_H - 27.0, 43.0, 21.0);
        let cancel_rect = Rect::new(x + WIN_W - 52.0, y + WIN_H - 27.0, 43.0, 21.0);
        let send_clicked = ui
            .button(SEND_BTN_ID, send_rect, &SEND_BTN, "Send")
            .clicked();
        let cancel_clicked = ui
            .button(CANCEL_BTN_ID, cancel_rect, &CANCEL_BTN, "Cancel")
            .clicked();

        if send_clicked && !character.mail.send_pending {
            let title = self.title_input.text.clone();
            if title.trim().is_empty() {
                ui.tooltip(
                    send_rect.x - 40.0,
                    send_rect.y - 16.0,
                    "Please enter a title.",
                );
            } else {
                character.mail.send_pending = true;
                events.push(GameEvent::RequestMailSend {
                    to: self.to_input.text.clone(),
                    title,
                    body: self.body_input.text.clone(),
                    zeny: self.zeny_input.text.trim().parse().unwrap_or(0),
                });
            }
        }
        if cancel_clicked {
            events.push(GameEvent::RequestMailCancelWrite);
            character.mail.switch_to_inbox();
            self.clear_compose_inputs();
            events.push(GameEvent::RequestMailList);
        }

        events
    }
}

/// fx2 (rv2 F51): the first unread letter in the list, if any
fn first_unread(inbox: &[nostalre_game::mail::MailEntry]) -> Option<&nostalre_game::mail::MailEntry> {
    inbox.iter().find(|m| !m.read)
}

/// fx2 (rv2 F51): the Take button says what it takes ("Take 500 z", "Take 2 items", "Take 500 z + 1 item")
fn take_label_for(o: &nostalre_game::mail::OpenedMail) -> String {
    let z = (o.zeny > 0).then(|| format!("{} z", crate::helper::format::format_thousands(o.zeny.min(i64::MAX as u64) as i64)));
    let n = o.items.len();
    let items = (n > 0).then(|| if n == 1 { "1 item".to_string() } else { format!("{n} items") });
    match (z, items) {
        (Some(z), Some(i)) => format!("Take {z} + {i}"),
        (Some(z), None) => format!("Take {z}"),
        (None, Some(i)) => format!("Take {i}"),
        (None, None) => "Take".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::mail::MailEntry;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn open_inbox() -> Character {
        let mut character = Character::new();
        character.mail.window_open = true;
        character.mail.inbox = vec![MailEntry {
            mail_id: 1001,
            open_type: 0,
            title: "Hello".into(),
            read: false,
            sender: "Alice".into(),
            kind: 0,
            expires_in: 15 * 86_400,
        }];
        character
    }

    #[test]
    fn dropping_inventory_item_on_slot_attaches_it() {
        use models::enums::item::ItemType;
        use nostalre_game::item::Item;

        let mut win = MailboxWindow::new();
        let mut character = open_inbox();
        character.mail.mode = MailboxMode::Compose;
        win.last_mode = MailboxMode::Compose;
        character.inventory.add_item(Item {
            grade: 0,
            options: Default::default(),
            index: 5,
            item_id: 1101,
            item_type: ItemType::Weapon,
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: "Sword".into(),
            resource_name: None,
        });
        let data = DataTable::new();
        let mut state = StateCache::new();

        let slot_cx = 260.0 + 247.0 + 12.0;
        let slot_cy = 60.0 + 333.0 + 12.0;

        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = 100.0;
        ctx.mouse_y = 100.0;
        ctx.mouse_down = true;
        ctx.mouse_clicked = true;
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.drag_source(INV_WINDOW_ID, 5, None, (24.0, 24.0));
            ui.draw_drag_icon();
        }

        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = 140.0;
        ctx.mouse_y = 100.0;
        ctx.mouse_down = true;
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.draw_drag_icon();
            assert!(ui.is_dragging());
        }

        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = slot_cx;
        ctx.mouse_y = slot_cy;
        ctx.mouse_down = false;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            events.iter().any(|e| matches!(
                e,
                GameEvent::RequestMailAddItem {
                    index: 5,
                    amount: 1
                }
            )),
            "expected attach request, got {events:?}"
        );
        assert!(character.mail.compose.pending_item.is_some());
    }

    #[test]
    fn clicking_title_row_opens_that_mail() {
        let mut win = MailboxWindow::new();
        let mut character = open_inbox();
        let data = DataTable::new();
        let mut state = StateCache::new();

        // Row 0 title zone sits below the sender line (window default 260,60).
        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = 260.0 + LIST_X_OFF + ENVELOPE_W + 30.0;
        ctx.mouse_y = 60.0 + LIST_TOP_OFF + 32.0;
        ctx.mouse_clicked = true;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMailOpen { mail_id: 1001, .. })),
            "expected open request, got {events:?}"
        );
    }

    #[test]
    fn send_requires_title_and_latches_after_first_send() {
        let mut win = MailboxWindow::new();
        let mut character = open_inbox();
        character.mail.mode = MailboxMode::Compose;
        win.last_mode = MailboxMode::Compose;
        let data = DataTable::new();
        let mut state = StateCache::new();

        let send_cx = 260.0 + WIN_W - 100.0 + 20.0;
        let send_cy = 60.0 + WIN_H - 30.0 + 10.0;

        // Empty title: clicking Send must not emit a send request.
        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = send_cx;
        ctx.mouse_y = send_cy;
        ctx.mouse_clicked = true;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMailSend { .. }))
        );
        assert!(!character.mail.send_pending);

        // With a title, the first click sends and latches.
        set_input(&mut win.title_input, "Subject".into());
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, GameEvent::RequestMailSend { .. }))
                .count(),
            1
        );
        assert!(character.mail.send_pending);

        // Latched: a second click does not re-send.
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMailSend { .. }))
        );
    }

    /// fx2 (rv2 F51): Take names what it takes; the first unread letter is the one opened
    #[test]
    fn take_names_the_gift_and_the_first_unread_opens() {
        let o = |zeny: u64, n: usize| nostalre_game::mail::OpenedMail {
            mail_id: 1,
            open_type: 0,
            title: String::new(),
            sender: "Kafra".into(),
            zeny,
            items: vec![nostalre_game::mail::MailItem { nameid: 501, amount: 1, item_type: 0, identified: true, damaged: false, refine: 0, cards: [0; 4] }; n],
            body: String::new(),
        };
        assert_eq!(take_label_for(&o(500, 0)), "Take 500 z");
        assert_eq!(take_label_for(&o(0, 2)), "Take 2 items");
        assert_eq!(take_label_for(&o(1_500, 1)), "Take 1,500 z + 1 item");
        let c = open_inbox();
        assert_eq!(first_unread(&c.mail.inbox).map(|m| m.mail_id), c.mail.inbox.iter().find(|m| !m.read).map(|m| m.mail_id));
    }
}
