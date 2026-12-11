//! s111 (handheld): Kafra storage in the glass look, the Items page's style. One sheet over the screen's middle:
//! the kinds (All, Usable, Equip, Etc) and the order across its top, the bag (or the cart, while one is on) on the
//! left and the storage on the right, each a list of large rows with the game's icons, names and amounts, the
//! storage's fill (x / 600) and the bag's weight in their captions. A tap picks a row, a double tap moves the whole
//! stack across, the action button under the lists asks how many first (the whole stack to start with). The
//! amount question (ux: the shared picker, amount.rs): Left/Right one, Up/Down ten, LT one, RT all, Enter moves.
//!
//! Controller (console.rs sends these keys while it is up): the D-pad walks a list (Left/Right go between the two),
//! A asks how many (A again moves: A-A moves the whole stack; a single item moves at once), B steps back or closes,
//! LB/RB the kinds, LT/RT a page (one / all in the amount question), X the order, Y the bag or the cart, R3 the item's
//! information. The server's packets are the old window's: the same moves (0x0364, 0x0365, 0x0129, 0x0128,
//! 0x00f7 to close); guild storage comes through the same lists.
//!
//! sv: a search over both lists; "Stash" (Start while on the bag) puts away what the rules pick and "Take all"
//! (Start while on the storage) the stacks shown, each through a preview sheet (storage_stash.rs); an item's stash
//! mark (rules, always, never, restock) on the footer's pill or L3, shown as a tag on its row; the amount question
//! takes typed digits (a tap on the amount brings the keyboard up; d57b keeps the popup under the finger); the
//! storage's fill as a bar under its caption, "Guild storage" at a guild's.
//!
//! ig (playtest, d57g: "how do I look at the info of an item on touch?"): on touch a tap picks (the details strip), a
//! hold (long press) opens the item's full sheet (description, cards, refine, the comparison: item_info_window), a
//! double tap moves the whole stack, and a drag of an icon onto the other pane moves it: a stack asks how many (the
//! whole stack filled in, so OK is one tap), a single item goes at once. Grid cells and list rows alike. Controller
//! and desktop as before (R3 / C the sheet, A the move).
use crate::BuildCtx;
use crate::glass;
use crate::helper::format::format_thousands;
use nostalre_game::character::Character;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::item::Item;
use nostalre_ui::context::PhysicalKeyCode as KeyCode;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

use super::storage_stash::{self, Sheet, SheetKind};
use super::storage_window::STORAGE_WINDOW_ID;

const CLOSE_ID: WidgetId = WidgetId(3840);
/// mH-1: the six kinds (bag_view) and Equip's slot chips
const KIND_BASE: u32 = 15200; // 15200..15205
const CHIP_BASE: u32 = 15210; // 15210..15219
/// sv: the search, Stash, Take all, the mark pill, the amount's field
const SEARCH_ID: WidgetId = WidgetId(15220);
const STASH_ID: WidgetId = WidgetId(15221);
const TAKE_ID: WidgetId = WidgetId(15222);
const MARK_ID: WidgetId = WidgetId(15223);
const AMOUNT_ID: WidgetId = WidgetId(15224);
const SEARCH_CLEAR_ID: WidgetId = WidgetId(15225);
const VIEW_ID: WidgetId = WidgetId(15226);
const DETAILS_ID: WidgetId = WidgetId(15227);
/// sv: the grid's cells: the bag's 15660.., the storage's 15730..
const LEFT_CELL_BASE: u32 = 15660;
const RIGHT_CELL_BASE: u32 = 15730;
const MAX_CELLS: usize = 70;
const SORT_ID: WidgetId = WidgetId(3845);
const SOURCE_BASE: u32 = 3846; // 3846 bag, 3847 cart
const LEFT_SCROLL: (WidgetId, WidgetId) = (WidgetId(3848), WidgetId(3849));
const RIGHT_SCROLL: (WidgetId, WidgetId) = (WidgetId(3850), WidgetId(3851));
const ACTION_ID: WidgetId = WidgetId(3852);
const STEP_BASE: u32 = 3853; // 3853..3856: −10 −1 +1 +10
const PICK_OK_ID: WidgetId = WidgetId(3857);
const PICK_CANCEL_ID: WidgetId = WidgetId(3858);
const PICK_ALL_ID: WidgetId = WidgetId(3859);
/// ux: the amount picker's slider
const SLIDER_ID: WidgetId = WidgetId(15228);
const LEFT_ROW_BASE: u32 = 3860; // 3860..3879
const RIGHT_ROW_BASE: u32 = 3880; // 3880..3899
const MAX_ROWS: usize = 20;

use crate::bag_view::{self, KIND_TABS};
/// mH-1: the orders: as stored, by kind, by name, by weight, newest first (bag_view)
pub(crate) const SORTS: [&str; 5] = bag_view::STORAGE_SORT_LABELS;
/// The bag's most kinds of items (the client's own refusal, as the old window's)
const BAG_KINDS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pane {
    /// The bag or the cart
    #[default]
    Carried,
    Storage,
}

/// Where a move goes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Move {
    Deposit { from_cart: bool },
    Withdraw { to_cart: bool },
}

impl Move {
    pub(crate) fn event(self, index: u16, count: i16) -> GameEvent {
        match self {
            Move::Deposit { from_cart: false } => GameEvent::RequestMoveItemBodyToStore { index, count },
            Move::Deposit { from_cart: true } => GameEvent::RequestMoveItemCartToStore { index, count },
            Move::Withdraw { to_cart: false } => GameEvent::RequestMoveItemStoreToBody { index, count },
            Move::Withdraw { to_cart: true } => GameEvent::RequestMoveItemStoreToCart { index, count },
        }
    }

    fn verb(self) -> &'static str {
        match self {
            Move::Deposit { .. } => "Store",
            Move::Withdraw { to_cart: false } => "Take",
            Move::Withdraw { to_cart: true } => "To cart",
        }
    }
}

/// The amount question: for the item at `index` (as long as it is still that item)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Picker {
    pub mv: Move,
    pub index: u16,
    pub item_id: u32,
    pub count: i16,
    pub max: i16,
    /// sv: digits were typed (the next one adds to them)
    pub typed: bool,
}

impl Picker {
    pub(crate) fn step(&mut self, by: i16) {
        if by != 0 {
            self.typed = false;
        }
        self.count = self.count.saturating_add(by).clamp(1, self.max.max(1));
    }

    /// sv: digits typed: the amount, no more than the stack (at least one)
    pub(crate) fn type_digits(&mut self, digits: &str) {
        let text = if self.typed { format!("{}{digits}", self.count) } else { digits.to_string() };
        let n = text.parse::<i64>().unwrap_or(i64::MAX).clamp(1, i64::from(self.max.max(1)));
        self.count = n as i16;
        self.typed = true;
    }
}

pub struct StorageGlass {
    /// mH-1: a bag_view stop (All, Usable, Equip and its slots, Cards, Etc, Favourites) and an order; both kept in
    /// Character's bag prefs (config.json)
    pub(crate) kind: u8,
    pub(crate) sort: u8,
    pub(crate) cart: bool,
    pub(crate) focus: Pane,
    pick: [usize; 2],
    offset: [usize; 2],
    pub(crate) picker: Option<Picker>,
    rows: usize,
    /// sv: the search over both lists (a name's part, any case)
    pub(crate) search: TextInput,
    /// sv: the Stash or Take all sheet, while up
    pub(crate) sheet: Option<Sheet>,
    /// ux: the amount question's picker (the shared one), following `picker`
    amount: Option<crate::amount::Amount>,
    /// sv: the icon grid is up (this frame's; Character's `storage_grid`, else by the screen's shape) and its
    /// columns per pane and rows shown, from the last frame drawn
    pub(crate) grid: bool,
    grid_cols: [usize; 2],
    /// kg: the last frame's layout (the tests' measure)
    pub(crate) metrics: SheetMetrics,
    /// ig: an icon pressed on touch, dragged (once past a few units) toward the other pane
    pub(crate) grab: Option<Grab>,
    /// ig: the two panes' rects this frame (where a drag lands)
    pane_rects: [Rect; 2],
    /// nm: the player's job this frame (the upgrade arrows)
    job: u16,
}

/// ig: an icon held under the finger: from which pane, which stack (its index while it is still that item), where the
/// press was and whether it has moved far enough to be a drag
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Grab {
    pub pane: Pane,
    pub index: u16,
    pub item_id: u32,
    pub from: (f32, f32),
    pub active: bool,
    pub icon: Option<String>,
}

/// ig: how far (units) a press moves before it is a drag (the long press gives up past 8)
pub(crate) const DRAG_START: f32 = 12.0;

/// kg: what the last frame laid out: the compact (upright) sheet, a kind tab's width, a list row's room for the name
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SheetMetrics {
    pub compact: bool,
    pub tab_w: f32,
    pub name_room: f32,
    pub search_inline: bool,
}

impl Default for StorageGlass {
    fn default() -> Self {
        Self {
            kind: 0,
            sort: 0,
            cart: false,
            focus: Pane::Carried,
            pick: [0; 2],
            offset: [0; 2],
            picker: None,
            rows: 0,
            search: TextInput::new(24, false),
            sheet: None,
            amount: None,
            grid: false,
            grid_cols: [1; 2],
            metrics: SheetMetrics::default(),
            grab: None,
            pane_rects: [Rect::new(0.0, 0.0, 0.0, 0.0); 2],
            job: 0,
        }
    }
}

/// The keys this frame (the keyboard's, or the controller's as console.rs sends them)
#[derive(Debug, Default, Clone)]
pub(crate) struct GlassKeys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    pub page_up: bool,
    pub page_down: bool,
    pub kind_prev: bool,
    pub kind_next: bool,
    /// kg: the kind's sub-filters (Equip's slots): Comma / Period (a controller's View held + LB/RB or LT/RT)
    pub sub_prev: bool,
    pub sub_next: bool,
    pub sort: bool,
    pub source: bool,
    pub info: bool,
    /// sv: Start (Space): Stash from the bag, Take all from the storage
    pub stash: bool,
    /// sv: L3 (M): the picked item's stash mark one step on
    pub mark: bool,
    /// sv: digits typed (the amount question)
    pub digits: Option<String>,
    /// fx2 (rv2 F13): the right stick's lines this frame (down positive): the lists scroll a row a line
    pub stick: i32,
}

impl GlassKeys {
    fn read(ui: &UiFrame) -> Self {
        let c = &ui.ctx;
        let code = |k| c.pressed_codes.contains(&k);
        Self {
            up: c.key_up,
            down: c.key_down,
            left: c.key_left,
            right: c.key_right,
            enter: c.key_enter,
            page_up: code(KeyCode::PageUp),
            page_down: code(KeyCode::PageDown),
            kind_prev: code(KeyCode::BracketLeft),
            kind_next: code(KeyCode::BracketRight),
            sub_prev: code(KeyCode::Comma),
            sub_next: code(KeyCode::Period),
            sort: code(KeyCode::KeyS),
            source: code(KeyCode::KeyY),
            info: code(KeyCode::KeyC),
            stash: code(KeyCode::Space),
            mark: code(KeyCode::KeyM),
            digits: {
                let d: String = c.typed_chars.iter().filter(|ch| ch.is_ascii_digit()).collect();
                (!d.is_empty()).then_some(d)
            },
            stick: 0,
        }
    }

    /// The search being typed in: its letters are the field's, not the sheet's keys
    fn typing(mut self) -> Self {
        (self.sort, self.source, self.info, self.stash, self.mark, self.kind_prev, self.kind_next, self.digits) = (false, false, false, false, false, false, false, None);
        (self.sub_prev, self.sub_next) = (false, false);
        self
    }
}

/// kg: one line of a grid pane: a section's header (the All tab: Usable, Equipment, Cards, Etc and how many stacks)
/// or a row of cells (the items `start..start + len` of the pane's list)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GridLine {
    Header { section: u8, count: usize },
    Cells { start: usize, len: usize },
}

/// kg: a grid pane's lines for items whose sections (`sections[i]`, the list grouped) are given: with `headers`, a
/// header before each section and its rows of `cols` cells; without, rows of `cols` straight through
pub(crate) fn grid_lines(sections: &[u8], cols: usize, headers: bool) -> Vec<GridLine> {
    let cols = cols.max(1);
    let mut lines = Vec::new();
    let mut start = 0;
    while start < sections.len() {
        let end = if headers {
            let s = sections[start];
            let n = sections[start..].iter().take_while(|&&x| x == s).count();
            lines.push(GridLine::Header { section: s, count: n });
            start + n
        } else {
            sections.len()
        };
        let mut at = start;
        while at < end {
            let len = cols.min(end - at);
            lines.push(GridLine::Cells { start: at, len });
            at += len;
        }
        start = end;
    }
    lines
}

/// kg: the line (an index into `lines`) and column of item `at`
pub(crate) fn grid_line_of(lines: &[GridLine], at: usize) -> Option<(usize, usize)> {
    lines.iter().enumerate().find_map(|(n, l)| match *l {
        GridLine::Cells { start, len } if (start..start + len).contains(&at) => Some((n, at - start)),
        _ => None,
    })
}

