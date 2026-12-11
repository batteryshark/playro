//! The frame every menu screen shares: the veil over the world, the top line, the commands on the right,
//! the help line and key hints at the bottom, and the pieces screens build with (tabs, rows, keys).
use super::{CMD_BASE_ID, CRUMB_ID, HINT_BASE_ID, ROW_BASE_ID, TAB_BASE_ID};
use crate::hud::style;
use nostalre_ui::context::PhysicalKeyCode as KeyCode;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{Response, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use std::collections::HashSet;

/// The world's shade under the menu: the HUD's dark blue, nearly opaque
const VEIL: [f32; 4] = style::shade(0.84);
const TOP: f32 = 28.0;
const CMD_W: f32 = 300.0;
const CMD_GAP: f32 = 48.0;
const MAX_CMD_ROW: f32 = 34.0;
const SECTION_GAP: f32 = 20.0;
/// The text of a row, from its left: room for the caret
pub(super) const ROW_TEXT: f32 = 24.0;
/// A list row's height, the tabs' strip, an icon in a row, the gap between a screen's columns
pub(super) const ROW_H: f32 = 36.0;
pub(super) const TABS_H: f32 = 44.0;
pub(super) const ICON: f32 = 24.0;
pub(super) const COLUMN_GAP: f32 = 36.0;
/// An item not appraised yet, greyed
pub(super) const NOT_APPRAISED: [f32; 4] = [0.67, 0.67, 0.67, 1.0];
/// A handheld (Android): Escape is its Back button
pub(crate) const HANDHELD: bool = cfg!(target_os = "android");
const HINT_GAP: f32 = 18.0;
const CAP_GAP: f32 = 6.0;
const TAB_GAP: f32 = 26.0;

/// Where the frame's parts go on this screen
pub(super) struct Layout {
    margin: f32,
    rule_y: f32,
    cmd: Rect,
    footer_y: f32,
    /// What a screen may fill: left of the commands, between the top line and the footer
    pub content: Rect,
}

impl Layout {
    pub fn new(ui: &UiFrame) -> Self {
        let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let line = style::line(ui);
        let margin = (w * 0.05).clamp(16.0, 64.0).floor();
        let rule_y = TOP + line + 6.0;
        // iOS: room under the last rule for the footer's touch buttons (44 points)
        let footer_y = h - (TOP + line + 14.0).max(ui.touch_min() + 8.0);
        let top = rule_y + SECTION_GAP;
        let cmd = Rect::new(w - margin - CMD_W, top, CMD_W, footer_y - SECTION_GAP - top);
        let content = Rect::new(margin, top, (cmd.x - CMD_GAP - margin).max(0.0), cmd.h);
        Self {
            margin,
            rule_y,
            cmd,
            footer_y,
            content,
        }
    }
}

pub(super) fn veil(ui: &mut UiFrame) {
    // fy3 (rv4 C3): out to the screen's edges
    let screen = ui.ctx.full_rect();
    style::fill(ui, screen, VEIL);
}

/// "MENU", the screen's name after it, `info` on the right; true when "MENU" was clicked to go back
pub(super) fn top_line(ui: &mut UiFrame, l: &Layout, crumb: Option<&str>, info: &str) -> bool {
    let baseline = style::baseline(ui, TOP);
    let mut back = false;
    match crumb {
        Some(name) => {
            let menu_w = style::heading_width(ui, "Menu");
            let rect = Rect::new(l.margin, TOP, menu_w, style::line(ui));
            let resp = ui.interact(CRUMB_ID, rect);
            let color = if resp.hovered() {
                style::TEXT
            } else {
                style::DIM
            };
            style::heading_in(ui, l.margin, baseline, "Menu", color);
            let sep_x = l.margin + menu_w + 10.0;
            style::text(ui, sep_x, baseline, "»", style::DIM);
            style::heading(ui, sep_x + style::measure(ui, "»") + 10.0, baseline, name);
            back = resp.clicked();
        }
        None => style::heading(ui, l.margin, baseline, "Menu"),
    }
    let right = ui.ctx.screen_width - l.margin;
    style::text_right(ui, right, baseline, info, style::DIM);
    style::rule(ui, l.margin, l.rule_y, right - l.margin);
    back
}

/// The command column: `labels` (a name and its key), a gap before `first_system`; `picked` highlighted,
/// bold while its screen is open. Returns the one clicked
pub(super) fn commands(
    ui: &mut UiFrame,
    l: &Layout,
    labels: &[(&str, Option<&str>)],
    first_system: usize,
    picked: usize,
    screen_open: bool,
) -> Option<usize> {
    let line = style::line(ui);
    let gap = SECTION_GAP;
    let row_h = ((l.cmd.h - gap) / labels.len() as f32)
        .min(MAX_CMD_ROW)
        .floor();
    // iOS: rows too short for a finger in one column go in two, as tall as the column's height gives them (up to
    // 44 points), without the keyboard shortcuts
    let touch = ui.touch_min();
    let columns = if touch > row_h { 2 } else { 1 };
    let per_column = labels.len().div_ceil(columns);
    let row_h = if columns == 2 {
        (l.cmd.h / per_column as f32).min(touch.max(MAX_CMD_ROW)).floor()
    } else {
        row_h
    };
    let col_w = (l.cmd.w / columns as f32).floor();
    let mut y = l.cmd.y;
    let mut clicked = None;
    for (i, (label, key)) in labels.iter().enumerate() {
        let key = if columns == 2 { &None } else { key };
        if columns == 2 && i % per_column == 0 {
            y = l.cmd.y;
        }
        if columns == 1 && i == first_system {
            style::rule(ui, l.cmd.x, y + (gap * 0.5).floor(), l.cmd.w);
            y += gap;
        }
        let x0 = l.cmd.x + (i / per_column) as f32 * col_w * f32::from(columns == 2);
        let rect = Rect::new(x0, y, col_w, row_h);
        let resp = ui.interact(WidgetId(CMD_BASE_ID + i as u32), rect);
        if i == picked {
            style::highlight(ui, rect);
        }
        let baseline = style::baseline(ui, y + ((row_h - line) / 2.0).floor());
        let x = rect.x + ROW_TEXT;
        if i == picked && screen_open {
            style::text_bold(ui, x, baseline, label, style::TEXT);
        } else {
            let color = if i == picked || resp.hovered() {
                style::TEXT
            } else {
                style::DIM
            };
            style::text(ui, x, baseline, label, color);
        }
        if let Some(key) = key {
            let w = ui.atlas.measure_text(key);
            style::outlined(ui, rect.x + rect.w - 8.0 - w, baseline, key, style::DIM);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
        y += row_h;
    }
    clicked
}

/// The keys a screen reads, or the same press from a hint tapped on a touch screen
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Keys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    pub back: bool,
    /// Delete or Backspace: take off, drop, the second action
    pub remove: bool,
    /// S: onto the skill bar
    pub to_bar: bool,
    pub next_tab: bool,
    pub prev_tab: bool,
    /// kg: the kind's sub-filters (Equip's slots): Period / Comma (a controller's View held + RT / LT)
    pub next_sub: bool,
    pub prev_sub: bool,
    /// d19: a controller's LB / RB: the menu's screens (its tabs across the top)
    pub next_screen: bool,
    pub prev_screen: bool,
    /// d26: C (a controller's R3): the gear comparison on or off
    pub compare: bool,
    /// d28: J (a controller's L3): the picked item marked junk or not
    pub junk: bool,
    /// ts: U (a controller's R3, which is C on the menu's other screens): the picked skill used
    pub use_skill: bool,
    /// fx2 (rv2 F1): Space (a controller's Start while points are staged): the staged points confirmed
    pub confirm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    Enter,
    Back,
    Remove,
    ToBar,
    /// iOS: the footer's Close button, out of the menu at once
    Close,
    /// ts: the picked skill used, as its hotbar slot would (U; a controller's R3)
    Use,
    /// fx2 (rv2 F6): an Etc item's junk mark (J; a controller's L3), its full-size action where there is no Use
    Junk,
    /// fx2 (rv2 F1): the staged points confirmed (Space; a controller's Start)
    Confirm,
}

impl Keys {
    /// The menu owns the keyboard while it is open, so it reads the keys as they came
    pub fn read(ui: &UiFrame) -> Self {
        let c = &ui.ctx;
        let pressed = |code| c.pressed_codes.contains(&code);
        Self {
            up: c.key_up,
            down: c.key_down,
            left: c.key_left,
            right: c.key_right,
            enter: c.key_enter,
            back: false,
            remove: c.key_delete || c.key_backspace,
            // not Alt+S, the skill tree's window key
            to_bar: pressed(KeyCode::KeyS) && !c.alt_pressed && !c.ctrl_pressed,
            next_tab: pressed(KeyCode::PageDown) || (c.key_tab && !c.shift_pressed),
            prev_tab: pressed(KeyCode::PageUp) || (c.key_tab && c.shift_pressed),
            next_sub: pressed(KeyCode::Period),
            prev_sub: pressed(KeyCode::Comma),
            next_screen: pressed(KeyCode::BracketRight),
            prev_screen: pressed(KeyCode::BracketLeft),
            compare: pressed(KeyCode::KeyC) && !c.alt_pressed && !c.ctrl_pressed,
            junk: pressed(KeyCode::KeyJ) && !c.alt_pressed && !c.ctrl_pressed,
            use_skill: pressed(KeyCode::KeyU) && !c.alt_pressed && !c.ctrl_pressed,
            confirm: pressed(KeyCode::Space),
        }
    }

    pub fn press(&mut self, key: Key) {
        match key {
            Key::Enter => self.enter = true,
            Key::Back => self.back = true,
            Key::Remove => self.remove = true,
            Key::ToBar => self.to_bar = true,
            Key::Close => self.back = true,
            Key::Use => self.use_skill = true,
            Key::Junk => self.junk = true,
            Key::Confirm => self.confirm = true,
        }
    }
}

/// A key and what it does, at the bottom right; one with a `key` can be tapped
#[derive(Debug, Clone, Copy)]
pub(super) struct Hint {
    pub cap: &'static str,
    /// The controller's name for a hint that is not a key: the D-pad, the shoulders
    pad: &'static str,
    pub label: &'static str,
    pub key: Option<Key>,
}

impl Hint {
    pub const MOVE: Hint = Hint::shown("Arrows", "D-pad", "choose");
    pub const TABS: Hint = Hint::shown("PgUp PgDn", "LT RT", "tab");
    pub const MOVE_CHANGE: Hint = Hint::shown("Arrows", "D-pad", "choose, change");
    pub const PAGES: Hint = Hint::shown("PgUp PgDn", "LT RT", "page");
    pub const OPEN: Hint = Hint::tap("Enter", "open", Key::Enter);
    pub const CLOSE: Hint = Hint::tap("Esc", "close", Key::Back);
    pub const BACK: Hint = Hint::tap("Esc", "back", Key::Back);
    pub const ENTER_YES: Hint = Hint::tap("Enter", "yes", Key::Enter);
    pub const ESC_NO: Hint = Hint::tap("Esc", "no", Key::Back);
    pub const TO_BAR: Hint = Hint::tap("S", "to bar", Key::ToBar);
    pub const CANCEL: Hint = Hint::tap("Esc", "cancel", Key::Back);
    /// ts: the picked skill used from the menu
    pub const USE: Hint = Hint::tap("U", "use", Key::Use);

    const fn shown(cap: &'static str, pad: &'static str, label: &'static str) -> Self {
        Self {
            cap,
            pad,
            label,
            key: None,
        }
    }

    pub const fn tap(cap: &'static str, label: &'static str, key: Key) -> Self {
        Self {
            cap,
            pad: "",
            label,
            key: Some(key),
        }
    }

    /// The cap as the player's hands know it: the controller's button after a pad press (`gamepad.rs`
    /// `menu_press`), Android's Back for Escape
    fn cap(&self, ui: &UiFrame) -> &'static str {
        match (ui.ctx.pad_labels, self.key) {
            (true, Some(Key::Enter)) => "A",
            (true, Some(Key::Back)) => "B",
            (true, Some(Key::Remove)) => "Y",
            (true, Some(Key::ToBar)) => "X",
            (true, Some(Key::Use)) => "R3",
            (true, Some(Key::Junk)) => "L3",
            (true, Some(Key::Confirm)) => "Start",
            (true, None) => self.pad,
            (false, Some(Key::Back)) => back_key(),
            _ => self.cap,
        }
    }
}

