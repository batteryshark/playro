use crate::Window;
use crate::glass;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

const OVERLAY_ID: WidgetId = WidgetId(410);
/// sb: public so a modal window (the NPC shop) can count its questions as its own
pub const WINDOW_ID: WidgetId = WidgetId(411);
const OK_BTN_ID: WidgetId = WidgetId(400);
const CANCEL_BTN_ID: WidgetId = WidgetId(401);

const DIALOG_W: f32 = 220.0;
const DIALOG_H: f32 = 40.0;
const PADDING: f32 = 4.0;
const BTN_BOTTOM: f32 = 4.0;
const BTN_FIRST_RIGHT: f32 = 5.0;
const BTN_SPACING: f32 = 3.0;
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;

const WIN_TEXTURE: &str = nostalre_resources::ui::WIN_MSGBOX;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmResult {
    Ok,
    Cancel,
}

/// fx2 (rv2 F36): a question's words: the title is the action ("Sell from your hotbar?"), the body the consequence,
/// the buttons named by what they do ("Keep" / "Sell"), never "Confirm" over Cancel / OK
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub body: String,
    /// the button that does it (the primary, A)
    pub yes: String,
    /// the button that leaves things as they are (B)
    pub no: String,
}

impl Question {
    pub fn new(title: impl Into<String>, body: impl Into<String>, yes: impl Into<String>, no: impl Into<String>) -> Self {
        Self { title: title.into(), body: body.into(), yes: yes.into(), no: no.into() }
    }

    /// The question in one line of text (kRO's desktop box has no title)
    pub fn message(&self) -> String {
        if self.body.is_empty() { self.title.clone() } else { format!("{}\n{}", self.title, self.body) }
    }
}

/// fx2 (rv2 F36): verbs a question may start with that name its button ("Stash 5 items?" -> Cancel / Stash)
const VERBS: [&str; 27] = [
    "Stash", "Sell", "Buy", "Load", "Delete", "Mark", "Leave", "Join", "Take", "Set", "Feed", "Send", "Drop", "Use",
    "Learn", "Reset", "Return", "Quit", "Remove", "Accept", "Trade", "Equip", "Save", "Warp", "Open", "Store", "Give",
];

/// fx2 (rv2 F36): a plain message read as a question when its first sentence asks something and starts with a verb:
/// that sentence the title, the rest the body, the verb the button ("Delete Lif permanently?" -> Cancel / Delete).
/// None for any other message (it keeps "Confirm" over Cancel / OK)
pub fn auto_question(message: &str) -> Option<Question> {
    let end = message.find('?')?;
    let (head, rest) = message.split_at(end + 1);
    let head = head.trim();
    if head.contains('\n') || head.contains(". ") {
        return None;
    }
    let first = head.split_whitespace().next()?;
    let verb = VERBS.iter().find(|v| **v == first)?;
    let rest = rest.trim().trim_start_matches('\n').trim();
    Some(Question::new(head, rest, *verb, "Cancel"))
}

pub struct ConfirmDialogState {
    pub message: String,
    /// fx2 (rv2 F36): the question's own words (title, body, buttons); None: read from the message
    pub question: Option<Question>,
    pub show_cancel: bool,
    /// Informational box with no buttons (e.g. "Please wait..."), dismissed
    /// programmatically by clearing `state`.
    pub no_buttons: bool,
    onclose: Option<Box<dyn FnMut(ConfirmResult)>>,
    deliver_result: bool,
}

impl ConfirmDialogState {
    pub fn new(message: &str) -> Self {
        Self {
            message: message.to_string(),
            question: None,
            show_cancel: false,
            no_buttons: false,
            onclose: None,
            deliver_result: false,
        }
    }
}

pub struct ConfirmDialog {
    pub state: Option<ConfirmDialogState>,
    pub has_grf_textures: bool,
    result: Option<ConfirmResult>,
    btn_size: (f32, f32),
    win_size: (f32, f32),
    /// iOS: drawn as a small glass sheet over the dimmed screen, its buttons big pills
    pub glass: bool,
}