/// kg: the grid's Up/Down (the row of cells above or below, headers skipped, the column kept or the row's last
/// cell), LT/RT (`page` rows of cells) and Left/Right inside a row; `None` when Left/Right goes off the row's edge
/// (the other pane)
pub(crate) fn grid_move(lines: &[GridLine], at: usize, page: usize, k: &GlassKeys) -> Option<usize> {
    let Some((line, col)) = grid_line_of(lines, at) else {
        return Some(at);
    };
    let rows: Vec<(usize, usize)> = lines
        .iter()
        .filter_map(|l| match *l {
            GridLine::Cells { start, len } => Some((start, len)),
            GridLine::Header { .. } => None,
        })
        .collect();
    let row = lines[..line].iter().filter(|l| matches!(l, GridLine::Cells { .. })).count();
    let len = rows[row].1;
    let to = |r: usize| {
        let (s, l) = rows[r];
        s + col.min(l - 1)
    };
    if k.left {
        return (col > 0).then(|| at - 1);
    }
    if k.right {
        return (col + 1 < len).then(|| at + 1);
    }
    let last = rows.len() - 1;
    Some(if k.up {
        to(row.saturating_sub(1))
    } else if k.down {
        to((row + 1).min(last))
    } else if k.page_up {
        to(row.saturating_sub(page.max(1)))
    } else if k.page_down {
        to((row + page.max(1)).min(last))
    } else {
        at
    })
}

/// kg: a line's height in the grid: a header's or a row of cells'
fn line_h(line: &GridLine, cell: f32, header: f32) -> f32 {
    match line {
        GridLine::Header { .. } => header,
        GridLine::Cells { .. } => cell,
    }
}

/// kg: the grid's scroll for `lines` in `h`: (the offset kept in range with line `keep` shown when given, its header
/// too when it heads a section; the lines shown from that offset; the largest offset)
pub(crate) fn grid_scroll(lines: &[GridLine], offset: usize, keep: Option<usize>, h: f32, cell: f32, header: f32, gap: f32) -> (usize, usize, usize) {
    let fits = |from: usize, to: usize| -> bool {
        let used: f32 = lines[from..=to].iter().map(|l| line_h(l, cell, header) + gap).sum::<f32>() - gap;
        used <= h + 0.5
    };
    let n = lines.len();
    if n == 0 {
        return (0, 0, 0);
    }
    let mut max = n - 1;
    while max > 0 && fits(max - 1, n - 1) {
        max -= 1;
    }
    let mut offset = offset.min(max);
    if let Some(keep) = keep {
        // a section's first row brings its header along
        let top = if keep > 0 && matches!(lines[keep - 1], GridLine::Header { .. }) { keep - 1 } else { keep };
        if top < offset {
            offset = top;
        }
        while offset < keep && !fits(offset, keep) {
            offset += 1;
        }
    }
    let mut shown = 0;
    while offset + shown < n && fits(offset, offset + shown) {
        shown += 1;
    }
    (offset, shown.max(1), max)
}

/// sv: how many cells of `cell` (and `gap` between) fit `w` by `h`: (columns, rows)
pub(crate) fn grid_fit(w: f32, h: f32, cell: f32, gap: f32) -> (usize, usize) {
    let n = |len: f32| (((len + gap) / (cell + gap)).floor() as usize).max(1);
    (n(w), n(h))
}

/// sv: `items` whose name holds `search` (any case); all of them for an empty search
pub(crate) fn searched<'a>(items: Vec<&'a Item>, search: &str) -> Vec<&'a Item> {
    let want = search.trim().to_lowercase();
    if want.is_empty() {
        return items;
    }
    items.into_iter().filter(|i| i.name.to_lowercase().contains(&want)).collect()
}

/// The bag, the cart or the storage as the sheet lists it: the kind picked, in the order picked (mH-1: bag_view's)
pub(crate) fn listed<'a>(items: &'a [Item], kind: u8, sort: u8, favourites: &std::collections::HashSet<u32>) -> Vec<&'a Item> {
    bag_view::listed(items, kind, sort, favourites)
}

impl StorageGlass {
    pub fn is_asking(&self) -> bool {
        self.picker.is_some()
    }

    /// Escape: out of the Stash / Take all sheet or the amount question; true when one was up
    pub fn back(&mut self) -> bool {
        self.sheet.take().is_some() || self.picker.take().is_some()
    }

    /// The storage closed: the next opening starts on the bag, the question gone
    pub fn reset(&mut self) {
        self.picker = None;
        self.sheet = None;
        self.grab = None;
        self.search.text.clear();
        self.search.cursor_pos = 0;
        self.focus = Pane::Carried;
        self.pick = [0; 2];
        self.offset = [0; 2];
    }

