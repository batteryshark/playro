//! kb: the controller's on-screen keyboard, in the glass look. It comes up whenever a text field takes the focus
//! while a controller is in use (touch keeps iOS's own keyboard); the client routes the controller's buttons to it
//! and types what it answers into the field, so a search filters as the letters go in.
//!
//! - Letters (with the digits on top), a symbols page and, for a digits-only field, a number pad.
//! - D-pad / left stick: move over the keys (wrapping round); up and down keep the column the cursor came from.
//! - A types the key; B deletes (closes on an empty field); X deletes; Y a space; LT Shift (once, caps, off); RT the
//!   symbols page; LB / RB move the caret; Menu is Done (Enter: the chat sends, a prompt answers).
//! - The key it was on stays for the next time (per page); Shift is off at each opening.
//!
//! The model ([`PadKeyboard`]) is plain data, tested here; [`draw`] draws it at the screen's foot (or its top when
//! the field is down there) with the field's text and caret, and a hint bar.

use crate::glass::{self, rgba};
use crate::glass_sheet;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// A key's job
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Shift,
    Backspace,
    Space,
    /// Letters to symbols and back
    Page,
    Done,
    Cancel,
}

/// The key pages
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Letters,
    Symbols,
    /// A digits-only field's number pad
    Digits,
}

/// Shift: off, for the next letter, or every letter
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shift {
    #[default]
    Off,
    Once,
    Caps,
}

/// What a press asks of the field
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Type(char),
    Backspace,
    CaretLeft,
    CaretRight,
    /// Enter, then the keyboard goes
    Done,
    /// The keyboard goes, the field keeps its text
    Close,
}

/// The controller's buttons as the keyboard reads them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    LB,
    RB,
    LT,
    RT,
    Start,
}

/// A row of keys: each with its width in key units (every row is ten units; the number pad's three)
type Row = &'static [(Key, f32)];

const fn c(ch: char) -> (Key, f32) {
    (Key::Char(ch), 1.0)
}

const LETTERS: [Row; 5] = [
    &[c('1'), c('2'), c('3'), c('4'), c('5'), c('6'), c('7'), c('8'), c('9'), c('0')],
    &[c('q'), c('w'), c('e'), c('r'), c('t'), c('y'), c('u'), c('i'), c('o'), c('p')],
    &[c('a'), c('s'), c('d'), c('f'), c('g'), c('h'), c('j'), c('k'), c('l'), c('-')],
    &[(Key::Shift, 1.5), c('z'), c('x'), c('c'), c('v'), c('b'), c('n'), c('m'), (Key::Backspace, 1.5)],
    &[(Key::Cancel, 1.5), (Key::Page, 1.5), (Key::Space, 4.0), c('.'), (Key::Done, 2.0)],
];

const SYMBOLS: [Row; 5] = [
    &[c('1'), c('2'), c('3'), c('4'), c('5'), c('6'), c('7'), c('8'), c('9'), c('0')],
    &[c('!'), c('@'), c('#'), c('$'), c('%'), c('&'), c('*'), c('('), c(')'), c('-')],
    &[c('_'), c('='), c('+'), c('['), c(']'), c(':'), c(';'), c('"'), c('\''), c('/')],
    &[c('?'), c(','), c('<'), c('>'), c('~'), c('^'), c('\\'), c('|'), (Key::Backspace, 2.0)],
    &[(Key::Cancel, 1.5), (Key::Page, 1.5), (Key::Space, 4.0), c('.'), (Key::Done, 2.0)],
];

const DIGITS: [Row; 4] = [
    &[c('1'), c('2'), c('3')],
    &[c('4'), c('5'), c('6')],
    &[c('7'), c('8'), c('9')],
    &[(Key::Backspace, 1.0), c('0'), (Key::Done, 1.0)],
];

/// Where the cursor starts on a page the first time: g (the letters' middle), 5 (the number pad's)
const START: [(usize, usize); 3] = [(2, 4), (1, 4), (1, 1)];

