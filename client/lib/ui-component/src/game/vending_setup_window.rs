use crate::helper::format::format_thousands;
use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::helper::window_chrome::{
    ITEMWIN_MID_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer,
    draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const VENDING_SETUP_WINDOW_ID: WidgetId = WidgetId(2300);
const OK_ID: WidgetId = WidgetId(2301);
const CANCEL_ID: WidgetId = WidgetId(2302);
const TITLE_INPUT_ID: WidgetId = WidgetId(2303);
const SCROLL_UP_ID: WidgetId = WidgetId(2304);
const SCROLL_DOWN_ID: WidgetId = WidgetId(2305);
const SCROLL_THUMB_ID: WidgetId = WidgetId(2306);
const RESET_ID: WidgetId = WidgetId(2307);
const PRICE_BASE_ID: u32 = 2320;
const ROW_DRAG_BASE_ID: u32 = 2340;

const OK_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_OK,
    hover: nostalre_resources::ui::BTN_OK_A,
    pressed: nostalre_resources::ui::BTN_OK_B,
};
const CANCEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};
const RESET_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::basic::seekparty::BTN_CLEAR_A,
    hover: nostalre_resources::ui::basic::seekparty::BTN_CLEAR_B,
    pressed: nostalre_resources::ui::basic::seekparty::BTN_CLEAR_C,
};
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;

pub const VENDING_AVAILABLE_WINDOW_ID: WidgetId = WidgetId(4900);
const AVAIL_SCROLL_UP_ID: WidgetId = WidgetId(4901);
const AVAIL_SCROLL_DOWN_ID: WidgetId = WidgetId(4902);
const AVAIL_SCROLL_THUMB_ID: WidgetId = WidgetId(4903);
const AVAIL_CELL_BASE_ID: u32 = 4920;
// pE (handheld): the glass shop setup's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8200);
const G_NAME_ID: WidgetId = WidgetId(8201);
const G_CART_SCROLL: (WidgetId, WidgetId) = (WidgetId(8202), WidgetId(8203));
const G_SHOP_SCROLL: (WidgetId, WidgetId) = (WidgetId(8204), WidgetId(8205));
const G_ACTION_BASE: u32 = 8206; // 8206..8208
const G_CART_ROW_BASE: u32 = 8210; // 8210..8229
const G_SHOP_ROW_BASE: u32 = 8230; // 8230..8249
const G_PRICE_BASE: u32 = 8250; // 8250..8269
const G_REMOVE_BASE: u32 = 8270; // 8270..8289
const G_ROWS_MAX: usize = 20;

// "Open a Shop" (staging list) layout.
const WIN_W: f32 = 440.0;
const TITLE_H: f32 = 17.0;
const ROW_H: f32 = 32.0;
const ICON_SIZE: f32 = 22.0;
const PAD: f32 = 6.0;
const NAME_ROW_H: f32 = 22.0;
const PRICE_LABEL_W: f32 = 42.0;
const PRICE_W: f32 = 96.0;
const FOOTER_H: f32 = 30.0;
const VISIBLE_ROWS: usize = 4;

// "Available items for Vending" grid layout.
const AVAIL_COLS: usize = 8;
const AVAIL_ROWS: usize = 4;
const CELL: f32 = 32.0;
const CELL_ICON: f32 = 24.0;
const CELL_PAD: f32 = 4.0;
const AVAIL_PAD: f32 = 8.0;

struct StagedItem {
    index: u16,
    amount: i16,
    icon: Option<String>,
}

struct SetupSlot {
    item: Option<StagedItem>,
    price: TextInput,
}

pub struct VendingSetupWindow {
    has_grf_textures: bool,
    open: bool,
    max_items: usize,
    slots: Vec<SetupSlot>,
    title: TextInput,
    scroll_offset: usize,
    avail_scroll_offset: usize,
    btn_size: (f32, f32),
    reset_size: (f32, f32),
    /// pE (handheld): the glass lists' first rows shown (the cart, the shop)
    glass_offset: [usize; 2],
}

