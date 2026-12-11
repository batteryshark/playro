use super::input_dialog::{InputDialog, InputDialogConfig, InputDialogLayout, InputDialogResult};
use super::item_info_window::{CARD_ILLUST_WINDOW_ID, CARD_INFO_WINDOW_ID, ITEM_INFO_WINDOW_ID};
use crate::helper::CHECKBOX;
use crate::helper::dialog_container::DialogContainer;
use crate::helper::format::format_thousands;
use crate::helper::window_chrome::{
    FOOTER_TEX, ITEMWIN_MID_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container,
    draw_footer, draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::character::Character;
use nostalre_game::data_table::DataTable;
use nostalre_game::event::GameEvent;
use nostalre_game::npc_shop::{NpcShopData, NpcShopMode, ShopKind};
use nostalre_ui::context::PhysicalKeyCode as KeyCode;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, RESIZE_HANDLE_TEX, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

pub const INPUT_WIN_ID: WidgetId = WidgetId(701);
pub const OUTPUT_WIN_ID: WidgetId = WidgetId(702);
const BUY_SELL_BTN_ID: WidgetId = WidgetId(703);
const CANCEL_BTN_ID: WidgetId = WidgetId(704);
const QTY_INPUT_ID: WidgetId = WidgetId(709);
/// The amount popup's window (an InputDialog's window is its base id + 3)
pub const QTY_POPUP_WIN_ID: WidgetId = WidgetId(QTY_INPUT_ID.0 + 3);
const SCROLL_UP_ID: WidgetId = WidgetId(707);
const SCROLL_DOWN_ID: WidgetId = WidgetId(708);
const SCROLL_THUMB_ID: WidgetId = WidgetId(710);
const OUT_SCROLL_UP_ID: WidgetId = WidgetId(711);
const OUT_SCROLL_DOWN_ID: WidgetId = WidgetId(712);
const OUT_SCROLL_THUMB_ID: WidgetId = WidgetId(713);
const INPUT_RESIZE_ID: WidgetId = WidgetId(714);
const DRAG_ALL_CHECK_ID: WidgetId = WidgetId(715);
const ITEM_BASE_ID: u32 = 720;
const BASKET_BASE_ID: u32 = 780;
/// iOS: the round ✕ (as Cancel) and the basket's scroll arrows (712 is the amount popup's window)
const SHOP_CLOSE_X_ID: WidgetId = WidgetId(716);
const TOUCH_OUT_SCROLL_UP_ID: WidgetId = WidgetId(717);
const TOUCH_OUT_SCROLL_DOWN_ID: WidgetId = WidgetId(718);
/// d28: Sell junk (the items marked junk into the sell basket)
const SELL_JUNK_ID: WidgetId = WidgetId(719);
/// fx2 (rv2 F33): each list row's "+" (buying asks how many; selling takes the whole stack while "Whole stack" is on, else asks, d60c)
const QUICK_ADD_BASE: u32 = 18960;
/// fx2 (rv2 F31): the sheet header's Buy | Sell tabs (a plain shop)
const TAB_BUY_ID: WidgetId = WidgetId(19010);
const TAB_SELL_ID: WidgetId = WidgetId(19011);
/// fy2 (rv4 S4): upright, the details strip's tap (opens it out, or back)
const DETAIL_EXPAND_ID: WidgetId = WidgetId(19012);
/// fx2 (rv2 F34): how long the sheet says what the last deal did (ms)
const DEAL_NOTE_MS: u64 = 6_000;
/// fx2 (rv2 F34): how long the sheet waits for the server's fresh list after a deal before it closes (ms)
const REFRESH_WAIT_MS: u64 = 2_500;
/// pS: the glass sheet as wide as three columns take (list, details, basket); the old two-column sheet was 960
const TOUCH_MAX_W: f32 = 1120.0;
const TOUCH_MAX_H: f32 = 580.0;
/// pS: the room (units) a sheet needs for the details pane beside the list and the basket
const COLUMNS_MIN_W: f32 = 760.0;
/// pS: upright, the room a sheet needs for the list, the details and the basket under one another
const STACK_MIN_H: f32 = 760.0;
const STACK_MAX_W: f32 = 720.0;
const STACK_MAX_H: f32 = 1240.0;
/// pS: the details pane's controls (the list's rows stop well before them: [`TOUCH_MAX_ROWS`])
const DETAIL_SCROLL_UP_ID: WidgetId = WidgetId(770);
const DETAIL_SCROLL_DOWN_ID: WidgetId = WidgetId(771);
const DETAIL_ADD_ID: WidgetId = WidgetId(772);
const DETAIL_ART_ID: WidgetId = WidgetId(773);
const TOUCH_MAX_ROWS: usize = 48;
const TOUCH_PAD: f32 = 16.0;
const TOUCH_GAP: f32 = 12.0;
/// sp: the controller's hint bar: at most two rows (a narrow sheet leaves the last hints out)
const HINT_ROWS: usize = 2;

const WIN_W: f32 = 280.0;
const WIN_GAP: f32 = 10.0;
const TITLE_H: f32 = 17.0;
const CONTAINER_PAD_LEFT: f32 = 16.0;
const CONTAINER_PAD_RIGHT: f32 = 3.0;
const CONTAINER_PAD_Y: f32 = 5.0;
const ITEM_ROW_H: f32 = 32.0;
const FOOTER_H: f32 = 27.0;
/// iOS: the client draws the shop this much larger (client ui/in_game.rs IOS_DIALOG_MAGNIFY)
const IOS_MAGNIFY_TARGET: f32 = 1.8;
const INPUT_MIN_ROWS: usize = 2;
const INPUT_MAX_ROWS: usize = 9;
const INPUT_DEFAULT_ROWS: usize = 8;
const OUTPUT_VISIBLE_ROWS: usize = 2;
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;
use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::pad_glyph::PadGlyph;
const ICON_SIZE: f32 = 24.0;
const ICON_OFFSET_X: f32 = 4.0;
const ICON_OFFSET_Y: f32 = 2.0;

const BUY_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_BUY,
    hover: nostalre_resources::ui::BTN_BUY_A,
    pressed: nostalre_resources::ui::BTN_BUY_B,
};
const SELL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_SELL,
    hover: nostalre_resources::ui::BTN_SELL_A,
    pressed: nostalre_resources::ui::BTN_SELL_B,
};
const CANCEL_BTN_TEX: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};

const RESIZE_SIZE: f32 = 13.0;
const CHECK_SIZE: f32 = 12.0;
const CHECK_X: f32 = 12.0;
const CHECK_BOTTOM: f32 = 20.0;
const MSI_NOQUESTION_ITEMCOUNT: u16 = 295;

// A barter shop, as the rig draws Dietrich's: wider, five two-row entries in both windows: the item and its name,
// then what it costs in items (amounts under them) and its zeny
const BARTER_WIN_W: f32 = 364.0;
const BARTER_ROWS: usize = 5;
const BARTER_ICON_X: f32 = 44.0;
const BARTER_NAME_X: f32 = 76.0;
const BARTER_COST_X: f32 = 76.0;
const BARTER_COST_STEP: f32 = 45.0;
/// The cost slots an empty basket entry shows
const BARTER_BASKET_COSTS: usize = 2;

/// Size and rows of the two windows for the open shop's kind
struct ListLayout {
    win_w: f32,
    row_h: f32,
    input_rows: usize,
    output_rows: usize,
}
const NOQUESTION_ITEMCOUNT_FALLBACK: &str = "Toggle Item Amount.";

/// Which side of the basket the open quantity popup is answering.
#[derive(Clone, Copy, PartialEq, Debug)]
enum QtyTarget {
    AddToBasket { item_index: usize },
    RemoveFromBasket { basket_index: usize },
}

pub struct NpcShop {
    pub has_grf_textures: bool,
    pub shop: NpcShopData,
    qty_popup: Option<(QtyTarget, InputDialog)>,
    /// ux: the glass popup's picker (the shared one, amount.rs), following `qty_popup`
    qty_amount: Option<crate::amount::Amount>,
    btn_size: (f32, f32),
    /// iOS: the touch minimum (44 points) in the shop windows' space, from the last frame (`UiFrame::touch_min`);
    /// 0 elsewhere. Rows, buttons and the footer grow to it.
    touch_min: f32,
    /// iOS: the most list rows the windows hold and still fit the screen at the client's magnification
    max_rows: usize,
    scroll_offset: usize,
    output_scroll_offset: usize,
    input_visible_rows: usize,
    resize_start_rows: Option<usize>,
    container: DialogContainer,
    drag_all: bool,
    /// Where the keys are ([`NpcShop::keys`])
    focus: Focus,
    /// The basket line the keys picked
    basket_pick: usize,
    /// d41: where in the list the keys are (the line's place, not the item): a line staged whole leaves the sell list,
    /// and the pick then stays at this place (the next line, the previous at the end) instead of the top
    list_at: usize,
    /// d41: the list's visible rows (LT / RT page by them), from the last frame's layout
    page_rows: usize,
    /// d28b: a question (the Sell junk confirm) is over the shop: its keys are the question's
    pub question_up: bool,
    /// d28b: the Sell junk confirm said yes: next frame the junk goes in the basket and is sold
    pub sell_junk_now: bool,
    /// sg: the sell guard's confirm said yes: next frame the basket sells as it is
    pub guard_ok_now: bool,
    /// pS: the line (its index in the shop's list) the details pane shows: the list's pick, or the basket line
    /// tapped (or the keys are on)
    detail: Option<usize>,
    /// sb: the details show this basket line (tapped, or the keys are on it): its button takes it out, not adds
    detail_basket: Option<usize>,
    /// fy2 (rv4 S4): upright, the details opened out (a tap on its strip); else a two-line strip and the list the rest
    detail_full: bool,
    /// pS: the shown item's description wrapped (for which line and item, how wide) and its first line in sight
    detail_key: Option<(usize, u32, u32)>,
    detail_lines: Vec<String>,
    detail_offset: usize,
    /// pS: pictures the pane drew that the client has not been asked to load yet (`take_wanted_textures`)
    asked: std::collections::HashSet<String>,
    wanted: Vec<String>,
    /// fx2 (rv2 F34): a deal sent from the glass sheet that stays open: what it was, until the server answers
    pending_deal: Option<PendingDeal>,
    /// fx2 (rv2 F34): the deal answered (or the other tab tapped), the fresh list asked for: since when (the UI clock;
    /// 0 until first drawn) and whether the sheet closes if it never comes (after a deal the server forgot the shop)
    awaiting_list: Option<(u64, bool)>,
    /// fx2 (rv2 F34): the last deal's line on the sheet ("Sold 30 items · +150 z") and since when it shows
    deal_note: Option<(String, u64)>,
    /// fx2: the NPC the last Buy / Sell was asked of (the deal popup's dialog is closed, its NPC forgotten, before the
    /// list comes, and the list names no NPC): the shop's NPC for its tabs and for asking again after a deal
    pub deal_npc: u32,
}

/// fx2 (rv2 F34): a deal the glass sheet sent and stays open for: the shop's NPC (to ask for its list again), which
/// side, how many pieces and their zeny
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingDeal {
    pub npc_id: u32,
    pub mode: NpcShopMode,
    pub pieces: i64,
    pub zeny: i64,
}

impl PendingDeal {
    /// The deal type the server's 0x00c5 takes: 0 buy, 1 sell
    pub fn deal_type(&self) -> u8 {
        u8::from(self.mode == NpcShopMode::Sell)
    }

    /// The toast's title and line: ("Sold", "30 items · +150 z"), ("Bought", "5 items · −2,500 z")
    pub fn toast(&self) -> (&'static str, String) {
        let pieces = if self.pieces == 1 { "1 item".to_string() } else { format!("{} items", format_thousands(self.pieces)) };
        match self.mode {
            NpcShopMode::Sell => ("Sold", format!("{pieces} · +{} z", format_thousands(self.zeny))),
            NpcShopMode::Buy => ("Bought", format!("{pieces} · −{} z", format_thousands(self.zeny))),
        }
    }
}

/// fx2 (rv2 F32): the most of one line Buy can add, and why when something other than the 999 cap holds it: what
/// the zeny left after the basket pays (`zeny_left` / `price`), the weight the bag still takes (`room` / `unit`,
/// both in the server's tenths) and a market's stock
pub fn buy_cap(zeny_left: i64, price: i64, room: i64, unit: i64, stock: Option<u32>) -> (i32, Option<String>) {
    let mut most = 999_i64;
    let mut why = None;
    if price > 0 && zeny_left / price < most {
        most = (zeny_left / price).max(0);
        why = Some(format!("Your zeny allows {}", format_thousands(most)));
    }
    if unit > 0 && room / unit < most {
        most = (room / unit).max(0);
        why = Some(format!("Your bag's weight allows {}", format_thousands(most)));
    }
    if let Some(stock) = stock
        && i64::from(stock) < most
    {
        most = i64::from(stock);
        why = Some(format!("{} in stock", format_thousands(most)));
    }
    (most.max(1) as i32, why)
}

/// The basket line the keys picked, while a controller is in use
const PICK_TINT: [f32; 4] = [0.20, 0.42, 0.88, 0.50];

/// The side of a shop the keys work
#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    List,
    Basket,
    /// The footer's Buy (or Sell), or its Cancel
    Buttons {
        cancel: bool,
    },
}

/// fx2 (rv2 F31): the side a plain shop's glass sheet opens on, the deal dialog skipped: Sell (1) while the bag holds
/// junk to sell, else Buy (0); the header's tabs turn to the other
pub fn first_deal_type(has_junk: bool) -> u8 {
    u8::from(has_junk)
}

impl Default for NpcShop {
    fn default() -> Self {
        Self::new()
    }
}

impl NpcShop {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            shop: NpcShopData::new(),
            qty_popup: None,
            qty_amount: None,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            touch_min: 0.0,
            max_rows: usize::MAX,
            scroll_offset: 0,
            output_scroll_offset: 0,
            input_visible_rows: INPUT_DEFAULT_ROWS,
            resize_start_rows: None,
            container: DialogContainer::new(),
            drag_all: true,
            focus: Focus::List,
            basket_pick: 0,
            list_at: 0,
            page_rows: INPUT_DEFAULT_ROWS,
            question_up: false,
            sell_junk_now: false,
            guard_ok_now: false,
            detail: None,
            detail_basket: None,
            detail_full: false,
            detail_key: None,
            detail_lines: Vec::new(),
            detail_offset: 0,
            asked: std::collections::HashSet::new(),
            wanted: Vec::new(),
            pending_deal: None,
            awaiting_list: None,
            deal_note: None,
            deal_npc: 0,
        }
    }

    /// fx2 (rv2 F34): the deal the sheet sent and stays open for (taken once, by the server's answer)
    pub fn take_pending_deal(&mut self) -> Option<PendingDeal> {
        self.pending_deal.take()
    }

    /// fx2 (rv2 F34): the deal went through: the sheet says so and waits for the list the client asked for again
    pub fn deal_done(&mut self, line: String) {
        self.deal_note = Some((line, 0));
        self.awaiting_list = Some((0, true));
    }

    /// fx2 (rv2 F34): a fresh list arrived (after a deal, or a Buy | Sell tab): the pick and the details start over
    pub fn list_arrived(&mut self) {
        self.awaiting_list = None;
        self.shop.selected_index = None;
        self.detail = None;
        self.detail_basket = None;
        self.detail_key = None;
        self.detail_lines.clear();
        self.detail_offset = 0;
        self.basket_pick = 0;
        self.list_at = 0;
        self.focus = Focus::List;
    }

    /// d60c: a sale's whole stack without asking while drag-all is on: the glass sheet's "Whole stack" switch (beside
    /// Sell junk), the desktop windows' box; off, it asks how many (the whole stack filled in)
    fn whole_stacks(&self) -> bool {
        self.drag_all
    }

    /// sb: the basket line the details show (tapped, or the keys are on it) while it is still that item's line
    fn shown_basket_line(&self) -> Option<usize> {
        let ci = self.detail_basket?;
        let line = self.shop.basket.get(ci)?;
        (Some(line.source_index) == self.detail).then_some(ci)
    }

    /// pS: the line the details pane shows
    pub fn detail_index(&self) -> Option<usize> {
        self.detail
    }

    /// sp: a controller's right stick: the details pane's description scrolled `lines` (down positive); the pick
    /// stays where it is. Kept in range where it is drawn
    pub fn pad_scroll_detail(&mut self, lines: i32) {
        self.detail_offset = self.detail_offset.saturating_add_signed(lines as isize);
        let max = self.detail_lines.len().saturating_sub(1);
        self.detail_offset = self.detail_offset.min(max);
    }

    /// sp: the details pane's first description line shown
    pub fn detail_offset(&self) -> usize {
        self.detail_offset
    }

    /// pS: the item pictures the details pane drew that the client has not loaded yet (asked once each)
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    fn want(&mut self, path: &str) {
        if !path.is_empty() && self.asked.insert(path.to_string()) {
            self.wanted.push(path.to_string());
        }
    }

    /// d28b: what Sell junk would sell: (name, count, zeny) per line, from the sell list's prices; sg: the junk set
    /// (marked or by the rules), and the junk the sell guard keeps back (name as shown, why)
    #[allow(clippy::type_complexity)]
    pub fn junk_lines(&self, c: &Character, data: &DataTable) -> (Vec<(String, i16, i64)>, Vec<(String, Vec<nostalre_game::junk::SellWhy>)>) {
        let keep = nostalre_game::stash::Keep::of(c);
        let mut sell = Vec::new();
        let mut kept = Vec::new();
        for i in self.shop.visible_sell_indices() {
            let Some(item) = self.shop.item_at(i) else { continue };
            let left = self.shop.sell_item_remaining(i);
            if left <= 0 || nostalre_game::junk::junk_why(item, &c.bag).is_none() {
                continue;
            }
            let guard = nostalre_game::junk::sell_guard(item, &c.bag, &keep);
            if guard.is_empty() {
                sell.push((item.name.clone(), left, i64::from(self.shop.item_price(i)) * i64::from(left)));
            } else {
                kept.push((self.shop.item_display_name(i, data, &c.char_names), guard));
            }
        }
        (sell, kept)
    }

    /// sg: a sell list line Sell junk takes: junk now and nothing the sell guard keeps
    fn sells_as_junk(&self, i: usize, c: &Character, keep: &nostalre_game::stash::Keep) -> bool {
        self.shop.item_at(i).is_some_and(|it| {
            nostalre_game::junk::junk_why(it, &c.bag).is_some() && nostalre_game::junk::sell_guard(it, &c.bag, keep).is_empty()
        })
    }

    /// sg: the basket's lines the sell guard asks about: (name as shown, why)
    fn guarded_basket(&self, ctx: &BuildCtx) -> Vec<(String, Vec<nostalre_game::junk::SellWhy>)> {
        let c = &*ctx.character;
        let keep = nostalre_game::stash::Keep::of(c);
        self.shop
            .basket
            .iter()
            .filter_map(|b| {
                let item = &self.shop.sell_items.get(b.source_index)?.item;
                let why = nostalre_game::junk::sell_guard(item, &c.bag, &keep);
                (!why.is_empty()).then(|| (self.shop.item_display_name(b.source_index, ctx.data, &c.char_names), why))
            })
            .collect()
    }

    pub fn drag_all(&self) -> bool {
        self.drag_all
    }

    pub fn set_drag_all(&mut self, value: bool) {
        self.drag_all = value;
    }
}

impl Window for NpcShop {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(BUY_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        self.container.has_grf_textures = true;
        self.container.set_texture_sizes(size_fn);
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = DialogContainer::grf_texture_paths();
        paths.extend_from_slice(&[
            BUY_BTN.normal,
            BUY_BTN.hover,
            BUY_BTN.pressed,
            SELL_BTN.normal,
            SELL_BTN.hover,
            SELL_BTN.pressed,
            CANCEL_BTN_TEX.normal,
            CANCEL_BTN_TEX.hover,
            CANCEL_BTN_TEX.pressed,
            TITLEBAR_TEX,
            ITEMWIN_MID_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            RESIZE_HANDLE_TEX,
            CHECKBOX.off,
            CHECKBOX.on,
        ]);
        paths.extend(scrollbar::grf_texture_paths());
        paths
    }
}

