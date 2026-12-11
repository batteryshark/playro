use std::cell::Cell;
use std::rc::Rc;

use super::confirm_dialog::{ConfirmDialog, ConfirmResult};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

const BG_ID: WidgetId = WidgetId(510);
/// d46: the menu's own window (magnified on the phone)
pub const WINDOW_ID: WidgetId = WidgetId(511);
const RESUME_ID: WidgetId = WidgetId(500);
const OPTION_ID: WidgetId = WidgetId(501);
const CHARSELECT_ID: WidgetId = WidgetId(502);
const QUIT_ID: WidgetId = WidgetId(503);
const RESTART_ID: WidgetId = WidgetId(504);
const RESURRECT_ID: WidgetId = WidgetId(505);
const GRAPHICS_ID: WidgetId = WidgetId(506);
const SHORTCUT_ID: WidgetId = WidgetId(507);
const HOTKEY_ID: WidgetId = WidgetId(508);
/// s111: the handheld's death dialog (glass): its buttons, the question's answers, the collapsed bar's
const DEAD_RETURN_ID: WidgetId = WidgetId(512);
const DEAD_TOKEN_ID: WidgetId = WidgetId(513);
const DEAD_WAIT_ID: WidgetId = WidgetId(514);
const DEAD_CHARSELECT_ID: WidgetId = WidgetId(515);
const DEAD_QUIT_ID: WidgetId = WidgetId(516);
const DEAD_YES_ID: WidgetId = WidgetId(517);
const DEAD_NO_ID: WidgetId = WidgetId(518);
const DEAD_OPTIONS_ID: WidgetId = WidgetId(519);

/// dd: after a death the dialog takes no press or tap for this long (its buttons dimmed, filling in as they arm)
pub const DEAD_LOCKOUT_MS: u64 = 2000;
/// dd: the controller's confirm held this long presses the dialog's button (no single A press does anything)
pub const DEAD_HOLD_MS: u64 = 1000;
/// dd: by touch a tap counts only after this long with no tap on the dialog (taps mashed in a fight never answer it)
pub const DEAD_TAP_QUIET_MS: u64 = 600;
/// dd: or a finger held this long on a button (pressed after the lockout)
pub const DEAD_TOUCH_HOLD_MS: u64 = 400;

/// dd: the controller's keys for the death dialog (the confirm is A after mJ's map and Swap A/B)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathPad {
    ConfirmDown,
    ConfirmUp,
    Up,
    Down,
    Left,
    Right,
}

const MENU_W: f32 = 140.0;
const FALLBACK_BTN_W: f32 = 120.0;
const FALLBACK_BTN_H: f32 = 24.0;
const BTN_SPACING: f32 = 4.0;
const PADDING_TOP: f32 = 12.0;
const PADDING_BOTTOM: f32 = 12.0;
const MENU_H: f32 = PADDING_TOP + 4.0 * FALLBACK_BTN_H + 3.0 * BTN_SPACING + PADDING_BOTTOM;

const WIN_TEXTURE: &str = nostalre_resources::ui::basic::TITLEBAR_FIX;

const RESUME_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_02A,
    hover: nostalre_resources::ui::ESC_02B,
    pressed: nostalre_resources::ui::ESC_02C,
};
const CHARSELECT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_01A,
    hover: nostalre_resources::ui::ESC_01B,
    pressed: nostalre_resources::ui::ESC_01C,
};
const QUIT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_03A,
    hover: nostalre_resources::ui::ESC_03B,
    pressed: nostalre_resources::ui::ESC_03C,
};
const RESTART_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_04A,
    hover: nostalre_resources::ui::ESC_04B,
    pressed: nostalre_resources::ui::ESC_04C,
};
const RESURRECT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_05A,
    hover: nostalre_resources::ui::ESC_05B,
    pressed: nostalre_resources::ui::ESC_05C,
};
const GRAPHICS_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_06A,
    hover: nostalre_resources::ui::ESC_06B,
    pressed: nostalre_resources::ui::ESC_06C,
};
const SOUND_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_07A,
    hover: nostalre_resources::ui::ESC_07B,
    pressed: nostalre_resources::ui::ESC_07C,
};
const SHORTCUT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::ESC_08A,
    hover: nostalre_resources::ui::ESC_08B,
    pressed: nostalre_resources::ui::ESC_08C,
};
const DUMMY_BTN: ButtonTextures = ButtonTextures {
    normal: "",
    hover: "",
    pressed: "",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingConfirm {
    None,
    CharacterSelect,
    QuitGame,
}

pub struct SystemMenu {
    pub open: bool,
    pub dead: bool,
    pub can_resurrect: bool,
    /// s111: the death dialog: who struck the last blow (when known), a Yggdrasil Leaf in the bag (it cannot be
    /// used on yourself: the dialog says so), and whether this platform can close the game (the host's exit hook)
    pub killer: Option<String>,
    pub has_leaf: bool,
    pub can_quit: bool,
    /// fx1 (rv1 I1): someone could raise the player (a party member on the map): only then "Wait for resurrection"
    pub ally_nearby: bool,
    /// fx1 (rv1 I2): what the death cost ("Lost 12 base EXP · 9 job EXP"), said under the killer
    pub exp_lost: Option<String>,
    /// s111: "Wait for resurrection": the dialog folded into a bar at the top
    waiting: bool,
    /// dd: when the dialog was first drawn (ui now_ms): it arms DEAD_LOCKOUT_MS after
    dead_at: Option<u64>,
    /// dd: a tap counts once the dialog is armed and a frame passed with no finger down (a finger that went down
    /// during the lockout cannot answer it when lifted)
    touch_ready: bool,
    /// dd: the last tap on the dialog (any, the lockout's too), a finger down last frame, a finger held on a button
    last_tap: Option<u64>,
    was_down: bool,
    touch_press: Option<(WidgetId, u64)>,
    /// dd: this frame: no tap for DEAD_TAP_QUIET_MS before it
    tap_quiet: bool,
    /// dd: the controller's confirm went down (armed) at this time and is still held
    hold_from: Option<u64>,
    /// dd: the controller's pick among the dialog's buttons (none until the D-pad moves: nothing pre-selected)
    pad_pick: Option<usize>,
    /// dd: the question's answer the D-pad picked (true: Yes) and a confirm press waiting to answer it
    pad_yes: bool,
    pad_answer: bool,
    /// dd: the dialog's buttons across (two in a short screen), for the D-pad's Up / Down
    pad_cols: usize,
    /// dd: what the dialog did with the input (the lockout, the hold), for the client's log; the client drains it
    pub log: Vec<String>,
    pub has_grf_textures: bool,
    pending_confirm: PendingConfirm,
    confirm_dialog: ConfirmDialog,
    confirm_dialog_out_param: Rc<Cell<Option<ConfirmResult>>>,
    win_size: (f32, f32),
    btn_size: (f32, f32),
}

impl Default for SystemMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            dead: false,
            can_resurrect: false,
            killer: None,
            has_leaf: false,
            can_quit: false,
            ally_nearby: false,
            exp_lost: None,
            waiting: false,
            dead_at: None,
            touch_ready: false,
            hold_from: None,
            last_tap: None,
            was_down: false,
            touch_press: None,
            tap_quiet: true,
            pad_pick: None,
            pad_yes: false,
            pad_answer: false,
            pad_cols: 1,
            log: Vec::new(),
            has_grf_textures: false,
            pending_confirm: PendingConfirm::None,
            confirm_dialog: ConfirmDialog::new(),
            confirm_dialog_out_param: Rc::new(Cell::new(None)),
            win_size: (MENU_W, MENU_H),
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
        }
    }
}

impl Window for SystemMenu {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(RESUME_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        if let Some((w, h)) = size_fn(WIN_TEXTURE) {
            self.win_size = (w as f32, h as f32);
        }
        self.confirm_dialog.set_texture_sizes(size_fn);
        self.confirm_dialog.has_grf_textures = true;
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            WIN_TEXTURE,
            RESUME_BTN.normal,
            RESUME_BTN.hover,
            RESUME_BTN.pressed,
            CHARSELECT_BTN.normal,
            CHARSELECT_BTN.hover,
            CHARSELECT_BTN.pressed,
            QUIT_BTN.normal,
            QUIT_BTN.hover,
            QUIT_BTN.pressed,
            RESTART_BTN.normal,
            RESTART_BTN.hover,
            RESTART_BTN.pressed,
            RESURRECT_BTN.normal,
            RESURRECT_BTN.hover,
            RESURRECT_BTN.pressed,
            GRAPHICS_BTN.normal,
            GRAPHICS_BTN.hover,
            GRAPHICS_BTN.pressed,
            SOUND_BTN.normal,
            SOUND_BTN.hover,
            SOUND_BTN.pressed,
            SHORTCUT_BTN.normal,
            SHORTCUT_BTN.hover,
            SHORTCUT_BTN.pressed,
        ];
        paths.extend(ConfirmDialog::grf_texture_paths());
        paths
    }
}