impl Default for ConfirmDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfirmDialog {
    pub fn new() -> Self {
        Self {
            state: None,
            has_grf_textures: false,
            result: None,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            win_size: (DIALOG_W, DIALOG_H),
            glass: nostalre_resources::platform::handheld(),
        }
    }

    pub fn show<F>(&mut self, message: &str, show_cancel: bool, onclose: F)
    where
        F: FnMut(ConfirmResult) + 'static,
    {
        let mut state = ConfirmDialogState::new(message);
        state.show_cancel = show_cancel;
        state.onclose = Some(Box::new(onclose));
        self.state = Some(state);
    }

    pub fn show_confirm(&mut self, message: &str) {
        let mut state = ConfirmDialogState::new(message);
        state.show_cancel = true;
        state.deliver_result = true;
        self.result = None;
        self.state = Some(state);
    }

    /// fx2 (rv2 F36): [`show_confirm`] with the question's own words: its title, body and two named buttons
    pub fn show_question(&mut self, question: Question) {
        self.show_confirm(&question.message());
        if let Some(state) = &mut self.state {
            state.question = Some(question);
        }
    }

    /// d28b: a controller's B on a question with Cancel
    pub fn cancel(&mut self) {
        if self.state.as_ref().is_some_and(|s| s.show_cancel) {
            self.state = None;
            self.result = Some(ConfirmResult::Cancel);
        }
    }

    pub fn take_result(&mut self) -> Option<ConfirmResult> {
        self.result.take()
    }

    /// Shows a buttonless informational box (e.g. "Please wait...") that stays
    /// until [`ConfirmDialog::dismiss`] or a new `show*` call replaces it.
    pub fn show_message(&mut self, message: &str) {
        let mut state = ConfirmDialogState::new(message);
        state.no_buttons = true;
        self.state = Some(state);
    }

    pub fn dismiss(&mut self) {
        self.state = None;
    }

    pub fn close(&mut self) {
        if let Some(ref mut state) = self.state {
            let result = if state.show_cancel {
                ConfirmResult::Cancel
            } else {
                ConfirmResult::Ok
            };
            if let Some(ref mut callback) = state.onclose.take() {
                callback(result);
            }
            self.state = None;
        }
    }

    /// Escape cancels a two-button box and dismisses a lone-OK box as OK. A
    /// buttonless box declines the key: only its owner can take it down.
    /// Returns whether the key was used.
    pub fn escape(&mut self) -> bool {
        let Some(state) = &self.state else {
            return false;
        };
        if state.no_buttons {
            return false;
        }
        let result = if state.show_cancel {
            ConfirmResult::Cancel
        } else {
            ConfirmResult::Ok
        };
        let deliver_result = state.deliver_result;
        let mut state = self.state.take().unwrap();
        if deliver_result {
            self.result = Some(result);
        }
        if let Some(mut callback) = state.onclose.take() {
            callback(result);
        }
        true
    }