/// What the device calls Escape (iOS has no key for it: the hint itself is tapped)
fn back_key() -> &'static str {
    if HANDHELD || nostalre_resources::platform::handheld() { "Back" } else { "Esc" }
}

/// iOS: the hints a finger can use, as buttons of 44 points (their labels: "back", "use", "drop"...) and Close;
/// the keyboard's own hints (arrows) left out. Returns the one tapped.
fn touch_footer(ui: &mut UiFrame, l: &Layout, help: &str, hints: &[Hint]) -> Option<Key> {
    let right = ui.ctx.screen_width - l.margin;
    style::rule(ui, l.margin, l.footer_y, right - l.margin);
    let h = ui.touch_min();
    let top = l.footer_y + 4.0;
    let line = style::line(ui);
    let baseline = style::baseline(ui, top + ((h - line) / 2.0).floor());
    let mut x = right;
    let mut tapped = None;
    let buttons = std::iter::once((usize::MAX, "Close", Key::Close))
        .chain(hints.iter().enumerate().rev().filter_map(|(i, hint)| {
            // the home screen's "close" is the Close button already
            let close = hint.key == Some(Key::Back) && hint.label == "close";
            hint.key.filter(|_| !close).map(|k| (i, hint.label, k))
        }));
    for (i, label, key) in buttons {
        let w = (style::measure(ui, label) + 2.0 * 18.0).max(h * 1.6);
        x -= w;
        let rect = Rect::new(x, top, w, h);
        let id = WidgetId(HINT_BASE_ID + if i == usize::MAX { 63 } else { i as u32 });
        let tap = ui.interact(id, rect).clicked();
        style::pill_button(ui, rect);
        style::text_centered(ui, x + w / 2.0, baseline, label, style::TEXT);
        if tap {
            tapped = Some(key);
        }
        x -= HINT_GAP;
    }
    let help = style::fit(ui, help, (x - l.margin - HINT_GAP).max(0.0));
    style::text(ui, l.margin, baseline, &help, style::TEXT);
    tapped
}

