use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::state::StateCache;
use nostalre_ui::text_input::TextInput;

pub const CHAT_WINDOW_ID: WidgetId = WidgetId(300);
const INPUT_ID: WidgetId = WidgetId(301);
const WHISPER_INPUT_ID: WidgetId = WidgetId(317);
/// cb: the touch compose bar's Send
const SEND_BTN_ID: WidgetId = WidgetId(318);
/// cb: the chat lines shown above the touch compose bar, at most
const COMPOSE_ROWS: usize = 6;
/// cb: where the on-screen keyboard's top is taken to be (share of the surface's height) until iOS says
const KEYBOARD_TOP_GUESS: f32 = 0.55;
const HEIGHT_DRAG_ID: WidgetId = WidgetId(303);
const WIDTH_DRAG_ID: WidgetId = WidgetId(304);
const SCROLL_UP_ID: WidgetId = WidgetId(305);
const SCROLL_DOWN_ID: WidgetId = WidgetId(306);
const SCROLL_THUMB_ID: WidgetId = WidgetId(308);
const SIZE_BTN_ID: WidgetId = WidgetId(302);
const CHANNEL_BTN_ID: WidgetId = WidgetId(311);
const CHANNEL_MENU_ITEM_BASE: u32 = 330;
const WHISPER_MENU_BTN_ID: WidgetId = WidgetId(320);
const WHISPER_MENU_ITEM_BASE: u32 = 321;
const MAX_WHISPER_HISTORY: usize = 7;
const WHISPER_MENU_ITEM_H: f32 = 16.0;
const MENU_TEXT_BASELINE: f32 = 12.0;

const MAX_MESSAGES: usize = 100;
const MAX_HISTORY: usize = 32;
const MAX_INPUT_LEN: usize = 100;
const MAX_WHISPER_NAME_LEN: usize = 24;
const INPUT_GAP: f32 = 4.0;

const DEFAULT_CHAT_W: f32 = 550.0;
const MIN_CHAT_W: f32 = 550.0;
const MAX_CHAT_W: f32 = 2000.0;
const MIN_MSG_AREA_H: f32 = 0.0;
/// d34: pub(crate): the HUD caps the chat's place above the quest tracker with it
pub(crate) const INPUT_H: f32 = 22.0;
const PADDING: f32 = 4.0;
const LINE_H: f32 = 14.0;
const DRAG_HANDLE_VISUAL: f32 = 3.0;
const DRAG_HIT_AREA: f32 = 6.0;
const SCROLLBAR_W: f32 = 14.0;
const SCROLL_BTN_H: f32 = 14.0;
const BUBBLE_SIZE: f32 = 10.0;
const BUBBLE_GAP: f32 = 2.0;
const LIST_BTN_W: f32 = 8.0;
const CHANNEL_MENU_ITEM_H: f32 = 16.0;

// dialog_bg.bmp is 600px wide with fixed painted wells; the input row stretches
// it to chat_w, so each field sits at its native well coordinate scaled by chat_w/600.
const TEX_NATIVE_W: f32 = 600.0;
const WHISPER_NATIVE_X: f32 = 4.0;
const WHISPER_NATIVE_W: f32 = 90.0;
const LIST_NATIVE_X: f32 = 97.0;
const MSG_NATIVE_X: f32 = 108.0;
const MSG_NATIVE_RIGHT: f32 = 32.0;

const SIZE_STEP: f32 = LINE_H * 3.0;
const SIZE_CYCLE: [f32; 7] = [
    0.0,
    0.0,
    SIZE_STEP,
    SIZE_STEP * 2.0,
    SIZE_STEP * 3.0,
    SIZE_STEP * 4.0,
    SIZE_STEP * 5.0,
];
const DEFAULT_SIZE_INDEX: usize = 5;

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const YELLOW: [f32; 4] = [1.0, 1.0, 0.4, 1.0];
const RED: [f32; 4] = [1.0, 0.1, 0.1, 1.0];
pub const PARTY_COLOR: [f32; 4] = [0.173, 0.576, 0.859, 1.0];
pub const GUILD_COLOR: [f32; 4] = [0.427, 0.996, 0.012, 1.0];
pub const WHISPER_IN_COLOR: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
pub const WHISPER_OUT_COLOR: [f32; 4] = [1.0, 1.0, 0.0, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SendChannel {
    #[default]
    Public,
    Party,
    Guild,
    Whisper,
}

const SEND_CHANNELS: [SendChannel; 3] =
    [SendChannel::Public, SendChannel::Party, SendChannel::Guild];

impl SendChannel {
    fn color(self) -> [f32; 4] {
        match self {
            SendChannel::Public => WHITE,
            SendChannel::Party => PARTY_COLOR,
            SendChannel::Guild => GUILD_COLOR,
            SendChannel::Whisper => WHISPER_OUT_COLOR,
        }
    }

    fn label(self) -> &'static str {
        match self {
            SendChannel::Public => "Public",
            SendChannel::Party => "Party",
            SendChannel::Guild => "Guild",
            SendChannel::Whisper => "Whisper",
        }
    }
}

/// ta: the lines the stock rAthena map server sends every login (its version check, its MOTD's welcome): hidden
/// from the chat (playtest: dev noise over the world)
pub fn is_server_dev_line(text: &str) -> bool {
    let t = text.trim();
    t == "Cannot determine SVN/Git version." || t.starts_with("Welcome to rAthena!")
}

/// Lines that fit fully inside a message area of height `h`, accounting for the
/// top padding so the bottom line is never clipped by the input row drawn over it.
/// fy1 (rv4 C1): the server's own message green (and the EXP lines' green)
fn is_kro_green(c: [f32; 4]) -> bool {
    c[1] > 0.75 && c[0] < 0.45 && c[2] < 0.45
}

fn visible_line_count(h: f32) -> usize {
    ((h - PADDING) / LINE_H).max(0.0) as usize
}

fn route_message(message: String, send_channel: SendChannel) -> String {
    if message.starts_with(['/', '%', '$']) {
        return message;
    }
    match send_channel {
        SendChannel::Party => format!("%{message}"),
        SendChannel::Guild => format!("${message}"),
        _ => message,
    }
}

/// The channel a typed line will go to. Explicit prefix/modifier overrides win
/// first, then a filled whisper target, then the sticky selection.
fn effective_channel(
    msg: &str,
    sticky: SendChannel,
    ctrl: bool,
    alt: bool,
    whisper_active: bool,
) -> SendChannel {
    if msg.starts_with('%') || ctrl {
        SendChannel::Party
    } else if msg.starts_with('$') || msg.starts_with("/gc ") || alt {
        SendChannel::Guild
    } else if msg.starts_with('/') {
        SendChannel::Public
    } else if whisper_active {
        SendChannel::Whisper
    } else {
        sticky
    }
}

const DIALOG_BG: &str = nostalre_resources::ui::basic::DIALOG_BG;
const SCROLL_UP: &str = nostalre_resources::ui::basic::DIALSCR_UP;
const SCROLL_DOWN: &str = nostalre_resources::ui::basic::DIALSCR_DOWN;
const LIST_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::basic::DIALOG_BTN0,
    hover: nostalre_resources::ui::basic::DIALOG_BTN1,
    pressed: nostalre_resources::ui::basic::DIALOG_BTN2,
};
const BUBBLE_TEX: &str = nostalre_resources::ui::basic::SYS_BASE_OFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatChannel {
    System,
    Public,
    Party,
    Guild,
    Whisper,
}

#[derive(Default)]
struct ChatWindowState {
    size_index: usize,
    msg_area_h: f32,
    chat_w: f32,
    pos_x: f32,
    pos_y: f32,
    scroll_offset: usize,
    initialized: bool,
    send_channel: SendChannel,
    channel_menu_open: bool,
    dragging: bool,
    drag_offset_x: f32,
    drag_offset_y: f32,
    drag_start_msg_h: f32,
    drag_start_chat_w: f32,
    drag_start_scroll: f32,
}

pub struct ChatLine {
    pub text: String,
    pub color: [f32; 4],
    pub channel: ChatChannel,
}

pub struct ChatWindow {
    pub input: TextInput,
    pub whisper_target: TextInput,
    pub messages: Vec<ChatLine>,
    pub active: bool,
    pub has_grf_textures: bool,
    pub focused_input: WidgetId,
    bounding_rect: Option<Rect>,
    /// Set by the frameless HUD: no box behind the lines, outlined text, a dark input
    pub frameless: bool,
    /// d23 (iOS controller mode): the fading lines sit at the bottom of their place on a rounded dark-glass backing
    /// sized to them, fading with them
    pub backing: bool,
    /// The HUD's room for it: narrower than kRO's least width when the screen is
    pub max_width: Option<f32>,
    /// Kept clear under it: the on-screen controls' stick and turn buttons
    pub bottom_reserve: f32,
    /// A tap on the chat opens its input line, as Enter does: a touch screen without a keyboard (iOS)
    pub tap_to_type: bool,
    /// iOS HUD: where the chat goes (its lines, then its input), fixed
    pub place: Option<Rect>,
    /// iOS HUD: while the input is closed, only lines newer than this many seconds show, fading out, and the
    /// chat takes no taps (the HUD's chat button opens it)
    pub idle_fade: Option<f32>,
    /// When each of `messages` arrived (`elapsed_secs`), stamped at the first build after it
    arrived: Vec<f32>,
    sent_history: Vec<String>,
    history_index: Option<usize>,
    draft: String,
    initial_size_index: Option<usize>,
    pending_focus: bool,
    whisper_history: Vec<String>,
    whisper_menu_open: bool,
    /// cb: the line is typed in the touch compose bar on the keyboard (this frame)
    composing: bool,
    /// cb: the compose bar's Send was tapped: sent next frame, as Return
    send_tapped: bool,
}

/// fx1: a base EXP line a job one can still join ("+15 base EXP")
/// playtest (17 Nov): a kill's "+15 base · +4 job EXP": kept in the chat log, never popped up over the field on its own
fn is_exp_gain(text: &str) -> bool {
    text.starts_with('+') && text.ends_with(" EXP")
}

fn is_lone_base_exp(text: &str) -> bool {
    text.starts_with('+') && text.ends_with(" base EXP") && !text.contains(" · ")
}

impl Default for ChatWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatWindow {
    pub fn new() -> Self {
        Self {
            input: TextInput::new(MAX_INPUT_LEN, false),
            whisper_target: TextInput::new(MAX_WHISPER_NAME_LEN, false),
            messages: Vec::new(),
            active: false,
            has_grf_textures: false,
            focused_input: INPUT_ID,
            bounding_rect: None,
            frameless: false,
            bottom_reserve: 0.0,
            tap_to_type: false,
            place: None,
            idle_fade: None,
            backing: false,
            arrived: Vec::new(),
            max_width: None,
            sent_history: Vec::new(),
            history_index: None,
            draft: String::new(),
            initial_size_index: None,
            pending_focus: false,
            whisper_history: Vec::new(),
            whisper_menu_open: false,
            composing: false,
            send_tapped: false,
        }
    }

