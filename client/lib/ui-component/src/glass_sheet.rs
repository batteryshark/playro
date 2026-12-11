//! pE (handheld): the frame every kRO window restyled to the glass look shares (Refine's and Storage's look): one
//! sheet over the screen's middle at the HUD's scale (not magnified), the world veiled behind it, the ✕ at its top
//! right, the content in the middle and a foot along the bottom: the hint bar on the left (the controller's glyphs
//! while a controller is in use, a line of words for touch), the window's actions as large pills on the right.
//!
//! The controller needs nothing of its own: every row and pill is a window target, so console.rs's generic focus
//! walks them with the D-pad, A taps the focused one, B is Escape (the window's own close) and R3 an item's
//! information. Desktop keeps kRO's windows: [`glass_look`] is false there.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::glass;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

/// A sheet was drawn this frame (the minimap, built after the windows, stays off it)
static SHEET_DRAWN: AtomicBool = AtomicBool::new(false);

/// fy2 (rv4 S1): a full sheet (the shop, a menu-sized window) covered the screen this frame: the HUD is not drawn
/// under it the next (in_game.rs), only the toasts
static COVER_DRAWN: AtomicBool = AtomicBool::new(false);

/// fy2 (rv4 S1): a full sheet is up this frame: no HUD and no minimap under it next frame
pub fn cover_screen() {
    COVER_DRAWN.store(true, Ordering::Relaxed);
    SHEET_DRAWN.store(true, Ordering::Relaxed);
}

/// fy2 (rv4 S1): true once after a frame drew a full sheet
pub fn take_cover() -> bool {
    COVER_DRAWN.swap(false, Ordering::Relaxed)
}

/// pI-3: the DS split is on (an upright phone): the sheets open over the game's part, as wide as it lets them
static UPRIGHT: AtomicBool = AtomicBool::new(false);

/// pI-3: in_game.rs says each frame whether the portrait split is on
pub fn set_upright(on: bool) {
    UPRIGHT.store(on, Ordering::Relaxed);
}

fn upright() -> bool {
    UPRIGHT.load(Ordering::Relaxed)
}

/// fx2 (rv2 F11): the whole screen's height (the deck's too) while upright, as f32 bits; 0 when not known
static FULL_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// fx2 (rv2 F11): in_game.rs gives the whole screen's height each frame (upright the windows are built over the game's
/// part only): a full sheet upright covers the deck too, as the menu and the shop do
pub fn set_full_height(h: f32) {
    FULL_H.store(h.to_bits(), Ordering::Relaxed);
}

/// fx2 (rv2 F9, F11): the height a full sheet and its veil take: the whole screen upright, else the screen's
pub fn full_height(screen_h: f32) -> f32 {
    let full = f32::from_bits(FULL_H.load(Ordering::Relaxed));
    if upright() && full > screen_h { full } else { screen_h }
}

/// fx2 (rv2 F8): every full sheet (the menu, the shop, storage, mail, party, rules, refine...) has one rect, so its frame
/// and its ✕ stay put going from one to the next: the menu's (at most 1180 × 640 in landscape, the screen's height
/// upright). A window asking for at least `FULL_MIN_W` wide is a full sheet; smaller ones (a form, a card) keep theirs
pub const FULL_SHEET: (f32, f32) = (1180.0, 640.0);
pub const FULL_MIN_W: f32 = 900.0;

/// fx2 (rv2 F8, F11): what a sheet asking for `max` gets: the full sheet's size for a full one (upright no height cap)
pub(crate) fn standard_max(max: (f32, f32), upright: bool) -> (f32, f32) {
    if max.0 >= FULL_MIN_W {
        (FULL_SHEET.0, if upright { f32::MAX } else { FULL_SHEET.1 })
    } else {
        max
    }
}

/// mB: when a sheet with tabs last offered to take the controller's LB / RB (the frame's `now_ms`)
static TABS_AT: AtomicU64 = AtomicU64::new(0);

/// mB: which sheet with tabs is topmost: the last to offer in a frame (built last), as the frame before left it
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TabsTop {
    frame: u64,
    last: u32,
    top: u32,
}

impl TabsTop {
    fn roll(&mut self, now: u64) {
        if self.frame != now {
            self.frame = now;
            self.top = std::mem::take(&mut self.last);
        }
    }

    pub(crate) fn offer(&mut self, now: u64, id: u32) {
        self.roll(now);
        self.last = id;
    }

    /// Whether `id` turns its tabs this frame: the topmost of the frame before, or any while none is known
    pub(crate) fn turns(&mut self, now: u64, id: u32) -> bool {
        self.roll(now);
        self.top == 0 || self.top == id
    }
}

static TABS_TOP: std::sync::Mutex<TabsTop> = std::sync::Mutex::new(TabsTop { frame: 0, last: 0, top: 0 });

/// mB: sheet `id`, which has tabs, takes the controller's LB / RB this frame: console.rs sends them as `[` and `]`
/// (read with [`shoulder_step`]) instead of the world's target cycling
pub fn offer_shoulder_tabs(ui: &UiFrame, id: WidgetId) {
    TABS_AT.store(ui.ctx.now_ms.max(1), Ordering::Relaxed);
    if let Ok(mut t) = TABS_TOP.lock() {
        t.offer(ui.ctx.now_ms, id.0);
    }
}

/// mB: whether a sheet offered its tabs to LB / RB within the last few frames (`now_ms` the UI clock)
pub fn shoulder_tabs(now_ms: u64) -> bool {
    let at = TABS_AT.load(Ordering::Relaxed);
    at > 0 && now_ms.saturating_sub(at) < 250
}

/// mB: LB (-1) or RB (+1) pressed this frame for sheet `id`'s tabs (the keyboard's `[` / `]` too); 0 otherwise, and
/// 0 for a sheet under another one with tabs (the topmost of the frame before turns its tabs)
pub fn shoulder_step(ui: &UiFrame, id: WidgetId) -> i32 {
    use nostalre_ui::context::PhysicalKeyCode as KeyCode;
    if TABS_TOP.lock().is_ok_and(|mut t| !t.turns(ui.ctx.now_ms, id.0)) {
        return 0;
    }
    let c = &ui.ctx.pressed_codes;
    i32::from(c.contains(&KeyCode::BracketRight)) - i32::from(c.contains(&KeyCode::BracketLeft))
}