    fn carried<'a>(&self, c: &'a Character) -> &'a [Item] {
        if self.cart { c.cart.all_items() } else { c.inventory.all_items() }
    }

    /// A pane's list: the kind, the order, the search
    pub(crate) fn list<'a>(&self, c: &'a Character, pane: Pane) -> Vec<&'a Item> {
        let items = match pane {
            Pane::Carried => listed(self.carried(c), self.kind, self.sort, &c.bag.favourites),
            Pane::Storage => listed(c.storage.all_items(), self.kind, self.sort, &c.bag.favourites),
        };
        let mut items = searched(items, &self.search.text);
        // kg: the All grid in sections (Usable, Equipment, Cards, Etc), the order kept inside each
        if self.sectioned() {
            items.sort_by_key(|i| bag_view::kind_rank(i));
        }
        items
    }

    /// kg: the grid's All tab shows its items in sections under small headers
    pub(crate) fn sectioned(&self) -> bool {
        self.grid && self.kind == bag_view::ALL
    }

    /// kg: a pane's grid lines (headers and rows of cells) for its list as it stands
    pub(crate) fn lines(&self, items: &[&Item], pane: Pane) -> Vec<GridLine> {
        let sections: Vec<u8> = items.iter().map(|i| bag_view::kind_rank(i)).collect();
        grid_lines(&sections, self.grid_cols[pane as usize], self.sectioned())
    }

    /// sv: the sheet's plan as things now stand
    pub(crate) fn prepared(&self, c: &Character, kind: SheetKind) -> storage_stash::Prepared {
        match kind {
            SheetKind::Stash => storage_stash::prepare_stash(c, self.cart),
            SheetKind::Take => storage_stash::prepare_take(c, self.cart, &self.list(c, Pane::Storage)),
        }
    }

    /// sv: Stash from the carried pane, Take all from the storage's
    pub(crate) fn open_sheet(&mut self) {
        let kind = if self.focus == Pane::Storage { SheetKind::Take } else { SheetKind::Stash };
        self.sheet = Some(Sheet::new(kind));
    }

    /// The move for `item` in `pane`, or what stops it (the bag full)
    pub(crate) fn begin(&mut self, c: &Character, pane: Pane, item: &Item, whole: bool) -> Vec<GameEvent> {
        let mv = match pane {
            Pane::Carried => Move::Deposit { from_cart: self.cart },
            Pane::Storage => Move::Withdraw { to_cart: self.cart },
        };
        if mv == (Move::Withdraw { to_cart: false }) {
            let new_kind = !c
                .inventory
                .all_items()
                .iter()
                .any(|i| i.item_id == item.item_id && i.item_type.is_stackable());
            if new_kind && c.inventory.all_items().len() >= BAG_KINDS {
                return vec![GameEvent::ShowSystemMessage { message: "Your bag is full.".to_string() }];
            }
        }
        let max = item.count.max(1);
        if whole || max == 1 {
            return vec![mv.event(item.index, max)];
        }
        self.picker = Some(Picker { mv, index: item.index, item_id: item.item_id, count: max, max, typed: false });
        self.amount = None;
        Vec::new()
    }

    /// The asked item as it now stands; `None` once it is gone or another took its place
    fn asked<'a>(&self, c: &'a Character) -> Option<(&'a Item, Picker)> {
        let p = self.picker?;
        let items = match p.mv {
            Move::Deposit { from_cart: false } => c.inventory.all_items(),
            Move::Deposit { from_cart: true } => c.cart.all_items(),
            Move::Withdraw { .. } => c.storage.all_items(),
        };
        items
            .iter()
            .find(|i| i.index == p.index && i.item_id == p.item_id && i.count > 0)
            .map(|i| (i, p))
    }

    /// The keys on the lists (not the question); the events they start
    pub(crate) fn list_keys(&mut self, c: &Character, k: &GlassKeys) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if k.kind_next || k.kind_prev {
            // sv: a whole kind at a time (Equip's slot chips by touch)
            self.kind = bag_view::step_tab(self.kind, k.kind_next);
            self.pick = [0; 2];
            self.offset = [0; 2];
        }
        // kg: View held + LB/RB (or LT/RT): the kind's sub-filters (Equip's slot chips); fx2 (rv2 F13): LT / RT on
        // their own too (the window's second level, "Filter", as in every window); they no longer page (the right
        // stick scrolls)
        let (sub_next, sub_prev) = (k.sub_next || k.page_down, k.sub_prev || k.page_up);
        if (sub_next || sub_prev) && bag_view::has_subs(self.kind) {
            self.kind = bag_view::step_sub(self.kind, sub_next);
            self.pick = [0; 2];
            self.offset = [0; 2];
        }
        let k = &GlassKeys { page_up: false, page_down: false, ..k.clone() };
        if k.sort {
            self.sort = (self.sort + 1) % bag_view::SORTS;
        }
        if k.source && c.cart_design.is_some() {
            self.cart = !self.cart;
            self.pick[0] = 0;
            self.offset[0] = 0;
        } else if k.source {
            // sv: Y without a cart: the grid or the list
            self.grid = !self.grid;
            events.push(GameEvent::StorageGridChanged { grid: self.grid });
        }
        if self.grid {
            // sv: the grid: Left/Right a cell, out of a row's edge into the other pane (kg: rows end at a section's
            // end too)
            let slot = self.focus as usize;
            let items = self.list(c, self.focus);
            let len = items.len();
            let lines = self.lines(&items, self.focus);
            let at = self.pick[slot].min(len.saturating_sub(1));
            if k.left {
                match grid_move(&lines, at, 1, k) {
                    Some(to) if len > 0 => self.pick[slot] = to,
                    _ if self.focus == Pane::Storage => self.focus = Pane::Carried,
                    _ => {}
                }
            }
            if k.right {
                match grid_move(&lines, at, 1, k) {
                    Some(to) if len > 0 => self.pick[slot] = to,
                    _ if self.focus == Pane::Carried => self.focus = Pane::Storage,
                    _ => {}
                }
            }
        } else {
            if k.left {
                self.focus = Pane::Carried;
            }
            if k.right {
                self.focus = Pane::Storage;
            }
        }
        let pane = self.focus;
        let slot = pane as usize;
        let items = self.list(c, pane);
        let len = items.len();
        if k.stash {
            self.open_sheet();
            return events;
        }
        if len > 0 {
            let page = self.rows.max(1);
            let at = self.pick[slot].min(len - 1);
            let at = if self.grid {
                // kg: Up/Down and LT/RT over the rows of cells, the section headers skipped
                let only = GlassKeys { left: false, right: false, ..k.clone() };
                grid_move(&self.lines(&items, pane), at, page, &only).unwrap_or(at)
            } else if k.up {
                at.checked_sub(1).unwrap_or(len - 1)
            } else if k.down {
                (at + 1) % len
            } else if k.page_up {
                at.saturating_sub(page)
            } else if k.page_down {
                (at + page).min(len - 1)
            } else {
                at
            };
            // fx2 (rv2 F13): the right stick a row (a grid's line of cells) a line
            let mut at = at;
            for _ in 0..k.stick.unsigned_abs().min(50) {
                let step = GlassKeys { up: k.stick < 0, down: k.stick > 0, ..Default::default() };
                at = if self.grid {
                    grid_move(&self.lines(&items, pane), at, page, &step).unwrap_or(at)
                } else if k.stick < 0 {
                    at.saturating_sub(1)
                } else {
                    (at + 1).min(len - 1)
                };
            }
            self.pick[slot] = at;
            if k.enter
                && let Some(item) = items.get(at)
            {
                let item = (*item).clone();
                events.extend(self.begin(c, pane, &item, false));
            }
            if k.info
                && let Some(item) = items.get(at)
            {
                events.push(GameEvent::ShowItemInfoDirect { item: Box::new((*item).clone()) });
            }
            if k.mark
                && let Some(item) = items.get(at)
            {
                events.push(GameEvent::StashMarkCycled { item_id: item.item_id });
            }
        }
        events
    }

    /// The keys on the amount question: Left/Right one, Up/Down ten, LT one, RT all, Enter moves
    pub(crate) fn picker_keys(&mut self, c: &Character, k: &GlassKeys) -> Vec<GameEvent> {
        let Some((_, mut p)) = self.asked(c) else {
            self.picker = None;
            return Vec::new();
        };
        let by = if k.right {
            1
        } else if k.left {
            -1
        } else if k.up {
            10
        } else if k.down {
            -10
        } else {
            0
        };
        p.step(by);
        // ux: LT one, RT the whole stack
        if k.page_up {
            p.step(-p.count);
        }
        if k.page_down {
            p.step(p.max);
        }
        // sv: typed digits: the amount (the first replaces the whole stack's, the next add to it)
        if let Some(d) = &k.digits {
            p.type_digits(d);
        }
        if k.enter {
            self.picker = None;
            return vec![p.mv.event(p.index, p.count)];
        }
        self.picker = Some(p);
        Vec::new()
    }

    pub fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // sv: the amount's field gives the focus back once its question is gone
        if self.picker.is_none() && ui.focused() == Some(AMOUNT_ID) {
            ui.set_focus(STORAGE_WINDOW_ID);
        }
        if self.picker.is_none() {
            self.amount = None;
        }
        self.job = ctx.job_class;
        // mH-1: the kind and order as kept
        self.kind = ctx.character.bag.storage_filter.min(bag_view::STOPS - 1);
        self.sort = ctx.character.bag.storage_sort.min(bag_view::SORTS - 1);
        let c = &*ctx.character;
        if c.cart_design.is_none() {
            self.cart = false;
        }
        // sv: the grid (as picked, else on a wide screen) or the list
        let (sw0, sh0) = (ui.ctx.screen_width, ui.ctx.screen_height);
        self.grid = c.bag.storage_grid.unwrap_or_else(|| default_grid(sw0, sh0));
        // the focus on a list that has something, when the one it was on emptied (everything moved across)
        if self.picker.is_none() && self.sheet.is_none() {
            let len = |pane: Pane| self.list(c, pane).len();
            let other = if self.focus == Pane::Carried { Pane::Storage } else { Pane::Carried };
            if len(self.focus) == 0 && len(other) > 0 {
                self.focus = other;
            }
        }
        // sv: the search being typed: its letters are the field's; Enter (Return) puts the keyboard away
        let mut searching = ui.focused() == Some(SEARCH_ID);
        // kb: a controller's View tap (F): the search takes the focus (the on-screen keyboard comes up for it)
        if !searching && self.picker.is_none() && self.sheet.is_none() && ui.ctx.pressed_codes.contains(&KeyCode::KeyF) {
            ui.set_focus(SEARCH_ID);
            searching = true;
        }
        let mut keys = GlassKeys::read(ui);
        // fx2 (rv2 F13): the right stick scrolls the focused pane (it took LT / RT's paging)
        if self.picker.is_none() && self.sheet.is_none() {
            keys.stick = crate::glass_sheet::stick_lines(ui, LEFT_SCROLL.0);
        }
        if searching {
            keys = keys.typing();
            if keys.enter {
                keys.enter = false;
                ui.set_focus(STORAGE_WINDOW_ID);
            }
        }
        if ui.focused() == Some(AMOUNT_ID) {
            // the amount field takes its own digits
            keys.digits = None;
            (keys.left, keys.right) = (false, false);
        }
        let mut prepared = self.sheet.map(|sh| self.prepared(c, sh.kind));
        if let (Some(sheet), Some(p)) = (&mut self.sheet, &prepared) {
            let (ev, done) = storage_stash::keys(sheet, c, p, keys.up, keys.down, keys.sort, keys.enter);
            events.extend(ev);
            if done {
                self.sheet = None;
                prepared = None;
            }
        } else if self.picker.is_some() {
            events.extend(self.picker_keys(c, &keys));
        } else {
            events.extend(self.list_keys(c, &keys));
            if self.sheet.is_some() {
                prepared = self.sheet.map(|sh| self.prepared(c, sh.kind));
            }
        }

        // fx2 (rv2 F11): upright the storage covers the deck (the whole screen's height), as the menu and the shop do
        let (sw, sh) = (ui.ctx.screen_width, crate::glass_sheet::full_height(ui.ctx.screen_height));
        let touch = ui.touch_min().max(44.0).ceil();
        let overhang = (touch * 0.25).ceil();
        // kg: upright (a narrow screen) the sheet takes the screen's width but the ✕'s overhang, the kinds go up into
        // its header band and the lists' rows wrap their names
        let compact = compact_sheet(sw);
        let side = if compact { overhang + 6.0 } else { touch * 0.9 + overhang };
        let w = (sw - 2.0 * side).min(1180.0).max(320.0).floor();
        let max_h = if compact { f32::MAX } else { crate::glass_sheet::FULL_SHEET.1 };
        let h = (sh - 16.0 - 2.0 * overhang).min(max_h).max(240.0).floor();
        let rect = glass::centred(sw / 2.0, sh / 2.0, w, h);
        let x_rect = glass::close_rect(rect, touch);
        let window = glass::union(rect, ui.touch_hit(x_rect));
        glass::veil(ui);
        ui.ensure_in_z_order_with(STORAGE_WINDOW_ID, WindowOrder::Foreground);
        ui.window_fixed(STORAGE_WINDOW_ID, window.w, window.h, window.x, window.y);
        ui.interact(STORAGE_WINDOW_ID, window);
        let pad_mode = ui.ctx.pad_labels;
        let title = match (compact, c.storage.guild) {
            (true, _) => "",
            (false, true) => "Guild storage",
            (false, false) => "Storage",
        };
        let body = glass::sheet(ui, rect, title);
        // fy2 (rv4 S1): a full sheet: the HUD waits under it
        crate::glass_sheet::cover_screen();
        let pad = 16.0;
        let gap = 14.0;
        let top = body.y + 12.0;
        let bottom = rect.y + rect.h - pad;
        let asking = self.picker.is_some() || self.sheet.is_some();

        // the kinds and the order (mH-1: six kinds, Equip's slots as chips under them)
        let n_tabs = KIND_TABS.len() as f32;
        let tab_gap = if compact { 6.0 } else { 8.0 };
        let (tab_y, tab_h, tabs_w) = if compact {
            // the header band, left of the ✕
            let hh = glass::header_height(ui);
            (rect.y + 5.0, (hh - 8.0).floor(), x_rect.x - 6.0 - (rect.x + pad))
        } else {
            (top, touch, w * if w < 1100.0 { 0.5 } else { 0.6 })
        };
        let tab_w = ((tabs_w - (n_tabs - 1.0) * tab_gap) / n_tabs).min(130.0).floor();
        self.metrics.compact = compact;
        self.metrics.tab_w = tab_w;
        let on_tab = bag_view::tab_of(self.kind);
        for (i, (label, stop)) in KIND_TABS.iter().enumerate() {
            let r = Rect::new(rect.x + pad + i as f32 * (tab_w + tab_gap), tab_y, tab_w, tab_h);
            let fav = *stop == bag_view::FAVOURITES;
            if glass::tab(ui, WidgetId(KIND_BASE + i as u32), r, if fav { "" } else { label }, on_tab == i) && !asking && on_tab != i {
                self.kind = *stop;
                self.pick = [0; 2];
                self.offset = [0; 2];
            }
            if fav {
                let ink = if on_tab == i { glass::WHITE } else { glass::GOLD };
                bag_view::star(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, (tab_h.min(touch) * 0.26).floor(), ink, true);
            }
        }
        // ux: the order's name with its icon (no "Order:"), the view as an icon (the one a tap turns to)
        let sort_label = SORTS[self.sort as usize];
        let x_glyph = pad_mode.then_some(crate::pad_glyph::PadGlyph::X);
        let y_glyph = pad_mode.then_some(crate::pad_glyph::PadGlyph::Y);
        let sw_ = bag_view::sort_pill_w(ui, touch, sort_label, 0.9, x_glyph);
        let sr = Rect::new(rect.x + rect.w - pad - sw_, top, sw_, touch);
        // sv: Grid / List beside the order
        let vw = bag_view::view_pill_w(touch, y_glyph);
        let vr = Rect::new(sr.x - 8.0 - vw, top, vw, touch);
        if bag_view::view_pill(ui, VIEW_ID, vr, self.grid, !asking, y_glyph) {
            self.grid = !self.grid;
            events.push(GameEvent::StorageGridChanged { grid: self.grid });
        }
        let sr_left = vr.x;
        if bag_view::sort_pill(ui, SORT_ID, sr, sort_label, 0.9, !asking, x_glyph) {
            self.sort = (self.sort + 1) % bag_view::SORTS;
        }
        // sv: the search, between the kinds and the order when there is room, else on a row of its own
        let tabs_end = if compact { rect.x + pad - 4.0 } else { rect.x + pad + n_tabs * (tab_w + tab_gap) };
        let inline = sr_left - 12.0 - tabs_end >= 150.0;
        self.metrics.search_inline = inline;
        // upright (narrow) it goes in the footer between Stash and the move, where the mark's pill would be (L3 and
        // the item pane in Items still mark), so the lists keep their rows
        let search_r = if inline {
            Rect::new(tabs_end + 4.0, top, sr_left - 12.0 - tabs_end - 4.0, touch)
        } else {
            let col_w = ((w - 2.0 * pad - gap) / 2.0).floor();
            let ax = rect.x + rect.w - pad - (col_w * 0.5).min(260.0).floor();
            let x = rect.x + pad + (glass::measure_bold(ui, "Take all", 0.9) + 30.0 + if pad_mode { 40.0 } else { 0.0 }).ceil() + 10.0;
            Rect::new(x, bottom - touch, (ax - 10.0 - x).max(60.0), touch)
        };
        glass::field(ui, SEARCH_ID, search_r, &mut self.search);
        if self.search.text.is_empty() && ui.focused() != Some(SEARCH_ID) {
            if pad_mode {
                // kb: View (a tap) puts the controller in the search
                use crate::pad_glyph::{PadGlyph, PadStyle};
                let x = crate::pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::View], search_r.x + 12.0, search_r.y + search_r.h / 2.0, 18.0, "", glass::INK_FAINT, 0.9, 1.0);
                glass::text(ui, x + 2.0, glass::baseline_in(ui, search_r, 0.9), "Search", glass::INK_FAINT, 0.9);
            } else {
                glass::text(ui, search_r.x + 14.0, glass::baseline_in(ui, search_r, 0.9), "Search", glass::INK_FAINT, 0.9);
            }
        } else if !self.search.text.is_empty() {
            // a small ✕ clears it
            let cs = (search_r.h - 12.0).floor();
            let cr = Rect::new(search_r.x + search_r.w - cs - 6.0, search_r.y + 6.0, cs, cs);
            if glass::close(ui, SEARCH_CLEAR_ID, cr) {
                self.search.text.clear();
                self.search.cursor_pos = 0;
                self.pick = [0; 2];
                self.offset = [0; 2];
                ui.set_focus(STORAGE_WINDOW_ID);
            }
        }

        // mH-1: Equip's slots
        let mut lists_top = top + touch + gap;
        if on_tab == 2 {
            let chip_h = (touch * 0.72).floor();
            let chips: Vec<(&str, u8)> = std::iter::once(("All", bag_view::EQUIP))
                .chain(bag_view::SLOTS.iter().enumerate().map(|(n, (l, _))| (*l, bag_view::slot_stop(n))))
                .collect();
            let mut strip = Rect::new(rect.x + pad, lists_top - gap + 6.0, w - 2.0 * pad, chip_h);
            if pad_mode {
                // kg: how a controller steps the slots (View held + LB/RB), right of the chips; the row lit while held
                use crate::pad_glyph::{self as pg, PadGlyph as G};
                // fx2 (rv2 F13): LT / RT, the window's second level (View + LB / RB still steps them)
                let glyphs = [G::LT, G::RT];
                let hw = pg::hint_width(ui, &glyphs, 18.0, "", 0.8);
                let ink = if ui.ctx.pad_sub_held { glass::BLUE_BOTTOM } else { glass::INK_SOFT };
                pg::hint(ui, pg::PadStyle::Xbox, &glyphs, strip.x + strip.w - hw, strip.y + strip.h / 2.0, 18.0, "", ink, 0.8, 1.0);
                strip.w -= hw + 12.0;
                if ui.ctx.pad_sub_held {
                    glass::focus_outline(ui, strip);
                }
            }
            if let Some(stop) = bag_view::chip_strip(ui, CHIP_BASE, strip, &chips, self.kind)
                && !asking
                && stop != self.kind
            {
                self.kind = stop;
                self.pick = [0; 2];
                self.offset = [0; 2];
            }
            lists_top += chip_h + 6.0;
        }
        // the two lists
        let foot_h = touch + 10.0;
        let col_w = ((w - 2.0 * pad - gap) / 2.0).floor();
        // sv: the grid's captions slimmer, so a fourth row of cells fits; fx2 (rv2 F38): slimmer still (a caption's
        // line and its bar), the rows get the room
        let caption_h = if self.grid { (touch * 0.6).floor().max(glass::line(ui, 1.0) + 10.0) } else { touch };
        // sv: the grid keeps a strip over the footer for the picked item's name and details; fx2 (rv2 F38): where
        // the search is up in the top row (landscape) the details sit in the footer's row instead
        let detail_h = if self.grid && !inline { (touch * 0.75).floor() } else { 0.0 };
        let list_h = bottom - foot_h - lists_top - caption_h - detail_h;
        let row_h = touch.max(52.0).ceil();
        let row_gap = 6.0;
        let rows = ((((list_h + row_gap) / (row_h + row_gap)).floor()) as usize).clamp(1, MAX_ROWS);
        self.rows = rows;
        let has_cart = c.cart_design.is_some();
        for pane in [Pane::Carried, Pane::Storage] {
            let slot = pane as usize;
            let x0 = rect.x + pad + slot as f32 * (col_w + gap);
            let col = Rect::new(x0, lists_top, col_w, caption_h + list_h);
            glass::face(ui, glass::inset(col, -4.0), 14.0);
            // the caption: what the list is and how full
            let cap = Rect::new(x0, lists_top, col_w, caption_h);
            let base = glass::baseline_in(ui, cap, 1.0);
            match pane {
                Pane::Carried => {
                    let mut x = x0 + 4.0;
                    // fx2 (rv2 F39): without a cart "Bag" is a plain caption as "Storage" is (a lone blue pill read as
                    // a button)
                    if !has_cart {
                        glass::text_bold(ui, x0 + 8.0, base, "Bag", glass::INK, 1.0);
                        x = x0 + 8.0 + glass::measure_bold(ui, "Bag", 1.0);
                    }
                    let labels: &[&str] = if has_cart { &["Bag", "Cart"] } else { &[] };
                    for (i, label) in labels.iter().enumerate() {
                        let lw = (glass::measure_bold(ui, label, 1.0) + 30.0).ceil();
                        let r = Rect::new(x, cap.y + 4.0, lw, cap.h - 8.0);
                        let on = (i == 1) == self.cart;
                        if glass::tab(ui, WidgetId(SOURCE_BASE + i as u32), r, label, on) && !asking && !on {
                            self.cart = i == 1;
                            self.pick[0] = 0;
                            self.offset[0] = 0;
                        }
                        x += lw + 6.0;
                    }
                    if has_cart && pad_mode {
                        x = crate::pad_glyph::hint(ui, crate::pad_glyph::PadStyle::Xbox, &[crate::pad_glyph::PadGlyph::Y], x + 2.0, cap.y + cap.h / 2.0, 18.0, "", glass::INK_SOFT, 0.8, 1.0);
                    }
                    let note = if self.cart {
                        format!("Wt {} · {} / {}", crate::helper::format::format_load(c.cart.weight, c.cart.max_weight), c.cart.count, c.cart.max_count)
                    } else {
                        let inv = &c.inventory;
                        format!("Wt {} · {} / {}", crate::helper::format::format_load(inv.weight, inv.max_weight), inv.all_items().len(), inv.slots)
                    };
                    let over = !self.cart && c.inventory.is_overweight();
                    glass::text_right(ui, x0 + col_w - 6.0, base, &note, if over { glass::WARN } else { glass::INK_SOFT }, 0.9);
                    // ul (audit: storage had a meter, the bag none): the weight as a bar, as Storage's fill (amber
                    // when overweight); between the tabs and the numbers, or under the numbers where that is short
                    let (wt, max_wt) = if self.cart { (c.cart.weight, c.cart.max_weight) } else { (c.inventory.weight, c.inventory.max_weight) };
                    if max_wt > 0 {
                        let ratio = (wt as f32 / max_wt as f32).clamp(0.0, 1.0);
                        let nw = glass::measure(ui, &note, 0.9);
                        let note_x = x0 + col_w - 6.0 - nw;
                        let between = note_x - 14.0 - (x + 10.0);
                        let bar = if between >= 40.0 {
                            Rect::new(x + 10.0, cap.y + cap.h / 2.0 - 3.0, between, 6.0)
                        } else {
                            Rect::new(note_x, cap.y + cap.h - 7.0, nw, 4.0)
                        };
                        let amber = over || (self.cart && ratio >= 0.9);
                        let (t, b) = if amber { (glass::rgba(250, 180, 90, 1.0), glass::WARN) } else { (glass::BLUE_TOP, glass::BLUE_BOTTOM) };
                        glass::bar(ui, bar, ratio, t, b);
                    }
                }
                Pane::Storage => {
                    glass::text_bold(ui, x0 + 8.0, base, if c.storage.guild { "Guild" } else { "Storage" }, glass::INK, 1.0);
                    let (cur, max) = (c.storage.cur_count, c.storage.max_count);
                    let note = format!("{cur} / {max}");
                    let full = max > 0 && cur >= max;
                    glass::text_right(ui, x0 + col_w - 6.0, base, &note, if full { glass::WARN } else { glass::INK_SOFT }, 1.0);
                    // sv: the fill as a bar under the caption (amber from 90%)
                    if max > 0 {
                        let ratio = f32::from(cur.max(0)) / f32::from(max);
                        let label_w = glass::measure_bold(ui, "Storage", 1.0) + 20.0;
                        let bw = (col_w - label_w - glass::measure(ui, &note, 1.0) - 28.0).max(0.0);
                        if bw >= 40.0 {
                            let bar = Rect::new(x0 + label_w, cap.y + cap.h / 2.0 - 3.0, bw, 6.0);
                            let (t, b) = if ratio >= 0.9 { (glass::rgba(250, 180, 90, 1.0), glass::WARN) } else { (glass::BLUE_TOP, glass::BLUE_BOTTOM) };
                            glass::bar(ui, bar, ratio, t, b);
                        }
                    }
                }
            }
            let items = self.list(c, pane);
            let len = items.len();
            self.pick[slot] = self.pick[slot].min(len.saturating_sub(1));
            // the picked row kept in sight after a key moved it
            if keys.up || keys.down || keys.page_up || keys.page_down || keys.left || keys.right || keys.stick != 0 {
                let at = self.pick[slot];
                if at < self.offset[slot] {
                    self.offset[slot] = at;
                } else if at >= self.offset[slot] + rows {
                    self.offset[slot] = at + 1 - rows;
                }
            }
            let area = Rect::new(x0, lists_top + caption_h, col_w, list_h);
            self.pane_rects[slot] = col;
            let scroll_ids = if pane == Pane::Carried { LEFT_SCROLL } else { RIGHT_SCROLL };
            if self.grid {
                events.extend(self.draw_grid(ui, ctx.data, c, pane, &items, area, touch, &keys, asking));
                if len == 0 {
                    let empty = if self.search.text.trim().is_empty() { "Nothing of this kind." } else { "Nothing by that name." };
                    glass::text(ui, x0 + 12.0, glass::baseline(ui, area.y + 12.0, glass::BODY), empty, glass::INK_FAINT, glass::BODY);
                }
                continue;
            }
            // kg: upright a slimmer scroll gutter (its arrows still take a full-size tap), the room going to names;
            // fx2 (rv2 F12): on touch the thin bar's (no arrows)
            let gutter = if glass::finger_lists(ui) { glass::list_gutter(ui) } else if compact { (touch * 0.6).floor() } else { row_h };
            self.offset[slot] = glass::scroll(ui, scroll_ids, area, gutter, (self.offset[slot], rows, len));
            let row_w = if len > rows { col_w - gutter - 8.0 } else { col_w };
            // the room a row leaves its name (draw_line_compact's; the wide row's for the record)
            self.metrics.name_room = if compact { row_w - (row_h - 8.0) - 20.0 } else { row_w - row_h - 80.0 };
            let focused = self.focus == pane;
            let base_id = if pane == Pane::Carried { LEFT_ROW_BASE } else { RIGHT_ROW_BASE };
            for r_i in 0..rows {
                let i = self.offset[slot] + r_i;
                let Some(item) = items.get(i) else {
                    break;
                };
                let r = Rect::new(x0, area.y + r_i as f32 * (row_h + row_gap), row_w, row_h);
                let resp = ui.interact(WidgetId(base_id + r_i as u32), r);
                let picked = i == self.pick[slot];
                glass::row(ui, r, picked && focused);
                if picked && !focused {
                    glass::push(ui, glass::rounded(glass::inset(r, 1.0), 10.0, glass::rgba(196, 152, 72, 0.18)));
                }
                if compact {
                    draw_line_compact(ui, ctx.data, &c.char_names, r, item, c.stash.mark(item.item_id));
                } else {
                    draw_line(ui, ctx.data, &c.char_names, r, item, c.stash.mark(item.item_id).tag());
                }
                // nm: gear that beats what is worn: the green arrow on its tile
                if crate::item_marks::upgrade(c, self.job, item) {
                    let inset = if compact { 4.0 } else { 6.0 };
                    crate::item_marks::draw_upgrade(ui, Rect::new(r.x + inset, r.y + inset, r.h - 2.0 * inset, r.h - 2.0 * inset));
                }
                events.extend(self.gestures(ui, c, pane, i, item, &resp, asking));
            }
            if len == 0 && !self.search.text.trim().is_empty() {
                glass::text(ui, x0 + 12.0, glass::baseline(ui, area.y + 12.0, glass::BODY), "Nothing by that name.", glass::INK_FAINT, glass::BODY);
            } else if len == 0 {
                let empty = match pane {
                    Pane::Carried if self.cart => "Nothing of this kind in the cart.",
                    Pane::Carried => "Nothing of this kind in your bag.",
                    Pane::Storage => "Nothing of this kind stored.",
                };
                glass::text(ui, x0 + 12.0, glass::baseline(ui, area.y + 12.0, glass::BODY), empty, glass::INK_FAINT, glass::BODY);
            }
        }

        // ig: an icon dragged across: it follows the finger, the pane under it lit; let go there, it moves
        events.extend(self.drag_frame(ui, c, touch, asking));

        // the footer: the picked item's move, and what the keys do
        let fy = bottom - touch;
        let slot = self.focus as usize;
        let focused_items = self.list(c, self.focus);
        let picked = focused_items.get(self.pick[slot]).map(|i| (*i).clone());
        // sv: the grid's details strip: the picked item's name, kind, amount, its rarity and stash mark (upright; fx2:
        // landscape has them in the footer's row)
        if self.grid && detail_h > 0.0 {
            let strip = Rect::new(rect.x + pad, fy - 10.0 - detail_h + 4.0, w - 2.0 * pad, detail_h - 4.0);
            if let Some(item) = &picked {
                events.extend(draw_details(ui, ctx.data, c, strip, item));
            }
        }
        let mv = match self.focus {
            Pane::Carried => Move::Deposit { from_cart: self.cart },
            Pane::Storage => Move::Withdraw { to_cart: self.cart },
        };
        let aw = (col_w * 0.5).min(260.0).floor();
        let ax = rect.x + rect.w - pad - aw;
        let action = Rect::new(ax, fy, aw, touch);
        // ux: the verb alone (a stack's amount is asked anyway); fx2 (rv2 F39): with the stack's count ("Store × 30")
        let label = action_label(mv, picked.as_ref().map_or(0, |i| i.count));
        if glass::button_enabled(ui, ACTION_ID, action, if pad_mode { "" } else { &label }, glass::Kind::Primary, picked.is_some() && !asking)
            && let Some(item) = &picked
        {
            events.extend(self.begin(c, self.focus, item, false));
        }
        // sv: Stash (the bag's) or Take all (the storage's), and the picked item's stash mark; fx2 (rv2 F39): three
        // near-synonyms (Stash, Auto stash, Store) became "Quick deposit…", the item's "Mark: …" and "Store × n"
        let batch = batch_label(self.focus);
        let fs = 0.9;
        let glyph_w = if pad_mode { 40.0 } else { 0.0 };
        let bw = (glass::measure_bold(ui, batch, fs) + 30.0 + glyph_w).ceil();
        let mark = picked.as_ref().map(|i| c.stash.mark(i.item_id));
        let mark_label = mark_label(mark.unwrap_or(nostalre_game::stash::Mark::Rules));
        let mw = (glass::measure_bold(ui, "Mark: Always", fs).max(glass::measure_bold(ui, &mark_label, fs)) + 30.0 + glyph_w).ceil();
        let mut x = rect.x + pad;
        let batch_r = Rect::new(x, fy, bw, touch);
        let batch_id = if self.focus == Pane::Storage { TAKE_ID } else { STASH_ID };
        if glass::button_scaled(ui, batch_id, batch_r, if pad_mode { "" } else { batch }, glass::Kind::Secondary, !asking, fs) {
            self.open_sheet();
        }
        x += bw + 10.0;
        let room_for_mark = inline && ax - x - 10.0 >= mw;
        if room_for_mark {
            let mark_r = Rect::new(x, fy, mw, touch);
            if glass::button_scaled(ui, MARK_ID, mark_r, if pad_mode { "" } else { &mark_label }, glass::Kind::Secondary, !asking && picked.is_some(), fs)
                && let Some(item) = &picked
            {
                events.push(GameEvent::StashMarkCycled { item_id: item.item_id });
            }
            if pad_mode {
                crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::L3, mark_r, &mark_label, glass::INK, fs);
            }
            x += mw + 10.0;
        }
        // fx2 (rv2 F38): landscape, the picked item's details between the buttons (the strip over the footer is gone)
        if self.grid && detail_h == 0.0 && ax - 10.0 - x >= 160.0 && let Some(item) = &picked {
            events.extend(draw_details(ui, ctx.data, c, Rect::new(x, fy, ax - 10.0 - x, touch), item));
            x = ax;
        }
        if pad_mode {
            crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::A, action, &label, glass::WHITE, glass::BODY);
            crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::Menu, batch_r, batch, glass::INK, fs);
            // fx2 (rv2 F13): LB / RB the window's tabs, LT / RT the second level ("Filter": Equip's slots), the right
            // stick scrolls; A, Start and L3 are on their buttons
            for (gl, t) in pad_hints(bag_view::has_subs(self.kind)) {
                if !inline || x + 150.0 > ax {
                    break;
                }
                x = crate::pad_glyph::hint(ui, crate::pad_glyph::PadStyle::Xbox, gl, x + 4.0, fy + touch / 2.0, 18.0, t, glass::INK_SOFT, 0.85, 1.0) + 14.0;
            }
        }
        // ux (audit X3): no gestures in words in the foot (the details strip names the picked item)
        let _ = (inline, w);

        // the amount question over the sheet
        if let Some((item, p)) = self.asked(c) {
            let name = format_equipment_display_name(item, ctx.data.item_slot_count.as_ref(), ctx.data.card_name.as_ref(), &c.char_names);
            events.extend(self.build_picker(ui, rect, &name, item.icon_path(), p));
        } else if self.picker.is_some() {
            self.picker = None;
        }
        // sv: the Stash / Take all sheet over everything
        if let (Some(sheet), Some(p)) = (&mut self.sheet, &prepared) {
            let (ev, done) = storage_stash::build(ui, ctx.data, c, rect, touch, sheet, p, self.cart);
            events.extend(ev);
            if done {
                self.sheet = None;
            }
        }

        // mH-1: a kind or order changed: kept
        let bag = &mut ctx.character.bag;
        if (bag.storage_filter, bag.storage_sort) != (self.kind, self.sort) {
            (bag.storage_filter, bag.storage_sort) = (self.kind, self.sort);
            events.push(GameEvent::BagViewChanged { filter: bag.filter, storage_filter: self.kind, storage_sort: self.sort });
        }
        // the ✕ last, over the header's corner
        // fx2 (rv2 F10): one close rule: no ✕ while a question is up (its Cancel answers it) nor with a controller (B)
        if !asking && !ui.ctx.pad_labels && crate::glass_sheet::close_unless_covered(ui, CLOSE_ID, x_rect) {
            self.reset();
            ctx.character.storage.clear();
            events.push(GameEvent::RequestCloseStorage);
        }
        events
    }

    /// sv: a pane as an icon grid in `area`: cells with the stack's count, refine, rarity corner and stash mark; a
    /// tap picks (the details strip names it), a double tap or a hold moves the whole stack at once
    #[allow(clippy::too_many_arguments)]
    fn draw_grid(&mut self, ui: &mut UiFrame, data: &nostalre_game::data_table::DataTable, c: &Character, pane: Pane, items: &[&Item], area: Rect, touch: f32, keys: &GlassKeys, asking: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let slot = pane as usize;
        let gap = 5.0;
        // fx2 (rv2 F38): cells as large as a touch target while three rows still fit (they were 32 pt, 1.5 rows)
        let cell = fit_cell(area.h, touch, gap);
        // a narrow pane (upright) keeps a slimmer scroll gutter (its arrows still take a full-size tap); fx2 (rv2
        // F12): on touch the thin bar's
        let gutter = if glass::finger_lists(ui) { glass::list_gutter(ui) } else if area.w < 320.0 { (touch * 0.6).floor() } else { touch };
        let len = items.len();
        let (mut cols, rows) = grid_fit(area.w, area.h, cell, gap);
        // kg: the All tab's section headers (a slim line each) count toward needing the scroll
        let header_h = section_header_h(ui);
        let headers = self.sectioned();
        let sections: Vec<u8> = items.iter().map(|i| bag_view::kind_rank(i)).collect();
        let fit_lines = |cols: usize| grid_lines(&sections, cols, headers);
        let needs_scroll = |cols: usize| {
            let lines = fit_lines(cols);
            let used: f32 = lines.iter().map(|l| line_h(l, cell, header_h) + gap).sum::<f32>() - gap;
            used > area.h + 0.5
        };
        if needs_scroll(cols) {
            cols = grid_fit(area.w - gutter - 8.0, area.h, cell, gap).0;
        }
        let rows = rows.min((MAX_CELLS / cols.max(1)).max(1));
        let cols = cols.min(MAX_CELLS);
        self.grid_cols[slot] = cols;
        self.rows = rows;
        let lines = fit_lines(cols);
        self.pick[slot] = self.pick[slot].min(len.saturating_sub(1));
        let moved = keys.up || keys.down || keys.page_up || keys.page_down || keys.left || keys.right || keys.stick != 0;
        let keep = if moved { grid_line_of(&lines, self.pick[slot]).map(|(l, _)| l) } else { None };
        let (offset, _, max) = grid_scroll(&lines, self.offset[slot], keep, area.h, cell, header_h, gap);
        let scroll_ids = if pane == Pane::Carried { LEFT_SCROLL } else { RIGHT_SCROLL };
        // the arrows page by the lines the last screen holds
        let last_screen = lines.len() - max.min(lines.len());
        let offset = glass::scroll(ui, scroll_ids, area, gutter, (offset, last_screen, lines.len()));
        let (offset, shown, _) = grid_scroll(&lines, offset, None, area.h, cell, header_h, gap);
        self.offset[slot] = offset;
        let focused = self.focus == pane;
        let base_id = if pane == Pane::Carried { LEFT_CELL_BASE } else { RIGHT_CELL_BASE };
        let guild = c.storage.guild;
        let width = cols as f32 * (cell + gap) - gap;
        let mut y = area.y;
        let mut n_cell = 0u32;
        for line in lines.iter().skip(offset).take(shown) {
            match *line {
                GridLine::Header { section, count } => {
                    draw_section_header(ui, area.x, width, y, header_h, section, count);
                    y += header_h + gap;
                }
                GridLine::Cells { start, len: n } => {
                    for col in 0..n {
                        let i = start + col;
                        let Some(item) = items.get(i) else { break };
                        if n_cell as usize >= MAX_CELLS {
                            break;
                        }
                        let r = Rect::new(area.x + col as f32 * (cell + gap), y, cell, cell);
                        let resp = ui.interact(WidgetId(base_id + n_cell), r);
                        n_cell += 1;
                        let picked = i == self.pick[slot];
                        let facts = nostalre_game::stash::db_facts(item, guild);
                        draw_cell(ui, r, item, (picked, focused), facts.rare, c.stash.mark(item.item_id));
                        if crate::item_marks::upgrade(c, self.job, item) {
                            crate::item_marks::draw_upgrade(ui, r);
                        }
                        let _ = data;
                        events.extend(self.gestures(ui, c, pane, i, item, &resp, asking));
                    }
                    y += cell + gap;
                }
            }
        }
        events
    }

    /// ig: a cell's or a row's touch gestures: a tap picks it (and may start a drag), a hold opens its full sheet, a
    /// double tap moves the whole stack
    #[allow(clippy::too_many_arguments)]
    fn gestures(&mut self, ui: &UiFrame, c: &Character, pane: Pane, i: usize, item: &Item, resp: &nostalre_ui::frame::Response, asking: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if asking {
            return events;
        }
        let slot = pane as usize;
        if resp.clicked() {
            self.focus = pane;
            self.pick[slot] = i;
            self.grab = Some(Grab { pane, index: item.index, item_id: item.item_id, from: (ui.ctx.mouse_x, ui.ctx.mouse_y), active: false, icon: item.icon_path() });
        }
        if resp.double_clicked() {
            self.grab = None;
            let item = item.clone();
            events.extend(self.begin(c, pane, &item, true));
        }
        if resp.right_clicked() {
            // a hold: the item's full sheet (no move)
            self.grab = None;
            self.focus = pane;
            self.pick[slot] = i;
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
        }
        events
    }

    /// ig: the icon held: past DRAG_START it is a drag (drawn under the finger, the other pane lit while it is over
    /// it); let go over the other pane, the stack moves (a stack asks how many, the whole of it filled in; one item
    /// goes at once); let go anywhere else, nothing
    fn drag_frame(&mut self, ui: &mut UiFrame, c: &Character, touch: f32, asking: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(g) = &mut self.grab else {
            return events;
        };
        if asking || self.sheet.is_some() {
            self.grab = None;
            return events;
        }
        let (mx, my) = (ui.ctx.mouse_x, ui.ctx.mouse_y);
        let other = if g.pane == Pane::Carried { Pane::Storage } else { Pane::Carried };
        let target = self.pane_rects[other as usize];
        if ui.ctx.mouse_down {
            if !g.active && ((mx - g.from.0).powi(2) + (my - g.from.1).powi(2)).sqrt() >= DRAG_START {
                g.active = true;
            }
            if g.active {
                if target.contains(mx, my) {
                    glass::focus_outline(ui, glass::inset(target, -4.0));
                }
                let s = grid_cell(touch);
                let r = Rect::new(mx - s / 2.0, my - s * 0.85, s, s);
                glass::push(ui, glass::rounded(r, (s * 0.16).floor(), glass::rgba(255, 255, 255, 0.75)));
                if let Some(path) = &g.icon {
                    let size = (s * 0.62).min(48.0).floor();
                    glass::image(ui, glass::centred_in(r, size, size), TextureRef::Named(path.clone().into()), [1.0, 1.0, 1.0, 0.9]);
                }
            }
            return events;
        }
        let g = self.grab.take().expect("held");
        if !g.active || !target.contains(mx, my) {
            return events;
        }
        let items = match g.pane {
            Pane::Carried => self.carried(c),
            Pane::Storage => c.storage.all_items(),
        };
        if let Some(item) = items.iter().find(|i| i.index == g.index && i.item_id == g.item_id && i.count > 0).cloned() {
            events.extend(self.begin(c, g.pane, &item, false));
        }
        events
    }

    fn build_picker(&mut self, ui: &mut UiFrame, sheet: Rect, name: &str, icon: Option<String>, p: Picker) -> Vec<GameEvent> {
        use crate::amount::{Amount, AmountIds, Answer, Look};
        let mut events = Vec::new();
        let amount = self.amount.get_or_insert_with(|| Amount::new(i32::from(p.count), i32::from(p.max)));
        amount.set_max(i32::from(p.max));
        if amount.count() != i32::from(p.count) {
            amount.set(i32::from(p.count));
        }
        let title = match p.mv {
            Move::Deposit { .. } => "Store",
            Move::Withdraw { to_cart: true } => "To cart",
            Move::Withdraw { to_cart: false } => "Take",
        };
        let ids = AmountIds {
            steps: [WidgetId(STEP_BASE), WidgetId(STEP_BASE + 1), WidgetId(STEP_BASE + 2), WidgetId(STEP_BASE + 3)],
            field: AMOUNT_ID,
            slider: SLIDER_ID,
            cancel: PICK_CANCEL_ID,
            max: PICK_ALL_ID,
            ok: PICK_OK_ID,
            window: None,
        };
        let look = Look { title, name, icon, verb: p.mv.verb() };
        let answer = amount.build(ui, sheet, &look, &ids, false);
        let count = amount.count().clamp(1, i32::from(i16::MAX)) as i16;
        if let Some(q) = &mut self.picker {
            q.count = count;
        }
        match answer {
            Answer::Cancel => self.picker = None,
            Answer::Confirm(n) => {
                if let Some(q) = self.picker.take() {
                    events.push(q.mv.event(q.index, n.clamp(1, i32::from(q.max)) as i16));
                }
            }
            Answer::None => {}
        }
        events
    }
}