    /// Remembers a recent whisper partner (most recent first, capped), so the
    /// Whisper tab's history dropdown can re-target them without retyping.
    pub fn remember_whisper(&mut self, name: String) {
        if name.is_empty() {
            return;
        }
        self.whisper_history.retain(|n| n != &name);
        self.whisper_history.insert(0, name);
        self.whisper_history.truncate(MAX_WHISPER_HISTORY);
    }

    pub fn start_whisper(&mut self, name: String) {
        self.whisper_target.text = name;
        self.whisper_target.cursor_pos = self.whisper_target.text.chars().count();
        self.active = true;
        self.pending_focus = true;
    }

    pub fn set_initial_size_index(&mut self, index: usize) {
        self.initial_size_index = Some(index);
    }

    pub fn get_size_index(&self, state: &StateCache) -> usize {
        state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .map(|s| s.size_index)
            .unwrap_or(DEFAULT_SIZE_INDEX)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// cb: the line is being typed in the touch compose bar (iOS's own keyboard bar is not wanted then)
    pub fn composing(&self) -> bool {
        self.active && self.composing
    }

    /// Opens the input line with the focus (the iOS HUD's chat button), as Enter does
    pub fn open_input(&mut self) {
        self.active = true;
        self.pending_focus = true;
    }

    /// Drops the input focus and the half-typed line without sending it.
    pub fn cancel_input(&mut self) {
        self.input.text.clear();
        self.input.cursor_pos = 0;
        self.history_index = None;
        self.draft.clear();
        self.active = false;
        self.send_tapped = false;
    }

    /// Where it was drawn last
    pub fn bounds(&self) -> Option<Rect> {
        self.bounding_rect
    }

    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        self.bounding_rect
            .as_ref()
            .is_some_and(|r| r.contains(x, y))
    }