/// hb: the right stick's panes: when one last took the stick (the frame's `now_ms`), the line the stick asked for
/// (console.rs sets it every 0.12 s while it is tilted) and which pane is topmost (the last drawn in a frame)
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct StickPanes {
    top: TabsTop,
    lines: i32,
    at: u64,
}

impl StickPanes {
    const fn new() -> Self {
        Self { top: TabsTop { frame: 0, last: 0, top: 0 }, lines: 0, at: 0 }
    }

    /// Pane `id` drawn at `now`: the lines asked for, if it was the topmost the frame before (0 otherwise)
    pub(crate) fn take(&mut self, now: u64, id: u32) -> i32 {
        self.at = now.max(1);
        let turns = self.top.turns(now, id);
        self.top.offer(now, id);
        if turns { std::mem::take(&mut self.lines) } else { 0 }
    }

    /// A window over the panes, with none of its own
    pub(crate) fn cover(&mut self, now: u64, id: u32) {
        self.top.offer(now, id);
    }

    pub(crate) fn wanted(&self, now: u64) -> bool {
        self.at > 0 && now.saturating_sub(self.at) < 250
    }

    /// A step, not a sum: one no pane took is replaced by the next
    pub(crate) fn push(&mut self, lines: i32) {
        self.lines = lines;
    }

    /// A pane drawn at `now` after `cover`'s cover
    pub(crate) fn pane_after(&self, now: u64, cover: u32) -> bool {
        self.top.frame == now && self.top.last != 0 && self.top.last != cover
    }
}

static STICK: std::sync::Mutex<StickPanes> = std::sync::Mutex::new(StickPanes::new());

/// hb: the right stick scrolls the topmost scrollable pane of any glass window (playtest, d57k: description panes "can't
/// be scrolled by controller"): pane `id` (its scroll's up id) takes this frame's lines, down positive; 0 for a pane
/// under another pane or a [`stick_cover`], and without a controller. [`crate::glass::scrolled_lines`] and
/// [`crate::glass::text_scroll`] call it for every text pane; kg's item list for its rows
pub fn stick_lines(ui: &UiFrame, id: WidgetId) -> i32 {
    if !ui.ctx.pad_labels {
        return 0;
    }
    STICK.lock().map_or(0, |mut s| s.take(ui.ctx.now_ms, id.0))
}

/// hb: window `id`, drawn over the panes but with no pane of its own (the menu, an NPC's dialog), keeps the stick
/// from the panes under it (a pane of its own drawn after this takes it)
pub fn stick_cover(ui: &UiFrame, id: WidgetId) {
    if let Ok(mut s) = STICK.lock() {
        s.cover(ui.ctx.now_ms, id.0);
    }
}

/// hb: whether a pane offered for the stick in this frame after window `cover`'s [`stick_cover`] (the menu: a
/// screen with a description, whose prompts then name the stick)
pub fn stick_pane_after(ui: &UiFrame, cover: WidgetId) -> bool {
    STICK.lock().is_ok_and(|s| s.pane_after(ui.ctx.now_ms, cover.0))
}

/// hb: whether a pane took the right stick within the last few frames (`now_ms` the UI clock): console.rs scrolls it
/// and leaves the camera alone
pub fn stick_wanted(now_ms: u64) -> bool {
    STICK.lock().is_ok_and(|s| s.wanted(now_ms))
}

/// hb: the right stick's line for the topmost pane's next frame (down positive)
pub fn stick_push(lines: i32) {
    if let Ok(mut s) = STICK.lock() {
        s.push(lines);
    }
}

/// The restyled windows' look: on a handheld (iPhone, Steam Deck); the Mac and other desktops keep kRO's
pub fn glass_look() -> bool {
    nostalre_resources::platform::handheld()
}

/// True once after a frame drew a sheet (in_game.rs: the minimap is left out under it)
pub fn take_sheet_drawn() -> bool {
    SHEET_DRAWN.swap(false, Ordering::Relaxed)
}

/// The windows drawn as glass sheets on a handheld: in_game.rs does not magnify them
pub fn is_glass(id: WidgetId) -> bool {
    use crate::game::*;
    glass_look()
        && [
            party_friends_window::PARTY_FRIENDS_WINDOW_ID,
            mailbox_window::MAILBOX_WINDOW_ID,
            read_mail_window::READ_MAIL_WINDOW_ID,
            guild_window::GUILD_WINDOW_ID,
            vending_setup_window::VENDING_SETUP_WINDOW_ID,
            vending_shop_window::VENDING_SHOP_WINDOW_ID,
            my_shop_window::MY_SHOP_WINDOW_ID,
            buying_store_window::BUYING_STORE_SETUP_WINDOW_ID,
            buying_store_window::MY_BUYING_STORE_WINDOW_ID,
            buying_store_window::BUYING_STORE_SELL_WINDOW_ID,
            pet_window::PET_WINDOW_ID,
            homun_window::HOMUN_WINDOW_ID,
            mercenary_window::MERCENARY_WINDOW_ID,
            make_item_window::MAKE_ITEM_WINDOW_ID,
            chat_room_member_window::CHAT_ROOM_MEMBER_WINDOW_ID,
            chat_room_create_window::CHAT_ROOM_CREATE_WINDOW_ID,
            journal_window::JOURNAL_WINDOW_ID,
            server_rules_window::SERVER_RULES_WINDOW_ID,
            item_list_selection_window::ITEM_LIST_SELECTION_WINDOW_ID,
        ]
        .contains(&id)
}

/// A sheet's places
#[derive(Debug, Clone, Copy)]
pub struct Sheet {
    /// The sheet itself
    pub rect: Rect,
    /// Under the header, above the foot, inside the margins
    pub content: Rect,
    /// The foot: hints on the left, the actions on the right; a touch target tall
    pub foot: Rect,
    /// The ✕
    pub x_rect: Rect,
    /// The smallest a tap target is (44 points or more)
    pub touch: f32,
    /// A controller is in use: glyph hints
    pub pad_mode: bool,
    /// hb: a controller's hint bar under the foot (0 tall without a controller), and the rows it may take
    pub bar: Rect,
    pub bar_rows: usize,
    /// ta: drawn inside the menu's frame (its tab): no sheet, veil or ✕ of its own
    pub embedded: bool,
}

pub const PAD: f32 = 16.0;
pub const GAP: f32 = 12.0;