/// kg: a grid section's small header at `y`: the section's name and how many stacks, a hairline after it to `x +
/// width` (never a stop); ig: Items' grid too
pub(crate) fn draw_section_header(ui: &mut UiFrame, x: f32, width: f32, y: f32, header_h: f32, section: u8, count: usize) {
    // fx2 (rv2 F38): a thin divider (small caption on the rule), not a caption row
    let k = HEADER_SCALE;
    let label = bag_view::SECTION_LABELS.get(section as usize).copied().unwrap_or("Etc");
    let base = glass::baseline(ui, y, k);
    glass::text_bold(ui, x + 4.0, base, label, glass::INK_FAINT, k);
    let lw = glass::measure_bold(ui, label, k);
    let n = count.to_string();
    glass::text(ui, x + 4.0 + lw + 6.0, base, &n, glass::INK_FAINT, k);
    let rx = x + 4.0 + lw + 6.0 + glass::measure(ui, &n, k) + 8.0;
    let ry = y + (header_h / 2.0).floor();
    if x + width - rx > 8.0 {
        glass::push(ui, glass::rounded(Rect::new(rx, ry, x + width - rx, 1.0), 0.5, glass::rgba(196, 152, 72, 0.45)));
    }
}

/// fx2 (rv2 F38): a section divider's caption size
const HEADER_SCALE: f32 = 0.7;