/// The help line and the hints under the last rule; returns the key of a hint tapped
pub(super) fn footer(ui: &mut UiFrame, l: &Layout, help: &str, hints: &[Hint]) -> Option<Key> {
    if ui.touch_min() > 0.0 {
        return touch_footer(ui, l, help, hints);
    }
    let right = ui.ctx.screen_width - l.margin;
    style::rule(ui, l.margin, l.footer_y, right - l.margin);
    let top = l.footer_y + 14.0;
    let baseline = style::baseline(ui, top);
    let mut x = right;
    let mut tapped = None;
    for (i, hint) in hints.iter().enumerate().rev() {
        let label_w = style::measure(ui, hint.label);
        let cap = hint.cap(ui);
        let cap_w = style::key_cap_width(ui, cap);
        let w = cap_w + CAP_GAP + label_w;
        x -= w;
        style::key_cap(ui, x, top, cap);
        style::text(ui, x + cap_w + CAP_GAP, baseline, hint.label, style::DIM);
        if let Some(key) = hint.key {
            let rect = Rect::new(x, top, w, style::line(ui));
            if ui
                .interact(WidgetId(HINT_BASE_ID + i as u32), rect)
                .clicked()
            {
                tapped = Some(key);
            }
        }
        x -= HINT_GAP;
    }
    let help = style::fit(ui, help, (x - l.margin - HINT_GAP).max(0.0));
    style::text(ui, l.margin, baseline, &help, style::TEXT);
    tapped
}

/// A row of tabs at `top`, `active` underlined; returns the one clicked
pub(super) fn tabs(
    ui: &mut UiFrame,
    x: f32,
    top: f32,
    labels: &[&str],
    active: usize,
) -> Option<usize> {
    let line = style::line(ui);
    let baseline = style::baseline(ui, top);
    let mut tx = x;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let w = style::measure_bold(ui, label);
        let rect = Rect::new(tx, top, w, line + 6.0);
        let resp = ui.interact(WidgetId(TAB_BASE_ID + i as u32), rect);
        if i == active {
            style::text_bold(ui, tx, baseline, label, style::TEXT);
            style::underline_accent(ui, Rect::new(tx, top, w, line + 5.0));
        } else {
            let color = if resp.hovered() {
                style::TEXT
            } else {
                style::DIM
            };
            style::text(ui, tx, baseline, label, color);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
        tx += w + TAB_GAP;
    }
    clicked
}

/// The tab after or before `active` for the tab keys, else the one clicked
pub(super) fn switch_tab(
    keys: &Keys,
    active: usize,
    count: usize,
    clicked: Option<usize>,
) -> usize {
    if count == 0 {
        return 0;
    }
    if let Some(i) = clicked {
        i
    } else if keys.next_tab {
        (active + 1) % count
    } else if keys.prev_tab {
        (active + count - 1) % count
    } else {
        active
    }
}

/// A list row, highlighted when picked
pub(super) fn row(ui: &mut UiFrame, id: WidgetId, rect: Rect, picked: bool) -> Response {
    let resp = ui.interact(id, rect);
    if picked {
        style::highlight(ui, rect);
    }
    resp
}

/// The baseline of one line of text in the middle of `rect`
pub(super) fn row_baseline(ui: &UiFrame, rect: Rect) -> f32 {
    style::baseline(ui, rect.y + ((rect.h - style::line(ui)) / 2.0).floor())
}

