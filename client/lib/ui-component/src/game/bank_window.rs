//! bw (d57n): the bank (rAthena's banking; the Rockridge Bank Clerk's `openbank`, ZC_UI_OPEN type 0). A glass sheet:
//! what is in the bank (the account's: every character shares it) and on hand, the last answer in the foot, and the
//! pills Withdraw · Deposit; each asks "how much" through ux's shared picker ([`crate::amount::Amount::zeny`]: the
//! slider, -100k -1k +1k +100k, Max, typed digits) over the sheet. The most is what rAthena takes: a deposit what
//! is on hand and fits the vault, a withdrawal what is in it and fits the purse. Closing (✕, B) sends
//! CZ_REQ_CLOSE_BANKING, which ends the server's banking state.
//!
//! Controller: the D-pad walks the pills, A asks; in the picker Left / Right 1,000, Up / Down 100,000, A the verb,
//! B back to the sheet (console.rs gives the picker the arrows while it is up). The hint bar says so.

use crate::amount::{Amount, AmountIds, Answer, Look};
use crate::game::laphine_window::foot_answer;
use crate::glass;
use crate::glass_sheet;
use crate::helper::format::format_thousands;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::bank::Move;
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{UiFrame, WidgetId};

pub const BANK_WINDOW_ID: WidgetId = WidgetId(16800);
const CLOSE_ID: WidgetId = WidgetId(16801);
const WITHDRAW_ID: WidgetId = WidgetId(16802);
const DEPOSIT_ID: WidgetId = WidgetId(16803);
const STEP_BASE: u32 = 16810; // 16810..16813
const FIELD_ID: WidgetId = WidgetId(16814);
const SLIDER_ID: WidgetId = WidgetId(16815);
const PICK_CANCEL_ID: WidgetId = WidgetId(16816);
const PICK_MAX_ID: WidgetId = WidgetId(16817);
const PICK_OK_ID: WidgetId = WidgetId(16818);

#[derive(Default)]
pub struct BankWindow {
    open: bool,
    /// The vault (None until the server says)
    pub balance: Option<i64>,
    /// A deposit or withdrawal is out; its answer re-enables the pills
    pub waiting: bool,
    /// The last answer in words: (text, good)
    pub result: Option<(String, bool)>,
    /// The amount question
    picker: Option<(Move, Amount)>,
    /// The press that opened the picker is still down (a controller's A is a click held 120 ms): the picker waits
    /// for its release, or the release lands on the picker's verb over the pill
    held_off: bool,
    actions_x: f32,
}

