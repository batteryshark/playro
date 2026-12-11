//! ux: the one amount picker (playtest: "one modern quantity picker for buy/sell/storage/drop, stick- and touch-friendly").
//! Shops (buy, sell, out of the basket), the storage (store, take, to the cart) and Items' drop all ask "how many"
//! through it: a small glass sheet titled with the action ("Sell", "Store", "Drop"), the item's icon and name, a
//! slider (drag or tap it), the steps −10 −1 [amount / most] +1 +10, and Cancel · Max · the verb with its count
//! ("Sell 20").
//!
//! Touch: the steps, the slider, Max; a tap on the amount brings iOS's number pad (the first digit replaces it).
//! Controller: Left / Right one, Up / Down ten (held, they repeat as the menus' do), LT one, RT the most, A the verb,
//! B cancels; the amount is the focused field, so kb's chip says X brings the number pad (`pad_keyboard`). A
//! keyboard: the arrows, Page Up / Page Down, digits, Enter.
//!
//! bw: the bank's zeny ([`Amount::zeny`]): ten digits, the steps 1,000 and 100,000 ("-100k -1k +1k +100k").
use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_ui::context::PhysicalKeyCode as KeyCode;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

/// The picker's widgets: the steps (−10 −1 +1 +10), the amount's field, the slider, Cancel, Max, the verb; and the
/// window it is drawn in when the caller has none of its own (a shop's popup)
#[derive(Debug, Clone, Copy)]
pub struct AmountIds {
    pub steps: [WidgetId; 4],
    pub field: WidgetId,
    pub slider: WidgetId,
    pub cancel: WidgetId,
    pub max: WidgetId,
    pub ok: WidgetId,
    pub window: Option<WidgetId>,
}

/// What the sheet shows: its title (the action: "Sell"), the item's name and icon, the verb on the button ("Sell")
#[derive(Debug, Clone, Default)]
pub struct Look<'a> {
    pub title: &'a str,
    pub name: &'a str,
    pub icon: Option<String>,
    pub verb: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    None,
    Cancel,
    Confirm(i32),
}

/// fx2 (rv2 F32): "5 × 500 z = 2,500 z"
pub fn price_note(count: i32, unit: i64) -> String {
    use crate::helper::format::format_thousands as k;
    format!("{} × {} z = {} z", k(i64::from(count)), k(unit), k(i64::from(count) * unit))
}

/// bw: a step's label: "-10", "+1k", "+100k"
fn step_label(by: i32) -> String {
    let sign = if by < 0 { "-" } else { "+" };
    let n = by.unsigned_abs();
    if n >= 1_000_000 && n % 1_000_000 == 0 {
        format!("{sign}{}m", n / 1_000_000)
    } else if n >= 1_000 && n % 1_000 == 0 {
        format!("{sign}{}k", n / 1_000)
    } else {
        format!("{sign}{n}")
    }
}

/// The keys the picker answers this frame
#[derive(Debug, Clone, Copy, Default)]
pub struct AmountKeys {
    pub less: bool,
    pub more: bool,
    pub less10: bool,
    pub more10: bool,
    /// LT (Page Up): one
    pub first: bool,
    /// RT (Page Down): the most
    pub last: bool,
    pub enter: bool,
}

impl AmountKeys {
    pub fn read(ui: &UiFrame) -> Self {
        let c = &ui.ctx;
        Self {
            less: c.key_left,
            more: c.key_right,
            less10: c.key_down,
            more10: c.key_up,
            first: c.pressed_codes.contains(&KeyCode::PageUp),
            last: c.pressed_codes.contains(&KeyCode::PageDown),
            enter: c.key_enter,
        }
    }
}

pub struct Amount {
    count: i32,
    max: i32,
    /// digits were typed (the next one adds to them)
    typed: bool,
    input: TextInput,
    /// the field had the focus last frame (a tap that focuses it picks its text, so a digit replaces it)
    was_focused: bool,
    /// the slider is held
    dragging: bool,
    /// built once: the Enter (A) that opened it is not its answer too
    armed: bool,
    /// bw: the steps' sizes (1 and 10; zeny's 1,000 and 100,000)
    small: i32,
    big: i32,
    /// fx2 (rv2 F32): a shop's price a piece: the sheet shows "5 × 500 z = 2,500 z" under the slider
    unit: Option<i64>,
    /// fx2 (rv2 F32): why the most is what it is (Buy: "Your zeny allows 4"), shown while the amount is at it
    cap_why: Option<String>,
}