impl Default for VendingSetupWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VendingSetupWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            open: false,
            max_items: 0,
            slots: Vec::new(),
            title: TextInput::new(35, false),
            scroll_offset: 0,
            avail_scroll_offset: 0,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            reset_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            glass_offset: [0; 2],
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self, max_items: usize) {
        self.max_items = max_items.max(1);
        self.slots = (0..self.max_items)
            .map(|_| SetupSlot {
                item: None,
                price: TextInput::new(13, false).with_numeric_only(true),
            })
            .collect();
        self.title.text.clear();
        self.scroll_offset = 0;
        self.avail_scroll_offset = 0;
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.slots.clear();
    }

    fn staged_indices(&self) -> Vec<u16> {
        self.slots
            .iter()
            .filter_map(|s| s.item.as_ref().map(|it| it.index))
            .collect()
    }

    fn place_item(&mut self, slot: usize, index: u16, amount: i16, icon: Option<String>) {
        if self.staged_indices().contains(&index) {
            return;
        }
        if let Some(s) = self.slots.get_mut(slot)
            && s.item.is_none()
        {
            s.item = Some(StagedItem {
                index,
                amount,
                icon,
            });
        }
    }

    fn remove_index(&mut self, index: u16) {
        if let Some(s) = self
            .slots
            .iter_mut()
            .find(|s| s.item.as_ref().is_some_and(|it| it.index == index))
        {
            s.item = None;
            s.price.text.clear();
        }
    }

    /// The open request, once the shop has a name and an item with a price. rAthena ignores a nameless one without
    /// a word and leaves the merchant stuck in its vending setup (no walking, no skills) until a relog
    fn open_request(&self) -> Option<GameEvent> {
        let items = self.collect_items();
        (!self.title.text.trim().is_empty() && !items.is_empty()).then(|| {
            GameEvent::RequestOpenStore {
                shop_name: self.title.text.clone(),
                items,
            }
        })
    }

    fn collect_items(&self) -> Vec<(i16, i16, i32)> {
        self.slots
            .iter()
            .filter_map(|s| {
                let item = s.item.as_ref()?;
                let price: i32 = s.price.text.replace(',', "").trim().parse().ok()?;
                (price > 0).then_some((item.index as i16, item.amount, price))
            })
            .collect()
    }

    pub fn build_available(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        // pE (handheld): the cart is listed in the glass sheet itself
        if crate::glass_sheet::glass_look() {
            return Vec::new();
        }
        let events = Vec::new();

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);

        let grid_w = AVAIL_COLS as f32 * CELL;
        let grid_h = AVAIL_ROWS as f32 * CELL;
        let win_w = AVAIL_PAD + grid_w + SCROLLBAR_W + AVAIL_PAD;
        let win_h = TITLE_H + AVAIL_PAD + grid_h + AVAIL_PAD;

        let win = ui.window_at(
            VENDING_AVAILABLE_WINDOW_ID,
            win_w,
            win_h,
            TITLE_H,
            560.0,
            70.0,
        );
        let (wx, wy) = (win.x, win.y);
        ui.interact(VENDING_AVAILABLE_WINDOW_ID, Rect::new(wx, wy, win_w, win_h));

        draw_titlebar(ui, wx, wy, win_w, TITLE_H, grf);
        ui.text(
            wx + 17.0,
            wy + TITLE_H - 3.0,
            "Available items for Vending",
            tc,
        );

        let body_y = wy + TITLE_H;
        draw_container(ui, wx, body_y, win_w, AVAIL_PAD + grid_h + AVAIL_PAD, grf);

        let staged = self.staged_indices();
        let available: Vec<(u16, i16, Option<String>, bool)> = character
            .cart
            .all_items()
            .iter()
            .filter(|it| !staged.contains(&it.index))
            .map(|it| (it.index, it.count, it.icon_path(), it.is_identified))
            .collect();

        let total_rows = available.len().div_ceil(AVAIL_COLS);
        let max_scroll = total_rows.saturating_sub(AVAIL_ROWS);
        if self.avail_scroll_offset > max_scroll {
            self.avail_scroll_offset = max_scroll;
        }

        let grid_x = wx + AVAIL_PAD;
        let grid_y = body_y + AVAIL_PAD;
        let start = self.avail_scroll_offset * AVAIL_COLS;
        let mut stage: Option<(u16, i16, Option<String>)> = None;

        for slot in 0..(AVAIL_COLS * AVAIL_ROWS) {
            let col = slot % AVAIL_COLS;
            let row = slot / AVAIL_COLS;
            let cx = grid_x + col as f32 * CELL;
            let cy = grid_y + row as f32 * CELL;
            let cell_rect = Rect::new(cx, cy, CELL, CELL);
            let resp = ui.interact(WidgetId(AVAIL_CELL_BASE_ID + slot as u32), cell_rect);

            if grf {
                let (v, i) = draw::quad_vertices(
                    cx + CELL_PAD,
                    cy + CELL_PAD,
                    CELL_ICON,
                    CELL_ICON,
                    [1.0; 4],
                );
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(ITEMWIN_MID_TEX.into()),
                });
            } else {
                crate::helper::fallback::slot_cell(
                    ui,
                    cx + CELL_PAD,
                    cy + CELL_PAD,
                    CELL_ICON,
                    CELL_ICON,
                );
            }

            let item_idx = start + slot;
            let Some((index, count, icon, identified)) = available.get(item_idx) else {
                continue;
            };
            if let Some(icon_path) = icon {
                let tint = if *identified {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [0.67, 0.67, 0.67, 1.0]
                };
                let (v, i) =
                    draw::quad_vertices(cx + CELL_PAD, cy + CELL_PAD, CELL_ICON, CELL_ICON, tint);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(icon_path.clone().into()),
                });
            }
            let count_str = count.to_string();
            let count_w = ui.atlas.measure_text(&count_str);
            ui.text(
                cx + CELL_ICON - count_w + 2.0,
                cy + CELL - 2.0,
                &count_str,
                [0.0, 0.0, 0.0, 1.0],
            );

            if resp.clicked() {
                ui.drag_source(
                    VENDING_AVAILABLE_WINDOW_ID,
                    *index as usize,
                    icon.clone(),
                    (CELL_ICON, CELL_ICON),
                );
            }
            // d46: a double tap (the controller's A-A) stages it in the first free line: no drag on a phone
            if resp.double_clicked() {
                stage = Some((*index, *count, icon.clone()));
            }
        }
        if let Some((index, count, icon)) = stage
            && let Some(free) = self.slots.iter().position(|s| s.item.is_none())
        {
            self.place_item(free, index, count, icon);
        }

        let grid_rect = Rect::new(grid_x, grid_y, grid_w, grid_h);
        if let Some((source_id, staged_index)) = ui.drop_zone(grid_rect)
            && source_id == VENDING_SETUP_WINDOW_ID
        {
            self.remove_index(staged_index as u16);
        }

        if total_rows > AVAIL_ROWS {
            let content_rect = Rect::new(wx, body_y, win_w, AVAIL_PAD + grid_h + AVAIL_PAD);
            self.avail_scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: AVAIL_SCROLL_UP_ID,
                    down: AVAIL_SCROLL_DOWN_ID,
                    thumb: AVAIL_SCROLL_THUMB_ID,
                },
                self.avail_scroll_offset,
                AVAIL_ROWS,
                max_scroll,
                content_rect,
                wx + win_w - SCROLLBAR_W - 1.0,
                body_y,
                AVAIL_PAD + grid_h + AVAIL_PAD,
            );
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl Window for VendingSetupWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(OK_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        if let Some((w, h)) = size_fn(RESET_BTN.normal) {
            self.reset_size = (w as f32, h as f32);
        }
    }
    fn window_size(&self) -> (f32, f32) {
        let list_h = VISIBLE_ROWS as f32 * ROW_H;
        (
            WIN_W,
            TITLE_H + PAD + NAME_ROW_H + PAD + list_h + PAD + FOOTER_H,
        )
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            ITEMWIN_MID_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
            RESET_BTN.normal,
            RESET_BTN.hover,
            RESET_BTN.pressed,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths
    }
}