    pub fn build(&mut self, ui: &mut UiFrame) {
        if self.state.is_none() {
            return;
        }

        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        ui.ensure_in_z_order_with(WINDOW_ID, WindowOrder::Foreground);
        ui.enter_window(WINDOW_ID, screen);
        ui.interact(OVERLAY_ID, screen);
        if self.glass {
            self.build_glass(ui);
            return;
        }
        let Some(state) = &mut self.state else {
            return;
        };

        let (dialog_w, base_h) = self.win_size;
        let text_w = dialog_w - PADDING * 2.0;
        let lines = draw::word_wrap(&state.message, text_w, |t| ui.atlas.measure_text(t), false);
        let extra_lines = lines.len().saturating_sub(1) as f32;
        let dialog_h = base_h + extra_lines * ui.atlas.line_height;
        let dx = ((ui.ctx.screen_width - dialog_w) / 2.0).floor();
        let dy = ((ui.ctx.screen_height - dialog_h) / 2.0).floor();

        if self.has_grf_textures {
            let (v, i) = draw::quad_vertices(dx, dy, dialog_w, dialog_h, [1.0, 1.0, 1.0, 1.0]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(WIN_TEXTURE.into()),
            });
        } else {
            let (v, i) = draw::quad_vertices(dx, dy, dialog_w, dialog_h, [0.2, 0.2, 0.28, 1.0]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
            let border_color = [0.5, 0.5, 0.6, 1.0];
            for (bx, by, bw, bh) in [
                (dx, dy, dialog_w, 1.0),
                (dx, dy + dialog_h - 1.0, dialog_w, 1.0),
                (dx, dy, 1.0, dialog_h),
                (dx + dialog_w - 1.0, dy, 1.0, dialog_h),
            ] {
                let (v, i) = draw::quad_vertices(bx, by, bw, bh, border_color);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }
        }

        let (btn_w, btn_h) = self.btn_size;
        let container = Rect::new(dx, dy, dialog_w, dialog_h);

        if state.no_buttons {
            let text_color = if self.has_grf_textures {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            draw_wrapped_lines(
                ui,
                &container,
                &lines,
                PADDING,
                dy + dialog_h - PADDING,
                text_color,
            );
            return;
        }

        let num_buttons = if state.show_cancel { 2 } else { 1 };
        let btns = container.buttons_bottom_right(
            num_buttons,
            btn_w,
            btn_h,
            BTN_BOTTOM,
            BTN_FIRST_RIGHT,
            BTN_SPACING,
        );

        let text_color = if self.has_grf_textures {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };
        draw_wrapped_lines(ui, &container, &lines, PADDING, btns[0].y, text_color);

        let mut callback = state.onclose.take();
        let deliver_result = state.deliver_result;
        let enter = ui.ctx.key_enter;

        let mut cancelled = false;
        if state.show_cancel {
            let cancel = ui.button(CANCEL_BTN_ID, btns[0], &CANCEL_BTN, "Cancel");
            cancelled = cancel.clicked();
        }
        let ok = ui.button(OK_BTN_ID, btns[num_buttons - 1], &OK_BTN, "OK");
        let confirmed = ok.clicked() || enter;

        if cancelled {
            if deliver_result {
                self.result = Some(ConfirmResult::Cancel);
            }
            if let Some(ref mut cb) = callback {
                cb(ConfirmResult::Cancel);
            }
            self.state = None;
            return;
        }
        if confirmed {
            if deliver_result {
                self.result = Some(ConfirmResult::Ok);
            }
            if let Some(ref mut cb) = callback {
                cb(ConfirmResult::Ok);
            }
            self.state = None;
            return;
        }

        state.onclose = callback;
    }
}

impl ConfirmDialog {
    /// iOS: the message on a small glass sheet in the screen's middle, the screen dimmed: "Notice" over a lone OK,
    /// "Confirm" over Cancel and OK, no header and no buttons for a wait ("Please wait...")
    fn build_glass(&mut self, ui: &mut UiFrame) {
        let Some(state) = &mut self.state else {
            return;
        };
        glass::veil(ui);
        let t = ui.touch_min().max(44.0).ceil();
        let pad = 22.0;
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let w = 620.0f32.min(sw - 2.0 * (t + 16.0)).max(260.0).floor();
        // fx2 (rv2 F36): a question's own title and buttons (or read from the message), not "Confirm" / OK
        let question = if state.show_cancel { state.question.clone().or_else(|| auto_question(&state.message)) } else { None };
        let text = question.as_ref().map_or(state.message.as_str(), |q| q.body.as_str()).to_string();
        let title = match &question {
            Some(q) => q.title.clone(),
            None if state.show_cancel => "Confirm".to_string(),
            None => "Notice".to_string(),
        };
        let (no_label, yes_label) = question.as_ref().map_or(("Cancel", "OK"), |q| (q.no.as_str(), q.yes.as_str()));
        let (no_label, yes_label) = (no_label.to_string(), yes_label.to_string());
        let w = if glass::measure_bold(ui, &title, glass::TITLE) + 2.0 * pad + 2.0 * t > w {
            (glass::measure_bold(ui, &title, glass::TITLE) + 2.0 * pad + 2.0 * t).min(sw - 32.0).floor()
        } else {
            w
        };
        let lines = if text.is_empty() { Vec::new() } else { glass::wrap(ui, &text, w - 2.0 * pad, glass::BODY) };
        let lh = glass::line(ui, glass::BODY);
        let max_lines = (((sh - 40.0 - glass::header_height(ui) - 3.0 * pad - t) / lh).floor() as usize).max(1);
        let shown = lines.len().min(max_lines);
        let text_h = shown as f32 * lh;
        let header = if state.no_buttons { 0.0 } else { glass::header_height(ui) + 1.5 };
        let buttons = if state.no_buttons { 0.0 } else { pad + t };
        let h = (header + pad + text_h + buttons + pad).ceil();
        let r = glass::centred(sw / 2.0, sh / 2.0, w, h);
        let top = if state.no_buttons {
            glass::panel(ui, r, 18.0, 1.0);
            r.y
        } else {
            glass::sheet(ui, r, &glass::fit(ui, &title, r.w - 2.0 * pad, glass::TITLE)).y
        };
        let mut y = top + pad;
        for line in lines.iter().take(shown) {
            glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline(ui, y, glass::BODY), line, glass::INK, glass::BODY);
            y += lh;
        }
        if state.no_buttons {
            return;
        }
        let by = r.y + r.h - pad - t;
        let bw = ((w - 2.0 * pad - 14.0) / 2.0).floor().min(220.0);
        let mut cancelled = false;
        let ok_rect = if state.show_cancel {
            let gap = 14.0;
            let x0 = (r.x + (r.w - 2.0 * bw - gap) / 2.0).floor();
            cancelled = glass::button(ui, CANCEL_BTN_ID, Rect::new(x0, by, bw, t), &no_label, glass::Kind::Secondary);
            Rect::new(x0 + bw + gap, by, bw, t)
        } else {
            glass::centred(r.x + r.w / 2.0, by + t / 2.0, bw, t)
        };
        let confirmed = glass::button(ui, OK_BTN_ID, ok_rect, &yes_label, glass::kind_for_verb(&yes_label)) || ui.ctx.key_enter;
        let deliver_result = state.deliver_result;
        let mut callback = state.onclose.take();
        let result = if cancelled {
            Some(ConfirmResult::Cancel)
        } else if confirmed {
            Some(ConfirmResult::Ok)
        } else {
            None
        };
        match result {
            Some(result) => {
                if deliver_result {
                    self.result = Some(result);
                }
                if let Some(cb) = &mut callback {
                    cb(result);
                }
                self.state = None;
            }
            None => state.onclose = callback,
        }
    }
}

