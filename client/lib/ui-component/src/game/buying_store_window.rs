//! bs: the buying store as glass sheets (glass_sheet.rs, the look of mC's vending sheets), on every platform:
//! - [`BuyingStoreSetupWindow`]: what ALL_BUYING_STORE (with a Bulk Buyer Shop License) opens: the bag's items a
//!   buying store may buy (searchable) on one side, the store on the other: its name, the zeny it may spend, and
//!   each wanted item with its amount (− / +, or typed) and price; Open store sends 0x0811;
//! - [`MyBuyingStoreWindow`]: our open store: what it still wants, the zeny left, Close store (0x0815);
//! - [`BuyingStoreSellWindow`]: another player's store (their sign tapped): what they want set against our bag, a
//!   basket to sell from, Sell (0x0819).
//!
//! rAthena's rules, so the sheets ask only what it accepts: at most `slots` (5) kinds, one of each carried, items
//! with the `BuyingStore` flag, a price from 1 to 99,990,000 z, the bag holding at most 9,999 of one item after the
//! purchase, a zeny limit no more than the zeny carried; a seller's item without cards.

use crate::helper::format::format_thousands;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::{BuyingStoreItem, GameEvent};
use nostalre_game::item::Item;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const BUYING_STORE_SETUP_WINDOW_ID: WidgetId = WidgetId(15300);
const S_CLOSE_ID: WidgetId = WidgetId(15301);
const S_NAME_ID: WidgetId = WidgetId(15302);
const S_LIMIT_ID: WidgetId = WidgetId(15303);
const S_SEARCH_ID: WidgetId = WidgetId(15304);
const S_BAG_SCROLL: (WidgetId, WidgetId) = (WidgetId(15305), WidgetId(15306));
const S_WANT_SCROLL: (WidgetId, WidgetId) = (WidgetId(15307), WidgetId(15308));
const S_ACTION_BASE: u32 = 15310; // 15310..15312
const S_BAG_ROW_BASE: u32 = 15315; // 15315..15334
const S_WANT_ROW_BASE: u32 = 15335; // 15335..15339
const S_MINUS_BASE: u32 = 15340; // 15340..15344
const S_AMOUNT_BASE: u32 = 15345; // 15345..15349
const S_PLUS_BASE: u32 = 15350; // 15350..15354
const S_PRICE_BASE: u32 = 15355; // 15355..15359
const S_REMOVE_BASE: u32 = 15360; // 15360..15364

pub const MY_BUYING_STORE_WINDOW_ID: WidgetId = WidgetId(15370);
const M_CLOSE_ID: WidgetId = WidgetId(15371);
const M_SCROLL: (WidgetId, WidgetId) = (WidgetId(15372), WidgetId(15373));
const M_ACTION_ID: WidgetId = WidgetId(15374);
const M_ROW_BASE: u32 = 15375; // 15375..15379

pub const BUYING_STORE_SELL_WINDOW_ID: WidgetId = WidgetId(15380);
const B_CLOSE_ID: WidgetId = WidgetId(15381);
const B_LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(15382), WidgetId(15383));
const B_BASKET_SCROLL: (WidgetId, WidgetId) = (WidgetId(15384), WidgetId(15385));
const B_ACTION_BASE: u32 = 15386; // 15386..15387
const B_ROW_BASE: u32 = 15388; // 15388..15392
const B_BASKET_BASE: u32 = 15393; // 15393..15397
const B_MINUS_BASE: u32 = 15400; // 15400..15404
const B_PLUS_BASE: u32 = 15405; // 15405..15409

/// rAthena's MAX_BUYINGSTORE_SLOTS: the most rows any of these lists has
const SLOTS_MAX: usize = 5;
const BAG_ROWS_MAX: usize = 20;
const MAX_PRICE: u32 = 99_990_000;
const MAX_AMOUNT: u32 = 9_999;

/// An item a buying store may buy (its `BuyingStore` flag; without the server's item db, anything not worn)
pub fn may_buy(item: &Item) -> bool {
    match nostalre_game::item_db::ItemDb::get().and_then(|db| db.item(item.item_id)) {
        Some(e) => e.buying_store,
        None => !item.is_equipment(),
    }
}

/// The price a new line starts at: what an NPC pays for one, at least 1 z
fn start_price(item_id: u32) -> u32 {
    nostalre_game::item_db::ItemDb::get()
        .and_then(|db| db.item(item_id))
        .map_or(1, |e| e.sell_price())
        .clamp(1, MAX_PRICE)
}

fn digits(input: &TextInput) -> Option<u32> {
    let d: String = input.text.chars().filter(char::is_ascii_digit).take(9).collect();
    d.parse().ok()
}

/// A number field kept as comma-grouped digits (at most `max`), the cursor at its end
fn reformat(input: &mut TextInput, max: u32) {
    let formatted = match digits(input) {
        Some(n) => format_thousands(i64::from(n.min(max))),
        None => String::new(),
    };
    if input.text != formatted {
        input.cursor_pos = formatted.chars().count();
        input.text = formatted;
    }
}