impl BankWindow {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The amount question is up (it takes the controller's arrows)
    pub fn picker_up(&self) -> bool {
        self.open && self.picker.is_some()
    }

    pub fn open(&mut self) {
        *self = Self { open: true, ..Default::default() };
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }

    /// An answer: the vault now and, for a move, its words
    pub fn answered(&mut self, balance: i64, result: Option<(String, bool)>) {
        self.balance = Some(balance);
        if result.is_some() {
            self.waiting = false;
            self.result = result;
        }
    }

    fn close_event(&mut self) -> Vec<GameEvent> {
        self.close();
        vec![GameEvent::RequestBankClose]
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let zeny = i64::from(ctx.character.inventory.zeny);
        let picking = self.picker.is_some();
        let pad: Vec<(&[G], &str)> = if picking {
            vec![(&[G::Dpad], "Amount"), (&[G::A], "Confirm")]
        } else {
            vec![(&[G::A], "Choose")]
        };
        let s = glass_sheet::open_hinted(ui, BANK_WINDOW_ID, "Bank", (680.0, 440.0), &pad);
        let c = s.content;

        // the vault and the purse, large
        let big = glass::TITLE;
        let lh = glass::line(ui, big);
        let x = c.x + 14.0;
        let right = c.x + c.w - 14.0;
        let mut y = c.y + 10.0;
        let shown = |v: Option<i64>| v.map_or_else(|| "…".to_string(), |v| format!("{} z", format_thousands(v)));
        glass_sheet::stat(ui, x, right, y, "In the bank", &shown(self.balance), big);
        y += lh + 14.0;
        glass::rule(ui, x, y - 7.0, right - x);
        glass_sheet::stat(ui, x, right, y, "On hand", &shown(Some(zeny)), big);
        y += lh + 16.0;
        let note = glass::fit(ui, "Every character of your account shares the bank.", right - x, 0.9);
        glass::text(ui, x, glass::baseline(ui, y, 0.9), &note, glass::INK_FAINT, 0.9);

        // Withdraw · Deposit
        let most = |mv: Move| self.balance.map_or(0, |b| mv.most(b, zeny));
        let can = |mv: Move| !picking && !self.waiting && most(mv) > 0;
        let labels = [(WITHDRAW_ID, "Withdraw", false, can(Move::Withdraw)), (DEPOSIT_ID, "Deposit", true, can(Move::Deposit))];
        let (tapped, start) = s.actions(ui, &labels);
        self.actions_x = start;
        let asked = match tapped {
            Some(0) if can(Move::Withdraw) => Some(Move::Withdraw),
            Some(1) if can(Move::Deposit) => Some(Move::Deposit),
            _ => None,
        };
        if let Some(mv) = asked {
            let m = most(mv) as i32;
            self.picker = Some((mv, Amount::zeny(m.min(10_000), m)));
            self.held_off = true;
            self.result = None;
        }
        foot_answer(ui, &s, self.actions_x, self.waiting, self.result.as_ref());
        s.hints(ui, self.actions_x, &pad, "");
        if s.close(ui, CLOSE_ID) {
            return self.close_event();
        }

        // the amount question over the sheet, once the press that asked is let go
        if self.held_off && !(ui.ctx.mouse_down || ui.ctx.mouse_clicked || ui.ctx.mouse_pressed) {
            self.held_off = false;
        }
        if let Some((mv, amount)) = self.picker.as_mut().filter(|_| !self.held_off) {
            let mv = *mv;
            amount.set_max(most(mv).max(1) as i32);
            let name = match mv {
                Move::Deposit => format!("On hand {} z", format_thousands(zeny)),
                Move::Withdraw => format!("In the bank {}", shown(self.balance)),
            };
            let look = Look { title: mv.verb(), name: &name, icon: None, verb: mv.verb() };
            let ids = AmountIds {
                steps: [WidgetId(STEP_BASE), WidgetId(STEP_BASE + 1), WidgetId(STEP_BASE + 2), WidgetId(STEP_BASE + 3)],
                field: FIELD_ID,
                slider: SLIDER_ID,
                cancel: PICK_CANCEL_ID,
                max: PICK_MAX_ID,
                ok: PICK_OK_ID,
                window: None,
            };
            let screen = nostalre_ui::rect::Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
            match amount.build(ui, screen, &look, &ids, true) {
                Answer::Confirm(n) if n > 0 && most(mv) > 0 => {
                    self.picker = None;
                    self.waiting = true;
                    events.push(GameEvent::RequestBankMove { mv, zeny: n });
                }
                Answer::Confirm(_) | Answer::Cancel => self.picker = None,
                Answer::None => {}
            }
        }
        events
    }
}

impl Window for BankWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for BankWindow {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    /// Escape (B): out of the amount question, else the bank closes
    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.picker.take().is_some() {
            return Vec::new();
        }
        self.close_event()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.is_open() {
            return Vec::new();
        }
        self.build_sheet(ui, ctx)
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

    fn frame(win: &mut BankWindow, character: &mut Character, w: f32, h: f32, enter: bool) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(w, h);
        ctx.key_enter = enter;
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui, &mut crate::BuildCtx::test(character, &data))
    }

    #[test]
    fn a_deposit_asks_how_much_and_sends_it_in_both_orientations() {
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            let mut character = Character::new();
            character.inventory.zeny = 25_000;
            let mut win = BankWindow::default();
            win.open();
            assert!(frame(&mut win, &mut character, w, h, false).is_empty());
            win.answered(5_000, None);
            assert!(!win.picker_up());
            // the pill asks (as a tap would)
            win.picker = Some((Move::Deposit, Amount::zeny(10_000, Move::Deposit.most(5_000, 25_000) as i32)));
            assert!(win.picker_up());
            assert!(frame(&mut win, &mut character, w, h, true).is_empty(), "the Enter that opened it");
            let ev = frame(&mut win, &mut character, w, h, true);
            assert!(matches!(ev[..], [GameEvent::RequestBankMove { mv: Move::Deposit, zeny: 10_000 }]), "{ev:?}");
            assert!(win.waiting && !win.picker_up());
            win.answered(15_000, Some(("Deposited 10,000 z".into(), true)));
            assert!(!win.waiting);
            assert_eq!(win.balance, Some(15_000));
        }
    }

    #[test]
    fn escape_leaves_the_question_then_closes_the_bank() {
        let mut character = Character::new();
        let data = DataTable::new();
        let mut win = BankWindow::default();
        win.open();
        win.picker = Some((Move::Withdraw, Amount::zeny(1, 1)));
        assert!(win.on_escape(&mut crate::BuildCtx::test(&mut character, &data)).is_empty());
        assert!(win.is_open());
        let ev = win.on_escape(&mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(ev[..], [GameEvent::RequestBankClose]));
        assert!(!win.is_open());
    }
}
