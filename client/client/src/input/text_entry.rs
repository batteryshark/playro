//! kb: the one place text fields get their keyboard. Whatever text input has the keyboard (ui-core's keyboard owner:
//! a search, the chat's line, an NPC's question, a name, a mail) gets one: iOS's own while the player uses touch, the
//! controller's glass keyboard (nostalre_ui_component::pad_keyboard) while a controller is in use. One state machine
//! (ios_keyboard.rs: up, put away, Return, a tap off the field) decides whether a keyboard is up; this file decides
//! which one shows it, and switches over when the player changes hands.
//!
//! The glass keyboard takes the controller while it is up (`text_entry_pad_frame`, before the rest of the frame
//! reads the buttons) and types into the field through the UI's own keys (letters, Backspace, the arrows, Enter), so
//! the field filters, sends or answers as it does from a real keyboard.
//!
//! A digits-only field (an amount, a price) in controller mode waits: the D-pad steps it as before (d41) and X brings
//! up the number pad (a chip by the field says so); A on the field does too, as a tap does.

use std::time::{Duration, Instant};

use nostalre_game::app_state::AppState;
use nostalre_ui_component::pad_keyboard::{Edit, Input, PadKeyboard};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::gamepad::Button;
use super::ios_keyboard::KeyboardChange;
use crate::App;

/// A held direction on the keyboard: first repeat after this, then every `REPEAT` (as the menus')
const DELAY: Duration = Duration::from_millis(380);
const REPEAT: Duration = Duration::from_millis(110);

#[derive(Default)]
pub(crate) struct TextEntry {
    /// iOS's keyboard is asked up
    pub(crate) system_up: bool,
    /// The glass keyboard is up
    pub(crate) glass_up: bool,
    /// Its keys, the cursor's place and Shift (kept between openings)
    pub(crate) pad: PadKeyboard,
    /// The direction held and when it repeats
    nav: Option<(Button, Instant)>,
    /// Buttons pressed while the glass keyboard was up: their releases are its too
    pressed_up: std::collections::HashSet<Button>,
    /// cb: iOS's keyboard bar (the preview and the ✓) left off: the touch chat's compose bar sits on the keys instead
    bar_off: bool,
}

fn input_of(button: Button) -> Option<Input> {
    Some(match button {
        Button::Up => Input::Up,
        Button::Down => Input::Down,
        Button::Left => Input::Left,
        Button::Right => Input::Right,
        Button::A => Input::A,
        Button::B => Input::B,
        Button::X => Input::X,
        Button::Y => Input::Y,
        Button::L1 => Input::LB,
        Button::R1 => Input::RB,
        Button::L2 => Input::LT,
        Button::R2 => Input::RT,
        Button::Start => Input::Start,
        _ => return None,
    })
}

impl App {
    fn pad_mode(&self) -> bool {
        self.ui_context.as_ref().is_some_and(|c| c.pad_labels)
    }