    pub fn add_message(&mut self, text: String, color: [f32; 4], channel: ChatChannel) {
        // ta: the stock server's developer lines at login are not the player's business
        if is_server_dev_line(&text) {
            return;
        }
        self.messages.push(ChatLine {
            text,
            color,
            channel,
        });
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
            if self.arrived.len() >= self.messages.len() + 1 {
                self.arrived.remove(0);
            }
        }
    }

    /// fx1 (rv1 C2, C3): an EXP line, one per kill: the job EXP that follows a base line joins it ("+15 base · +4
    /// job EXP"); a loss is said as one ("Lost 9 job EXP (0.02%)", never "Gained -9")
    pub fn add_exp(&mut self, amount: i64, is_base: bool, percentage: f64, color: [f32; 4]) {
        let kind = if is_base { "base" } else { "job" };
        if amount < 0 {
            self.add_message(format!("Lost {} {kind} EXP ({:.2}%)", amount.unsigned_abs(), percentage.abs()), [1.0, 0.62, 0.35, 1.0], ChatChannel::System);
            return;
        }
        if !is_base
            && let Some(last) = self.messages.last_mut()
            && is_lone_base_exp(&last.text)
        {
            last.text = format!("{} · +{amount} job EXP", last.text.trim_end_matches(" base EXP").to_string() + " base");
            return;
        }
        self.add_message(format!("+{amount} {kind} EXP"), color, ChatChannel::System);
    }

    pub fn add_chat(&mut self, message: String) {
        self.add_message(message, WHITE, ChatChannel::Public);
    }

    pub fn add_own_chat(&mut self, message: String) {
        self.add_message(message, GREEN, ChatChannel::Public);
    }

    pub fn add_chat_colored(&mut self, message: String, color: [f32; 4]) {
        self.add_message(message, color, ChatChannel::Public);
    }

    pub fn add_notice(&mut self, message: String) {
        self.add_message(message, WHITE, ChatChannel::System);
    }

    pub fn add_system(&mut self, message: String) {
        self.add_message(message, YELLOW, ChatChannel::System);
    }

    pub fn add_party(&mut self, message: String) {
        self.add_message(message, PARTY_COLOR, ChatChannel::Party);
    }

    pub fn add_guild(&mut self, message: String) {
        self.add_message(message, GUILD_COLOR, ChatChannel::Guild);
    }

    pub fn add_whisper_in(&mut self, sender: String, message: String) {
        self.add_message(
            format!("(From {sender}) : {message}"),
            WHISPER_IN_COLOR,
            ChatChannel::Whisper,
        );
    }

    pub fn add_whisper_out(&mut self, name: String, message: String) {
        self.add_message(
            format!("(To {name}) : {message}"),
            WHISPER_OUT_COLOR,
            ChatChannel::Whisper,
        );
    }

    pub fn add_error(&mut self, message: String) {
        self.add_message(message, RED, ChatChannel::System);
    }

    /// The lines newer than `fade` seconds, fully drawn until its last second, then fading out
    #[allow(clippy::too_many_arguments)]
    /// cb (playtest: "get rid of the original text entry box entirely ... not in the way when we're typing or over
    /// top of the messages"): the touch HUD in landscape types the line in a bar on the keyboard
    fn compose_mode(&self, ui: &UiFrame) -> bool {
        self.place.is_some()
            && nostalre_resources::platform::handheld()
            && !ui.ctx.pad_labels
            && ui.ctx.screen_width > ui.ctx.screen_height
    }

    /// cb: the compose bar's layout this frame (the keyboard's top as iOS says, or a guess until it does)
    fn compose_layout_for(&self, ui: &UiFrame) -> ComposeLayout {
        let full = ui.ctx.full_rect();
        let kb_top = ui.ctx.keyboard_top.unwrap_or(full.y + (full.h * KEYBOARD_TOP_GUESS).floor());
        let t = ui.touch_min().max(44.0).ceil();
        let send_w = (crate::glass::measure_bold(ui, "Send", 1.0) + 32.0).max(t * 1.6).ceil();
        let whisper = !self.whisper_target.text.is_empty() || self.focused_input == WHISPER_INPUT_ID;
        compose_layout(ui.ctx.screen_width, kb_top, t, crate::hud::style::line(ui), COMPOSE_ROWS, whisper, send_w)
    }

    /// cb: the compose bar (channel chip, the field, Send) on the keyboard and the last lines in a glass panel
    /// above it, newest at the bottom
    fn build_compose(&mut self, ui: &mut UiFrame, layout: &ComposeLayout) {
        use crate::glass;
        use crate::hud::style;
        // the last lines, as many as the panel holds
        let line_h = style::line(ui);
        let wrap_w = layout.lines.w - PADDING * 2.0 - 8.0;
        let lines: Vec<(String, [f32; 4])> = self
            .messages
            .iter()
            .filter(|line| !is_exp_gain(&line.text))
            .flat_map(|line| {
                let wrapped = nostalre_ui::draw::word_wrap(&line.text, wrap_w, |t| style::measure(ui, t), false);
                let color = line.color;
                wrapped.into_iter().map(move |l| (l, color))
            })
            .collect();
        let rows = ((layout.lines.h - PADDING * 2.0) / line_h).floor().max(0.0) as usize;
        let scroll = ui.take_scroll(layout.lines);
        let max_scroll = lines.len().saturating_sub(rows);
        let st = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
        if scroll != 0.0 {
            st.scroll_offset = (st.scroll_offset as isize + scroll.round() as isize).clamp(0, max_scroll as isize) as usize;
        }
        let offset = st.scroll_offset.min(max_scroll);
        let shown = rows.min(lines.len());
        if shown > 0 {
            let end = lines.len() - offset;
            let visible = &lines[end - shown.min(end)..end];
            let h = (PADDING * 2.0 + visible.len() as f32 * line_h + 2.0).ceil();
            let panel = Rect::new(layout.lines.x, layout.lines.y + layout.lines.h - h, layout.lines.w, h);
            glass::info_surface(ui, panel, 10.0, 0.92);
            for (i, (text, color)) in visible.iter().enumerate() {
                let top = panel.y + PADDING + 1.0 + i as f32 * line_h;
                let (ink, bar) = if is_kro_green(*color) {
                    let b = glass::CHAT_GUILD;
                    (glass::INFO_INK, [b[0], b[1], b[2], 0.85])
                } else {
                    (*color, [color[0], color[1], color[2], 0.85])
                };
                glass::push(ui, glass::rounded(Rect::new(panel.x + 5.0, top + 3.0, 3.0, line_h - 4.0), 1.5, bar));
                style::text(ui, panel.x + PADDING + 8.0, style::baseline(ui, top), text, ink);
            }
        }

        // the bar: navy glass with a gold rim, edge to edge of the safe area
        let bar = layout.bar;
        glass::push(ui, glass::rounded(Rect::new(bar.x, bar.y + 2.0, bar.w, bar.h), 14.0, [0.0, 0.0, 0.0, 0.35]));
        glass::push(ui, glass::rounded(bar, 14.0, glass::rgba(240, 214, 150, 0.9)));
        glass::push(ui, glass::rounded(glass::inset(bar, 1.5), 12.5, [0.03, 0.06, 0.13, 0.94]));
        // the field's well
        let well = |r: Rect| glass::rounded(r, 9.0, [1.0, 1.0, 1.0, 0.08]);
        glass::push(ui, well(layout.field));
        if let Some(w) = layout.whisper {
            glass::push(ui, well(w));
        }

        // the typed line centred in its well, one line tall (a taller field is drawn as a multi-line one, from its top)
        let one_line = |r: Rect, inset: f32| Rect::new(r.x + inset, (r.y + (r.h - INPUT_H) / 2.0).floor(), r.w - inset * 2.0, INPUT_H);
        if self.pending_focus {
            self.pending_focus = false;
            self.focused_input = INPUT_ID;
            ui.set_focus(INPUT_ID);
        }
        if ui.ctx.mouse_clicked {
            if layout.whisper.is_some_and(|w| w.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)) {
                self.focused_input = WHISPER_INPUT_ID;
            } else if layout.field.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) {
                self.focused_input = INPUT_ID;
            }
        }
        if let Some(w) = layout.whisper {
            if self.whisper_target.text.is_empty() && self.focused_input != WHISPER_INPUT_ID {
                glass::text(ui, w.x + 8.0, glass::baseline_in(ui, w, 0.9), "To", [1.0, 1.0, 1.0, 0.45], 0.9);
            }
            ui.text_input(WHISPER_INPUT_ID, one_line(w, 4.0), &mut self.whisper_target, TextInputBg::Dark);
        }
        if self.input.text.is_empty() && self.focused_input == INPUT_ID {
            let f = layout.field;
            glass::text(ui, f.x + 10.0, glass::baseline_in(ui, f, 0.9), "Say something", [1.0, 1.0, 1.0, 0.45], 0.9);
        }
        ui.text_input(INPUT_ID, one_line(layout.field, 6.0), &mut self.input, TextInputBg::Dark);

        // the channel chip (the menu opens above it)
        let sticky = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID).send_channel;
        if self.touch_channel_button(ui, layout.chip, sticky) {
            let st = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            st.channel_menu_open = !st.channel_menu_open;
            ui.set_focus(self.focused_input);
        }
        let menu_at = self.draw_channel_menu(ui, layout.chip, true);

        // Send: as Return (next frame), the keyboard kept until the line goes
        let send = layout.send;
        let resp = ui.interact(SEND_BTN_ID, send);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        let ready = !self.input.text.trim().is_empty();
        let held = resp.hovered() && ui.ctx.mouse_down;
        let face = match (ready, held) {
            (true, true) => glass::rgba(40, 110, 200, 1.0),
            (true, false) => glass::rgba(56, 140, 240, 1.0),
            (false, _) => glass::rgba(90, 100, 125, 0.7),
        };
        glass::push(ui, glass::rounded(glass::inset(send, 2.0), (send.h - 4.0) / 2.0, face));
        let label_w = glass::measure_bold(ui, "Send", 1.0);
        let ink = if ready { glass::WHITE } else { [1.0, 1.0, 1.0, 0.6] };
        glass::text_bold(ui, (send.x + (send.w - label_w) / 2.0).floor(), glass::baseline_in(ui, send, 1.0), "Send", ink, 1.0);
        if resp.clicked() {
            self.send_tapped = true;
            ui.set_focus(self.focused_input);
        }

        // a tap anywhere on the bar keeps the keyboard (a tap elsewhere puts it away and closes the chat)
        ui.widen_keyboard_field(bar);
        if let Some(list) = menu_at {
            ui.widen_keyboard_field(list);
        }
    }

    fn draw_fading_lines(&self, ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32, now: f32, fade: f32) {
        let atlas = ui.atlas;
        let lines: Vec<(String, [f32; 4])> = self
            .messages
            .iter()
            .zip(&self.arrived)
            .filter(|(line, _)| !is_exp_gain(&line.text))
            .filter_map(|(line, &at)| {
                let age = now - at;
                (age < fade).then(|| {
                    let alpha = (fade - age).clamp(0.0, 1.0);
                    let c = line.color;
                    (line, [c[0], c[1], c[2], c[3] * alpha])
                })
            })
            .flat_map(|(line, color)| {
                let wrapped = nostalre_ui::draw::word_wrap(&line.text, w - PADDING * 2.0, |t| atlas.measure_text(t), false);
                wrapped.into_iter().map(move |l| (l, color))
            })
            .collect();
        if lines.is_empty() {
            return;
        }
        if self.backing {
            // the newest at the bottom of the place, on a dark-glass backing as wide and tall as the lines shown.
            // fx1 (rv1 C1): at the HUD's text size (it was the classic chat's small type)
            use crate::hud::style;
            let line_h = style::line(ui);
            let lines: Vec<(String, [f32; 4])> = self
                .messages
                .iter()
                .zip(&self.arrived)
                .filter(|(line, _)| !is_exp_gain(&line.text))
                .filter_map(|(line, &at)| {
                    let age = now - at;
                    (age < fade).then(|| {
                        let c = line.color;
                        (line, [c[0], c[1], c[2], c[3] * (fade - age).clamp(0.0, 1.0)])
                    })
                })
                .flat_map(|(line, color)| {
                    let wrapped = nostalre_ui::draw::word_wrap(&line.text, w - PADDING * 2.0 - 6.0, |t| style::measure(ui, t), false);
                    wrapped.into_iter().map(move |l| (l, color))
                })
                .collect();
            let shown = (((h - PADDING) / line_h).max(0.0) as usize).min(lines.len());
            let visible = &lines[lines.len() - shown..];
            let alpha = visible.iter().map(|(_, c)| c[3]).fold(0.0, f32::max);
            let text_w = visible.iter().map(|(t, _)| style::measure(ui, t)).fold(0.0, f32::max);
            let block_h = PADDING * 2.0 + shown as f32 * line_h + 2.0;
            let by = y + h - block_h;
            let bw = (text_w + PADDING * 2.0 + 6.0).min(w);
            // fy1 (rv4 C1): the transient information's navy glass (as the loot pills, hints and banners' ribbon), a
            // light rim; the server's kRO-green lines in white with a green bar at their start (a box of green text
            // was a fourth style); coloured lines (party, whisper, errors) keep their colour and wear the bar too
            let r = Rect::new(x - 3.0, by - 1.0, bw + 3.0 + 4.0, block_h + 2.0);
            crate::glass::info_surface(ui, r, 8.0, alpha);
            for (i, (text, color)) in visible.iter().enumerate() {
                let top = by + PADDING + i as f32 * line_h;
                // fy3's info ink and chat prefix tones (glass.rs)
                let (ink, bar) = if is_kro_green(*color) {
                    let i = crate::glass::INFO_INK;
                    let b = crate::glass::CHAT_GUILD;
                    ([i[0], i[1], i[2], color[3]], [b[0], b[1], b[2], 0.85 * color[3]])
                } else {
                    (*color, [color[0], color[1], color[2], 0.85 * color[3]])
                };
                crate::glass::push(ui, crate::glass::rounded(Rect::new(x + 2.0, top + 3.0, 3.0, line_h - 4.0), 1.5, bar));
                style::text(ui, x + PADDING + 4.0, style::baseline(ui, top), text, ink);
            }
            return;
        }
        self.draw_visual_lines(ui, x, y, w, h, 0, &lines);
    }

    fn draw_visual_lines(
        &self,
        ui: &mut UiFrame,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        scroll_offset: usize,
        visual_lines: &[(String, [f32; 4])],
    ) {
        use nostalre_ui::draw;
        let line_h = LINE_H;
        let padding = PADDING;

        if !self.frameless {
            let bg_color = [0.0, 0.0, 0.0, 0.8];
            let (v, i) = draw::quad_vertices(x, y, w, h, bg_color);
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::White,
            });
        }

        let max_lines = visible_line_count(h);
        let end = visual_lines.len().saturating_sub(scroll_offset);
        let start = end.saturating_sub(max_lines);
        let visible = &visual_lines[start..end];

        for (i, (text, color)) in visible.iter().enumerate() {
            let text_y = y + padding + (i as f32) * line_h + ui.atlas.line_height;
            if self.frameless {
                crate::hud::style::outlined(ui, x + padding, text_y, text, *color);
            } else {
                ui.text(x + padding, text_y, text, *color);
            }
        }
    }

    fn draw_scrollbar_filtered(
        &self,
        ui: &mut UiFrame,
        x: f32,
        y: f32,
        h: f32,
        scroll_offset: usize,
        total: usize,
    ) {
        use nostalre_ui::draw;
        let scrollbar_w = SCROLLBAR_W;
        let scroll_btn_h = SCROLL_BTN_H;

        let max_lines = visible_line_count(h);
        let max_scroll = total.saturating_sub(max_lines);

        let track_color = [0.0, 0.0, 0.0, 0.3];
        let (v, i) = draw::quad_vertices(x, y, scrollbar_w, h, track_color);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: draw::TextureRef::White,
        });

        let up_rect = Rect::new(x, y, scrollbar_w, scroll_btn_h);
        let up_response = ui.interact(SCROLL_UP_ID, up_rect);
        if up_response.hovered() {
            ui.any_interactive_hovered = true;
        }
        if self.has_grf_textures {
            let (v, i) = draw::quad_vertices(x, y, scrollbar_w, scroll_btn_h, [1.0, 1.0, 1.0, 1.0]);
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::Named(SCROLL_UP.into()),
            });
        } else {
            let color = if up_response.hovered() {
                [0.5, 0.5, 0.6, 1.0]
            } else {
                [0.3, 0.3, 0.4, 1.0]
            };
            let (v, i) = draw::quad_vertices(x, y, scrollbar_w, scroll_btn_h, color);
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::White,
            });
            ui.text(
                x + (3.0),
                y + ui.atlas.line_height,
                "\u{25B2}",
                [0.8, 0.8, 0.8, 1.0],
            );
        }

        let down_y = y + h - scroll_btn_h;
        let down_rect = Rect::new(x, down_y, scrollbar_w, scroll_btn_h);
        let down_response = ui.interact(SCROLL_DOWN_ID, down_rect);
        if down_response.hovered() {
            ui.any_interactive_hovered = true;
        }
        if self.has_grf_textures {
            let (v, i) =
                draw::quad_vertices(x, down_y, scrollbar_w, scroll_btn_h, [1.0, 1.0, 1.0, 1.0]);
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::Named(SCROLL_DOWN.into()),
            });
        } else {
            let color = if down_response.hovered() {
                [0.5, 0.5, 0.6, 1.0]
            } else {
                [0.3, 0.3, 0.4, 1.0]
            };
            let (v, i) = draw::quad_vertices(x, down_y, scrollbar_w, scroll_btn_h, color);
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::White,
            });
            ui.text(
                x + (3.0),
                down_y + ui.atlas.line_height,
                "\u{25BC}",
                [0.8, 0.8, 0.8, 1.0],
            );
        }

        if up_response.clicked() || down_response.clicked() {
            let delta: isize = if up_response.clicked() { 1 } else { -1 };
            let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            let new_offset = (state.scroll_offset as isize + delta).clamp(0, max_scroll as isize);
            state.scroll_offset = new_offset as usize;
        }

        if total > max_lines && max_scroll > 0 {
            let track_h = h - scroll_btn_h * 2.0;
            let track_top = y + scroll_btn_h;
            let thumb_ratio = max_lines as f32 / total as f32;
            let thumb_h = (track_h * thumb_ratio).max(10.0);
            let scroll_ratio = scroll_offset as f32 / max_scroll as f32;
            // scroll_offset 0 = at bottom, max = at top, so thumb starts at bottom when offset=0
            let thumb_y = track_top + (track_h - thumb_h) * (1.0 - scroll_ratio);

            let thumb_rect = Rect::new(x, thumb_y, scrollbar_w, thumb_h);
            let t = ui.drag_handle(SCROLL_THUMB_ID, thumb_rect, true);
            if t.started {
                ui.state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_scroll = scroll_offset as f32;
            }
            if t.dragging {
                let start = ui
                    .state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_scroll;
                let delta_scroll = -(t.delta_y / track_h) * max_scroll as f32;
                let offset = (start + delta_scroll).round().clamp(0.0, max_scroll as f32);
                ui.state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .scroll_offset = offset as usize;
            }

            let thumb_active = t.dragging || t.hovered;
            let thumb_color = if thumb_active {
                [0.6, 0.6, 0.7, 0.9]
            } else {
                [0.5, 0.5, 0.6, 0.8]
            };
            let (v, i) = draw::quad_vertices(
                x + (2.0),
                thumb_y,
                scrollbar_w - (4.0),
                thumb_h,
                thumb_color,
            );
            ui.draw_calls.push(draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: draw::TextureRef::White,
            });
        }
    }

    /// ta: the touch HUD's channel button: a finger-sized tap area, a glass disc in the channel's colour with its
    /// initial (S, P, G, W)
    fn touch_channel_button(&self, ui: &mut UiFrame, r: Rect, channel: SendChannel) -> bool {
        use crate::glass;
        let resp = ui.interact(CHANNEL_BTN_ID, r);
        let d = (r.w * 0.62).floor();
        let disc = Rect::new((r.x + (r.w - d) / 2.0).floor(), (r.y + (r.h - d) / 2.0).floor(), d, d);
        let c = channel.color();
        glass::push(ui, glass::rounded(disc, d / 2.0, glass::rgba(240, 214, 150, 0.95)));
        let held = resp.hovered() && ui.ctx.mouse_down;
        let k = if held { 0.7 } else { 0.95 };
        glass::push(ui, glass::rounded(glass::inset(disc, 2.0), d / 2.0 - 2.0, [c[0] * k, c[1] * k, c[2] * k, 0.95]));
        let (mark, ink) = match channel {
            SendChannel::Public => ("All", glass::INK),
            SendChannel::Party => ("Pty", glass::WHITE),
            SendChannel::Guild => ("Gld", glass::WHITE),
            SendChannel::Whisper => ("W", glass::WHITE),
        };
        let s = glass::fit_scale(ui, mark, disc.w - 6.0, 0.72);
        let w = glass::measure_bold(ui, mark, s);
        glass::text_bold(ui, (disc.x + (disc.w - w) / 2.0).floor(), glass::baseline_in(ui, disc, s), mark, ink, s);
        resp.clicked()
    }

    fn draw_bubble(&self, ui: &mut UiFrame, id: WidgetId, rect: Rect, tint: [f32; 4]) -> bool {
        use nostalre_ui::draw;
        let resp = ui.interact(id, rect);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        let color = if resp.hovered() {
            [
                (tint[0] + 0.25).min(1.0),
                (tint[1] + 0.25).min(1.0),
                (tint[2] + 0.25).min(1.0),
                tint[3],
            ]
        } else {
            tint
        };
        let tex = if self.has_grf_textures {
            draw::TextureRef::Named(BUBBLE_TEX.into())
        } else {
            draw::TextureRef::White
        };
        let (v, i) = draw::quad_vertices(rect.x, rect.y, rect.w, rect.h, color);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: tex,
        });
        resp.clicked()
    }

    /// The channel menu when open; returns where its list was drawn
    fn draw_channel_menu(&mut self, ui: &mut UiFrame, anchor: Rect, touch: bool) -> Option<Rect> {
        let open = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .channel_menu_open;
        if !open {
            return None;
        }
        use nostalre_ui::draw;
        // ta: by touch, rows a finger tall and the labels at the HUD's size (they were 14-unit rows)
        let item_h = if touch { ui.touch_min().max(44.0).ceil() } else { CHANNEL_MENU_ITEM_H };
        let w = SEND_CHANNELS
            .iter()
            .map(|c| if touch { crate::glass::measure_bold(ui, c.label(), 1.0) + 24.0 } else { ui.atlas.measure_text(c.label()) })
            .fold(0.0_f32, f32::max)
            + 8.0;
        let w = w.max(if touch { 150.0 } else { 72.0 });
        let h = SEND_CHANNELS.len() as f32 * item_h;
        // cb: on screen when the anchor is at the left (the compose bar's chip)
        let list = Rect::new((anchor.x + anchor.w - w).max(0.0), anchor.y - h, w, h);
        ui.begin_popup_layer(list);
        let (v, i) = draw::quad_vertices(list.x, list.y, list.w, list.h, [0.1, 0.1, 0.13, 0.97]);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: draw::TextureRef::White,
        });
        let mut picked = None;
        for (idx, ch) in SEND_CHANNELS.iter().enumerate() {
            let item = Rect::new(list.x, list.y + idx as f32 * item_h, w, item_h);
            let r = ui.interact(WidgetId(CHANNEL_MENU_ITEM_BASE + idx as u32), item);
            if r.hovered() {
                ui.any_interactive_hovered = true;
                let (v, i) =
                    draw::quad_vertices(item.x, item.y, item.w, item.h, [0.28, 0.28, 0.36, 1.0]);
                ui.draw_calls.push(draw::DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: draw::TextureRef::White,
                });
            }
            if touch {
                crate::glass::text_bold(ui, item.x + 12.0, crate::glass::baseline_in(ui, item, 1.0), ch.label(), ch.color(), 1.0);
            } else {
                ui.text(
                    item.x + 4.0,
                    item.y + MENU_TEXT_BASELINE,
                    ch.label(),
                    ch.color(),
                );
            }
            if r.clicked() {
                picked = Some(*ch);
            }
        }
        ui.end_popup_layer();

        let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
        if let Some(ch) = picked {
            state.send_channel = ch;
            state.channel_menu_open = false;
            self.whisper_target.text.clear();
            self.whisper_target.cursor_pos = 0;
            if touch && self.active {
                ui.set_focus(self.focused_input);
            }
        } else if ui.ctx.mouse_pressed
            && !anchor.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
            && !list.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
        {
            state.channel_menu_open = false;
        }
        Some(list)
    }

    fn draw_whisper_list_button(&mut self, ui: &mut UiFrame, btn_rect: Rect, popup_anchor: Rect) {
        use nostalre_ui::draw;
        let has_history = !self.whisper_history.is_empty();
        let clicked = ui
            .button(WHISPER_MENU_BTN_ID, btn_rect, &LIST_BTN, "\u{25BC}")
            .clicked();
        if clicked && has_history {
            self.whisper_menu_open = !self.whisper_menu_open;
        }

        if !self.whisper_menu_open || !has_history {
            return;
        }

        let list_h = self.whisper_history.len() as f32 * WHISPER_MENU_ITEM_H;
        let list_w = self
            .whisper_history
            .iter()
            .map(|n| ui.atlas.measure_text(n))
            .fold(0.0_f32, f32::max)
            .max(popup_anchor.w - 6.0)
            + 6.0;
        let list = Rect::new(popup_anchor.x, popup_anchor.y - list_h, list_w, list_h);
        ui.begin_popup_layer(list);
        let (v, i) = draw::quad_vertices(list.x, list.y, list.w, list.h, [0.1, 0.1, 0.13, 0.97]);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: draw::TextureRef::White,
        });
        let mut picked = None;
        for (idx, name) in self.whisper_history.iter().enumerate() {
            let item = Rect::new(
                list.x,
                list.y + idx as f32 * WHISPER_MENU_ITEM_H,
                list.w,
                WHISPER_MENU_ITEM_H,
            );
            let r = ui.interact(WidgetId(WHISPER_MENU_ITEM_BASE + idx as u32), item);
            if r.hovered() {
                ui.any_interactive_hovered = true;
                let (v, i) =
                    draw::quad_vertices(item.x, item.y, item.w, item.h, [0.28, 0.28, 0.36, 1.0]);
                ui.draw_calls.push(draw::DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: draw::TextureRef::White,
                });
            }
            ui.text(
                item.x + 3.0,
                item.y + MENU_TEXT_BASELINE,
                name,
                [0.9, 0.9, 0.9, 1.0],
            );
            if r.clicked() {
                picked = Some(idx);
            }
        }
        ui.end_popup_layer();

        if let Some(idx) = picked {
            self.whisper_target.text = self.whisper_history[idx].clone();
            self.whisper_target.cursor_pos = self.whisper_target.text.chars().count();
            self.whisper_menu_open = false;
            self.focused_input = WHISPER_INPUT_ID;
        } else if ui.ctx.mouse_pressed
            && !btn_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
            && !list.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
        {
            self.whisper_menu_open = false;
        }
    }

    fn draw_height_handle(&self, ui: &mut UiFrame, x: f32, y: f32, w: f32) {
        use nostalre_ui::draw;
        let color = [0.4, 0.4, 0.5, 0.8];
        let visual_y = y - DRAG_HANDLE_VISUAL / 2.0;
        let (v, i) = draw::quad_vertices(x, visual_y, w, DRAG_HANDLE_VISUAL, color);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: draw::TextureRef::White,
        });
    }

    fn draw_width_handle(&self, ui: &mut UiFrame, x: f32, y: f32, h: f32) {
        use nostalre_ui::draw;
        let color = [0.4, 0.4, 0.5, 0.8];
        let visual_x = x - DRAG_HANDLE_VISUAL / 2.0;
        let (v, i) = draw::quad_vertices(visual_x, y, DRAG_HANDLE_VISUAL, h, color);
        ui.draw_calls.push(draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: draw::TextureRef::White,
        });
    }
}