/// The keyboard's state: the page, the key the cursor is on, Shift. Kept between openings (the cursor's place)
#[derive(Clone, Debug)]
pub struct PadKeyboard {
    pub page: Page,
    pub row: usize,
    pub col: usize,
    /// The column's middle (in key units) the cursor keeps going up and down (the space bar spans several)
    anchor: f32,
    pub shift: Shift,
    /// Each page's last key (row, column)
    kept: [(usize, usize); 3],
}

impl Default for PadKeyboard {
    fn default() -> Self {
        let mut kb = Self { page: Page::Letters, row: 0, col: 0, anchor: 0.0, shift: Shift::Off, kept: START };
        kb.go_to(Page::Letters);
        kb
    }
}

fn page_index(page: Page) -> usize {
    match page {
        Page::Letters => 0,
        Page::Symbols => 1,
        Page::Digits => 2,
    }
}

/// A page's rows
pub fn rows(page: Page) -> &'static [Row] {
    match page {
        Page::Letters => &LETTERS,
        Page::Symbols => &SYMBOLS,
        Page::Digits => &DIGITS,
    }
}

/// Where each key of `row` starts and how wide it is, in key units
fn spans(row: Row) -> Vec<(f32, f32)> {
    let mut x = 0.0;
    row.iter()
        .map(|&(_, w)| {
            let s = (x, w);
            x += w;
            s
        })
        .collect()
}

impl PadKeyboard {
    /// Up for a field: the number pad for a digits-only one, else the letters (from the symbols too); Shift off;
    /// the cursor where it was last on that page
    pub fn open(&mut self, numeric: bool) {
        self.shift = Shift::Off;
        self.go_to(if numeric { Page::Digits } else { Page::Letters });
    }

    fn go_to(&mut self, page: Page) {
        self.page = page;
        let (row, col) = self.kept[page_index(page)];
        let rs = rows(page);
        self.row = row.min(rs.len() - 1);
        self.col = col.min(rs[self.row].len() - 1);
        self.set_anchor();
    }

    fn set_anchor(&mut self) {
        let (x, w) = spans(rows(self.page)[self.row])[self.col];
        self.anchor = x + w / 2.0;
    }

    fn keep(&mut self) {
        self.kept[page_index(self.page)] = (self.row, self.col);
    }

    /// The key under the cursor
    pub fn current(&self) -> Key {
        rows(self.page)[self.row][self.col].0
    }

    /// What `key` types with Shift as it is
    fn typed(&self, ch: char) -> char {
        if self.page == Page::Letters && self.shift != Shift::Off { ch.to_ascii_uppercase() } else { ch }
    }

    /// The label on `key` (Shift as it is)
    pub fn label(&self, key: Key) -> String {
        match key {
            Key::Char(ch) => self.typed(ch).to_string(),
            Key::Shift if self.shift == Shift::Caps => "CAPS".into(),
            Key::Shift => "Shift".into(),
            Key::Backspace => "Del".into(),
            Key::Space => "Space".into(),
            Key::Page if self.page == Page::Symbols => "ABC".into(),
            Key::Page => "#+=".into(),
            Key::Done => "Done".into(),
            Key::Cancel => "Cancel".into(),
        }
    }

    fn step(&mut self, dx: i32, dy: i32) {
        let rs = rows(self.page);
        if dx != 0 {
            let n = rs[self.row].len() as i32;
            self.col = (self.col as i32 + dx).rem_euclid(n) as usize;
            self.set_anchor();
        }
        if dy != 0 {
            self.row = (self.row as i32 + dy).rem_euclid(rs.len() as i32) as usize;
            // the key under the column kept (the nearest when none spans it)
            let spans = spans(rs[self.row]);
            self.col = spans
                .iter()
                .position(|&(x, w)| self.anchor >= x && self.anchor < x + w)
                .unwrap_or_else(|| {
                    spans
                        .iter()
                        .enumerate()
                        .min_by(|a, b| {
                            let d = |s: &(f32, f32)| (s.0 + s.1 / 2.0 - self.anchor).abs();
                            d(a.1).total_cmp(&d(b.1))
                        })
                        .map_or(0, |(i, _)| i)
                });
        }
        self.keep();
    }