impl InGameWindow for NpcShop {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.shop.is_open()
    }

    fn setup_modal(&self, ui: &mut UiFrame) {
        if !self.shop.is_open() {
            return;
        }
        // sb: every window the shop opens over itself counts as its own: the item sheet (a hold, R3), a card's sheet
        // and its picture (the details' art, the sheet's View), the questions (Sell junk, the sell guard). One left
        // out opened dead under the modal set: the playtest soft-lock (the sheet's Drops opened the Journal)
        let mut modal_ids = vec![
            INPUT_WIN_ID,
            OUTPUT_WIN_ID,
            ITEM_INFO_WINDOW_ID,
            CARD_INFO_WINDOW_ID,
            CARD_ILLUST_WINDOW_ID,
            super::confirm_dialog::WINDOW_ID,
        ];
        if let Some((_, ref dialog)) = self.qty_popup {
            modal_ids.push(dialog.win_id());
        }
        ui.set_modal(&modal_ids);
    }

    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.shop.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.qty_popup.is_some() {
            self.qty_popup = None;
            return Vec::new();
        }
        vec![GameEvent::RequestNpcShopClose]
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.shop.is_open() {
            return Vec::new();
        }

        // iOS: sized for the client's magnification (IOS_DIALOG_MAGNIFY, 1.8): 44-point rows and buttons there, and
        // no more rows than fit the screen at that size (taller, the windows would not be magnified at all)
        let ppu = ui.ctx.points_per_unit;
        if ppu > 0.0 {
            self.touch_min = 44.0 / (ppu * IOS_MAGNIFY_TARGET);
            let room = (ui.ctx.screen_height - 16.0) / IOS_MAGNIFY_TARGET;
            let fixed = TITLE_H + 2.0 * CONTAINER_PAD_Y + self.footer_h();
            let row_h = ITEM_ROW_H.max(self.touch_min);
            self.max_rows = (((room - fixed) / row_h).floor() as usize).max(INPUT_MIN_ROWS);
        } else {
            self.touch_min = 0.0;
            self.max_rows = usize::MAX;
        }
        let mut events = Vec::new();
        // the amount popup takes the keys while it is up; the Enter that opened it is not its answer too
        // d28b: the Sell junk confirm said yes: into the basket, sold
        if std::mem::take(&mut self.sell_junk_now) {
            self.sell_junk(ctx);
            self.confirm(ctx, &mut events);
        }
        // sg: the sell guard's confirm said yes: the basket sells as it is
        if std::mem::take(&mut self.guard_ok_now) {
            self.confirm_as(ctx, &mut events, true);
        }
        if self.qty_popup.is_none() && !self.question_up {
            self.keys(ui, ctx, &mut events);
            if self.qty_popup.is_some() {
                ui.ctx.key_enter = false;
            }
        }

        if self.touch_layout() {
            self.build_touch(ui, ctx, &mut events);
            return events;
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;

        let input_default_x = 100.0;
        let input_default_y = 100.0;
        let output_default_x = input_default_x + self.layout().win_w + WIN_GAP;

        let (input_win_h, output_win_h) = self.window_heights();

        let output_default_y = input_default_y + input_win_h - output_win_h;

        let input_rect = self.build_input_window(
            ui,
            &mut events,
            ctx,
            input_default_x,
            input_default_y,
            input_win_h,
        );
        if let Some((source_id, basket_index)) = ui.drop_zone(input_rect)
            && source_id == OUTPUT_WIN_ID
        {
            self.drop_on_input(basket_index, ctx);
        }

        let output_rect = self.build_output_window(
            ui,
            &mut events,
            ctx,
            output_default_x,
            output_default_y,
            output_win_h,
        );

        if let Some((source_id, item_idx)) = ui.drop_zone(output_rect)
            && source_id == INPUT_WIN_ID
        {
            self.drop_on_output(item_idx, ctx);
        }

        if self.qty_popup.is_some() {
            self.build_quantity_popup(ui);
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl NpcShop {
    /// The buttons' size: the texture's, grown to the touch minimum (iOS), keeping its proportions
    fn button_size(&self) -> (f32, f32) {
        let (w, h) = self.btn_size;
        let s = (self.touch_min / h.max(1.0)).max(1.0);
        (w * s, h * s)
    }

    /// The footer under a list: room for its buttons
    fn footer_h(&self) -> f32 {
        FOOTER_H.max(self.button_size().1 + 7.0)
    }

    fn layout(&self) -> ListLayout {
        if self.shop.is_barter() {
            return ListLayout {
                win_w: BARTER_WIN_W,
                row_h: (2.0 * ITEM_ROW_H).max(self.touch_min),
                input_rows: BARTER_ROWS,
                output_rows: BARTER_ROWS,
            };
        }
        ListLayout {
            win_w: WIN_W,
            row_h: ITEM_ROW_H.max(self.touch_min),
            input_rows: self.input_visible_rows.max(INPUT_MIN_ROWS).min(self.max_rows),
            output_rows: OUTPUT_VISIBLE_ROWS
                .max(self.shop.basket.len().min(5))
                .max(2)
                .min(self.max_rows),
        }
    }

    fn window_heights(&self) -> (f32, f32) {
        let layout = self.layout();
        let height = |rows: usize| {
            TITLE_H + CONTAINER_PAD_Y + rows as f32 * layout.row_h + CONTAINER_PAD_Y + self.footer_h()
        };
        (height(layout.input_rows), height(layout.output_rows))
    }

    /// The input (item list) and output (basket) windows with their current
    /// sizes, for a gallery/packer to lay out. Empty while the shop is closed.
    pub fn gallery_windows(&self) -> Vec<(WidgetId, (f32, f32))> {
        if !self.shop.is_open() {
            return Vec::new();
        }
        let (input_h, output_h) = self.window_heights();
        let w = self.layout().win_w;
        vec![(INPUT_WIN_ID, (w, input_h)), (OUTPUT_WIN_ID, (w, output_h))]
    }

    fn build_input_window(
        &mut self,
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
        ctx: &BuildCtx,
        default_x: f32,
        default_y: f32,
        win_h: f32,
    ) -> Rect {
        let layout = self.layout();
        let barter = self.shop.is_barter();
        let win_w = layout.win_w;
        let title_h = TITLE_H;
        let footer_h = self.footer_h();
        let row_h = layout.row_h;
        let pad_left = CONTAINER_PAD_LEFT;
        let pad_right = CONTAINER_PAD_RIGHT;
        let pad_y = CONTAINER_PAD_Y;
        let scrollbar_w = SCROLLBAR_W;

        let visible_indices = self.list_indices();
        let item_count = visible_indices.len();
        let visible = layout.input_rows;

        ui.ensure_in_z_order_with(INPUT_WIN_ID, WindowOrder::Foreground);
        let win = ui.window_at(INPUT_WIN_ID, win_w, win_h, title_h, default_x, default_y);
        ui.interact(INPUT_WIN_ID, Rect::new(win.x, win.y, win_w, win_h));

        let grf = self.has_grf_textures;
        let text_color = text_color(grf);

        draw_titlebar(ui, win.x, win.y, win_w, title_h, grf);
        let title = match self.shop.mode {
            Some(NpcShopMode::Buy) => "Shop Items",
            Some(NpcShopMode::Sell) => "Available Items for selling",
            None => "",
        };
        ui.text(win.x + (17.0), win.y + title_h - (3.0), title, text_color);

        let container_y = win.y + title_h;
        let container_h = win_h - title_h - footer_h;
        draw_container(ui, win.x, container_y, win_w, container_h, grf);

        let max_scroll = item_count.saturating_sub(visible);

        let list_y = container_y + pad_y;
        let icon_size = ICON_SIZE;
        let name_x = win.x + pad_left + (ICON_OFFSET_X) + icon_size + (4.0);
        let row_content_w = win_w - pad_left - pad_right - scrollbar_w;

        let icon_x = win.x + pad_left + ICON_OFFSET_X;
        for i in 0..visible {
            let ry = list_y + i as f32 * row_h;
            let Some(&item_idx) = visible_indices.get(self.scroll_offset + i) else {
                if grf {
                    let x = if barter {
                        win.x + BARTER_ICON_X
                    } else {
                        icon_x
                    };
                    draw_slot(ui, x, ry + ICON_OFFSET_Y);
                }
                continue;
            };

            let row_rect = Rect::new(win.x + pad_left, ry, row_content_w, row_h);
            let widget_id = WidgetId(ITEM_BASE_ID + i as u32);
            let response = ui.interact(widget_id, row_rect);
            let is_selected = self.shop.selected_index == Some(item_idx);

            if barter {
                let name = self.item_display_name(item_idx, ctx);
                let entry = BarterEntry {
                    x: win.x,
                    y: ry,
                    w: win_w - scrollbar_w,
                    index: item_idx,
                    under_item: self.shop.stock_left(item_idx).map(i64::from),
                    times: 1,
                    cost_slots: 0,
                    selected: is_selected,
                };
                draw_barter_entry(ui, ctx.data, &self.shop, &entry, &name, grf, text_color);
            } else {
                if grf {
                    draw_slot(ui, icon_x, ry + ICON_OFFSET_Y);
                }
                if let Some(icon_path) = self.shop.item_icon_path(item_idx) {
                    let identified = self.shop.item_is_identified(item_idx);
                    draw_item_icon(ui, icon_path, icon_x, ry + ICON_OFFSET_Y, identified);
                }

                if is_selected {
                    let (v, idx) = draw::quad_vertices(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        [0.20, 0.42, 0.88, 0.50],
                    );
                    ui.draw_calls.push(DrawCall {
                        vertices: v.into(),
                        indices: idx.into(),
                        texture: TextureRef::White,
                    });
                }

                // Under the icon: what is left to sell, or a market's stock (kRO draws both like a stack's count)
                let left = match self.shop.mode {
                    Some(NpcShopMode::Sell) => {
                        Some(i64::from(self.shop.sell_item_remaining(item_idx)))
                    }
                    _ => self.shop.stock_left(item_idx).map(i64::from),
                };
                if let Some(left) = left {
                    draw_count(ui, icon_x, ry + ICON_OFFSET_Y, left, text_color);
                }

                let name = self.item_display_name(item_idx, ctx);
                let text_y = ry + row_h - (8.0);
                ui.text(name_x, text_y, &name, text_color);

                let price_right = win.x + win_w - pad_right - scrollbar_w - (8.0);
                draw_shop_price(
                    ui,
                    price_right,
                    text_y,
                    self.shop.item_base_price(item_idx),
                    self.shop.item_price(item_idx),
                    text_color,
                );
            }

            if response.clicked() {
                self.shop.selected_index = Some(item_idx);
                let drag_icon = self.shop.item_icon_path(item_idx);
                ui.drag_source(INPUT_WIN_ID, item_idx, drag_icon, (icon_size, icon_size));
            }
            if response.double_clicked() {
                self.drop_on_output(item_idx, ctx);
            }
            if response.right_clicked()
                && let Some(item) = self.shop.item_at(item_idx)
            {
                events.push(GameEvent::ShowItemInfoDirect {
                    item: Box::new(item.clone()),
                });
            }
        }

        if item_count > visible {
            let sb_x = win.x + win_w - scrollbar_w - (1.0);
            let content_rect = Rect::new(win.x, container_y, win_w, container_h);
            self.scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: SCROLL_UP_ID,
                    down: SCROLL_DOWN_ID,
                    thumb: SCROLL_THUMB_ID,
                },
                self.scroll_offset,
                visible,
                max_scroll,
                content_rect,
                sb_x,
                container_y,
                container_h,
            );
        }

        let footer_y = win.y + win_h - footer_h;
        draw_footer(ui, win.x, footer_y, win_w, footer_h, grf);

        // kRO offers the toggle only while selling
        if self.shop.mode == Some(NpcShopMode::Sell) {
            let check_rect = Rect::new(
                win.x + CHECK_X,
                win.y + win_h - CHECK_BOTTOM,
                CHECK_SIZE,
                CHECK_SIZE,
            );
            let label = ctx
                .data
                .msg_string
                .as_ref()
                .and_then(|table| table.get(MSI_NOQUESTION_ITEMCOUNT))
                .unwrap_or(NOQUESTION_ITEMCOUNT_FALLBACK);
            let mut checked = self.drag_all;
            if ui
                .checkbox(DRAG_ALL_CHECK_ID, check_rect, &mut checked, &CHECKBOX)
                .clicked()
            {
                self.drag_all = checked;
            }
            ui.text(
                check_rect.x + CHECK_SIZE + 4.0,
                check_rect.y + CHECK_SIZE - 2.0,
                label,
                text_color,
            );
        }

        // a barter keeps its five entries
        if barter {
            return win;
        }
        let resize_rect = Rect::new(
            win.x + win_w - RESIZE_SIZE,
            footer_y + footer_h - RESIZE_SIZE,
            RESIZE_SIZE,
            RESIZE_SIZE,
        );
        let resize = ui.resize_handle(INPUT_RESIZE_ID, resize_rect);
        if resize.started {
            self.resize_start_rows = Some(self.input_visible_rows);
        }
        if resize.dragging
            && let Some(start_rows) = self.resize_start_rows
        {
            let new = (start_rows as f32 + resize.delta_y / row_h).round() as i32;
            self.input_visible_rows =
                new.clamp(INPUT_MIN_ROWS as i32, INPUT_MAX_ROWS as i32) as usize;
        }

        win
    }

    fn build_output_window(
        &mut self,
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
        ctx: &BuildCtx,
        default_x: f32,
        default_y: f32,
        win_h: f32,
    ) -> Rect {
        let layout = self.layout();
        let barter = self.shop.is_barter();
        let win_w = layout.win_w;
        let title_h = TITLE_H;
        let footer_h = self.footer_h();
        let row_h = layout.row_h;
        let pad_left = CONTAINER_PAD_LEFT;
        let pad_right = CONTAINER_PAD_RIGHT;
        let pad_y = CONTAINER_PAD_Y;
        let scrollbar_w = SCROLLBAR_W;
        let (btn_w, btn_h) = self.button_size();

        ui.ensure_in_z_order_with(OUTPUT_WIN_ID, WindowOrder::Foreground);
        let win = ui.window_at(OUTPUT_WIN_ID, win_w, win_h, title_h, default_x, default_y);
        ui.interact(OUTPUT_WIN_ID, Rect::new(win.x, win.y, win_w, win_h));

        let grf = self.has_grf_textures;
        let text_color = text_color(grf);

        draw_titlebar(ui, win.x, win.y, win_w, title_h, grf);
        let title = match self.shop.mode {
            _ if barter => "Items you want to exchange",
            Some(NpcShopMode::Buy) => "Buying Items",
            Some(NpcShopMode::Sell) => "Selling Items",
            None => "",
        };
        ui.text(win.x + (17.0), win.y + title_h - (3.0), title, text_color);

        let container_y = win.y + title_h;
        let container_h = win_h - title_h - footer_h;
        draw_container(ui, win.x, container_y, win_w, container_h, grf);

        let list_y = container_y + pad_y;
        let icon_size = ICON_SIZE;
        let name_x = win.x + pad_left + (ICON_OFFSET_X) + icon_size + (4.0);
        let basket_count = self.shop.basket.len();
        let visible = layout.output_rows;
        let has_scrollbar = basket_count > visible;
        let row_content_w =
            win_w - pad_left - pad_right - if has_scrollbar { scrollbar_w } else { 0.0 };

        let max_scroll = basket_count.saturating_sub(visible);
        let mut double_clicked_row = None;

        let icon_x = win.x + pad_left + ICON_OFFSET_X;
        for i in 0..visible {
            let ry = list_y + i as f32 * row_h;
            let ci = self.output_scroll_offset + i;
            let Some(basket_item) = self.shop.basket.get(ci) else {
                if grf && barter {
                    draw_empty_barter_entry(ui, win.x, ry);
                } else if grf {
                    draw_slot(ui, icon_x, ry + ICON_OFFSET_Y);
                }
                continue;
            };
            let row_rect = Rect::new(win.x + pad_left, ry, row_content_w, row_h);
            let widget_id = WidgetId(BASKET_BASE_ID + i as u32);
            let response = ui.interact(widget_id, row_rect);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            let picked = self.focus == Focus::Basket && ui.ctx.pad_labels && ci == self.basket_pick;
            if picked && !barter {
                let (v, idx) =
                    draw::quad_vertices(row_rect.x, row_rect.y, row_rect.w, row_rect.h, PICK_TINT);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: idx.into(),
                    texture: TextureRef::White,
                });
            }

            if barter {
                let name = self.item_display_name(basket_item.source_index, ctx);
                let entry = BarterEntry {
                    x: win.x,
                    y: ry,
                    w: row_content_w + pad_left,
                    index: basket_item.source_index,
                    under_item: Some(i64::from(basket_item.quantity)),
                    times: u32::try_from(basket_item.quantity).unwrap_or(0),
                    cost_slots: BARTER_BASKET_COSTS,
                    selected: picked,
                };
                draw_barter_entry(ui, ctx.data, &self.shop, &entry, &name, grf, text_color);
            } else {
                if grf {
                    draw_slot(ui, icon_x, ry + ICON_OFFSET_Y);
                }
                if let Some(icon_path) = self.shop.item_icon_path(basket_item.source_index) {
                    let identified = self.shop.item_is_identified(basket_item.source_index);
                    draw_item_icon(ui, icon_path, icon_x, ry + ICON_OFFSET_Y, identified);
                }

                if response.hovered() {
                    let (v, idx) = draw::quad_vertices(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        [0.88, 0.20, 0.20, 0.15],
                    );
                    ui.draw_calls.push(DrawCall {
                        vertices: v.into(),
                        indices: idx.into(),
                        texture: TextureRef::White,
                    });
                }

                let text_y = ry + row_h - (8.0);

                let qty_str = basket_item.quantity.to_string();
                let qty_w = ui.atlas.measure_text(&qty_str);
                let qty_x = win.x + pad_left + (ICON_OFFSET_X) + icon_size - qty_w;
                ui.text(qty_x, ry + icon_size, &qty_str, text_color);

                let name = self.item_display_name(basket_item.source_index, ctx);
                ui.text(name_x, text_y, &name, text_color);

                let price = self.shop.item_price(basket_item.source_index);
                let subtotal = price as i64 * basket_item.quantity as i64;
                let price_str = format_zeny(subtotal as i32);
                let z_x = win.x + win_w
                    - pad_right
                    - if has_scrollbar { scrollbar_w } else { 0.0 }
                    - (10.0);
                let price_w = ui.atlas.measure_text(&price_str);
                let price_x = z_x - (2.0) - price_w;
                ui.text(price_x, text_y, &price_str, text_color);
                ui.text(z_x, text_y, "Z", text_color);
            }

            if response.right_clicked()
                && let Some(item) = self.shop.item_at(basket_item.source_index)
            {
                events.push(GameEvent::ShowItemInfoDirect {
                    item: Box::new(item.clone()),
                });
            }

            if response.clicked() {
                let drag_icon = self.shop.item_icon_path(basket_item.source_index);
                ui.drag_source(OUTPUT_WIN_ID, ci, drag_icon, (icon_size, icon_size));
            }
            if response.double_clicked() {
                double_clicked_row = Some(ci);
            }
        }

        if let Some(ci) = double_clicked_row {
            self.drop_on_input(ci, ctx);
        }

        if has_scrollbar {
            let sb_x = win.x + win_w - scrollbar_w - (1.0);
            let content_rect = Rect::new(win.x, container_y, win_w, container_h);
            self.output_scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: OUT_SCROLL_UP_ID,
                    down: OUT_SCROLL_DOWN_ID,
                    thumb: OUT_SCROLL_THUMB_ID,
                },
                self.output_scroll_offset,
                visible,
                max_scroll,
                content_rect,
                sb_x,
                container_y,
                container_h,
            );
        }

        let footer_y = win.y + win_h - footer_h;
        draw_footer(ui, win.x, footer_y, win_w, footer_h, grf);

        // a barter's footer has only its buttons
        if !barter {
            let total = self.shop.basket_total();
            let total_label = format!("Total : {} Zeny", format_thousands(total));
            ui.text(
                win.x + (10.0),
                footer_y + footer_h - (10.0),
                &total_label,
                text_color,
            );
        }

        let btn_y = footer_y + (4.0);
        let cancel_x = win.x + win_w - (15.0) - btn_w;
        let action_x = cancel_x - (5.0) - btn_w;

        let (action_tex, action_label) = match self.shop.mode {
            Some(NpcShopMode::Sell) => (&SELL_BTN, "Sell"),
            _ => (&BUY_BTN, "Buy"),
        };
        let action_rect = Rect::new(action_x, btn_y, btn_w, btn_h);
        let cancel_rect = Rect::new(cancel_x, btn_y, btn_w, btn_h);
        let action_btn = ui.button(BUY_SELL_BTN_ID, action_rect, action_tex, action_label);
        let cancel_btn = ui.button(CANCEL_BTN_ID, cancel_rect, &CANCEL_BTN_TEX, "Cancel");
        if ui.ctx.pad_labels
            && let Focus::Buttons { cancel } = self.focus
        {
            crate::helper::focus_ring(ui, if cancel { cancel_rect } else { action_rect });
        }

        if action_btn.clicked() {
            self.confirm(ctx, events);
        }

        if cancel_btn.clicked() {
            events.push(GameEvent::RequestNpcShopClose);
        }

        win
    }

    /// The list's lines: what is for sale, or what can be sold
    fn list_indices(&self) -> Vec<usize> {
        match self.shop.mode {
            Some(NpcShopMode::Sell) => self.shop.visible_sell_indices(),
            _ => (0..self.shop.item_count()).collect(),
        }
    }

    /// The keys, a controller's D-pad and buttons. Up/Down walk the list or the basket, Left/Right go between
    /// them, Down off the basket's end (or Right from the list with nothing in it) reaches the footer's buttons;
    /// Enter (A) moves the picked line across (asking the amount as a drag does) or presses the button. A
    /// controller's Start (Space while one is in use, so a keyboard's stray Space buys nothing) buys or sells
    /// from anywhere
    fn keys(&mut self, ui: &UiFrame, ctx: &BuildCtx, events: &mut Vec<GameEvent>) {
        let c = &ui.ctx;
        // d41: a controller's LT / RT page up / down the list or the basket
        let page = isize::from(c.pad_labels && c.pressed_codes.contains(&KeyCode::PageDown))
            - isize::from(c.pad_labels && c.pressed_codes.contains(&KeyCode::PageUp));
        let step = isize::from(c.key_down) - isize::from(c.key_up) + page * self.page_rows.max(1) as isize;
        let basket_len = self.shop.basket.len();
        // a line taken out since: the pick stays on the basket's last
        self.basket_pick = self.basket_pick.min(basket_len.saturating_sub(1));
        if self.focus == Focus::Basket && basket_len == 0 {
            self.focus = Focus::List;
        }
        let layout = self.layout();
        // d57a: a pick whose line left the list since the last frame (an amount popup's OK staged it whole): the
        // list's walk below already moves the pick on, so remember it for the details
        let left = {
            let lines = self.list_indices();
            self.shop.selected_index.filter(|i| !lines.contains(i))
        };
        match self.focus {
            Focus::List if c.key_right => {
                self.focus = if basket_len > 0 {
                    Focus::Basket
                } else {
                    Focus::Buttons { cancel: false }
                };
            }
            Focus::List => {
                let lines = self.list_indices();
                let at = self
                    .shop
                    .selected_index
                    .and_then(|index| lines.iter().position(|&l| l == index))
                    // d41: the picked line left the list (staged whole): the line now in its place, the last at the end
                    .or_else(|| {
                        (self.shop.selected_index.is_some() && !lines.is_empty())
                            .then(|| self.list_at.min(lines.len() - 1))
                    });
                // the first key on a list nothing is picked in picks its first line
                let at = match at {
                    Some(at) => at
                        .saturating_add_signed(step)
                        .min(lines.len().saturating_sub(1)),
                    None if !lines.is_empty() && (step != 0 || c.key_enter) => 0,
                    None => usize::MAX,
                };
                if let Some(&index) = lines.get(at) {
                    self.shop.selected_index = Some(index);
                    self.list_at = at;
                    // mf: only when a key moved the pick. Every frame (d41-d57e) it pulled the list back to the
                    // picked line the frame after a scroll arrow or the wheel moved it: a playtester's "tapping the up and
                    // down arrows in sell items doesn't do anything, it just snaps it right to the top"
                    if step != 0 || c.key_enter {
                        keep_in_view(&mut self.scroll_offset, at, layout.input_rows);
                    }
                    if c.key_enter {
                        self.drop_on_output(index, ctx);
                    }
                }
            }
            Focus::Basket if c.key_left => self.focus = Focus::List,
            Focus::Basket if c.key_down && self.basket_pick + 1 >= basket_len => {
                self.focus = Focus::Buttons { cancel: false };
            }
            Focus::Basket => {
                self.basket_pick = self
                    .basket_pick
                    .saturating_add_signed(step)
                    .min(basket_len - 1);
                // mf: only when a key moved it (as the list's)
                if step != 0 || c.key_enter {
                    keep_in_view(
                        &mut self.output_scroll_offset,
                        self.basket_pick,
                        layout.output_rows,
                    );
                }
                if c.key_enter {
                    self.drop_on_input(self.basket_pick, ctx);
                }
            }
            Focus::Buttons { cancel } => {
                if c.key_left {
                    self.focus = if cancel {
                        Focus::Buttons { cancel: false }
                    } else {
                        Focus::List
                    };
                } else if c.key_right && !self.touch_layout() {
                    // sb: the touch sheet has no Cancel (its ✕, B); the desktop windows keep kRO's
                    self.focus = Focus::Buttons { cancel: true };
                } else if c.key_up {
                    self.focus = if basket_len > 0 {
                        Focus::Basket
                    } else {
                        Focus::List
                    };
                } else if c.key_enter && cancel {
                    events.push(GameEvent::RequestNpcShopClose);
                } else if c.key_enter {
                    self.confirm(ctx, events);
                }
            }
        }
        // pS: the details pane follows the keys: the list's pick, or the basket line they are on
        if c.key_up || c.key_down || c.key_left || c.key_right || c.key_enter || page != 0 {
            match self.focus {
                Focus::List if self.shop.selected_index.is_some() => {
                    self.detail = self.shop.selected_index;
                    self.detail_basket = None;
                }
                Focus::Basket => {
                    if let Some(line) = self.shop.basket.get(self.basket_pick) {
                        self.detail = Some(line.source_index);
                        self.detail_basket = Some(self.basket_pick);
                    }
                }
                _ => {}
            }
        }
        // d57a: the picked line left the list (staged whole): the pick and the details move on to the line now in
        // its place (the next one, the last at the end) without waiting for the next key
        let lines = self.list_indices();
        if let Some(gone) = self.shop.selected_index.filter(|i| !lines.contains(i)) {
            let at = lines.iter().position(|&l| l > gone).unwrap_or(lines.len().saturating_sub(1));
            let next = lines.get(at).copied();
            if self.detail == Some(gone) || self.detail.is_none() {
                self.detail = next;
            }
            self.shop.selected_index = next;
            if next.is_some() {
                self.list_at = at;
                keep_in_view(&mut self.scroll_offset, at, layout.input_rows);
            }
        }
        if let Some(gone) = left
            && self.detail == Some(gone)
        {
            self.detail = self.shop.selected_index;
        }
        // d57a: on the basket, a line taken out whole (an amount popup's OK, a frame later): the details move to the
        // basket line now under the pick, not left on the item that went back
        if c.pad_labels
            && self.focus == Focus::Basket
            && let Some(shown) = self.detail
            && !self.shop.basket.iter().any(|line| line.source_index == shown)
            && let Some(line) = self.shop.basket.get(self.basket_pick)
        {
            self.detail = Some(line.source_index);
            self.detail_basket = Some(self.basket_pick);
        }
        if c.pad_labels && c.pressed_codes.contains(&KeyCode::Space) {
            self.confirm(ctx, events);
        }
        // d28: a controller's Y while selling: Sell junk
        if c.pad_labels && c.pressed_codes.contains(&KeyCode::KeyJ) && self.shop.mode == Some(NpcShopMode::Sell) && self.junk_left(ctx) > 0 {
            events.push(GameEvent::SellJunk);
        }
        // d26: a controller's R3: the picked line's information, which compares equipment with what is worn
        // sb: on the basket, its picked line's
        let info_line = match self.focus {
            Focus::List => self.shop.selected_index,
            Focus::Basket => self.shop.basket.get(self.basket_pick).map(|l| l.source_index),
            Focus::Buttons { .. } => None,
        };
        if c.pad_labels
            && c.pressed_codes.contains(&KeyCode::KeyC)
            && let Some(item) = info_line.and_then(|i| self.shop.item_at(i))
        {
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
        }
    }

    /// Buys or sells what is in the basket: the footer's button, or Space (a controller's Start)
    fn confirm(&mut self, ctx: &BuildCtx, events: &mut Vec<GameEvent>) {
        self.confirm_as(ctx, events, false);
    }

    /// sg: `guard_ok`: the sell guard's question was answered yes (else a sale with guarded pieces asks first)
    fn confirm_as(&mut self, ctx: &BuildCtx, events: &mut Vec<GameEvent>, guard_ok: bool) {
        if self.shop.basket.is_empty() {
            return;
        }
        match self.shop.mode {
            Some(NpcShopMode::Buy) => {
                let items: Vec<(i16, u32)> = self
                    .shop
                    .basket
                    .iter()
                    .map(|c| {
                        let item_id = self.shop.buy_items[c.source_index].item.item_id;
                        (c.quantity, item_id)
                    })
                    .collect();
                // a market or a barter stays open: the basket empties now, so a second click buys nothing
                // twice, and the answer takes what was bought off the stock
                match self.shop.kind {
                    ShopKind::Market => {
                        events.push(GameEvent::RequestNpcMarketBuy { items });
                        self.shop.basket.clear();
                    }
                    ShopKind::Barter { extended } => {
                        let items = self.shop.take_barter_purchase(&ctx.character.inventory);
                        events.push(GameEvent::RequestNpcBarterBuy { extended, items });
                    }
                    ShopKind::Plain if self.touch_layout() => {
                        // fx2 (rv2 F34): the glass sheet stays open: the basket empties, the answer refreshes
                        self.pending_deal = Some(PendingDeal {
                            npc_id: self.shop.npc_id,
                            mode: NpcShopMode::Buy,
                            pieces: self.shop.basket.iter().map(|b| i64::from(b.quantity)).sum(),
                            zeny: self.shop.basket_total(),
                        });
                        events.push(GameEvent::RequestNpcShopBuy { items });
                        self.shop.basket.clear();
                    }
                    ShopKind::Plain => {
                        events.push(GameEvent::RequestNpcShopBuy { items });
                        self.close();
                    }
                }
            }
            Some(NpcShopMode::Sell) => {
                // sg: worn, favourite, hotbar, gear-set, +5 or more and carded pieces: one question naming them
                if !guard_ok {
                    let names = self.guarded_basket(ctx);
                    if !names.is_empty() {
                        events.push(GameEvent::SellGuarded { names });
                        return;
                    }
                }
                let items: Vec<(i16, i16)> = self
                    .shop
                    .basket
                    .iter()
                    .map(|c| {
                        let index = self.shop.sell_items[c.source_index].item.index as i16;
                        (index, c.quantity)
                    })
                    .collect();
                events.push(GameEvent::RequestNpcShopSell { items });
                if self.touch_layout() && self.shop.kind == ShopKind::Plain {
                    // fx2 (rv2 F34): the glass sheet stays open: the basket empties, the answer refreshes the list
                    self.pending_deal = Some(PendingDeal {
                        npc_id: self.shop.npc_id,
                        mode: NpcShopMode::Sell,
                        pieces: self.shop.basket.iter().map(|b| i64::from(b.quantity)).sum(),
                        zeny: self.shop.basket_total(),
                    });
                    self.shop.basket.clear();
                } else {
                    self.close();
                }
            }
            None => {}
        }
    }

    fn item_display_name(&self, index: usize, ctx: &BuildCtx) -> String {
        self.shop
            .item_display_name(index, ctx.data, &ctx.character.char_names)
    }

    fn open_qty_popup(&mut self, target: QtyTarget, name: &str) {
        let available = match target {
            QtyTarget::AddToBasket { item_index } => match self.shop.mode {
                Some(NpcShopMode::Sell) => {
                    Some(self.shop.sell_item_remaining(item_index)).filter(|left| *left > 0)
                }
                _ => self
                    .shop
                    .stock_left(item_index)
                    .map(|left| left.min(i16::MAX as u32) as i16),
            },
            QtyTarget::RemoveFromBasket { basket_index } => {
                Some(self.shop.basket_quantity(basket_index)).filter(|left| *left > 0)
            }
        };
        // buying starts empty, even with a market's stock as the limit
        let buying = matches!(target, QtyTarget::AddToBasket { .. })
            && self.shop.mode == Some(NpcShopMode::Buy);
        let default_qty = available
            .filter(|_| !buying)
            .map(|remaining| remaining.to_string())
            .unwrap_or_default();
        let mut dialog = InputDialog::new(
            InputDialogConfig {
                layout: InputDialogLayout::ItemCount {
                    item_name: name.to_string(),
                },
                escape_cancels: false,
                default_value: default_qty,
                max_len: 6,
                numeric_only: true,
                max_value: available.map(|remaining| remaining as i32),
            },
            WidgetId(QTY_INPUT_ID.0),
        );
        dialog.init_container(&self.container);
        self.qty_popup = Some((target, dialog));
    }

    /// An item-list row dropped on the basket. The drag-all box only short-circuits
    /// the prompt while selling; buying always asks for a stackable.
    /// d28: the sell list's lines whose item is marked junk and not all in the basket yet
    /// sg: junk marked or by the rules, none the sell guard keeps
    fn junk_left(&self, ctx: &BuildCtx) -> usize {
        let c = &*ctx.character;
        if c.bag.junk.is_empty() && c.bag.auto_junk.is_empty() {
            return 0;
        }
        let keep = nostalre_game::stash::Keep::of(c);
        self.shop
            .visible_sell_indices()
            .into_iter()
            .filter(|&i| self.sells_as_junk(i, c, &keep) && self.shop.sell_item_remaining(i) > 0)
            .count()
    }

    /// d28: Sell junk: every line marked junk into the basket, all of it; sg: and the rules' junk, never what the
    /// sell guard keeps
    fn sell_junk(&mut self, ctx: &BuildCtx) {
        let c = &*ctx.character;
        let keep = nostalre_game::stash::Keep::of(c);
        for i in self.shop.visible_sell_indices() {
            if self.sells_as_junk(i, c, &keep) {
                let left = self.shop.sell_item_remaining(i);
                if left > 0 {
                    self.shop.add_to_basket(i, left);
                }
            }
        }
    }

    fn drop_on_output(&mut self, item_index: usize, ctx: &BuildCtx) {
        if !self.shop.needs_quantity_prompt(item_index) {
            self.shop.add_to_basket(item_index, 1);
            return;
        }
        if self.whole_stacks() && self.shop.mode == Some(NpcShopMode::Sell) {
            let remaining = self.shop.sell_item_remaining(item_index);
            if remaining > 0 {
                self.shop.add_to_basket(item_index, remaining);
            }
            return;
        }
        let name = self.item_display_name(item_index, ctx);
        self.open_qty_popup(QtyTarget::AddToBasket { item_index }, &name);
    }

    /// A basket row dropped back on the item list: the original removes the whole
    /// line when the drag-all box is ticked or only one is staged, and otherwise
    /// asks how many to take out.
    fn drop_on_input(&mut self, basket_index: usize, ctx: &BuildCtx) {
        let staged = self.shop.basket_quantity(basket_index);
        if staged <= 0 {
            return;
        }
        // fx2 (rv2 F33): in the glass sheet Take out asks how many (the basket line's stepper)
        if (self.drag_all && !self.touch_layout()) || staged == 1 {
            self.shop.remove_from_basket(basket_index, staged);
            return;
        }
        let Some(line) = self.shop.basket.get(basket_index) else {
            return;
        };
        let name = self.item_display_name(line.source_index, ctx);
        self.open_qty_popup(QtyTarget::RemoveFromBasket { basket_index }, &name);
    }

    fn build_quantity_popup(&mut self, ui: &mut UiFrame) {
        let (target, dialog) = self.qty_popup.as_mut().unwrap();
        let target = *target;
        dialog.init_container(&self.container);

        match dialog.build(ui) {
            InputDialogResult::Submitted => {
                let qty: i16 = dialog.value_i16().unwrap_or(0);
                if qty > 0 {
                    match target {
                        QtyTarget::AddToBasket { item_index } => {
                            self.shop.add_to_basket(item_index, qty)
                        }
                        QtyTarget::RemoveFromBasket { basket_index } => {
                            self.shop.remove_from_basket(basket_index, qty)
                        }
                    }
                }
                self.qty_popup = None;
            }
            InputDialogResult::Cancel => {
                self.qty_popup = None;
            }
            InputDialogResult::None => {}
        }
    }

    pub fn close(&mut self) {
        self.shop.close();
        self.qty_popup = None;
        self.scroll_offset = 0;
        self.output_scroll_offset = 0;
        self.input_visible_rows = INPUT_DEFAULT_ROWS;
        self.resize_start_rows = None;
        self.focus = Focus::List;
        self.basket_pick = 0;
        self.list_at = 0;
        self.detail = None;
        self.detail_basket = None;
        self.detail_key = None;
        self.detail_lines.clear();
        self.detail_offset = 0;
        self.pending_deal = None;
        self.awaiting_list = None;
        self.deal_note = None;
    }
}

