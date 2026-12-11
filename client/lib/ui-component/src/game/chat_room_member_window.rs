use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::helper::window_chrome::{
    SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer, draw_sys_button,
    draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::chat_room::ChatRoomMember;
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, TextureRef, word_wrap};
use nostalre_ui::frame::{ButtonTextures, RESIZE_HANDLE_TEX, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const CHAT_ROOM_MEMBER_WINDOW_ID: WidgetId = WidgetId(4800);
const CLOSE_BTN_ID: WidgetId = WidgetId(4801);
const LEAVE_BTN_ID: WidgetId = WidgetId(4802);
const EDIT_BTN_ID: WidgetId = WidgetId(4803);
const SCROLL_UP_ID: WidgetId = WidgetId(4804);
const SCROLL_DOWN_ID: WidgetId = WidgetId(4805);
const SCROLL_THUMB_ID: WidgetId = WidgetId(4806);
const INPUT_ID: WidgetId = WidgetId(4807);
const RESIZE_ID: WidgetId = WidgetId(4808);
const MEMBER_ROW_BASE_ID: u32 = 4830;
// pE (handheld): the glass chat room's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8530);
const G_MEMBER_SCROLL: (WidgetId, WidgetId) = (WidgetId(8531), WidgetId(8532));
const G_TEXT_SCROLL: (WidgetId, WidgetId) = (WidgetId(8533), WidgetId(8534));
const G_INPUT_ID: WidgetId = WidgetId(8535);
const G_SEND_ID: WidgetId = WidgetId(8536);
const G_ACTION_BASE: u32 = 8537; // 8537..8539
const G_ROW_BASE: u32 = 8540; // 8540..8559

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;
const OK_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_OK,
    hover: nostalre_resources::ui::BTN_OK_A,
    pressed: nostalre_resources::ui::BTN_OK_B,
};
const CANCEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};

pub const OWN_MSG_COLOR: [f32; 4] = [0.192, 0.349, 0.216, 1.0];
pub const OTHER_MSG_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
pub const JOIN_MSG_COLOR: [f32; 4] = [0.255, 0.427, 0.424, 1.0];
pub const LEAVE_MSG_COLOR: [f32; 4] = [0.282, 0.106, 0.133, 1.0];
pub const SYSTEM_MSG_COLOR: [f32; 4] = [0.4, 0.4, 0.4, 1.0];
const OWNER_NAME_COLOR: [f32; 4] = [0.212, 0.443, 0.427, 1.0];
const DIVIDER_COLOR: [f32; 4] = [0.8, 0.8, 0.8, 1.0];

const TITLE_H: f32 = 17.0;
const FOOTER_H: f32 = 30.0;
const LINE_H: f32 = 14.0;
const PAD: f32 = 6.0;
const GAP: f32 = 6.0;
const MEMBER_PANE_W: f32 = 92.0;
const MAX_MESSAGES: usize = 200;
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;
const RESIZE_SIZE: f32 = 13.0;
const DEFAULT_W: f32 = 280.0;
const MIN_W: f32 = 260.0;
const DEFAULT_CONTENT_H: f32 = 112.0;
const MIN_CONTENT_H: f32 = 56.0;

pub struct ChatRoomMemberWindow {
    has_grf_textures: bool,
    open: bool,
    room_id: u32,
    title: String,
    max_count: i16,
    public: bool,
    members: Vec<ChatRoomMember>,
    messages: Vec<(String, [f32; 4])>,
    local_name: String,
    scroll_offset: usize,
    btn_size: (f32, f32),
    input: TextInput,
    width: f32,
    content_h: f32,
    resize_start: Option<(f32, f32)>,
    /// pE (handheld): the glass members' first row shown, the member picked, the talk's first line shown (None:
    /// the newest)
    glass_offset: usize,
    glass_picked: Option<String>,
    glass_text_offset: Option<usize>,
}