/// kg: a grid section header's height; fx2 (rv2 F38): a thin divider (its caption's line and no more)
pub(crate) fn section_header_h(ui: &UiFrame) -> f32 {
    (glass::line(ui, HEADER_SCALE) + 1.0).ceil()
}

/// sv: the grid at first: on a wide screen (landscape, a TV), the list upright
pub(crate) fn default_grid(sw: f32, sh: f32) -> bool {
    sw >= sh * 1.2 && sw >= 900.0
}

/// kg: a screen this narrow (upright) gets the compact sheet: the kinds in the header band, the search beside the
/// order, rows with wrapped names
pub(crate) fn compact_sheet(sw: f32) -> bool {
    sw < 760.0
}

/// fx2 (rv2 F39): the move's button with the picked stack's count ("Store × 30"; "Store" for one)
pub(crate) fn action_label(mv: Move, count: i16) -> String {
    if count > 1 { format!("{} × {}", mv.verb(), format_thousands(i64::from(count))) } else { mv.verb().to_string() }
}

/// fx2 (rv2 F39): the batch button: the bag's rule-based deposit, the storage's take-all; both open a question
pub(crate) fn batch_label(focus: Pane) -> &'static str {
    if focus == Pane::Storage { "Take all…" } else { "Quick deposit…" }
}

/// fx2 (rv2 F39): the picked item's stash mark on its pill ("Mark: Auto", not "Auto stash" beside "Stash")
pub(crate) fn mark_label(mark: nostalre_game::stash::Mark) -> String {
    use nostalre_game::stash::Mark;
    match mark {
        Mark::Rules => "Mark: Auto".into(),
        Mark::Always => "Mark: Always".into(),
        Mark::Never => "Mark: Never".into(),
        Mark::Restock(n) => format!("Mark: Keep {n}"),
    }
}