/// iOS: one line of a shop's list or basket in the glass look: the item's icon on a tile (a count on it), its
/// name, and `right` (a price) at the line's end
struct TouchLine<'a> {
    icon: Option<String>,
    identified: bool,
    count: Option<i64>,
    name: &'a str,
    right: String,
    picked: bool,
    /// nm: gear that beats what is worn (the buy list): a green arrow on the tile
    upgrade: bool,
    /// fy2 (rv4 S3): `right` is a price in zeny (never cut), not a barter's costs
    price: bool,
}

fn draw_touch_line(ui: &mut UiFrame, r: Rect, line: &TouchLine) {
    use crate::glass;
    glass::row(ui, r, line.picked);
    let tile = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
    glass::tile(ui, tile, false);
    if let Some(path) = &line.icon {
        // the game's 24-pixel icon, half as large again
        let size = (ICON_SIZE * 1.5).min(tile.w - 6.0).floor();
        let tint = if line.identified { [1.0; 4] } else { [0.67, 0.67, 0.67, 1.0] };
        glass::image(ui, glass::centred_in(tile, size, size), TextureRef::Named(path.clone().into()), tint);
    }
    if let Some(count) = line.count {
        let text = format_thousands(count);
        let scale = 0.85;
        let w = glass::measure_bold(ui, &text, scale);
        let baseline = (tile.y + tile.h - 4.0).floor();
        glass::text_bold(ui, (tile.x + tile.w - 4.0 - w).floor(), baseline, &text, glass::INK, scale);
    }
    if line.upgrade {
        crate::item_marks::draw_upgrade(ui, tile);
    }
    // pE: a barter's costs can run long: half the row at most, the name keeps the rest. pS: the name first (the
    // details pane spells the costs out whole), the costs at least two fifths of the text's room
    let name_x = tile.x + tile.w + 12.0;
    let room = r.x + r.w - 14.0 - 12.0 - name_x;
    let name_w = glass::measure(ui, line.name, glass::BODY);
    let right_max = (room - name_w).max(room * 0.4).min(r.w * 0.5).floor();
    let right = if line.price {
        // fy2 (rv4 S3): a price is never cut: whole while the name keeps a few letters, else only what it costs now
        // ("1,500 → 1,200 z" as "1,200 z"); the name is shortened first
        let keep = (room - 48.0).max(0.0);
        if glass::measure(ui, &line.right, glass::BODY) <= keep {
            line.right.clone()
        } else {
            line.right.rsplit("→ ").next().unwrap_or(&line.right).to_string()
        }
    } else {
        glass::fit(ui, &line.right, right_max, glass::BODY)
    };
    let right_w = glass::measure(ui, &right, glass::BODY);
    let right_x = r.x + r.w - 14.0 - right_w;
    let baseline = glass::baseline_in(ui, r, glass::BODY);
    glass::text(ui, right_x, baseline, &right, glass::INK, glass::BODY);
    let name = glass::fit(ui, line.name, right_x - 12.0 - name_x, glass::BODY);
    glass::text(ui, name_x, baseline, &name, glass::INK, glass::BODY);
}