impl Amount {
    /// `start` of at most `max` (both at least one)
    pub fn new(start: i32, max: i32) -> Self {
        let max = max.max(1);
        let mut input = TextInput::new(6, false).with_numeric_only(true);
        let count = start.clamp(1, max);
        input.text = count.to_string();
        input.cursor_pos = input.text.chars().count();
        input.selection_anchor = Some(0);
        Self {
            count,
            max,
            typed: false,
            input,
            was_focused: false,
            dragging: false,
            armed: false,
            small: 1,
            big: 10,
            unit: None,
            cap_why: None,
        }
    }

    /// fx2 (rv2 F32): the price of one, for the sheet's "5 × 500 z = 2,500 z"
    pub fn priced(mut self, unit: i64) -> Self {
        self.unit = Some(unit);
        self
    }

    /// fx2 (rv2 F32): the reason the most is capped (shown once the amount reaches it)
    pub fn capped_by(mut self, why: Option<String>) -> Self {
        self.cap_why = why;
        self
    }

    /// fx2 (rv2 F32): the note under the slider: the money ("5 × 500 z = 2,500 z"), and at the most its reason
    pub fn note(&self) -> Option<String> {
        let money = self.unit.map(|u| price_note(self.count, u));
        let why = self.cap_why.as_ref().filter(|_| self.count >= self.max).cloned();
        match (money, why) {
            (Some(m), Some(w)) => Some(format!("{m} · {w}")),
            (m, w) => m.or(w),
        }
    }

    /// bw: an amount of zeny (the bank): up to ten digits, steps of 1,000 and 100,000
    pub fn zeny(start: i32, max: i32) -> Self {
        let mut a = Self::new(start, max);
        a.input = TextInput::new(10, false).with_numeric_only(true);
        a.input.text = a.count.to_string();
        a.input.cursor_pos = a.input.text.chars().count();
        a.input.selection_anchor = Some(0);
        a.small = 1_000;
        a.big = 100_000;
        a
    }

    pub fn count(&self) -> i32 {
        self.count
    }

    pub fn max(&self) -> i32 {
        self.max
    }

    /// The most changed (the stack shrank): the amount within it
    pub fn set_max(&mut self, max: i32) {
        self.max = max.max(1);
        self.count = self.count.clamp(1, self.max);
    }

    pub fn step(&mut self, by: i32) {
        if by != 0 {
            self.typed = false;
            self.count = self.count.saturating_add(by).clamp(1, self.max);
        }
    }

    pub fn set(&mut self, n: i32) {
        self.typed = false;
        self.count = n.clamp(1, self.max);
    }

    /// Digits typed outside the field (a keyboard): the first replaces the amount, the next add to it
    pub fn type_digits(&mut self, digits: &str) {
        let text = if self.typed { format!("{}{digits}", self.count) } else { digits.to_string() };
        let n = text.parse::<i64>().unwrap_or(i64::MAX).clamp(1, i64::from(self.max));
        self.count = n as i32;
        self.typed = true;
    }

    /// The keys' answer: the steps, one and the most, Enter the amount (not on the frame it opened)
    pub fn keys(&mut self, k: &AmountKeys) -> Answer {
        let by = self.small * (i32::from(k.more) - i32::from(k.less)) + self.big * (i32::from(k.more10) - i32::from(k.less10));
        self.step(by);
        if k.first {
            self.set(1);
        }
        if k.last {
            self.set(self.max);
        }
        if k.enter && self.armed {
            return Answer::Confirm(self.count);
        }
        Answer::None
    }

    /// The slider's amount at `ratio` (0 to 1) of its track
    fn at_ratio(&self, ratio: f32) -> i32 {
        1 + ((self.max - 1) as f32 * ratio.clamp(0.0, 1.0)).round() as i32
    }