impl InGameWindow for SystemMenu {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }

    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        // s111: dead, Escape (B) only takes back the death dialog's question
        self.open && (!self.dead || self.pending_confirm != PendingConfirm::None)
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.pending_confirm != PendingConfirm::None {
            self.pending_confirm = PendingConfirm::None;
        } else {
            self.open = false;
        }
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        let mut events = Vec::new();

        if !self.open {
            return events;
        }
        if self.dead && Self::glass_look() {
            self.build_dead_glass(ui, &mut events);
            return events;
        }

        if self.pending_confirm != PendingConfirm::None {
            let pending = self.pending_confirm;
            let out_param = Rc::clone(&self.confirm_dialog_out_param);
            self.confirm_dialog_out_param.set(None);
            self.confirm_dialog
                .show("Are you sure?", true, move |result| {
                    out_param.set(Some(result));
                });
            self.confirm_dialog.build(ui);
            if let Some(result) = self.confirm_dialog_out_param.get() {
                match result {
                    ConfirmResult::Ok => {
                        match pending {
                            PendingConfirm::CharacterSelect => {
                                events.push(GameEvent::BackToCharacterSelect)
                            }
                            PendingConfirm::QuitGame => events.push(GameEvent::QuitGame),
                            PendingConfirm::None => {}
                        }
                        self.pending_confirm = PendingConfirm::None;
                        self.open = false;
                    }
                    ConfirmResult::Cancel => {
                        self.pending_confirm = PendingConfirm::None;
                    }
                }
            }
            return events;
        }

        if self.has_grf_textures {
            self.build_grf(ui, &mut events);
        } else {
            self.build_fallback(ui, &mut events);
        }

        events
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuButton {
    Resume,
    Graphics,
    Sound,
    Shortcut,
    Hotkeys,
    CharSelect,
    Quit,
    Restart,
    Resurrect,
}

impl MenuButton {
    fn id(self) -> WidgetId {
        match self {
            MenuButton::Resume => RESUME_ID,
            MenuButton::Graphics => GRAPHICS_ID,
            MenuButton::Sound => OPTION_ID,
            MenuButton::Shortcut => SHORTCUT_ID,
            MenuButton::Hotkeys => HOTKEY_ID,
            MenuButton::CharSelect => CHARSELECT_ID,
            MenuButton::Quit => QUIT_ID,
            MenuButton::Restart => RESTART_ID,
            MenuButton::Resurrect => RESURRECT_ID,
        }
    }

    fn textures(self) -> &'static ButtonTextures {
        match self {
            MenuButton::Resume => &RESUME_BTN,
            MenuButton::Graphics => &GRAPHICS_BTN,
            MenuButton::Sound => &SOUND_BTN,
            MenuButton::Shortcut => &SHORTCUT_BTN,
            MenuButton::Hotkeys => &DUMMY_BTN,
            MenuButton::CharSelect => &CHARSELECT_BTN,
            MenuButton::Quit => &QUIT_BTN,
            MenuButton::Restart => &RESTART_BTN,
            MenuButton::Resurrect => &RESURRECT_BTN,
        }
    }

    fn label(self) -> &'static str {
        match self {
            MenuButton::Resume => "Resume",
            MenuButton::Graphics => "Graphics",
            MenuButton::Sound => "Sound",
            MenuButton::Shortcut => "Shortcut",
            MenuButton::Hotkeys => "Hotkeys",
            MenuButton::CharSelect => "Character select",
            MenuButton::Quit => "Quit game",
            MenuButton::Restart => "Restart",
            MenuButton::Resurrect => "Resurrect",
        }
    }
}

impl SystemMenu {
    pub fn open_dead(&mut self) {
        self.open_dead_by(None);
    }

    /// s111: dead, `killer` the last blow's (when known)
    pub fn open_dead_by(&mut self, killer: Option<String>) {
        self.open = true;
        self.dead = true;
        self.killer = killer;
        self.waiting = false;
        self.pending_confirm = PendingConfirm::None;
        self.reset_death_input();
    }

    fn reset_death_input(&mut self) {
        self.dead_at = None;
        self.touch_ready = false;
        self.hold_from = None;
        self.last_tap = None;
        self.was_down = false;
        self.touch_press = None;
        self.tap_quiet = true;
        self.pad_pick = None;
        self.pad_yes = false;
        self.pad_answer = false;
    }

    /// dd: the glass death dialog is up (the controller's keys are its own)
    pub fn death_dialog_up(&self) -> bool {
        self.open && self.dead && Self::glass_look()
    }

    /// dd: armed: the lockout after the death is over
    fn death_armed(&self, now_ms: u64) -> bool {
        self.dead_at.is_some_and(|at| now_ms >= at + DEAD_LOCKOUT_MS)
    }

    /// dd: a controller key on the death dialog. A single confirm press does nothing: the confirm held
    /// DEAD_HOLD_MS (pressed after the lockout) presses the picked button, or Return to save point when none is
    /// picked. The D-pad picks. A question (Character Select, Quit) is answered by a press, No picked first.
    pub fn death_pad(&mut self, key: DeathPad, now_ms: u64) {
        if !self.dead {
            return;
        }
        let asking = self.pending_confirm != PendingConfirm::None;
        match key {
            DeathPad::ConfirmDown if asking => self.pad_answer = true,
            DeathPad::ConfirmDown => {
                if !self.death_armed(now_ms) {
                    self.log.push("death dialog: confirm in the lockout: ignored".into());
                } else if self.hold_from.is_none() {
                    self.log.push("death dialog: confirm down: hold begins".into());
                    self.hold_from = Some(now_ms);
                }
            }
            DeathPad::ConfirmUp => {
                if let Some(from) = self.hold_from.take() {
                    self.log.push(format!("death dialog: confirm let go after {} ms: nothing", now_ms.saturating_sub(from)));
                }
            }
            DeathPad::Left | DeathPad::Right if asking => self.pad_yes = key == DeathPad::Right,
            DeathPad::Up | DeathPad::Down | DeathPad::Left | DeathPad::Right => {
                if asking {
                    return;
                }
                let n = self.death_buttons().len();
                // the dialog is two across in a short screen: Up / Down a row (two), Left / Right one
                let step: isize = match key {
                    DeathPad::Up => -(self.pad_cols as isize),
                    DeathPad::Down => self.pad_cols as isize,
                    DeathPad::Left => -1,
                    _ => 1,
                };
                self.pad_pick = Some(match self.pad_pick {
                    None => 0,
                    Some(i) => (i as isize + step).clamp(0, n as isize - 1) as usize,
                });
                // a hold under way is for the button it began on
                self.hold_from = None;
            }
        }
    }

    /// dd: the buttons of the dialog as now shown (the bar's two when folded)
    fn death_buttons(&self) -> Vec<(WidgetId, &'static str, crate::glass::Kind)> {
        use crate::glass::Kind;
        if self.waiting && self.pending_confirm == PendingConfirm::None {
            return vec![(DEAD_RETURN_ID, "Return to save point", Kind::Primary), (DEAD_OPTIONS_ID, "Options", Kind::Secondary)];
        }
        let mut buttons = vec![(DEAD_RETURN_ID, "Return to save point", Kind::Primary)];
        if self.can_resurrect {
            buttons.push((DEAD_TOKEN_ID, "Use Token of Siegfried", Kind::Primary));
        }
        // fx1 (rv1 I1): a solo game has nobody to wait for: only with a Token of Siegfried's or an ally's way back
        if self.can_resurrect || self.ally_nearby {
            buttons.push((DEAD_WAIT_ID, "Wait for resurrection", Kind::Secondary));
        }
        buttons.push((DEAD_CHARSELECT_ID, "Character select", Kind::Secondary));
        if self.can_quit {
            buttons.push((DEAD_QUIT_ID, "Quit game", Kind::Secondary));
        }
        buttons
    }

    /// dd: what a button of the dialog does
    fn death_action(&mut self, id: WidgetId, events: &mut Vec<GameEvent>) {
        self.hold_from = None;
        match id {
            DEAD_RETURN_ID => events.push(GameEvent::ReturnToSavePoint),
            DEAD_TOKEN_ID => events.push(GameEvent::RequestStandingResurrection),
            DEAD_WAIT_ID => {
                self.waiting = true;
                self.pad_pick = None;
            }
            DEAD_OPTIONS_ID => {
                self.waiting = false;
                self.pad_pick = None;
            }
            DEAD_CHARSELECT_ID => {
                self.pending_confirm = PendingConfirm::CharacterSelect;
                self.pad_yes = false;
            }
            DEAD_QUIT_ID => {
                self.pending_confirm = PendingConfirm::QuitGame;
                self.pad_yes = false;
            }
            _ => {}
        }
    }