impl Window for ChatWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        vec![
            DIALOG_BG,
            SCROLL_UP,
            SCROLL_DOWN,
            LIST_BTN.normal,
            LIST_BTN.hover,
            LIST_BTN.pressed,
            BUBBLE_TEX,
        ]
    }
}

impl InGameWindow for ChatWindow {
    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        let mut events = Vec::new();
        let screen_h = ui.ctx.screen_height;
        let input_h = INPUT_H;
        let padding = PADDING;
        let scrollbar_w = SCROLLBAR_W;
        let max_msg_h = (screen_h - input_h - (50.0)).max(MIN_MSG_AREA_H);

        let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
        if !state.initialized {
            let idx = self.initial_size_index.take().unwrap_or(DEFAULT_SIZE_INDEX);
            state.size_index = idx;
            state.msg_area_h = SIZE_CYCLE[idx];
            state.chat_w = DEFAULT_CHAT_W;
            state.pos_x = padding;
            let default_h = SIZE_CYCLE[idx] + input_h;
            state.pos_y = screen_h - default_h - padding;
            state.initialized = true;
        }

        if let Some(p) = self.place {
            state.size_index = state.size_index.max(2);
            state.pos_x = p.x;
            state.pos_y = p.y;
            state.chat_w = p.w;
            state.msg_area_h = (p.h - input_h).max(0.0);
        }
        let size_index = state.size_index;
        let mut msg_area_h = state.msg_area_h;
        let mut chat_w = state.chat_w;

        if size_index == 0 {
            self.bounding_rect = None;
            return events;
        }

        let show_messages = size_index >= 2 && msg_area_h > 0.0;
        let chat_x = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .pos_x;
        let chat_y = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .pos_y;