impl InGameWindow for VendingSetupWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close();
        vec![GameEvent::RequestCancelVendingSetup]
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.open && crate::glass_sheet::glass_look() {
            return self.build_glass(ui, ctx);
        }
        let character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        let mut events = Vec::new();

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);
        let bg = if grf {
            TextInputBg::Gray
        } else {
            TextInputBg::Default
        };

        let max_scroll = self.max_items.saturating_sub(VISIBLE_ROWS);
        if self.scroll_offset > max_scroll {
            self.scroll_offset = max_scroll;
        }
        let list_h = VISIBLE_ROWS as f32 * ROW_H;
        let win_h = TITLE_H + PAD + NAME_ROW_H + PAD + list_h + PAD + FOOTER_H;

        let win = ui.window_at(VENDING_SETUP_WINDOW_ID, WIN_W, win_h, TITLE_H, 100.0, 70.0);
        let (dx, dy) = (win.x, win.y);
        ui.interact(VENDING_SETUP_WINDOW_ID, Rect::new(dx, dy, WIN_W, win_h));

        draw_titlebar(ui, dx, dy, WIN_W, TITLE_H, grf);
        ui.text(dx + 6.0, dy + TITLE_H - 3.0, "Open a Shop", tc);

        let body_y = dy + TITLE_H;
        let body_h = PAD + NAME_ROW_H + PAD + list_h + PAD;
        draw_container(ui, dx, body_y, WIN_W, body_h, grf);
        draw_footer(ui, dx, dy + win_h - FOOTER_H, WIN_W, FOOTER_H, grf);

        let name_y = body_y + PAD;
        ui.text(dx + PAD, name_y + NAME_ROW_H - 6.0, "Shop Name", tc);
        let name_rect = Rect::new(dx + PAD + 70.0, name_y, WIN_W - PAD * 2.0 - 70.0, 16.0);
        ui.text_input(TITLE_INPUT_ID, name_rect, &mut self.title, bg);
        if self.title.text.is_empty() {
            placeholder(ui, name_rect, "Enter a shop name");
        }

        let has_scroll = max_scroll > 0;
        let list_x = dx + PAD;
        let list_y = name_y + NAME_ROW_H + PAD;
        let list_w = WIN_W - PAD * 2.0 - if has_scroll { SCROLLBAR_W } else { 0.0 };

        let content_rect = Rect::new(list_x, list_y, WIN_W - PAD * 2.0, list_h);
        if has_scroll {
            self.scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: SCROLL_UP_ID,
                    down: SCROLL_DOWN_ID,
                    thumb: SCROLL_THUMB_ID,
                },
                self.scroll_offset,
                VISIBLE_ROWS,
                max_scroll,
                content_rect,
                dx + WIN_W - PAD - SCROLLBAR_W,
                list_y,
                list_h,
            );
        } else {
            self.scroll_offset = 0;
        }

        let mut unstage: Option<u16> = None;
        for vis in 0..VISIBLE_ROWS {
            let slot = self.scroll_offset + vis;
            if slot >= self.max_items {
                break;
            }
            let row_y = list_y + vis as f32 * ROW_H;

            // Item cell doubles as a drag handle: drag a staged item onto the
            // Available window to un-stage it.
            let icon_y = row_y + (ROW_H - ICON_SIZE) / 2.0;
            let cell_rect = Rect::new(list_x + 2.0, icon_y, ICON_SIZE, ICON_SIZE);
            if grf {
                let (v, i) =
                    draw::quad_vertices(cell_rect.x, cell_rect.y, ICON_SIZE, ICON_SIZE, [1.0; 4]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(ITEMWIN_MID_TEX.into()),
                });
            } else {
                crate::helper::fallback::slot_cell(
                    ui,
                    cell_rect.x,
                    cell_rect.y,
                    ICON_SIZE,
                    ICON_SIZE,
                );
            }

            let handle = ui.interact(WidgetId(ROW_DRAG_BASE_ID + vis as u32), cell_rect);
            if let Some(item) = self.slots[slot].item.as_ref() {
                if let Some(icon) = &item.icon {
                    let (v, i) = draw::quad_vertices(
                        cell_rect.x,
                        cell_rect.y,
                        ICON_SIZE,
                        ICON_SIZE,
                        [1.0; 4],
                    );
                    ui.draw_calls.push(DrawCall {
                        vertices: v.into(),
                        indices: i.into(),
                        texture: TextureRef::Named(icon.clone().into()),
                    });
                }
                let qty = item.amount.to_string();
                ui.text(
                    cell_rect.x,
                    cell_rect.y + ICON_SIZE - 1.0,
                    &qty,
                    [0.0, 0.0, 0.0, 1.0],
                );
                if handle.clicked() {
                    ui.drag_source(
                        VENDING_SETUP_WINDOW_ID,
                        item.index as usize,
                        item.icon.clone(),
                        (ICON_SIZE, ICON_SIZE),
                    );
                }
                // d46: a double tap takes it back off the list
                if handle.double_clicked() {
                    unstage = Some(item.index);
                }
            }

            let price_label_x = list_x + list_w - PRICE_W - PRICE_LABEL_W;
            ui.text(price_label_x, row_y + ROW_H - 12.0, "Price:", tc);
            let price_rect = Rect::new(
                list_x + list_w - PRICE_W,
                row_y + (ROW_H - 16.0) / 2.0,
                PRICE_W,
                16.0,
            );
            ui.text_input(
                WidgetId(PRICE_BASE_ID + vis as u32),
                price_rect,
                &mut self.slots[slot].price,
                bg,
            );
            reformat_price(&mut self.slots[slot].price);
            if self.slots[slot].price.text.is_empty() {
                placeholder(ui, price_rect, "0,000");
            }

            let row_rect = Rect::new(list_x, row_y, list_w, ROW_H);
            if let Some((source_id, cart_index)) = ui.drop_zone(row_rect)
                && source_id == VENDING_AVAILABLE_WINDOW_ID
                && let Some(cart_item) = character.cart.get_item(cart_index as u16)
            {
                self.place_item(
                    slot,
                    cart_item.index,
                    cart_item.count,
                    cart_item.icon_path(),
                );
            }
        }

        if let Some(index) = unstage {
            self.remove_index(index);
        }

        // Footer: Reset / OK / cancel on the right.
        let (btn_w, btn_h) = self.btn_size;
        let (reset_w, reset_h) = self.reset_size;
        let footer_y = dy + win_h - FOOTER_H;
        let btn_y = footer_y + (FOOTER_H - btn_h) / 2.0;
        let reset_y = footer_y + (FOOTER_H - reset_h) / 2.0;

        let mut bx = dx + WIN_W - PAD - btn_w;
        let cancel = ui
            .button(
                CANCEL_ID,
                Rect::new(bx, btn_y, btn_w, btn_h),
                &CANCEL_BTN,
                "cancel",
            )
            .clicked();
        bx -= btn_w + 4.0;
        let ok = ui
            .button(OK_ID, Rect::new(bx, btn_y, btn_w, btn_h), &OK_BTN, "OK")
            .clicked();
        bx -= reset_w + 4.0;
        let reset = ui
            .button(
                RESET_ID,
                Rect::new(bx, reset_y, reset_w, reset_h),
                &RESET_BTN,
                "Reset",
            )
            .clicked();

        if ok {
            if let Some(request) = self.open_request() {
                events.push(request);
                self.close();
            }
        } else if cancel {
            events.push(GameEvent::RequestCancelVendingSetup);
            self.close();
        } else if reset {
            self.open(self.max_items);
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl VendingSetupWindow {
    /// pE (handheld): the shop's setup as one glass sheet: the cart's items on the left (a tap puts one on sale,
    /// the whole stack), the shop on the right: its name, then each item on sale with its price as a field and
    /// Remove. Cancel, Reset, Open shop at the foot (open once named with a priced item). The same request
    /// (RequestOpenStore) as kRO's OK
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let character = &*ctx.character;
        let s = glass_sheet::open(ui, VENDING_SETUP_WINDOW_ID, "Open a Shop", (1100.0, 620.0));
        let c = s.content;
        let touch = s.touch;
        let lh = glass::line(ui, 1.0);
        // mC: upright (taller than wide) the two panes stack, the first over the second
        let (left, right) = if c.w < c.h * 1.1 {
            let top_h = ((c.h - glass_sheet::GAP) * 0.5).floor();
            (Rect::new(c.x, c.y, c.w, top_h), Rect::new(c.x, c.y + top_h + glass_sheet::GAP, c.w, c.h - top_h - glass_sheet::GAP))
        } else {
            let left_w = ((c.w - glass_sheet::GAP) * 0.42).floor();
            (Rect::new(c.x, c.y, left_w, c.h), Rect::new(c.x + left_w + glass_sheet::GAP, c.y, c.w - left_w - glass_sheet::GAP, c.h))
        };
        glass::face(ui, left, 14.0);
        glass::face(ui, right, 14.0);
        let row_h = touch.max(lh + 16.0).ceil();

        // the cart
        let staged = self.staged_indices();
        let cart: Vec<nostalre_game::item::Item> = character.cart.all_items().iter().filter(|i| !staged.contains(&i.index)).cloned().collect();
        let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "In your cart");
        let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
        let mut offset = self.glass_offset[0];
        let shown = glass_sheet::rows(ui, G_CART_SCROLL, G_CART_ROW_BASE, G_ROWS_MAX, area, row_h, &mut offset, cart.len(), None);
        self.glass_offset[0] = offset;
        let mut stage = None;
        for (i, r, tapped, _, info) in shown {
            let it = &cart[i];
            glass::row(ui, r, false);
            let ic = (r.h - 14.0).min(32.0).floor();
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), it.icon_path(), !it.is_identified);
            let name = glass::fit_bold(ui, &it.name, r.w - ic - 90.0, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
            glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, 1.0), &format!("× {}", it.count), glass::INK_SOFT, 1.0);
            if tapped {
                stage = Some((it.index, it.count, it.icon_path()));
            }
            if info {
                events.push(GameEvent::ShowItemInfoDirect { item: Box::new(it.clone()) });
            }
        }
        let full = self.slots.iter().all(|s| s.item.is_some());
        if let Some((index, count, icon)) = stage
            && let Some(free) = self.slots.iter().position(|s| s.item.is_none())
        {
            self.place_item(free, index, count, icon);
        }
        if cart.is_empty() {
            glass_sheet::empty(ui, area, if staged.is_empty() { "Cart is empty" } else { "All on sale" });
        }

        // the shop
        let px = right.x + 12.0;
        let pw = right.w - 24.0;
        glass::text_bold(ui, px, glass::baseline_in(ui, Rect::new(px, right.y + 10.0, 80.0, touch), 1.0), "Name", glass::INK_SOFT, 1.0);
        let label_w = (glass::measure_bold(ui, "Name", 1.0) + 16.0).ceil();
        glass::field(ui, G_NAME_ID, Rect::new(px + label_w, right.y + 10.0, pw - label_w, touch), &mut self.title);
        let y = right.y + 10.0 + touch + 12.0;
        let used = self.slots.iter().filter(|s| s.item.is_some()).count();
        let y = glass_sheet::caption(ui, px, y, &format!("On sale ({used} of {})", self.max_items));
        let area = Rect::new(right.x + 8.0, y, right.w - 16.0, right.y + right.h - 8.0 - y);
        let filled: Vec<usize> = (0..self.slots.len()).filter(|&k| self.slots[k].item.is_some()).collect();
        let mut offset = self.glass_offset[1];
        let shown = glass_sheet::rows(ui, G_SHOP_SCROLL, G_SHOP_ROW_BASE, G_ROWS_MAX, area, row_h, &mut offset, filled.len(), None);
        self.glass_offset[1] = offset;
        let mut remove = None;
        for (slot, (i, r, _, _, _)) in shown.into_iter().enumerate() {
            let k = filled[i];
            let (index, amount, icon) = {
                let it = self.slots[k].item.as_ref().unwrap();
                (it.index, it.amount, it.icon.clone())
            };
            glass::row(ui, r, false);
            let ic = (r.h - 14.0).min(32.0).floor();
            glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), icon, false);
            // mC: a narrow row (upright) gives the name its room: a smaller Remove and price
            let narrow = r.w < 520.0;
            let rw = if narrow { (touch * 1.6).floor() } else { (touch * 2.2).floor() };
            let pr_w = (r.w * if narrow { 0.26 } else { 0.34 }).floor();
            let price_r = Rect::new(r.x + r.w - rw - 10.0 - pr_w - 8.0, r.y + 2.0, pr_w, r.h - 4.0);
            let name = character.cart.get_item(index).map_or_else(|| format!("#{index}"), |it| it.name.clone());
            let name = glass::fit_bold(ui, &format!("{name} × {amount}"), price_r.x - r.x - ic - 30.0, 1.0);
            glass::text_bold(ui, r.x + ic + 20.0, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
            glass::field(ui, WidgetId(G_PRICE_BASE + slot as u32), price_r, &mut self.slots[k].price);
            reformat_price(&mut self.slots[k].price);
            if self.slots[k].price.text.is_empty() {
                glass::text(ui, price_r.x + 12.0, glass::baseline_in(ui, price_r, 0.9), "price z", glass::INK_FAINT, 0.9);
            }
            let rr = Rect::new(r.x + r.w - rw - 6.0, r.y + 2.0, rw, r.h - 4.0);
            let rs = glass::fit_scale(ui, "Remove", rw - 12.0, 0.9);
            if glass::button_scaled(ui, WidgetId(G_REMOVE_BASE + slot as u32), rr, "Remove", glass::Kind::Secondary, true, rs) {
                remove = Some(index);
            }
        }
        if let Some(index) = remove {
            self.remove_index(index);
        }
        if filled.is_empty() {
            glass_sheet::empty(ui, area, "Nothing on sale");
        }

        let request = self.open_request();
        let labels = [
            (WidgetId(G_ACTION_BASE), "Cancel", false, true),
            (WidgetId(G_ACTION_BASE + 1), "Reset", false, used > 0),
            (WidgetId(G_ACTION_BASE + 2), "Open shop", true, request.is_some()),
        ];
        let (tapped, start) = s.actions(ui, &labels);
        match tapped {
            Some(0) => {
                events.push(GameEvent::RequestCancelVendingSetup);
                self.close();
            }
            Some(1) => self.open(self.max_items),
            Some(2) => {
                if let Some(request) = request {
                    events.push(request);
                    self.close();
                }
            }
            _ => {}
        }
        let hint = if full {
            "The shop is full."
        } else if self.title.text.trim().is_empty() {
            "Name the shop, then price what it sells."
        } else {
            ""
        };
        s.hints(ui, start, &[(&[G::A], "Pick")], hint);
        if self.open && s.close(ui, G_CLOSE_ID) {
            events.push(GameEvent::RequestCancelVendingSetup);
            self.close();
        }
        events
    }
}