/// A list of names from `area`'s top, `w` wide, the arrows moving `picked`; the one Enter or a tap opens
pub(super) fn list(
    ui: &mut UiFrame,
    area: Rect,
    w: f32,
    names: &[&str],
    picked: &mut usize,
    keys: &Keys,
) -> Option<usize> {
    *picked = step(keys, *picked, names.len());
    let mut open = keys.enter.then_some(*picked);
    for (i, name) in names.iter().enumerate() {
        let rect = Rect::new(area.x, area.y + i as f32 * ROW_H, w.min(area.w), ROW_H);
        let resp = row(ui, WidgetId(ROW_BASE_ID + i as u32), rect, i == *picked);
        let baseline = row_baseline(ui, rect);
        style::text(ui, rect.x + ROW_TEXT, baseline, name, style::TEXT);
        if resp.clicked() {
            *picked = i;
            open = Some(i);
        }
    }
    open
}

/// A texture drawn over `r`, tinted
pub(super) fn image(ui: &mut UiFrame, r: Rect, path: String, tint: [f32; 4]) {
    let (v, i) = draw::quad_vertices(r.x, r.y, r.w, r.h, tint);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::Named(path.into()),
    });
}

/// The wheel over `area`: 1 a row down, -1 up, 0 for none
fn wheel_step(ui: &mut UiFrame, area: Rect) -> isize {
    let wheel = ui.take_scroll(area);
    if wheel > 0.0 {
        -1
    } else if wheel < 0.0 {
        1
    } else {
        0
    }
}

/// A block of wrapped text the wheel scrolls; wrapped once per text (`key`) and width, not every frame
#[derive(Default)]
pub(super) struct ScrolledText {
    key: Option<(u64, u32)>,
    rows: Vec<String>,
    offset: usize,
}

impl ScrolledText {
    /// Draws the rows of `text` that fit `area`, the last one cut with "..." while more follow; `text` is only
    /// built when `key` or the width changes
    pub fn build(&mut self, ui: &mut UiFrame, key: u64, area: Rect, text: impl FnOnce() -> String) {
        let width = area.w.round() as u32;
        if self.key != Some((key, width)) {
            self.key = Some((key, width));
            self.rows = style::wrap(ui, &text(), area.w);
            self.offset = 0;
        }
        let line = style::line(ui);
        let visible = (area.h / line).floor().max(0.0) as usize;
        let max = self.rows.len().saturating_sub(visible);
        let moved = self.offset as isize + wheel_step(ui, area);
        self.offset = (moved.max(0) as usize).min(max);
        let more = self.offset < max;
        for (i, row) in self.rows.iter().skip(self.offset).take(visible).enumerate() {
            let baseline = style::baseline(ui, area.y + i as f32 * line);
            if more && i + 1 == visible {
                let cut = format!("{}...", row.trim_end());
                style::text(ui, area.x, baseline, &cut, style::DIM);
            } else {
                style::text(ui, area.x, baseline, row, style::DIM);
            }
        }
    }
}

/// The first row a list of `len` shows, `visible` at a time: the wheel over `area` moves it, and after a key
/// moved `picked` (`follow`) it keeps that row in sight
pub(super) fn scroll(
    ui: &mut UiFrame,
    area: Rect,
    offset: &mut usize,
    picked: usize,
    len: usize,
    visible: usize,
    follow: bool,
) {
    let max = len.saturating_sub(visible);
    *offset = (*offset as isize + wheel_step(ui, area)).max(0) as usize;
    if follow && picked < *offset {
        *offset = picked;
    } else if follow && visible > 0 && picked >= *offset + visible {
        *offset = picked + 1 - visible;
    }
    *offset = (*offset).min(max);
}

/// The picked index after the up and down keys, wrapping
pub(super) fn step(keys: &Keys, picked: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let picked = picked.min(len - 1);
    if keys.up {
        picked.checked_sub(1).unwrap_or(len - 1)
    } else if keys.down {
        (picked + 1) % len
    } else {
        picked
    }
}

/// Art a screen draws that may not be loaded yet (an item's picture): asked for once, loaded by the client
#[derive(Default)]
pub(super) struct Textures {
    asked: HashSet<String>,
    wanted: Vec<String>,
}

impl Textures {
    pub fn want(&mut self, path: &str) {
        if !self.asked.contains(path) {
            self.asked.insert(path.to_string());
            self.wanted.push(path.to_string());
        }
    }

    pub fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }
}

/// A section heading with its rule, `w` wide; returns the y under it
pub(super) fn section(ui: &mut UiFrame, x: f32, top: f32, w: f32, heading: &str) -> f32 {
    style::heading_rule(ui, x, top, w, heading);
    top + style::line(ui) + 8.0
}

// --- iOS: the menu in the glass look (design/concepts-v1): one sheet over the dimmed world, the screens down a
// rail on its left, the ✕ (the footer's Close, 6393) on its corner; each screen's actions as big buttons in it

/// The menu drawn as a glass sheet with touch-sized controls (iOS)
pub(super) fn glass() -> bool {
    nostalre_resources::platform::handheld()
}

/// Where the sheet's parts go on this screen
#[derive(Debug, Clone, Copy)]
pub(super) struct Sheet {
    pub rect: Rect,
    pub close: Rect,
    /// The screens' rail, down the left (pI-3: upright, across the top in rows of `rail_cols`)
    pub rail: Rect,
    /// What a screen may fill
    pub content: Rect,
    /// A control's least size (44 points)
    pub touch: f32,
    pub gap: f32,
    /// pI-3: an upright phone (the DS split's portrait): the sheet fills the screen, the rail runs across the top and
    /// each screen stacks its side pane under its list
    pub narrow: bool,
    /// pI-3: the rail's entries per row when it runs across (0 down the left)
    pub rail_cols: usize,
    /// ul (X2): a controller's hint row along the sheet's foot, under the content (hb's look; 0 tall on touch)
    pub hints: Rect,
}