    fn cycle_shift(&mut self) {
        self.shift = match self.shift {
            Shift::Off => Shift::Once,
            Shift::Once => Shift::Caps,
            Shift::Caps => Shift::Off,
        };
    }

    fn flip_page(&mut self) {
        self.keep();
        let to = if self.page == Page::Symbols { Page::Letters } else { Page::Symbols };
        self.go_to(to);
    }

    fn type_char(&mut self, ch: char) -> Edit {
        let out = self.typed(ch);
        if self.shift == Shift::Once && ch.is_ascii_alphabetic() {
            self.shift = Shift::Off;
        }
        Edit::Type(out)
    }

    /// A button pressed; `field_empty`: the field has no text (B closes then). What to do to the field
    pub fn press(&mut self, input: Input, field_empty: bool) -> Option<Edit> {
        let digits = self.page == Page::Digits;
        match input {
            Input::Up => self.step(0, -1),
            Input::Down => self.step(0, 1),
            Input::Left => self.step(-1, 0),
            Input::Right => self.step(1, 0),
            Input::A => {
                return match self.current() {
                    Key::Char(ch) => Some(self.type_char(ch)),
                    Key::Shift => {
                        self.cycle_shift();
                        None
                    }
                    Key::Backspace => Some(Edit::Backspace),
                    Key::Space => Some(Edit::Type(' ')),
                    Key::Page => {
                        self.flip_page();
                        None
                    }
                    Key::Done => Some(Edit::Done),
                    Key::Cancel => Some(Edit::Close),
                };
            }
            Input::B if field_empty => return Some(Edit::Close),
            Input::B | Input::X => return Some(Edit::Backspace),
            Input::Y if !digits => return Some(Edit::Type(' ')),
            Input::LT if self.page == Page::Letters => self.cycle_shift(),
            Input::RT if !digits => self.flip_page(),
            // the caret: a number's arrows step it in some prompts, so not on the number pad
            Input::LB if !digits => return Some(Edit::CaretLeft),
            Input::RB if !digits => return Some(Edit::CaretRight),
            Input::Start => return Some(Edit::Done),
            _ => {}
        }
        None
    }

    /// The hint bar's hints, most needed first
    pub fn hints(&self, field_empty: bool) -> Vec<(&'static [PadGlyph], &'static str)> {
        let back: (&'static [PadGlyph], &'static str) =
            if field_empty { (&[PadGlyph::B], "Cancel") } else { (&[PadGlyph::B, PadGlyph::X], "Delete") };
        let mut h = vec![(&[PadGlyph::A][..], "Type"), back];
        if self.page != Page::Digits {
            h.push((&[PadGlyph::Y], "Space"));
        }
        h.push((&[PadGlyph::Menu], "Done"));
        match self.page {
            Page::Letters => {
                h.push((&[PadGlyph::LT], "Shift"));
                h.push((&[PadGlyph::RT], "#+="));
            }
            Page::Symbols => h.push((&[PadGlyph::RT], "ABC")),
            Page::Digits => {}
        }
        if self.page != Page::Digits {
            h.push((&[PadGlyph::LB, PadGlyph::RB], "Cursor"));
        }
        h
    }
}