/// A price as the glass shop writes it: "1,200 z", or "1,500 → 1,200 z" while a skill changes it
fn touch_price(base: i64, price: i64) -> String {
    if base != price {
        format!("{} → {} z", format_thousands(base), format_thousands(price))
    } else {
        format!("{} z", format_thousands(price))
    }
}

fn touch_scroll(
    ui: &mut UiFrame,
    ids: (WidgetId, WidgetId),
    area: Rect,
    gutter: f32,
    (offset, rows, total): (usize, usize, usize),
) -> usize {
    // fy2 (rv4 S3): on a handheld no ▲▼ column by controller either (the D-pad and the triggers walk the list, the
    // pick stays in view): the name and the price get the width; the Steam Deck's only view
    if crate::glass_sheet::glass_look() {
        return crate::glass::scroll_bar_only(ui, area, (offset, rows, total));
    }
    // mf: a tap moves one row, as the wheel; fx2 (rv2 F12): by touch no arrows, the finger drags the list
    crate::glass::scroll_by(ui, ids, area, gutter, (offset, rows, total), 1)
}

/// fy2 (rv4 S3): the room the shop's lists leave on their right for the scroll: the thin bar's on a handheld
fn shop_gutter(ui: &UiFrame) -> f32 {
    if crate::glass_sheet::glass_look() { crate::glass::PANE_BAR } else { crate::glass::list_gutter(ui) }
}

/// pS: how the glass shop's parts sit on its sheet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopArrangement {
    /// The list, the details and the basket side by side (a phone on its side)
    Columns,
    /// The list, the details under it, the basket under them (upright: the shop takes the whole screen)
    Stacked,
    /// No room for the details: the list and the basket (a long press or R3 shows an item's sheet)
    Pair,
}

/// pS: the sizes the parts are worked out from
pub struct ShopMetrics {
    pub row_h: f32,
    pub row_gap: f32,
    pub caption_h: f32,
    /// The basket's foot: the total, the zeny and weight, Cancel and Buy
    pub footer_h: f32,
    /// sp: the controller's hint bar along the sheet's foot (0 without a controller)
    pub hints_h: f32,
    /// sb: the basket's lines: upright, an empty basket is just its caption and foot, one line one row (two at
    /// most before it scrolls); the list gets the rest (ta's finding 23: the empty basket took a third of the sheet)
    pub basket_lines: usize,
    /// fy2 (rv4 S4): upright, the details opened out (else a strip: the picture, the name and price, Add beside)
    pub detail_full: bool,
}

/// pS: where the glass shop's parts go: each from its caption's top to its bottom (the details pane has no caption:
/// beside the list it starts at the list's first row)
#[derive(Clone, Copy, Debug)]
pub struct ShopParts {
    pub list: Rect,
    pub detail: Option<Rect>,
    pub basket: Rect,
}

/// pS: the glass shop's sheet on a screen `sw` by `sh` (units), with room for a ✕ `x_size` over its corner, and
/// how its parts go: three columns where the sheet can be [`COLUMNS_MIN_W`] wide, else stacked where it can be
/// [`STACK_MIN_H`] tall, else the list and the basket only
pub fn touch_sheet_rect(sw: f32, sh: f32, x_size: f32) -> (Rect, ShopArrangement) {
    let overhang = (x_size * 0.25).ceil();
    let room_w = sw - 16.0 - 2.0 * overhang;
    let room_h = sh - 16.0 - 2.0 * overhang;
    let (arrangement, w, h) = if room_w >= COLUMNS_MIN_W {
        // fx2 (rv2 F8): side by side the shop is the menu's sheet (its rect and ✕), as every full sheet
        let menu_w = (sw - 2.0 * crate::menu::sheet_side(x_size, false)).min(crate::glass_sheet::FULL_SHEET.0);
        (ShopArrangement::Columns, menu_w.max(COLUMNS_MIN_W.min(room_w)), room_h.min(crate::glass_sheet::FULL_SHEET.1))
    } else if room_h >= STACK_MIN_H {
        (ShopArrangement::Stacked, room_w.min(STACK_MAX_W), room_h.min(STACK_MAX_H))
    } else {
        (ShopArrangement::Pair, room_w.min(TOUCH_MAX_W), room_h.min(TOUCH_MAX_H))
    };
    let (w, h) = (w.floor(), h.floor());
    (Rect::new(((sw - w) / 2.0).floor(), ((sh - h) / 2.0).floor(), w, h), arrangement)
}

/// fy2 (rv4 S4): the upright details strip's height (its picture and three short lines, or Add's row)
pub fn detail_strip_h(row_h: f32) -> f32 {
    (2.0 * 12.0 + 76.0f32.max(row_h)).ceil()
}

/// pS: the parts of the sheet `sheet`, its body (under the header) from `body_top`
pub fn touch_parts(sheet: Rect, body_top: f32, arrangement: ShopArrangement, m: &ShopMetrics) -> ShopParts {
    let (pad, gap) = (TOUCH_PAD, TOUCH_GAP);
    let top = body_top + 12.0;
    // sp: the hint bar under the parts
    let bottom = sheet.y + sheet.h - pad - if m.hints_h > 0.0 { m.hints_h + 12.0 } else { 0.0 };
    let x = sheet.x + pad;
    let tall = bottom - top;
    match arrangement {
        ShopArrangement::Columns => {
            let inner = sheet.w - 2.0 * pad - 2.0 * gap;
            let list_w = (inner * 0.38).floor();
            let detail_w = (inner * 0.30).floor();
            let basket_w = inner - list_w - detail_w;
            ShopParts {
                list: Rect::new(x, top, list_w, tall),
                detail: Some(Rect::new(x + list_w + gap, top + m.caption_h, detail_w, tall - m.caption_h)),
                basket: Rect::new(x + list_w + detail_w + 2.0 * gap, top, basket_w, tall),
            }
        }
        ShopArrangement::Stacked => {
            let full = sheet.w - 2.0 * pad;
            // the basket: its lines (two rows at most, none while empty) and its foot; the details about a third; the
            // list the rest
            let rows = m.basket_lines.min(2) as f32;
            let basket_h = m.caption_h + rows * m.row_h + (rows - 1.0).max(0.0) * m.row_gap + gap + m.footer_h;
            // a small phone: the list keeps three rows before the details take more
            let list_min = m.caption_h + 3.0 * (m.row_h + m.row_gap);
            let room = tall - basket_h - 2.0 * gap - list_min;
            let detail_h = if m.detail_full {
                (tall * 0.34).clamp(240.0, 400.0).min(room).floor()
            } else {
                // fy2 (rv4 S4): the strip: the 72-unit picture with the name, kind and price beside it, Add at the right
                detail_strip_h(m.row_h).min(room).floor()
            };
            let list_h = (tall - basket_h - detail_h - 2.0 * gap).floor();
            ShopParts {
                list: Rect::new(x, top, full, list_h),
                detail: Some(Rect::new(x, top + list_h + gap, full, detail_h)),
                basket: Rect::new(x, bottom - basket_h, full, basket_h),
            }
        }
        ShopArrangement::Pair => {
            let inner = sheet.w - 2.0 * pad - gap;
            let left_w = (inner * 0.56).floor();
            ShopParts {
                list: Rect::new(x, top, left_w, tall),
                detail: None,
                basket: Rect::new(x + left_w + gap, top, inner - left_w, tall),
            }
        }
    }
}

/// sp: what the controller's buttons do in the glass shop, for its hint bar (playtest, d57k: "no controller button
/// that allows me to scroll the description in the middle ... controller cues below that screen"): the amount's
/// keys while the amount is asked; else the D-pad's walk, Left / Right between the list and the basket, the right
/// stick the details (where there is a details pane), the triggers a page, A by where the pick is, Start the deal,
/// R3 the item's sheet (the list's line or the basket's), B out
fn pad_hints(focus: Focus, action: &'static str, details: bool, asking: bool, tabs: bool) -> Vec<(Vec<PadGlyph>, &'static str)> {
    use PadGlyph as G;
    if asking {
        // ux: the picker has its own (its buttons carry A, B and RT)
        return Vec::new();
    }
    // fx2 (rv2 F13): at most five, A named by what it does; LB / RB the window's top level (Buy | Sell)
    let a = match focus {
        Focus::List => "Add",
        Focus::Basket => "Take out",
        Focus::Buttons { cancel: true } => "Cancel",
        Focus::Buttons { cancel: false } => action,
    };
    let mut hints = vec![(vec![G::A], a), (vec![G::Menu], action), (vec![G::Left, G::Right], "List / Basket")];
    if tabs {
        hints.push((vec![G::LB, G::RB], "Buy / Sell"));
    } else if details {
        hints.push((vec![G::RStick], "Scroll details"));
    } else {
        hints.push((vec![G::LT, G::RT], "Page"));
    }
    hints.push((vec![G::B], "Close"));
    hints
}

/// pS: an item's kind as the details pane names it
fn detail_kind(t: nostalre_game::item::ItemType) -> &'static str {
    use nostalre_game::item::ItemType;
    match t {
        ItemType::Healing => "Healing",
        ItemType::Usable | ItemType::DelayConsume => "Usable",
        ItemType::Cash => "Cash item",
        ItemType::Armor => "Armour",
        ItemType::Weapon => "Weapon",
        ItemType::Card => "Card",
        ItemType::PetEgg => "Pet egg",
        ItemType::PetArmor => "Pet armour",
        ItemType::Ammo => "Ammunition",
        ItemType::ShadowGear => "Shadow gear",
        _ => "Etc",
    }
}

impl NpcShop {
    /// The shop is drawn in the glass look (iOS), at the HUD's scale: not magnified. pE: a barter (an exchange
    /// shop) too, each line's costs in words where the price stands
    pub fn touch_layout(&self) -> bool {
        nostalre_resources::platform::handheld()
    }

    /// fx2 (rv2 F31): the header's other tab: the server's deal type for this NPC again (0x00c5), whose list replaces
    /// this one (the basket with it)
    fn switch_side(&mut self, mode: NpcShopMode, events: &mut Vec<GameEvent>) {
        if self.shop.mode == Some(mode) || self.shop.npc_id == 0 {
            return;
        }
        events.push(GameEvent::RequestNpcDealType { npc_id: self.shop.npc_id, deal_type: u8::from(mode == NpcShopMode::Sell) });
        self.awaiting_list = Some((0, false));
        self.deal_note = None;
    }

    /// pE: what `quantity` of a barter's line `index` costs: "3 Jellopy + 2 Fluff + 1,000 z"
    fn barter_cost_text(&self, index: usize, quantity: i64, ctx: &BuildCtx) -> String {
        let Some(b) = self.shop.barter.get(index) else {
            return String::new();
        };
        let mut parts: Vec<String> = b
            .costs
            .iter()
            .map(|c| {
                let name = ctx.data.item_name_for(c.item_id, true);
                let name = if c.refine > 0 { format!("+{} {name}", c.refine) } else { name };
                format!("{} {name}", i64::from(c.amount) * quantity)
            })
            .collect();
        if b.zeny > 0 {
            parts.push(format!("{} z", format_thousands(i64::from(b.zeny) * quantity)));
        }
        parts.join(" + ")
    }