        if show_messages {
            let handle_center_y = chat_y + msg_area_h;
            let handle_rect = Rect::new(
                chat_x,
                handle_center_y - DRAG_HIT_AREA / 2.0,
                chat_w,
                DRAG_HIT_AREA,
            );
            let h = ui.drag_handle(HEIGHT_DRAG_ID, handle_rect, true);
            if h.started {
                ui.state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_msg_h = msg_area_h;
            }
            if h.dragging {
                let start = ui
                    .state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_msg_h;
                msg_area_h = (start - h.delta_y).clamp(MIN_MSG_AREA_H, max_msg_h);
            }
            let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            if h.dragging || msg_area_h != state.msg_area_h {
                state.msg_area_h = msg_area_h;
            }
        }

        let total_h = if show_messages {
            msg_area_h + input_h
        } else {
            input_h
        };

        {
            let right_edge_x = chat_x + chat_w;
            let handle_rect = Rect::new(
                right_edge_x - DRAG_HIT_AREA / 2.0,
                chat_y,
                DRAG_HIT_AREA,
                total_h,
            );
            let w = ui.drag_handle(WIDTH_DRAG_ID, handle_rect, true);
            if w.started {
                ui.state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_chat_w = chat_w;
            }
            if w.dragging {
                let start = ui
                    .state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .drag_start_chat_w;
                chat_w = (start + w.delta_x).clamp(MIN_CHAT_W, MAX_CHAT_W);
            }
            let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            if w.dragging || chat_w != state.chat_w {
                state.chat_w = chat_w;
            }
        }
        chat_w = chat_w.min(ui.ctx.screen_width.max(MIN_CHAT_W));
        // kRO's least width comes back once the HUD lets go
        chat_w = match self.max_width {
            Some(max) => chat_w.min(max),
            None => chat_w.max(MIN_CHAT_W),
        };
        msg_area_h = msg_area_h.min(max_msg_h);
        if let Some(p) = self.place {
            chat_w = p.w;
            msg_area_h = (p.h - input_h).max(0.0);
        }
        {
            let fitted_h = if size_index >= 2 && msg_area_h > 0.0 {
                msg_area_h + input_h
            } else {
                input_h
            };
            let (screen_w, screen_h) = (ui.ctx.screen_width, ui.ctx.screen_height);
            let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            state.chat_w = chat_w;
            state.msg_area_h = msg_area_h;
            state.pos_x = state.pos_x.clamp(0.0, (screen_w - chat_w).max(0.0));
            let lowest = screen_h - fitted_h - self.bottom_reserve;
            state.pos_y = state.pos_y.clamp(0.0, lowest.max(0.0));
            if let Some(p) = self.place {
                state.pos_x = p.x;
                state.pos_y = p.y;
            }
        }

        let tex_scale = chat_w / TEX_NATIVE_W;

        let show_messages = size_index >= 2 && msg_area_h > 0.0;
        let total_h = if show_messages {
            msg_area_h + input_h
        } else {
            input_h
        };
        let chat_x = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .pos_x;
        let chat_y = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .pos_y;

        // iOS HUD: the input closed, the newest lines alone, fading, and no taps taken
        if let Some(fade) = self.idle_fade {
            let now = ui.elapsed_secs;
            if self.arrived.len() > self.messages.len() {
                let extra = self.arrived.len() - self.messages.len();
                self.arrived.drain(..extra);
            }
            while self.arrived.len() < self.messages.len() {
                self.arrived.push(now);
            }
            if !self.active && !self.pending_focus {
                self.bounding_rect = None;
                self.composing = false;
                let owns_keyboard = matches!(ui.keyboard_owner(), None | Some(INPUT_ID));
                if ui.enter_pressed() && owns_keyboard {
                    self.open_input();
                    return events;
                }
                // not over a window (a sheet opened beside the rail): the lines are drawn after the windows
                let covered = ui.window_over(chat_x + 20.0, chat_y + 20.0)
                    || ui.window_over(chat_x + chat_w / 2.0, chat_y + msg_area_h / 2.0);
                if show_messages && !covered {
                    self.draw_fading_lines(ui, chat_x, chat_y, chat_w, msg_area_h, now, fade);
                }
                return events;
            }
        }
        // cb: the touch HUD's line typed in the bar on the keyboard (landscape)
        let compose = (self.active && self.compose_mode(ui)).then(|| self.compose_layout_for(ui));
        self.composing = compose.is_some();
        self.bounding_rect = Some(compose.map_or(Rect::new(chat_x, chat_y, chat_w, total_h), |c| c.area()));

        ui.ensure_in_z_order(CHAT_WINDOW_ID);
        ui.enter_window(CHAT_WINDOW_ID, self.bounding_rect.unwrap());
        if !ui.is_current_window_occluded()
            && ui.ctx.mouse_clicked
            && self
                .bounding_rect
                .unwrap()
                .contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
        {
            ui.bring_to_front(CHAT_WINDOW_ID);
        }

        let owns_keyboard = matches!(
            ui.keyboard_owner(),
            None | Some(INPUT_ID) | Some(WHISPER_INPUT_ID)
        );
        // cb: the compose bar's Send is Return
        let send_tap = std::mem::take(&mut self.send_tapped) && self.active;
        let enter = (ui.enter_pressed() && owns_keyboard) || send_tap;
        let tapped = self.tap_to_type
            && !self.active
            && !ui.is_current_window_occluded()
            && ui.ctx.mouse_clicked
            && self
                .bounding_rect
                .unwrap()
                .contains(ui.ctx.mouse_x, ui.ctx.mouse_y);

        if (enter || tapped) && !self.active {
            self.active = true;
            let forced = if ui.ctx.ctrl_pressed {
                Some(SendChannel::Party)
            } else if ui.ctx.alt_pressed {
                Some(SendChannel::Guild)
            } else {
                None
            };
            if let Some(channel) = forced {
                ui.state
                    .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                    .send_channel = channel;
                self.whisper_target.text.clear();
                self.whisper_target.cursor_pos = 0;
            }
            ui.set_focus(INPUT_ID);
            return events;
        }

        if self.active {
            if enter {
                if !self.input.text.trim().is_empty() {
                    let message = self.input.text.clone();
                    if self.sent_history.last() != Some(&message) {
                        self.sent_history.push(message.clone());
                        if self.sent_history.len() > MAX_HISTORY {
                            self.sent_history.remove(0);
                        }
                    }
                    self.history_index = None;
                    self.draft.clear();
                    self.input.text.clear();
                    self.input.cursor_pos = 0;
                    let sticky = ui
                        .state
                        .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                        .send_channel;
                    let whisper = self.whisper_target.text.trim().to_string();
                    let channel = effective_channel(
                        &message,
                        sticky,
                        ui.ctx.ctrl_pressed,
                        ui.ctx.alt_pressed,
                        !whisper.is_empty(),
                    );
                    if matches!(channel, SendChannel::Party | SendChannel::Guild) {
                        ui.state
                            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                            .send_channel = channel;
                        self.whisper_target.text.clear();
                        self.whisper_target.cursor_pos = 0;
                    }
                    if channel == SendChannel::Whisper {
                        self.remember_whisper(whisper.clone());
                        events.push(GameEvent::RequestSendWhisper {
                            name: whisper,
                            message,
                        });
                    } else {
                        events.push(GameEvent::RequestSendChat {
                            message: route_message(message, channel),
                        });
                    }
                }
                self.active = false;
            } else {
                if self.history_index.is_some() && !ui.ctx.typed_chars.is_empty() {
                    self.history_index = None;
                }

                if ui.ctx.key_up && !self.sent_history.is_empty() {
                    match self.history_index {
                        None => {
                            self.draft = self.input.text.clone();
                            self.history_index = Some(0);
                        }
                        Some(i) if i + 1 < self.sent_history.len() => {
                            self.history_index = Some(i + 1);
                        }
                        _ => {}
                    }
                    if let Some(i) = self.history_index {
                        let msg = &self.sent_history[self.sent_history.len() - 1 - i];
                        self.input.text = msg.clone();
                        self.input.cursor_pos = self.input.text.chars().count();
                    }
                }

                if ui.ctx.key_down {
                    match self.history_index {
                        Some(0) => {
                            self.history_index = None;
                            self.input.text = self.draft.clone();
                            self.input.cursor_pos = self.input.text.chars().count();
                        }
                        Some(i) => {
                            self.history_index = Some(i - 1);
                            let msg = &self.sent_history[self.sent_history.len() - 1 - (i - 1)];
                            self.input.text = msg.clone();
                            self.input.cursor_pos = self.input.text.chars().count();
                        }
                        None => {}
                    }
                }
            }
        }

        if let Some(layout) = compose {
            if self.active {
                self.build_compose(ui, &layout);
            }
            return events;
        }

        if show_messages {
            let text_area_w = chat_w - padding * 2.0;
            let atlas = ui.atlas;
            let visual_lines: Vec<(String, [f32; 4])> = self
                .messages
                .iter()
                .flat_map(|line| {
                    let wrapped = nostalre_ui::draw::word_wrap(
                        &line.text,
                        text_area_w,
                        |t| atlas.measure_text(t),
                        false,
                    );
                    let color = line.color;
                    wrapped.into_iter().map(move |w| (w, color))
                })
                .collect();
            let total_visual = visual_lines.len();

            let msg_rect = Rect::new(chat_x, chat_y, chat_w, msg_area_h);
            let hovered = msg_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y);
            if hovered {
                ui.any_hovered = true;
            }
            let scroll = ui.take_scroll(msg_rect);
            if scroll != 0.0 {
                let max_lines = visible_line_count(msg_area_h);
                let max_scroll = total_visual.saturating_sub(max_lines);
                let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
                let delta = scroll.round() as isize;
                let new_offset =
                    (state.scroll_offset as isize + delta).clamp(0, max_scroll as isize);
                state.scroll_offset = new_offset as usize;
            }