/// Where the keyboard goes on a `sw` x `sh` screen: at the foot, or at the top when `field` (the field typed into)
/// would be under it there and is clear of it at the top. The panel, its key size (w, h) and the gap between keys
pub fn layout(sw: f32, sh: f32, page: Page, field: Option<Rect>, hint_h: f32, line_h: f32) -> (Rect, (f32, f32), f32) {
    let n_rows = rows(page).len() as f32;
    let units = if page == Page::Digits { 3.0 } else { 10.0 };
    let gap = 4.0;
    let pad = 8.0;
    let preview_h = (line_h + 14.0).ceil();
    // at most a little over half the screen's height; keys between 24 and 44 tall
    let room = (sh * 0.55).floor() - preview_h - hint_h - pad * 2.0 - gap * 2.0;
    let key_h = ((room - gap * (n_rows - 1.0)) / n_rows).clamp(24.0, 44.0).floor();
    let max_w = if page == Page::Digits { 300.0 } else { 720.0 };
    let w = (sw - 16.0).min(max_w);
    let key_w = ((w - pad * 2.0 - gap * (units - 1.0)) / units).min(key_h * 1.9).floor();
    let w = (key_w * units + gap * (units - 1.0) + pad * 2.0).max(if page == Page::Digits { 220.0_f32.min(sw - 16.0) } else { 0.0 });
    let h = (pad + preview_h + gap * 2.0 + n_rows * key_h + (n_rows - 1.0) * gap + hint_h + pad).ceil();
    let x = ((sw - w) / 2.0).floor();
    let bottom = Rect::new(x, sh - h - 6.0, w, h);
    let top = Rect::new(x, 6.0, w, h);
    let r = match field {
        Some(f) if f.y + f.h > bottom.y && f.y > top.y + top.h + 4.0 => top,
        _ => bottom,
    };
    (r, (key_w, key_h), gap)
}

/// Draws the keyboard: the panel, the field's `text` with its caret (at `caret` characters; `password` text is
/// already stars), the keys with the cursor's lit, the hint bar. `field`: where the field is (the keyboard keeps
/// clear of it when it can)
pub fn draw(ui: &mut UiFrame, kb: &PadKeyboard, text: &str, caret: usize, field: Option<Rect>) {
    let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let empty = text.is_empty();
    let hints = kb.hints(empty);
    // the hint bar as wide as the panel can be
    let probe_w = (sw - 16.0).min(if kb.page == Page::Digits { 300.0 } else { 720.0 }) - 16.0;
    let hint_h = glass_sheet::hint_bar_h(ui, probe_w, &hints, 2);
    let (r, (key_w, key_h), gap) = layout(sw, sh, kb.page, field, hint_h, glass::line(ui, glass::BODY));
    glass::panel(ui, r, 16.0, 0.97);
    let pad = 8.0;
    // the field's text (the field itself may be under the keyboard)
    let preview = Rect::new(r.x + pad, r.y + pad, r.w - pad * 2.0, (glass::line(ui, glass::BODY) + 14.0).ceil());
    glass::face(ui, preview, 10.0);
    let before: String = text.chars().take(caret).collect();
    let room = preview.w - 24.0;
    let bw = glass::measure(ui, &before, glass::BODY);
    // the caret kept in view: the text slides left past the room
    let shift = (bw - room).max(0.0);
    let base = glass::baseline_in(ui, preview, glass::BODY);
    if empty {
        let hint = if kb.page == Page::Digits { "Type a number" } else { "Type…" };
        glass::text(ui, preview.x + 12.0, base, hint, glass::INK_FAINT, glass::BODY);
    } else {
        // the part that fits (from the slide on)
        let mut shown = String::new();
        let mut skipped = 0.0;
        let mut chars = text.chars().peekable();
        while let Some(&ch) = chars.peek() {
            let cw = glass::measure(ui, &ch.to_string(), glass::BODY);
            if skipped + cw > shift + 0.5 {
                break;
            }
            skipped += cw;
            chars.next();
        }
        for ch in chars {
            shown.push(ch);
            if glass::measure(ui, &shown, glass::BODY) > room {
                shown.pop();
                break;
            }
        }
        glass::text(ui, preview.x + 12.0, base, &shown, glass::INK, glass::BODY);
    }
    let blink = (ui.elapsed_secs * 2.0).fract() < 0.6;
    if blink {
        let cx = (preview.x + 12.0 + bw - shift).round();
        let lh = glass::line(ui, glass::BODY);
        glass::fill(ui, Rect::new(cx, preview.y + (preview.h - lh) / 2.0, 2.0, lh), rgba(40, 110, 236, 1.0));
    }
    // the keys
    let top = preview.y + preview.h + gap * 2.0;
    let units_w = |u: f32| u * key_w + (u - 1.0) * gap;
    let rs = rows(kb.page);
    let row_w = units_w(if kb.page == Page::Digits { 3.0 } else { 10.0 });
    let left = (r.x + (r.w - row_w) / 2.0).floor();
    for (ri, row) in rs.iter().enumerate() {
        let y = top + ri as f32 * (key_h + gap);
        let mut x = left;
        for (ci, &(key, w)) in row.iter().enumerate() {
            let kr = Rect::new(x, y, units_w(w), key_h);
            x += units_w(w) + gap;
            let picked = ri == kb.row && ci == kb.col;
            key_cap(ui, kr, kb, key, picked);
        }
    }
    // the hint bar
    let hints_r = Rect::new(r.x + pad, r.y + r.h - pad - hint_h, r.w - pad * 2.0, hint_h);
    glass_sheet::hint_bar(ui, hints_r, &hints, 2);
}