    /// iOS: the shop in the glass look: one sheet over the screen's middle (it is modal; the HUD under it waits):
    /// the list, pS: the picked item's details (its picture, name and slots, the description the item sheet shows,
    /// Add), and the basket with its total, the zeny and weight, Cancel and Buy (or Sell); the round ✕ as Cancel.
    /// Side by side on a wide screen; upright the three under one another; on a screen too small for the details,
    /// the list and the basket only (a long press or R3 shows the item's sheet). Rows are large, with the game's
    /// icons on tiles; a tap picks a line and shows it in the details, a double tap (or the pane's Add) moves it
    /// across (asking how many as kRO does), a long press shows its item info. The windows keep their ids (701 the
    /// list and the details, 702 the basket) and the controls theirs.
    fn build_touch(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, events: &mut Vec<GameEvent>) {
        use crate::glass;
        let now = ui.ctx.now_ms;
        // fx2 (rv2 F34): the clocks start when first drawn; a list that never comes (a shop the server will not
        // reopen from here) closes the sheet as before
        if let Some((at, close)) = &mut self.awaiting_list {
            if *at == 0 {
                *at = now.max(1);
            } else if now.saturating_sub(*at) > REFRESH_WAIT_MS {
                if *close {
                    events.push(GameEvent::RequestNpcShopClose);
                }
                self.awaiting_list = None;
            }
        }
        if let Some((_, at)) = &mut self.deal_note {
            if *at == 0 {
                *at = now.max(1);
            }
            if now.saturating_sub(*at) > DEAL_NOTE_MS || !self.shop.basket.is_empty() {
                self.deal_note = None;
            }
        }
        // fx2 (rv2 F31): a plain shop's Buy | Sell tabs in the header (LB / RB): the other side's list is asked for
        let tabs = self.shop.kind == ShopKind::Plain && self.shop.npc_id != 0;
        if tabs {
            crate::glass_sheet::offer_shoulder_tabs(ui, INPUT_WIN_ID);
            let step = crate::glass_sheet::shoulder_step(ui, INPUT_WIN_ID);
            let want = match (self.shop.mode, step) {
                (Some(NpcShopMode::Sell), -1) => Some(NpcShopMode::Buy),
                (Some(NpcShopMode::Buy), 1) => Some(NpcShopMode::Sell),
                _ => None,
            };
            if let Some(mode) = want {
                self.switch_side(mode, events);
            }
        }
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        // room on the screen for the ✕ over the sheet's corner
        let x_size = ui.touch_min().max(44.0);
        let (rect, arrangement) = touch_sheet_rect(sw, sh, x_size);
        let x_rect = glass::close_rect(rect, x_size);
        let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
        let gap = TOUCH_GAP;
        let row_h = ui.touch_min().max(52.0).ceil();
        let row_gap = 6.0;
        let caption_h = (glass::line(ui, 1.0) + 8.0).floor();
        let footer_h = glass::line(ui, glass::BODY) + 6.0 + glass::line(ui, 1.0) + gap + row_h;
        // sp: a controller's hint bar along the sheet's foot (what each button does here)
        let action_label = match self.shop.mode {
            Some(NpcShopMode::Sell) => "Sell",
            _ if self.shop.is_barter() => "Trade",
            _ => "Buy",
        };
        let hints = if ui.ctx.pad_labels {
            pad_hints(self.focus, action_label, arrangement != ShopArrangement::Pair && !tabs, self.qty_popup.is_some(), tabs)
        } else {
            Vec::new()
        };
        let hints: Vec<(&[PadGlyph], &str)> = hints.iter().map(|(g, t)| (g.as_slice(), *t)).collect();
        let hints_area_w = w - 2.0 * TOUCH_PAD;
        let hints_h = if hints.is_empty() { 0.0 } else { crate::glass_sheet::hint_bar_h(ui, hints_area_w, &hints, HINT_ROWS) };
        let metrics = ShopMetrics { row_h, row_gap, caption_h, footer_h, hints_h, basket_lines: self.shop.basket.len(), detail_full: self.detail_full };
        let parts = touch_parts(rect, y + glass::header_height(ui) + 1.5, arrangement, &metrics);
        let (input_rect, output_rect) = match arrangement {
            // the list and the details over the basket; the ✕ on the top part
            ShopArrangement::Stacked => {
                let split = (parts.basket.y - gap / 2.0).floor();
                (
                    Rect::new(x, x_rect.y, x_rect.x + x_rect.w - x, split - x_rect.y),
                    Rect::new(x, split, w, y + h - split),
                )
            }
            // the basket's window takes the ✕ too, where it reaches past the sheet (over the map)
            _ => {
                let split = (parts.basket.x - gap / 2.0).floor();
                (
                    Rect::new(x, y, split - x, h),
                    Rect::new(split, x_rect.y, x_rect.x + x_rect.w - split, y + h - x_rect.y),
                )
            }
        };
        // each window entered before what is drawn in it: its widgets are the window's (occlusion goes by it)
        let enter = |ui: &mut UiFrame, id: WidgetId, r: Rect| {
            ui.ensure_in_z_order_with(id, WindowOrder::Foreground);
            ui.window_fixed(id, r.w, r.h, r.x, r.y);
            ui.interact(id, r);
        };
        enter(ui, INPUT_WIN_ID, input_rect);

        let barter = self.shop.is_barter();
        // F45: sentence case; fx2 (rv2 F31): a plain shop's header holds its Buy | Sell tabs instead of a title
        let title = match self.shop.mode {
            _ if tabs => "",
            Some(NpcShopMode::Sell) => "Sell items",
            _ if barter => "Exchange",
            _ => "Buy items",
        };
        glass::sheet(ui, rect, title);
        // fy2 (rv4 S1): the shop covers the screen: no HUD peeking around it
        crate::glass_sheet::cover_screen();
        let selling = self.shop.mode == Some(NpcShopMode::Sell);
        if tabs {
            let hh = glass::header_height(ui);
            let th = (hh - 10.0).floor();
            let tw = (["Buy", "Sell"].iter().map(|l| glass::measure_bold(ui, l, 1.0)).fold(0.0, f32::max) + 64.0).ceil();
            let tx = (x + w / 2.0 - tw - 4.0).floor();
            let ty = (y + 1.5 + (hh - th) / 2.0).floor();
            for (k, (id, label, mode)) in [(TAB_BUY_ID, "Buy", NpcShopMode::Buy), (TAB_SELL_ID, "Sell", NpcShopMode::Sell)].into_iter().enumerate() {
                let on = self.shop.mode == Some(mode);
                let r = Rect::new(tx + k as f32 * (tw + 8.0), ty, tw, th);
                if glass::tab(ui, id, r, label, on) && !on && self.qty_popup.is_none() {
                    self.switch_side(mode, events);
                }
            }
            if ui.ctx.pad_labels {
                use crate::pad_glyph::{hint, PadGlyph, PadStyle};
                let cy = ty + th / 2.0;
                hint(ui, PadStyle::Xbox, &[PadGlyph::LB], tx - 30.0, cy, 20.0, "", glass::INK_SOFT, 0.8, 1.0);
                hint(ui, PadStyle::Xbox, &[PadGlyph::RB], tx + 2.0 * tw + 8.0 + 8.0, cy, 20.0, "", glass::INK_SOFT, 0.8, 1.0);
            }
        }

        // the list
        let lx = parts.list.x;
        let left_w = parts.list.w;
        let col_top = parts.list.y;
        let list_bottom = parts.list.y + parts.list.h;
        let caption = if selling { "Your items" } else { "For sale" };
        glass::text_bold(ui, lx + 6.0, glass::baseline(ui, col_top, 1.0), caption, glass::INK_SOFT, 1.0);
        let toggle_h = if selling { row_h + gap } else { 0.0 };
        let list_area = Rect::new(lx, col_top + caption_h, left_w, list_bottom - toggle_h - col_top - caption_h);
        let lines = self.list_indices();
        let rows = (((list_area.h + row_gap) / (row_h + row_gap)).floor() as usize).clamp(1, TOUCH_MAX_ROWS);
        self.page_rows = rows;
        if let Some(at) = self.shop.selected_index.and_then(|i| lines.iter().position(|&l| l == i))
            && (ui.ctx.key_up || ui.ctx.key_down || ui.ctx.key_enter || !ui.ctx.pressed_codes.is_empty())
        {
            keep_in_view(&mut self.scroll_offset, at, rows);
        }
        let scrolls = lines.len() > rows;
        let gutter = shop_gutter(ui);
        self.scroll_offset = touch_scroll(
            ui,
            (SCROLL_UP_ID, SCROLL_DOWN_ID),
            list_area,
            gutter,
            (self.scroll_offset, rows, lines.len()),
        );
        let row_w = if scrolls { left_w - gutter - gap } else { left_w };
        for i in 0..rows {
            let Some(&index) = lines.get(self.scroll_offset + i) else {
                break;
            };
            let full = Rect::new(lx, list_area.y + i as f32 * (row_h + row_gap), row_w, row_h);
            // fx2 (rv2 F33): the row's "+" at its right end: a sale's whole stack while "Whole stack" is on, else it asks (d60c); fy2 (rv4 S3):
            // not with a controller (A adds): the row keeps its width for the name and the price
            let quick = !ui.ctx.pad_labels;
            let plus_w = if quick { row_h } else { 0.0 };
            let r = Rect::new(full.x, full.y, full.w - if quick { plus_w + 6.0 } else { 0.0 }, full.h);
            let plus = Rect::new(full.x + full.w - plus_w, full.y, plus_w, full.h);
            let response = ui.interact(WidgetId(ITEM_BASE_ID + i as u32), r);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            let count = match self.shop.mode {
                Some(NpcShopMode::Sell) => Some(i64::from(self.shop.sell_item_remaining(index))),
                _ => self.shop.stock_left(index).map(i64::from),
            };
            let name = self.item_display_name(index, ctx);
            let line = TouchLine {
                icon: self.shop.item_icon_path(index),
                identified: self.shop.item_is_identified(index),
                count,
                name: &name,
                right: if barter {
                    self.barter_cost_text(index, 1, ctx)
                } else {
                    touch_price(i64::from(self.shop.item_base_price(index)), i64::from(self.shop.item_price(index)))
                },
                picked: self.shop.selected_index == Some(index),
                price: !barter,
                upgrade: !selling && self.shop.item_at(index).is_some_and(|i| crate::item_marks::upgrade(ctx.character, ctx.job_class, i)),
            };
            draw_touch_line(ui, r, &line);
            let can_add = match self.shop.mode {
                Some(NpcShopMode::Sell) => self.shop.sell_item_remaining(index) > 0,
                _ => self.shop.stock_left(index) != Some(0),
            };
            if quick && glass::button_enabled(ui, WidgetId(QUICK_ADD_BASE + i as u32), plus, "+", glass::Kind::Secondary, can_add && self.awaiting_list.is_none()) {
                self.shop.selected_index = Some(index);
                self.detail = Some(index);
                self.detail_basket = None;
                self.drop_on_output(index, ctx);
            }
            if response.clicked() {
                self.shop.selected_index = Some(index);
                // pS: a tap shows the line in the details
                self.detail = Some(index);
                self.detail_basket = None;
                let drag_icon = self.shop.item_icon_path(index);
                ui.drag_source(INPUT_WIN_ID, index, drag_icon, (ICON_SIZE, ICON_SIZE));
            }
            if response.double_clicked() {
                self.drop_on_output(index, ctx);
            }
            if response.right_clicked()
                && let Some(item) = self.shop.item_at(index)
            {
                events.push(GameEvent::ShowItemInfoDirect {
                    item: Box::new(item.clone()),
                });
            }
        }
        if lines.is_empty() {
            let empty = if selling { "Nothing to sell" } else { "Nothing for sale" };
            glass::text(ui, lx + 12.0, glass::baseline(ui, list_area.y + 12.0, glass::BODY), empty, glass::INK_FAINT, glass::BODY);
        }
        let pad = ui.ctx.pad_labels;
        if selling {
            // fx2 (rv2 F33), d60c: the "Whole stack" switch at the row's right end. F35: Sell junk always
            // at the list's foot; greyed with how to mark junk while nothing is marked
            let junk = self.junk_left(ctx);
            let label = if junk > 0 { format!("Sell junk ({junk})") } else { "Sell junk".to_string() };
            let pw = (glass::measure_bold(ui, &label, 1.0) + if pad { 64.0 } else { 36.0 }).ceil().min(left_w);
            let jr = Rect::new(lx, list_bottom - row_h, pw, row_h);
            // d60c (playtest: "a toggle next to Sell junk ... how we had that before felt pretty good"): "Whole stack"
            // and a switch at the row's right end: on, a row's "+" stages the whole stack; off, it asks how many.
            // The setting is drag-all's (no_item_amount_question, kept in the config)
            let ws_label = "Whole stack";
            let sh = (row_h * 0.55).floor();
            let sw = (sh * 1.75).floor();
            let ws_w = (glass::measure(ui, ws_label, 0.9) + 10.0 + sw + 6.0).ceil();
            let ws = Rect::new(lx + left_w - ws_w, list_bottom - row_h, ws_w, row_h);
            let ws_resp = ui.interact(DRAG_ALL_CHECK_ID, ui.touch_hit(ws));
            glass::text(ui, ws.x + 4.0, glass::baseline_in(ui, ws, 0.9), ws_label, glass::INK_SOFT, 0.9);
            glass::switch(ui, Rect::new(ws.x + ws.w - sw - 2.0, ws.y + ((ws.h - sh) / 2.0).floor(), sw, sh), self.drag_all);
            if ws_resp.clicked() {
                self.drag_all = !self.drag_all;
            }
            let tapped = glass::button_enabled(ui, SELL_JUNK_ID, jr, if pad { "" } else { &label }, glass::Kind::Secondary, junk > 0);
            if pad {
                use crate::pad_glyph::{button_label, PadGlyph, PadStyle};
                button_label(ui, PadStyle::Xbox, PadGlyph::Y, jr, &label, if junk > 0 { glass::INK } else { glass::INK_FAINT }, 1.0);
            }
            if junk == 0 {
                let room = left_w - pw - 12.0 - ws_w - 8.0;
                if room > 60.0 {
                    let tip = glass::fit(ui, "Mark items as Junk in Items", room, 0.9);
                    glass::text(ui, jr.x + pw + 12.0, glass::baseline_in(ui, jr, 0.9), &tip, glass::INK_FAINT, 0.9);
                }
            }
            if tapped {
                events.push(GameEvent::SellJunk);
            }
        }

        // pS: the details
        if let Some(detail) = parts.detail {
            self.build_touch_detail(ui, ctx, detail, row_h, events);
        }
        let mut x_tapped = false;
        // fx2 (rv2 F10): the ✕ by touch only (a controller's B closes)
        if arrangement == ShopArrangement::Stacked && !ui.ctx.pad_labels {
            x_tapped = crate::glass_sheet::close_unless_covered(ui, SHOP_CLOSE_X_ID, x_rect);
        }

        // the basket, its footer
        enter(ui, OUTPUT_WIN_ID, output_rect);
        let rx = parts.basket.x;
        let right_w = parts.basket.w;
        let basket_top = parts.basket.y;
        let body_bottom = parts.basket.y + parts.basket.h;
        glass::text_bold(ui, rx + 6.0, glass::baseline(ui, basket_top, 1.0), "Basket", glass::INK_SOFT, 1.0);
        let basket_area =
            Rect::new(rx, basket_top + caption_h, right_w, body_bottom - footer_h - gap - basket_top - caption_h);
        let basket_rows = (((basket_area.h + row_gap) / (row_h + row_gap)).floor() as usize).clamp(1, 20);
        let basket_len = self.shop.basket.len();
        if ui.ctx.key_up || ui.ctx.key_down {
            keep_in_view(&mut self.output_scroll_offset, self.basket_pick, basket_rows);
        }
        self.output_scroll_offset = touch_scroll(
            ui,
            (TOUCH_OUT_SCROLL_UP_ID, TOUCH_OUT_SCROLL_DOWN_ID),
            basket_area,
            gutter,
            (self.output_scroll_offset, basket_rows, basket_len),
        );
        let basket_w = if basket_len > basket_rows { right_w - gutter - gap } else { right_w };
        let mut double_clicked_row = None;
        for i in 0..basket_rows {
            let ci = self.output_scroll_offset + i;
            let Some(line) = self.shop.basket.get(ci) else {
                break;
            };
            let source = line.source_index;
            let quantity = line.quantity;
            let r = Rect::new(rx, basket_area.y + i as f32 * (row_h + row_gap), basket_w, row_h);
            let response = ui.interact(WidgetId(BASKET_BASE_ID + i as u32), r);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            let name = self.item_display_name(source, ctx);
            let subtotal = i64::from(self.shop.item_price(source)) * i64::from(quantity);
            // sb: by touch the line the details show (its Take out) is marked too
            let picked = if ui.ctx.pad_labels {
                self.focus == Focus::Basket && ci == self.basket_pick
            } else {
                self.detail_basket == Some(ci) && self.detail == Some(source)
            };
            let touch_line = TouchLine {
                icon: self.shop.item_icon_path(source),
                identified: self.shop.item_is_identified(source),
                count: Some(i64::from(quantity)),
                name: &name,
                right: if barter { self.barter_cost_text(source, i64::from(quantity), ctx) } else { format!("{} z", format_thousands(subtotal)) },
                picked,
                price: !barter,
                upgrade: false,
            };
            draw_touch_line(ui, r, &touch_line);
            if response.right_clicked()
                && let Some(item) = self.shop.item_at(source)
            {
                events.push(GameEvent::ShowItemInfoDirect {
                    item: Box::new(item.clone()),
                });
            }
            if response.clicked() {
                // pS: a basket line tapped shows in the details too; sb: with Take out
                self.detail = Some(source);
                self.detail_basket = Some(ci);
                self.basket_pick = ci;
                let drag_icon = self.shop.item_icon_path(source);
                ui.drag_source(OUTPUT_WIN_ID, ci, drag_icon, (ICON_SIZE, ICON_SIZE));
            }
            if response.double_clicked() {
                double_clicked_row = Some(ci);
            }
        }
        // ux (audit X3): an empty basket says nothing (Total 0 z says it); fx2 (rv2 F34): but right after a deal, what it
        // did ("Sold 30 items · +150 z"), as the toast does
        if basket_len == 0
            && let Some((note, _)) = &self.deal_note
        {
            let note = glass::fit_bold(ui, note, right_w - 24.0, glass::BODY);
            glass::text_bold(ui, rx + 12.0, glass::baseline(ui, basket_area.y + 12.0, glass::BODY), &note, glass::GOOD, glass::BODY);
        }
        if let Some(ci) = double_clicked_row {
            self.drop_on_input(ci, ctx);
        }

        let foot_y = body_bottom - footer_h;
        glass::rule(ui, rx + 4.0, foot_y - gap / 2.0, right_w - 8.0);
        let total_base = glass::baseline(ui, foot_y, glass::BODY);
        glass::text_bold(ui, rx + 6.0, total_base, "Total", glass::INK, glass::BODY);
        let total = format!("{} z", format_thousands(self.shop.basket_total()));
        let total_w = glass::measure_bold(ui, &total, glass::BODY);
        let total_x = rx + right_w - 6.0 - total_w;
        glass::text_bold(ui, total_x, total_base, &total, glass::INK, glass::BODY);
        let coin = (glass::line(ui, 1.0) * 0.7).floor();
        glass::coin(ui, Rect::new(total_x - coin - 6.0, (total_base - coin * 0.95).floor(), coin, coin));
        let inv = &ctx.character.inventory;
        let have_y = foot_y + glass::line(ui, glass::BODY) + 6.0;
        let have = format!("You have {} z", format_thousands(i64::from(inv.zeny)));
        let short = !selling && self.shop.basket_total() > i64::from(inv.zeny);
        glass::text(
            ui,
            rx + 6.0,
            glass::baseline(ui, have_y, 1.0),
            &have,
            if short { glass::WARN } else { glass::INK_SOFT },
            1.0,
        );
        let percent = if inv.max_weight > 0 { inv.weight * 100 / inv.max_weight } else { 0 };
        let weight = format!("Weight {percent}%");
        glass::text_right(
            ui,
            rx + right_w - 6.0,
            glass::baseline(ui, have_y, 1.0),
            &weight,
            if inv.is_overweight() { glass::WARN } else { glass::INK_SOFT },
            1.0,
        );
        // sb (ta's finding 23): one way out, the ✕ (B on a controller): no Cancel beside Buy / Sell any more
        let action_rect = Rect::new(rx, body_bottom - row_h, right_w, row_h);
        // d20: a controller's Menu (Start) buys or sells
        let action = glass::button_enabled(
            ui,
            BUY_SELL_BTN_ID,
            action_rect,
            if pad { "" } else { action_label },
            glass::Kind::Primary,
            basket_len > 0 && self.awaiting_list.is_none(),
        );
        if pad {
            use crate::pad_glyph::{button_label, PadGlyph, PadStyle};
            let ink = if basket_len > 0 { glass::WHITE } else { glass::rgba(255, 255, 255, 0.6) };
            button_label(ui, PadStyle::Xbox, PadGlyph::Menu, action_rect, action_label, ink, glass::BODY);
        }
        if ui.ctx.pad_labels {
            match self.focus {
                Focus::Buttons { .. } => {
                    crate::helper::focus_ring(ui, action_rect);
                }
                Focus::List => {}
                Focus::Basket => {}
            }
        }
        if arrangement != ShopArrangement::Stacked && !ui.ctx.pad_labels {
            x_tapped = crate::glass_sheet::close_unless_covered(ui, SHOP_CLOSE_X_ID, x_rect);
        }
        // sp: the hint bar, under the parts
        if hints_h > 0.0 {
            let bar = Rect::new(x + TOUCH_PAD, y + h - TOUCH_PAD - hints_h, hints_area_w, hints_h);
            glass::rule(ui, bar.x + 4.0, bar.y - 6.0, bar.w - 8.0);
            crate::glass_sheet::hint_bar(ui, bar, &hints, HINT_ROWS);
        }
        if action {
            self.confirm(ctx, events);
        }
        if x_tapped {
            events.push(GameEvent::RequestNpcShopClose);
        }

        if let Some((source_id, basket_index)) = ui.drop_zone(input_rect)
            && source_id == OUTPUT_WIN_ID
        {
            self.drop_on_input(basket_index, ctx);
        }
        if let Some((source_id, item_index)) = ui.drop_zone(output_rect)
            && source_id == INPUT_WIN_ID
        {
            self.drop_on_output(item_index, ctx);
        }

        if self.qty_popup.is_some() {
            self.build_touch_quantity_popup(ui, ctx);
        } else {
            self.qty_amount = None;
            if ui.focused() == Some(WidgetId(QTY_INPUT_ID.0)) {
                ui.set_focus(INPUT_WIN_ID);
            }
        }
    }