    /// dd: one of the dialog's buttons: dimmed and filling in until armed; in controller mode the hold's target
    /// says "Hold Ⓐ · <label>" with a ring round the glyph filling as the confirm is held, the D-pad's pick ringed;
    /// true when tapped (armed, a fresh tap)
    #[allow(clippy::too_many_arguments)]
    fn death_button(&mut self, ui: &mut UiFrame, id: WidgetId, r: Rect, label: &str, kind: crate::glass::Kind, scale: f32, i: usize, enabled: bool) -> bool {
        use crate::glass;
        use crate::pad_glyph::{self, PadGlyph, PadStyle};
        let now = ui.ctx.now_ms;
        let arm = self.dead_at.map_or(0.0, |at| (now.saturating_sub(at) as f32 / DEAD_LOCKOUT_MS as f32).min(1.0));
        let armed = arm >= 1.0;
        let pad = ui.ctx.pad_labels;
        let target = pad && self.pad_pick.unwrap_or(0) == i;
        let shown = if target { "" } else { label };
        let tapped = glass::button_scaled(ui, id, r, shown, kind, enabled && armed, scale);
        let radius = (r.h / 2.0).floor();
        // dd: a finger held on it (pressed after the lockout): it fills, and presses at DEAD_TOUCH_HOLD_MS
        let on = ui.touch_hit(r).contains(ui.ctx.mouse_x, ui.ctx.mouse_y);
        let down = ui.ctx.mouse_down;
        if enabled && armed && self.touch_ready && on && down && !self.was_down && self.touch_press.is_none() {
            self.touch_press = Some((id, now));
        }
        let mut held_through = false;
        if let Some((pid, from)) = self.touch_press {
            if pid == id {
                if !down || !on || !enabled {
                    self.touch_press = None;
                } else {
                    let p = (now.saturating_sub(from) as f32 / DEAD_TOUCH_HOLD_MS as f32).min(1.0);
                    let w = (r.w * p).max(r.h.min(r.w * p * 4.0));
                    glass::push(ui, glass::rounded(Rect::new(r.x, r.y, w.min(r.w), r.h), radius, [1.0, 0.86, 0.45, 0.30]));
                    if p >= 1.0 {
                        self.touch_press = None;
                        self.log.push(format!("death dialog: finger held {DEAD_TOUCH_HOLD_MS} ms on button {}", id.0));
                        held_through = true;
                    }
                }
            }
        }
        if !armed {
            // the fill sweeping in, left to right, as the lockout runs out
            let w = (r.w * arm).max(r.h.min(r.w * arm * 4.0));
            if w > 1.0 {
                glass::push(ui, glass::rounded(Rect::new(r.x, r.y, w.min(r.w), r.h), radius, [1.0, 1.0, 1.0, 0.16]));
            }
        }
        if target {
            let a = if enabled && armed { 1.0 } else { 0.45 };
            let ink = match kind {
                glass::Kind::Primary | glass::Kind::Danger => glass::WHITE,
                glass::Kind::Secondary => glass::INK,
            };
            let ink = [ink[0], ink[1], ink[2], ink[3] * a];
            let size = (r.h * 0.5).clamp(18.0, 30.0).round();
            let ring = (size * 0.5 + 3.0).round();
            let gap = (size * 0.3).round();
            // ca: "Hold Ⓐ · Return to save point" ran past both ends of a two-across button in landscape (iPhone,
            // the Deck): the label's short form when the full one does not fit at the smallest scale, and "Hold"
            // left to the ring when even that does not
            let room = r.w - 24.0 - 2.0 * ring - 2.0 * gap;
            let (hold, rest, scale) = death_hold_label(ui, label, room, scale);
            let hw = if hold.is_empty() { 0.0 } else { glass::measure_bold(ui, hold, scale) + gap };
            let rw = glass::measure_bold(ui, &rest, scale);
            let total = hw + 2.0 * ring + gap + rw;
            let x = (r.x + (r.w - total) / 2.0).round();
            let base = glass::baseline_in(ui, r, scale);
            if !hold.is_empty() {
                glass::text_bold(ui, x, base, hold, ink, scale);
            }
            let (cx, cy) = (x + hw + ring, r.y + r.h / 2.0);
            // the ring: its track, then the hold's progress clockwise from the top
            let progress = self.hold_from.map_or(0.0, |from| (now.saturating_sub(from) as f32 / DEAD_HOLD_MS as f32).min(1.0));
            let track = match kind {
                glass::Kind::Primary | glass::Kind::Danger => [1.0, 1.0, 1.0, 0.3 * a],
                glass::Kind::Secondary => [0.1, 0.12, 0.2, 0.2 * a],
            };
            arc(ui, cx, cy, ring, 2.5, 1.0, track);
            if progress > 0.0 {
                // the button fills as it is held, and the ring closes
                let w = (r.w * progress).max(r.h.min(r.w * progress * 4.0));
                glass::push(ui, glass::rounded(Rect::new(r.x, r.y, w.min(r.w), r.h), radius, [1.0, 0.86, 0.45, 0.30]));
                arc(ui, cx, cy, ring, 3.5, progress, glass::GOLD_LIGHT);
            }
            pad_glyph::draw(ui, PadStyle::Xbox, PadGlyph::A, cx, cy, size, a);
            glass::text_bold(ui, x + hw + 2.0 * ring + gap, base, &rest, ink, scale);
            if self.pad_pick.is_some() {
                glass::focus_outline(ui, r);
            }
        }
        let tap = enabled && armed && self.touch_ready && tapped;
        if tap && !self.tap_quiet {
            self.log.push(format!("death dialog: tap on button {} right after another: ignored (mashing)", id.0));
        }
        held_through || (tap && self.tap_quiet)
    }

    pub fn close_dead(&mut self) {
        self.dead = false;
        self.open = false;
        self.waiting = false;
        self.killer = None;
        self.pending_confirm = PendingConfirm::None;
        self.reset_death_input();
    }

    /// s111: the death dialog in the glass look (handheld): its own sheet at the HUD's scale, not kRO's buttons
    pub fn glass_look() -> bool {
        nostalre_resources::platform::handheld()
    }