/// fx2 (rv2 F13): the footer's controller hints: B Close, LB / RB Tabs, LT / RT Filter (only where the tab has
/// sub-filters), the right stick Scroll (at most four; A, Start and L3 are drawn on their buttons)
pub(crate) fn pad_hints(subs: bool) -> Vec<(&'static [crate::pad_glyph::PadGlyph], &'static str)> {
    use crate::pad_glyph::PadGlyph as G;
    let mut v: Vec<(&'static [G], &'static str)> = vec![(&[G::B], "Close"), (&[G::LB, G::RB], "Tabs")];
    if subs {
        v.push((&[G::LT, G::RT], "Filter"));
    }
    v.push((&[G::RStick], "Scroll"));
    v
}

/// fx2 (rv2 F38): a grid cell's side for a pane `h` tall: the largest up to a touch target (44 pt) at which three rows
/// fit, never under [`grid_cell`]'s
pub(crate) fn fit_cell(h: f32, touch: f32, gap: f32) -> f32 {
    ((h - 2.0 * gap) / 3.0).floor().clamp(grid_cell(touch), touch.max(grid_cell(touch)))
}

/// sv: a grid cell's side for the touch size
pub(crate) fn grid_cell(touch: f32) -> f32 {
    (touch * 0.74).max(46.0).floor()
}

/// sv: a count in a cell's corner: 12, 999, 1.2k, 30k
pub(crate) fn short_count(n: i16) -> String {
    match n {
        n if n >= 10_000 => format!("{}k", n / 1000),
        n if n >= 1_000 => format!("{}.{}k", n / 1000, (n % 1000) / 100),
        n => n.to_string(),
    }
}

/// sv: one grid cell: the icon on its tile; the count at the bottom right, the refine at the top left, a rarity
/// corner (mG's colours: gold a card, violet rare equipment or a rare drop) at the top right, the stash mark as a dot
/// at the bottom left (gold always, grey never, blue restock)
pub(crate) fn draw_cell(ui: &mut UiFrame, r: Rect, item: &Item, (picked, focused): (bool, bool), rare: bool, mark: nostalre_game::stash::Mark) {
    use nostalre_game::stash::Mark;
    glass::tile(ui, r, picked && focused);
    if picked && !focused {
        glass::push(ui, glass::rounded(glass::inset(r, 1.0), (r.w * 0.16).floor(), glass::rgba(196, 152, 72, 0.22)));
    }
    if let Some(path) = item.icon_path() {
        let size = (r.w * 0.62).min(48.0).floor();
        let tint = if item.is_identified { [1.0; 4] } else { [0.67, 0.67, 0.67, 1.0] };
        glass::image(ui, glass::centred_in(r, size, size), TextureRef::Named(path.into()), tint);
    }
    let k = 0.72;
    if item.count > 1 {
        let t = short_count(item.count);
        let base = r.y + r.h - 5.0;
        glass::text_right(ui, r.x + r.w - 4.0, base + 1.0, &t, glass::WHITE, k);
        glass::text_right(ui, r.x + r.w - 5.0, base, &t, glass::INK, k);
    }
    if item.refining_level > 0 {
        let t = format!("+{}", item.refining_level);
        glass::text_bold(ui, r.x + 5.0, glass::baseline(ui, r.y + 3.0, k), &t, glass::rgba(40, 90, 200, 1.0), k);
    }
    let corner = if item.is_card() {
        Some(crate::hud::loot::Rarity::Card.colour())
    } else if rare {
        Some(crate::hud::loot::Rarity::Equipment.colour())
    } else {
        None
    };
    if let Some(col) = corner {
        let s = (r.w * 0.28).floor();
        let (x1, y0) = (r.x + r.w - 2.0, r.y + 2.0);
        glass::push(ui, glass::triangle([x1 - s, y0], [x1, y0], [x1, y0 + s], col));
    }
    let dot = match mark {
        Mark::Rules => None,
        Mark::Always => Some(glass::rgba(214, 160, 40, 1.0)),
        Mark::Never => Some(glass::rgba(120, 128, 146, 1.0)),
        Mark::Restock(_) => Some(glass::BLUE_BOTTOM),
    };
    if let Some(col) = dot {
        let d = 9.0;
        let dr = Rect::new(r.x + 5.0, r.y + r.h - d - 5.0, d, d);
        glass::push(ui, glass::rounded(glass::inset(dr, -1.5), d / 2.0 + 1.5, glass::WHITE));
        glass::push(ui, glass::rounded(dr, d / 2.0, col));
    }
}

/// sv: the grid's details strip: the picked item's icon, name, amount and kind, its rarity and stash mark; a tap
/// opens its sheet
fn draw_details(ui: &mut UiFrame, data: &nostalre_game::data_table::DataTable, c: &Character, r: Rect, item: &Item) -> Vec<GameEvent> {
    let mut events = Vec::new();
    glass::face(ui, r, 10.0);
    let ic = (r.h - 8.0).min(32.0).floor();
    if let Some(path) = item.icon_path() {
        glass::image(ui, Rect::new(r.x + 8.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), TextureRef::Named(path.into()), [1.0; 4]);
    }
    let kind = if item.is_card() {
        "Card"
    } else if item.is_ammunition() {
        "Ammunition"
    } else if item.is_equipment() {
        "Equipment"
    } else if item.tab() == nostalre_game::item::InventoryTab::Usable {
        "Usable"
    } else {
        "Etc"
    };
    let facts = nostalre_game::stash::db_facts(item, c.storage.guild);
    let mut tags: Vec<String> = Vec::new();
    if facts.rare && !item.is_card() {
        tags.push("Rare".into());
    }
    if facts.no_storage {
        tags.push("Quest".into());
    }
    if let Some(t) = c.stash.mark(item.item_id).tag() {
        tags.push(t);
    }
    let mut right = r.x + r.w - 10.0;
    for t in tags.iter().rev() {
        let tw = (glass::measure_bold(ui, t, 0.75) + 14.0).ceil();
        let th = (glass::line(ui, 0.75) + 6.0).ceil();
        let tr = Rect::new(right - tw, r.y + (r.h - th) / 2.0, tw, th);
        glass::push(ui, glass::rounded(tr, th / 2.0, glass::rgba(70, 102, 168, 0.16)));
        glass::text_bold(ui, tr.x + 7.0, glass::baseline_in(ui, tr, 0.75), t, glass::NAVY_BOTTOM, 0.75);
        right = tr.x - 6.0;
    }
    let weight = nostalre_game::stash::unit_weight(item.item_id);
    let mut note = format!("{kind}");
    if item.count > 1 {
        note = format!("× {} · {note}", format_thousands(i64::from(item.count)));
    }
    if weight > 0 {
        // ux: "Wt 40" (a decimal only when not whole)
        note = if weight % 10 == 0 { format!("{note} · Wt {}", weight / 10) } else { format!("{note} · Wt {}.{}", weight / 10, weight % 10) };
    }
    let base = glass::baseline_in(ui, r, 1.0);
    let note_w = glass::measure(ui, &note, 0.9);
    let x = r.x + 8.0 + ic + 10.0;
    let name = format_equipment_display_name(item, data.item_slot_count.as_ref(), data.card_name.as_ref(), &c.char_names);
    // kg: the whole name before the note: the note gives way first, then the name takes two smaller lines
    let ink = if item.is_identified { glass::INK } else { glass::INK_SOFT };
    let room = (right - x - 6.0).max(60.0);
    let name_w = glass::measure_bold(ui, &name, 1.0);
    if name_w <= room {
        glass::text_bold(ui, x, base, &name, ink, 1.0);
        let nx = x + name_w + 12.0;
        if nx + note_w < right {
            glass::text(ui, nx, base, &note, glass::INK_SOFT, 0.9);
        }
    } else {
        let k = 0.8;
        let lines = glass::wrap(ui, &name, room, k);
        let lh = glass::line(ui, k);
        if lines.len() <= 2 && lh * lines.len() as f32 <= r.h {
            let top = r.y + ((r.h - lh * lines.len() as f32) / 2.0).floor();
            for (n, l) in lines.iter().enumerate() {
                glass::text_bold(ui, x, glass::baseline(ui, top + n as f32 * lh, k), l, ink, k);
            }
        } else {
            let name = glass::fit_bold(ui, &name, room, 0.9);
            glass::text_bold(ui, x, glass::baseline_in(ui, r, 0.9), &name, ink, 0.9);
        }
    }
    if ui.interact(DETAILS_ID, r).clicked() {
        events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
    }
    events
}

/// kg: a name in at most two lines of `max` at `scale`: wrapped at its words, the second cut with an ellipsis when
/// it is still longer
pub(crate) fn two_lines(ui: &UiFrame, name: &str, max: f32, scale: f32) -> Vec<String> {
    let lines = glass::wrap(ui, name, max, scale);
    if lines.len() <= 2 {
        return lines;
    }
    let rest = lines[1..].join(" ");
    vec![lines[0].clone(), glass::fit(ui, &rest, max, scale)]
}

/// kg: an upright row (a pane ~250 units wide): the icon's tile with the amount in its corner and the stash mark as
/// its dot (the grid cell's), the name over the rest of the row in up to two lines
fn draw_line_compact(ui: &mut UiFrame, data: &nostalre_game::data_table::DataTable, producers: &nostalre_game::char_name::CharNameCache, r: Rect, item: &Item, mark: nostalre_game::stash::Mark) {
    let side = r.h - 8.0;
    let tile = Rect::new(r.x + 4.0, r.y + 4.0, side, side);
    let facts = nostalre_game::stash::db_facts(item, false);
    draw_cell(ui, tile, item, (false, false), facts.rare, mark);
    let name_x = tile.x + tile.w + 8.0;
    let max = r.x + r.w - 8.0 - name_x;
    let name = format_equipment_display_name(item, data.item_slot_count.as_ref(), data.card_name.as_ref(), producers);
    let ink = if item.is_identified { glass::INK } else { glass::INK_SOFT };
    // one line at the body's size when it fits, else two at a smaller one
    if glass::measure(ui, &name, glass::BODY) <= max {
        glass::text(ui, name_x, glass::baseline_in(ui, r, glass::BODY), &name, ink, glass::BODY);
        return;
    }
    let k = 0.9;
    let lines = two_lines(ui, &name, max, k);
    let lh = glass::line(ui, k);
    let top = r.y + ((r.h - lh * lines.len() as f32) / 2.0).floor();
    for (n, l) in lines.iter().enumerate() {
        glass::text(ui, name_x, glass::baseline(ui, top + n as f32 * lh, k), l, ink, k);
    }
}