fn number_field(value: u32, max: u32) -> TextInput {
    let mut t = TextInput::new(13, false).with_numeric_only(true);
    t.text = value.to_string();
    reformat(&mut t, max);
    t
}

/// The two panes of a sheet: side by side, or upright (taller than wide) the first over the second
fn panes(c: Rect, first_share: f32) -> (Rect, Rect) {
    use crate::glass_sheet::GAP;
    if c.w < c.h * 1.1 {
        let top_h = ((c.h - GAP) * 0.42).floor();
        (Rect::new(c.x, c.y, c.w, top_h), Rect::new(c.x, c.y + top_h + GAP, c.w, c.h - top_h - GAP))
    } else {
        let left_w = ((c.w - GAP) * first_share).floor();
        (Rect::new(c.x, c.y, left_w, c.h), Rect::new(c.x + left_w + GAP, c.y, c.w - left_w - GAP, c.h))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The setup

struct Wanted {
    item_id: u32,
    name: String,
    icon: Option<String>,
    /// how many the bag holds now (the purchase may bring it to 9,999)
    carried: u32,
    amount: TextInput,
    price: TextInput,
}

impl Wanted {
    fn amount(&self) -> u32 {
        digits(&self.amount).unwrap_or(0)
    }
    fn price(&self) -> u32 {
        digits(&self.price).unwrap_or(0)
    }
    fn max_amount(&self) -> u32 {
        MAX_AMOUNT.saturating_sub(self.carried).max(1)
    }
}

pub struct BuyingStoreSetupWindow {
    open: bool,
    slots: usize,
    name: TextInput,
    limit: TextInput,
    search: TextInput,
    wanted: Vec<Wanted>,
    offset: [usize; 2],
}

impl Default for BuyingStoreSetupWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl BuyingStoreSetupWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            slots: 0,
            name: TextInput::new(40, false),
            limit: TextInput::new(13, false).with_numeric_only(true),
            search: TextInput::new(24, false),
            wanted: Vec::new(),
            offset: [0; 2],
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self, slots: usize) {
        self.slots = slots.clamp(1, SLOTS_MAX);
        self.wanted.clear();
        self.name.text.clear();
        self.limit.text.clear();
        self.search.text.clear();
        self.offset = [0; 2];
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.wanted.clear();
    }

    /// One more kind of item wanted (a bag line's), once, while there is a free slot
    pub fn want(&mut self, item: &Item) {
        if self.wanted.len() >= self.slots || self.wanted.iter().any(|w| w.item_id == item.item_id) {
            return;
        }
        let carried = u32::try_from(item.count.max(0)).unwrap_or(0);
        let w = Wanted {
            item_id: item.item_id,
            name: item.name.clone(),
            icon: item.icon_path(),
            carried,
            amount: number_field(1, MAX_AMOUNT),
            price: number_field(start_price(item.item_id), MAX_PRICE),
        };
        self.wanted.push(w);
    }

    pub fn set_line(&mut self, item_id: u32, amount: u32, price: u32) {
        if let Some(w) = self.wanted.iter_mut().find(|w| w.item_id == item_id) {
            w.amount = number_field(amount, w.max_amount());
            w.price = number_field(price, MAX_PRICE);
        }
    }

    pub fn set_name(&mut self, name: &str) {
        self.name.text = name.to_string();
        self.name.cursor_pos = self.name.text.chars().count();
    }

    pub fn set_limit(&mut self, zeny: u32) {
        self.limit = number_field(zeny, u32::MAX);
    }

    /// What every wanted line costs bought whole
    fn total(&self) -> u64 {
        self.wanted.iter().map(|w| u64::from(w.amount()) * u64::from(w.price())).sum()
    }

    /// The zeny limit typed, else what the lines cost in all, at most the zeny carried
    fn limit(&self, zeny: u32) -> u32 {
        digits(&self.limit).unwrap_or_else(|| u32::try_from(self.total()).unwrap_or(u32::MAX)).min(zeny)
    }

    /// The open request once the store has a name, a zeny limit it can pay and every line an amount and a price
    pub fn open_request(&self, zeny: u32) -> Option<GameEvent> {
        let limit = self.limit(zeny);
        let ready = !self.name.text.trim().is_empty()
            && !self.wanted.is_empty()
            && limit > 0
            && digits(&self.limit).is_none_or(|typed| typed <= zeny)
            && self.wanted.iter().all(|w| w.amount() > 0 && w.price() > 0);
        ready.then(|| GameEvent::RequestOpenBuyingStore {
            name: self.name.text.trim().to_string(),
            zeny_limit: limit,
            items: self
                .wanted
                .iter()
                .map(|w| (w.item_id, w.amount().min(w.max_amount()) as u16, w.price().min(MAX_PRICE)))
                .collect(),
        })
    }

    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let zeny = u32::try_from(ctx.character.inventory.zeny.max(0)).unwrap_or(0);
        let s = glass_sheet::open(ui, BUYING_STORE_SETUP_WINDOW_ID, "Open a Buying Store", (1180.0, 660.0));
        let c = s.content;
        let touch = s.touch;
        let lh = glass::line(ui, 1.0);
        // upright (a narrow sheet) the bag takes less room: the store's rows need it
        let (left, right) = panes(c, if c.w < 640.0 { 0.32 } else { 0.38 });
        glass::face(ui, left, 14.0);
        glass::face(ui, right, 14.0);
        let row_h = touch.max(lh + 16.0).ceil();

        // the bag: what may be bought, not yet wanted, matching the search
        let want = self.search.text.trim().to_lowercase();
        let bag: Vec<Item> = ctx
            .character
            .inventory
            .all_items()
            .iter()
            .filter(|i| !i.is_equipped() && may_buy(i) && !self.wanted.iter().any(|w| w.item_id == i.item_id))
            .filter(|i| want.is_empty() || i.name.to_lowercase().contains(&want))
            .cloned()
            .collect();
        let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "Buy more of");
        let sr = Rect::new(left.x + 12.0, y, left.w - 24.0, touch);
        glass::field(ui, S_SEARCH_ID, sr, &mut self.search);
        if self.search.text.is_empty() {
            glass::text(ui, sr.x + 12.0, glass::baseline_in(ui, sr, 0.9), "Search your bag", glass::INK_FAINT, 0.9);
        }
        let y = y + touch + 8.0;
        let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
        let mut offset = self.offset[0];
        let shown = glass_sheet::rows(ui, S_BAG_SCROLL, S_BAG_ROW_BASE, BAG_ROWS_MAX, area, row_h, &mut offset, bag.len(), None);
        self.offset[0] = offset;
        let full = self.wanted.len() >= self.slots;
        let mut pick = None;
        for (i, r, tapped, _, info) in shown {
            let it = &bag[i];
            glass::row(ui, r, false);
            let ic = (r.h - 14.0).min(32.0).floor();
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), it.icon_path(), full);
            let count = format!("× {}", it.count);
            let cw = glass::measure(ui, &count, 1.0);
            let name = glass::fit_bold(ui, &it.name, r.w - ic - 40.0 - cw, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, r, 1.0), &name, if full { glass::INK_FAINT } else { glass::INK }, 1.0);
            glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, 1.0), &count, glass::INK_SOFT, 1.0);
            if tapped && !full {
                pick = Some(i);
            }
            if info {
                events.push(GameEvent::ShowItemInfoDirect { item: Box::new(it.clone()) });
            }
        }
        if let Some(i) = pick {
            self.want(&bag[i]);
        }
        if bag.is_empty() {
            let text = if !want.is_empty() {
                "Nothing in your bag matches."
            } else if self.wanted.is_empty() {
                "Nothing to buy"
            } else {
                ""
            };
            glass_sheet::empty(ui, area, text);
        }

        // the store
        let px = right.x + 12.0;
        let pw = right.w - 24.0;
        let narrow = pw < 560.0;
        let label_w = (glass::measure_bold(ui, "Zeny limit", 1.0) + 16.0).ceil();
        let name_r = Rect::new(px + label_w, right.y + 10.0, pw - label_w, touch);
        glass::text_bold(ui, px, glass::baseline_in(ui, name_r, 1.0), "Name", glass::INK_SOFT, 1.0);
        glass::field(ui, S_NAME_ID, name_r, &mut self.name);
        if self.name.text.is_empty() {
            glass::text(ui, name_r.x + 12.0, glass::baseline_in(ui, name_r, 0.9), "What your sign says", glass::INK_FAINT, 0.9);
        }
        let limit_w = if narrow { (pw - label_w) * 0.5 } else { (pw - label_w) * 0.4 }.floor();
        let limit_r = Rect::new(px + label_w, name_r.y + touch + 8.0, limit_w, touch);
        glass::text_bold(ui, px, glass::baseline_in(ui, limit_r, 1.0), "Zeny limit", glass::INK_SOFT, 1.0);
        glass::field(ui, S_LIMIT_ID, limit_r, &mut self.limit);
        reformat(&mut self.limit, u32::MAX);
        let total = self.total();
        let limit = self.limit(zeny);
        if self.limit.text.is_empty() {
            glass::text(ui, limit_r.x + 12.0, glass::baseline_in(ui, limit_r, 0.9), &format!("{} z", format_thousands(limit as i64)), glass::INK_FAINT, 0.9);
        }
        let over = digits(&self.limit).is_some_and(|l| l > zeny);
        let note = format!("You have {} z", format_thousands(i64::from(zeny)));
        let note = glass::fit(ui, &note, pw - label_w - limit_w - 16.0, 0.9);
        glass::text(ui, limit_r.x + limit_w + 12.0, glass::baseline_in(ui, limit_r, 0.9), &note, if over { glass::WARN } else { glass::INK_SOFT }, 0.9);

        let y = limit_r.y + touch + 12.0;
        let y = glass_sheet::caption(ui, px, y, &format!("Buying ({} of {})", self.wanted.len(), self.slots));
        let foot_h = lh + 8.0;
        let area = Rect::new(right.x + 8.0, y, right.w - 16.0, right.y + right.h - 8.0 - y - foot_h);
        // two lines a row: the item and Remove; its amount (− n +) and its price
        let want_h = (2.0 * touch + 14.0).ceil();
        let mut offset = self.offset[1];
        let shown = glass_sheet::rows(ui, S_WANT_SCROLL, S_WANT_ROW_BASE, SLOTS_MAX, area, want_h, &mut offset, self.wanted.len(), None);
        self.offset[1] = offset;
        let mut remove = None;
        for (slot, (i, r, _, _, _)) in shown.into_iter().enumerate() {
            let slot = slot as u32;
            glass::row(ui, r, false);
            let top = Rect::new(r.x, r.y + 4.0, r.w, touch);
            let bottom = Rect::new(r.x, r.y + 8.0 + touch, r.w, touch);
            let ic = (touch - 10.0).min(32.0).floor();
            let w = &mut self.wanted[i];
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, top.y + ((touch - ic) / 2.0).floor(), ic, ic), w.icon.clone(), false);
            let rw = (touch * if r.w < 420.0 { 1.6 } else { 2.0 }).floor();
            let rr = Rect::new(r.x + r.w - rw - 8.0, top.y, rw, touch);
            let name = glass::fit_bold(ui, &format!("{} (have {})", w.name, w.carried), rr.x - r.x - ic - 30.0, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, top, 1.0), &name, glass::INK, 1.0);
            let rs = glass::fit_scale(ui, "Remove", rw - 12.0, 0.9);
            if glass::button_scaled(ui, WidgetId(S_REMOVE_BASE + slot), rr, "Remove", glass::Kind::Secondary, true, rs) {
                remove = Some(i);
            }
            // the amount (- field +) and the price, fitted to the row
            let bw = touch.floor();
            let room = r.w - 8.0 - 2.0 * bw - 4.0 - 4.0 - 10.0 - 8.0;
            let amount_w = (bw * 1.6).min(room * 0.36).floor();
            let minus = Rect::new(r.x + 8.0, bottom.y, bw, touch);
            let amount_r = Rect::new(minus.x + bw + 4.0, bottom.y, amount_w, touch);
            let plus = Rect::new(amount_r.x + amount_w + 4.0, bottom.y, bw, touch);
            let n = w.amount();
            let max = w.max_amount();
            if glass::button_enabled(ui, WidgetId(S_MINUS_BASE + slot), minus, "-", glass::Kind::Secondary, n > 1) {
                w.amount = number_field(n.saturating_sub(1).max(1), max);
            }
            glass::field(ui, WidgetId(S_AMOUNT_BASE + slot), amount_r, &mut w.amount);
            reformat(&mut w.amount, max);
            if glass::button_enabled(ui, WidgetId(S_PLUS_BASE + slot), plus, "+", glass::Kind::Secondary, n < max) {
                w.amount = number_field((n + 1).min(max), max);
            }
            // the price, each ("z each" when there is room for it)
            let price_x = plus.x + bw + 10.0;
            let each = "z each";
            let each_w = glass::measure(ui, each, 0.9);
            let full_w = r.x + r.w - 8.0 - price_x;
            let label = full_w - each_w - 8.0 >= touch * 2.2;
            let price_r = Rect::new(price_x, bottom.y, if label { full_w - each_w - 8.0 } else { full_w }.floor(), touch);
            glass::field(ui, WidgetId(S_PRICE_BASE + slot), price_r, &mut w.price);
            reformat(&mut w.price, MAX_PRICE);
            if w.price.text.is_empty() {
                glass::text(ui, price_r.x + 12.0, glass::baseline_in(ui, price_r, 0.9), "price z", glass::INK_FAINT, 0.9);
            }
            if label {
                glass::text(ui, price_r.x + price_r.w + 8.0, glass::baseline_in(ui, price_r, 0.9), each, glass::INK_SOFT, 0.9);
            }
        }
        if let Some(i) = remove {
            self.wanted.remove(i);
        }
        if self.wanted.is_empty() {
            glass_sheet::empty(ui, area, "Nothing wanted yet");
        }
        let fr = Rect::new(px, right.y + right.h - 8.0 - foot_h, pw, foot_h);
        glass::rule(ui, fr.x, fr.y, fr.w);
        let all = format!("All of it: {} z", format_thousands(total.min(i64::MAX as u64) as i64));
        glass::text_right(ui, fr.x + fr.w, glass::baseline_in(ui, fr, 1.0), &all, if total > u64::from(limit) { glass::INK_SOFT } else { glass::INK }, 1.0);

        let request = self.open_request(zeny);
        let labels = [
            (WidgetId(S_ACTION_BASE), "Cancel", false, true),
            (WidgetId(S_ACTION_BASE + 1), "Open store", true, request.is_some()),
        ];
        let (tapped, start) = s.actions(ui, &labels);
        match tapped {
            Some(0) => {
                events.push(GameEvent::RequestCancelBuyingStoreSetup);
                self.close();
            }
            Some(1) => {
                if let Some(request) = request {
                    events.push(request);
                    self.close();
                }
            }
            _ => {}
        }
        let hint = if zeny == 0 {
            "A buying store needs zeny to spend."
        } else if over {
            "The zeny limit is more than you have."
        } else if self.name.text.trim().is_empty() {
            "Name the store, then pick what it buys."
        } else if full {
            "The store is full."
        } else {
            ""
        };
        s.hints(ui, start, &[(&[G::A], "Pick")], hint);
        if self.open && s.close(ui, S_CLOSE_ID) {
            events.push(GameEvent::RequestCancelBuyingStoreSetup);
            self.close();
        }
        events
    }
}