fn key_cap(ui: &mut UiFrame, r: Rect, kb: &PadKeyboard, key: Key, picked: bool) {
    let radius = (r.h * 0.22).floor();
    let lit = matches!(key, Key::Shift) && kb.shift != Shift::Off;
    if picked {
        glass::pad_focus(ui, r, radius);
    }
    let (top, bottom, ink) = match key {
        _ if picked => (glass::BLUE_TOP, glass::BLUE_BOTTOM, glass::WHITE),
        Key::Done => (glass::NAVY_TOP, glass::NAVY_BOTTOM, glass::WHITE),
        _ if lit => (rgba(255, 236, 170, 1.0), rgba(240, 210, 120, 1.0), glass::INK),
        Key::Char(_) | Key::Space => (glass::FACE_TOP, glass::FACE_BOTTOM, glass::INK),
        _ => (rgba(226, 232, 242, 0.97), rgba(204, 212, 228, 0.97), glass::INK),
    };
    glass::push(ui, glass::rounded(Rect::new(r.x, r.y + 1.5, r.w, r.h), radius, glass::SHADOW));
    glass::push(ui, glass::rounded_grad(r, radius, glass::GOLD_LIGHT, glass::GOLD));
    glass::push(ui, glass::rounded_grad(glass::inset(r, 1.0), radius - 1.0, top, bottom));
    let label = kb.label(key);
    let scale = if matches!(key, Key::Char(_)) { glass::BODY } else { 0.9 };
    let scale = glass::fit_scale(ui, &label, r.w - 6.0, scale);
    let w = glass::measure_bold(ui, &label, scale);
    glass::text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), glass::baseline_in(ui, r, scale), &label, ink, scale);
}