fn draw_wrapped_lines(
    ui: &mut UiFrame,
    container: &Rect,
    lines: &[String],
    padding: f32,
    bottom_y: f32,
    color: [f32; 4],
) {
    let lh = ui.atlas.line_height;
    let top = container.y + padding;
    let block_h = lines.len() as f32 * lh;
    let mut y = top + ((bottom_y - top - block_h) / 2.0).max(0.0);
    for line in lines {
        ui.text(container.x + padding, y, line, color);
        y += lh;
    }
}

impl Window for ConfirmDialog {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(OK_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        if let Some((w, h)) = size_fn(WIN_TEXTURE) {
            self.win_size = (w as f32, h as f32);
        }
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        vec![
            WIN_TEXTURE,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
        ]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_question_that_starts_with_a_verb_names_its_button() {
        let q = auto_question("Delete Lif permanently?").unwrap();
        assert_eq!(q, Question::new("Delete Lif permanently?", "", "Delete", "Cancel"));
        let q = auto_question("Stash 3 items?\nRed Potion, Apple and 1 more").unwrap();
        assert_eq!((q.title.as_str(), q.body.as_str(), q.yes.as_str()), ("Stash 3 items?", "Red Potion, Apple and 1 more", "Stash"));
        let q = auto_question("Take manner points from Bob? This cannot be undone.").unwrap();
        assert_eq!((q.body.as_str(), q.yes.as_str()), ("This cannot be undone.", "Take"));
        // no verb, or the question is not the first sentence: "Confirm" over Cancel / OK stays
        assert_eq!(auto_question("Are you sure?"), None);
        assert_eq!(auto_question("No storage password is set. Set one now?"), None);
        assert_eq!(auto_question("Disconnected from server"), None);
    }

    #[test]
    fn show_question_keeps_its_words_and_delivers_like_a_confirm() {
        let mut d = ConfirmDialog::new();
        d.show_question(Question::new("Set a storage password?", "No storage password is set.", "Set password", "Not now"));
        let state = d.state.as_ref().unwrap();
        assert!(state.show_cancel);
        assert_eq!(state.message, "Set a storage password?\nNo storage password is set.");
        assert_eq!(state.question.as_ref().unwrap().yes, "Set password");
        d.cancel();
        assert_eq!(d.take_result(), Some(ConfirmResult::Cancel));
    }

    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn glass_enter_confirms_and_delivers() {
        let mut dialog = ConfirmDialog::new();
        dialog.glass = true;
        dialog.show_confirm("Delete it?");
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        dialog.build(&mut ui);
        assert!(dialog.state.is_none());
        assert_eq!(dialog.take_result(), Some(ConfirmResult::Ok));
    }

    #[test]
    fn glass_wait_message_stays_up() {
        let mut dialog = ConfirmDialog::new();
        dialog.glass = true;
        dialog.show_message("Please wait...");
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        dialog.build(&mut ui);
        assert!(dialog.state.is_some());
    }

    #[test]
    fn close_without_cancel_calls_ok() {
        let mut dialog = ConfirmDialog::new();
        let callback_result = Rc::new(RefCell::new(None));
        let result_clone = Rc::clone(&callback_result);
        dialog.show("Message", false, move |result| {
            *result_clone.borrow_mut() = Some(result);
        });

        dialog.close();
        assert_eq!(*callback_result.borrow(), Some(ConfirmResult::Ok));
        assert!(dialog.state.is_none());
    }

    #[test]
    fn close_with_cancel_calls_cancel() {
        let mut dialog = ConfirmDialog::new();
        let callback_result = Rc::new(RefCell::new(None));
        let result_clone = Rc::clone(&callback_result);
        dialog.show("Message", true, move |result| {
            *result_clone.borrow_mut() = Some(result);
        });

        dialog.close();
        assert_eq!(*callback_result.borrow(), Some(ConfirmResult::Cancel));
        assert!(dialog.state.is_none());
    }

    #[test]
    fn enter_key_confirms_ok_dialog() {
        let mut dialog = ConfirmDialog::new();
        let callback_result = Rc::new(RefCell::new(None));
        let result_clone = Rc::clone(&callback_result);
        dialog.show("Message", false, move |result| {
            *result_clone.borrow_mut() = Some(result);
        });

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            dialog.build(&mut ui);
        }
        assert_eq!(*callback_result.borrow(), Some(ConfirmResult::Ok));
        assert!(dialog.state.is_none());
    }

    fn font_atlas_draw_calls(ui: &UiFrame) -> usize {
        ui.draw_calls
            .iter()
            .filter(|c| matches!(c.texture, TextureRef::FontAtlas))
            .count()
    }

    #[test]
    fn long_message_wraps_into_multiple_lines() {
        let long = "This is a fairly long confirmation message that should not fit on a single line inside the dialog box and therefore must wrap.";
        let mut dialog = ConfirmDialog::new();
        dialog.show_message(long);

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        dialog.build(&mut ui);

        assert!(font_atlas_draw_calls(&ui) > 1);
    }

    #[test]
    fn build_with_no_state_returns_early() {
        let mut dialog = ConfirmDialog::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);

        dialog.build(&mut ui);
    }
}