impl Window for BuyingStoreSetupWindow {
    fn has_grf_textures(&self) -> bool {
        true
    }
    fn set_has_grf_textures(&mut self, _value: bool) {}
    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for BuyingStoreSetupWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }
    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        vec![GameEvent::RequestCancelBuyingStoreSetup]
    }
    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        self.build_glass(ui, ctx)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Our open store

/// A wanted line as shown: the item, its name and icon
#[derive(Clone)]
pub struct StoreRow {
    pub item: BuyingStoreItem,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Default)]
pub struct MyBuyingStoreWindow {
    open: bool,
    /// the store is open (the sheet may be put away)
    active: bool,
    name: String,
    zeny_limit: u32,
    rows: Vec<StoreRow>,
    offset: usize,
}

impl MyBuyingStoreWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Our store is open, the sheet up or not
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn open(&mut self, name: String, zeny_limit: u32, rows: Vec<StoreRow>) {
        self.name = name;
        self.zeny_limit = zeny_limit;
        self.rows = rows;
        self.offset = 0;
        self.open = true;
        self.active = true;
    }

    /// The sheet again (our sign tapped)
    pub fn show(&mut self) {
        if self.active {
            self.open = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.active = false;
        self.rows.clear();
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn zeny_limit(&self) -> u32 {
        self.zeny_limit
    }

    pub fn rows(&self) -> &[StoreRow] {
        &self.rows
    }

    /// A seller sold us `amount` of `item_id`: the line wants that many fewer; the limit left. The item's name
    pub fn record_purchase(&mut self, item_id: u32, amount: u16, zeny_limit: u32) -> Option<String> {
        self.zeny_limit = zeny_limit;
        let row = self.rows.iter_mut().find(|r| r.item.item_id == item_id)?;
        row.item.amount = row.item.amount.saturating_sub(amount);
        Some(row.name.clone())
    }

    fn build_glass(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        let mut events = Vec::new();
        let title = if self.name.trim().is_empty() { "My buying store".to_string() } else { self.name.clone() };
        let s = glass_sheet::open(ui, MY_BUYING_STORE_WINDOW_ID, &title, (760.0, 560.0));
        let c = s.content;
        let lh = glass::line(ui, 1.0);
        glass::face(ui, c, 14.0);
        let y = glass_sheet::caption(ui, c.x + 12.0, c.y + 10.0, "Buying");
        let foot_h = lh + 10.0;
        let area = Rect::new(c.x + 8.0, y, c.w - 16.0, c.y + c.h - 12.0 - y - foot_h);
        let row_h = (lh + 16.0).max(s.touch).ceil();
        let mut offset = self.offset;
        let shown = glass_sheet::rows(ui, M_SCROLL, M_ROW_BASE, SLOTS_MAX, area, row_h, &mut offset, self.rows.len(), None);
        self.offset = offset;
        for (i, r, _, _, _) in shown {
            let row = &self.rows[i];
            let done = row.item.amount == 0;
            glass::row(ui, r, false);
            let ic = (r.h - 14.0).min(32.0).floor();
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), row.icon.clone(), done);
            let want = if done {
                format!("bought · {} z each", format_thousands(i64::from(row.item.price)))
            } else {
                format!("{} more · {} z each", row.item.amount, format_thousands(i64::from(row.item.price)))
            };
            let ww = glass::measure(ui, &want, 1.0);
            let name = glass::fit_bold(ui, &row.name, r.w - ic - 44.0 - ww, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, r, 1.0), &name, if done { glass::INK_FAINT } else { glass::INK }, 1.0);
            glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, 1.0), &want, glass::INK_SOFT, 1.0);
        }
        let fr = Rect::new(c.x + 12.0, c.y + c.h - 8.0 - foot_h, c.w - 24.0, foot_h);
        glass::rule(ui, fr.x, fr.y, fr.w);
        glass::text_right(ui, fr.x + fr.w, glass::baseline_in(ui, fr, 1.0), &format!("Zeny left to spend: {} z", format_thousands(i64::from(self.zeny_limit))), glass::INK, 1.0);
        let (tapped, start) = s.actions(ui, &[(M_ACTION_ID, "Close store", true, true)]);
        if tapped.is_some() {
            events.push(GameEvent::RequestCloseBuyingStore);
        }
        s.hints(ui, start, &[], "");
        if s.close(ui, M_CLOSE_ID) {
            self.open = false;
        }
        events
    }
}