    /// The sheet over `within` (dimmed), centred, or at the top while iOS's keyboard is up. The caller handles
    /// Escape (B) as its own back; `own_keys`: the picker reads the keys and typed digits itself (false: the caller
    /// fed them to [`Amount::keys`] / [`Amount::type_digits`] already)
    pub fn build(&mut self, ui: &mut UiFrame, within: Rect, look: &Look, ids: &AmountIds, own_keys: bool) -> Answer {
        let pad_mode = ui.ctx.pad_labels;
        let pad = 18.0;
        let gap = 10.0;
        let bh = ui.touch_min().max(48.0).ceil();
        let hint_h = if pad_mode { glass_sheet::hint_row_h(ui) + 8.0 } else { 0.0 };
        // kb's "X Number pad" chip hangs under the field with a controller
        let chip_h = if pad_mode { (glass::line(ui, glass_sheet::HINT_SCALE).max(glass_sheet::HINT_GLYPH) + 14.0).ceil() } else { 0.0 };
        let name_h = glass::line(ui, glass::BODY).max(40.0);
        let slider_h = 34.0;
        // fx2 (rv2 F32): the money's line under the slider
        let note_h = if self.unit.is_some() || self.cap_why.is_some() { (glass::line(ui, 1.0) + 6.0).ceil() } else { 0.0 };
        let w = 560.0_f32.min(within.w - 24.0).max(300.0);
        let h = (glass::header_height(ui) + pad + name_h + 10.0 + slider_h + note_h + 10.0 + bh + chip_h + pad + bh + hint_h + pad).ceil();
        let h = h.min(within.h - 8.0);
        let x = (within.x + (within.w - w) / 2.0).floor();
        let y = if ui.ctx.keyboard_up && !pad_mode { within.y + 8.0 } else { (within.y + (within.h - h) / 2.0).floor() };
        let r = Rect::new(x, y, w, h);
        if let Some(win) = ids.window {
            ui.ensure_in_z_order_with(win, WindowOrder::Foreground);
            ui.bring_to_front(win);
            ui.window_fixed(win, within.w, within.h, within.x, within.y);
            ui.interact(win, within);
        }
        glass::push(ui, glass::rounded(within, 18.0, glass::rgba(10, 16, 34, 0.28)));
        let body = glass::sheet(ui, r, look.title);

        // the keys: with a controller always (the field waits for X); from a keyboard while the field is not typed in
        let focused = ui.focused() == Some(ids.field);
        let mut answer = Answer::None;
        if !own_keys {
        } else if pad_mode || !focused {
            answer = self.keys(&AmountKeys::read(ui));
            if !focused {
                let d: String = ui.ctx.typed_chars.iter().filter(|c| c.is_ascii_digit()).collect();
                if !d.is_empty() {
                    self.type_digits(&d);
                }
            }
        } else if ui.ctx.key_enter && self.armed {
            answer = Answer::Confirm(self.count);
        }
        if pad_mode && !focused {
            // the amount is the field: kb's number pad comes up with X
            ui.set_focus(ids.field);
        }

        // the item: its icon and name
        let mut nx = r.x + pad;
        let ny = body.y + pad;
        if let Some(icon) = &look.icon {
            let ir = Rect::new(nx, ny + (name_h - 40.0) / 2.0, 40.0, 40.0);
            glass::push(ui, glass::rounded(ir, 8.0, glass::rgba(255, 255, 255, 0.7)));
            glass::image(ui, glass::centred_in(ir, 32.0, 32.0), TextureRef::Named(icon.clone().into()), glass::WHITE);
            nx += 40.0 + 12.0;
        }
        let name = glass::fit(ui, look.name, r.x + r.w - pad - nx, glass::BODY);
        glass::text(ui, nx, glass::baseline(ui, ny + (name_h - glass::line(ui, glass::BODY)) / 2.0, glass::BODY), &name, glass::INK, glass::BODY);

        // the slider
        let sy = ny + name_h + 10.0;
        let track = Rect::new(r.x + pad + 14.0, sy + (slider_h - 8.0) / 2.0, r.w - 2.0 * pad - 28.0, 8.0);
        let hit = Rect::new(r.x + pad, sy, r.w - 2.0 * pad, slider_h);
        let enabled = self.max > 1;
        let response = ui.interact(ids.slider, ui.touch_hit(hit));
        if !ui.ctx.mouse_down {
            self.dragging = false;
        } else if enabled && response.hovered() && !self.dragging {
            self.dragging = true;
        }
        if self.dragging {
            let n = self.at_ratio((ui.ctx.mouse_x - track.x) / track.w);
            if n != self.count {
                self.set(n);
            }
        }
        let ratio = if self.max > 1 { (self.count - 1) as f32 / (self.max - 1) as f32 } else { 1.0 };
        let a = if enabled { 1.0 } else { 0.45 };
        glass::push(ui, glass::rounded(track, 4.0, glass::rgba(140, 150, 172, 0.35 * a)));
        let filled = Rect::new(track.x, track.y, (track.w * ratio).max(8.0), track.h);
        glass::push(ui, glass::rounded_grad(filled, 4.0, glass::BLUE_TOP, glass::BLUE_BOTTOM));
        let knob = 26.0;
        let kr = Rect::new((track.x + track.w * ratio - knob / 2.0).floor(), (track.y + track.h / 2.0 - knob / 2.0).floor(), knob, knob);
        glass::push(ui, glass::rounded(Rect::new(kr.x, kr.y + 2.0, knob, knob), knob / 2.0, glass::SHADOW));
        glass::push(ui, glass::rounded_grad(kr, knob / 2.0, glass::GOLD_LIGHT, glass::GOLD));
        glass::push(ui, glass::rounded_grad(glass::inset(kr, 2.0), knob / 2.0 - 2.0, glass::FACE_TOP, glass::FACE_BOTTOM));

        if note_h > 0.0
            && let Some(note) = self.note()
        {
            let capped = self.cap_why.is_some() && self.count >= self.max;
            let note = glass::fit(ui, &note, r.w - 2.0 * pad, 1.0);
            let ink = if capped { glass::WARN } else { glass::INK_SOFT };
            glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline(ui, sy + slider_h + 2.0, 1.0), &note, ink, 1.0);
        }