/// One row: the icon on its tile with the amount, the name, the amount again on the right
fn draw_line(ui: &mut UiFrame, data: &nostalre_game::data_table::DataTable, producers: &nostalre_game::char_name::CharNameCache, r: Rect, item: &Item, mark: Option<String>) {
    let tile = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
    glass::tile(ui, tile, false);
    if let Some(path) = item.icon_path() {
        let size = 36.0_f32.min(tile.w - 6.0).floor();
        let tint = if item.is_identified { [1.0; 4] } else { [0.67, 0.67, 0.67, 1.0] };
        glass::image(ui, glass::centred_in(tile, size, size), TextureRef::Named(path.into()), tint);
    }
    let right = if item.count > 1 { format!("× {}", format_thousands(i64::from(item.count))) } else { String::new() };
    let right_w = glass::measure(ui, &right, glass::BODY);
    let mut right_x = r.x + r.w - 14.0 - right_w;
    let baseline = glass::baseline_in(ui, r, glass::BODY);
    glass::text(ui, right_x, baseline, &right, glass::INK, glass::BODY);
    // sv: the stash mark as a small tag before the amount (always gold, never grey, keep N blue)
    if let Some(tag) = mark {
        let tw = (glass::measure_bold(ui, &tag, 0.75) + 14.0).ceil();
        let th = (glass::line(ui, 0.75) + 6.0).ceil();
        let tr = Rect::new(right_x - 8.0 - tw, r.y + (r.h - th) / 2.0, tw, th);
        let (bg, ink) = match tag.as_str() {
            "always" => (glass::rgba(240, 206, 130, 0.9), glass::rgba(120, 80, 10, 1.0)),
            "never" => (glass::rgba(150, 156, 170, 0.9), glass::WHITE),
            _ => (glass::rgba(70, 102, 168, 0.18), glass::NAVY_BOTTOM),
        };
        glass::push(ui, glass::rounded(tr, th / 2.0, bg));
        glass::text_bold(ui, tr.x + 7.0, glass::baseline_in(ui, tr, 0.75), &tag, ink, 0.75);
        right_x = tr.x;
    }
    let name_x = tile.x + tile.w + 12.0;
    let name = format_equipment_display_name(item, data.item_slot_count.as_ref(), data.card_name.as_ref(), producers);
    let name = glass::fit(ui, &name, right_x - 12.0 - name_x, glass::BODY);
    let ink = if item.is_identified { glass::INK } else { glass::INK_SOFT };
    glass::text(ui, name_x, baseline, &name, ink, glass::BODY);
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    fn item(index: u16, item_id: u32, item_type: ItemType, count: i16, name: &str) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: name.into(),
            resource_name: None,
        }
    }

    /// A character at the storage: 30 Red Potions and a Knife in the bag, 12 Jellopies stored
    fn at_storage() -> Character {
        let mut c = Character::new();
        c.inventory.add_item(item(2, 501, ItemType::Healing, 30, "Red Potion"));
        c.inventory.add_item(item(3, 1201, ItemType::Weapon, 1, "Knife"));
        c.storage.open_with_pending(1, 600);
        c.storage.add_item(item(0, 909, ItemType::Etc, 12, "Jellopy"));
        c
    }

    fn keys(set: impl FnOnce(&mut GlassKeys)) -> GlassKeys {
        let mut k = GlassKeys::default();
        set(&mut k);
        k
    }

    #[test]
    fn kinds_filter_and_orders_sort() {
        let c = at_storage();
        let bag = c.inventory.all_items();
        let f = &c.bag.favourites;
        assert_eq!(listed(bag, bag_view::ALL, 0, f).len(), 2);
        assert_eq!(listed(bag, bag_view::USABLE, 0, f).iter().map(|i| i.item_id).collect::<Vec<_>>(), vec![501]);
        assert_eq!(listed(bag, bag_view::EQUIP, 0, f).iter().map(|i| i.item_id).collect::<Vec<_>>(), vec![1201]);
        assert!(listed(bag, bag_view::ETC, 0, f).is_empty());
        // by name: Knife before Red Potion
        assert_eq!(listed(bag, bag_view::ALL, 2, f)[0].item_id, 1201);
        // newest first: the Knife came last
        assert_eq!(listed(bag, bag_view::ALL, 4, f)[0].item_id, 1201);
    }

    #[test]
    fn a_then_a_stores_the_whole_stack() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        // A: the question, the whole stack to start with
        assert!(g.list_keys(&c, &keys(|k| k.enter = true)).is_empty());
        assert_eq!(g.picker.map(|p| (p.count, p.max)), Some((30, 30)));
        // A again: moved
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 2, count: 30 }]));
        assert!(g.picker.is_none());
    }

    #[test]
    fn the_amount_steps_by_one_and_ten_within_the_stack() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.enter = true));
        g.picker_keys(&c, &keys(|k| k.down = true)); // -10
        g.picker_keys(&c, &keys(|k| k.left = true)); // -1
        assert_eq!(g.picker.unwrap().count, 19);
        g.picker_keys(&c, &keys(|k| k.page_up = true)); // ux: LT one
        assert_eq!(g.picker.unwrap().count, 1);
        g.picker_keys(&c, &keys(|k| k.right = true));
        g.picker_keys(&c, &keys(|k| k.up = true)); // +10
        assert_eq!(g.picker.unwrap().count, 12);
        g.picker_keys(&c, &keys(|k| k.page_down = true)); // ux: RT the whole stack
        assert_eq!(g.picker.unwrap().count, 30);
        for _ in 0..5 {
            g.picker_keys(&c, &keys(|k| k.down = true));
        }
        assert_eq!(g.picker.unwrap().count, 1);
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 2, count: 1 }]));
    }

    #[test]
    fn a_single_item_moves_at_once_and_right_withdraws() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.down = true));
        let events = g.list_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 3, count: 1 }]));
        // Right: the storage; A, A: the Jellopies taken
        g.list_keys(&c, &keys(|k| k.right = true));
        assert_eq!(g.focus, Pane::Storage);
        g.list_keys(&c, &keys(|k| k.enter = true));
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemStoreToBody { index: 0, count: 12 }]));
    }

    #[test]
    fn with_a_cart_the_moves_go_to_and_from_it() {
        let mut c = at_storage();
        c.cart_design = Some(1);
        c.cart.add_item(item(7, 512, ItemType::Healing, 4, "Apple"));
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.source = true));
        assert!(g.cart);
        g.list_keys(&c, &keys(|k| k.enter = true));
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemCartToStore { index: 7, count: 4 }]));
        g.list_keys(&c, &keys(|k| k.right = true));
        g.list_keys(&c, &keys(|k| k.enter = true));
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemStoreToCart { index: 0, count: 12 }]));
    }

    #[test]
    fn a_full_bag_refuses_a_new_kind() {
        let mut c = at_storage();
        for i in 0..100u16 {
            c.inventory.add_item(item(100 + i, 2000 + u32::from(i), ItemType::Etc, 1, "Thing"));
        }
        let mut g = StorageGlass::default();
        let jellopy = c.storage.all_items()[0].clone();
        let events = g.begin(&c, Pane::Storage, &jellopy, true);
        assert!(matches!(events.as_slice(), [GameEvent::ShowSystemMessage { .. }]));
    }

    #[test]
    fn the_search_narrows_both_lists() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        g.search.text = "jello".into();
        assert!(g.list(&c, Pane::Carried).is_empty());
        assert_eq!(g.list(&c, Pane::Storage).len(), 1);
        g.search.text = "  RED ".into();
        assert_eq!(g.list(&c, Pane::Carried)[0].item_id, 501);
    }

    #[test]
    fn typed_digits_set_the_amount_within_the_stack() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.enter = true));
        g.picker_keys(&c, &keys(|k| k.digits = Some("1".into())));
        assert_eq!(g.picker.unwrap().count, 1);
        g.picker_keys(&c, &keys(|k| k.digits = Some("2".into())));
        assert_eq!(g.picker.unwrap().count, 12);
        g.picker_keys(&c, &keys(|k| k.digits = Some("9".into())));
        assert_eq!(g.picker.unwrap().count, 30);
        let events = g.picker_keys(&c, &keys(|k| k.enter = true));
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 2, count: 30 }]));
    }

    #[test]
    fn start_opens_stash_on_the_bag_and_take_all_on_the_storage_and_l3_marks() {
        let c = at_storage();
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.stash = true));
        assert_eq!(g.sheet.map(|s| s.kind), Some(SheetKind::Stash));
        assert!(g.back());
        g.list_keys(&c, &keys(|k| k.right = true));
        g.list_keys(&c, &keys(|k| k.stash = true));
        assert_eq!(g.sheet.map(|s| s.kind), Some(SheetKind::Take));
        g.sheet = None;
        let events = g.list_keys(&c, &keys(|k| k.mark = true));
        assert!(matches!(events.as_slice(), [GameEvent::StashMarkCycled { item_id: 909 }]));
    }

    /// A storage of 160 mixed stacks and a bag of 40
    fn a_full_storage() -> Character {
        let mut c = Character::new();
        for i in 0..40u16 {
            c.inventory.add_item(item(2 + i, 900 + u32::from(i), ItemType::Etc, 3, "Bag thing"));
        }
        c.storage.open_with_pending(160, 600);
        for i in 0..160u16 {
            let t = match i % 4 {
                0 => ItemType::Card,
                1 => ItemType::Weapon,
                2 => ItemType::Healing,
                _ => ItemType::Etc,
            };
            c.storage.add_item(item(i, 4000 + u32::from(i), t, 1 + (i as i16 % 7), "Stored thing"));
        }
        c
    }

    fn frame_at(g: &mut StorageGlass, c: &mut Character, w: f32, h: f32) {
        // the 17 Pro Max at UI scale 200%: a unit is 0.67 points (touch targets 66 units)
        frame_ppu(g, c, w, h, 2.0 / 3.0);
    }

    fn frame_ppu(g: &mut StorageGlass, c: &mut Character, w: f32, h: f32, ppu: f32) {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        let data = nostalre_game::data_table::DataTable::new();
        let mut ctx = UiContext::new(w, h);
        ctx.points_per_unit = ppu;
        let mut state = StateCache::new();
        let mut ui = test_frame(&mut ctx, &mut state);
        g.build(&mut ui, &mut crate::BuildCtx::test(c, &data));
    }

    /// The 17 Pro Max: landscape draws 1,125 x 603 units (UI scale 200%), upright the game's part ~603 x 520
    #[test]
    fn the_grid_fits_the_17_pro_max_landscape_and_the_list_stays_upright() {
        let mut c = a_full_storage();
        let mut g = StorageGlass::default();
        frame_at(&mut g, &mut c, 1125.0, 603.0);
        assert!(g.grid, "landscape starts on the grid");
        // each pane shows at least 6 columns by 3 rows (18+ icons) where the list showed 4 rows
        // fx2 (rv2 F38): the cells a touch target (66 units) now: 5 across beside the arrows' gutter (6 on touch,
        // which has no arrows)
        assert!(g.grid_cols[0] >= 5 && g.grid_cols[1] >= 5, "{:?}", g.grid_cols);
        assert!(g.rows >= 4, "{}", g.rows);
        println!("17 Pro Max landscape: {:?} columns, {} rows", g.grid_cols, g.rows);
        assert!(g.grid_cols[1] * g.rows <= MAX_CELLS);
        let mut g = StorageGlass::default();
        frame_at(&mut g, &mut c, 603.0, 520.0);
        assert!(!g.grid, "upright starts on the list");
        // picked by the player: kept whatever the shape
        c.bag.storage_grid = Some(true);
        frame_at(&mut g, &mut c, 603.0, 520.0);
        assert!(g.grid);
        assert!(g.grid_cols[1] >= 3, "{:?}", g.grid_cols);
        println!("17 Pro Max upright: {:?} columns, {} rows", g.grid_cols, g.rows);
    }

    #[test]
    fn the_d_pad_walks_the_grid_and_crosses_between_the_panes() {
        let c = a_full_storage();
        let mut g = StorageGlass { grid: true, grid_cols: [6, 6], rows: 4, ..Default::default() };
        g.list_keys(&c, &keys(|k| k.down = true));
        assert_eq!(g.pick[0], 6);
        g.list_keys(&c, &keys(|k| k.right = true));
        assert_eq!(g.pick[0], 7);
        for _ in 0..4 {
            g.list_keys(&c, &keys(|k| k.right = true));
        }
        assert_eq!((g.pick[0], g.focus), (11, Pane::Carried));
        // off the bag's right edge: the storage
        g.list_keys(&c, &keys(|k| k.right = true));
        assert_eq!(g.focus, Pane::Storage);
        // fx2 (rv2 F13): RT no longer pages (no sub-filters on All): the right stick does, a row a line
        g.list_keys(&c, &keys(|k| k.page_down = true));
        assert_eq!(g.pick[1], 0);
        g.list_keys(&c, &keys(|k| k.stick = 4));
        assert_eq!(g.pick[1], 24);
        g.list_keys(&c, &keys(|k| k.left = true));
        // column 0 of the storage: Left goes back to the bag
        assert_eq!(g.focus, Pane::Carried);
    }

    #[test]
    fn grid_steps() {
        let k = |f: fn(&mut GlassKeys)| keys(f);
        let plain = grid_lines(&[3; 20], 6, false);
        let step = |at, f| grid_move(&plain, at, 3, &k(f)).unwrap();
        assert_eq!(step(3, |k| k.up = true), 3);
        assert_eq!(step(9, |k| k.up = true), 3);
        assert_eq!(step(15, |k| k.down = true), 19);
        assert_eq!(step(19, |k| k.down = true), 19);
        assert_eq!(step(0, |k| k.page_down = true), 18);
        assert_eq!(grid_fit(436.0, 300.0, 52.0, 6.0), (7, 5));
    }

    #[test]
    fn the_question_goes_when_its_item_does() {
        let mut c = at_storage();
        let mut g = StorageGlass::default();
        g.list_keys(&c, &keys(|k| k.enter = true));
        c.inventory.remove_item(2);
        assert!(g.picker_keys(&c, &keys(|k| k.enter = true)).is_empty());
        assert!(g.picker.is_none());
    }

    /// kg: upright, the 17 Pro Max (603 units wide, the game's part 583 high, 200%) and the smallest screen the host
    /// allows (580 x 1,100 units upright at 225%: the game's part 550): the kinds read whole, the search beside the
    /// order, a row's name has two lines' room
    #[test]
    fn upright_the_kinds_read_whole_and_names_get_two_lines() {
        use nostalre_ui::test_support::atlas;
        let _ = atlas;
        for (w, h, ppu, what) in [(603.0, 583.0, 2.0 / 3.0, "17 Pro Max"), (580.0, 550.0, 0.75, "smallest")] {
            let mut c = a_full_storage();
            let mut g = StorageGlass::default();
            frame_ppu(&mut g, &mut c, w, h, ppu);
            let m = g.metrics;
            println!("{what} upright: {m:?}");
            assert!(m.compact && !g.grid, "{what}: {m:?}");
            assert!(m.search_inline, "{what}: the search beside the order");
            // tab_label's smallest step is 0.68; "Usable" (the longest but the star) fits at 0.84 or better
            let usable = glass_measure_bold("Usable", 0.84) + 12.0;
            assert!(m.tab_w >= usable, "{what}: tab {} < {usable}", m.tab_w);
            // long names wrap into two lines without an ellipsis
            for name in ["Concentration Potion", "Orc Warrior Card", "Yggdrasil Berry", "Blue Gemstone", "Sword [3]"] {
                let lines = two_lines_at(name, m.name_room, 0.9);
                assert!(lines.len() <= 2 && !lines.iter().any(|l| l.contains('…')), "{what}: {name} -> {lines:?} in {}", m.name_room);
            }
            // the grid upright: still three columns a pane
            c.bag.storage_grid = Some(true);
            frame_ppu(&mut g, &mut c, w, h, ppu);
            assert!(g.grid_cols[1] >= 3, "{what}: {:?}", g.grid_cols);
        }
        // landscape keeps the wide sheet
        let mut c = a_full_storage();
        let mut g = StorageGlass::default();
        frame_at(&mut g, &mut c, 1125.0, 603.0);
        assert!(!g.metrics.compact);
    }

    fn glass_measure_bold(s: &str, k: f32) -> f32 {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        let mut ctx = UiContext::new(600.0, 600.0);
        let mut state = StateCache::new();
        let ui = test_frame(&mut ctx, &mut state);
        crate::glass::measure_bold(&ui, s, k)
    }

    fn two_lines_at(s: &str, max: f32, k: f32) -> Vec<String> {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        let mut ctx = UiContext::new(600.0, 600.0);
        let mut state = StateCache::new();
        let ui = test_frame(&mut ctx, &mut state);
        two_lines(&ui, s, max, k)
    }

    /// kg: the All grid in sections, each under a header; the D-pad's Up/Down go row to row over the headers, the
    /// column kept (or the row's last cell); Left/Right stop at a section's last cell and cross to the other pane
    #[test]
    fn the_all_grid_has_section_headers_the_cursor_skips() {
        // 3 usables, 8 equipment, 2 cards, 5 etc; 6 columns
        let sections = [[0u8; 3].as_slice(), &[1; 8], &[2; 2], &[3; 5]].concat();
        let lines = grid_lines(&sections, 6, true);
        use GridLine::*;
        assert_eq!(
            lines,
            vec![
                Header { section: 0, count: 3 },
                Cells { start: 0, len: 3 },
                Header { section: 1, count: 8 },
                Cells { start: 3, len: 6 },
                Cells { start: 9, len: 2 },
                Header { section: 2, count: 2 },
                Cells { start: 11, len: 2 },
                Header { section: 3, count: 5 },
                Cells { start: 13, len: 5 },
            ]
        );
        let k = |f: fn(&mut GlassKeys)| keys(f);
        let mv = |at, f| grid_move(&lines, at, 2, &k(f));
        // Down from the usables' 3rd cell: over the Equipment header to its 3rd cell
        assert_eq!(mv(2, |k| k.down = true), Some(5));
        // Down from equipment column 4 onto the short row: its last cell
        assert_eq!(mv(7, |k| k.down = true), Some(10));
        // ...then over the Cards header, the column kept within the row
        assert_eq!(mv(10, |k| k.down = true), Some(12));
        assert_eq!(mv(12, |k| k.up = true), Some(10));
        // Up from the first equipment row: the usables (the header between never a stop)
        assert_eq!(mv(3, |k| k.up = true), Some(0));
        // Right at a section's last cell: off the row (the other pane)
        assert_eq!(mv(2, |k| k.right = true), None);
        assert_eq!(mv(1, |k| k.right = true), Some(2));
        assert_eq!(mv(11, |k| k.left = true), None);
        // a page: two rows of cells
        assert_eq!(mv(0, |k| k.page_down = true), Some(9));
        // no headers: plain rows (Equip, Cards... tabs)
        assert!(grid_lines(&sections, 6, false).iter().all(|l| matches!(l, Cells { .. })));
        // the scroll keeps a section's header with its first row
        // (up from below: the offset stops on the header, not its row)
        let (off, shown, _) = grid_scroll(&lines, 8, Some(6), 160.0, 50.0, 22.0, 5.0);
        assert_eq!(off, 5, "the Cards header shown with its row ({shown} lines)");
        // down from the top: just enough scrolled for the row and its header
        let (off, _, _) = grid_scroll(&lines, 0, Some(6), 160.0, 50.0, 22.0, 5.0);
        assert_eq!(off, 4);
    }

    /// kg: the storage's All grid at 17 Pro Max landscape: grouped by kind with headers, the pad walks from the bag
    /// into the storage and down over a header
    #[test]
    fn the_storage_all_grid_is_grouped_in_landscape() {
        let mut c = a_full_storage();
        let mut g = StorageGlass::default();
        frame_at(&mut g, &mut c, 1125.0, 603.0);
        assert!(g.grid && g.sectioned());
        let list = g.list(&c, Pane::Storage);
        let ranks: Vec<u8> = list.iter().map(|i| bag_view::kind_rank(i)).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "grouped: {ranks:?}");
        let lines = g.lines(&list, Pane::Storage);
        assert_eq!(lines.iter().filter(|l| matches!(l, GridLine::Header { .. })).count(), 4);
        // Cards (40, tab 3) leave the headers out
        g.kind = bag_view::CARDS;
        let list = g.list(&c, Pane::Storage);
        assert!(g.lines(&list, Pane::Storage).iter().all(|l| matches!(l, GridLine::Cells { .. })));
    }

    /// kg: View held + LB/RB (Comma / Period) steps Equip's slot chips; LB/RB alone still a whole kind; nothing on a
    /// kind without sub-filters
    #[test]
    fn the_controller_steps_equips_slots_with_view_held() {
        let c = a_full_storage();
        let mut g = StorageGlass { kind: bag_view::EQUIP, ..Default::default() };
        g.list_keys(&c, &keys(|k| k.sub_next = true));
        assert_eq!(g.kind, bag_view::slot_stop(0));
        g.list_keys(&c, &keys(|k| k.sub_next = true));
        assert_eq!(g.kind, bag_view::slot_stop(1));
        g.list_keys(&c, &keys(|k| k.sub_prev = true));
        g.list_keys(&c, &keys(|k| k.sub_prev = true));
        assert_eq!(g.kind, bag_view::EQUIP);
        g.list_keys(&c, &keys(|k| k.kind_next = true));
        assert_eq!(g.kind, bag_view::CARDS);
        g.list_keys(&c, &keys(|k| k.sub_next = true));
        assert_eq!(g.kind, bag_view::CARDS);
    }

    /// ig: one frame at the 17 Pro Max landscape with the state kept between frames and the pointer as `set` puts
    /// it; the targets drawn (by id) recorded
    fn frame_with(g: &mut StorageGlass, c: &mut Character, state: &mut nostalre_ui::state::StateCache, set: impl FnOnce(&mut nostalre_ui::context::UiContext)) -> Vec<GameEvent> {
        use nostalre_ui::context::UiContext;
        use nostalre_ui::test_support::test_frame;
        let data = nostalre_game::data_table::DataTable::new();
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.points_per_unit = 2.0 / 3.0;
        ctx.trace_targets = true;
        set(&mut ctx);
        let events = {
            let mut ui = test_frame(&mut ctx, state);
            g.build(&mut ui, &mut crate::BuildCtx::test(c, &data))
        };
        nostalre_ui::frame::finish_targets(state);
        events
    }

    fn centre(r: Rect) -> (f32, f32) {
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    /// ig: the bag's first cells (Red Potion x30, Knife) and the storage pane's middle, from a first frame
    fn layout(g: &mut StorageGlass, c: &mut Character, state: &mut nostalre_ui::state::StateCache) -> (Rect, Rect, (f32, f32)) {
        frame_with(g, c, state, |u| (u.mouse_x, u.mouse_y) = (2.0, 2.0));
        let t = nostalre_ui::frame::targets_of(state);
        let potion = t[&LEFT_CELL_BASE];
        let knife = t[&(LEFT_CELL_BASE + 1)];
        (potion, knife, centre(g.pane_rects[Pane::Storage as usize]))
    }

    /// ig: press at `from`, move to `to` (finger down), let go there
    fn drag(g: &mut StorageGlass, c: &mut Character, state: &mut nostalre_ui::state::StateCache, from: (f32, f32), to: (f32, f32)) -> Vec<GameEvent> {
        let mut events = frame_with(g, c, state, |u| {
            (u.mouse_x, u.mouse_y) = from;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        });
        events.extend(frame_with(g, c, state, |u| {
            (u.mouse_x, u.mouse_y) = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
            u.mouse_down = true;
        }));
        events.extend(frame_with(g, c, state, |u| {
            (u.mouse_x, u.mouse_y) = to;
            u.mouse_down = true;
        }));
        assert!(g.grab.as_ref().is_some_and(|gr| gr.active), "a drag by now: {:?}", g.grab);
        events.extend(frame_with(g, c, state, |u| (u.mouse_x, u.mouse_y) = to));
        events
    }

    /// ig (playtest): a stack dragged onto the storage asks how many (the whole stack filled in); one item goes at once
    #[test]
    fn a_drag_onto_the_other_pane_moves_it() {
        let mut c = at_storage();
        let mut g = StorageGlass::default();
        let mut state = nostalre_ui::state::StateCache::new();
        let (potion, knife, storage) = layout(&mut g, &mut c, &mut state);
        assert!(g.grid);
        let events = drag(&mut g, &mut c, &mut state, centre(potion), storage);
        assert!(events.is_empty(), "{events:?}");
        let p = g.picker.expect("the amount question for the stack");
        assert_eq!((p.mv, p.index, p.count, p.max), (Move::Deposit { from_cart: false }, 2, 30, 30));
        assert!(g.grab.is_none());
        g.picker = None;
        let events = drag(&mut g, &mut c, &mut state, centre(knife), storage);
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 3, count: 1 }]), "{events:?}");
        // dropped back on its own pane: nothing
        let bag = centre(g.pane_rects[0]);
        let events = drag(&mut g, &mut c, &mut state, centre(knife), (bag.0, bag.1 + 40.0));
        assert!(events.is_empty() && g.picker.is_none(), "{events:?}");
        // and out of storage: Jellopy x12 onto the bag asks how many to take
        let t = nostalre_ui::frame::targets_of(&state);
        let jellopy = t[&RIGHT_CELL_BASE];
        drag(&mut g, &mut c, &mut state, centre(jellopy), bag);
        assert!(matches!(g.picker, Some(Picker { mv: Move::Withdraw { to_cart: false }, count: 12, .. })), "{:?}", g.picker);
    }

    /// ig (playtest: "how do I look at the info of an item on touch? Maybe a long press"): a hold opens the item's full
    /// sheet and moves nothing; a double tap moves the whole stack; a tap only picks
    #[test]
    fn a_hold_opens_the_sheet_and_a_double_tap_moves_the_stack() {
        let mut c = at_storage();
        let mut g = StorageGlass::default();
        let mut state = nostalre_ui::state::StateCache::new();
        let (potion, _, _) = layout(&mut g, &mut c, &mut state);
        let at = centre(potion);
        // a tap: picked, nothing else
        let mut events = frame_with(&mut g, &mut c, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        });
        events.extend(frame_with(&mut g, &mut c, &mut state, |u| (u.mouse_x, u.mouse_y) = at));
        assert!(events.is_empty() && g.picker.is_none() && g.grab.is_none(), "{events:?}");
        // the long press (the client's right click after 0.4 s still)
        let events = frame_with(&mut g, &mut c, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_down, u.mouse_right_clicked) = (true, true);
        });
        assert!(matches!(events.as_slice(), [GameEvent::ShowItemInfoDirect { item }] if item.item_id == 501), "{events:?}");
        assert!(g.picker.is_none());
        // a double tap: the whole stack
        let events = frame_with(&mut g, &mut c, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down, u.mouse_double_clicked) = (true, true, true, true);
        });
        assert!(matches!(events.as_slice(), [GameEvent::RequestMoveItemBodyToStore { index: 2, count: 30 }]), "{events:?}");
        assert!(g.grab.is_none());
        // the list view: the same gestures on its rows
        c.bag.storage_grid = Some(false);
        frame_with(&mut g, &mut c, &mut state, |u| (u.mouse_x, u.mouse_y) = (2.0, 2.0));
        let row = centre(nostalre_ui::frame::targets_of(&state)[&LEFT_ROW_BASE]);
        let events = frame_with(&mut g, &mut c, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = row;
            (u.mouse_down, u.mouse_right_clicked) = (true, true);
        });
        assert!(matches!(events.as_slice(), [GameEvent::ShowItemInfoDirect { .. }]), "{events:?}");
        let storage = centre(g.pane_rects[1]);
        let events = drag(&mut g, &mut c, &mut state, row, storage);
        assert!(events.is_empty() && g.picker.is_some(), "{events:?}");
    }

    /// fx2 (rv2 F38, F39, F13): cells grow to a touch target while three rows fit; the buttons say what they do; LT /
    /// RT step Equip's slots; the hints are at most four
    #[test]
    fn storage_cells_labels_and_triggers() {
        assert_eq!(fit_cell(400.0, 88.0, 5.0), 88.0);
        assert_eq!(fit_cell(217.0, 88.0, 5.0), 69.0);
        assert_eq!(fit_cell(100.0, 88.0, 5.0), grid_cell(88.0));
        assert_eq!(action_label(Move::Deposit { from_cart: false }, 30), "Store × 30");
        assert_eq!(action_label(Move::Withdraw { to_cart: false }, 1), "Take");
        assert_eq!(action_label(Move::Withdraw { to_cart: true }, 1_200), "To cart × 1,200");
        assert_eq!(batch_label(Pane::Carried), "Quick deposit…");
        assert_eq!(mark_label(nostalre_game::stash::Mark::Rules), "Mark: Auto");
        assert!(pad_hints(true).len() <= 5 && pad_hints(true).iter().any(|(_, t)| *t == "Filter"));
        assert!(!pad_hints(false).iter().any(|(_, t)| *t == "Filter"));
        let c = at_storage();
        let mut g = StorageGlass { kind: bag_view::EQUIP, ..Default::default() };
        g.list_keys(&c, &keys(|k| k.page_down = true));
        assert_eq!(g.kind, bag_view::step_sub(bag_view::EQUIP, true));
        g.list_keys(&c, &keys(|k| k.page_up = true));
        assert_eq!(g.kind, bag_view::EQUIP);
    }
}