impl Window for MyBuyingStoreWindow {
    fn has_grf_textures(&self) -> bool {
        true
    }
    fn set_has_grf_textures(&mut self, _value: bool) {}
    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for MyBuyingStoreWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }
    /// Put away: the store stays open
    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }
    fn build(&mut self, ui: &mut UiFrame, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        self.build_glass(ui)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Selling to another's store

struct SellLine {
    /// the bag's line sold from
    index: u16,
    item_id: u32,
    count: u16,
}

#[derive(Default)]
pub struct BuyingStoreSellWindow {
    open: bool,
    aid: u32,
    store_id: u32,
    title: String,
    zeny_limit: u32,
    rows: Vec<StoreRow>,
    basket: Vec<SellLine>,
    offset: [usize; 2],
}

/// The bag's line a buyer may take `item_id` from: not worn, no cards (rAthena refuses those), the largest stack
pub fn sellable_line(bag: &[Item], item_id: u32) -> Option<&Item> {
    bag.iter()
        .filter(|i| i.item_id == item_id && !i.is_equipped() && i.slot.iter().all(|c| *c == 0) && i.count > 0)
        .max_by_key(|i| i.count)
}

impl BuyingStoreSellWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self, aid: u32, store_id: u32, title: String, zeny_limit: u32, rows: Vec<StoreRow>) {
        self.aid = aid;
        self.store_id = store_id;
        self.title = title;
        self.zeny_limit = zeny_limit;
        self.rows = rows;
        self.basket.clear();
        self.offset = [0; 2];
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.rows.clear();
        self.basket.clear();
    }

    /// The buyer `aid` closed: their list goes, if it is the one shown
    pub fn close_for_buyer(&mut self, aid: u32) {
        if self.open && self.aid == aid {
            self.close();
        }
    }

    fn price_of(&self, item_id: u32) -> u32 {
        self.rows.iter().find(|r| r.item.item_id == item_id).map_or(0, |r| r.item.price)
    }

    fn wanted_of(&self, item_id: u32) -> u16 {
        self.rows.iter().find(|r| r.item.item_id == item_id).map_or(0, |r| r.item.amount)
    }

    fn total(&self) -> u64 {
        self.basket.iter().map(|b| u64::from(b.count) * u64::from(self.price_of(b.item_id))).sum()
    }

    /// One more of `item_id` in the basket, while the buyer wants it and the bag has it
    pub fn add(&mut self, bag: &[Item], item_id: u32) {
        let Some(line) = sellable_line(bag, item_id) else {
            return;
        };
        let cap = self.wanted_of(item_id).min(u16::try_from(line.count.max(0)).unwrap_or(0));
        if let Some(b) = self.basket.iter_mut().find(|b| b.item_id == item_id) {
            b.count = (b.count + 1).min(cap);
        } else if cap > 0 {
            self.basket.push(SellLine { index: line.index, item_id, count: 1 });
        }
    }

    /// The sell request: (bag index, item id, amount) per basket line
    pub fn sell_request(&self) -> Option<GameEvent> {
        (!self.basket.is_empty() && self.total() <= u64::from(self.zeny_limit)).then(|| GameEvent::RequestSellToBuyingStore {
            aid: self.aid,
            store_id: self.store_id,
            items: self.basket.iter().map(|b| (b.index, b.item_id, b.count)).collect(),
        })
    }

    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let bag: Vec<Item> = ctx.character.inventory.all_items().to_vec();
        let title = if self.title.trim().is_empty() { "Buying store".to_string() } else { self.title.clone() };
        let s = glass_sheet::open(ui, BUYING_STORE_SELL_WINDOW_ID, &title, (1100.0, 620.0));
        let c = s.content;
        let touch = s.touch;
        let lh = glass::line(ui, 1.0);
        let (left, right) = panes(c, 0.55);
        glass::face(ui, left, 14.0);
        glass::face(ui, right, 14.0);
        let row_h = (2.0 * lh + 16.0).max(touch).ceil();

        let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "Wanted");
        let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
        let mut offset = self.offset[0];
        let shown = glass_sheet::rows(ui, B_LIST_SCROLL, B_ROW_BASE, SLOTS_MAX, area, row_h, &mut offset, self.rows.len(), None);
        self.offset[0] = offset;
        let mut add = None;
        for (i, r, tapped, _, _) in shown {
            let row = &self.rows[i];
            let have = sellable_line(&bag, row.item.item_id).map_or(0, |l| l.count.max(0) as u32);
            let in_basket = self.basket.iter().find(|b| b.item_id == row.item.item_id).map_or(0, |b| b.count);
            let can = have > 0 && row.item.amount > 0;
            glass::row(ui, r, in_basket > 0);
            let ic = (r.h - 16.0).min(36.0).floor();
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), row.icon.clone(), !can);
            let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
            let price = format!("{} z", format_thousands(i64::from(row.item.price)));
            let pw = glass::measure_bold(ui, &price, 1.0);
            let name = glass::fit_bold(ui, &row.name, r.w - ic - 40.0 - pw, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline(ui, t, 1.0), &name, if can { glass::INK } else { glass::INK_FAINT }, 1.0);
            let line = if have == 0 { format!("wants {} · you have none", row.item.amount) } else { format!("wants {} · you have {have}", row.item.amount) };
            glass::text(ui, r.x + ic + 20.0, glass::baseline(ui, t + lh + 4.0, 1.0), &line, glass::INK_SOFT, 1.0);
            glass::text_bold(ui, r.x + r.w - 12.0 - pw, glass::baseline(ui, t, 1.0), &price, glass::INK, 1.0);
            if tapped && can {
                add = Some(row.item.item_id);
            }
        }
        if let Some(item_id) = add {
            self.add(&bag, item_id);
        }
        if self.rows.is_empty() {
            glass_sheet::empty(ui, area, "This store has bought everything it wanted.");
        }

        let y = glass_sheet::caption(ui, right.x + 12.0, right.y + 10.0, "To sell");
        let total_h = touch;
        let area = Rect::new(right.x + 8.0, y, right.w - 16.0, right.y + right.h - 16.0 - total_h - y);
        let mut offset = self.offset[1];
        let shown = glass_sheet::rows(ui, B_BASKET_SCROLL, B_BASKET_BASE, SLOTS_MAX, area, row_h, &mut offset, self.basket.len(), None);
        self.offset[1] = offset;
        let mut change: Option<(usize, i32)> = None;
        for (slot, (i, r, _, _, _)) in shown.into_iter().enumerate() {
            let b = &self.basket[i];
            let name = self.rows.iter().find(|r| r.item.item_id == b.item_id).map_or_else(|| format!("#{}", b.item_id), |r| r.name.clone());
            let price = self.price_of(b.item_id);
            glass::row(ui, r, false);
            let bw = touch.floor();
            let minus = Rect::new(r.x + r.w - 2.0 * bw - 14.0, r.y + (r.h - bw) / 2.0, bw, bw);
            let plus = Rect::new(r.x + r.w - bw - 8.0, minus.y, bw, bw);
            let t = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
            let name = glass::fit_bold(ui, &name, minus.x - r.x - 24.0, 1.0);
            glass::text_bold(ui, r.x + 12.0, glass::baseline(ui, t, 1.0), &name, glass::INK, 1.0);
            let line = format!("{} × {} z = {} z", b.count, format_thousands(i64::from(price)), format_thousands(i64::from(price) * i64::from(b.count)));
            let line = glass::fit(ui, &line, minus.x - r.x - 24.0, 0.9);
            glass::text(ui, r.x + 12.0, glass::baseline(ui, t + lh + 4.0, 0.9), &line, glass::INK_SOFT, 0.9);
            if glass::button(ui, WidgetId(B_MINUS_BASE + slot as u32), minus, "-", glass::Kind::Secondary) {
                change = Some((i, -1));
            }
            let have = sellable_line(&bag, b.item_id).map_or(0, |l| l.count.max(0) as u16);
            let cap = self.wanted_of(b.item_id).min(have);
            if glass::button_enabled(ui, WidgetId(B_PLUS_BASE + slot as u32), plus, "+", glass::Kind::Secondary, b.count < cap) {
                change = Some((i, 1));
            }
        }
        match change {
            Some((i, -1)) => {
                if self.basket[i].count <= 1 {
                    self.basket.remove(i);
                } else {
                    self.basket[i].count -= 1;
                }
            }
            Some((i, _)) => {
                let item_id = self.basket[i].item_id;
                self.add(&bag, item_id);
            }
            None => {}
        }
        if self.basket.is_empty() {
            glass_sheet::empty(ui, area, "Nothing to sell");
        }
        let total = self.total();
        let over = total > u64::from(self.zeny_limit);
        let tr = Rect::new(right.x + 12.0, right.y + right.h - 8.0 - total_h, right.w - 24.0, total_h);
        glass::rule(ui, tr.x, tr.y, tr.w);
        let can_pay = format!("They can pay {} z", format_thousands(i64::from(self.zeny_limit)));
        glass::text(ui, tr.x, glass::baseline_in(ui, tr, 1.0), &can_pay, if over { glass::WARN } else { glass::INK_SOFT }, 1.0);
        glass::text_right(ui, tr.x + tr.w, glass::baseline_in(ui, tr, glass::BODY), &format!("You get {} z", format_thousands(total.min(i64::MAX as u64) as i64)), if over { glass::WARN } else { glass::INK }, glass::BODY);

        let request = self.sell_request();
        let labels = [
            (WidgetId(B_ACTION_BASE), "Cancel", false, true),
            (WidgetId(B_ACTION_BASE + 1), "Sell", true, request.is_some()),
        ];
        let (tapped, start) = s.actions(ui, &labels);
        match tapped {
            Some(0) => self.close(),
            Some(1) => {
                if let Some(request) = request {
                    events.push(request);
                    self.basket.clear();
                }
            }
            _ => {}
        }
        let hint = if over { "More than the buyer can pay." } else { "" };
        s.hints(ui, start, &[(&[G::A], "Add")], hint);
        if self.open && s.close(ui, B_CLOSE_ID) {
            self.close();
        }
        events
    }

    /// The buyer's list after a sale: `item_id` wants `sold` fewer
    pub fn record_sale(&mut self, item_id: u32, sold: u16) {
        if let Some(r) = self.rows.iter_mut().find(|r| r.item.item_id == item_id) {
            r.item.amount = r.item.amount.saturating_sub(sold);
            self.zeny_limit = self.zeny_limit.saturating_sub(u32::from(sold) * r.item.price);
        }
    }

    pub fn store(&self) -> (u32, u32) {
        (self.aid, self.store_id)
    }
}