/// A small glass chip by a field that waits for the keyboard (a number the D-pad steps): "Ⓧ Number pad"
pub fn wait_chip(ui: &mut UiFrame, field: Rect, numeric: bool) {
    let label = if numeric { "Number pad" } else { "Keyboard" };
    let size = glass_sheet::HINT_GLYPH;
    let scale = glass_sheet::HINT_SCALE;
    let w = (pad_glyph::hint_width(ui, &[PadGlyph::X], size, label, scale) + 18.0).ceil();
    let h = (glass::line(ui, scale).max(size) + 8.0).ceil();
    let sh = ui.ctx.screen_height;
    let y = if field.y + field.h + h + 4.0 <= sh { field.y + field.h + 4.0 } else { field.y - h - 4.0 };
    let x = (field.x + field.w - w).max(4.0).min(ui.ctx.screen_width - w - 4.0);
    let r = Rect::new(x, y, w, h);
    glass::push(ui, glass::rounded(r, h / 2.0, rgba(255, 255, 255, 0.92)));
    pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::X], r.x + 9.0, r.y + h / 2.0, size, label, glass::INK, scale, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb() -> PadKeyboard {
        let mut kb = PadKeyboard::default();
        kb.open(false);
        kb
    }

    fn typed(kb: &mut PadKeyboard, presses: &[Input]) -> String {
        let mut text = String::new();
        for &p in presses {
            match kb.press(p, text.is_empty()) {
                Some(Edit::Type(ch)) => text.push(ch),
                Some(Edit::Backspace) => {
                    text.pop();
                }
                _ => {}
            }
        }
        text
    }

    #[test]
    fn it_opens_on_g_and_the_number_pad_on_5() {
        let mut kb = kb();
        assert_eq!(kb.current(), Key::Char('g'));
        kb.open(true);
        assert_eq!(kb.page, Page::Digits);
        assert_eq!(kb.current(), Key::Char('5'));
    }

    #[test]
    fn the_cursor_wraps_round_each_row_and_column() {
        let mut kb = kb();
        for _ in 0..4 {
            kb.press(Input::Left, true);
        }
        assert_eq!(kb.current(), Key::Char('a'));
        kb.press(Input::Left, true);
        assert_eq!(kb.current(), Key::Char('-'), "left off the row's start: its end");
        kb.press(Input::Right, true);
        assert_eq!(kb.current(), Key::Char('a'));
        kb.press(Input::Up, true);
        kb.press(Input::Up, true);
        assert_eq!(kb.current(), Key::Char('1'));
        kb.press(Input::Up, true);
        assert_eq!(kb.current(), Key::Cancel, "up off the top: the bottom row");
        kb.press(Input::Down, true);
        assert_eq!(kb.current(), Key::Char('1'));
    }

    #[test]
    fn up_and_down_keep_the_column_across_the_space_bar() {
        let mut kb = kb();
        // g (the column 4.5) down: v (z row: Shift 1.5, z..: v spans 4.5..5.5), then the space bar, then back up
        kb.press(Input::Down, true);
        assert_eq!(kb.current(), Key::Char('v'));
        kb.press(Input::Down, true);
        assert_eq!(kb.current(), Key::Space);
        kb.press(Input::Down, true);
        assert_eq!(kb.current(), Key::Char('5'), "the space bar to the top row: the same column");
        kb.press(Input::Down, true);
        kb.press(Input::Down, true);
        assert_eq!(kb.current(), Key::Char('g'));
        // a sideways step on the space bar moves the column
        kb.press(Input::Down, true);
        kb.press(Input::Down, true);
        kb.press(Input::Right, true);
        assert_eq!(kb.current(), Key::Char('.'));
        kb.press(Input::Up, true);
        assert_eq!(kb.current(), Key::Char('m'));
    }

    #[test]
    fn a_types_b_and_x_delete_y_spaces_shift_once_then_caps() {
        let mut kb = kb();
        // g, then h with Shift once, then i
        let text = typed(&mut kb, &[Input::A, Input::LT, Input::Right, Input::A, Input::A, Input::Y]);
        assert_eq!(text, "gHh ");
        assert_eq!(kb.shift, Shift::Off, "Shift once lasts one letter");
        let text = typed(&mut kb, &[Input::LT, Input::LT, Input::A, Input::A, Input::B, Input::A, Input::X]);
        assert_eq!(kb.shift, Shift::Caps);
        assert_eq!(text, "H");
        kb.press(Input::LT, true);
        assert_eq!(kb.shift, Shift::Off);
    }

    #[test]
    fn b_on_an_empty_field_closes_start_is_done_cancel_closes() {
        let mut kb = kb();
        assert_eq!(kb.press(Input::B, true), Some(Edit::Close));
        assert_eq!(kb.press(Input::B, false), Some(Edit::Backspace));
        assert_eq!(kb.press(Input::Start, false), Some(Edit::Done));
        // to Cancel: up off the top to the bottom row's space bar, then left twice
        for _ in 0..3 {
            kb.press(Input::Up, true);
        }
        assert_eq!(kb.current(), Key::Space);
        kb.press(Input::Left, true);
        kb.press(Input::Left, true);
        assert_eq!(kb.current(), Key::Cancel);
        assert_eq!(kb.press(Input::A, false), Some(Edit::Close));
        kb.press(Input::Left, true);
        assert_eq!(kb.current(), Key::Done);
        assert_eq!(kb.press(Input::A, false), Some(Edit::Done));
    }

    #[test]
    fn rt_flips_to_symbols_and_back_each_page_keeping_its_key() {
        let mut kb = kb();
        kb.press(Input::Right, true); // h
        kb.press(Input::RT, true);
        assert_eq!(kb.page, Page::Symbols);
        assert_eq!(kb.current(), Key::Char('%'), "the symbols start on their middle");
        assert_eq!(typed(&mut kb, &[Input::A]), "%");
        kb.press(Input::Down, true);
        kb.press(Input::RT, true);
        assert_eq!(kb.page, Page::Letters);
        assert_eq!(kb.current(), Key::Char('h'));
        kb.press(Input::RT, true);
        assert_eq!(kb.current(), Key::Char(']'));
        // the next opening: the letters, where they were
        kb.open(false);
        assert_eq!((kb.page, kb.current()), (Page::Letters, Key::Char('h')));
    }

    #[test]
    fn lb_rb_move_the_caret_but_not_on_the_number_pad() {
        let mut kb = kb();
        assert_eq!(kb.press(Input::LB, false), Some(Edit::CaretLeft));
        assert_eq!(kb.press(Input::RB, false), Some(Edit::CaretRight));
        kb.open(true);
        assert_eq!(kb.press(Input::LB, false), None);
        assert_eq!(kb.press(Input::Y, false), None);
        assert_eq!(kb.press(Input::RT, false), None);
        assert_eq!(kb.page, Page::Digits);
    }

    #[test]
    fn the_number_pad_types_digits_and_wraps() {
        let mut kb = kb();
        kb.open(true);
        let text = typed(&mut kb, &[Input::A, Input::Down, Input::Down, Input::A]);
        assert_eq!(text, "50");
        kb.press(Input::Down, false); // off the foot: the top row
        assert_eq!(kb.current(), Key::Char('2'));
        kb.press(Input::Left, false);
        kb.press(Input::Left, false);
        assert_eq!(kb.current(), Key::Char('3'));
        kb.press(Input::Up, false);
        assert_eq!(kb.current(), Key::Done);
        assert_eq!(kb.press(Input::A, false), Some(Edit::Done));
    }

    #[test]
    fn every_letters_row_is_ten_wide() {
        for page in [Page::Letters, Page::Symbols] {
            for row in rows(page) {
                let w: f32 = row.iter().map(|k| k.1).sum();
                assert!((w - 10.0).abs() < 1e-4, "{page:?} {row:?}");
            }
        }
        for row in rows(Page::Digits) {
            assert_eq!(row.len(), 3);
        }
    }

    #[test]
    fn the_keyboard_fits_the_screen_and_keeps_clear_of_the_field() {
        // phone landscape (about 870 x 400 units), upright (400 x 870), the split's game part
        for (sw, sh) in [(870.0, 400.0), (400.0, 870.0), (603.0, 583.0), (580.0, 550.0)] {
            for page in [Page::Letters, Page::Digits] {
                let (r, (kw, kh), _) = layout(sw, sh, page, None, 44.0, 18.0);
                assert!(r.x >= 0.0 && r.x + r.w <= sw && r.y >= 0.0 && r.y + r.h <= sh, "{sw}x{sh} {page:?} {r:?}");
                assert!(r.h <= sh * 0.6, "{sw}x{sh}: no more than about half the screen ({})", r.h);
                assert!(kh >= 24.0 && kw >= 24.0, "{sw}x{sh}: keys {kw}x{kh}");
                // a search at the top: the keyboard stays at the foot
                let (b, ..) = layout(sw, sh, page, Some(Rect::new(20.0, 40.0, 200.0, 30.0)), 44.0, 18.0);
                assert_eq!(b.y + b.h, sh - 6.0);
                // the chat's line at the foot: the keyboard goes up
                let (t, ..) = layout(sw, sh, page, Some(Rect::new(20.0, sh - 40.0, 200.0, 30.0)), 44.0, 18.0);
                assert_eq!(t.y, 6.0);
            }
        }
    }
}