    /// After a frame was built (handheld): which text input has the keyboard, whether a keyboard is up for it, and
    /// which keyboard shows it. iOS's keyboard is a UIKeyInput in winit's view: its typing arrives as KeyboardInput,
    /// Return as "\n" (Enter); its bar shows the text being typed
    pub(crate) fn sync_keyboard(&mut self) {
        // the automatic login (config `solo`, the iOS host's player account) fills the login window itself: its
        // focused id field asks for no keyboard then (it flashed up and down at every launch)
        // rs: not the Connect screen's fields (Play online in the login state)
        let auto_login = self.config.solo.is_some()
            && self.remote.screen.is_none()
            && matches!(
                self.game.session.app_state,
                AppState::LoginServerSelect | AppState::Login | AppState::ServerSelect
            );
        let pad_mode = self.pad_mode();
        let field = nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache).filter(|_| !auto_login);
        let owner = nostalre_ui::frame::keyboard_owner_of(&self.ui_state_cache).map(|id| id.0);
        let numeric = nostalre_ui::frame::keyboard_field_numeric(&self.ui_state_cache);
        // a digits field newly focused in controller mode waits (the D-pad steps it; X brings the number pad)
        if pad_mode && numeric && field.is_some() && owner != self.ios_keyboard.owner() {
            self.ios_keyboard.hold(owner);
            tracing::info!("pad keyboard: a number field: the D-pad steps it, X brings the number pad");
        }
        // kg: a digits-only input gets iOS's number pad, set before its keyboard is asked up
        if let Some(numeric) = self.ios_keyboard.kind_for(field.as_ref(), numeric) {
            tracing::info!(
                "on-screen keyboard kind: {}",
                if numeric { "number pad (digits-only field)" } else { "letters" }
            );
            #[cfg(target_os = "ios")]
            if let Some(window) = &self.window {
                use winit::platform::ios::WindowExtIOS;
                window.set_keyboard_numeric(numeric);
            }
        }
        // cb (playtest: "get rid of the original text entry box entirely"): the touch chat's compose bar is its own
        // preview and Send: iOS's bar (the floating ✓) goes while the chat has the keyboard
        // (changed only while a field has the keyboard: one going down keeps its look on the way)
        let bar_off = self.windows.chat_window.composing();
        if field.is_some() && bar_off != self.text_entry.bar_off {
            self.text_entry.bar_off = bar_off;
            #[cfg(target_os = "ios")]
            if let Some(window) = &self.window {
                use winit::platform::ios::WindowExtIOS;
                window.set_keyboard_bar(!bar_off);
            }
        }
        if let Some(change) = self.ios_keyboard.frame_for(field.as_ref(), owner) {
            self.apply_keyboard_change(change);
        }
        #[cfg(target_os = "ios")]
        if let Some(text) = self.ios_keyboard.preview(field.as_ref())
            && let Some(window) = &self.window
        {
            use winit::platform::ios::WindowExtIOS;
            window.set_keyboard_preview(&text);
        }
        // and: a host's own preview of the text being typed (Android: a bar above its keyboard, which covers the field)
        #[cfg(not(target_os = "ios"))]
        if nostalre_resources::platform::has_keyboard_preview()
            && let Some(text) = self.ios_keyboard.preview(field.as_ref())
        {
            nostalre_resources::platform::keyboard_preview(&text);
        }
        self.present_keyboard();
    }

    /// The keyboard that is up shown by the input in use: iOS's for touch, the glass one for a controller (and
    /// switched over when the player changes hands while it is up)
    fn present_keyboard(&mut self) {
        let pad_mode = self.pad_mode();
        let shown = self.ios_keyboard.shown;
        let (system, glass) = (shown && !pad_mode, shown && pad_mode);
        if system != self.text_entry.system_up {
            self.text_entry.system_up = system;
            if let Some(window) = &self.window {
                window.set_ime_allowed(system);
            }
            nostalre_resources::platform::keyboard_changed(system);
            tracing::info!("on-screen keyboard {}", if system { "shown" } else { "hidden" });
        }
        if glass != self.text_entry.glass_up {
            self.text_entry.glass_up = glass;
            self.text_entry.nav = None;
            if glass {
                let numeric = nostalre_ui::frame::keyboard_field_numeric(&self.ui_state_cache);
                self.text_entry.pad.open(numeric);
                tracing::info!("pad keyboard up ({})", if numeric { "number pad" } else { "letters" });
            } else {
                tracing::info!("pad keyboard put away");
            }
        }
    }

    /// iOS: the window events that put the keyboard away (Done or iOS: Ime::Disabled; a tap off the text input)
    /// or end its typing (Return)
    pub(crate) fn ios_keyboard_event(&mut self, event: &WindowEvent) {
        use winit::event::{ElementState, Ime, MouseButton};
        use winit::keyboard::{Key, NamedKey};
        let change = match event {
            // (iOS's keyboard put away by the game itself, for the glass one too, comes back as this: nothing to do)
            WindowEvent::Ime(Ime::Disabled) if !self.text_entry.system_up => None,
            WindowEvent::Ime(Ime::Disabled) => self.ios_keyboard.dismissed(),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let at = self
                    .ui_context
                    .as_ref()
                    .map_or((0.0, 0.0), |ctx| (ctx.mouse_x, ctx.mouse_y));
                let field = nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache);
                self.ios_keyboard.pressed(at, field.as_ref())
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.ios_keyboard.released();
                None
            }
            WindowEvent::KeyboardInput { event: key, .. } if key.state == ElementState::Pressed => {
                let enter = match &key.logical_key {
                    Key::Named(NamedKey::Enter) => true,
                    Key::Character(c) => matches!(c.as_str(), "\n" | "\r"),
                    _ => false,
                };
                self.ios_keyboard.entered |= enter;
                None
            }
            _ => None,
        };
        if let Some(change) = change {
            self.apply_keyboard_change(change);
            self.present_keyboard();
        }
    }

    /// d20 / kb: the controller's A on a window's target is a tap there: on the field put away, its keyboard
    /// comes back (as a finger's tap brings it)
    pub(crate) fn pad_tap_keyboard(&mut self, at: (f32, f32)) {
        if !nostalre_resources::platform::handheld() {
            return;
        }
        let field = nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache);
        if let Some(change) = self.ios_keyboard.pressed(at, field.as_ref()) {
            self.apply_keyboard_change(change);
            self.present_keyboard();
        }
    }

    fn apply_keyboard_change(&mut self, change: KeyboardChange) {
        match change {
            // (shown by `present_keyboard`)
            KeyboardChange::Show | KeyboardChange::Hide => {}
            KeyboardChange::DropFocus => {
                nostalre_ui::frame::drop_focus(&mut self.ui_state_cache);
                // the chat gives its line the focus while open: closed, its draft kept
                self.windows.chat_window.active = false;
                tracing::info!("on-screen keyboard put away: the text field let go of the focus");
            }
        }
    }

    /// Before the rest of the frame reads the controller: the glass keyboard up takes every button (true: the
    /// frame's controller work is done). Down, a field that waits for it (a number) comes up with X
    pub(crate) fn text_entry_pad_frame(&mut self, event_loop: &ActiveEventLoop, window: WindowId, now: Instant) -> bool {
        if !nostalre_resources::platform::handheld() {
            return false;
        }
        if !self.text_entry.glass_up {
            self.text_entry.pressed_up.clear();
            if self.pad_mode()
                && self.ios_keyboard.waiting()
                && nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache).is_some()
                && self.gamepad.take_press(Button::X)
            {
                self.ios_keyboard.release_hold();
                tracing::info!("pad keyboard: X on a field that waits: its keyboard comes up");
            }
            return false;
        }
        let (fresh, released) = self.gamepad.take_presses();
        // releases of buttons pressed before the keyboard came up are the rest of the game's (a cursor's click)
        for button in released {
            if !self.text_entry.pressed_up.remove(&button) && self.console_scheme() {
                self.console_release(event_loop, window, button);
            }
        }
        let field = nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache);
        let mut empty = field.as_ref().is_none_or(|(_, text)| text.is_empty());
        let mut edits = Vec::new();
        for button in fresh {
            self.text_entry.pressed_up.insert(button);
            if matches!(button, Button::Up | Button::Down | Button::Left | Button::Right) {
                self.text_entry.nav = Some((button, now + DELAY));
            }
            if let Some(input) = input_of(button)
                && let Some(edit) = self.text_entry.pad.press(input, empty)
            {
                if matches!(edit, Edit::Type(_)) {
                    empty = false;
                }
                edits.push(edit);
            }
        }
        // a held D-pad or the left stick repeats
        let held = [Button::Up, Button::Down, Button::Left, Button::Right].into_iter().find(|&b| self.gamepad.held(b));
        let (sx, sy) = self.gamepad.left_stick();
        let stick = if sx.abs().max(sy.abs()) < 0.55 {
            None
        } else if sx.abs() > sy.abs() {
            Some(if sx > 0.0 { Button::Right } else { Button::Left })
        } else {
            Some(if sy > 0.0 { Button::Down } else { Button::Up })
        };
        match (held.or(stick), self.text_entry.nav) {
            (None, _) => self.text_entry.nav = None,
            (Some(d), Some((last, next))) if last == d => {
                if now >= next {
                    if let Some(input) = input_of(d) {
                        self.text_entry.pad.press(input, empty);
                    }
                    self.text_entry.nav = Some((d, now + REPEAT));
                }
            }
            (Some(d), _) => {
                // the stick's first push (a D-pad press moved already)
                if let Some(input) = input_of(d) {
                    self.text_entry.pad.press(input, empty);
                }
                self.text_entry.nav = Some((d, now + DELAY));
            }
        }
        for edit in edits {
            if crate::script::trace() {
                tracing::info!("trace: pad keyboard {edit:?}");
            }
            match edit {
                Edit::Type(ch) => self.with_ui_pub(|ui| ui.typed_chars.push(ch)),
                Edit::Backspace => self.with_ui_pub(|ui| ui.key_backspace = true),
                Edit::CaretLeft => self.with_ui_pub(|ui| ui.key_left = true),
                Edit::CaretRight => self.with_ui_pub(|ui| ui.key_right = true),
                Edit::Done => {
                    // Enter for the field (the chat sends, a prompt answers); a field still focused after lets go
                    self.with_ui_pub(|ui| ui.key_enter = true);
                    self.ios_keyboard.entered = true;
                    tracing::info!("pad keyboard: Done (Enter)");
                }
                Edit::Close => {
                    // as iOS's Done: the field lets go (the chat's line closes, its draft kept)
                    if let Some(change) = self.ios_keyboard.dismissed() {
                        self.apply_keyboard_change(change);
                    }
                    self.present_keyboard();
                    tracing::info!("pad keyboard: closed");
                }
            }
        }
        true
    }

    /// The glass keyboard over the frame just built, or the chip by a field that waits for it (handheld)
    pub(crate) fn text_entry_overlay(&mut self, elapsed: f32) -> Vec<nostalre_ui::draw::DrawCall> {
        let pad_mode = self.pad_mode();
        let waiting = !self.text_entry.glass_up && pad_mode && self.ios_keyboard.waiting();
        if !self.text_entry.glass_up && !waiting {
            return Vec::new();
        }
        let Some((rect, text)) = nostalre_ui::frame::keyboard_field_of(&self.ui_state_cache) else {
            return Vec::new();
        };
        let caret = nostalre_ui::frame::keyboard_field_caret(&self.ui_state_cache).unwrap_or(text.chars().count());
        let numeric = nostalre_ui::frame::keyboard_field_numeric(&self.ui_state_cache);
        let (Some(ctx), Some(renderer)) = (self.ui_context.as_mut(), self.renderer.as_ref()) else {
            return Vec::new();
        };
        let mut ui = nostalre_ui::frame::UiFrame::new_overlay(
            ctx,
            &renderer.font_atlas,
            &mut self.ui_state_cache,
            elapsed,
            &self.saved_window_positions,
        );
        if self.text_entry.glass_up {
            nostalre_ui_component::pad_keyboard::draw(&mut ui, &self.text_entry.pad, &text, caret, Some(rect));
        } else {
            nostalre_ui_component::pad_keyboard::wait_chip(&mut ui, rect, numeric);
        }
        let out = ui.finish();
        let mut calls = out.draw_calls;
        calls.extend(out.tooltip_draw_calls);
        calls
    }
}