            let scroll_offset = ui
                .state
                .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
                .scroll_offset;
            self.draw_visual_lines(
                ui,
                chat_x,
                chat_y,
                chat_w,
                msg_area_h,
                scroll_offset,
                &visual_lines,
            );
            if !self.frameless {
                self.draw_scrollbar_filtered(
                    ui,
                    chat_x + chat_w - scrollbar_w,
                    chat_y,
                    msg_area_h,
                    scroll_offset,
                    total_visual,
                );
                self.draw_height_handle(ui, chat_x, chat_y + msg_area_h, chat_w);
            }
        }

        let input_y = chat_y + if show_messages { msg_area_h } else { 0.0 };
        let bubble_y = input_y + (input_h - BUBBLE_SIZE) / 2.0;
        let height_bubble = Rect::new(
            chat_x + chat_w - padding * tex_scale - BUBBLE_SIZE,
            bubble_y,
            BUBBLE_SIZE,
            BUBBLE_SIZE,
        );
        let channel_bubble = Rect::new(
            height_bubble.x - BUBBLE_GAP - BUBBLE_SIZE,
            bubble_y,
            BUBBLE_SIZE,
            BUBBLE_SIZE,
        );
        // ta: the touch HUD's chat (placed by the HUD, on a handheld): the size bubble goes (the HUD sets the chat's
        // size, so it did nothing) and the channel's is a finger-sized button at the input's right end (both were
        // 7-point dots)
        let touch_chat = self.place.is_some() && nostalre_resources::platform::handheld();
        let (height_bubble, channel_bubble) = if touch_chat {
            let t = ui.touch_min().max(44.0).ceil();
            let ch = Rect::new(chat_x + chat_w - t, (input_y + (input_h - t) / 2.0).floor(), t, t);
            (Rect::new(ch.x + ch.w, ch.y, 0.0, 0.0), ch)
        } else {
            (height_bubble, channel_bubble)
        };
        let whisper_rect = Rect::new(
            chat_x + WHISPER_NATIVE_X * tex_scale,
            input_y,
            WHISPER_NATIVE_W * tex_scale,
            input_h,
        );
        let list_rect = Rect::new(
            chat_x + LIST_NATIVE_X * tex_scale,
            input_y,
            LIST_BTN_W * tex_scale,
            input_h,
        );
        let msg_x = chat_x + MSG_NATIVE_X * tex_scale;
        let msg_right = (chat_x + (TEX_NATIVE_W - MSG_NATIVE_RIGHT) * tex_scale)
            .min(channel_bubble.x - INPUT_GAP);
        let msg_rect = Rect::new(msg_x, input_y, (msg_right - msg_x).max(20.0), input_h);

        if self.active {
            let input_bg = if self.frameless && touch_chat {
                // ta: a field you can see while typing (the underlines alone left a caret over the world)
                let row = Rect::new(chat_x, input_y - 6.0, channel_bubble.x - 6.0 - chat_x, input_h + 12.0);
                crate::glass::push(ui, crate::glass::rounded(row, 10.0, crate::glass::rgba(240, 214, 150, 0.85)));
                crate::glass::push(ui, crate::glass::rounded(crate::glass::inset(row, 1.5), 8.5, [0.03, 0.06, 0.13, 0.82]));
                if self.input.text.is_empty() && self.focused_input == INPUT_ID {
                    crate::glass::text(ui, msg_rect.x + 4.0, crate::glass::baseline_in(ui, msg_rect, 0.9), "Say something", [1.0, 1.0, 1.0, 0.45], 0.9);
                }
                crate::hud::style::underline(ui, whisper_rect);
                TextInputBg::Dark
            } else if self.frameless {
                crate::hud::style::underline(ui, whisper_rect);
                crate::hud::style::underline(ui, msg_rect);
                TextInputBg::Dark
            } else if self.has_grf_textures {
                let (v, i) =
                    nostalre_ui::draw::quad_vertices(chat_x, input_y, chat_w, input_h, [1.0; 4]);
                ui.draw_calls.push(nostalre_ui::draw::DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: nostalre_ui::draw::TextureRef::Named(DIALOG_BG.into()),
                });
                TextInputBg::Transparent
            } else {
                let (v, i) = nostalre_ui::draw::quad_vertices(
                    chat_x,
                    input_y,
                    chat_w,
                    input_h,
                    [0.0, 0.0, 0.0, 0.6],
                );
                ui.draw_calls.push(nostalre_ui::draw::DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: nostalre_ui::draw::TextureRef::White,
                });
                TextInputBg::Gray
            };

            if self.pending_focus {
                self.pending_focus = false;
                self.focused_input = INPUT_ID;
                ui.set_focus(INPUT_ID);
            }
            if ui.ctx.key_tab && owns_keyboard {
                self.focused_input = if self.focused_input == INPUT_ID {
                    WHISPER_INPUT_ID
                } else {
                    INPUT_ID
                };
                ui.set_focus(self.focused_input);
            }
            if ui.ctx.mouse_clicked {
                if whisper_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) {
                    self.focused_input = WHISPER_INPUT_ID;
                } else if msg_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) {
                    self.focused_input = INPUT_ID;
                }
            }

            ui.text_input(
                WHISPER_INPUT_ID,
                whisper_rect,
                &mut self.whisper_target,
                input_bg,
            );
            let popup_anchor = Rect::new(
                whisper_rect.x,
                input_y,
                list_rect.x + list_rect.w - whisper_rect.x,
                input_h,
            );
            self.draw_whisper_list_button(ui, list_rect, popup_anchor);
            ui.text_input(INPUT_ID, msg_rect, &mut self.input, input_bg);
        } else {
            self.whisper_menu_open = false;
        }

        let sticky = ui
            .state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .send_channel;
        let channel_tapped = if touch_chat {
            self.touch_channel_button(ui, channel_bubble, sticky)
        } else {
            self.draw_bubble(ui, CHANNEL_BTN_ID, channel_bubble, sticky.color())
        };
        if channel_tapped {
            let st = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            st.channel_menu_open = !st.channel_menu_open;
            // ta: the touch button sits beside the field: a tap on it keeps the field (and the keyboard) up
            if touch_chat && self.active {
                ui.set_focus(self.focused_input);
            }
        }
        if (!touch_chat && self.draw_bubble(ui, SIZE_BTN_ID, height_bubble, [0.55, 0.55, 0.6, 1.0]))
            || ui.ctx.key_f10
        {
            let st = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            let next = st.size_index + 1;
            st.size_index = if next >= SIZE_CYCLE.len() { 1 } else { next };
            let old_h = st.msg_area_h;
            st.msg_area_h = SIZE_CYCLE[st.size_index];
            st.pos_y -= st.msg_area_h - old_h;
        }
        let menu_at = self.draw_channel_menu(ui, channel_bubble, touch_chat);
        if touch_chat && self.active {
            ui.widen_keyboard_field(channel_bubble);
            if let Some(list) = menu_at {
                ui.widen_keyboard_field(list);
            }
        }

        {
            let input_row = Rect::new(chat_x, input_y, chat_w, input_h);
            let on_widget = channel_bubble.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
                || height_bubble.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
                || (self.active
                    && (whisper_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
                        || list_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
                        || msg_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)));
            let in_input = input_row.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) && !on_widget;
            let in_msg_area = show_messages && {
                let drag_area = Rect::new(
                    chat_x,
                    chat_y,
                    chat_w - scrollbar_w,
                    (msg_area_h - DRAG_HIT_AREA / 2.0).max(0.0),
                );
                drag_area.contains(ui.ctx.mouse_x, ui.ctx.mouse_y)
            };
            let grabbable = (in_input || in_msg_area) && ui.pointer_available();
            let state = ui.state.get_or_default::<ChatWindowState>(CHAT_WINDOW_ID);
            if grabbable && ui.ctx.mouse_clicked && !state.dragging {
                state.dragging = true;
                state.drag_offset_x = ui.ctx.mouse_x - state.pos_x;
                state.drag_offset_y = ui.ctx.mouse_y - state.pos_y;
            }
            if state.dragging {
                if ui.ctx.mouse_down {
                    state.pos_x = (ui.ctx.mouse_x - state.drag_offset_x)
                        .clamp(0.0, ui.ctx.screen_width - chat_w);
                    state.pos_y = (ui.ctx.mouse_y - state.drag_offset_y)
                        .clamp(0.0, ui.ctx.screen_height - total_h);
                } else {
                    state.dragging = false;
                }
            }
        }

        if !self.frameless {
            self.draw_width_handle(ui, chat_x + chat_w, chat_y, total_h);
        }

        events
    }
}

/// cb: the touch compose bar on the keyboard and the panel of last lines above it
#[derive(Clone, Copy, Debug)]
struct ComposeLayout {
    bar: Rect,
    chip: Rect,
    whisper: Option<Rect>,
    field: Rect,
    send: Rect,
    /// The room for the lines (the panel drawn is as tall as the lines it shows, at its bottom)
    lines: Rect,
}

impl ComposeLayout {
    /// What the chat takes (its window)
    fn area(&self) -> Rect {
        let top = self.lines.y.min(self.bar.y);
        Rect::new(self.bar.x, top, self.bar.w, self.bar.y + self.bar.h - top)
    }
}