/// Opens the sheet for window `id` (its z order in front, its rect fixed in the middle, taking the taps on it), at
/// most `max` (w, h) large
pub fn open(ui: &mut UiFrame, id: WidgetId, title: &str, max: (f32, f32)) -> Sheet {
    open_with(ui, id, title, max, None)
}

/// hb: [`open`] for a sheet that knows its controller hints (`pad`, as [`Sheet::hints`] takes them) up front: its
/// hint bar takes only the rows they need (a tight sheet, upright, keeps the room)
pub fn open_hinted(ui: &mut UiFrame, id: WidgetId, title: &str, max: (f32, f32), pad: &[(&[PadGlyph], &str)]) -> Sheet {
    open_with(ui, id, title, max, Some(pad))
}

fn open_with(ui: &mut UiFrame, id: WidgetId, title: &str, max: (f32, f32), pad: Option<&[(&[PadGlyph], &str)]>) -> Sheet {
    let full = max.0 >= FULL_MIN_W;
    let sw = ui.ctx.screen_width;
    let sh = if full { full_height(ui.ctx.screen_height) } else { ui.ctx.screen_height };
    let touch = ui.touch_min().max(44.0).ceil();
    let rect = sheet_rect(sw, sh, touch, standard_max(max, upright()), upright());
    let x_rect = glass::close_rect(rect, touch);
    let window = glass::union(rect, ui.touch_hit(x_rect));
    glass::veil(ui);
    ui.ensure_in_z_order_with(id, WindowOrder::Foreground);
    ui.window_fixed(id, window.w, window.h, window.x, window.y);
    ui.interact(id, window);
    // fy3 (rv4 M1): each window's sheet eases in and out under its own id
    let motion = glass::sheet_motion(ui, rect);
    let body = glass::sheet_moving(ui, rect, title, glass::key_of("sheet", id.0 as u64), motion);
    SHEET_DRAWN.store(true, Ordering::Relaxed);
    if full {
        cover_screen();
    }
    // hb: with a controller, a hint bar along the sheet's foot under the pills (as sp's shop): one row, two where the
    // sheet is narrow (upright); the Journal (track ju) keeps its own glyphs
    let pad_mode = ui.ctx.pad_labels;
    let bar_rows = if !pad_mode || OWN_HINTS.contains(&id) {
        0
    } else if let Some(pad) = pad {
        hint_rows(&hint_widths(ui, &bar_hints(pad)), rect.w - 2.0 * PAD, HINT_GAP, 2).len().max(1)
    } else if rect.w - 2.0 * PAD < 760.0 {
        2
    } else {
        1
    };
    let bar_h = bar_rows as f32 * hint_row_h(ui);
    let bar = Rect::new(rect.x + PAD, rect.y + rect.h - PAD - bar_h, rect.w - 2.0 * PAD, bar_h);
    let lift = if bar_rows > 0 { bar_h + BAR_GAP } else { 0.0 };
    let foot = Rect::new(rect.x + PAD, rect.y + rect.h - PAD - touch - lift, rect.w - 2.0 * PAD, touch);
    let top = body.y + GAP;
    let content = Rect::new(rect.x + PAD, top, rect.w - 2.0 * PAD, (foot.y - GAP - top).max(touch));
    Sheet { rect, content, foot, x_rect, touch, pad_mode, bar, bar_rows, embedded: false }
}