    /// s111: the death dialog (handheld): "You were defeated", by whom, and the ways on as large glass buttons:
    /// Return to save point, Use Token of Siegfried (one in the bag, where the map allows it), Wait for
    /// resurrection (the dialog folds into a bar at the top: the world in sight, the bar's Options brings it back),
    /// Character Select and Quit game (where the platform can close the game), each of those two asked first.
    /// The controller's D-pad focus walks the buttons, A presses, B takes back a question.
    fn build_dead_glass(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let touch = ui.touch_min().max(44.0).ceil();
        let pad = 18.0;
        let gap = 10.0;
        // dd: the lockout runs from the first frame the dialog is drawn; a tap counts from a frame after it with no
        // finger down; the controller's hold fires its button once held DEAD_HOLD_MS
        let now = ui.ctx.now_ms;
        self.dead_at.get_or_insert(now);
        let armed = self.death_armed(now);
        let asking = self.pending_confirm != PendingConfirm::None;
        let buttons = self.death_buttons();
        if let Some(i) = self.pad_pick {
            if i >= buttons.len() {
                self.pad_pick = Some(buttons.len() - 1);
            }
        }
        let next_ready = armed && !ui.ctx.mouse_down && !ui.ctx.mouse_clicked;
        self.tap_quiet = self.last_tap.is_none_or(|t| now.saturating_sub(t) >= DEAD_TAP_QUIET_MS);
        if ui.ctx.mouse_clicked && !(armed && self.touch_ready) {
            self.log.push(format!("death dialog: tap at {:.0},{:.0} {} ms after it opened: ignored (lockout)", ui.ctx.mouse_x, ui.ctx.mouse_y, now.saturating_sub(self.dead_at.unwrap_or(now))));
        }
        self.build_dead_glass_frame(ui, events, &buttons, touch, pad, gap, sw, sh);
        let fired = !asking && armed && self.hold_from.is_some_and(|from| now.saturating_sub(from) >= DEAD_HOLD_MS);
        if fired && events.is_empty() {
            let (id, ..) = buttons[self.pad_pick.unwrap_or(0)];
            self.log.push(format!("death dialog: confirm held {} ms: button {}", DEAD_HOLD_MS, id.0));
            self.death_action(id, events);
        }
        if ui.ctx.mouse_clicked {
            self.last_tap = Some(now);
        }
        self.was_down = ui.ctx.mouse_down;
        if next_ready && !self.touch_ready {
            self.log.push(format!("death dialog: armed ({} ms after it opened)", now.saturating_sub(self.dead_at.unwrap_or(now))));
            self.touch_ready = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_dead_glass_frame(
        &mut self,
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
        buttons: &[(WidgetId, &'static str, crate::glass::Kind)],
        touch: f32,
        pad: f32,
        gap: f32,
        sw: f32,
        sh: f32,
    ) {
        use crate::glass;
        if self.waiting && self.pending_confirm == PendingConfirm::None {
            // the bar: what happened, Return to save point and Options, the world under it in sight
            self.pad_cols = 2;
            let msg = match &self.killer {
                Some(k) => format!("Defeated by {k}"),
                None => "You were defeated".to_string(),
            };
            // dd: in controller mode room for "Hold Ⓐ · " and its ring on either
            let extra = if ui.ctx.pad_labels { glass::measure_bold(ui, "Hold · ", glass::BODY) + touch * 0.8 } else { 0.0 };
            let bw_ret = (glass::measure_bold(ui, "Return to save point", glass::BODY) + 40.0 + extra).ceil();
            let bw_opt = (glass::measure_bold(ui, "Options", glass::BODY) + 40.0 + extra).ceil();
            let mw = glass::measure_bold(ui, &msg, glass::BODY).min(sw * 0.35);
            let w = (mw + bw_ret + bw_opt + 2.0 * gap + 2.0 * pad).min(sw - 32.0).floor();
            let h = touch + 16.0;
            let r = Rect::new(((sw - w) / 2.0).floor(), (touch * 0.4).floor(), w, h);
            self.claim_pointer_at(ui, r);
            glass::push(ui, glass::rounded(Rect::new(r.x, r.y + 3.0, r.w, r.h), h / 2.0, glass::SHADOW));
            glass::push(ui, glass::rounded(r, h / 2.0, glass::GOLD_LIGHT));
            glass::push(ui, glass::rounded_grad(glass::inset(r, 1.5), h / 2.0 - 1.5, glass::NAVY_TOP, glass::NAVY_BOTTOM));
            let room = (r.w - 2.0 * pad - bw_ret - bw_opt - 2.0 * gap).max(0.0);
            let msg = glass::fit_bold(ui, &msg, room.min(mw), glass::BODY);
            glass::text_bold(ui, r.x + pad, glass::baseline_in(ui, r, glass::BODY), &msg, glass::WHITE, glass::BODY);
            let by = r.y + 8.0;
            let opt = Rect::new(r.x + r.w - pad / 2.0 - bw_opt, by, bw_opt, touch);
            let ret = Rect::new(opt.x - gap - bw_ret, by, bw_ret, touch);
            for (i, (id, label, kind)) in buttons.iter().enumerate() {
                let b = if *id == DEAD_RETURN_ID { ret } else { opt };
                if self.death_button(ui, *id, b, label, *kind, glass::BODY, i, true) {
                    self.death_action(*id, events);
                }
            }
            return;
        }

        // the dialog: the killer's name (none when unknown), a note only when an item in the bag changes what to do
        let cause = self.killer.as_ref().map(|k| format!("by {}", k.trim_end_matches('.')));
        let note = if self.has_leaf && !self.can_resurrect { Some("A Yggdrasil Leaf needs someone else to use it") } else { None };
        // fx1 (rv1 I2): what it cost, under who did it
        let lost = self.exp_lost.clone();
        let note: Option<String> = match (lost, note) {
            (Some(l), Some(n)) => Some(format!("{l}. {n}")),
            (Some(l), None) => Some(l),
            (None, n) => n.map(str::to_string),
        };
        let note = note.as_deref();
        let w = (sw - 2.0 * touch).min(560.0).floor();
        let inner = w - 2.0 * pad;
        let note_rows = note.map(|n| glass::wrap(ui, n, inner, 1.0)).unwrap_or_default();
        let text_h = cause.as_ref().map_or(0.0, |_| glass::line(ui, glass::TITLE)) + note_rows.len() as f32 * glass::line(ui, 1.0);
        // ux: always two across (Return and the Token first; the rest a row each pair)
        let two = buttons.len() > 1;
        self.pad_cols = if two { 2 } else { 1 };
        // fx1 (rv1 I4): the ways out of the game (Character select, Quit) in a smaller row under a rule, not at the
        // weight of the one thing a player wants
        let lesser = |id: WidgetId| id == DEAD_CHARSELECT_ID || id == DEAD_QUIT_ID;
        let main_n = buttons.iter().filter(|b| !lesser(b.0)).count();
        let less_n = buttons.len() - main_n;
        let small = (touch * 0.8).max(40.0).floor();
        let main_rows = if main_n > 1 { main_n.div_ceil(2) } else { main_n } as f32;
        let rule_gap = if less_n > 0 { 2.0 * gap + 1.0 } else { 0.0 };
        let buttons_h = main_rows * touch + (main_rows - 1.0).max(0.0) * gap + rule_gap + if less_n > 0 { small } else { 0.0 };
        let header = glass::header_height(ui);
        let text_gap = if text_h > 0.0 { pad } else { 0.0 };
        let h = (header + pad + text_h + text_gap + buttons_h + pad).min(sh - 16.0).floor();
        let r = glass::centred(sw / 2.0, sh / 2.0, w, h);
        // the world dimmed and reddened under it. fx1 (rv1 I3): darker, over half a second (the HUD's controls are
        // faint and take no taps meanwhile)
        // fy3 (rv4 C3): to the screen's edges
        let screen = ui.ctx.full_rect();
        let k = (ui.ctx.now_ms.saturating_sub(self.dead_at.unwrap_or(ui.ctx.now_ms)) as f32 / 500.0).clamp(0.0, 1.0);
        glass::fill(ui, screen, glass::rgba(22, 6, 10, 0.58 * k));
        self.claim_pointer_at(ui, r);
        let body = glass::sheet(ui, r, "Defeated");
        let mut y = body.y + pad;
        if let Some(cause) = &cause {
            let cause = glass::fit(ui, cause, inner, glass::TITLE);
            glass::text_centered(ui, r.x + w / 2.0, glass::baseline(ui, y, glass::TITLE), &cause, glass::WARN, glass::TITLE);
            y += glass::line(ui, glass::TITLE);
        }
        for row in &note_rows {
            glass::text_centered(ui, r.x + w / 2.0, glass::baseline(ui, y, 1.0), row, glass::INK_SOFT, 1.0);
            y += glass::line(ui, 1.0);
        }
        let by0 = r.y + r.h - pad - buttons_h;
        let bw = if two { ((inner - gap) / 2.0).floor() } else { inner };
        let asking = self.pending_confirm != PendingConfirm::None;
        let mut pressed = None;
        // ta: one size for every button, the largest at which the longest label fits (upright two across cut
        // "Return to save po..." and "Wait for resurrect...")
        let base = if touch >= 44.0 { glass::TITLE } else { 1.0 };
        let main_bw = if main_n > 1 { bw } else { inner };
        let scale = buttons
            .iter()
            .filter(|b| !lesser(b.0))
            .map(|(_, label, _)| glass::fit_scale(ui, label, main_bw - 16.0, base))
            .fold(base, f32::min);
        let less_bw = ((inner - gap) / 2.0).floor().min(220.0);
        let less_x0 = r.x + r.w / 2.0 - (less_n as f32 * less_bw + (less_n as f32 - 1.0).max(0.0) * gap) / 2.0;
        let less_y = by0 + main_rows * touch + (main_rows - 1.0).max(0.0) * gap + rule_gap;
        if less_n > 0 {
            glass::fill(ui, Rect::new(r.x + pad, less_y - gap - 1.0, inner, 1.0), glass::rgba(196, 152, 72, 0.45));
        }
        let (mut mi, mut li) = (0usize, 0usize);
        for (i, (id, label, kind)) in buttons.iter().enumerate() {
            let (b, sc) = if lesser(*id) {
                let b = Rect::new(less_x0 + li as f32 * (less_bw + gap), less_y, less_bw, small);
                li += 1;
                (b, glass::fit_scale(ui, label, less_bw - 16.0, glass::BODY).min(glass::BODY))
            } else {
                let (col, row) = if main_n > 1 { (mi % 2, mi / 2) } else { (0, mi) };
                mi += 1;
                (Rect::new(r.x + pad + col as f32 * (bw + gap), by0 + row as f32 * (touch + gap), main_bw, touch), scale)
            };
            if self.death_button(ui, *id, b, label, *kind, sc, i, !asking) {
                pressed = Some(*id);
            }
        }
        if let Some(id) = pressed {
            self.death_action(id, events);
        }

        // the question over it
        if asking {
            let (q, yes) = match self.pending_confirm {
                PendingConfirm::QuitGame => ("Quit the game?", "Quit"),
                _ => ("Back to character select?", "Leave"),
            };
            let qw = (w - 40.0).min(440.0);
            let qh = header + pad + glass::line(ui, glass::BODY) + pad + touch + pad;
            glass::push(ui, glass::rounded(r, 18.0, glass::rgba(10, 16, 34, 0.28)));
            let qr = glass::centred(r.x + w / 2.0, r.y + h / 2.0, qw, qh);
            let qb = glass::sheet(ui, qr, if yes == "Quit" { "Quit game" } else { "Character Select" });
            glass::text_centered(ui, qr.x + qw / 2.0, glass::baseline(ui, qb.y + pad, glass::BODY), q, glass::INK, glass::BODY);
            let bw = ((qw - 3.0 * pad) / 2.0).floor();
            let by = qr.y + qr.h - pad - touch;
            let no_r = Rect::new(qr.x + pad, by, bw, touch);
            let yes_r = Rect::new(qr.x + qw - pad - bw, by, bw, touch);
            let no = glass::button(ui, DEAD_NO_ID, no_r, "Cancel", glass::Kind::Secondary);
            let yes_tapped = glass::button(ui, DEAD_YES_ID, yes_r, yes, glass::Kind::Primary);
            // dd: the controller: Left / Right pick (No first), a confirm press answers
            if ui.ctx.pad_labels {
                glass::focus_outline(ui, if self.pad_yes { yes_r } else { no_r });
            }
            let pad_answer = std::mem::take(&mut self.pad_answer);
            let (no, yes_tapped) = (no || (pad_answer && !self.pad_yes), yes_tapped || (pad_answer && self.pad_yes));
            if no {
                self.pending_confirm = PendingConfirm::None;
            } else if yes_tapped {
                match self.pending_confirm {
                    PendingConfirm::CharacterSelect => events.push(GameEvent::BackToCharacterSelect),
                    PendingConfirm::QuitGame => events.push(GameEvent::QuitGame),
                    PendingConfirm::None => {}
                }
                self.pending_confirm = PendingConfirm::None;
            }
        } else {
            self.pad_answer = false;
        }
    }

    /// The death dialog's window over everything, taking the taps that land on the screen around it
    fn claim_pointer_at(&self, ui: &mut UiFrame, rect: Rect) {
        ui.ensure_in_z_order_with(WINDOW_ID, WindowOrder::Foreground);
        ui.enter_window(WINDOW_ID, rect);
        if !self.waiting || self.pending_confirm != PendingConfirm::None {
            let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
            ui.interact(BG_ID, screen);
        }
    }

    fn buttons(&self) -> Vec<MenuButton> {
        if self.dead {
            let mut buttons = vec![MenuButton::Restart];
            if self.can_resurrect {
                buttons.push(MenuButton::Resurrect);
            }
            buttons.push(MenuButton::CharSelect);
            buttons.push(MenuButton::Quit);
            buttons
        } else if self.has_grf_textures {
            vec![
                MenuButton::CharSelect,
                MenuButton::Graphics,
                MenuButton::Sound,
                MenuButton::Shortcut,
                MenuButton::Hotkeys,
                MenuButton::Quit,
                MenuButton::Resume,
            ]
        } else {
            vec![
                MenuButton::Resume,
                MenuButton::Graphics,
                MenuButton::Sound,
                MenuButton::Shortcut,
                MenuButton::Hotkeys,
                MenuButton::CharSelect,
                MenuButton::Quit,
            ]
        }
    }

    fn on_button_click(&mut self, button: MenuButton, events: &mut Vec<GameEvent>) {
        match button {
            MenuButton::Resume => self.open = false,
            MenuButton::Graphics => {
                events.push(GameEvent::ToggleGraphicOptions);
                self.open = false;
            }
            MenuButton::Sound => {
                events.push(GameEvent::ToggleSoundOptions);
                self.open = false;
            }
            MenuButton::Shortcut => {
                events.push(GameEvent::ToggleShortcutList);
                self.open = false;
            }
            MenuButton::Hotkeys => {
                events.push(GameEvent::ToggleHotkeyConfig);
                self.open = false;
            }
            MenuButton::CharSelect => self.pending_confirm = PendingConfirm::CharacterSelect,
            MenuButton::Quit => self.pending_confirm = PendingConfirm::QuitGame,
            MenuButton::Restart => events.push(GameEvent::ReturnToSavePoint),
            MenuButton::Resurrect => events.push(GameEvent::RequestStandingResurrection),
        }
    }

    fn claim_pointer(&self, ui: &mut UiFrame, rect: Rect) {
        ui.ensure_in_z_order_with(WINDOW_ID, WindowOrder::Foreground);
        ui.enter_window(WINDOW_ID, rect);
        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        ui.interact(BG_ID, screen);
    }

    fn build_grf(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let buttons = self.buttons();
        let n = buttons.len() as f32;
        let (btn_w, btn_h) = self.btn_size;
        let (titlebar_w, titlebar_h) = self.win_size;
        let grf_btn_spacing = 3.0;
        let body_padding_top = 6.0;
        let body_padding_bottom = 6.0;
        let menu_w = btn_w + 60.0;
        let body_h =
            body_padding_top + n * btn_h + (n - 1.0) * grf_btn_spacing + body_padding_bottom;
        let menu_h = titlebar_h + body_h;

        let mx = ((ui.ctx.screen_width - menu_w) / 2.0).floor();
        let my = ((ui.ctx.screen_height - menu_h) / 2.0).floor() + 80.0;

        self.claim_pointer(ui, Rect::new(mx, my, menu_w, menu_h));

        let titlebar_x = mx + (menu_w - titlebar_w) / 2.0;
        let (v, i) =
            draw::quad_vertices(titlebar_x, my, titlebar_w, titlebar_h, [1.0, 1.0, 1.0, 1.0]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::Named(WIN_TEXTURE.into()),
        });

        let body_y = my + titlebar_h;
        let (v, i) = draw::quad_vertices(mx, body_y, menu_w, body_h, [1.0, 1.0, 1.0, 1.0]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::White,
        });

        let btn_x = mx + (menu_w - btn_w) / 2.0;
        let btn_y = |idx: usize| body_y + body_padding_top + idx as f32 * (btn_h + grf_btn_spacing);

        for (idx, &button) in buttons.iter().enumerate() {
            let rect = Rect::new(btn_x, btn_y(idx), btn_w, btn_h);
            // s111: Quit is a text button: kRO's art for it (esc_03) reads "Exit to Windows"
            let clicked = if matches!(button, MenuButton::Hotkeys | MenuButton::Quit) {
                ui.text_button(button.id(), rect, button.label()).clicked()
            } else {
                ui.button(button.id(), rect, button.textures(), button.label())
                    .clicked()
            };
            if clicked {
                self.on_button_click(button, events);
            }
        }
    }

    fn build_fallback(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let buttons = self.buttons();
        let n = buttons.len() as f32;
        let menu_h = PADDING_TOP + n * FALLBACK_BTN_H + (n - 1.0) * BTN_SPACING + PADDING_BOTTOM;
        let mx = ((ui.ctx.screen_width - MENU_W) / 2.0).floor();
        let my = ((ui.ctx.screen_height - menu_h) / 2.0).floor();

        self.claim_pointer(ui, Rect::new(mx, my, MENU_W, menu_h));

        let (v, i) = draw::quad_vertices(mx, my, MENU_W, menu_h, [0.2, 0.2, 0.28, 0.95]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::White,
        });
        let border_color = [0.5, 0.5, 0.6, 1.0];
        for (bx, by, bw, bh) in [
            (mx, my, MENU_W, 1.0),
            (mx, my + menu_h - 1.0, MENU_W, 1.0),
            (mx, my, 1.0, menu_h),
            (mx + MENU_W - 1.0, my, 1.0, menu_h),
        ] {
            let (v, i) = draw::quad_vertices(bx, by, bw, bh, border_color);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
        }

        let btn_x = mx + (MENU_W - FALLBACK_BTN_W) / 2.0;
        let btn_y = |idx: usize| my + PADDING_TOP + idx as f32 * (FALLBACK_BTN_H + BTN_SPACING);

        for (idx, &button) in buttons.iter().enumerate() {
            let rect = Rect::new(btn_x, btn_y(idx), FALLBACK_BTN_W, FALLBACK_BTN_H);
            if ui
                .button(button.id(), rect, &DUMMY_BTN, button.label())
                .clicked()
            {
                self.on_button_click(button, events);
            }
        }
    }
}

/// dd: a ring's arc round (cx, cy), `radius` out, `width` thick: `progress` of the whole, clockwise from the top
fn arc(ui: &mut UiFrame, cx: f32, cy: f32, radius: f32, width: f32, progress: f32, color: [f32; 4]) {
    const N: usize = 40;
    let steps = ((N as f32) * progress.clamp(0.0, 1.0)).ceil() as usize;
    let at = |k: f32| {
        let t = -std::f32::consts::FRAC_PI_2 + k / N as f32 * std::f32::consts::TAU;
        [cx + radius * t.cos(), cy + radius * t.sin()]
    };
    for k in 0..steps {
        let end = ((k + 1) as f32).min(N as f32 * progress);
        crate::glass::push(ui, crate::glass::line_mesh(at(k as f32), at(end), width, color));
    }
}

/// ca: the controller's "Hold Ⓐ · <label>" for a death button `room` wide (less the glyph's ring): the words
/// before the glyph ("Hold", or none), after it, and the scale; the label's short form when the full one does not
/// fit at the smallest scale, and "Hold" left to the ring when even that does not
fn death_hold_label(ui: &UiFrame, label: &str, room: f32, scale: f32) -> (&'static str, String, f32) {
    let fits = |text: &str| crate::glass::measure_bold(ui, text, scale * 0.78) <= room;
    let short = death_short_label(label);
    let (hold, rest) = if fits(&format!("Hold · {label}")) {
        ("Hold", format!("· {label}"))
    } else if fits(&format!("Hold · {short}")) {
        ("Hold", format!("· {short}"))
    } else {
        ("", short.to_string())
    };
    let scale = crate::glass::fit_scale(ui, &format!("{hold} {rest}"), room, scale);
    (hold, rest, scale)
}

/// ca: a death button's label short enough for "Hold Ⓐ · ..." on a narrow button
fn death_short_label(label: &str) -> &str {
    match label {
        "Return to save point" => "Save point",
        "Use Token of Siegfried" => "Use Token",
        "Wait for resurrection" => "Wait",
        "Character select" => "Char. select",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InGameWindow;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;

    use crate::game::chat_window::CHAT_WINDOW_ID;
    use crate::game::minimap_window::MINIMAP_WINDOW_ID;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// s111: one frame of the glass death dialog, a tap at (x, y) when given; the controller's targets recorded.
    /// dd: long after the death (the lockout over, a tap ready)
    fn dead_frame(menu: &mut SystemMenu, state: &mut StateCache, tap: Option<(f32, f32)>) -> Vec<GameEvent> {
        if menu.dead_at.is_none() {
            menu.dead_at = Some(0);
            menu.touch_ready = true;
        }
        let now = menu.last_tap.map_or(60_000, |t| t + 1000);
        dead_frame_at(menu, state, Frame { now, tap, ..Frame::default() })
    }

    /// dd: one frame as the player's input left it
    #[derive(Default, Clone, Copy)]
    struct Frame {
        now: u64,
        tap: Option<(f32, f32)>,
        /// a finger (or the mouse) held down
        down: bool,
        /// controller mode (the labels, the hold)
        pad: bool,
        /// Enter (a Bluetooth keyboard's, or a host's)
        enter: bool,
        portrait: bool,
    }

    fn dead_frame_at(menu: &mut SystemMenu, state: &mut StateCache, f: Frame) -> Vec<GameEvent> {
        let mut ctx = if f.portrait { UiContext::new(430.0, 932.0) } else { UiContext::new(1280.0, 720.0) };
        ctx.pad_targets = true;
        ctx.now_ms = f.now;
        ctx.pad_labels = f.pad;
        ctx.key_enter = f.enter;
        ctx.mouse_down = f.down;
        if let Some((x, y)) = f.tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
            ctx.mouse_pressed = true;
            ctx.mouse_down = true;
        }
        let mut events = Vec::new();
        {
            let mut ui = test_frame(&mut ctx, state);
            menu.build_dead_glass(&mut ui, &mut events);
        }
        nostalre_ui::frame::finish_pad_targets(state);
        events
    }

    /// ca: the controller's "Hold Ⓐ · Return to save point" fits its button: the full words where there is room,
    /// the short form on a two-across button in landscape (it ran past both ends on an iPhone and the Deck)
    #[test]
    fn the_hold_label_fits_its_button() {
        let mut ctx = UiContext::new(874.0, 402.0);
        let mut state = StateCache::new();
        let ui = test_frame(&mut ctx, &mut state);
        let scale = crate::glass::TITLE;
        let (hold, rest, s) = death_hold_label(&ui, "Return to save point", 600.0, scale);
        assert_eq!((hold, rest.as_str(), s), ("Hold", "· Return to save point", scale));
        for room in [120.0, 150.0, 180.0, 220.0] {
            let (hold, rest, s) = death_hold_label(&ui, "Return to save point", room, scale);
            let w = crate::glass::measure_bold(&ui, &format!("{hold} {rest}"), s);
            assert!(w <= room + 0.5, "room {room}: {hold:?} {rest:?} at {s}: {w}");
        }
        assert_eq!(death_short_label("Quit game"), "Quit game");
    }

    /// dd: mashing taps on Return to save point during the lockout, and the frame it arms, does nothing; a finger
    /// that went down in the lockout and is lifted after does nothing; a fresh tap after it returns
    #[test]
    fn taps_in_the_lockout_do_not_return_a_fresh_tap_after_does() {
        for portrait in [false, true] {
            let mut menu = SystemMenu::new();
            menu.open_dead_by(Some("Satan Morroc".into()));
            let mut state = StateCache::new();
            let base = 100_000;
            dead_frame_at(&mut menu, &mut state, Frame { now: base, portrait, ..Frame::default() });
            let at = centre_of(&state, DEAD_RETURN_ID);
            let mut t = base;
            while t <= base + DEAD_LOCKOUT_MS {
                let e = dead_frame_at(&mut menu, &mut state, Frame { now: t, tap: Some(at), portrait, ..Frame::default() });
                assert!(e.is_empty(), "tap at +{} ms: {e:?}", t - base);
                // Enter mashed with it
                let e = dead_frame_at(&mut menu, &mut state, Frame { now: t + 10, enter: true, portrait, ..Frame::default() });
                assert!(e.is_empty(), "Enter at +{} ms: {e:?}", t - base);
                t += 50;
            }
            // a finger down from the lockout into the armed time, lifted: nothing
            for k in 0..10 {
                let e = dead_frame_at(&mut menu, &mut state, Frame { now: t + k * 16, down: true, portrait, ..Frame::default() });
                assert!(e.is_empty());
            }
            t += 200;
            let e = dead_frame_at(&mut menu, &mut state, Frame { now: t, portrait, ..Frame::default() });
            assert!(e.is_empty());
            // Enter after the lockout: still nothing (no default action)
            let e = dead_frame_at(&mut menu, &mut state, Frame { now: t + 16, enter: true, portrait, ..Frame::default() });
            assert!(e.is_empty(), "{e:?}");
            // taps mashed after the lockout (every 150 ms, 3 s): nothing
            let mut m = t + 32;
            while m < t + 3032 {
                let e = dead_frame_at(&mut menu, &mut state, Frame { now: m, tap: Some(at), portrait, ..Frame::default() });
                assert!(e.is_empty(), "mashed tap +{} ms: {e:?}", m - base);
                dead_frame_at(&mut menu, &mut state, Frame { now: m + 16, portrait, ..Frame::default() });
                m += 150;
            }
            // a tap after a pause: back to the save point
            let e = dead_frame_at(&mut menu, &mut state, Frame { now: m + DEAD_TAP_QUIET_MS, tap: Some(at), portrait, ..Frame::default() });
            assert!(matches!(e.as_slice(), [GameEvent::ReturnToSavePoint]), "portrait {portrait}: {e:?}");
        }
    }

    /// dd: the controller: A mashed in the lockout and after it, quick presses all, never returns; a press held from
    /// the lockout on never counts; Enter does nothing; a hold of DEAD_HOLD_MS made after the lockout returns
    #[test]
    fn mashing_a_never_returns_a_hold_does() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        let mut state = StateCache::new();
        let base = 50_000;
        let pad = |now| Frame { now, pad: true, ..Frame::default() };
        dead_frame_at(&mut menu, &mut state, pad(base));
        // a press in the lockout, held well past it
        menu.death_pad(DeathPad::ConfirmDown, base + 500);
        for k in 0..60 {
            assert!(dead_frame_at(&mut menu, &mut state, pad(base + 500 + k * 50)).is_empty(), "held from the lockout");
        }
        menu.death_pad(DeathPad::ConfirmUp, base + 3500);
        // mashing: down 80 ms, up 70 ms, for 6 s
        let mut t = base + 3600;
        while t < base + 9600 {
            menu.death_pad(DeathPad::ConfirmDown, t);
            assert!(dead_frame_at(&mut menu, &mut state, pad(t + 40)).is_empty());
            menu.death_pad(DeathPad::ConfirmUp, t + 80);
            let e = dead_frame_at(&mut menu, &mut state, Frame { now: t + 100, pad: true, enter: true, ..Frame::default() });
            assert!(e.is_empty(), "{e:?}");
            t += 150;
        }
        assert!(menu.dead && menu.open);
        // a hold: nothing until DEAD_HOLD_MS, then Return to save point, once
        menu.death_pad(DeathPad::ConfirmDown, t);
        let mut k = 0;
        while k < DEAD_HOLD_MS {
            assert!(dead_frame_at(&mut menu, &mut state, pad(t + k)).is_empty(), "{k} ms into the hold");
            k += 16;
        }
        let e = dead_frame_at(&mut menu, &mut state, pad(t + DEAD_HOLD_MS));
        assert!(matches!(e.as_slice(), [GameEvent::ReturnToSavePoint]), "{e:?}");
        assert!(dead_frame_at(&mut menu, &mut state, pad(t + DEAD_HOLD_MS + 16)).is_empty(), "fires once per hold");
    }