/// Grey text inside an empty field, saying what goes there
fn placeholder(ui: &mut UiFrame, field: Rect, text: &str) {
    ui.text(field.x + 4.0, field.y + 12.0, text, [0.5, 0.5, 0.5, 1.0]);
}

/// Rewrite a price field to comma-grouped digits (max 9 digits), keeping the cursor
/// at the end. Commas are stripped again when the price is parsed.
fn reformat_price(input: &mut TextInput) {
    let digits: String = input
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(9)
        .collect();
    let formatted = match digits.parse::<i64>() {
        Ok(n) => format_thousands(n),
        Err(_) => String::new(),
    };
    if input.text != formatted {
        input.cursor_pos = formatted.chars().count();
        input.text = formatted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_items_only_returns_priced_staged_slots() {
        let mut win = VendingSetupWindow::new();
        win.open(4);
        win.place_item(0, 10, 3, None);
        win.place_item(2, 11, 1, None);
        win.slots[0].price.text = "100".into();
        // slot 2 left unpriced → excluded; empty slots 1 and 3 → excluded
        let items = win.collect_items();
        assert_eq!(items, vec![(10, 3, 100)]);
    }

    #[test]
    fn place_item_ignores_duplicate_index_and_occupied_slot() {
        let mut win = VendingSetupWindow::new();
        win.open(4);
        win.place_item(0, 10, 3, None);
        win.place_item(1, 10, 3, None); // same item id already staged → ignored
        win.place_item(0, 11, 1, None); // slot 0 occupied → ignored
        assert_eq!(win.staged_indices(), vec![10]);
    }

    #[test]
    fn a_shop_opens_only_with_a_name_and_a_priced_item() {
        let mut win = VendingSetupWindow::new();
        win.open(2);
        win.place_item(0, 10, 1, None);
        win.slots[0].price.text = "100".into();
        assert!(
            win.open_request().is_none(),
            "no name: rAthena would ignore it"
        );
        win.title.text = "   ".into();
        assert!(win.open_request().is_none(), "a blank name is no name");
        win.title.text = "Shop".into();
        assert!(matches!(
            win.open_request(),
            Some(GameEvent::RequestOpenStore { shop_name, items }) if shop_name == "Shop" && items == [(10, 1, 100)]
        ));
        win.slots[0].price.text.clear();
        assert!(win.open_request().is_none(), "nothing priced");
    }
}