/// pI-3: a screen taller than it is wide (an upright phone) gets the narrow menu
pub(crate) fn narrow_screen(w: f32, h: f32) -> bool {
    h > w * 1.15
}

/// pI-3: the side margin of a glass sheet: in landscape clear of the rounded corners and the camera at the left or
/// right; upright those are at the top and bottom (the insets), so only the ✕'s overhang and a little air
pub(crate) fn sheet_side(touch: f32, narrow: bool) -> f32 {
    let overhang = (touch * 0.25).ceil();
    if narrow { overhang + 10.0 } else { (touch * 0.9).max(16.0) + overhang }
}

/// The sheet's measures that are text: the header's height, the rail's widest label
#[derive(Debug, Clone, Copy)]
pub(crate) struct SheetText {
    pub header: f32,
    pub rail_label: f32,
}

/// pI-3: the rail's entries per row across a narrow sheet `w` wide: as many as fit at `min_w` each, the rows then
/// evened out (6 entries: 3 and 3, not 4 and 2)
pub(super) fn rail_columns(n: usize, w: f32, min_w: f32, gap: f32) -> usize {
    let n = n.max(1);
    let fit = (((w + gap) / (min_w + gap)).floor() as usize).clamp(1, n);
    let rows = n.div_ceil(fit);
    n.div_ceil(rows)
}

impl Sheet {
    pub fn new(ui: &UiFrame) -> Self {
        let text = SheetText {
            header: crate::glass::header_height(ui),
            rail_label: crate::glass::measure_bold(ui, "Equipment", crate::glass::BODY),
        };
        let entries = 1 + super::glass_menu::RAIL_LEN;
        // ux (X9): in landscape the screens are tabs across the header, touch or controller: no rail
        // mh: upright touch too (its rows across the top took four rows of the sheet with eight tabs): the header's
        // row scrolls instead, the home's tiles get the room
        let mut s = Self::layout(ui.ctx.screen_width, ui.ctx.screen_height, ui.touch_min(), text, true, entries);
        if ui.ctx.pad_labels {
            s.reserve_hints(crate::glass_sheet::hint_row_h(ui));
        }
        s
    }

    /// ul (X2): the controller's hint row (`row_h` tall) taken from the content's foot, with a rule's room over it
    pub fn reserve_hints(&mut self, row_h: f32) {
        let y = (self.rect.y + self.rect.h - 8.0 - row_h).floor();
        self.hints = Rect::new(self.content.x, y, self.content.w, row_h);
        self.content.h = (y - 10.0 - self.content.y).max(0.0);
    }

    /// The sheet on a screen `sw` × `sh` with `touch` as the least tap, `entries` on the rail (no rail with a
    /// controller: its screens are tabs across the header)
    pub fn layout(sw: f32, sh: f32, touch: f32, text: SheetText, pad_mode: bool, entries: usize) -> Self {
        use crate::glass;
        let touch = touch.max(44.0).ceil();
        let overhang = (touch * 0.25).ceil();
        let narrow = narrow_screen(sw, sh);
        // clear of the phone's rounded corners and its camera on the left or right in landscape
        let side = sheet_side(touch, narrow);
        let w = (sw - 2.0 * side).min(1180.0).max(320.0).floor();
        // pI-3: upright the sheet takes the screen's height (the 640 cap is a landscape one)
        let max_h = if narrow { f32::MAX } else { 640.0 };
        let h = (sh - 16.0 - 2.0 * overhang).min(max_h).max(240.0).floor();
        let rect = glass::centred(sw / 2.0, sh / 2.0, w, h);
        let close = glass::close_rect(rect, touch);
        let pad = 14.0;
        let gap = 12.0;
        let top = rect.y + text.header + 1.5 + pad;
        let bottom = rect.y + rect.h - pad;
        let rail_w = (text.rail_label + 48.0).max(touch * 2.4).ceil();
        if narrow {
            // the rail across the top, in rows; the content under it the sheet's width
            let across = rect.w - 2.0 * pad;
            let row_gap = 6.0;
            let (rail, rail_cols) = if pad_mode {
                (Rect::new(rect.x + pad, top, across, 0.0), 0)
            } else {
                let cols = rail_columns(entries, across, (text.rail_label + 28.0).ceil(), row_gap);
                let rows = entries.max(1).div_ceil(cols) as f32;
                (Rect::new(rect.x + pad, top, across, rows * touch + (rows - 1.0) * row_gap), cols)
            };
            let cy = if pad_mode { top } else { rail.y + rail.h + gap };
            let content = Rect::new(rect.x + pad, cy, across, (bottom - cy).max(0.0));
            return Self { rect, close, rail, content, touch, gap, narrow, rail_cols, hints: Rect::new(content.x, bottom, content.w, 0.0) };
        }
        // d19: with a controller the screens are tabs across the header: no rail, the content takes its room
        let rail = Rect::new(rect.x + pad, top, if pad_mode { 0.0 } else { rail_w }, bottom - top);
        let cx = if pad_mode { rect.x + pad + 4.0 } else { rail.x + rail.w + gap + 4.0 };
        let content = Rect::new(cx, top, rect.x + rect.w - pad - cx, bottom - top);
        Self { rect, close, rail, content, touch, gap, narrow, rail_cols: 0, hints: Rect::new(content.x, bottom, content.w, 0.0) }
    }

    /// A control's height: 44 points
    pub fn row(&self) -> f32 {
        self.touch
    }

    /// pI-3: a screen's list and its side pane. In landscape the pane is on the right, `share` of the width within
    /// `min`..`max` (as each screen had it); upright it goes under the list, `tall` of the height, the list the
    /// sheet's width above it. Returns (list, pane)
    pub fn split(&self, area: Rect, share: f32, min: f32, max: f32, tall: f32) -> (Rect, Rect) {
        split_pane(area, self.narrow, self.gap, (share, min, max), tall)
    }
}