        // −10 −1 [amount / most] +1 +10
        let ry = sy + slider_h + note_h + 10.0;
        // bw: narrow (upright), the steps give the amount at least two of their widths
        let step_w = (bh * 1.25).min((r.w - 2.0 * pad - 4.0 * gap) / 6.0).floor();
        let mid_w = r.w - 2.0 * pad - 4.0 * step_w - 4.0 * gap;
        let mut sx = r.x + pad;
        let mut step = 0;
        let steps = [-self.big, -self.small, self.small, self.big];
        for (n, by) in steps.into_iter().enumerate() {
            let label = step_label(by);
            let label = label.as_str();
            if n == 2 {
                self.field(ui, Rect::new(sx, ry, mid_w, bh), ids.field);
                sx += mid_w + gap;
            }
            let on = if by < 0 { self.count > 1 } else { self.count < self.max };
            if glass::button_enabled(ui, ids.steps[n], Rect::new(sx, ry, step_w, bh), label, glass::Kind::Secondary, on) {
                step = by;
            }
            sx += step_w + gap;
        }
        self.step(step);

        // Cancel · Max · the verb
        let by = ry + bh + chip_h + pad;
        let bw = ((r.w - 2.0 * pad - 2.0 * gap) / 3.0).floor();
        let cancel = Rect::new(r.x + pad, by, bw, bh);
        let max = Rect::new(r.x + pad + bw + gap, by, bw, bh);
        let ok = Rect::new(r.x + r.w - pad - bw, by, bw, bh);
        let verb = format!("{} {}", look.verb, crate::helper::format::format_thousands(i64::from(self.count)));
        let label = |s: &'static str| if pad_mode { "" } else { s };
        if glass::button(ui, ids.cancel, cancel, label("Cancel"), glass::Kind::Secondary) {
            answer = Answer::Cancel;
        }
        if glass::button_enabled(ui, ids.max, max, label("Max"), glass::Kind::Secondary, self.count < self.max) {
            self.set(self.max);
        }
        // fx2 (rv2 F37): Drop (and the like) in red
        if glass::button(ui, ids.ok, ok, if pad_mode { "" } else { &verb }, glass::kind_for_verb(look.verb)) {
            answer = Answer::Confirm(self.count);
        }
        if pad_mode {
            pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::B, cancel, "Cancel", glass::INK, glass::BODY);
            pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::RT, max, "Max", glass::INK, glass::BODY);
            pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::A, ok, &verb, glass::WHITE, glass::BODY);
            let bar = Rect::new(r.x + pad, by + bh + 8.0, r.w - 2.0 * pad, glass_sheet::hint_row_h(ui));
            glass_sheet::hint_bar(ui, bar, &[(&[PadGlyph::Dpad], "Amount"), (&[PadGlyph::LT], "1")], 1);
        }
        self.armed = true;
        answer
    }

    /// The amount's field and "/ most" after it: the text follows the amount unless digits are being typed in it
    fn field(&mut self, ui: &mut UiFrame, r: Rect, id: WidgetId) {
        let focused = ui.focused() == Some(id);
        let shown = self.input.text.trim().parse::<i32>().ok();
        if shown != Some(self.count) && !(focused && self.input.text.is_empty()) {
            // a step, the slider, Max: the field shows it, picked (a digit typed next replaces it)
            self.input.text = self.count.to_string();
            self.input.cursor_pos = self.input.text.chars().count();
            self.input.selection_anchor = Some(0);
        } else if focused && !self.was_focused {
            self.input.selection_anchor = Some(0);
            self.input.cursor_pos = self.input.text.chars().count();
        }
        self.was_focused = focused;
        glass::field(ui, id, r, &mut self.input);
        let of = format!("/ {}", crate::helper::format::format_thousands(i64::from(self.max)));
        glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, glass::BODY), &of, glass::INK_FAINT, glass::BODY);
        if let Ok(n) = self.input.text.trim().parse::<i64>() {
            let n = n.clamp(1, i64::from(self.max)) as i32;
            if n != self.count {
                self.count = n;
                self.typed = true;
            }
            if self.input.text.trim() != n.to_string() {
                // no more than the most (and no 0): the field says so
                self.input.text = n.to_string();
                self.input.cursor_pos = self.input.text.chars().count();
                self.input.selection_anchor = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(f: impl FnOnce(&mut AmountKeys)) -> AmountKeys {
        let mut k = AmountKeys::default();
        f(&mut k);
        k
    }

    #[test]
    fn the_note_says_the_money_and_why_the_most_is_capped() {
        assert_eq!(price_note(5, 500), "5 × 500 z = 2,500 z");
        let mut a = Amount::new(1, 4).priced(1_200).capped_by(Some("Your zeny allows 4".into()));
        assert_eq!(a.note().as_deref(), Some("1 × 1,200 z = 1,200 z"));
        a.set(4);
        assert_eq!(a.note().as_deref(), Some("4 × 1,200 z = 4,800 z · Your zeny allows 4"));
        assert_eq!(Amount::new(1, 9).note(), None);
    }

    #[test]
    fn the_amount_stays_within_one_and_the_most() {
        let mut a = Amount::new(0, 30);
        assert_eq!(a.count(), 1);
        a.step(-10);
        assert_eq!(a.count(), 1);
        a.step(100);
        assert_eq!(a.count(), 30);
        let a = Amount::new(50, 0);
        assert_eq!((a.count(), a.max()), (1, 1));
        let mut a = Amount::new(20, 20);
        a.set_max(5);
        assert_eq!(a.count(), 5);
    }

    #[test]
    fn steps_by_one_and_ten_lt_one_rt_the_most() {
        let mut a = Amount::new(5, 40);
        a.keys(&keys(|k| k.more = true));
        assert_eq!(a.count(), 6);
        a.keys(&keys(|k| k.more10 = true));
        assert_eq!(a.count(), 16);
        a.keys(&keys(|k| k.less10 = true));
        a.keys(&keys(|k| k.less = true));
        assert_eq!(a.count(), 5);
        a.keys(&keys(|k| k.last = true));
        assert_eq!(a.count(), 40);
        a.keys(&keys(|k| k.first = true));
        assert_eq!(a.count(), 1);
    }

    #[test]
    fn typed_digits_replace_then_add_within_the_most() {
        let mut a = Amount::new(30, 30);
        a.type_digits("2");
        assert_eq!(a.count(), 2);
        a.type_digits("5");
        assert_eq!(a.count(), 25);
        a.type_digits("9");
        assert_eq!(a.count(), 30, "no more than the most");
        a.step(-1);
        a.type_digits("7");
        assert_eq!(a.count(), 7, "a step: the next digit starts again");
    }

    #[test]
    fn enter_answers_only_once_built() {
        let mut a = Amount::new(3, 9);
        assert_eq!(a.keys(&keys(|k| k.enter = true)), Answer::None, "the Enter that opened it");
        a.armed = true;
        assert_eq!(a.keys(&keys(|k| k.enter = true)), Answer::Confirm(3));
    }

    #[test]
    fn zeny_steps_by_thousands_and_takes_ten_digits() {
        let mut a = Amount::zeny(1, 2_000_000_000);
        a.keys(&keys(|k| k.more = true));
        assert_eq!(a.count(), 1_001);
        a.keys(&keys(|k| k.more10 = true));
        assert_eq!(a.count(), 101_001);
        a.type_digits("1999999999");
        assert_eq!(a.count(), 1_999_999_999);
        assert_eq!((step_label(-100_000), step_label(1_000), step_label(-10), step_label(1)), ("-100k".into(), "+1k".into(), "-10".into(), "+1".into()));
    }

    #[test]
    fn the_slider_spans_one_to_the_most() {
        let a = Amount::new(1, 101);
        assert_eq!(a.at_ratio(0.0), 1);
        assert_eq!(a.at_ratio(0.5), 51);
        assert_eq!(a.at_ratio(1.0), 101);
        assert_eq!(a.at_ratio(2.0), 101);
        assert_eq!(Amount::new(1, 1).at_ratio(0.7), 1);
    }
}