    /// pS: the line the list (or the basket) picked, on a warm face in `r`: its picture as the item sheet shows it
    /// (the collection art, a card's illustration, else the icon), its name with the slots, its kind, its price and
    /// how many are in the bag; the description (the item sheet's, item_text) with round arrows while it runs
    /// longer; Add (as a double tap, A on a controller) at the foot
    fn build_touch_detail(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, r: Rect, row_h: f32, events: &mut Vec<GameEvent>) {
        use crate::glass;
        glass::face(ui, r, 12.0);
        let pad = 12.0;
        // ux (audit X3/11: "Tap an item to see it here"): nothing picked yet, the list's first line is shown
        let shown = self.detail.or_else(|| self.list_indices().first().copied());
        let Some((index, item)) = shown.and_then(|i| self.shop.item_at(i).map(|it| (i, it.clone()))) else {
            return;
        };
        let data = ctx.data;
        // the picture, 3 by 4
        let paths = crate::art::candidates(data, &item);
        for p in &paths {
            self.want(p);
        }
        // fy2 (rv4 S4): upright and not opened out, a strip: the picture small, Add at the right, no description; a
        // tap on the strip opens it out (and back)
        let strip = r.w > r.h * 1.6 && r.h <= detail_strip_h(row_h) + 1.0;
        let full_h = (r.h * 0.34).min(r.w * 0.36 / 0.75).clamp(72.0, 160.0).floor();
        let art_h = if strip { (r.h - 2.0 * pad).min(full_h).floor() } else { full_h };
        let art_w = (art_h * 0.75).floor();
        let strip_btn = Rect::new(r.x + r.w - pad - (r.w * 0.36).floor(), r.y + ((r.h - row_h) / 2.0).floor(), (r.w * 0.36).floor(), row_h);
        let face = Rect::new(r.x + pad, r.y + pad, art_w, art_h);
        glass::push(ui, glass::rounded(glass::inset(face, -1.5), 9.5, glass::GOLD_LIGHT));
        glass::push(ui, glass::rounded(face, 8.0, glass::WHITE));
        let tint = if item.is_identified { [1.0; 4] } else { [0.67, 0.67, 0.67, 1.0] };
        match crate::art::pick(&paths) {
            crate::art::Picked::Art(path) => {
                glass::image(ui, glass::inset(face, 4.0), TextureRef::Named(path.to_string().into()), tint);
                // a card's illustration: a tap shows it whole
                if crate::art::is_illustration(path) && ui.interact(DETAIL_ART_ID, face).clicked() {
                    events.push(GameEvent::ShowCardIllustration { item_id: item.item_id });
                }
            }
            crate::art::Picked::Icon => {
                if let Some(icon) = item.icon_path() {
                    let s = ((art_w * 0.6) / 12.0).floor().max(2.0) * 12.0;
                    glass::image(ui, glass::centred_in(face, s, s), TextureRef::Named(icon.into()), tint);
                }
            }
            crate::art::Picked::Waiting => {}
        }

        // beside it: the name (the slots in it, "Knife [3]"), the kind, the price, the bag
        let tx = face.x + face.w + 12.0;
        let tw = (if strip { strip_btn.x - 12.0 } else { r.x + r.w - pad } - tx).max(40.0);
        let mut ty = face.y;
        let name = nostalre_ui::draw::strip_color_codes(&self.item_display_name(index, ctx));
        let mut name_rows = glass::wrap(ui, &name, tw, glass::BODY);
        if name_rows.len() > 3 {
            let rest = name_rows[2..].join(" ");
            name_rows.truncate(2);
            name_rows.push(glass::fit_bold(ui, &rest, tw, glass::BODY));
        }
        if strip {
            name_rows = vec![glass::fit_bold(ui, &name, tw, glass::BODY)];
        }
        for row in &name_rows {
            glass::text_bold(ui, tx, glass::baseline(ui, ty, glass::BODY), row, glass::INK, glass::BODY);
            ty += glass::line(ui, glass::BODY);
        }
        let mut facts: Vec<(String, [f32; 4])> = Vec::new();
        let slots = if item.is_equipment() && item.producer_char_id().is_none() {
            data.item_slot_count.as_ref().map_or(0, |t| t.get_slot_count(item.item_id))
        } else {
            0
        };
        let kind = if !item.is_identified {
            "Not appraised".to_string()
        } else if item.is_equipment() {
            match slots {
                0 => format!("{} · no slots", detail_kind(item.item_type)),
                1 => format!("{} · 1 slot", detail_kind(item.item_type)),
                n => format!("{} · {n} slots", detail_kind(item.item_type)),
            }
        } else {
            detail_kind(item.item_type).to_string()
        };
        facts.push((kind, glass::INK_SOFT));
        let selling = self.shop.mode == Some(NpcShopMode::Sell);
        if self.shop.is_barter() {
            facts.push((format!("For {}", self.barter_cost_text(index, 1, ctx)), glass::INK));
        } else if selling {
            facts.push((format!("Sells for {} z", format_thousands(i64::from(self.shop.item_price(index)))), glass::INK));
        } else {
            let price = touch_price(i64::from(self.shop.item_base_price(index)), i64::from(self.shop.item_price(index)));
            facts.push((format!("{price} each"), glass::INK));
        }
        if !selling {
            let have = ctx.character.inventory.count_of(item.item_id);
            if have > 0 {
                facts.push((format!("In your bag: {}", format_thousands(i64::from(have))), glass::INK_SOFT));
            }
        }
        if strip {
            // the price (and kind) only: one line each
            facts.truncate(2);
        }
        for (text, color) in &facts {
            for row in glass::wrap(ui, text, tw, 1.0).iter().take(if strip { 1 } else { 2 }) {
                glass::text(ui, tx, glass::baseline(ui, ty, 1.0), row, *color, 1.0);
                ty += glass::line(ui, 1.0);
            }
        }

        // Add, at the foot; sb: a basket line's details take it out instead (playtest: "I can't remove it from the
        // basket": its only way out was a double tap or a drag back to the list)
        let btn = if strip { strip_btn } else { Rect::new(r.x + pad, r.y + r.h - pad - row_h, r.w - 2.0 * pad, row_h) };
        let basket_line = self.shown_basket_line();
        let (label, enabled, pad_a) = match basket_line {
            Some(_) => ("Take out", true, ui.ctx.pad_labels && self.focus == Focus::Basket),
            None => {
                let can_add = match self.shop.mode {
                    Some(NpcShopMode::Sell) => self.shop.sell_item_remaining(index) > 0,
                    _ => self.shop.stock_left(index) != Some(0),
                };
                ("Add to basket", can_add, ui.ctx.pad_labels && self.focus == Focus::List)
            }
        };
        if glass::button_enabled(ui, DETAIL_ADD_ID, btn, if pad_a { "" } else { label }, glass::Kind::Secondary, enabled) {
            match basket_line {
                Some(ci) => self.drop_on_input(ci, ctx),
                None => {
                    self.shop.selected_index = Some(index);
                    self.drop_on_output(index, ctx);
                }
            }
        }
        if pad_a {
            use crate::pad_glyph::{PadGlyph, PadStyle, button_label};
            let ink = if enabled { glass::INK } else { glass::INK_FAINT };
            button_label(ui, PadStyle::Xbox, PadGlyph::A, btn, label, ink, glass::BODY);
        }

        // fy2 (rv4 S4): upright, a tap on the details (not on Add) opens them out or folds them back
        if self.shop.mode.is_some() && r.w > r.h * 1.0 && !ui.ctx.pad_labels {
            let tap = Rect::new(tx, r.y, (btn.x - tx - 4.0).max(0.0).min(r.w), if strip { r.h } else { btn.y - r.y });
            let can_fold = strip || self.detail_full;
            if can_fold && ui.interact(DETAIL_EXPAND_ID, tap).clicked() {
                self.detail_full = !self.detail_full;
            }
        }
        if strip {
            return;
        }
        // the description, as the item sheet reads it
        let top = (face.y + face.h).max(ty) + 8.0;
        glass::rule(ui, r.x + pad, top, r.w - 2.0 * pad);
        let text = Rect::new(r.x + pad, top + 8.0, r.w - 2.0 * pad, btn.y - 8.0 - top - 8.0);
        if text.h < glass::line(ui, 1.0) {
            return;
        }
        // ul (X10): the pane's thin bar, not a column of arrows
        let width = (text.w - glass::PANE_BAR - 6.0).max(40.0);
        let key = (index, item.item_id, width as u32);
        if self.detail_key != Some(key) {
            self.detail_key = Some(key);
            let about = nostalre_ui::draw::strip_color_codes(
                &crate::item_text::description_lines(data, item.item_id, item.is_identified, item.item_type).join("\n"),
            );
            self.detail_lines = about
                .lines()
                .flat_map(|l| {
                    let w = glass::wrap(ui, l, width, 1.0);
                    if w.is_empty() { vec![String::new()] } else { w }
                })
                .collect();
            while self.detail_lines.last().is_some_and(|l| l.trim().is_empty()) {
                self.detail_lines.pop();
            }
            self.detail_offset = 0;
        }
        self.detail_offset = glass::scrolled_lines(
            ui,
            (DETAIL_SCROLL_UP_ID, DETAIL_SCROLL_DOWN_ID),
            text,
            &self.detail_lines,
            self.detail_offset,
            glass::INK_SOFT,
            1.0,
        );
    }

    /// iOS: the amount popup as the shared glass picker (amount.rs): Buy / Sell / Take out, the item's icon and
    /// name, the slider and the steps, Cancel · Max · the verb with its count. The most: the stack (selling, the
    /// basket's line), a market's stock, else what the zeny left after the basket buys (999 at most)
    fn build_touch_quantity_popup(&mut self, ui: &mut UiFrame, ctx: &BuildCtx) {
        use crate::amount::{Amount, AmountIds, Answer, Look};
        let (target, dialog) = self.qty_popup.as_ref().unwrap();
        let target = *target;
        let source = match target {
            QtyTarget::AddToBasket { item_index } => Some(item_index),
            QtyTarget::RemoveFromBasket { basket_index } => self.shop.basket.get(basket_index).map(|l| l.source_index),
        };
        // fx2 (rv2 F32): Buy's most is what the zeny and the bag's weight allow (and a market's stock), with why
        let price = source.map_or(0, |i| i64::from(self.shop.item_price(i)));
        let buying = matches!(target, QtyTarget::AddToBasket { .. }) && self.shop.mode == Some(NpcShopMode::Buy) && !self.shop.is_barter();
        let (max, cap_why) = if buying {
            let inv = &ctx.character.inventory;
            let unit_w = |i: usize| -> i64 {
                self.shop.item_at(i).and_then(|it| nostalre_game::item_db::ItemDb::get().and_then(|d| d.item(it.item_id))).map_or(0, |e| i64::from(e.weight))
            };
            let basket_w: i64 = self.shop.basket.iter().map(|b| unit_w(b.source_index) * i64::from(b.quantity)).sum();
            let room = i64::from(inv.max_weight) - i64::from(inv.weight) - basket_w;
            let zeny_left = i64::from(inv.zeny) - self.shop.basket_total();
            let stock = source.and_then(|i| self.shop.stock_left(i));
            buy_cap(zeny_left, price, room, source.map_or(0, unit_w), stock)
        } else {
            (dialog.max_value().unwrap_or(999), None)
        };
        let start = dialog.value_i32().unwrap_or(1);
        let ids = AmountIds {
            steps: [WidgetId(774), WidgetId(775), WidgetId(776), WidgetId(777)],
            field: dialog.input_id(),
            slider: WidgetId(778),
            cancel: dialog.cancel_id(),
            max: WidgetId(779),
            ok: dialog.ok_id(),
            window: Some(dialog.win_id()),
        };
        let name = dialog.label().unwrap_or_default().to_string();
        // fx2 (rv2 F32): the button says what it does: it adds to the basket ("Add 5"); the Buy or Sell comes after
        let (title, verb) = match target {
            QtyTarget::RemoveFromBasket { .. } => ("Take out of the basket", "Take out"),
            QtyTarget::AddToBasket { .. } => match self.shop.mode {
                Some(NpcShopMode::Sell) => ("Sell: add to basket", "Add"),
                _ if self.shop.is_barter() => ("Trade: add to basket", "Add"),
                _ => ("Buy: add to basket", "Add"),
            },
        };
        let icon = source.and_then(|i| self.shop.item_icon_path(i));
        let priced = !self.shop.is_barter() && price > 0;
        let amount = self.qty_amount.get_or_insert_with(|| {
            let a = Amount::new(start, max).capped_by(cap_why);
            if priced { a.priced(price) } else { a }
        });
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let look = Look { title, name: &name, icon, verb };
        match amount.build(ui, Rect::new(0.0, 0.0, sw, sh), &look, &ids, true) {
            Answer::Confirm(n) => {
                let qty = n.clamp(1, i32::from(i16::MAX)) as i16;
                match target {
                    QtyTarget::AddToBasket { item_index } => self.shop.add_to_basket(item_index, qty),
                    QtyTarget::RemoveFromBasket { basket_index } => self.shop.remove_from_basket(basket_index, qty),
                }
                self.qty_popup = None;
                self.qty_amount = None;
            }
            Answer::Cancel => {
                self.qty_popup = None;
                self.qty_amount = None;
            }
            Answer::None => {}
        }
    }
}

/// The pale oval kRO draws under every icon place of a shop list, filled or not
/// `offset` moved so line `at` is among the `rows` shown
fn keep_in_view(offset: &mut usize, at: usize, rows: usize) {
    if at < *offset {
        *offset = at;
    } else if at >= *offset + rows {
        *offset = at + 1 - rows;
    }
}

fn draw_slot(ui: &mut UiFrame, x: f32, y: f32) {
    draw_quad(ui, x, y, [1.0; 4], ITEMWIN_MID_TEX.to_string());
}

/// An item's icon, greyed while unidentified
fn draw_item_icon(ui: &mut UiFrame, path: String, x: f32, y: f32, identified: bool) {
    let tint = if identified {
        [1.0; 4]
    } else {
        [0.67, 0.67, 0.67, 1.0]
    };
    draw_quad(ui, x, y, tint, path);
}

fn draw_quad(ui: &mut UiFrame, x: f32, y: f32, tint: [f32; 4], texture: String) {
    let (v, idx) = draw::quad_vertices(x, y, ICON_SIZE, ICON_SIZE, tint);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: idx.into(),
        texture: TextureRef::Named(texture.into()),
    });
}

/// A count under an icon's right edge, as kRO draws a stack's
fn draw_count(ui: &mut UiFrame, icon_x: f32, icon_y: f32, count: i64, color: [f32; 4]) {
    let text = count.to_string();
    let w = ui.atlas.measure_text(&text);
    let x = icon_x + ICON_SIZE - w + 2.0;
    ui.text(x, icon_y - ICON_OFFSET_Y + ITEM_ROW_H - 2.0, &text, color);
}

/// Where and what one barter entry shows: `under_item` (its stock, or the amount in the basket) and its costs
/// `times` over, with at least `cost_slots` slots
struct BarterEntry {
    x: f32,
    y: f32,
    w: f32,
    index: usize,
    under_item: Option<i64>,
    times: u32,
    cost_slots: usize,
    selected: bool,
}

/// A barter entry over two rows: the item and its name, then each item it costs with its amount, and its zeny
fn draw_barter_entry(
    ui: &mut UiFrame,
    data: &DataTable,
    shop: &NpcShopData,
    entry: &BarterEntry,
    name: &str,
    grf: bool,
    color: [f32; 4],
) {
    let icon_x = entry.x + BARTER_ICON_X;
    let icon_y = entry.y + ICON_OFFSET_Y;
    let cost_y = icon_y + ITEM_ROW_H;
    if entry.selected {
        let x = entry.x + BARTER_NAME_X - 4.0;
        let (v, idx) = draw::quad_vertices(
            x,
            entry.y,
            entry.x + entry.w - x,
            2.0 * ITEM_ROW_H - 4.0,
            [0.20, 0.42, 0.88, 0.50],
        );
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: idx.into(),
            texture: TextureRef::White,
        });
    }
    if grf {
        draw_slot(ui, icon_x, icon_y);
    }
    if let Some(path) = shop.item_icon_path(entry.index) {
        draw_item_icon(ui, path, icon_x, icon_y, true);
    }
    if let Some(count) = entry.under_item {
        draw_count(ui, icon_x, icon_y, count, color);
    }
    ui.text(
        entry.x + BARTER_NAME_X,
        entry.y + ITEM_ROW_H - 8.0,
        name,
        color,
    );

    let costs = shop.barter.get(entry.index).map_or(&[][..], |b| &b.costs);
    for k in 0..costs.len().max(entry.cost_slots) {
        let x = entry.x + BARTER_COST_X + k as f32 * BARTER_COST_STEP;
        if grf {
            draw_slot(ui, x, cost_y);
        }
        let Some(cost) = costs.get(k) else {
            continue;
        };
        if let Some(path) = data.item_icon_path(cost.item_id) {
            draw_item_icon(ui, path, x, cost_y, true);
        }
        let amount = i64::from(cost.amount) * i64::from(entry.times);
        draw_count(ui, x, cost_y, amount, color);
        // the refine an item must have, over its icon, and its name on hover
        if cost.refine > 0 {
            ui.text(x, cost_y + 10.0, &format!("+{}", cost.refine), color);
        }
        let icon = Rect::new(x, cost_y, ICON_SIZE, ICON_SIZE);
        if icon.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) && ui.pointer_available() {
            let name = data.item_name_for(cost.item_id, true);
            ui.tooltip(
                x + ICON_SIZE / 2.0,
                cost_y,
                &cost_label(&name, cost.refine, amount),
            );
        }
    }

    // kRO writes a barter's zeny plain: "90000 z"
    let zeny = i64::from(shop.item_price(entry.index)) * i64::from(entry.times);
    let text = format!("{zeny} z");
    let w = ui.atlas.measure_text(&text);
    ui.text(
        entry.x + entry.w - 12.0 - w,
        entry.y + 2.0 * ITEM_ROW_H - 8.0,
        &text,
        color,
    );
}

/// A barter cost's tooltip: "+4 Blade x 1"
fn cost_label(name: &str, refine: u16, amount: i64) -> String {
    let refine = if refine > 0 {
        format!("+{refine} ")
    } else {
        String::new()
    };
    format!("{refine}{name} x {amount}")
}

/// An empty basket entry of a barter: the item's slot and two cost slots
fn draw_empty_barter_entry(ui: &mut UiFrame, x: f32, y: f32) {
    draw_slot(ui, x + BARTER_ICON_X, y + ICON_OFFSET_Y);
    for k in 0..BARTER_BASKET_COSTS {
        let cost_x = x + BARTER_COST_X + k as f32 * BARTER_COST_STEP;
        draw_slot(ui, cost_x, y + ICON_OFFSET_Y + ITEM_ROW_H);
    }
}

/// Right-aligned shop price. When `base` differs from `final_` (Discount/Overcharge
/// skill in play) it renders `base -> final_`, the base in `muted` and the final in the
/// digit-bucket price color.
fn draw_shop_price(
    ui: &mut UiFrame,
    right_x: f32,
    y: f32,
    base: i32,
    final_: i32,
    muted: [f32; 4],
) {
    let final_str = format!("{} Z", format_thousands(final_ as i64));
    if base != final_ {
        let base_str = format!("{} -> {}", format_thousands(base as i64), final_str);
        let base_w = ui.atlas.measure_text(&base_str);
        ui.text(right_x - base_w, y, &base_str, muted);
    } else {
        let x = right_x - ui.atlas.measure_text(&final_str);
        ui.text(x, y, &final_str, muted);
    }
}