/// [`Sheet::split`] on its own (tests)
pub(super) fn split_pane(area: Rect, narrow: bool, gap: f32, (share, min, max): (f32, f32, f32), tall: f32) -> (Rect, Rect) {
    if narrow {
        let pane_h = (area.h * tall).floor();
        let pane = Rect::new(area.x, area.y + area.h - pane_h, area.w, pane_h);
        let list = Rect::new(area.x, area.y, area.w, (pane.y - gap - area.y).max(0.0));
        (list, pane)
    } else {
        let pane_w = (area.w * share).clamp(min, max).floor();
        let pane = Rect::new(area.x + area.w - pane_w, area.y, pane_w, area.h);
        let list = Rect::new(area.x, area.y, pane.x - gap - 4.0 - area.x, area.h);
        (list, pane)
    }
}

/// pI-3: upright touch: the screens as glass rows across the top, `rail_cols` to a row, the open one gold-lit
/// and bold; returns the one tapped (ux: in landscape, and with a controller, they are tabs across the header)
pub(super) fn rail(ui: &mut UiFrame, s: &Sheet, entries: &[(WidgetId, &str, bool)]) -> Option<usize> {
    use crate::glass;
    let mut tapped = None;
    for (i, &(id, label, picked)) in entries.iter().enumerate() {
        let r = rail_entry(s, i, entries.len());
        let resp = ui.interact(id, r);
        let held = resp.hovered() && ui.ctx.mouse_down;
        glass::row(ui, r, picked || held);
        if picked {
            // a gold mark at the row's left
            glass::push(ui, glass::rounded(Rect::new(r.x + 6.0, r.y + 10.0, 4.0, r.h - 20.0), 2.0, glass::GOLD));
        }
        let label = glass::fit_bold(ui, label, r.w - 28.0, glass::BODY);
        let baseline = glass::baseline_in(ui, r, glass::BODY);
        if picked {
            glass::text_bold(ui, r.x + 18.0, baseline, &label, glass::INK, glass::BODY);
        } else {
            glass::text(ui, r.x + 18.0, baseline, &label, glass::INK_SOFT, glass::BODY);
        }
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    tapped
}

/// Entry `i` of `n` on the rail, down the left or across the top
pub(super) fn rail_entry(s: &Sheet, i: usize, n: usize) -> Rect {
    let count = n.max(1) as f32;
    let gap = 6.0;
    let h = ((s.rail.h - gap * (count - 1.0)) / count).min(s.touch + 6.0).floor().max(s.touch.min(s.rail.h / count));
    rail_rect(s, i, n).unwrap_or(Rect::new(s.rail.x, s.rail.y + i as f32 * (h + gap), s.rail.w, h))
}

/// pI-3: entry `i` of `n` on a rail across the top (rows of `rail_cols`, a short last row as wide as the others);
/// None on a rail down the left
pub(super) fn rail_rect(s: &Sheet, i: usize, n: usize) -> Option<Rect> {
    if s.rail_cols == 0 || n == 0 {
        return None;
    }
    let gap = 6.0;
    let cols = s.rail_cols;
    let rows = n.div_ceil(cols);
    let w = ((s.rail.w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let h = ((s.rail.h - gap * (rows as f32 - 1.0)) / rows as f32).floor();
    let (row, col) = (i / cols, i % cols);
    Some(Rect::new(s.rail.x + col as f32 * (w + gap), s.rail.y + row as f32 * (h + gap), w, h))
}

/// A hint as a button says it: "use" → "Use"
fn button_label(label: &str) -> String {
    let label = match label {
        "learn" => "level up",
        "empty slot" => "empty",
        // s111: beside Identify and Drop (three to a pane)
        "identify all" => "all",
        other => other,
    };
    let mut c = label.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The hints a finger can use, as big glass buttons side by side in `r` (the keyboard's own hints, Back and the
/// home screen's Close left out: the rail and the ✕ do those); Enter's the blue one. Returns the key of the one
/// tapped. Their ids are the footer's (6330 on)
pub(super) fn glass_actions(ui: &mut UiFrame, r: Rect, hints: &[Hint]) -> Option<Key> {
    use crate::glass;
    let shown: Vec<(usize, &Hint)> = hints
        .iter()
        .enumerate()
        .filter(|(_, h)| h.key.is_some() && !(h.key == Some(Key::Back) && matches!(h.label, "back" | "close")))
        .collect();
    if shown.is_empty() {
        return None;
    }
    let gap = 10.0;
    let n = shown.len() as f32;
    let w = ((r.w - gap * (n - 1.0)) / n).floor();
    let mut tapped = None;
    for (slot, (i, hint)) in shown.iter().enumerate() {
        let b = Rect::new(r.x + slot as f32 * (w + gap), r.y, w, r.h);
        // ts: Use is the blue one where there is no Enter (a skill with no point to put in)
        // fx2 (rv2 F20): Skills' "add level" only stages (Confirm is the blue one), so Use stays the primary there
        let enter_primary = |h: &Hint| h.key == Some(Key::Enter) && h.label != "add level";
        let primary = enter_primary(hint)
            || (hint.key == Some(Key::Use) && !hints.iter().any(enter_primary));
        let kind = if primary { glass::Kind::Primary } else { glass::Kind::Secondary };
        // d19: a controller's button on it (A, Y, X, B), as menu_press maps them
        let glyph = ui.ctx.pad_labels.then(|| pad_glyph_of(hint.key)).flatten();
        let label = button_label(hint.label);
        // s111: a label a step or two smaller before it would be cut ("Identify" in a third of the pane)
        let scale = glass::fit_scale(ui, &label, b.w - 16.0, if b.h >= 44.0 { glass::TITLE } else { 1.0 });
        if glass::button_scaled(ui, WidgetId(HINT_BASE_ID + *i as u32), b, if glyph.is_some() { "" } else { &label }, kind, true, scale) {
            tapped = hint.key;
        }
        if let Some(g) = glyph {
            let ink = if kind == glass::Kind::Primary { glass::WHITE } else { glass::INK };
            crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, g, b, &label, ink, glass::BODY);
        }
    }
    tapped
}

/// d19: the controller button a hint's key is (gamepad.rs `menu_press`)
pub(super) fn pad_glyph_of(key: Option<Key>) -> Option<crate::pad_glyph::PadGlyph> {
    use crate::pad_glyph::PadGlyph;
    Some(match key? {
        Key::Enter => PadGlyph::A,
        Key::Back | Key::Close => PadGlyph::B,
        Key::Remove => PadGlyph::Y,
        Key::ToBar => PadGlyph::X,
        Key::Use => PadGlyph::R3,
        Key::Junk => PadGlyph::L3,
        Key::Confirm => PadGlyph::Menu,
    })
}

/// The ✕ on the sheet's corner (the footer's Close, 6393); true when tapped
pub(super) fn glass_close(ui: &mut UiFrame, s: &Sheet) -> bool {
    // ux: a sheet over the menu (Item Info) has the screen's one ✕
    if crate::glass_sheet::menu_close_covered(ui) {
        return false;
    }
    // fx2 (rv2 F10): one close rule: with a controller no sheet draws its ✕ (B closes, the hint row says so), as the
    // glass sheets (glass_sheet::Sheet::close) already did
    if ui.ctx.pad_labels {
        return false;
    }
    crate::glass::close(ui, WidgetId(HINT_BASE_ID + 63), s.close)
}

/// A small glass sheet in the middle of the menu's (a question over the screen: Exit, Drop, the skill bar), the
/// sheet under it dimmed; returns its body
pub(super) fn glass_modal(ui: &mut UiFrame, s: &Sheet, w: f32, h: f32, title: &str) -> Rect {
    use crate::glass;
    glass::push(ui, glass::rounded(s.rect, 18.0, glass::rgba(10, 16, 34, 0.28)));
    let r = glass::centred(s.rect.x + s.rect.w / 2.0, s.rect.y + s.rect.h / 2.0, w.min(s.rect.w - 24.0), h.min(s.rect.h - 12.0));
    let body = glass::sheet(ui, r, title);
    Rect::new(r.x, body.y, r.w, r.y + r.h - body.y)
}

/// An item's icon (the game's own art) on a glass tile, `count` at its bottom right when more than one
pub(super) fn glass_item_tile(ui: &mut UiFrame, r: Rect, path: Option<String>, tint: [f32; 4], count: Option<i64>, picked: bool) {
    use crate::glass;
    glass::tile(ui, r, picked);
    if let Some(path) = path {
        let size = icon_fit(r.w);
        glass::image(ui, glass::centred_in(r, size, size), TextureRef::Named(path.into()), tint);
    }
    if let Some(count) = count {
        let text = crate::helper::format::format_thousands(count);
        let scale = 0.9;
        let w = glass::measure_bold(ui, &text, scale);
        let baseline = (r.y + r.h - 6.0).floor();
        glass::text_bold(ui, (r.x + r.w - 7.0 - w).floor(), baseline, &text, glass::INK, scale);
    }
}

/// A section's caption on a glass sheet: soft bold text, a gold rule after it; returns the y under it
pub(super) fn glass_section(ui: &mut UiFrame, x: f32, top: f32, w: f32, heading: &str) -> f32 {
    use crate::glass;
    let baseline = glass::baseline(ui, top, 1.0);
    glass::text_bold(ui, x + 4.0, baseline, heading, glass::INK_SOFT, 1.0);
    let start = x + 4.0 + glass::measure_bold(ui, heading, 1.0) + 10.0;
    let lh = glass::line(ui, 1.0);
    if start < x + w {
        glass::rule(ui, start, top + (lh / 2.0).floor(), x + w - start);
    }
    top + lh + 8.0
}

/// d28: how tall [`glass_section`]'s heading is
pub(super) fn glass_section_height(ui: &UiFrame) -> f32 {
    crate::glass::line(ui, 1.0) + 8.0
}

/// The size the game's 24-pixel icons are drawn at in a glass place `w` across: about 60% of it, in half steps
/// of the icon's own size (1.5×, 2×, 3×) so it stays crisp
pub(super) fn icon_fit(w: f32) -> f32 {
    ((w * 0.62) / 12.0).floor().max(2.0) * 12.0
}

#[cfg(test)]
mod narrow_tests {
    use super::*;

    const TEXT: SheetText = SheetText { header: 50.0, rail_label: 110.0 };
    /// (units wide, tall, least tap): upright as hud/deck.rs's tests (the simulator's iPhone 18 Pro, a playtester's Duo, a
    /// small phone, a tall one)
    const UPRIGHT: [(f32, f32, f32); 4] = [(603.0, 1167.0, 66.0), (587.0, 1147.0, 59.0), (375.0, 760.0, 44.0), (520.0, 1100.0, 53.0)];
    /// the same phones in landscape, an iPad and the Deck
    const LANDSCAPE: [(f32, f32, f32); 4] = [(1311.0, 603.0, 66.0), (1206.0, 560.0, 59.0), (1194.0, 834.0, 44.0), (1280.0, 800.0, 44.0)];

    fn inside(r: Rect, outer: Rect) -> bool {
        r.x >= outer.x - 0.5 && r.y >= outer.y - 0.5 && r.x + r.w <= outer.x + outer.w + 0.5 && r.y + r.h <= outer.y + outer.h + 0.5
    }

    fn same(a: Rect, b: Rect) -> bool {
        (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h)
    }

    /// ul (X2): a controller's hint row along the sheet's foot, under the content and inside the sheet
    #[test]
    fn the_hint_row_sits_in_the_foot_under_the_content() {
        for &(sw, sh, t) in UPRIGHT.iter().chain(LANDSCAPE.iter()) {
            let mut s = Sheet::layout(sw, sh, t, TEXT, true, 6);
            assert_eq!(s.hints.h, 0.0);
            let before = s.content;
            s.reserve_hints(26.0);
            assert!(inside(s.hints, s.rect), "{sw}x{sh}: {:?}", s.hints);
            assert!(s.content.y + s.content.h + 8.0 <= s.hints.y, "{sw}x{sh}");
            assert!(before.h - s.content.h < 40.0, "{sw}x{sh}: the row takes little");
        }
    }

    fn apart(a: Rect, b: Rect) -> bool {
        a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
    }

    #[test]
    fn upright_is_narrow_and_landscape_is_not() {
        for (w, h, _) in UPRIGHT {
            assert!(narrow_screen(w, h), "{w}x{h}");
        }
        for (w, h, _) in LANDSCAPE {
            assert!(!narrow_screen(w, h), "{w}x{h}");
        }
        // the portrait split's game part (about square) is not
        assert!(!narrow_screen(603.0, 600.0));
    }

    #[test]
    fn landscape_sheet_is_as_before() {
        for (sw, sh, t) in LANDSCAPE {
            for pad_mode in [false, true] {
                let s = Sheet::layout(sw, sh, t, TEXT, pad_mode, 6);
                // the formula before pI-3
                let touch = t.max(44.0).ceil();
                let overhang = (touch * 0.25).ceil();
                let side = (touch * 0.9).max(16.0) + overhang;
                let w = (sw - 2.0 * side).min(1180.0).max(320.0).floor();
                let h = (sh - 16.0 - 2.0 * overhang).min(640.0).max(240.0).floor();
                assert_eq!((s.rect.w, s.rect.h), (w, h), "{sw}x{sh}");
                assert!(!s.narrow && s.rail_cols == 0);
                let top = s.rect.y + TEXT.header + 1.5 + 14.0;
                let rail_w = if pad_mode { 0.0 } else { (TEXT.rail_label + 48.0).max(touch * 2.4).ceil() };
                assert!(same(s.rail, Rect::new(s.rect.x + 14.0, top, rail_w, s.rect.y + s.rect.h - 14.0 - top)), "{sw}x{sh}: rail {:?}", s.rail);
                let cx = if pad_mode { s.rect.x + 18.0 } else { s.rail.x + rail_w + 16.0 };
                assert!(same(s.content, Rect::new(cx, top, s.rect.x + s.rect.w - 14.0 - cx, s.rail.h)), "{sw}x{sh}: content {:?}", s.content);
            }
        }
    }

    #[test]
    fn upright_sheet_fills_the_screen_the_rail_across_the_top() {
        for (sw, sh, t) in UPRIGHT {
            let s = Sheet::layout(sw, sh, t, TEXT, false, 6);
            let screen = Rect::new(0.0, 0.0, sw, sh);
            assert!(s.narrow);
            assert!(inside(s.rect, screen) && inside(s.close, screen), "{sw}x{sh}: {:?} {:?}", s.rect, s.close);
            // most of the screen, not the landscape's 640 cap
            assert!(s.rect.h > sh * 0.9 && s.rect.w > sw * 0.85, "{sw}x{sh}: {:?}", s.rect);
            assert!(inside(s.rail, s.rect) && inside(s.content, s.rect));
            assert!(apart(s.rail, s.content), "{sw}x{sh}: rail {:?} content {:?}", s.rail, s.content);
            assert_eq!(s.content.w, s.rail.w, "the content as wide as the rail");
            assert!(s.content.h > sh * 0.4, "{sw}x{sh}: content {:?}", s.content);
            // the six entries in even rows, each a finger tall and wide enough for "Equipment"
            assert!(s.rail_cols >= 2);
            let rects: Vec<Rect> = (0..6).map(|i| rail_rect(&s, i, 6).unwrap()).collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(inside(*r, s.rail), "{sw}x{sh}: entry {i} {r:?} off the rail {:?}", s.rail);
                assert!(r.h >= s.touch - 0.5 && r.w >= TEXT.rail_label + 28.0, "{sw}x{sh}: entry {i} {r:?}");
                for b in &rects[i + 1..] {
                    assert!(apart(*r, *b), "{sw}x{sh}: {r:?} meets {b:?}");
                }
            }
        }
    }

    #[test]
    fn upright_with_a_controller_has_no_rail() {
        let s = Sheet::layout(603.0, 1167.0, 66.0, TEXT, true, 6);
        assert!(s.narrow && s.rail_cols == 0 && s.rail.h == 0.0);
        assert!(rail_rect(&s, 0, 6).is_none());
        assert_eq!(s.content.y, s.rail.y);
    }

    #[test]
    fn rail_rows_are_even() {
        assert_eq!(rail_columns(6, 525.0, 150.0, 6.0), 3);
        // four fit: still 3 and 3, not 4 and 2
        assert_eq!(rail_columns(6, 640.0, 150.0, 6.0), 3);
        assert_eq!(rail_columns(6, 1000.0, 150.0, 6.0), 6);
        assert_eq!(rail_columns(6, 100.0, 150.0, 6.0), 1);
        assert_eq!(rail_columns(5, 525.0, 150.0, 6.0), 3);
    }

    #[test]
    fn a_pane_beside_in_landscape_under_upright() {
        let area = Rect::new(200.0, 80.0, 900.0, 500.0);
        let (list, pane) = split_pane(area, false, 12.0, (0.4, 300.0, 420.0), 0.44);
        // as the screens had it: 40% of the width within 300..420, at the right; the list left of it
        assert!(same(pane, Rect::new(200.0 + 900.0 - 360.0, 80.0, 360.0, 500.0)), "{pane:?}");
        assert!(same(list, Rect::new(200.0, 80.0, 900.0 - 360.0 - 16.0, 500.0)), "{list:?}");
        let narrow = Rect::new(25.0, 200.0, 525.0, 890.0);
        let (list, pane) = split_pane(narrow, true, 12.0, (0.4, 300.0, 420.0), 0.44);
        assert_eq!((list.x, list.w, pane.x, pane.w), (25.0, 525.0, 25.0, 525.0));
        assert_eq!(pane.y + pane.h, narrow.y + narrow.h);
        assert_eq!(pane.h, (890.0_f32 * 0.44).floor());
        assert_eq!(list.y, narrow.y);
        assert_eq!(list.y + list.h + 12.0, pane.y);
    }
}