    /// dd: a press in the lockout, then nothing pressed: the dialog's first armed press of A is not a choice
    #[test]
    fn the_controller_picks_nothing_until_the_dpad_moves_and_the_hold_presses_the_pick() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        menu.can_resurrect = true;
        menu.can_quit = true;
        let mut state = StateCache::new();
        let pad = |now| Frame { now, pad: true, ..Frame::default() };
        dead_frame_at(&mut menu, &mut state, pad(0));
        assert_eq!(menu.pad_pick, None);
        // the D-pad: the first press picks the first, Right the next (the token: ux, two across always), a hold
        // uses it
        menu.death_pad(DeathPad::Down, 2500);
        assert_eq!(menu.pad_pick, Some(0));
        menu.death_pad(DeathPad::Right, 2600);
        dead_frame_at(&mut menu, &mut state, pad(2700));
        let token = menu.pad_pick.unwrap();
        assert_eq!(menu.death_buttons()[token].0, DEAD_TOKEN_ID);
        menu.death_pad(DeathPad::ConfirmDown, 3000);
        assert!(dead_frame_at(&mut menu, &mut state, pad(3500)).is_empty());
        let e = dead_frame_at(&mut menu, &mut state, pad(4000));
        assert!(matches!(e.as_slice(), [GameEvent::RequestStandingResurrection]), "{e:?}");
        menu.death_pad(DeathPad::ConfirmUp, 4100);
        // Character Select by a hold asks; a press answers No (picked first); Right then a press: Yes
        let cs = menu.death_buttons().iter().position(|b| b.0 == DEAD_CHARSELECT_ID).unwrap();
        menu.pad_pick = Some(cs);
        menu.death_pad(DeathPad::ConfirmDown, 5000);
        assert!(dead_frame_at(&mut menu, &mut state, pad(6000)).is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::CharacterSelect);
        menu.death_pad(DeathPad::ConfirmUp, 6100);
        menu.death_pad(DeathPad::ConfirmDown, 6200);
        assert!(dead_frame_at(&mut menu, &mut state, pad(6300)).is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::None, "No answered");
        menu.death_pad(DeathPad::ConfirmUp, 6400);
        menu.death_pad(DeathPad::ConfirmDown, 6500);
        dead_frame_at(&mut menu, &mut state, pad(7500));
        assert_eq!(menu.pending_confirm, PendingConfirm::CharacterSelect);
        menu.death_pad(DeathPad::Right, 7600);
        menu.death_pad(DeathPad::ConfirmDown, 7700);
        let e = dead_frame_at(&mut menu, &mut state, pad(7800));
        assert!(matches!(e.as_slice(), [GameEvent::BackToCharacterSelect]), "{e:?}");
    }

    /// dd: by touch, a finger held DEAD_TOUCH_HOLD_MS on a button presses it even while taps were just mashed
    #[test]
    fn a_short_touch_hold_returns() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        let mut state = StateCache::new();
        dead_frame_at(&mut menu, &mut state, Frame { now: 0, ..Frame::default() });
        let at = centre_of(&state, DEAD_RETURN_ID);
        for k in 0..30u64 {
            let now = 100 + k * 120;
            assert!(dead_frame_at(&mut menu, &mut state, Frame { now, tap: Some(at), ..Frame::default() }).is_empty());
            dead_frame_at(&mut menu, &mut state, Frame { now: now + 16, ..Frame::default() });
        }
        // the finger down (its tap swallowed: just after another) and kept there
        let t = 100 + 30 * 120;
        assert!(dead_frame_at(&mut menu, &mut state, Frame { now: t, tap: Some(at), ..Frame::default() }).is_empty());
        let mut k = 16;
        while k < DEAD_TOUCH_HOLD_MS {
            let e = dead_frame_held(&mut menu, &mut state, Frame { now: t + k, down: true, ..Frame::default() }, at);
            assert!(e.is_empty(), "{k} ms");
            k += 16;
        }
        let e = dead_frame_held(&mut menu, &mut state, Frame { now: t + DEAD_TOUCH_HOLD_MS, down: true, ..Frame::default() }, at);
        assert!(matches!(e.as_slice(), [GameEvent::ReturnToSavePoint]), "{e:?}");
    }

    /// dd: a frame with the finger kept down at `at`
    fn dead_frame_held(menu: &mut SystemMenu, state: &mut StateCache, f: Frame, at: (f32, f32)) -> Vec<GameEvent> {
        let mut ctx = UiContext::new(1280.0, 720.0);
        ctx.now_ms = f.now;
        ctx.mouse_down = true;
        ctx.mouse_x = at.0;
        ctx.mouse_y = at.1;
        let mut events = Vec::new();
        {
            let mut ui = test_frame(&mut ctx, state);
            menu.build_dead_glass(&mut ui, &mut events);
        }
        nostalre_ui::frame::finish_pad_targets(state);
        events
    }

    /// dd: the hold's ring is drawn gold as the confirm is held
    #[test]
    fn the_hold_draws_its_ring() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        let mut state = StateCache::new();
        let gold = |menu: &mut SystemMenu, state: &mut StateCache, now| {
            let mut ctx = UiContext::new(1280.0, 720.0);
            ctx.now_ms = now;
            ctx.pad_labels = true;
            let mut events = Vec::new();
            let mut ui = test_frame(&mut ctx, state);
            menu.build_dead_glass(&mut ui, &mut events);
            ui.draw_calls.iter().filter(|c| c.vertices.iter().any(|v| v.color == crate::glass::GOLD_LIGHT) && c.vertices.len() == 4).count()
        };
        gold(&mut menu, &mut state, 0);
        let before = gold(&mut menu, &mut state, 2500);
        menu.death_pad(DeathPad::ConfirmDown, 2500);
        let during = gold(&mut menu, &mut state, 3000);
        assert!(during >= before + 15, "{before} -> {during}");
    }

    /// dd: folded into the bar (Wait), the same rules: a press does nothing, a hold returns
    #[test]
    fn the_waiting_bar_needs_the_hold_too() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        // fx1: Wait only with someone to wait for
        menu.ally_nearby = true;
        let mut state = StateCache::new();
        let pad = |now| Frame { now, pad: true, ..Frame::default() };
        dead_frame_at(&mut menu, &mut state, pad(0));
        let wait = menu.death_buttons().iter().position(|b| b.0 == DEAD_WAIT_ID).unwrap();
        menu.pad_pick = Some(wait);
        menu.death_pad(DeathPad::ConfirmDown, 2100);
        dead_frame_at(&mut menu, &mut state, pad(3200));
        assert!(menu.waiting && menu.pad_pick.is_none());
        menu.death_pad(DeathPad::ConfirmUp, 3300);
        for k in 0..20 {
            menu.death_pad(DeathPad::ConfirmDown, 3400 + k * 100);
            assert!(dead_frame_at(&mut menu, &mut state, pad(3450 + k * 100)).is_empty());
            menu.death_pad(DeathPad::ConfirmUp, 3480 + k * 100);
        }
        menu.death_pad(DeathPad::ConfirmDown, 6000);
        let e = dead_frame_at(&mut menu, &mut state, pad(7000));
        assert!(matches!(e.as_slice(), [GameEvent::ReturnToSavePoint]), "{e:?}");
    }

    /// s111: the centre of target `id` as the last frame drew it
    fn centre_of(state: &StateCache, id: WidgetId) -> (f32, f32) {
        let t = nostalre_ui::frame::pad_targets_of(state)
            .into_iter()
            .find(|t| t.id == id.0)
            .unwrap_or_else(|| panic!("no target {}", id.0));
        (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0)
    }

    fn ids(state: &StateCache) -> Vec<u32> {
        nostalre_ui::frame::pad_targets_of(state).into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn the_death_dialog_returns_waits_and_asks_before_leaving() {
        let mut menu = SystemMenu::new();
        menu.open_dead_by(Some("Poring".into()));
        menu.can_quit = true;
        let mut state = StateCache::new();
        // fx1 (rv1 I1): alone, nobody can raise you: no "Wait for resurrection"
        dead_frame(&mut menu, &mut state, None);
        assert!(!ids(&state).contains(&DEAD_WAIT_ID.0), "Wait shown in a solo game");
        menu.ally_nearby = true;
        dead_frame(&mut menu, &mut state, None);
        let shown = ids(&state);
        assert!(shown.contains(&DEAD_RETURN_ID.0) && shown.contains(&DEAD_WAIT_ID.0) && shown.contains(&DEAD_QUIT_ID.0));
        assert!(!shown.contains(&DEAD_TOKEN_ID.0), "no token, no token button");
        let at = centre_of(&state, DEAD_RETURN_ID);
        let events = dead_frame(&mut menu, &mut state, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::ReturnToSavePoint]), "{events:?}");

        // Character Select asks first; No takes it back, Yes leaves
        let at = centre_of(&state, DEAD_CHARSELECT_ID);
        assert!(dead_frame(&mut menu, &mut state, Some(at)).is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::CharacterSelect);
        dead_frame(&mut menu, &mut state, None);
        let at = centre_of(&state, DEAD_NO_ID);
        dead_frame(&mut menu, &mut state, Some(at));
        assert_eq!(menu.pending_confirm, PendingConfirm::None);
        dead_frame(&mut menu, &mut state, None);
        let at = centre_of(&state, DEAD_QUIT_ID);
        dead_frame(&mut menu, &mut state, Some(at));
        dead_frame(&mut menu, &mut state, None);
        let at = centre_of(&state, DEAD_YES_ID);
        let events = dead_frame(&mut menu, &mut state, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::QuitGame]), "{events:?}");

        // Wait folds it into a bar; Options brings it back
        let at = centre_of(&state, DEAD_WAIT_ID);
        dead_frame(&mut menu, &mut state, Some(at));
        dead_frame(&mut menu, &mut state, None);
        let shown = ids(&state);
        assert!(shown.contains(&DEAD_OPTIONS_ID.0) && !shown.contains(&DEAD_WAIT_ID.0), "{shown:?}");
        let at = centre_of(&state, DEAD_OPTIONS_ID);
        dead_frame(&mut menu, &mut state, Some(at));
        dead_frame(&mut menu, &mut state, None);
        assert!(ids(&state).contains(&DEAD_WAIT_ID.0));
    }

    #[test]
    fn the_token_of_siegfried_is_offered_and_quit_only_where_it_can_close() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        menu.can_resurrect = true;
        menu.can_quit = false;
        let mut state = StateCache::new();
        dead_frame(&mut menu, &mut state, None);
        assert!(!ids(&state).contains(&DEAD_QUIT_ID.0));
        let at = centre_of(&state, DEAD_TOKEN_ID);
        let events = dead_frame(&mut menu, &mut state, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::RequestStandingResurrection]), "{events:?}");
        // revived: it goes
        menu.close_dead();
        assert!(!menu.open && menu.killer.is_none());
    }

    #[test]
    fn escape_closes_an_open_menu() {
        let mut menu = SystemMenu::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);

        assert!(!menu.wants_escape(&ctx));
        menu.open = true;
        assert!(menu.wants_escape(&ctx));
        menu.on_escape(&mut ctx);
        assert!(!menu.open);
    }

    #[test]
    fn resume_closes_menu() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let (mx, my) = button_center(600.0, 7, 0);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(!menu.open);
    }

    #[test]
    fn graphics_button_emits_toggle_and_closes() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let (mx, my) = button_center(600.0, 7, 1);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::ToggleGraphicOptions))
        );
        assert!(!menu.open);
    }

    #[test]
    fn charselect_opens_confirm_then_emits_event() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let (mx, my) = button_center(600.0, 7, 5);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::CharacterSelect);

        let mut ctx = UiContext::new(800.0, 600.0);
        let dialog_w: f32 = 220.0;
        let dialog_h: f32 = 40.0;
        let dx = ((800.0 - dialog_w) / 2.0).floor();
        let dy = ((600.0 - dialog_h) / 2.0).floor();
        let btn_w = 42.0;
        let btn_h = 20.0;
        let btn_x = dx + dialog_w - 5.0 - btn_w * 2.0 - 3.0;
        let btn_y = dy + dialog_h - 4.0 - btn_h;
        ctx.mouse_x = btn_x + btn_w / 2.0;
        ctx.mouse_y = btn_y + btn_h / 2.0;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::BackToCharacterSelect))
        );
        assert!(!menu.open);
    }

    #[test]
    fn quit_opens_confirm_then_emits_event() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let (mx, my) = button_center(600.0, 7, 6);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::QuitGame);

        let mut ctx = UiContext::new(800.0, 600.0);
        let dialog_w: f32 = 220.0;
        let dialog_h: f32 = 40.0;
        let dx = ((800.0 - dialog_w) / 2.0).floor();
        let dy = ((600.0 - dialog_h) / 2.0).floor();
        let btn_w = 42.0;
        let btn_h = 20.0;
        let btn_x = dx + dialog_w - 5.0 - btn_w * 2.0 - 3.0;
        let btn_y = dy + dialog_h - 4.0 - btn_h;
        ctx.mouse_x = btn_x + btn_w / 2.0;
        ctx.mouse_y = btn_y + btn_h / 2.0;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(e, GameEvent::QuitGame)));
        assert!(!menu.open);
    }

    #[test]
    fn confirm_cancel_returns_to_menu() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        menu.pending_confirm = PendingConfirm::CharacterSelect;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let dialog_w: f32 = 220.0;
        let dialog_h: f32 = 40.0;
        let dx = ((800.0 - dialog_w) / 2.0).floor();
        let dy = ((600.0 - dialog_h) / 2.0).floor();
        let btn_w = 42.0;
        let btn_h = 20.0;
        let cancel_btn_x = dx + dialog_w - 5.0 - btn_w;
        let cancel_btn_y = dy + dialog_h - 4.0 - btn_h;
        ctx.mouse_x = cancel_btn_x + btn_w / 2.0;
        ctx.mouse_y = cancel_btn_y + btn_h / 2.0;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.is_empty());
        assert_eq!(menu.pending_confirm, PendingConfirm::None);
        assert!(menu.open);
    }

    fn button_center(screen_h: f32, button_count: usize, idx: usize) -> (f32, f32) {
        let n = button_count as f32;
        let menu_h = PADDING_TOP + n * FALLBACK_BTN_H + (n - 1.0) * BTN_SPACING + PADDING_BOTTOM;
        let btn_x = ((800.0 - MENU_W) / 2.0).floor() + (MENU_W - FALLBACK_BTN_W) / 2.0;
        let my = ((screen_h - menu_h) / 2.0).floor();
        let btn_y = my + PADDING_TOP + idx as f32 * (FALLBACK_BTN_H + BTN_SPACING);
        (btn_x + FALLBACK_BTN_W / 2.0, btn_y + FALLBACK_BTN_H / 2.0)
    }

    #[test]
    fn button_wins_over_a_window_drawn_behind_the_menu() {
        let mut menu = SystemMenu::new();
        menu.open = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let (mx, my) = button_center(600.0, 7, 0);

        let mut frame = |clicked: bool| {
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            ctx.mouse_clicked = clicked;
            let mut ui = test_frame(&mut ctx, &mut state);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            ui.window_fixed(CHAT_WINDOW_ID, 800.0, 600.0, 0.0, 0.0);
            ui.window_fixed(MINIMAP_WINDOW_ID, 100.0, 100.0, 700.0, 0.0);
            menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        };

        frame(false);
        frame(true);
        assert!(!menu.open);
    }

    #[test]
    fn dead_restart_emits_return_to_savepoint() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let (mx, my) = button_center(600.0, 3, 0);
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::ReturnToSavePoint))
        );
    }

    #[test]
    fn resurrect_button_present_only_with_token() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        menu.can_resurrect = true;
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();

        let (mx, my) = button_center(600.0, 4, 1);
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = mx;
        ctx.mouse_y = my;
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestStandingResurrection))
        );
    }

    #[test]
    fn escape_cannot_close_death_menu() {
        let mut menu = SystemMenu::new();
        menu.open_dead();
        let mut character = Character::new();
        let data = DataTable::new();
        let ctx = crate::BuildCtx::test(&mut character, &data);

        assert!(!menu.wants_escape(&ctx));
        assert!(menu.open);
        assert!(menu.dead);
    }
}