/// cb: the bar sits on the keyboard's top (`kb_top`) across the safe area (`screen_w`) with the channel chip at its
/// left, the field filling the middle and Send at its right; up to `rows` lines of `line_h` above it, left
fn compose_layout(screen_w: f32, kb_top: f32, t: f32, line_h: f32, rows: usize, whisper: bool, send_w: f32) -> ComposeLayout {
    const MARGIN: f32 = 8.0;
    const GAP: f32 = 4.0;
    let pad = 4.0;
    let bar_h = t + pad * 2.0;
    let bar = Rect::new(MARGIN, (kb_top - GAP - bar_h).floor().max(0.0), (screen_w - MARGIN * 2.0).max(t * 4.0), bar_h);
    let inner_y = bar.y + pad;
    let chip = Rect::new(bar.x + pad, inner_y, t, t);
    let send = Rect::new(bar.x + bar.w - pad - send_w, inner_y, send_w, t);
    let mut x = chip.x + chip.w + GAP;
    let whisper = whisper.then(|| {
        let r = Rect::new(x, inner_y, 120.0_f32.min((send.x - x) / 3.0).floor(), t);
        x = r.x + r.w + GAP;
        r
    });
    let field = Rect::new(x, inner_y, (send.x - GAP - x).max(20.0), t);
    let room = (bar.y - GAP - MARGIN).max(0.0);
    let h = (rows as f32 * line_h + PADDING * 2.0 + 2.0).ceil().min(room);
    let lines_w = (screen_w * 0.62).floor().min(bar.w);
    let lines = Rect::new(bar.x, bar.y - GAP - h, lines_w, h);
    ComposeLayout { bar, chip, whisper, field, send, lines }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_kills_exp_is_one_line_and_a_loss_says_lost() {
        let mut w = ChatWindow::new();
        let n = w.messages.len();
        w.add_exp(15, true, 0.03, [0.0, 1.0, 0.0, 1.0]);
        w.add_exp(4, false, 0.01, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(w.messages.len(), n + 1);
        assert_eq!(w.messages.last().unwrap().text, "+15 base · +4 job EXP");
        // the next kill's base starts a new line
        w.add_exp(20, true, 0.04, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(w.messages.len(), n + 2);
        // a job line alone (a quest's) is its own
        w.add_chat("hi".into());
        w.add_exp(7, false, 0.02, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(w.messages.last().unwrap().text, "+7 job EXP");
        w.add_exp(-9, false, -0.02, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(w.messages.last().unwrap().text, "Lost 9 job EXP (0.02%)");
    }

    /// cb: the compose bar sits on the keyboard, the lines above it, the chip, field and Send side by side in it
    #[test]
    fn the_compose_bar_sits_on_the_keyboard_and_the_lines_above_it_nothing_overlapping() {
        use super::{Rect, compose_layout};
        fn overlap(a: Rect, b: Rect) -> bool {
            a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
        }
        fn inside(a: Rect, b: Rect) -> bool {
            a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h
        }
        // a phone on its side (874 x 402 safe area), the keyboard's top at 222
        for whisper in [false, true] {
            let l = compose_layout(874.0, 222.0, 44.0, 18.0, 6, whisper, 72.0);
            let bottom = l.bar.y + l.bar.h;
            assert!(bottom <= 222.0 && bottom >= 214.0, "flush on the keyboard: {:?}", l.bar);
            assert!(l.bar.w > 800.0, "across the screen");
            assert!(l.lines.y + l.lines.h <= l.bar.y, "lines above the bar");
            assert!(l.lines.y >= 0.0);
            assert!(l.lines.h >= 6.0 * 18.0, "six lines fit: {:?}", l.lines);
            let mut parts = vec![l.chip, l.field, l.send];
            parts.extend(l.whisper);
            for (i, a) in parts.iter().enumerate() {
                assert!(inside(*a, l.bar), "{a:?} in the bar");
                for b in &parts[i + 1..] {
                    assert!(!overlap(*a, *b), "{a:?} and {b:?}");
                }
            }
            assert!(l.chip.x < l.field.x && l.field.x + l.field.w <= l.send.x, "chip, field, Send");
            assert!(l.field.w > 500.0, "the field fills the middle: {:?}", l.field);
        }
        // a keyboard so tall the room above is short: the lines give way, never under the bar or off the top
        let l = compose_layout(874.0, 120.0, 44.0, 18.0, 6, false, 72.0);
        assert!(l.lines.y >= 0.0 && l.lines.y + l.lines.h <= l.bar.y);
    }

    #[test]
    fn the_servers_login_dev_lines_are_hidden() {
        let mut w = ChatWindow::new();
        let before = w.messages.len();
        w.add_notice("Cannot determine SVN/Git version.".into());
        w.add_chat("Welcome to rAthena! Enjoy! Please report any bugs you find.".into());
        assert_eq!(w.messages.len(), before);
        w.add_notice("Warper: Payon unlocked.".into());
        assert_eq!(w.messages.len(), before + 1);
    }

    use super::*;
    use crate::InGameWindow;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::{TestFrame, test_frame};

    #[test]
    fn add_message_stores_and_trims() {
        let mut chat = ChatWindow::new();
        for i in 0..150 {
            chat.add_chat(format!("msg {i}"));
        }
        assert_eq!(chat.messages.len(), MAX_MESSAGES);
        assert_eq!(chat.messages[0].text, "msg 50");
        assert_eq!(chat.messages[99].text, "msg 149");
    }

    #[test]
    fn is_active_tracks_state() {
        let mut chat = ChatWindow::new();
        assert!(!chat.is_active());
        chat.active = true;
        assert!(chat.is_active());
    }

    #[test]
    fn f10_cycles_sizes_and_keeps_bottom_edge() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!(ws.size_index, DEFAULT_SIZE_INDEX);
        let bottom = ws.pos_y + ws.msg_area_h + INPUT_H;

        for expected_index in [6, 1, 2, 3, 4, 5, 6] {
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_f10 = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
            assert_eq!(ws.size_index, expected_index);
            assert_eq!(ws.pos_y + ws.msg_area_h + INPUT_H, bottom);
        }
    }

    #[test]
    fn shrinking_screen_refits_window_into_view() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert!(ws.pos_y > 300.0, "default layout sits near the bottom");

        let mut ctx = UiContext::new(480.0, 300.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!(ws.pos_x, 0.0);
        assert_eq!(ws.pos_y + ws.msg_area_h + INPUT_H, 300.0);
    }

    #[test]
    fn hidden_mode_produces_no_draw_calls() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        chat.set_initial_size_index(0);
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!(ws.size_index, 0);

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(ui.draw_calls.is_empty());
        assert!(chat.bounding_rect.is_none());
    }

    #[test]
    fn collapsed_mode_shows_input_only_when_active() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        for _ in 0..2 {
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_f10 = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        }

        let ws = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!(ws.size_index, 1);

        chat.active = true;
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(!ui.draw_calls.is_empty());
        assert!(chat.bounding_rect.is_some());
        let rect = chat.bounding_rect.unwrap();
        assert_eq!(rect.h, INPUT_H);
    }

    #[test]
    fn contains_point_checks_bounding_rect() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.active = true;
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let rect = chat.bounding_rect.unwrap();
        assert!(chat.contains_point(rect.x + 1.0, rect.y + 1.0));
        assert!(!chat.contains_point(0.0, 0.0));
    }

    #[test]
    fn height_drag_changes_msg_area_h() {
        let mut chat = ChatWindow::new();
        chat.active = true;
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let initial_h = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .msg_area_h;

        let handle_y = 600.0 - INPUT_H - PADDING;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 100.0;
        ctx.mouse_y = handle_y;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 100.0;
        ctx.mouse_y = handle_y - 50.0;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let new_h = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .msg_area_h;
        assert!(
            new_h > initial_h,
            "Height should increase when dragging up: {} > {}",
            new_h,
            initial_h
        );
    }

    #[test]
    fn width_drag_changes_chat_w() {
        let mut chat = ChatWindow::new();
        chat.active = true;
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let initial_w = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap().chat_w;

        let rect = chat.bounding_rect.unwrap();
        let edge_x = rect.x + rect.w;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = edge_x;
        ctx.mouse_y = rect.y + rect.h / 2.0;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = edge_x + 80.0;
        ctx.mouse_y = rect.y + rect.h / 2.0;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let new_w = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap().chat_w;
        assert!(
            new_w > initial_w,
            "Width should increase when dragging right: {} > {}",
            new_w,
            initial_w
        );
    }

    #[test]
    fn visible_line_count_never_overflows_area() {
        for &h in &SIZE_CYCLE[2..] {
            let n = visible_line_count(h);
            assert!(
                PADDING + n as f32 * LINE_H <= h,
                "{n} lines overflow area of height {h}",
            );
            assert!(
                PADDING + (n + 1) as f32 * LINE_H > h,
                "area of height {h} could fit more than {n} lines",
            );
        }
    }

    #[test]
    fn message_area_drag_moves_window() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let st = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        let (start_x, start_y) = (st.pos_x, st.pos_y);
        let grab_x = start_x + 40.0;
        let grab_y = start_y + 20.0;

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = grab_x;
        ctx.mouse_y = grab_y;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = grab_x + 60.0;
        ctx.mouse_y = grab_y - 30.0;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let st = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!(st.pos_x, start_x + 60.0);
        assert_eq!(st.pos_y, start_y - 30.0);
    }

    #[test]
    fn message_area_drag_ignored_under_a_window_in_front() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let other = WidgetId(800);

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        let z = ui.get_z_order();
        ui.compute_hovered_window(&z);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let chat_rect = chat.bounding_rect.unwrap();
        let other_rect = Rect::new(chat_rect.x + 200.0, chat_rect.y, 200.0, 100.0);
        ui.enter_window(other, other_rect);
        ui.bring_to_front(other);

        let st = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        let (start_x, start_y) = (st.pos_x, st.pos_y);
        let grab_x = chat_rect.x + 300.0;
        let grab_y = chat_rect.y + 20.0;

        for (x, y, clicked) in [
            (grab_x, grab_y, true),
            (grab_x + 60.0, grab_y - 30.0, false),
        ] {
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = clicked;
            ctx.mouse_down = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.enter_window(other, other_rect);
        }

        let st = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        assert_eq!((st.pos_x, st.pos_y), (start_x, start_y));
    }

    #[test]
    fn drag_respects_min_max_constraints() {
        let mut chat = ChatWindow::new();
        chat.active = true;
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let rect = chat.bounding_rect.unwrap();
        let edge_x = rect.x + rect.w;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = edge_x;
        ctx.mouse_y = rect.y + rect.h / 2.0;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = edge_x + 1000.0;
        ctx.mouse_y = rect.y + rect.h / 2.0;
        ctx.mouse_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let w = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap().chat_w;
        assert!(
            w <= MAX_CHAT_W,
            "Width should be clamped to max: {} <= {}",
            w,
            MAX_CHAT_W
        );
    }

    #[test]
    fn scroll_offset_clamps_to_valid_range() {
        let mut chat = ChatWindow::new();
        chat.active = true;
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        for i in 0..50 {
            chat.add_chat(format!("msg {i}"));
        }

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .scroll_offset = 500;

        let rect = chat.bounding_rect.unwrap();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = rect.x + 10.0;
        ctx.mouse_y = rect.y + 10.0;
        ctx.scroll_delta = 1.0;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let offset = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .scroll_offset;
        let max_lines = visible_line_count(SIZE_CYCLE[DEFAULT_SIZE_INDEX]);
        let max_scroll = 50_usize.saturating_sub(max_lines);
        assert!(
            offset <= max_scroll,
            "Scroll offset should be clamped: {} <= {}",
            offset,
            max_scroll
        );
    }

    #[test]
    fn mouse_wheel_scrolls_when_over_chat() {
        let mut chat = ChatWindow::new();
        chat.active = true;
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        for i in 0..50 {
            chat.add_chat(format!("msg {i}"));
        }

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .scroll_offset,
            0
        );

        let rect = chat.bounding_rect.unwrap();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = rect.x + 10.0;
        ctx.mouse_y = rect.y + 10.0;
        ctx.scroll_delta = 3.0;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let offset = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .scroll_offset;
        assert_eq!(offset, 3, "Scroll offset should increase by 3");
    }

    fn bubble_centers(state: &mut StateCache) -> (f32, f32, f32) {
        let st = state.get::<ChatWindowState>(CHAT_WINDOW_ID).unwrap();
        let input_y = st.pos_y + st.msg_area_h;
        let bubble_cy = input_y + (INPUT_H - BUBBLE_SIZE) / 2.0 + BUBBLE_SIZE / 2.0;
        let height_cx = st.pos_x + st.chat_w - PADDING - BUBBLE_SIZE / 2.0;
        let channel_cx = height_cx - BUBBLE_SIZE - BUBBLE_GAP;
        (channel_cx, height_cx, bubble_cy)
    }

    #[test]
    fn channel_bubble_sets_send_channel() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        chat.whisper_target.text = "Bob".to_string();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let (channel_cx, _, bubble_cy) = bubble_centers(&mut state);
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = channel_cx;
        ctx.mouse_y = bubble_cy;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .channel_menu_open
        );

        let party_idx = SEND_CHANNELS
            .iter()
            .position(|c| *c == SendChannel::Party)
            .unwrap();
        let item_y =
            bubble_cy - BUBBLE_SIZE / 2.0 - SEND_CHANNELS.len() as f32 * CHANNEL_MENU_ITEM_H
                + (party_idx as f32 + 0.5) * CHANNEL_MENU_ITEM_H;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = channel_cx - 20.0;
        ctx.mouse_y = item_y;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .send_channel,
            SendChannel::Party
        );
        assert!(
            chat.whisper_target.text.is_empty(),
            "changing channel clears whisper"
        );
    }

    #[test]
    fn height_bubble_cycles_size() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let before = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .size_index;

        let (_, height_cx, bubble_cy) = bubble_centers(&mut state);
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = height_cx;
        ctx.mouse_y = bubble_cy;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let after = state
            .get::<ChatWindowState>(CHAT_WINDOW_ID)
            .unwrap()
            .size_index;
        assert_ne!(after, before, "height bubble should cycle size_index");
    }

    #[test]
    fn blank_input_sends_nothing() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        for blank in ["", "   ", "\t "] {
            chat.active = true;
            chat.input.text = blank.to_string();
            chat.input.cursor_pos = chat.input.text.chars().count();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_enter = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            let events = chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            assert!(
                !events.iter().any(|e| matches!(
                    e,
                    GameEvent::RequestSendChat { .. } | GameEvent::RequestSendWhisper { .. }
                )),
                "blank {blank:?} must not send"
            );
        }
    }

    #[test]
    fn opening_chat_with_modifier_sets_channel() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        chat.whisper_target.text = "Bob".to_string();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        ctx.ctrl_pressed = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(chat.is_active());
        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .send_channel,
            SendChannel::Party
        );
        assert!(chat.whisper_target.text.is_empty());

        chat.active = false;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        ctx.alt_pressed = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .send_channel,
            SendChannel::Guild
        );
    }

    #[test]
    fn enter_routes_by_channel_and_override() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        chat.active = true;
        chat.whisper_target.text = "Bob".to_string();
        chat.input.text = "psst".to_string();
        state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .send_channel = SendChannel::Public;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestSendWhisper { name, message } if name == "Bob" && message == "psst"
        )));

        chat.active = true;
        chat.whisper_target.text = "Bob".to_string();
        chat.input.text = "%to party".to_string();
        state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .send_channel = SendChannel::Public;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestSendChat { message } if message == "%to party"
        )));
        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .send_channel,
            SendChannel::Party,
            "override switches the sticky channel"
        );
        assert!(
            chat.whisper_target.text.is_empty(),
            "override clears whisper"
        );

        chat.active = true;
        chat.whisper_target.text.clear();
        chat.input.text = "team up".to_string();
        state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .send_channel = SendChannel::Party;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestSendChat { message } if message == "%team up"
        )));

        chat.active = true;
        chat.input.text = "hi".to_string();
        state
            .get_or_default::<ChatWindowState>(CHAT_WINDOW_ID)
            .send_channel = SendChannel::Public;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        ctx.ctrl_pressed = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestSendChat { message } if message == "%hi"
        )));
        assert_eq!(
            state
                .get::<ChatWindowState>(CHAT_WINDOW_ID)
                .unwrap()
                .send_channel,
            SendChannel::Party,
            "ctrl+enter switches the sticky channel to party"
        );
    }

    #[test]
    fn effective_channel_overrides_sticky() {
        assert_eq!(
            effective_channel("hi", SendChannel::Public, false, false, false),
            SendChannel::Public
        );
        assert_eq!(
            effective_channel("hi", SendChannel::Guild, false, false, false),
            SendChannel::Guild
        );
        assert_eq!(
            effective_channel("%hi", SendChannel::Public, false, false, false),
            SendChannel::Party
        );
        assert_eq!(
            effective_channel("$hi", SendChannel::Public, false, false, false),
            SendChannel::Guild
        );
        assert_eq!(
            effective_channel("hi", SendChannel::Public, true, false, false),
            SendChannel::Party
        );
        assert_eq!(
            effective_channel("hi", SendChannel::Public, false, true, false),
            SendChannel::Guild
        );
        // filled whisper target overrides the sticky channel...
        assert_eq!(
            effective_channel("hi", SendChannel::Public, false, false, true),
            SendChannel::Whisper
        );
        // ...but explicit prefix/modifier still wins over whisper
        assert_eq!(
            effective_channel("%hi", SendChannel::Public, false, false, true),
            SendChannel::Party
        );
        assert_eq!(
            effective_channel("$hi", SendChannel::Public, false, false, true),
            SendChannel::Guild
        );
        assert_eq!(
            effective_channel("hi", SendChannel::Public, true, false, true),
            SendChannel::Party
        );
        assert_eq!(
            effective_channel("hi", SendChannel::Public, false, true, true),
            SendChannel::Guild
        );
        // a client command is never chat, whatever the target or sticky channel
        assert_eq!(
            effective_channel("/sit", SendChannel::Whisper, false, false, true),
            SendChannel::Public
        );
        assert_eq!(
            effective_channel("/sit", SendChannel::Party, false, false, false),
            SendChannel::Public
        );
        assert_eq!(
            effective_channel("/gc hello", SendChannel::Public, false, false, true),
            SendChannel::Guild
        );
    }

    #[test]
    fn exp_gains_stay_out_of_the_fading_lines() {
        assert!(is_exp_gain("+15 base · +4 job EXP"));
        assert!(is_exp_gain("+4 job EXP"));
        assert!(!is_exp_gain("Lost 9 job EXP (0.10%)"));
        assert!(!is_exp_gain("All monsters killed!"));
    }

    #[test]
    fn whisper_history_dedups_caps_and_orders_recent_first() {
        let mut chat = ChatWindow::new();
        chat.remember_whisper("".to_string());
        assert!(chat.whisper_history.is_empty());

        for name in ["Alice", "Bob", "Alice", "Carol"] {
            chat.remember_whisper(name.to_string());
        }
        assert_eq!(chat.whisper_history, vec!["Carol", "Alice", "Bob"]);

        for i in 0..MAX_WHISPER_HISTORY + 3 {
            chat.remember_whisper(format!("P{i}"));
        }
        assert_eq!(chat.whisper_history.len(), MAX_WHISPER_HISTORY);
        assert_eq!(
            chat.whisper_history[0],
            format!("P{}", MAX_WHISPER_HISTORY + 2)
        );
    }

    #[test]
    fn route_message_prefixes_party_and_guild_only() {
        assert_eq!(route_message("hi".to_string(), SendChannel::Public), "hi");
        assert_eq!(route_message("hi".to_string(), SendChannel::Party), "%hi");
        assert_eq!(route_message("hi".to_string(), SendChannel::Guild), "$hi");
        assert_eq!(
            route_message("/sit".to_string(), SendChannel::Party),
            "/sit"
        );
        assert_eq!(route_message("%x".to_string(), SendChannel::Guild), "%x");
    }

    #[test]
    fn chat_input_history_navigation() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(chat.active);

        let messages = ["hello", "world", "test"];
        for msg in &messages {
            chat.active = true;
            chat.input.text = msg.to_string();
            chat.input.cursor_pos = msg.len();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_enter = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        }
        assert_eq!(chat.sent_history, vec!["hello", "world", "test"]);

        chat.active = true;

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_up = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.input.text, "test");
        assert_eq!(chat.history_index, Some(0));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_up = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.input.text, "world");
        assert_eq!(chat.history_index, Some(1));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.input.text, "test");
        assert_eq!(chat.history_index, Some(0));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.input.text, "");
        assert!(chat.history_index.is_none());

        chat.active = true;
        chat.input.text = "test".to_string();
        chat.input.cursor_pos = 4;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.sent_history, vec!["hello", "world", "test"]);

        chat.sent_history.clear();
        for i in 0..MAX_HISTORY + 5 {
            chat.active = true;
            chat.input.text = format!("msg{i}");
            chat.input.cursor_pos = chat.input.text.len();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_enter = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        }
        assert_eq!(chat.sent_history.len(), MAX_HISTORY);
        assert_eq!(chat.sent_history[0], "msg5");

        chat.active = true;
        chat.input.text = "draft text".to_string();
        chat.input.cursor_pos = 10;
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_up = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.draft, "draft text");
        assert_ne!(chat.input.text, "draft text");

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(chat.input.text, "draft text");
    }

    #[test]
    fn tab_switches_between_inputs() {
        let mut chat = ChatWindow::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(chat.active);

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.set_focus(INPUT_ID);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(ui.focused(), Some(INPUT_ID));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_tab = true;
        let mut ui = TestFrame::new().focus(INPUT_ID).build(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(ui.focused(), Some(WHISPER_INPUT_ID));

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_tab = true;
        let mut ui = TestFrame::new()
            .focus(WHISPER_INPUT_ID)
            .build(&mut ctx, &mut state);
        chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(ui.focused(), Some(INPUT_ID));
    }

    #[test]
    fn enter_and_tab_leave_another_windows_text_input_alone() {
        const OTHER_INPUT_ID: WidgetId = WidgetId(9000);

        fn frame(
            chat: &mut ChatWindow,
            state: &mut StateCache,
            other: Option<&mut TextInput>,
            enter: bool,
            tab: bool,
        ) -> Option<WidgetId> {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.key_enter = enter;
            ctx.key_tab = tab;
            let mut ui = test_frame(&mut ctx, state);
            chat.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            if let Some(input) = other {
                ui.text_input(
                    OTHER_INPUT_ID,
                    Rect::new(300.0, 100.0, 120.0, 16.0),
                    input,
                    TextInputBg::Default,
                );
            }
            ui.focused()
        }

        let mut chat = ChatWindow::new();
        let mut other = TextInput::new(20, false);
        let mut state = StateCache::new();

        {
            let mut ctx = UiContext::new(800.0, 600.0);
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.set_focus(OTHER_INPUT_ID);
        }
        frame(&mut chat, &mut state, Some(&mut other), false, false);
        let focus = frame(&mut chat, &mut state, Some(&mut other), true, false);
        assert!(!chat.active);
        assert_eq!(focus, Some(OTHER_INPUT_ID));

        frame(&mut chat, &mut state, None, false, false);
        let focus = frame(&mut chat, &mut state, None, true, false);
        assert!(chat.active);
        assert_eq!(focus, Some(INPUT_ID));

        {
            let mut ctx = UiContext::new(800.0, 600.0);
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.set_focus(OTHER_INPUT_ID);
        }
        frame(&mut chat, &mut state, Some(&mut other), false, false);
        let focus = frame(&mut chat, &mut state, Some(&mut other), false, true);
        assert_eq!(focus, Some(OTHER_INPUT_ID));
        let focus = frame(&mut chat, &mut state, Some(&mut other), true, false);
        assert!(chat.active);
        assert_eq!(focus, Some(OTHER_INPUT_ID));
    }
}