impl Default for ChatRoomMemberWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatRoomMemberWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            open: false,
            room_id: 0,
            title: String::new(),
            max_count: 0,
            public: true,
            members: Vec::new(),
            messages: Vec::new(),
            local_name: String::new(),
            scroll_offset: 0,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            input: TextInput::new(70, false),
            width: DEFAULT_W,
            content_h: DEFAULT_CONTENT_H,
            resize_start: None,
            glass_offset: 0,
            glass_picked: None,
            glass_text_offset: None,
        }
    }

    fn visible_rows(&self) -> usize {
        ((self.content_h / LINE_H) as usize).max(1)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn room_id(&self) -> u32 {
        self.room_id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn max_count(&self) -> i16 {
        self.max_count
    }
    pub fn public(&self) -> bool {
        self.public
    }

    pub fn open_created(
        &mut self,
        room_id: u32,
        title: &str,
        max_count: i16,
        public: bool,
        local_name: &str,
    ) {
        self.open_common(room_id, title, max_count, public, local_name);
        self.members = vec![ChatRoomMember {
            name: local_name.to_string(),
            is_owner: true,
        }];
    }

    pub fn open_joined(
        &mut self,
        room_id: u32,
        title: &str,
        max_count: i16,
        public: bool,
        members: Vec<ChatRoomMember>,
        local_name: &str,
    ) {
        self.open_common(room_id, title, max_count, public, local_name);
        self.members = members;
    }

    fn open_common(
        &mut self,
        room_id: u32,
        title: &str,
        max_count: i16,
        public: bool,
        local_name: &str,
    ) {
        self.room_id = room_id;
        self.title = title.to_string();
        self.max_count = max_count;
        self.public = public;
        self.local_name = local_name.to_string();
        self.messages.clear();
        self.scroll_offset = 0;
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.members.clear();
        self.messages.clear();
        self.room_id = 0;
    }

    pub fn add_member(&mut self, name: &str) {
        if !self.members.iter().any(|m| m.name == name) {
            self.members.push(ChatRoomMember {
                name: name.to_string(),
                is_owner: false,
            });
        }
    }

    pub fn remove_member(&mut self, name: &str) {
        self.members.retain(|m| m.name != name);
    }

    pub fn set_owner(&mut self, name: &str) {
        for m in &mut self.members {
            m.is_owner = m.name == name;
        }
    }

    pub fn is_local(&self, name: &str) -> bool {
        self.local_name == name
    }

    pub fn has_member(&self, name: &str) -> bool {
        self.members.iter().any(|m| m.name == name)
    }

    pub fn push_message(&mut self, text: String, color: [f32; 4]) {
        self.messages.push((text, color));
        if self.messages.len() > MAX_MESSAGES {
            let overflow = self.messages.len() - MAX_MESSAGES;
            self.messages.drain(0..overflow);
        }
    }

    fn i_am_owner(&self) -> bool {
        self.members
            .iter()
            .any(|m| m.is_owner && m.name == self.local_name)
    }
}

impl ChatRoomMemberWindow {
    /// pE (handheld): a chat room as a glass sheet: who is in it on the left (the owner marked; the owner's
    /// Options on a picked member: kRO's member menu, kick and owner), the talk on the right with a field and Send
    /// under it; Edit (the owner's settings) and Leave at the foot. The same requests as kRO's window
    fn build_glass(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let title = format!("{} ({}/{})", self.title, self.members.len(), self.max_count);
        let s = glass_sheet::open(ui, CHAT_ROOM_MEMBER_WINDOW_ID, &title, (1100.0, 620.0));
        let c = s.content;
        let touch = s.touch;
        let lh = glass::line(ui, 1.0);
        let owner = self.i_am_owner();
        let (left, right) = room_layout(c, touch, lh);
        glass::face(ui, left, 14.0);
        glass::face(ui, right, 14.0);

        let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, if self.public { "In the room" } else { "In the room · private" });
        let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
        let row_h = touch.max(lh + 16.0).ceil();
        let mut offset = self.glass_offset;
        let shown = glass_sheet::rows(ui, G_MEMBER_SCROLL, G_ROW_BASE, 20, area, row_h, &mut offset, self.members.len(), None);
        self.glass_offset = offset;
        let mut menu = None;
        for (i, r, tapped, _, right_click) in shown {
            let m = &self.members[i];
            glass::row(ui, r, self.glass_picked.as_deref() == Some(m.name.as_str()));
            let name = glass::fit_bold(ui, &m.name, r.w - if m.is_owner { 90.0 } else { 24.0 }, 1.0);
            glass::text_bold(ui, r.x + 12.0, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
            if m.is_owner {
                glass::text_right(ui, r.x + r.w - 10.0, glass::baseline_in(ui, r, 0.85), "Owner", glass::GOLD, 0.85);
            }
            if tapped {
                self.glass_picked = Some(m.name.clone());
            }
            if right_click && owner && m.name != self.local_name {
                menu = Some((m.name.clone(), r));
            }
        }

        // the talk, the newest at the bottom unless scrolled back
        let field_h = touch;
        let text = Rect::new(right.x + 14.0, right.y + 12.0, right.w - 28.0, right.h - 36.0 - field_h);
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        for (msg, colour) in &self.messages {
            for l in glass::wrap(ui, msg, text.w - glass::PANE_BAR - 6.0, 1.0) {
                lines.push((l, *colour));
            }
        }
        let fit = ((text.h / lh).floor() as usize).max(1);
        let newest = lines.len().saturating_sub(fit);
        let offset = self.glass_text_offset.unwrap_or(newest).min(newest);
        // hb: the right stick scrolls the talk too
        let offset = glass::pane_scroll(ui, G_TEXT_SCROLL, text, (offset, fit, lines.len()));
        self.glass_text_offset = (offset < newest).then_some(offset);
        for (k, (l, _)) in lines.iter().skip(offset).take(fit).enumerate() {
            glass::text(ui, text.x, glass::baseline(ui, text.y + k as f32 * lh, 1.0), l, glass::INK, 1.0);
        }
        if lines.is_empty() {
            glass::text(ui, text.x, glass::baseline(ui, text.y, glass::BODY), "No one has said anything yet.", glass::INK_FAINT, glass::BODY);
        }
        let sw = (touch * 2.2).floor();
        let fr = Rect::new(right.x + 12.0, right.y + right.h - 12.0 - field_h, right.w - 36.0 - sw, field_h);
        let resp = glass::field(ui, G_INPUT_ID, fr, &mut self.input);
        let typed = !self.input.text.trim().is_empty();
        let send = glass::button_enabled(ui, G_SEND_ID, Rect::new(fr.x + fr.w + 12.0, fr.y, sw, field_h), "Send", glass::Kind::Primary, typed);
        if typed && (send || (resp.has_focus() && ui.ctx.key_enter)) {
            let message = self.input.text.trim().to_string();
            self.input.text.clear();
            self.input.cursor_pos = 0;
            self.glass_text_offset = None;
            events.push(GameEvent::RequestSendChat { message });
        }

        let picked_other = self.glass_picked.as_ref().is_some_and(|n| *n != self.local_name && self.has_member(n));
        let mut labels = vec![(WidgetId(G_ACTION_BASE), "Leave", false, true)];
        if owner {
            labels.push((WidgetId(G_ACTION_BASE + 1), "Edit", false, true));
            labels.push((WidgetId(G_ACTION_BASE + 2), "Options", false, picked_other));
        }
        let (tapped, start) = s.actions(ui, &labels);
        match tapped {
            Some(0) => {
                events.push(GameEvent::RequestLeaveChatRoom);
                self.close();
            }
            Some(1) => events.push(GameEvent::RequestEditChatRoomSettings),
            Some(2) => {
                if let Some(name) = self.glass_picked.clone() {
                    menu = Some((name, Rect::new(start, s.foot.y, 1.0, 1.0)));
                }
            }
            _ => {}
        }
        if let Some((name, r)) = menu {
            events.push(GameEvent::RequestOpenChatMemberMenu { name, x: r.x, y: r.y });
        }
        s.hints(ui, start, &[(&[G::A], "Pick"), (&[G::RStick], "Scroll")], "");
        if self.open && s.close(ui, G_CLOSE_ID) {
            events.push(GameEvent::RequestLeaveChatRoom);
            self.close();
        }
        events
    }
}

/// mB: who is in the room and the talk: side by side on a wide sheet; upright (narrow) who is in it above (a caption
/// and two rows), the talk under it
pub(crate) fn room_layout(c: Rect, touch: f32, lh: f32) -> (Rect, Rect) {
    let gap = crate::glass_sheet::GAP;
    if c.w >= 760.0 {
        let left_w = ((c.w - gap) * 0.3).floor();
        return (Rect::new(c.x, c.y, left_w, c.h), Rect::new(c.x + left_w + gap, c.y, c.w - left_w - gap, c.h));
    }
    let row_h = touch.max(lh + 16.0).ceil();
    let top_h = (10.0 + lh + 8.0 + 2.0 * row_h + 6.0 + 8.0).min((c.h * 0.45).floor());
    (Rect::new(c.x, c.y, c.w, top_h), Rect::new(c.x, c.y + top_h + gap, c.w, c.h - top_h - gap))
}

impl Window for ChatRoomMemberWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(CANCEL_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
    }
    fn window_size(&self) -> (f32, f32) {
        (self.width, TITLE_H + PAD + self.content_h + PAD + FOOTER_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
            RESIZE_HANDLE_TEX,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths
    }
}

impl InGameWindow for ChatRoomMemberWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        vec![GameEvent::RequestLeaveChatRoom]
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        if crate::glass_sheet::glass_look() {
            return self.build_glass(ui);
        }
        let mut events = Vec::new();

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);

        let win_w = self.width;
        let visible_rows = self.visible_rows();
        let content_h = self.content_h;
        let body_h = PAD + content_h + PAD;
        let win_h = TITLE_H + body_h + FOOTER_H;
        let win = ui.window_at(
            CHAT_ROOM_MEMBER_WINDOW_ID,
            win_w,
            win_h,
            TITLE_H,
            260.0,
            120.0,
        );
        let (x, y) = (win.x, win.y);
        ui.interact(CHAT_ROOM_MEMBER_WINDOW_ID, Rect::new(x, y, win_w, win_h));

        draw_titlebar(ui, x, y, win_w, TITLE_H, grf);
        let header = format!("{} ({}/{})", self.title, self.members.len(), self.max_count);
        ui.text(x + 16.0, y + TITLE_H - 3.0, &header, tc);

        let close_rect = Rect::new(x + win_w - 14.0, y + 3.0, 11.0, 11.0);
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        draw_sys_button(
            ui,
            close_rect,
            (11.0, 11.0),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );

        let body_y = y + TITLE_H;
        draw_container(ui, x, body_y, win_w, body_h, grf);
        draw_footer(ui, x, y + win_h - FOOTER_H, win_w, FOOTER_H, grf);

        let content_y = body_y + PAD;

        // --- Message pane (left) ---
        let msg_x = x + PAD;
        let msg_w = win_w - PAD * 2.0 - GAP - MEMBER_PANE_W;
        let text_w = msg_w - 4.0;
        let mut rendered: Vec<(String, [f32; 4])> = Vec::new();
        for (text, color) in &self.messages {
            for line in word_wrap(text, text_w, |t| ui.atlas.measure_text(t), false) {
                rendered.push((line, *color));
            }
        }
        let start = rendered.len().saturating_sub(visible_rows);
        for (row, (line, color)) in rendered[start..].iter().enumerate() {
            let ty = content_y + row as f32 * LINE_H + ui.atlas.line_height;
            ui.text(msg_x + 2.0, ty, line, *color);
        }

        // Divider between message and member panes.
        let divider_x = msg_x + msg_w + GAP / 2.0;
        let (v, i) = draw::quad_vertices(divider_x, content_y, 1.0, content_h, DIVIDER_COLOR);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::White,
        });

        // --- Member pane (right) ---
        let i_am_owner = self.i_am_owner();
        let total = self.members.len();
        let max_scroll = total.saturating_sub(visible_rows);
        if self.scroll_offset > max_scroll {
            self.scroll_offset = max_scroll;
        }
        let has_scroll = max_scroll > 0;
        let list_x = x + win_w - PAD - MEMBER_PANE_W;
        let list_w = MEMBER_PANE_W - if has_scroll { SCROLLBAR_W } else { 0.0 };

        for vis in 0..visible_rows {
            let idx = self.scroll_offset + vis;
            let Some(member) = self.members.get(idx) else {
                break;
            };
            let row_y = content_y + vis as f32 * LINE_H;
            let label = if member.is_owner {
                format!("* {}", member.name)
            } else {
                format!("  {}", member.name)
            };
            let color = if member.is_owner {
                OWNER_NAME_COLOR
            } else {
                tc
            };
            ui.text(list_x + 2.0, row_y + ui.atlas.line_height, &label, color);

            let row_rect = Rect::new(list_x, row_y, list_w, LINE_H);
            let resp = ui.interact(WidgetId(MEMBER_ROW_BASE_ID + vis as u32), row_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.right_clicked() && i_am_owner && member.name != self.local_name {
                events.push(GameEvent::RequestOpenChatMemberMenu {
                    name: member.name.clone(),
                    x: ui.ctx.mouse_x,
                    y: ui.ctx.mouse_y,
                });
            }
        }

        if has_scroll {
            let content_rect = Rect::new(list_x, content_y, MEMBER_PANE_W, content_h);
            self.scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: SCROLL_UP_ID,
                    down: SCROLL_DOWN_ID,
                    thumb: SCROLL_THUMB_ID,
                },
                self.scroll_offset,
                visible_rows,
                max_scroll,
                content_rect,
                x + win_w - PAD - SCROLLBAR_W,
                content_y,
                content_h,
            );
        }

        // --- Footer: message input + Edit (owner only) + Leave, resize handle at corner ---
        let (btn_w, btn_h) = self.btn_size;
        let footer_y = y + win_h - FOOTER_H;
        let btn_y = footer_y + (FOOTER_H - btn_h) / 2.0;
        let mut bx = x + win_w - PAD - RESIZE_SIZE - btn_w;
        let leave = ui
            .button(
                LEAVE_BTN_ID,
                Rect::new(bx, btn_y, btn_w, btn_h),
                &CANCEL_BTN,
                "Leave",
            )
            .clicked();
        if i_am_owner {
            bx -= btn_w + 4.0;
            let edit = ui
                .button(
                    EDIT_BTN_ID,
                    Rect::new(bx, btn_y, btn_w, btn_h),
                    &OK_BTN,
                    "Edit",
                )
                .clicked();
            if edit {
                events.push(GameEvent::RequestEditChatRoomSettings);
            }
        }

        let input_w = (bx - GAP) - (x + PAD);
        let input_rect = Rect::new(x + PAD, footer_y + (FOOTER_H - 16.0) / 2.0, input_w, 16.0);
        let input_resp = ui.text_input(
            INPUT_ID,
            input_rect,
            &mut self.input,
            TextInputBg::Transparent,
        );
        if input_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if input_resp.has_focus() && ui.ctx.key_enter && !self.input.text.trim().is_empty() {
            let message = self.input.text.trim().to_string();
            self.input.text.clear();
            self.input.cursor_pos = 0;
            events.push(GameEvent::RequestSendChat { message });
        }

        let resize_rect = Rect::new(
            x + win_w - RESIZE_SIZE,
            y + win_h - RESIZE_SIZE,
            RESIZE_SIZE,
            RESIZE_SIZE,
        );
        let resize = ui.resize_handle(RESIZE_ID, resize_rect);
        if resize.started {
            self.resize_start = Some((self.width, self.content_h));
        }
        if resize.dragging
            && let Some((start_w, start_h)) = self.resize_start
        {
            self.width = (start_w + resize.delta_x).max(MIN_W);
            self.content_h = (start_h + resize.delta_y).max(MIN_CONTENT_H);
        }

        if close_resp.clicked() || leave {
            events.push(GameEvent::RequestLeaveChatRoom);
            self.close();
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn member(name: &str, owner: bool) -> ChatRoomMember {
        ChatRoomMember {
            name: name.to_string(),
            is_owner: owner,
        }
    }

    struct Input {
        mx: f32,
        my: f32,
        clicked: bool,
        down: bool,
        enter: bool,
    }

    fn frame(win: &mut ChatRoomMemberWindow, state: &mut StateCache, i: Input) -> Vec<GameEvent> {
        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = i.mx;
        ctx.mouse_y = i.my;
        ctx.mouse_clicked = i.clicked;
        ctx.mouse_down = i.down;
        ctx.key_enter = i.enter;
        let mut ui = test_frame(&mut ctx, state);
        win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
    }

    #[test]
    fn resize_handle_grows_then_clamps_to_min() {
        let mut win = ChatRoomMemberWindow::new();
        win.open_created(1, "R", 20, true, "Me");
        let mut state = StateCache::new();
        // Handle sits at the bottom-right corner of the 280x171 window at (260,120).
        let hx = 260.0 + DEFAULT_W - RESIZE_SIZE / 2.0;
        let hy = 120.0 + (TITLE_H + PAD + DEFAULT_CONTENT_H + PAD + FOOTER_H) - RESIZE_SIZE / 2.0;
        frame(
            &mut win,
            &mut state,
            Input {
                mx: hx,
                my: hy,
                clicked: true,
                down: true,
                enter: false,
            },
        );
        frame(
            &mut win,
            &mut state,
            Input {
                mx: hx + 60.0,
                my: hy + 40.0,
                clicked: false,
                down: true,
                enter: false,
            },
        );
        assert_eq!(win.width, DEFAULT_W + 60.0);
        assert_eq!(win.content_h, DEFAULT_CONTENT_H + 40.0);
        frame(
            &mut win,
            &mut state,
            Input {
                mx: hx - 999.0,
                my: hy - 999.0,
                clicked: false,
                down: true,
                enter: false,
            },
        );
        assert_eq!(win.width, MIN_W);
        assert_eq!(win.content_h, MIN_CONTENT_H);
    }

    #[test]
    fn enter_in_input_sends_room_message() {
        let mut win = ChatRoomMemberWindow::new();
        win.open_created(1, "R", 20, true, "Me");
        let mut state = StateCache::new();
        // Focus the input (footer, left of the buttons) then press Enter.
        frame(
            &mut win,
            &mut state,
            Input {
                mx: 300.0,
                my: 276.0,
                clicked: true,
                down: false,
                enter: false,
            },
        );
        win.input.text = "Hello".into();
        let events = frame(
            &mut win,
            &mut state,
            Input {
                mx: 300.0,
                my: 276.0,
                clicked: false,
                down: false,
                enter: true,
            },
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestSendChat { message } if message == "Hello")),
            "expected room message send, got {events:?}"
        );
        assert!(win.input.text.is_empty());
    }

    #[test]
    fn roster_tracks_join_leave_and_owner() {
        let mut win = ChatRoomMemberWindow::new();
        win.open_joined(
            5,
            "Room",
            20,
            true,
            vec![member("Alice", true), member("Bob", false)],
            "Bob",
        );
        assert!(!win.i_am_owner());
        win.add_member("Carol");
        assert_eq!(win.members.len(), 3);
        assert!(win.has_member("Carol"));
        assert!(!win.has_member("Stranger"));
        win.remove_member("Alice");
        win.set_owner("Bob");
        assert!(win.i_am_owner());
        assert_eq!(win.members.len(), 2);
        assert!(!win.has_member("Alice"));
    }

    #[test]
    fn created_room_makes_local_player_owner() {
        let mut win = ChatRoomMemberWindow::new();
        win.open_created(7, "My Room", 10, false, "Me");
        assert!(win.i_am_owner());
        assert!(win.is_local("Me"));
        assert_eq!(win.max_count(), 10);
    }

    #[test]
    fn message_buffer_is_capped_and_cleared_on_open() {
        let mut win = ChatRoomMemberWindow::new();
        win.open_created(1, "R", 20, true, "Me");
        for n in 0..(MAX_MESSAGES + 20) {
            win.push_message(format!("msg {n}"), OTHER_MSG_COLOR);
        }
        assert_eq!(win.messages.len(), MAX_MESSAGES);
        assert_eq!(win.messages[0].0, format!("msg {}", 20));
        win.open_joined(2, "R2", 20, true, vec![member("Me", true)], "Me");
        assert!(win.messages.is_empty());
    }

    /// mB: wide side by side; upright who is in the room above the talk, the talk keeping most of the height
    #[test]
    fn room_layout_stacks_upright() {
        let (l, r) = room_layout(Rect::new(0.0, 0.0, 1068.0, 440.0), 66.0, 20.0);
        assert!(l.y == r.y && l.x + l.w < r.x);
        let (l, r) = room_layout(Rect::new(0.0, 0.0, 540.0, 440.0), 66.0, 20.0);
        assert!(l.w == 540.0 && r.w == 540.0 && l.y + l.h < r.y && r.h >= 200.0, "{l:?} {r:?}");
    }

}