thread_local! {
    /// ta: the controller hints of the window drawn in the menu's frame (its Quests / Journal tab), for the menu's one
    /// hint row (the window draws none of its own there)
    static EMBEDDED_HINTS: std::cell::RefCell<Vec<(Vec<PadGlyph>, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// ta: the embedded window's hints, for the menu's row (set each frame it is drawn)
pub fn set_embedded_hints(hints: Vec<(Vec<PadGlyph>, &'static str)>) {
    EMBEDDED_HINTS.with(|h| *h.borrow_mut() = hints);
}

/// ta: what the embedded window last asked the menu's hint row to say
pub fn embedded_hints() -> Vec<(Vec<PadGlyph>, &'static str)> {
    EMBEDDED_HINTS.with(|h| h.borrow().clone())
}

/// ta: window `id`'s sheet inside the menu's frame, in `r` (the menu's content: Quests and Journal are its tabs): no
/// veil, no sheet or title of its own, no ✕ (the menu's closes); the window takes the taps in `r` and is in front of
/// the menu's
pub fn embedded(ui: &mut UiFrame, id: WidgetId, r: Rect) -> Sheet {
    let touch = ui.touch_min().max(44.0).ceil();
    ui.ensure_in_z_order_with(id, WindowOrder::Foreground);
    ui.bring_to_front(id);
    ui.window_fixed(id, r.w, r.h, r.x, r.y);
    ui.interact(id, r);
    SHEET_DRAWN.store(true, Ordering::Relaxed);
    let foot = Rect::new(r.x, r.y + r.h - touch, r.w, touch);
    let content = Rect::new(r.x, r.y, r.w, (foot.y - GAP - r.y).max(touch));
    let off = Rect::new(-1000.0, -1000.0, 0.0, 0.0);
    Sheet { rect: r, content, foot, x_rect: off, touch, pad_mode: ui.ctx.pad_labels, bar: Rect::new(r.x, r.y + r.h, r.w, 0.0), bar_rows: 0, embedded: true }
}

/// hb: the sheets that draw their own controller glyphs (no hint bar of [`open`]'s): the Journal (track ju)
const OWN_HINTS: [WidgetId; 1] = [crate::game::journal_window::JOURNAL_WINDOW_ID];
/// hb: between the pills and the hint bar under them
const BAR_GAP: f32 = 10.0;

/// hb: the order a hint bar names the buttons in (sp's shop): Move, the tabs or panes, Scroll, A, Start, Close,
/// then the rest (pages, R3, X, Y, L3); the bar leaves the last out where it is short of room
fn hint_rank(glyphs: &[PadGlyph]) -> u8 {
    match glyphs.first() {
        Some(PadGlyph::Dpad | PadGlyph::Up) => 0,
        Some(PadGlyph::LB | PadGlyph::Left) => 1,
        Some(PadGlyph::RStick) => 2,
        Some(PadGlyph::A) => 3,
        Some(PadGlyph::Menu) => 4,
        Some(PadGlyph::B) => 5,
        _ => 6,
    }
}

/// hb: a window's hints with Move and Close, in the bar's order ([`hint_rank`])
pub fn bar_hints<'a>(pad: &[(&'a [PadGlyph], &'a str)]) -> Vec<(&'a [PadGlyph], &'a str)> {
    let mut all: Vec<(&[PadGlyph], &str)> = vec![(&[PadGlyph::Dpad], "Move"), (&[PadGlyph::B], "Close")];
    all.extend(pad.iter().copied());
    all.sort_by_key(|(g, _)| hint_rank(g));
    all
}

/// hb: a controller's hint bar along the foot of a glass window drawn without [`open`] (the item's sheet, the
/// quests): across `w` from `x`, its rows ending at `bottom`, at most `max_rows`; `hints` with Move and Close
/// ([`bar_hints`]). Returns where the window's content must end (above the bar), `bottom` without a controller
pub fn foot_bar(ui: &mut UiFrame, x: f32, bottom: f32, w: f32, hints: &[(&[PadGlyph], &str)], max_rows: usize) -> f32 {
    if !ui.ctx.pad_labels || hints.is_empty() {
        return bottom;
    }
    let all = bar_hints(hints);
    let h = hint_bar_h(ui, w, &all, max_rows);
    let bar = Rect::new(x, bottom - h, w, h);
    glass::rule(ui, bar.x + 4.0, bar.y - 6.0, bar.w - 8.0);
    hint_bar(ui, bar, &all, max_rows);
    bar.y - 12.0
}

/// The sheet's rect on a screen `sw` × `sh` (in portrait the game's part over the deck), at most `max` large.
/// pI-3: upright the phone's corners and camera are above and below, so the sides keep only the ✕'s overhang
pub(crate) fn sheet_rect(sw: f32, sh: f32, touch: f32, max: (f32, f32), upright: bool) -> Rect {
    let overhang = (touch * 0.25).ceil();
    let side = crate::menu::sheet_side(touch, upright);
    let w = (sw - 2.0 * side).min(max.0).max(320.0).floor();
    let h = (sh - 16.0 - 2.0 * overhang).min(max.1).max(240.0).floor();
    glass::centred(sw / 2.0, sh / 2.0, w, h)
}

/// The width of each of `n` action pills on a foot `foot_w` wide, `each` the widest label's need. They share 60%
/// of the foot (78% for three or more) and the hints have the rest; pI-3: upright, pills that would be cut there
/// take the whole foot (the hints give way)
pub(crate) fn action_width(foot_w: f32, n: usize, each: f32, upright: bool) -> f32 {
    let n = n.max(1) as f32;
    let share = |room: f32| ((room - (n - 1.0) * 10.0) / n).floor();
    let room = foot_w * if n > 2.0 { 0.78 } else { 0.6 };
    if upright && share(room) < each { each.min(share(foot_w)) } else { each.min(share(room)) }
}

impl Sheet {
    /// The ✕ (draw it last, over the header's corner); true when tapped
    /// With a controller the ✕ is left out: B closes (the hint bar says so), and the first focus lands on the
    /// content, not on the ✕ over the corner
    pub fn close(&self, ui: &mut UiFrame, id: WidgetId) -> bool {
        // ul: under Item Info its ✕ is the screen's one; ta: in the menu's frame the menu's ✕ is the one
        !self.pad_mode && !self.embedded && close_unless_covered(ui, id, self.x_rect)
    }

    /// The pills at the foot's right, `labels` from left to right (id, label, primary, enabled); the index of the one
    /// tapped and the x where the first starts (the hints end before it)
    pub fn actions(&self, ui: &mut UiFrame, labels: &[(WidgetId, &str, bool, bool)]) -> (Option<usize>, f32) {
        let mut tapped = None;
        let n = labels.len();
        if n == 0 {
            return (None, self.foot.x + self.foot.w);
        }
        // ux (audit X4): the menu's pill scale (TITLE at a touch height), a step smaller before a label is cut
        let base = if self.foot.h >= 44.0 { glass::TITLE } else { 1.0 };
        let each = labels
            .iter()
            .map(|(_, l, _, _)| (glass::measure_bold(ui, l, base) + 40.0).ceil().max(110.0))
            .fold(0.0_f32, f32::max);
        let upright = upright();
        let bw = action_width(self.foot.w, n, each, upright).floor();
        let mut x = self.foot.x + self.foot.w - n as f32 * bw - (n as f32 - 1.0) * 10.0;
        let start = x;
        for (k, (id, label, primary, enabled)) in labels.iter().enumerate() {
            let r = Rect::new(x, self.foot.y, bw, self.foot.h);
            let kind = if *primary { glass::Kind::Primary } else { glass::Kind::Secondary };
            // pI-3: upright a label a step smaller before it would be cut
            let scale = glass::fit_scale(ui, label, bw - 24.0, base);
            if glass::button_scaled(ui, *id, r, label, kind, *enabled, scale) {
                tapped = Some(k);
            }
            x += bw + 10.0;
        }
        (tapped, start)
    }

    /// The hint bar at the foot's left, up to `right`: the controller's glyphs (`pad`, after Move and Close) or,
    /// for touch, `touch` in words
    pub fn hints(&self, ui: &mut UiFrame, right: f32, pad: &[(&[PadGlyph], &str)], touch: &str) {
        let cy = self.foot.y + self.foot.h / 2.0;
        if self.pad_mode && self.bar_rows > 0 {
            // hb: the bar under the pills: every hint, wrapped (sp's look)
            let _ = right;
            let all = bar_hints(pad);
            glass::rule(ui, self.bar.x + 4.0, self.bar.y - BAR_GAP / 2.0, self.bar.w - 8.0);
            hint_bar(ui, self.bar, &all, self.bar_rows);
        } else if self.pad_mode {
            let mut x = self.foot.x + 4.0;
            let base: [(&[PadGlyph], &str); 2] = [(&[PadGlyph::Dpad], "Move"), (&[PadGlyph::B], "Close")];
            for (glyphs, text) in base.iter().chain(pad.iter()) {
                // a hint that would run into the actions waits
                let w = glyphs.iter().map(|&g| pad_glyph::width(g, 18.0) + 3.0).sum::<f32>() + 4.0 + glass::measure_bold(ui, text, 0.85);
                if x + w > right - 8.0 {
                    break;
                }
                x = pad_glyph::hint(ui, PadStyle::Xbox, glyphs, x, cy, 18.0, text, glass::INK_SOFT, 0.85, 1.0) + 18.0;
            }
        } else if !touch.is_empty() && !(upright() && right - self.foot.x - 16.0 < 60.0) {
            // pI-3: upright, with the pills across the foot, no room for the hint: left out, not cut to a word's start
            let t = glass::fit(ui, touch, (right - self.foot.x - 16.0).max(40.0), 1.0);
            glass::text(ui, self.foot.x + 4.0, glass::baseline_in(ui, self.foot, 1.0), &t, glass::INK_SOFT, 1.0);
        }
    }
}

/// The rows of a list in `area`, `row_h` tall each: the scroll's arrows (`scroll`) while longer than shown, each
/// shown row a window target (`row_base` + its place); `keep` the row kept in sight (a controller's pick). Returns
/// the rows shown: (index, rect, tapped, double tapped, right clicked), and keeps `offset` in range
pub fn rows(
    ui: &mut UiFrame,
    scroll: (WidgetId, WidgetId),
    row_base: u32,
    max_rows: usize,
    area: Rect,
    row_h: f32,
    offset: &mut usize,
    total: usize,
    keep: Option<usize>,
) -> Vec<(usize, Rect, bool, bool, bool)> {
    let gap = 6.0;
    let fit = (((area.h + gap) / (row_h + gap)).floor() as usize).clamp(1, max_rows);
    // kg (playtest: the identify list "just snaps back to the top"): the pick is brought into view only when it changes
    // (a new pick, a D-pad step); a pick that stays where it was leaves the arrows', the wheel's and the right
    // stick's scroll alone (d57f's shop fix, for every list drawn here)
    let last = ui.state.get_or_default::<KeptPick>(scroll.0);
    let moved = last.0 != Some(keep);
    last.0 = Some(keep);
    if let Some(k) = keep.filter(|_| moved) {
        *offset = in_view(*offset, k, fit);
    }
    let gutter = glass::list_gutter(ui);
    // the arrows a row a tap
    *offset = glass::scroll_by(ui, scroll, area, gutter, (*offset, fit, total), 1);
    let w = if total > fit { area.w - gutter - 8.0 } else { area.w };
    let mut out = Vec::new();
    for slot in 0..fit {
        let i = *offset + slot;
        if i >= total {
            break;
        }
        let r = Rect::new(area.x, area.y + slot as f32 * (row_h + gap), w, row_h);
        let resp = ui.interact(WidgetId(row_base + slot as u32), r);
        out.push((i, r, resp.clicked(), resp.double_clicked(), resp.right_clicked()));
    }
    out
}

/// kg: the pick a list was last kept on (rows())
#[derive(Default, Clone)]
struct KeptPick(Option<Option<usize>>);

/// kg: the offset that shows row `k` in `fit` rows from `offset` (moved as little as it takes)
pub fn in_view(offset: usize, k: usize, fit: usize) -> usize {
    if k < offset {
        k
    } else if k >= offset + fit {
        k + 1 - fit
    } else {
        offset
    }
}

/// A muted line where a list is empty
pub fn empty(ui: &mut UiFrame, area: Rect, text: &str) {
    let lines = glass::wrap(ui, text, area.w - 24.0, glass::BODY);
    let lh = glass::line(ui, glass::BODY);
    for (k, l) in lines.iter().enumerate() {
        glass::text(ui, area.x + 12.0, glass::baseline(ui, area.y + 12.0 + k as f32 * lh, glass::BODY), l, glass::INK_FAINT, glass::BODY);
    }
}

/// fx2 (rv2 F16): the kRO menu icons the empty states show (the menu home's tiles use the same art)
pub mod icons {
    pub const PARTY: &str = "data/texture/유저인터페이스/menu_icon/bt_party.bmp";
    pub const FRIENDS: &str = "data/texture/유저인터페이스/menu_icon/bt_booking.bmp";
    pub const GUILD: &str = "data/texture/유저인터페이스/menu_icon/bt_guild.bmp";
    pub const MAIL: &str = "data/texture/유저인터페이스/menu_icon/bt_mail.bmp";
    pub const COMPANIONS: &str = "data/texture/유저인터페이스/menu_icon/bt_battle.bmp";
}

/// fx2 (rv2 F16): a kRO menu icon (`data/texture/…/menu_icon/bt_*.bmp`) as the empty state's art: the crisp copy,
/// asked for through compare's wanted list (main.rs preloads it)
pub fn crisp_icon(path: &str) -> String {
    let crisp = format!("{}{path}", nostalre_resources::ui::CRISP_ICON_PREFIX);
    crate::compare::want(&crisp);
    crisp
}

/// fx2 (rv2 F16): the empty state's layout in `area`: the disc, the title's baseline row, the help's top and the
/// action's rect (all centred, the block in the middle of the area's height)
pub(crate) fn empty_state_layout(area: Rect, disc: f32, title_h: f32, help_h: f32, action: Option<(f32, f32)>) -> (Rect, f32, f32, Option<Rect>) {
    let gap = 12.0;
    let action_h = action.map_or(0.0, |(_, h)| h + 2.0 * gap);
    let block = disc + gap + title_h + 6.0 + help_h + action_h;
    let top = (area.y + ((area.h - block) / 2.0).max(0.0)).floor();
    let cx = area.x + area.w / 2.0;
    let d = Rect::new((cx - disc / 2.0).floor(), top, disc, disc);
    let title_top = d.y + disc + gap;
    let help_top = title_top + title_h + 6.0;
    let a = action.map(|(w, h)| Rect::new((cx - w / 2.0).floor(), (help_top + help_h + 2.0 * gap).floor(), w, h));
    (d, title_top, help_top, a)
}

/// fx2 (rv2 F16): one empty state for every window (Party, Friends, Guild, Companions, Mail): centred in `area`, the
/// feature's icon (`icon`, a kRO menu icon path) on a 64-pt disc, a bold title ("Not in a party"), a line or two of
/// what it is and how to get one, and an action button (`action`: its id and label) where there is one. True when
/// the action was tapped
pub fn empty_state(ui: &mut UiFrame, area: Rect, icon: Option<&str>, title: &str, help: &str, action: Option<(WidgetId, &str)>) -> bool {
    let disc = 64.0_f32.min((area.h * 0.3).floor()).max(32.0);
    let tscale = glass::TITLE;
    let title_lines = glass::wrap_bold(ui, title, area.w - 32.0, tscale);
    let title_h = title_lines.len() as f32 * glass::line(ui, tscale);
    let help_lines = if help.is_empty() { Vec::new() } else { glass::wrap(ui, help, (area.w - 48.0).min(560.0), glass::BODY) };
    let lh = glass::line(ui, glass::BODY);
    let help_h = help_lines.len() as f32 * lh;
    let touch = ui.touch_min().max(44.0).ceil();
    let action_size = action.map(|(_, label)| ((glass::measure_bold(ui, label, glass::TITLE) + 48.0).ceil().max(160.0).min(area.w - 24.0), touch));
    let (d, title_top, help_top, a) = empty_state_layout(area, disc, title_h, help_h, action_size);
    // art (rv4 C2): the feature's painted medallion when the painted art loaded (kRO's art on a pale disc without)
    let painted = icon.filter(|_| crate::painted::loaded()).and_then(crate::painted::for_menu_icon);
    if let Some(p) = painted {
        glass::painted_icon(ui, d, p, false);
    } else {
        glass::push(ui, glass::rounded_grad(d, disc / 2.0, glass::rgba(222, 232, 248, 1.0), glass::rgba(190, 208, 236, 1.0)));
    }
    if let Some(path) = icon.filter(|_| painted.is_none()) {
        let crisp = crisp_icon(path);
        let iw = (disc * 0.8).floor();
        let ih = (iw * 34.0 / 32.0).floor();
        let ir = Rect::new((d.x + (disc - iw) / 2.0).floor(), (d.y + (disc - ih) / 2.0).floor(), iw, ih);
        glass::image(ui, ir, TextureRef::Named(crisp.into()), glass::WHITE);
    }
    let cx = area.x + area.w / 2.0;
    for (k, l) in title_lines.iter().enumerate() {
        let w = glass::measure_bold(ui, l, tscale);
        glass::text_bold(ui, (cx - w / 2.0).floor(), glass::baseline(ui, title_top + k as f32 * glass::line(ui, tscale), tscale), l, glass::INK, tscale);
    }
    for (k, l) in help_lines.iter().enumerate() {
        glass::text_centered(ui, cx, glass::baseline(ui, help_top + k as f32 * lh, glass::BODY), l, glass::INK_SOFT, glass::BODY);
    }
    match (action, a) {
        (Some((id, label)), Some(r)) => glass::button(ui, id, r, label, glass::Kind::Primary),
        _ => false,
    }
}

/// A caption over a list or a pane: bold, soft ink; returns the y under it
pub fn caption(ui: &mut UiFrame, x: f32, y: f32, text: &str) -> f32 {
    glass::text_bold(ui, x, glass::baseline(ui, y, 1.0), text, glass::INK_SOFT, 1.0);
    y + glass::line(ui, 1.0) + 8.0
}

/// An item's icon (`path` from the data table) in `r`, faint when `dim`
pub fn icon(ui: &mut UiFrame, r: Rect, path: Option<String>, dim: bool) {
    if let Some(path) = path {
        glass::image(ui, r, TextureRef::Named(path.into()), if dim { [1.0, 1.0, 1.0, 0.45] } else { glass::WHITE });
    }
}

/// A label and its value on one line (a status's: "HP  1234 / 2000"), the value right-aligned at `right`
pub fn stat(ui: &mut UiFrame, x: f32, right: f32, y: f32, label: &str, value: &str, scale: f32) {
    let b = glass::baseline(ui, y, scale);
    glass::text(ui, x, b, label, glass::INK_SOFT, scale);
    glass::text_bold(ui, right - glass::measure_bold(ui, value, scale), b, value, glass::INK, scale);
}

/// A thin bar under a label (HP, SP, hunger, intimacy, experience), `ratio` filled, red under a quarter when `alarm`
pub fn meter(ui: &mut UiFrame, r: Rect, ratio: f32, alarm: bool) {
    let (top, bottom) = if alarm && ratio < 0.25 {
        (glass::rgba(236, 110, 90, 1.0), glass::rgba(200, 60, 40, 1.0))
    } else {
        (glass::rgba(120, 206, 120, 1.0), glass::rgba(46, 150, 70, 1.0))
    };
    glass::bar(ui, r, ratio.clamp(0.0, 1.0), top, bottom);
}

/// sp: a hint bar's glyph size and label scale (as [`Sheet::hints`])
pub const HINT_GLYPH: f32 = 18.0;
pub const HINT_SCALE: f32 = 0.85;
/// sp: the room between two hints of a bar
const HINT_GAP: f32 = 18.0;

/// sp: how hints `widths` wide go into rows `room` wide, `gap` between two in a row: as many to a row as fit, in
/// order; one wider than the room has a row of its own; past `max_rows` the rest are left out (put the hints most
/// needed first). The hints' indices, row by row
pub fn hint_rows(widths: &[f32], room: f32, gap: f32, max_rows: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, &w) in widths.iter().enumerate() {
        if let Some(row) = rows.last_mut()
            && used + gap + w <= room
        {
            row.push(i);
            used += gap + w;
        } else if rows.len() >= max_rows {
            break;
        } else {
            rows.push(vec![i]);
            used = w;
        }
    }
    rows
}

/// sp: one row's height in a hint bar
pub fn hint_row_h(ui: &UiFrame) -> f32 {
    (glass::line(ui, HINT_SCALE).max(HINT_GLYPH) + 6.0).ceil()
}

fn hint_widths(ui: &UiFrame, hints: &[(&[PadGlyph], &str)]) -> Vec<f32> {
    hints.iter().map(|(g, t)| pad_glyph::hint_width(ui, g, HINT_GLYPH, t, HINT_SCALE)).collect()
}

/// sp: how tall [`hint_bar`] draws `hints` in `width` (wrapped into at most `max_rows` rows; 0 for none)
pub fn hint_bar_h(ui: &UiFrame, width: f32, hints: &[(&[PadGlyph], &str)], max_rows: usize) -> f32 {
    hint_rows(&hint_widths(ui, hints), width, HINT_GAP, max_rows).len() as f32 * hint_row_h(ui)
}

/// sp: a controller's hint bar across `area` (a window's foot): each hint the button's glyphs and what it does there,
/// left to right, wrapped into as many rows as [`hint_bar_h`] gave (at most `max_rows`), each row centred
pub fn hint_bar(ui: &mut UiFrame, area: Rect, hints: &[(&[PadGlyph], &str)], max_rows: usize) {
    let widths = hint_widths(ui, hints);
    let row_h = hint_row_h(ui);
    for (k, row) in hint_rows(&widths, area.w, HINT_GAP, max_rows).iter().enumerate() {
        let w = row.iter().map(|&i| widths[i]).sum::<f32>() + HINT_GAP * (row.len() as f32 - 1.0);
        let mut x = (area.x + ((area.w - w) / 2.0).max(0.0)).round();
        let cy = area.y + k as f32 * row_h + row_h / 2.0;
        for &i in row {
            let (glyphs, text) = hints[i];
            pad_glyph::hint(ui, PadStyle::Xbox, glyphs, x, cy, HINT_GLYPH, text, glass::INK_SOFT, HINT_SCALE, 1.0);
            x += widths[i] + HINT_GAP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_state_is_centred_with_its_action_under_the_help() {
        let area = Rect::new(100.0, 50.0, 400.0, 400.0);
        let (d, title, help, a) = empty_state_layout(area, 64.0, 30.0, 40.0, Some((200.0, 44.0)));
        assert_eq!(d.x + d.w / 2.0, 300.0);
        assert!(title > d.y + d.h && help > title);
        let a = a.unwrap();
        assert_eq!(a.x + a.w / 2.0, 300.0);
        assert!(a.y >= help + 40.0);
        // the block sits in the middle: as much air above the disc as under the button
        let above = d.y - area.y;
        let below = area.y + area.h - (a.y + a.h);
        assert!((above - below).abs() <= 1.0, "{above} {below}");
        let (_, _, _, none) = empty_state_layout(area, 64.0, 30.0, 40.0, None);
        assert!(none.is_none());
    }

    /// hb: the right stick's line goes to the topmost pane (the last drawn the frame before), once; a pane under a
    /// cover (the menu, an NPC's talk) gets none; a pane drawn over the cover takes it again
    #[test]
    fn the_stick_scrolls_the_topmost_pane_once() {
        let mut s = StickPanes::new();
        assert!(!s.wanted(10));
        // the first frame: no topmost known yet, the one pane takes it
        s.push(1);
        assert_eq!(s.take(16, 7), 1);
        assert!(s.wanted(16) && s.wanted(200) && !s.wanted(400));
        // a step is taken once
        assert_eq!(s.take(32, 7), 0);
        // two panes: the one drawn last is the topmost from the next frame on
        s.take(48, 7);
        s.take(48, 9);
        s.push(-1);
        assert_eq!(s.take(64, 7), 0, "under the other");
        assert_eq!(s.take(64, 9), -1, "the topmost");
        // a cover over both: neither takes it
        s.take(80, 7);
        s.take(80, 9);
        s.cover(80, 1);
        assert!(!s.pane_after(80, 1));
        s.push(1);
        assert_eq!(s.take(96, 7) + s.take(96, 9), 0);
        s.cover(96, 1);
        // the cover's own pane (the menu's description) over it
        s.take(96, 11);
        assert!(s.pane_after(96, 1));
        assert_eq!(s.take(112, 11), 1);
        // a step no pane took is replaced, not added
        s.push(1);
        s.push(1);
        assert_eq!(s.take(128, 11), 1);
    }

    /// hb: a text pane's line by the stick stays between its first line and its last screenful
    #[test]
    fn the_stick_keeps_a_pane_in_range() {
        use crate::glass::stick_step;
        assert_eq!(stick_step(0, -1, 5, 12), 0);
        assert_eq!(stick_step(0, 1, 5, 12), 1);
        assert_eq!(stick_step(7, 1, 5, 12), 7, "the last screenful");
        assert_eq!(stick_step(9, 0, 5, 12), 7, "kept in range");
        assert_eq!(stick_step(0, 1, 5, 3), 0, "all of it in sight");
    }

    /// hb: a hint bar names Move first, then the tabs, Scroll, A, Start, Close, then the rest (sp's order)
    #[test]
    fn hint_bars_keep_the_shops_order() {
        use PadGlyph as G;
        let pad: [(&[PadGlyph], &str); 4] = [(&[G::R3], "Item"), (&[G::A], "Pick"), (&[G::RStick], "Scroll"), (&[G::LB, G::RB], "Tabs")];
        let labels: Vec<&str> = bar_hints(&pad).iter().map(|(_, t)| *t).collect();
        assert_eq!(labels, ["Move", "Tabs", "Scroll", "Pick", "Close", "Item"]);
    }

    /// sp: hints fill a row before the next; one too wide for any row stands alone
    #[test]
    fn hints_wrap_into_rows() {
        assert_eq!(hint_rows(&[100.0, 100.0, 100.0], 400.0, 18.0, 2), vec![vec![0, 1, 2]]);
        assert_eq!(hint_rows(&[100.0, 100.0, 100.0], 230.0, 18.0, 2), vec![vec![0, 1], vec![2]]);
        assert_eq!(hint_rows(&[50.0, 300.0, 50.0], 200.0, 18.0, 3), vec![vec![0], vec![1], vec![2]]);
        assert!(hint_rows(&[], 200.0, 18.0, 2).is_empty());
        // past the rows allowed the rest wait (the most needed come first)
        assert_eq!(hint_rows(&[100.0; 5], 230.0, 18.0, 2), vec![vec![0, 1], vec![2, 3]]);
    }

    /// pI-3: upright (the split's game part, about square) the sheet is wider than landscape's margins allowed and
    /// stays on the screen; landscape as before
    #[test]
    fn upright_sheets_use_the_width() {
        for (sw, sh, t) in [(603.0, 600.0, 66.0), (587.0, 590.0, 59.0), (375.0, 390.0, 44.0)] {
            let before = sheet_rect(sw, sh, t, (900.0, 600.0), false);
            let r = sheet_rect(sw, sh, t, (900.0, 600.0), true);
            assert!(r.w > before.w, "{sw}x{sh}: {r:?}");
            let close = glass::close_rect(r, t);
            assert!(r.x >= 0.0 && r.x + r.w <= sw && close.x + close.w <= sw && close.y >= 0.0 && r.y + r.h <= sh, "{sw}x{sh}: {r:?} {close:?}");
        }
        let r = sheet_rect(1311.0, 603.0, 66.0, (900.0, 600.0), false);
        let overhang = 17.0;
        assert_eq!((r.w, r.h), ((1311.0_f32 - 2.0 * (66.0 * 0.9 + overhang)).min(900.0).floor(), (603.0_f32 - 16.0 - 2.0 * overhang).min(600.0).floor()));
    }

    /// fx2 (rv2 F8): every full sheet the menu's rect (the ✕ in one place), whatever it asked for; a small one keeps its
    /// own; upright a full sheet takes the height
    #[test]
    fn full_sheets_share_one_rect() {
        let t = 66.0;
        // the menu's sheet (menu/frame.rs Sheet::layout) on a phone on its side
        let side = crate::menu::sheet_side(t, false);
        let menu = glass::centred(1311.0 / 2.0, 603.0 / 2.0, (1311.0 - 2.0 * side).min(1180.0).floor(), (603.0_f32 - 16.0 - 34.0).min(640.0).floor());
        for asked in [(900.0, 580.0), (1100.0, 620.0), (1060.0, 640.0), (1180.0, 660.0)] {
            let r = sheet_rect(1311.0, 603.0, t, standard_max(asked, false), false);
            assert_eq!((r.x, r.y, r.w, r.h), (menu.x, menu.y, menu.w, menu.h), "{asked:?}");
        }
        assert_eq!(standard_max((760.0, 480.0), false), (760.0, 480.0));
        let up = sheet_rect(603.0, 1300.0, t, standard_max((1100.0, 620.0), true), true);
        assert!(up.h > 1200.0, "{up:?}");
    }

    /// pI-3: the Party sheet's five pills upright: the whole foot rather than cut labels; landscape as before
    #[test]
    fn upright_actions_take_the_foot() {
        let foot = 571.0;
        let cramped = action_width(foot, 5, 120.0, false);
        let wide = action_width(foot, 5, 120.0, true);
        assert!(wide > cramped && wide <= 120.0);
        assert!(5.0 * wide + 40.0 <= foot);
        // room enough: the same either way
        assert_eq!(action_width(900.0, 2, 120.0, true), action_width(900.0, 2, 120.0, false));
        assert_eq!(action_width(900.0, 2, 120.0, false), 120.0);
        assert_eq!(action_width(500.0, 3, 160.0, false), ((500.0_f32 * 0.78 - 20.0) / 3.0).floor());
    }

    #[test]
    fn shoulder_tabs_last_a_few_frames() {
        TABS_AT.store(1000, Ordering::Relaxed);
        assert!(shoulder_tabs(1000) && shoulder_tabs(1200));
        assert!(!shoulder_tabs(1300));
    }

    /// mB: two sheets with tabs (the trade over the Party sheet): only the topmost turns its tabs
    #[test]
    fn only_the_topmost_sheet_turns_its_tabs() {
        let mut t = TabsTop::default();
        // the first frame: none known yet
        t.offer(10, 2000);
        assert!(t.turns(10, 2000));
        t.offer(10, 4100);
        assert!(t.turns(10, 4100));
        // the next frames: the trade (built last) turns, the party under it does not
        for now in [27, 44] {
            t.offer(now, 2000);
            assert!(!t.turns(now, 2000));
            t.offer(now, 4100);
            assert!(t.turns(now, 4100));
        }
        // the trade gone: the party turns again from the frame after
        t.offer(61, 2000);
        t.offer(78, 2000);
        assert!(t.turns(78, 2000));
    }

    #[test]
    fn the_flag_is_taken_once() {
        SHEET_DRAWN.store(true, Ordering::Relaxed);
        assert!(take_sheet_drawn());
        assert!(!take_sheet_drawn());
    }
}

#[cfg(test)]
mod kg_tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// kg: a list whose pick stays the same every frame (the identify list, the guild's members, the mailbox, the
    /// party list) keeps a scroll away from the pick; a new pick is brought into view. Failed on the old rows()
    #[test]
    fn a_scroll_away_from_a_pick_that_stays_is_not_pulled_back() {
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.points_per_unit = 2.0 / 3.0;
        let mut state = StateCache::new();
        let ids = (WidgetId(990_001), WidgetId(990_002));
        let area = Rect::new(100.0, 100.0, 500.0, 300.0);
        let mut offset = 0;
        let mut frame = |offset: &mut usize, keep: Option<usize>| {
            let mut ui = test_frame(&mut ctx, &mut state);
            rows(&mut ui, ids, 990_100, 20, area, 66.0, offset, 30, keep)
        };
        frame(&mut offset, Some(0));
        assert_eq!(offset, 0);
        // scrolled (an arrow, the wheel, the right stick) with the pick still on the first row
        offset = 10;
        frame(&mut offset, Some(0));
        frame(&mut offset, Some(0));
        assert_eq!(offset, 10, "pulled back to the pick");
        // a new pick: into view
        frame(&mut offset, Some(25));
        assert!(offset + 4 >= 25 && offset <= 25, "{offset}");
        assert_eq!(in_view(10, 3, 4), 3);
        assert_eq!(in_view(10, 20, 4), 17);
        assert_eq!(in_view(10, 12, 4), 10);
    }
}

/// ux: a sheet over the menu this frame (Item Info opened from Items): the menu leaves its ✕ out ("one ✕ per screen";
/// two showed, ig-b-02). Set by the sheet each frame it draws; read by the menu the frame after
static COVERED_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// ux: the sheet drawn now covers the menu's ✕
pub fn cover_menu_close(ui: &UiFrame) {
    // a clock that runs (tests' frames are at 0: never covered there)
    if ui.ctx.now_ms > 0 {
        COVERED_AT.store(ui.ctx.now_ms, std::sync::atomic::Ordering::Relaxed);
    }
}

/// ul: a window's own ✕ (storage, the shop) unless a sheet over it (Item Info) has the screen's one ✕; true when
/// tapped
pub fn close_unless_covered(ui: &mut UiFrame, id: WidgetId, r: Rect) -> bool {
    !menu_close_covered(ui) && glass::close(ui, id, r)
}

/// ux: whether a sheet covered the menu's ✕ in the last frames
pub fn menu_close_covered(ui: &UiFrame) -> bool {
    let at = COVERED_AT.load(std::sync::atomic::Ordering::Relaxed);
    at != 0 && ui.ctx.now_ms >= at && ui.ctx.now_ms - at <= 120
}