fn format_zeny(amount: i32) -> String {
    if amount < 0 {
        return format!("-{}", format_zeny(-amount));
    }
    let s = amount.to_string();
    let mut result = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(ch);
    }
    result.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_shop_opens_on_sell_with_junk_in_the_bag_else_buy() {
        assert_eq!(super::first_deal_type(true), 1);
        assert_eq!(super::first_deal_type(false), 0);
    }

    use super::*;
    use crate::InGameWindow;
    use crate::game::minimap_window::MINIMAP_WINDOW_ID;
    use crate::game::skill_tree_window::SKILL_WINDOW_ID;
    use nostalre_game::item::ItemType;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::item::Item;
    use nostalre_game::npc_shop::{ShopBuyItem, ShopSellItem};

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn buy_line(item_id: u32, name: &str) -> ShopBuyItem {
        ShopBuyItem {
            item: Item {
                grade: 0,
                options: Default::default(),
                index: 0,
                item_id,
                item_type: ItemType::Healing,
                count: 1,
                is_identified: true,
                is_damaged: false,
                refining_level: 0,
                slot: [0; 4],
                location: 0,
                wear_state: 0,
                name: name.into(),
                resource_name: None,
            },
            price: 50,
            discount_price: 50,
        }
    }

    #[test]
    fn keys_pick_a_line_ask_its_amount_and_buy() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![buy_line(501, "Red Potion"), buy_line(502, "Orange Potion")],
        );
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };

        frame(&mut shop_ui, |c| c.key_down = true);
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(
            shop_ui.shop.selected_index,
            Some(1),
            "the first key picks the first line, the next walks on"
        );
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(
            shop_ui.qty_popup.is_some(),
            "Enter asks how many, and is not the answer"
        );
        frame(&mut shop_ui, |c| c.key_up = true);
        frame(&mut shop_ui, |c| c.key_up = true);
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert_eq!(shop_ui.shop.basket.len(), 1);
        assert_eq!(
            shop_ui.shop.basket[0].quantity, 2,
            "Up twice from empty is two"
        );

        let events = frame(&mut shop_ui, |c| c.pressed_codes.push(KeyCode::Space));
        assert!(
            events.is_empty(),
            "a keyboard's Space buys nothing, got {events:?}"
        );
        let events = frame(&mut shop_ui, |c| {
            c.pad_labels = true;
            c.pressed_codes.push(KeyCode::Space);
        });
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestNpcShopBuy { items }] if items == &vec![(2, 502)]),
            "Space (Start) buys the basket, got {events:?}"
        );
    }

    /// pS: the glass shop's parts on a screen, with the phone's sizes (44-point touch, 52-unit rows)
    fn parts_on(sw: f32, sh: f32) -> (Rect, ShopArrangement, ShopParts) {
        let (sheet, arrangement) = touch_sheet_rect(sw, sh, 44.0);
        let m = ShopMetrics { row_h: 52.0, row_gap: 6.0, caption_h: 26.0, footer_h: 118.0, hints_h: 0.0, basket_lines: 2, detail_full: true };
        // the header as glass::sheet draws it (a 1.35 title line and 18)
        let parts = touch_parts(sheet, sheet.y + 52.0, arrangement, &m);
        (sheet, arrangement, parts)
    }

    fn inside(outer: Rect, r: Rect) -> bool {
        r.x >= outer.x && r.y >= outer.y && r.x + r.w <= outer.x + outer.w && r.y + r.h <= outer.y + outer.h
    }

    fn apart(a: Rect, b: Rect) -> bool {
        a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
    }

    fn rows_in(h: f32) -> usize {
        ((h + 6.0) / 58.0).floor() as usize
    }

    #[test]
    fn a_phone_on_its_side_shows_the_details_between_the_list_and_the_basket() {
        // the iPhone at 225% (1109 by 587 units), the simulator's 18 Pro at 250% and the Duo on its side
        for (sw, sh) in [(1109.0, 587.0), (1048.0, 482.0), (1147.0, 587.0)] {
            let (sheet, arrangement, parts) = parts_on(sw, sh);
            assert_eq!(arrangement, ShopArrangement::Columns, "{sw}x{sh}");
            let detail = parts.detail.expect("a details pane");
            for r in [parts.list, detail, parts.basket] {
                assert!(inside(sheet, r), "{sw}x{sh}: {r:?} inside {sheet:?}");
            }
            assert!(apart(parts.list, detail) && apart(detail, parts.basket) && apart(parts.list, parts.basket));
            assert!(parts.list.x < detail.x && detail.x < parts.basket.x, "list | details | basket");
            assert!(detail.w >= 260.0, "{sw}x{sh}: the details {} wide", detail.w);
            assert!(parts.list.w >= 330.0, "{sw}x{sh}: the list {} wide (name and price)", parts.list.w);
            assert!(rows_in(parts.list.h - 26.0) >= 5, "{sw}x{sh}: {} rows", rows_in(parts.list.h - 26.0));
        }
    }

    #[test]
    fn upright_the_list_the_details_and_the_basket_stack() {
        // the Duo upright (587 by 1147 units), an iPhone 18 Pro upright, a small phone upright
        for (sw, sh) in [(587.0, 1147.0), (482.0, 1048.0), (375.0, 812.0)] {
            let (sheet, arrangement, parts) = parts_on(sw, sh);
            assert_eq!(arrangement, ShopArrangement::Stacked, "{sw}x{sh}");
            let detail = parts.detail.expect("a details pane");
            for r in [parts.list, detail, parts.basket] {
                assert!(inside(sheet, r), "{sw}x{sh}: {r:?} inside {sheet:?}");
                assert_eq!(r.w, sheet.w - 2.0 * TOUCH_PAD, "{sw}x{sh}: each part the sheet's width");
            }
            assert!(parts.list.y + parts.list.h <= detail.y && detail.y + detail.h <= parts.basket.y, "{sw}x{sh}: in order");
            assert!(detail.h >= 200.0, "{sw}x{sh}: the details {} tall (picture, a few lines, Add)", detail.h);
            // the list's caption and, selling, the Whole stacks toggle (row and gap) still leave rows
            let list_rows = rows_in(parts.list.h - 26.0 - 64.0);
            assert!(list_rows >= 2, "{sw}x{sh}: {list_rows} list rows while selling");
            // the basket: its caption, two rows, its foot
            assert!(rows_in(parts.basket.h - 26.0 - 118.0 - 12.0) >= 2, "{sw}x{sh}: two basket rows");
        }
        // the Duo: room for more than the minimum
        let (_, _, parts) = parts_on(587.0, 1147.0);
        assert!(rows_in(parts.list.h - 26.0) >= 5, "the Duo's list: {} rows", rows_in(parts.list.h - 26.0));
        assert!(parts.detail.is_some_and(|d| d.h >= 340.0), "the Duo's details: {:?}", parts.detail);
    }

    /// sp: the controller's hint bar takes the sheet's foot: the parts end above it and the phone on its side still
    /// shows rows; upright the three parts still stack
    /// sb (ta's finding 23): upright, an empty basket is its caption and foot only; its lines grow it (two rows at
    /// most), and the list has what it gives up
    /// fy2 (rv4 S4): upright the details are a strip until tapped open: the list shows twice the rows it did
    #[test]
    fn upright_the_details_are_a_strip_and_the_list_gets_the_rows() {
        let (sheet, arrangement) = touch_sheet_rect(402.0, 874.0, 44.0);
        assert_eq!(arrangement, ShopArrangement::Stacked);
        let parts = |full: bool| {
            let m = ShopMetrics { row_h: 52.0, row_gap: 6.0, caption_h: 26.0, footer_h: 118.0, hints_h: 0.0, basket_lines: 1, detail_full: full };
            touch_parts(sheet, sheet.y + 52.0, arrangement, &m)
        };
        let (strip, open) = (parts(false), parts(true));
        let rows = |p: &ShopParts| ((p.list.h - 26.0 + 6.0) / 58.0).floor() as usize;
        assert!(rows(&strip) >= 6, "the list {} rows with the strip", rows(&strip));
        assert!(rows(&strip) >= rows(&open) + 2, "strip {} vs open {}", rows(&strip), rows(&open));
        assert_eq!(strip.detail.unwrap().h, detail_strip_h(52.0));
    }

    #[test]
    fn upright_an_empty_basket_stays_small() {
        let (sheet, arrangement) = touch_sheet_rect(393.0, 852.0, 44.0);
        assert_eq!(arrangement, ShopArrangement::Stacked);
        let parts = |lines: usize| {
            let m = ShopMetrics { row_h: 52.0, row_gap: 6.0, caption_h: 26.0, footer_h: 118.0, hints_h: 0.0, basket_lines: lines, detail_full: true };
            touch_parts(sheet, sheet.y + 52.0, arrangement, &m)
        };
        let (empty, one, two, many) = (parts(0), parts(1), parts(2), parts(9));
        assert_eq!(empty.basket.h, 26.0 + TOUCH_GAP + 118.0, "caption, gap and foot only");
        assert_eq!(one.basket.h, empty.basket.h + 52.0);
        assert_eq!(two.basket.h, one.basket.h + 58.0);
        assert_eq!(many.basket.h, two.basket.h, "two rows at most: it scrolls");
        assert!(empty.list.h > two.list.h + 100.0, "the list takes the room");
        assert_eq!(empty.basket.y + empty.basket.h, two.basket.y + two.basket.h, "at the sheet's foot either way");
    }

    #[test]
    fn the_hint_bar_takes_the_foot_and_leaves_the_rows() {
        // the bar's rows: one on a phone on its side, two upright (HINT_ROWS)
        for (sw, sh, hints_h) in [(1109.0, 587.0, 30.0), (1048.0, 482.0, 30.0), (587.0, 1147.0, 60.0), (482.0, 1048.0, 60.0)] {
            let (sheet, arrangement) = touch_sheet_rect(sw, sh, 44.0);
            let m = ShopMetrics { row_h: 52.0, row_gap: 6.0, caption_h: 26.0, footer_h: 118.0, hints_h, basket_lines: 2, detail_full: true };
            let parts = touch_parts(sheet, sheet.y + 52.0, arrangement, &m);
            let bar_top = sheet.y + sheet.h - TOUCH_PAD - hints_h;
            for r in [Some(parts.list), parts.detail, Some(parts.basket)].into_iter().flatten() {
                assert!(r.y + r.h + 12.0 <= bar_top + 0.5, "{sw}x{sh}: {r:?} over the bar at {bar_top}");
            }
            assert!(rows_in(parts.list.h - 26.0 - 64.0) >= 2, "{sw}x{sh}: list rows with the bar");
            assert!(parts.detail.is_some_and(|d| d.h >= 200.0), "{sw}x{sh}: details {:?}", parts.detail);
        }
    }

    /// sp: what the bar says follows where the pick is; the right stick only with a details pane; the amount's keys
    /// while it is asked. fx2 (rv2 F13): five at most; LB / RB the Buy | Sell tabs where the shop has them
    #[test]
    fn the_hint_bar_names_each_buttons_job() {
        use PadGlyph as G;
        let has = |h: &[(Vec<PadGlyph>, &str)], g: &[PadGlyph], t: &str| h.iter().any(|(hg, ht)| hg == g && *ht == t);
        let list = pad_hints(Focus::List, "Sell", true, false, false);
        for (g, t) in [
            (&[G::Left, G::Right][..], "List / Basket"),
            (&[G::RStick][..], "Scroll details"),
            (&[G::A][..], "Add"),
            (&[G::Menu][..], "Sell"),
            (&[G::B][..], "Close"),
        ] {
            assert!(has(&list, g, t), "{t} in {list:?}");
        }
        let tabs = pad_hints(Focus::List, "Sell", true, false, true);
        assert!(has(&tabs, &[G::LB, G::RB], "Buy / Sell"), "{tabs:?}");
        for h in [&list, &tabs] {
            assert!(h.len() <= 5, "{h:?}");
        }
        let basket = pad_hints(Focus::Basket, "Buy", true, false, false);
        assert!(has(&basket, &[G::A], "Take out") && has(&basket, &[G::Menu], "Buy"));
        assert!(has(&pad_hints(Focus::Buttons { cancel: false }, "Trade", true, false, false), &[G::A], "Trade"));
        assert!(has(&pad_hints(Focus::Buttons { cancel: true }, "Buy", true, false, false), &[G::A], "Cancel"));
        assert!(!pad_hints(Focus::List, "Buy", false, false, false).iter().any(|(g, _)| g == &[G::RStick]), "no details pane");
        // ux: the amount picker carries its own (A, B, RT on its buttons)
        assert!(pad_hints(Focus::List, "Buy", true, true, false).is_empty());
    }

    /// fx2 (rv2 F32): Buy's most is what the zeny, the bag's weight and the stock allow, with the reason
    #[test]
    fn buy_is_capped_by_zeny_weight_and_stock_with_the_reason() {
        assert_eq!(buy_cap(10_000, 500, 100_000, 10, None), (20, Some("Your zeny allows 20".into())));
        assert_eq!(buy_cap(1_000_000, 50, 300, 70, None), (4, Some("Your bag's weight allows 4".into())));
        assert_eq!(buy_cap(1_000_000, 50, 100_000, 10, Some(3)), (3, Some("3 in stock".into())));
        assert_eq!(buy_cap(10_000_000, 1, 10_000_000, 0, None), (999, None));
        // nothing affordable: one, and the reason says so
        assert_eq!(buy_cap(100, 500, 100_000, 10, None), (1, Some("Your zeny allows 0".into())));
    }

    /// fx2 (rv2 F34): the deal's toast says what went and the money, and asks for the same side's list again
    #[test]
    fn a_deal_says_what_it_did() {
        let sold = PendingDeal { npc_id: 7, mode: NpcShopMode::Sell, pieces: 30, zeny: 150 };
        assert_eq!(sold.toast(), ("Sold", "30 items · +150 z".to_string()));
        assert_eq!(sold.deal_type(), 1);
        let bought = PendingDeal { npc_id: 7, mode: NpcShopMode::Buy, pieces: 1, zeny: 2_500 };
        assert_eq!(bought.toast(), ("Bought", "1 item · −2,500 z".to_string()));
        assert_eq!(bought.deal_type(), 0);
    }

    /// sp: the right stick scrolls the description a line at a time, never above the top or past its last line
    #[test]
    fn the_right_stick_scrolls_the_details() {
        let mut shop_ui = NpcShop::new();
        shop_ui.detail_lines = (0..12).map(|i| format!("line {i}")).collect();
        shop_ui.pad_scroll_detail(-1);
        assert_eq!(shop_ui.detail_offset(), 0);
        shop_ui.pad_scroll_detail(1);
        shop_ui.pad_scroll_detail(1);
        assert_eq!(shop_ui.detail_offset(), 2);
        for _ in 0..30 {
            shop_ui.pad_scroll_detail(1);
        }
        assert_eq!(shop_ui.detail_offset(), 11);
        shop_ui.pad_scroll_detail(-1);
        assert_eq!(shop_ui.detail_offset(), 10);
    }

    #[test]
    fn too_small_for_details_keeps_the_list_and_the_basket() {
        // upright with only the game's part (no whole screen), and a tiny window
        for (sw, sh) in [(603.0, 583.0), (500.0, 400.0)] {
            let (sheet, arrangement, parts) = parts_on(sw, sh);
            assert_eq!(arrangement, ShopArrangement::Pair, "{sw}x{sh}");
            assert!(parts.detail.is_none());
            assert!(inside(sheet, parts.list) && inside(sheet, parts.basket) && apart(parts.list, parts.basket));
        }
    }

    #[test]
    fn the_details_follow_the_keys_through_the_list_and_the_basket() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(100, vec![buy_line(501, "Red Potion"), buy_line(502, "Orange Potion")]);
        shop_ui.shop.add_to_basket(1, 2);
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            ui_ctx.pad_labels = true;
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert_eq!(shop_ui.detail_index(), None, "nothing shown before a pick");
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.detail_index(), Some(0), "the first D-pad press shows the first line");
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.detail_index(), Some(1));
        frame(&mut shop_ui, |c| c.key_up = true);
        assert_eq!(shop_ui.detail_index(), Some(0));
        frame(&mut shop_ui, |c| c.key_right = true);
        assert_eq!(shop_ui.detail_index(), Some(1), "on the basket: its line's item");
        frame(&mut shop_ui, |c| c.key_left = true);
        assert_eq!(shop_ui.detail_index(), Some(0), "back on the list: its pick");
        assert!(shop_ui.shop.basket.len() == 1 && shop_ui.qty_popup.is_none(), "moving buys nothing");
        shop_ui.close();
        assert_eq!(shop_ui.detail_index(), None);
    }

    fn sell_line(index: u16, item_id: u32, name: &str, count: i16) -> ShopSellItem {
        let mut item = buy_line(item_id, name).item;
        item.index = index;
        item.count = count;
        ShopSellItem { item, price: 10, overcharge_price: 10 }
    }

    /// sg: Sell junk takes the junk (marked or a rule's) but never a carded or +5 piece; selling such a piece by hand
    /// asks once, naming it, and sells only after the yes
    #[test]
    fn the_sell_guard_keeps_valuables_out_of_sell_junk_and_asks_before_a_hand_sale() {
        let mut shop_ui = NpcShop::new();
        let mut mjolnir = sell_line(5, 1530, "Mjolnir", 1);
        mjolnir.item.item_type = nostalre_game::item::ItemType::Weapon;
        mjolnir.item.refining_level = 7;
        mjolnir.item.slot = [4001, 0, 0, 0];
        let mut rod = sell_line(4, 1601, "Rod", 1);
        rod.item.item_type = nostalre_game::item::ItemType::Weapon;
        shop_ui.shop.open_sell(100, vec![sell_line(2, 909, "Jellopy", 10), rod, mjolnir]);
        let mut state = StateCache::new();
        let mut character = Character::new();
        character.bag.junk.extend([909, 1530]);
        character.bag.auto_junk.insert(1601, nostalre_game::junk::Auto::Unwearable);
        let data = DataTable::new();
        let (lines, kept) = shop_ui.junk_lines(&character, &data);
        assert_eq!(lines.iter().map(|l| (l.0.as_str(), l.1)).collect::<Vec<_>>(), vec![("Jellopy", 10), ("Rod", 1)]);
        assert_eq!(kept.len(), 1, "Mjolnir kept back: {kept:?}");
        assert_eq!(kept[0].1, vec![nostalre_game::junk::SellWhy::Refined(7), nostalre_game::junk::SellWhy::Carded]);
        let mut frame = |shop_ui: &mut NpcShop| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        // Sell junk said yes: Jellopy and the Rod sold, not Mjolnir
        shop_ui.sell_junk_now = true;
        let events = frame(&mut shop_ui);
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestNpcShopSell { items }] if items == &vec![(2, 10), (4, 1)]),
            "{events:?}"
        );
        // by hand: Mjolnir in the basket, Sell asks first
        shop_ui.shop.open_sell(100, vec![{
            let mut m = sell_line(5, 1530, "Mjolnir", 1);
            m.item.item_type = nostalre_game::item::ItemType::Weapon;
            m.item.refining_level = 7;
            m.item.slot = [4001, 0, 0, 0];
            m
        }]);
        shop_ui.shop.add_to_basket(0, 1);
        let mut events = Vec::new();
        let ctx_char = &mut Character::new();
        shop_ui.confirm(&crate::BuildCtx::test(ctx_char, &data), &mut events);
        assert!(matches!(events.as_slice(), [GameEvent::SellGuarded { names }] if names.len() == 1), "{events:?}");
        assert!(shop_ui.shop.is_open() && shop_ui.shop.basket.len() == 1, "nothing sold yet");
        // the yes: sold as it is
        shop_ui.guard_ok_now = true;
        let events = frame(&mut shop_ui);
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcShopSell { items }] if items == &vec![(5, 1)]), "{events:?}");
    }

    /// mf (playtest, touch: "tapping the up and down arrows in sell items doesn't do anything, it just snaps it right to
    /// the top"): with a line picked, a scroll the arrows (or the wheel) made stays; only a key that moves the pick
    /// brings it into view. Sell and buy, the list and the basket
    #[test]
    fn a_scroll_with_a_line_picked_is_not_pulled_back_to_it() {
        for selling in [true, false] {
            let mut shop_ui = NpcShop::new();
            if selling {
                shop_ui.shop.open_sell(100, (0..30u16).map(|i| sell_line(2 + i, 909, "Jellopy", 3)).collect());
            } else {
                shop_ui.shop.open_buy(100, (0..30u32).map(|i| buy_line(501 + i, "Potion")).collect());
            }
            let mut state = StateCache::new();
            let mut character = Character::new();
            let data = DataTable::new();
            let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
                let mut ui_ctx = UiContext::new(1024.0, 768.0);
                keys(&mut ui_ctx);
                let mut ui = test_frame(&mut ui_ctx, &mut state);
                shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
            };
            frame(&mut shop_ui, |c| c.key_down = true);
            assert_eq!(shop_ui.shop.selected_index, Some(0));
            // an arrow's tap: the list one row on, three more frames with no key
            shop_ui.scroll_offset = 1;
            for _ in 0..3 {
                frame(&mut shop_ui, |_| {});
            }
            assert_eq!(shop_ui.scroll_offset, 1, "selling {selling}: the scroll stays (it snapped back to the top)");
            shop_ui.scroll_offset = 5;
            frame(&mut shop_ui, |_| {});
            assert_eq!(shop_ui.scroll_offset, 5, "selling {selling}");
            // a key that moves the pick brings it back into view
            frame(&mut shop_ui, |c| c.key_down = true);
            assert_eq!(shop_ui.shop.selected_index, Some(1));
            assert_eq!(shop_ui.scroll_offset, 1, "selling {selling}: the pick in view again");
        }
    }

    #[test]
    fn selling_a_whole_line_moves_the_details_to_the_next() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(
            100,
            vec![sell_line(2, 909, "Jellopy", 1), sell_line(3, 914, "Fluff", 1), sell_line(4, 705, "Clover", 1)],
        );
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            ui_ctx.pad_labels = true;
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.detail_index(), Some(0));
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert_eq!(shop_ui.shop.basket.len(), 1, "a single one goes across without asking");
        assert_eq!(shop_ui.shop.selected_index, Some(1), "the pick is on the line now in its place");
        assert_eq!(shop_ui.detail_index(), Some(1), "and the details show it without another key");
        frame(&mut shop_ui, |_| {});
        assert_eq!(shop_ui.detail_index(), Some(1));
        frame(&mut shop_ui, |c| c.key_down = true);
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert_eq!(shop_ui.detail_index(), Some(1), "the last line gone: back to the one before");
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert_eq!(shop_ui.shop.basket.len(), 3);
        assert_eq!(shop_ui.shop.selected_index, None, "nothing left to pick");
    }

    #[test]
    fn selling_a_whole_stack_through_the_amount_moves_the_details_to_the_next() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(
            100,
            vec![sell_line(2, 503, "Yellow Potion", 5), sell_line(3, 501, "Red Potion", 1), sell_line(4, 502, "Orange Potion", 1)],
        );
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            ui_ctx.pad_labels = true;
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.detail_index(), Some(0));
        // A on the stack: the amount popup, at the whole stack (its default while selling); its OK answers it
        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Yellow Potion");
        assert!(shop_ui.qty_popup.is_some(), "a stack asks how many");
        assert_eq!(shop_ui.qty_popup.as_ref().unwrap().1.value_i16(), Some(5));
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(shop_ui.qty_popup.is_none(), "the amount (the whole stack) confirmed");
        assert_eq!(shop_ui.shop.basket.len(), 1);
        frame(&mut shop_ui, |_| {});
        assert_eq!(shop_ui.shop.selected_index, Some(1), "the pick is on the line now in its place");
        assert_eq!(shop_ui.detail_index(), Some(1), "and the details show it without another key");
    }

    /// sb (playtest: "I can't remove it from the basket"): the details of a basket line take it out, not add; a
    /// controller's A on the basket does the same; R3 on the basket shows that line's sheet
    #[test]
    fn a_basket_line_in_the_details_is_taken_out_not_added() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(100, vec![sell_line(2, 909, "Jellopy", 10), sell_line(3, 501, "Red Potion", 1)]);
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            ui_ctx.pad_labels = true;
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        // Whole stacks (the default): A puts the Jellopy in whole
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert_eq!(shop_ui.shop.basket.len(), 1);
        assert_eq!(shop_ui.shown_basket_line(), None, "the list's pick: Add to basket");
        frame(&mut shop_ui, |c| c.key_right = true);
        assert_eq!(shop_ui.focus, Focus::Basket);
        assert_eq!(shop_ui.detail_index(), Some(0));
        assert_eq!(shop_ui.shown_basket_line(), Some(0), "the basket's line: Take out");
        let events = frame(&mut shop_ui, |c| c.pressed_codes.push(KeyCode::KeyC));
        assert!(
            events.iter().any(|e| matches!(e, GameEvent::ShowItemInfoDirect { item } if item.item_id == 909)),
            "R3 on the basket: its line's sheet"
        );
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(shop_ui.shop.basket.is_empty(), "A took it out");
        assert_eq!(shop_ui.shop.sell_item_remaining(0), 10, "all ten back in the list");
        // a list line picked again: Add, not Take out
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.shown_basket_line(), None);
    }

    /// sb: a basket line taken out (or another line now in its place) no longer counts as the details' line
    #[test]
    fn the_details_basket_line_must_still_be_that_item() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(100, vec![sell_line(2, 909, "Jellopy", 10), sell_line(3, 501, "Red Potion", 1)]);
        shop_ui.shop.add_to_basket(0, 10);
        shop_ui.shop.add_to_basket(1, 1);
        shop_ui.detail = Some(0);
        shop_ui.detail_basket = Some(0);
        assert_eq!(shop_ui.shown_basket_line(), Some(0));
        shop_ui.shop.remove_from_basket(0, 10);
        assert_eq!(shop_ui.shown_basket_line(), None, "line 0 is the Red Potion now");
    }

    /// sb (the playtest soft-lock): every window the shop opens over itself is in its modal set, so none opens dead
    #[test]
    fn the_shop_counts_its_sheets_and_questions_as_its_own() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(100, vec![sell_line(2, 909, "Jellopy", 10)]);
        let mut state = StateCache::new();
        let mut ui_ctx = UiContext::new(1024.0, 768.0);
        let mut ui = test_frame(&mut ui_ctx, &mut state);
        shop_ui.setup_modal(&mut ui);
        assert!(ui.is_modal());
        for id in [
            INPUT_WIN_ID,
            OUTPUT_WIN_ID,
            ITEM_INFO_WINDOW_ID,
            CARD_INFO_WINDOW_ID,
            CARD_ILLUST_WINDOW_ID,
            crate::game::confirm_dialog::WINDOW_ID,
        ] {
            assert!(ui.modal_allows(id), "{id:?} is the shop's");
        }
        assert!(!ui.modal_allows(SKILL_WINDOW_ID), "another window is not");
    }

    #[test]
    fn taking_a_whole_stack_out_of_the_basket_moves_the_details_to_the_next_basket_line() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(
            100,
            vec![sell_line(2, 503, "Yellow Potion", 5), sell_line(3, 501, "Red Potion", 5), sell_line(4, 502, "Orange Potion", 5)],
        );
        for i in 0..3 {
            shop_ui.shop.add_to_basket(i, 5);
        }
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            ui_ctx.pad_labels = true;
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        shop_ui.focus = Focus::Basket;
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(shop_ui.detail_index(), Some(1), "the basket's second line (Red Potion) shown");
        // A on it: how many to take out (all 5); its OK answers it
        shop_ui.open_qty_popup(QtyTarget::RemoveFromBasket { basket_index: 1 }, "Red Potion");
        shop_ui.qty_popup.as_mut().unwrap().1.set_input_text("5");
        frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(shop_ui.qty_popup.is_none());
        assert_eq!(shop_ui.shop.basket.len(), 2, "Red Potion went back");
        frame(&mut shop_ui, |_| {});
        assert_eq!(shop_ui.detail_index(), Some(2), "the details show the basket line now under the pick (Orange Potion)");
    }

    #[test]
    fn keys_reach_the_footer_buttons() {
        let mut shop_ui = NpcShop::new();
        shop_ui
            .shop
            .open_buy(100, vec![buy_line(501, "Red Potion")]);
        shop_ui.shop.add_to_basket(0, 3);
        let mut state = StateCache::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut frame = |shop_ui: &mut NpcShop, keys: fn(&mut UiContext)| {
            let mut ui_ctx = UiContext::new(1024.0, 768.0);
            keys(&mut ui_ctx);
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };

        frame(&mut shop_ui, |c| c.key_right = true);
        assert_eq!(shop_ui.focus, Focus::Basket);
        frame(&mut shop_ui, |c| c.key_down = true);
        assert_eq!(
            shop_ui.focus,
            Focus::Buttons { cancel: false },
            "Down off the basket's end"
        );
        let events = frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestNpcShopBuy { items }] if items == &vec![(3, 501)]),
            "Enter on Buy buys, got {events:?}"
        );

        let mut shop_ui = NpcShop::new();
        shop_ui
            .shop
            .open_buy(100, vec![buy_line(501, "Red Potion")]);
        frame(&mut shop_ui, |c| c.key_right = true);
        frame(&mut shop_ui, |c| c.key_right = true);
        let events = frame(&mut shop_ui, |c| c.key_enter = true);
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestNpcShopClose]),
            "an empty basket: Right reaches Buy, Right again Cancel, got {events:?}"
        );
    }

    #[test]
    fn escape_closes_shop() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );

        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);

        assert!(shop_ui.wants_escape(&ctx));
        let events = shop_ui.on_escape(&mut ctx);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], GameEvent::RequestNpcShopClose));
        assert!(shop_ui.shop.is_open());
    }

    #[test]
    fn sell_qty_popup_defaults_to_remaining_stack() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(
            100,
            vec![ShopSellItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 3,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 16,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 25,
                overcharge_price: 25,
            }],
        );

        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        assert_eq!(shop_ui.qty_popup.as_ref().unwrap().1.value_i16(), Some(16));

        shop_ui.qty_popup = None;
        shop_ui.shop.add_to_basket(0, 6);
        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        assert_eq!(
            shop_ui.qty_popup.as_ref().unwrap().1.value_i16(),
            Some(10),
            "default must follow what is left after the basket"
        );

        shop_ui.qty_popup = None;
        shop_ui.shop.add_to_basket(0, 10);
        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        assert_eq!(shop_ui.qty_popup.as_ref().unwrap().1.value_str(), "");
    }

    #[test]
    fn basket_row_drag_or_double_click_asks_how_many_unless_drag_all() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_sell(
            100,
            vec![ShopSellItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 3,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 16,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 25,
                overcharge_price: 25,
            }],
        );
        shop_ui.shop.add_to_basket(0, 10);

        let mut state = StateCache::new();
        let frame = |state: &mut StateCache, shop_ui: &mut NpcShop, mx: f32, my: f32, down: bool| {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            ctx.mouse_down = down;
            let mut ui = test_frame(&mut ctx, state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.draw_drag_icon();
        };

        let (input_h, output_h) = shop_ui.window_heights();
        let basket_row = (
            100.0 + WIN_W + WIN_GAP + CONTAINER_PAD_LEFT + ICON_SIZE,
            100.0 + input_h - output_h + TITLE_H + CONTAINER_PAD_Y + ICON_SIZE / 2.0,
        );
        let list_row = (150.0, 100.0 + TITLE_H + CONTAINER_PAD_Y + ICON_SIZE / 2.0);
        let mut drag_basket_to_list = |state: &mut StateCache, shop_ui: &mut NpcShop| {
            frame(state, shop_ui, basket_row.0, basket_row.1, false);
            {
                let mut character = Character::new();
                let data = DataTable::new();
                let mut ctx = UiContext::new(800.0, 600.0);
                ctx.mouse_x = basket_row.0;
                ctx.mouse_y = basket_row.1;
                ctx.mouse_clicked = true;
                ctx.mouse_down = true;
                let mut ui = test_frame(&mut ctx, state);
                shop_ui.setup_modal(&mut ui);
                let z = ui.get_z_order();
                ui.compute_hovered_window(&z);
                shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
                ui.draw_drag_icon();
            }
            frame(state, shop_ui, list_row.0, list_row.1, true);
            frame(state, shop_ui, list_row.0, list_row.1, false);
        };

        shop_ui.drag_all = false;
        drag_basket_to_list(&mut state, &mut shop_ui);
        let (target, dialog) = shop_ui.qty_popup.as_mut().unwrap();
        assert_eq!(*target, QtyTarget::RemoveFromBasket { basket_index: 0 });
        assert_eq!(dialog.value_str(), "10");
        dialog.set_input_text("4");

        let mut ui_ctx = UiContext::new(800.0, 600.0);
        ui_ctx.key_enter = true;
        {
            let mut ui = test_frame(&mut ui_ctx, &mut state);
            shop_ui.build_quantity_popup(&mut ui);
        }
        assert!(shop_ui.qty_popup.is_none());
        assert_eq!(shop_ui.shop.basket_quantity(0), 6);

        shop_ui.drag_all = true;
        {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = basket_row.0;
            ctx.mouse_y = basket_row.1;
            ctx.mouse_clicked = true;
            ctx.mouse_double_clicked = true;
            ctx.mouse_down = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        }
        assert!(shop_ui.qty_popup.is_none());
        assert!(shop_ui.shop.basket.is_empty());
    }

    #[test]
    fn buy_qty_popup_starts_empty() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );

        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        assert_eq!(shop_ui.qty_popup.as_ref().unwrap().1.value_str(), "");
    }

    #[test]
    fn a_reopened_quantity_prompt_comes_back_on_top() {
        let mut shop_ui = NpcShop::new();
        let mut state = StateCache::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );
        // one frame; `raise` comes forward first, as a click on it would bring it
        let mut frame = |shop_ui: &mut NpcShop, raise: Option<WidgetId>| -> Vec<WidgetId> {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(1280.0, 800.0);
            let mut ui = test_frame(&mut ctx, &mut state);
            if let Some(id) = raise {
                ui.bring_to_front(id);
            }
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.get_z_order()
        };
        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        frame(&mut shop_ui, None);
        let prompt = shop_ui.qty_popup.as_ref().unwrap().1.win_id();
        shop_ui.qty_popup = None;
        frame(&mut shop_ui, Some(OUTPUT_WIN_ID));
        let z = frame(&mut shop_ui, None);
        let at = |id| z.iter().position(|&w| w == id);
        assert!(at(OUTPUT_WIN_ID) > at(prompt), "the basket rose over the old prompt: {z:?}");

        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");
        frame(&mut shop_ui, None);
        let z = frame(&mut shop_ui, None);
        assert_eq!(z.last(), Some(&prompt), "{z:?}");
    }

    #[test]
    fn escape_closes_qty_popup_first() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );
        shop_ui.open_qty_popup(QtyTarget::AddToBasket { item_index: 0 }, "Red Potion");

        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);

        let events = shop_ui.on_escape(&mut ctx);
        assert!(events.is_empty());
        assert!(shop_ui.qty_popup.is_none());
        assert!(shop_ui.shop.is_open());
    }

    #[test]
    fn closed_shop_returns_no_events() {
        let mut shop_ui = NpcShop::new();
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);

        let events = shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.is_empty());
    }

    #[test]
    fn shop_windows_claim_the_pointer_over_their_whole_body() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );

        let mut state = StateCache::new();
        // The client builds other windows before the shop, then the shop on top.
        let frame = |state: &mut StateCache, shop_ui: &mut NpcShop, mx: f32, my: f32| -> bool {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            let mut ui = test_frame(&mut ctx, state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            ui.window_at(MINIMAP_WINDOW_ID, 200.0, 200.0, 15.0, 600.0, 0.0);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.any_hovered
        };

        frame(&mut state, &mut shop_ui, 0.0, 0.0);

        let (input_h, output_h) = shop_ui.window_heights();
        // the basket sits beside the list, bottoms aligned
        let basket_y = 100.0 + input_h - output_h;
        assert!(
            frame(&mut state, &mut shop_ui, 150.0, 105.0),
            "title bar must not fall through to the world"
        );
        assert!(
            frame(&mut state, &mut shop_ui, 150.0, 100.0 + input_h - 5.0),
            "footer must not fall through to the world"
        );
        assert!(
            frame(&mut state, &mut shop_ui, 400.0, basket_y + 5.0),
            "basket window title bar must not fall through to the world"
        );
        assert!(
            !frame(&mut state, &mut shop_ui, 600.0, 500.0),
            "the world stays reachable outside the shop"
        );
    }

    #[test]
    fn a_barter_trades_through_its_own_request_and_stays_open() {
        use nostalre_game::event::{BarterCost, BarterItem};
        let mut shop_ui = NpcShop::new();
        let mut state = StateCache::new();
        let terms = BarterItem {
            item_id: 6224,
            item_type: 3,
            shop_index: 4,
            stock: None,
            zeny: 0,
            refine: 0,
            costs: vec![BarterCost {
                item_id: 984,
                refine: 0,
                amount: 3,
            }],
        };
        shop_ui
            .shop
            .apply_barter_list(9, false, vec![terms], &DataTable::new());
        shop_ui.shop.add_to_basket(0, 2);

        let mut frame = |mx: f32, my: f32, clicked: bool| -> Vec<GameEvent> {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(1280.0, 800.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            ctx.mouse_clicked = clicked;
            let mut ui = test_frame(&mut ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        frame(0.0, 0.0, false);
        // both windows five entries tall, side by side: buy is left of cancel in the basket's footer
        let (_, output_h) = shop_ui_heights_for_barter();
        let basket_x = 100.0 + BARTER_WIN_W + WIN_GAP;
        let buy = (
            basket_x + BARTER_WIN_W - 15.0 - FALLBACK_BTN_W - 5.0 - FALLBACK_BTN_W / 2.0,
            100.0 + output_h - FOOTER_H + 4.0 + FALLBACK_BTN_H / 2.0,
        );
        let events = frame(buy.0, buy.1, true);
        assert!(
            matches!(
                events.as_slice(),
                [GameEvent::RequestNpcBarterBuy { extended: false, items }]
                    if items.len() == 1 && items[0].shop_index == 4 && items[0].amount == 2
            ),
            "expected a barter trade, got {events:?}"
        );
        assert!(frame(buy.0, buy.1, true).is_empty(), "nothing left to trade twice");
    }

    #[test]
    fn a_required_item_names_itself_with_its_refine_on_hover() {
        use nostalre_game::event::{BarterCost, BarterItem};
        assert_eq!(cost_label("Blade", 4, 2), "+4 Blade x 2");
        assert_eq!(cost_label("Oridecon", 0, 3), "Oridecon x 3");

        let mut shop_ui = NpcShop::new();
        let mut state = StateCache::new();
        let terms = BarterItem {
            item_id: 6224,
            item_type: 3,
            shop_index: 0,
            stock: None,
            zeny: 0,
            refine: 0,
            costs: vec![BarterCost {
                item_id: 1108,
                refine: 4,
                amount: 1,
            }],
        };
        shop_ui
            .shop
            .apply_barter_list(9, true, vec![terms], &DataTable::new());
        let mut tooltips_at = |mx: f32, my: f32| -> usize {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(1280.0, 800.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            let mut ui = test_frame(&mut ctx, &mut state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.tooltip_draw_calls.len()
        };
        tooltips_at(0.0, 0.0);
        // the first entry's cost icon: second row of the list, from the window's default corner
        let cost = (
            100.0 + BARTER_COST_X + ICON_SIZE / 2.0,
            100.0 + TITLE_H + CONTAINER_PAD_Y + ICON_OFFSET_Y + ITEM_ROW_H + ICON_SIZE / 2.0,
        );
        assert!(tooltips_at(cost.0, cost.1) > 0, "hovering the cost names it");
        assert_eq!(tooltips_at(cost.0 + 200.0, cost.1), 0);
    }

    /// The barter windows' heights, from the layout alone
    fn shop_ui_heights_for_barter() -> (f32, f32) {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.kind = ShopKind::Barter { extended: false };
        shop_ui.window_heights()
    }

    #[test]
    fn action_button_works_with_another_window_raised_behind() {
        let mut shop_ui = NpcShop::new();
        let mut state = StateCache::new();

        let open_with_basket = |shop_ui: &mut NpcShop| {
            shop_ui.shop.open_buy(
                100,
                vec![ShopBuyItem {
                    item: Item {
                        grade: 0,
                        options: Default::default(),
                        index: 0,
                        item_id: 501,
                        item_type: ItemType::Healing,
                        count: 1,
                        is_identified: true,
                        is_damaged: false,
                        refining_level: 0,
                        slot: [0; 4],
                        location: 0,
                        wear_state: 0,
                        name: "Red Potion".into(),
                        resource_name: None,
                    },
                    price: 50,
                    discount_price: 50,
                }],
            );
            shop_ui.shop.add_to_basket(0, 1);
        };

        let frame = |state: &mut StateCache,
                     shop_ui: &mut NpcShop,
                     mx: f32,
                     my: f32,
                     clicked: bool|
         -> Vec<GameEvent> {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ctx = UiContext::new(800.0, 600.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            ctx.mouse_clicked = clicked;
            let mut ui = test_frame(&mut ctx, state);
            shop_ui.setup_modal(&mut ui);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            ui.window_at(SKILL_WINDOW_ID, 300.0, 300.0, 15.0, 500.0, 150.0);
            shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };

        open_with_basket(&mut shop_ui);
        frame(&mut state, &mut shop_ui, 0.0, 0.0, false);

        // the buy button, in the basket's footer (the basket's bottom meets the list's)
        let (input_h, output_h) = shop_ui.window_heights();
        let buy = (587.0, 100.0 + input_h - output_h + 105.0);

        shop_ui.close();
        frame(&mut state, &mut shop_ui, 750.0, 400.0, true);

        open_with_basket(&mut shop_ui);
        frame(&mut state, &mut shop_ui, 0.0, 0.0, false);

        let events = frame(&mut state, &mut shop_ui, buy.0, buy.1, true);
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestNpcShopBuy { .. }]),
            "expected a buy request, got {events:?}"
        );
        assert!(!shop_ui.shop.is_open());

        // a market buys through its own request and stays open for the answer
        open_with_basket(&mut shop_ui);
        shop_ui.shop.kind = ShopKind::Market;
        shop_ui.shop.stock = vec![Some(10)];
        frame(&mut state, &mut shop_ui, 0.0, 0.0, false);
        let events = frame(&mut state, &mut shop_ui, buy.0, buy.1, true);
        assert!(
            matches!(
                events.as_slice(),
                [GameEvent::RequestNpcMarketBuy { items }] if items == &[(1, 501)]
            ),
            "expected a market buy, got {events:?}"
        );
        assert!(shop_ui.shop.is_open());
        assert!(
            shop_ui.shop.basket.is_empty(),
            "emptied as the buy goes out"
        );
        assert!(
            frame(&mut state, &mut shop_ui, buy.0, buy.1, true).is_empty(),
            "a second click before the answer buys nothing"
        );
    }

    #[test]
    fn right_click_shop_item_shows_info() {
        let mut shop_ui = NpcShop::new();
        shop_ui.shop.open_buy(
            100,
            vec![ShopBuyItem {
                item: Item {
                    grade: 0,
                    options: Default::default(),
                    index: 0,
                    item_id: 501,
                    item_type: ItemType::Healing,
                    count: 1,
                    is_identified: true,
                    is_damaged: false,
                    refining_level: 0,
                    slot: [0; 4],
                    location: 0,
                    wear_state: 0,
                    name: "Red Potion".into(),
                    resource_name: None,
                },
                price: 50,
                discount_price: 50,
            }],
        );

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 150.0;
        ctx.mouse_y = 138.0;
        ctx.mouse_right_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);

        let events = shop_ui.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::ShowItemInfoDirect { item } if item.item_id == 501
        )));
    }
}