impl Window for BuyingStoreSellWindow {
    fn has_grf_textures(&self) -> bool {
        true
    }
    fn set_has_grf_textures(&mut self, _value: bool) {}
    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for BuyingStoreSellWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }
    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        Vec::new()
    }
    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        self.build_glass(ui, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::item::ItemType;

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            index,
            item_id,
            item_type: ItemType::Etc,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            grade: 0,
            options: Default::default(),
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: format!("Item {item_id}"),
            resource_name: None,
        }
    }

    #[test]
    fn the_setup_asks_for_a_name_a_limit_it_can_pay_and_priced_lines() {
        let mut w = BuyingStoreSetupWindow::new();
        w.open(5);
        assert!(w.open_request(10_000).is_none(), "nothing wanted");
        w.want(&item(2, 909, 3));
        w.want(&item(2, 909, 3));
        assert_eq!(w.wanted.len(), 1, "an item is wanted once");
        w.set_line(909, 10, 20);
        assert!(w.open_request(10_000).is_none(), "no name");
        w.set_name("Jelly wanted");
        // no limit typed: what the lines cost (200 z), at most the zeny carried
        assert!(matches!(
            w.open_request(10_000),
            Some(GameEvent::RequestOpenBuyingStore { name, zeny_limit: 200, items }) if name == "Jelly wanted" && items == [(909, 10, 20)]
        ));
        assert!(matches!(w.open_request(150), Some(GameEvent::RequestOpenBuyingStore { zeny_limit: 150, .. })));
        assert!(w.open_request(0).is_none(), "no zeny, no store");
        w.set_limit(5000);
        assert!(w.open_request(4000).is_none(), "a limit more than carried");
        assert!(matches!(w.open_request(5000), Some(GameEvent::RequestOpenBuyingStore { zeny_limit: 5000, .. })));
        w.set_line(909, 0, 20);
        assert!(w.open_request(5000).is_none(), "an amount of none");
    }

    #[test]
    fn the_setup_holds_its_slots_and_the_bag_limit() {
        let mut w = BuyingStoreSetupWindow::new();
        w.open(2);
        for id in [909, 910, 911] {
            w.want(&item(2, id, 1));
        }
        assert_eq!(w.wanted.len(), 2, "two slots (a Shabby license)");
        // 9,999 at most in the bag after the purchase
        let mut w = BuyingStoreSetupWindow::new();
        w.open(5);
        w.want(&item(2, 909, 9_990));
        w.set_line(909, 50, 1);
        w.set_name("x");
        assert!(matches!(w.open_request(100), Some(GameEvent::RequestOpenBuyingStore { items, .. }) if items == [(909, 9, 1)]));
    }

    fn row(item_id: u32, amount: u16, price: u32) -> StoreRow {
        StoreRow { item: BuyingStoreItem { item_id, amount, price, item_type: 3 }, name: format!("Item {item_id}"), icon: None }
    }

    #[test]
    fn a_seller_sells_what_the_buyer_wants_and_the_bag_has() {
        let mut w = BuyingStoreSellWindow::new();
        w.open(2000001, 7, "Buying".into(), 100, vec![row(909, 3, 20), row(910, 5, 10)]);
        let mut carded = item(9, 910, 4);
        carded.slot[0] = 4001;
        let bag = vec![item(4, 909, 10), carded];
        for _ in 0..5 {
            w.add(&bag, 909);
        }
        w.add(&bag, 910);
        // three wanted (not five), and the carded stack is refused
        assert!(matches!(
            w.sell_request(),
            Some(GameEvent::RequestSellToBuyingStore { aid: 2000001, store_id: 7, items }) if items == [(4, 909, 3)]
        ));
        // more than the buyer can pay
        let mut w = BuyingStoreSellWindow::new();
        w.open(2000001, 7, "Buying".into(), 30, vec![row(909, 3, 20)]);
        w.add(&bag, 909);
        assert!(w.sell_request().is_some());
        w.add(&bag, 909);
        assert!(w.sell_request().is_none(), "40 z, the buyer has 30");
        w.close_for_buyer(2000001);
        assert!(!w.is_open());
    }

    #[test]
    fn our_store_counts_down_what_it_bought() {
        let mut w = MyBuyingStoreWindow::new();
        w.open("Buying".into(), 200, vec![row(909, 10, 20)]);
        assert_eq!(w.record_purchase(909, 3, 140).as_deref(), Some("Item 909"));
        assert_eq!((w.rows()[0].item.amount, w.zeny_limit()), (7, 140));
        w.on_escape_for_test();
        assert!(!w.is_open() && w.is_active(), "put away, still open");
        w.show();
        assert!(w.is_open());
        w.close();
        assert!(!w.is_active());
        w.show();
        assert!(!w.is_open(), "a closed store has no sheet");
    }

    impl MyBuyingStoreWindow {
        fn on_escape_for_test(&mut self) {
            self.open = false;
        }
    }
}
