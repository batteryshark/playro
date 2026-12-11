use super::input_dialog::{InputDialog, InputDialogConfig, InputDialogLayout, InputDialogResult};
use super::inventory_window::INV_WINDOW_ID;
use crate::helper::dialog_container::DialogContainer;
use crate::helper::window_chrome::{draw_container, draw_titlebar, text_color};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::char_name::CharNameCache;
use nostalre_game::data_table::DataTable;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::item::Item;
use nostalre_game::trade::{TRADE_MAX_SLOTS, TRADE_ZENY_INDEX};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const TRADE_WINDOW_ID: WidgetId = WidgetId(4100);
const LOCK_BTN_ID: WidgetId = WidgetId(4101);
const TRADE_BTN_ID: WidgetId = WidgetId(4102);
const CANCEL_BTN_ID: WidgetId = WidgetId(4103);
const ZENY_INPUT_ID: WidgetId = WidgetId(4105);
const MY_ROW_BASE: u32 = 4110;
const OTHER_ROW_BASE: u32 = 4120;
const NUM_DIALOG_BASE: u32 = 4130;
// mB (handheld): the glass trade's widgets
const G_CLOSE_ID: WidgetId = WidgetId(4140);
const G_TAB_BASE: u32 = 4141; // 4141 offers, 4142 bag (narrow sheets)
const G_SCROLLS: [(WidgetId, WidgetId); 3] =
    [(WidgetId(4143), WidgetId(4144)), (WidgetId(4145), WidgetId(4146)), (WidgetId(4147), WidgetId(4148))];
const G_ZENY_ID: WidgetId = WidgetId(4149);
const G_ACTION_BASE: u32 = 4150; // 4150..4152: Cancel, Lock, Trade
const G_STEP_BASE: u32 = 4153; // 4153..4156: -10 -1 +1 +10
const G_PICK_CANCEL_ID: WidgetId = WidgetId(4157);
const G_PICK_ALL_ID: WidgetId = WidgetId(4158);
const G_PICK_OK_ID: WidgetId = WidgetId(4159);
const G_ROW_BASE: [u32; 3] = [4160, 4172, 4182]; // the bag (12), yours (10), theirs (10)
const G_ROWS_MAX: [usize; 3] = [12, TRADE_MAX_SLOTS, TRADE_MAX_SLOTS];
/// mB: a sheet narrower than this shows the offers and the bag as two tabs (upright)
const G_WIDE: f32 = 860.0;

const BG_TEX: &str = nostalre_resources::ui::basic::EXCHANGE_BG2;
const BOX_TEX: &str = nostalre_resources::ui::basic::ITEMWIN_MID;

const LOCK_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_OK,
    hover: nostalre_resources::ui::BTN_OK_A,
    pressed: nostalre_resources::ui::BTN_OK_B,
};
const TRADE_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_EXCHANGE,
    hover: nostalre_resources::ui::BTN_EXCHANGE_A,
    pressed: nostalre_resources::ui::BTN_EXCHANGE_B,
};
const TRADE_BTN_DIS: &str = nostalre_resources::ui::BTN_EXCHANGE_DIS;
const LOCK_BTN_DIS: &str = nostalre_resources::ui::BTN_OK_DIS;
const CANCEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};

const WIN_W: f32 = 500.0;
const TITLE_H: f32 = 16.0;
const HEADER_H: f32 = 3.0;
const ROW_H: f32 = 28.0;
const ICON: f32 = 24.0;
const ZENY_H: f32 = 26.0;
const FOOTER_H: f32 = 30.0;
const COL_W: f32 = WIN_W / 2.0;
const BTN_W: f32 = 42.0;
const BTN_H: f32 = 20.0;
const NAME_MAX_CHARS: usize = 22;

const GREY: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
const LOCKED_BG: [f32; 4] = [0.78, 0.78, 0.78, 1.0];

fn encode_gid(gid: u32) -> String {
    const TABLE: &[u8; 10] = b"ROHUTNASEW";
    gid.to_string()
        .bytes()
        .map(|b| TABLE[(b - b'0') as usize] as char)
        .collect()
}

fn win_h() -> f32 {
    TITLE_H + HEADER_H + TRADE_MAX_SLOTS as f32 * ROW_H + ZENY_H + FOOTER_H
}

pub struct TradeWindow {
    pub has_grf_textures: bool,
    zeny_input: TextInput,
    container: DialogContainer,
    qty_dialog: Option<(u16, InputDialog)>,
    /// mB (handheld): the lists' first rows shown (the bag, yours, theirs)
    glass_offset: [usize; 3],
    /// mB: the narrow sheet's tab: the bag (true) or the two offers
    glass_bag_tab: bool,
    /// mB: the amount question for a stack from the bag: (index, how many, of how many)
    glass_picker: Option<(u16, i16, i16)>,
}

/// mB (handheld): where the glass trade's parts go in the sheet's content `c`
#[derive(Debug, Clone, Copy)]
pub(crate) struct GlassLayout {
    /// The tabs' strip (narrow sheets only)
    pub tabs: Option<Rect>,
    /// The bag, your offer, theirs; a part on the tab not shown is None
    pub bag: Option<Rect>,
    pub mine: Option<Rect>,
    pub theirs: Option<Rect>,
}

/// mB: wide (landscape): the bag | your offer | theirs; narrow (upright): tabs, then the two offers side by side
/// or the bag alone
pub(crate) fn glass_layout(c: Rect, touch: f32, bag_tab: bool) -> GlassLayout {
    let gap = crate::glass_sheet::GAP;
    if c.w >= G_WIDE {
        let bag_w = ((c.w - 2.0 * gap) * 0.36).floor();
        let col = ((c.w - 2.0 * gap - bag_w) / 2.0).floor();
        return GlassLayout {
            tabs: None,
            bag: Some(Rect::new(c.x, c.y, bag_w, c.h)),
            mine: Some(Rect::new(c.x + bag_w + gap, c.y, col, c.h)),
            theirs: Some(Rect::new(c.x + c.w - col, c.y, col, c.h)),
        };
    }
    let tabs = Rect::new(c.x, c.y, c.w, touch);
    let body = Rect::new(c.x, c.y + touch + gap, c.w, (c.h - touch - gap).max(touch));
    if bag_tab {
        return GlassLayout { tabs: Some(tabs), bag: Some(body), mine: None, theirs: None };
    }
    let col = ((body.w - gap) / 2.0).floor();
    GlassLayout {
        tabs: Some(tabs),
        bag: None,
        mine: Some(Rect::new(body.x, body.y, col, body.h)),
        theirs: Some(Rect::new(body.x + body.w - col, body.y, col, body.h)),
    }
}

/// mB: the bag's items that can go on the table: not worn, not offered already
pub(crate) fn offerable<'a>(bag: &'a [Item], trade: &nostalre_game::trade::TradeData) -> Vec<&'a Item> {
    bag.iter().filter(|i| !i.is_equipped() && i.count > 0 && !trade.has_my_index(i.index)).collect()
}

impl Default for TradeWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl TradeWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            zeny_input: TextInput::new(10, false).with_numeric_only(true),
            container: DialogContainer::new(),
            qty_dialog: None,
            glass_offset: [0; 3],
            glass_bag_tab: false,
            glass_picker: None,
        }
    }

    pub fn reset_input(&mut self) {
        self.zeny_input.text.clear();
        self.zeny_input.cursor_pos = 0;
        self.qty_dialog = None;
        self.glass_picker = None;
        self.glass_offset = [0; 3];
        self.glass_bag_tab = false;
    }

    pub fn glass_look() -> bool {
        crate::glass_sheet::glass_look()
    }

    /// The zeny typed (kept to what is carried), sent before the lock as kRO's OK does
    fn lock_events(&self, character: &mut nostalre_game::character::Character) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let amount: i64 = self
            .zeny_input
            .text
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        let capped = amount.min(character.inventory.zeny as i64).max(0);
        if capped > 0 {
            character.trade.set_pending_add(TRADE_ZENY_INDEX, capped as i32);
            events.push(GameEvent::RequestAddExchangeItem { index: TRADE_ZENY_INDEX, count: capped as i32 });
        }
        events.push(GameEvent::RequestConcludeExchange);
        events
    }

    /// mB (handheld): the trade as a glass sheet. Wide: your bag (what can go on the table; a tap offers it, a
    /// stack asks how many), your offer with the zeny you add, theirs, each with whether it is locked; narrow
    /// (upright): Offers / Bag tabs (LB / RB). Foot: Cancel, Lock (the zeny goes with it, as kRO's OK), Trade
    /// once both locked. A controller walks the rows and pills (A taps, R3 an item's information, B cancels).
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let character = &mut *ctx.character;
        let data = ctx.data;
        let mut events = Vec::new();
        let title = format!("Trade with {} (Lv {})", character.trade.partner_name(), character.trade.partner_level());
        let s = glass_sheet::open(ui, TRADE_WINDOW_ID, &title, (1100.0, 620.0));
        let touch = s.touch;
        let asking = self.glass_picker.is_some();
        let layout = glass_layout(s.content, touch, self.glass_bag_tab);
        if let Some(t) = layout.tabs {
            glass_sheet::offer_shoulder_tabs(ui, TRADE_WINDOW_ID);
            let tw = ((t.w - 10.0) / 2.0).min(260.0).floor();
            let offers = format!("Offers ({} · {})", character.trade.my_items().len(), character.trade.other_items().len());
            if !asking && glass::tab(ui, WidgetId(G_TAB_BASE), Rect::new(t.x, t.y, tw, t.h), &offers, !self.glass_bag_tab) {
                self.glass_bag_tab = false;
            }
            if !asking && glass::tab(ui, WidgetId(G_TAB_BASE + 1), Rect::new(t.x + tw + 10.0, t.y, tw, t.h), "Your bag", self.glass_bag_tab) {
                self.glass_bag_tab = true;
            }
            if !asking && glass_sheet::shoulder_step(ui, TRADE_WINDOW_ID) != 0 {
                self.glass_bag_tab = !self.glass_bag_tab;
            }
        }
        let my_locked = character.trade.my_locked();
        let other_locked = character.trade.other_locked();
        let lh = glass::line(ui, 1.0);
        let row_h = touch.max(lh + 16.0).ceil();
        let producers = &character.char_names;
        let mut info: Option<Item> = None;

        // the bag: what can still go on the table
        if let Some(r) = layout.bag {
            glass::face(ui, r, 14.0);
            let full = character.trade.my_slots_full();
            let caption = if my_locked {
                "Your bag · offer locked"
            } else if full {
                "Your bag · the table is full"
            } else {
                "Your bag"
            };
            let y = glass_sheet::caption(ui, r.x + 12.0, r.y + 10.0, caption);
            let area = Rect::new(r.x + 8.0, y, r.w - 16.0, r.y + r.h - 8.0 - y);
            let bag: Vec<Item> = offerable(character.inventory.all_items(), &character.trade).into_iter().cloned().collect();
            let mut offset = self.glass_offset[0];
            if asking {
                draw_rows(ui, data, producers, area, row_h, offset, &bag, true);
            } else {
                let shown = glass_sheet::rows(ui, G_SCROLLS[0], G_ROW_BASE[0], G_ROWS_MAX[0], area, row_h, &mut offset, bag.len(), None);
                let can = !my_locked && !full;
                for (i, rr, tapped, _, right) in shown {
                    let it = &bag[i];
                    glass::row(ui, rr, false);
                    item_line(ui, data, producers, rr, it, !can);
                    if right {
                        info = Some(it.clone());
                    } else if tapped && can {
                        if it.count > 1 {
                            self.glass_picker = Some((it.index, it.count, it.count));
                        } else {
                            character.trade.set_pending_add(it.index, 1);
                            events.push(GameEvent::RequestAddExchangeItem { index: it.index, count: 1 });
                        }
                    }
                }
            }
            self.glass_offset[0] = offset;
            if bag.is_empty() {
                glass_sheet::empty(ui, area, "Nothing to offer");
            }
        }

        // the two offers
        let partner = character.trade.partner_name().to_string();
        let sides = [
            (layout.mine, 1usize, "You offer".to_string(), my_locked, character.trade.my_items().to_vec(), character.trade.my_zeny()),
            (layout.theirs, 2usize, format!("{partner} offers"), other_locked, character.trade.other_items().to_vec(), character.trade.other_zeny()),
        ];
        for (rect, k, caption, locked, items, zeny) in sides {
            let Some(r) = rect else { continue };
            glass::face(ui, r, 14.0);
            let cy = r.y + 10.0;
            let y = glass_sheet::caption(ui, r.x + 12.0, cy, &caption);
            let (state, ink) = if locked { ("Locked", glass::GOLD) } else { ("Choosing…", glass::INK_FAINT) };
            glass::text_right(ui, r.x + r.w - 12.0, glass::baseline(ui, cy, 0.9), state, ink, 0.9);
            if locked {
                glass::push(ui, glass::rounded(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, 3.0), 1.5, glass::GOLD_LIGHT));
            }
            let zeny_h = touch;
            let area = Rect::new(r.x + 8.0, y, r.w - 16.0, (r.y + r.h - 8.0 - zeny_h - 10.0 - y).max(row_h));
            let mut offset = self.glass_offset[k];
            if asking {
                draw_rows(ui, data, producers, area, row_h, offset, &items, false);
            } else {
                let shown = glass_sheet::rows(ui, G_SCROLLS[k], G_ROW_BASE[k], G_ROWS_MAX[k], area, row_h, &mut offset, items.len(), None);
                for (i, rr, tapped, _, right) in shown {
                    glass::row(ui, rr, false);
                    item_line(ui, data, producers, rr, &items[i], false);
                    if right || tapped {
                        // a tap on what is on the table shows it (nothing comes back off in kRO's trade)
                        info = Some(items[i].clone());
                    }
                }
            }
            self.glass_offset[k] = offset;
            if items.is_empty() {
                glass_sheet::empty(ui, area, if k == 1 { "Nothing yet." } else { "Nothing yet." });
            }
            // the zeny line
            let zr = Rect::new(r.x + 8.0, r.y + r.h - 8.0 - zeny_h, r.w - 16.0, zeny_h);
            glass::coin(ui, Rect::new(zr.x + 6.0, zr.y + (zr.h - 22.0) / 2.0, 22.0, 22.0));
            let zx = zr.x + 36.0;
            if k == 1 && !locked && !asking {
                let fw = (zr.w - 36.0 - glass::measure(ui, "z", 1.0) - 12.0).min(260.0);
                glass::field(ui, G_ZENY_ID, Rect::new(zx, zr.y, fw, zr.h), &mut self.zeny_input);
                glass::text(ui, zx + fw + 6.0, glass::baseline_in(ui, zr, 1.0), "z", glass::INK_SOFT, 1.0);
                if self.zeny_input.text.is_empty() {
                    glass::text(ui, zx + 12.0, glass::baseline_in(ui, zr, 1.0), "Zeny to add", glass::INK_FAINT, 1.0);
                }
            } else {
                let z = format!("{} z", crate::helper::format::format_thousands(zeny));
                glass::text_bold(ui, zx, glass::baseline_in(ui, zr, glass::BODY), &z, glass::INK, glass::BODY);
            }
        }
        if let Some(item) = info {
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item) });
        }

        // the foot: Cancel, Lock, Trade
        let lock_label = if my_locked { "Locked" } else { "Lock offer" };
        let labels = [
            (WidgetId(G_ACTION_BASE), "Cancel", false, !asking),
            (WidgetId(G_ACTION_BASE + 1), lock_label, !character.trade.both_locked(), !asking && !my_locked),
            (WidgetId(G_ACTION_BASE + 2), "Trade", true, !asking && character.trade.both_locked()),
        ];
        let (tapped, start) = s.actions(ui, &labels);
        let mut cancel = false;
        match tapped {
            Some(0) => cancel = true,
            Some(1) => events.extend(self.lock_events(character)),
            Some(2) => events.push(GameEvent::RequestExecExchange),
            _ => {}
        }
        let hint = if character.trade.both_locked() {
            "Both locked: Trade to swap.".to_string()
        } else if my_locked {
            format!("Waiting for {partner} to lock.")
        } else if other_locked {
            format!("{partner} locked. Lock yours, then Trade.")
        } else {
            "Offer items and zeny, then Lock.".to_string()
        };
        let mut pad: Vec<(&[G], &str)> = vec![(&[G::A], "Pick"), (&[G::R3], "Info")];
        if layout.tabs.is_some() {
            pad.push((&[G::LB, G::RB], "Tabs"));
        }
        s.hints(ui, start, &pad, &hint);

        // asked this frame: the question shows from the next (the tap that asked is not one of its buttons)
        if let Some(p) = self.glass_picker.filter(|_| asking) {
            let name = character.inventory.get_item(p.0).map(|i| i.name.clone());
            match name {
                Some(name) => events.extend(self.build_picker(ui, s.rect, touch, &name, character)),
                None => self.glass_picker = None,
            }
        }

        if s.close(ui, G_CLOSE_ID) {
            cancel = true;
        }
        if cancel {
            events.push(GameEvent::RequestCancelExchange);
            character.trade.reset();
            self.reset_input();
        }
        events
    }

    /// mB: "Offer how many?" over the sheet: −10 −1 +1 +10, Cancel, All, Offer N (the storage's question)
    fn build_picker(&mut self, ui: &mut UiFrame, sheet: Rect, touch: f32, name: &str, character: &mut nostalre_game::character::Character) -> Vec<GameEvent> {
        use crate::glass;
        let mut events = Vec::new();
        let Some((index, count, max)) = self.glass_picker else { return events };
        let pad = 18.0;
        let bh = touch;
        let w = 600.0_f32.min(sheet.w - 24.0);
        let h = glass::header_height(ui) + pad + glass::line(ui, glass::BODY) + 12.0 + bh + pad + bh + pad;
        glass::push(ui, glass::rounded(sheet, 18.0, glass::rgba(10, 16, 34, 0.28)));
        let r = glass::centred(sheet.x + sheet.w / 2.0, sheet.y + sheet.h / 2.0, w, h.min(sheet.h - 12.0));
        let body = glass::sheet(ui, r, "Offer how many?");
        let name = glass::fit(ui, name, r.w - 2.0 * pad, glass::BODY);
        glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline(ui, body.y + pad, glass::BODY), &name, glass::INK, glass::BODY);
        let ry = body.y + pad + glass::line(ui, glass::BODY) + 12.0;
        let step_w = (bh * 1.3).floor();
        let mid_w = r.w - 2.0 * pad - 4.0 * step_w - 4.0 * 10.0;
        let mut x = r.x + pad;
        let mut step = 0i16;
        for (n, (label, by)) in [("-10", -10i16), ("-1", -1), ("+1", 1), ("+10", 10)].iter().enumerate() {
            if n == 2 {
                let mid = Rect::new(x, ry, mid_w, bh);
                glass::face(ui, mid, 12.0);
                glass::text_centered(ui, mid.x + mid.w / 2.0, glass::baseline_in(ui, mid, glass::TITLE), &format!("{count} of {max}"), glass::INK, glass::TITLE);
                x += mid_w + 10.0;
            }
            let sr = Rect::new(x, ry, step_w, bh);
            let enabled = if *by < 0 { count > 1 } else { count < max };
            if glass::button_enabled(ui, WidgetId(G_STEP_BASE + n as u32), sr, label, glass::Kind::Secondary, enabled) {
                step = *by;
            }
            x += step_w + 10.0;
        }
        let mut count = count;
        if step != 0 {
            count = count.saturating_add(step).clamp(1, max.max(1));
        }
        let by = r.y + r.h - pad - bh;
        let bw = ((r.w - 4.0 * pad) / 3.0).floor();
        let pad_mode = ui.ctx.pad_labels;
        let cancel = Rect::new(r.x + pad, by, bw, bh);
        let all = Rect::new(r.x + 2.0 * pad + bw, by, bw, bh);
        let ok = Rect::new(r.x + r.w - pad - bw, by, bw, bh);
        if glass::button(ui, G_PICK_CANCEL_ID, cancel, "Cancel", glass::Kind::Secondary) {
            self.glass_picker = None;
            return events;
        }
        if glass::button(ui, G_PICK_ALL_ID, all, "All", glass::Kind::Secondary) {
            count = max;
        }
        let ok_label = format!("Offer {count}");
        if glass::button(ui, G_PICK_OK_ID, ok, &ok_label, glass::Kind::Primary) {
            self.glass_picker = None;
            character.trade.set_pending_add(index, count as i32);
            events.push(GameEvent::RequestAddExchangeItem { index, count: count as i32 });
            return events;
        }
        let _ = pad_mode;
        self.glass_picker = Some((index, count, max));
        events
    }

    fn open_qty_dialog(&mut self, index: u16, max: i16, item_name: &str) {
        let mut dialog = InputDialog::new(
            InputDialogConfig {
                layout: InputDialogLayout::ItemCount {
                    item_name: item_name.to_string(),
                },
                escape_cancels: true,
                default_value: max.to_string(),
                max_len: 6,
                numeric_only: true,
                max_value: Some(max as i32),
            },
            WidgetId(NUM_DIALOG_BASE),
        );
        dialog.init_container(&self.container);
        self.qty_dialog = Some((index, dialog));
    }

    fn draw_item_column(
        &self,
        ui: &mut UiFrame,
        items: &[Item],
        col_x: f32,
        top_y: f32,
        row_base: u32,
        data: &DataTable,
        producers: &CharNameCache,
        grf: bool,
        tc: [f32; 4],
        locked: bool,
    ) -> Option<Item> {
        let mut info = None;
        let slot_count_table = data.item_slot_count.as_ref();
        let card_name_table = data.card_name.as_ref();
        if locked {
            let (v, i) = draw::quad_vertices(
                col_x + 2.0,
                top_y,
                COL_W - 4.0,
                TRADE_MAX_SLOTS as f32 * ROW_H,
                LOCKED_BG,
            );
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
        }
        for row in 0..TRADE_MAX_SLOTS {
            let ry = top_y + row as f32 * ROW_H;
            let icon_y = ry + (ROW_H - ICON) / 2.0;
            if !locked && grf {
                let (v, i) = draw::quad_vertices(col_x + 2.0, icon_y, ICON, ICON, [1.0; 4]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(BOX_TEX.into()),
                });
            } else if !locked {
                crate::helper::fallback::slot_cell(ui, col_x + 2.0, icon_y, ICON, ICON);
            }
            let Some(item) = items.get(row) else {
                continue;
            };
            let row_rect = Rect::new(col_x, ry, COL_W, ROW_H);
            let resp = ui.interact(WidgetId(row_base + row as u32), row_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            // d26: a right click (a held finger, a controller's R3) shows the item, comparing equipment
            if resp.right_clicked() {
                info = Some(item.clone());
            }
            if let Some(icon_path) = item.icon_path() {
                let (v, i) = draw::quad_vertices(col_x + 2.0, icon_y, ICON, ICON, [1.0; 4]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(icon_path.into()),
                });
            }
            let name =
                format_equipment_display_name(item, slot_count_table, card_name_table, producers);
            let short: String = name.chars().take(NAME_MAX_CHARS).collect();
            let name_color = if item.is_identified { tc } else { GREY };
            ui.text(
                col_x + ICON + 5.0,
                ry + ROW_H / 2.0 + 4.0,
                &short,
                name_color,
            );
            let cnt = item.count.to_string();
            let cw = ui.atlas.measure_text(&cnt);
            ui.text(
                col_x + 2.0 + ICON - cw + 2.0,
                icon_y + ICON - 2.0,
                &cnt,
                [0.0, 0.0, 0.0, 1.0],
            );
            if resp.hovered() {
                let tip = if item.count > 1 {
                    format!("{name} {} ea", item.count)
                } else {
                    name.clone()
                };
                ui.tooltip(col_x, ry - 4.0, &tip);
            }
        }
        info
    }
}

/// mB: one glass row's content: the icon on its tile, the name (with its slots and cards), the amount on the right
fn item_line(
    ui: &mut UiFrame,
    data: &DataTable,
    producers: &CharNameCache,
    r: Rect,
    item: &Item,
    dim: bool,
) {
    use crate::glass;
    let tile = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
    glass::tile(ui, tile, false);
    let size = 36.0_f32.min(tile.w - 6.0).floor();
    crate::glass_sheet::icon(ui, glass::centred_in(tile, size, size), item.icon_path().map(|p| p.to_string()), dim || !item.is_identified);
    let right = if item.count > 1 { format!("× {}", crate::helper::format::format_thousands(i64::from(item.count))) } else { String::new() };
    let right_w = glass::measure(ui, &right, 1.0);
    let right_x = r.x + r.w - 12.0 - right_w;
    let baseline = glass::baseline_in(ui, r, 1.0);
    glass::text(ui, right_x, baseline, &right, glass::INK_SOFT, 1.0);
    let name_x = tile.x + tile.w + 10.0;
    let name = format_equipment_display_name(item, data.item_slot_count.as_ref(), data.card_name.as_ref(), producers);
    let name = glass::fit(ui, &name, right_x - 10.0 - name_x, 1.0);
    let ink = if dim { glass::INK_FAINT } else if item.is_identified { glass::INK } else { glass::INK_SOFT };
    glass::text(ui, name_x, baseline, &name, ink, 1.0);
}

/// mB: the rows drawn without taking taps (under the amount question)
#[allow(clippy::too_many_arguments)]
fn draw_rows(ui: &mut UiFrame, data: &DataTable, producers: &CharNameCache, area: Rect, row_h: f32, offset: usize, items: &[Item], dim: bool) {
    use crate::glass;
    let fit = (((area.h + 6.0) / (row_h + 6.0)).floor() as usize).max(1);
    for (slot, it) in items.iter().skip(offset).take(fit).enumerate() {
        let r = Rect::new(area.x, area.y + slot as f32 * (row_h + 6.0), area.w, row_h);
        glass::row(ui, r, false);
        item_line(ui, data, producers, r, it, dim);
    }
}

fn draw_disabled(
    ui: &mut UiFrame,
    rect: Rect,
    tex: &'static str,
    label: &str,
    grf: bool,
    tc: [f32; 4],
) {
    if grf {
        let (v, i) = draw::quad_vertices(rect.x, rect.y, rect.w, rect.h, [1.0; 4]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::Named(tex.into()),
        });
    } else {
        crate::helper::fallback::cell(ui, rect.x, rect.y, rect.w, rect.h, false);
        let lw = ui.atlas.measure_text(label);
        ui.text(
            rect.x + (rect.w - lw) / 2.0,
            rect.y + rect.h / 2.0 + 4.0,
            label,
            tc,
        );
    }
}

impl Window for TradeWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
        self.container.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        self.container.set_texture_sizes(size_fn);
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, win_h())
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            BG_TEX,
            BOX_TEX,
            LOCK_BTN.normal,
            LOCK_BTN.hover,
            LOCK_BTN.pressed,
            LOCK_BTN_DIS,
            TRADE_BTN.normal,
            TRADE_BTN.hover,
            TRADE_BTN.pressed,
            TRADE_BTN_DIS,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
        ];
        paths.extend(InputDialog::grf_texture_paths());
        paths
    }
}

impl InGameWindow for TradeWindow {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.qty_dialog.is_some()
    }

    fn wants_escape(&self, ctx: &BuildCtx) -> bool {
        ctx.character.trade.is_active()
    }

    fn on_escape(&mut self, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.qty_dialog.is_some() || self.glass_picker.is_some() {
            self.qty_dialog = None;
            self.glass_picker = None;
            return Vec::new();
        }
        ctx.character.trade.reset();
        self.reset_input();
        vec![GameEvent::RequestCancelExchange]
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let character = &mut *ctx.character;
        let data = ctx.data;
        if !character.trade.is_active() {
            self.reset_input();
            return Vec::new();
        }
        if Self::glass_look() {
            return self.build_glass(ui, ctx);
        }
        let mut events = Vec::new();
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);

        if let Some((_, dialog)) = &self.qty_dialog {
            ui.set_modal(&[dialog.win_id()]);
        }

        let h = win_h();
        let win = ui.window_at(TRADE_WINDOW_ID, WIN_W, h, TITLE_H, 300.0, 100.0);
        let (x, y) = (win.x, win.y);
        ui.interact(TRADE_WINDOW_ID, Rect::new(x, y, WIN_W, h));

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        let title = format!(
            "Trade : {}  Lv{} ({})",
            character.trade.partner_name(),
            character.trade.partner_level(),
            encode_gid(character.trade.partner_aid())
        );
        ui.text(x + 15.0, y + TITLE_H - 4.0, &title, tc);

        let body_y = y + TITLE_H;
        let body_h = HEADER_H + TRADE_MAX_SLOTS as f32 * ROW_H + ZENY_H + FOOTER_H;
        if grf {
            let (v, i) = draw::quad_vertices(x, body_y, WIN_W, body_h, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(BG_TEX.into()),
            });
        } else {
            draw_container(ui, x, body_y, WIN_W, body_h, grf);
        }

        let right_x = x + COL_W;
        let my_locked = character.trade.my_locked();
        let other_locked = character.trade.other_locked();

        // --- Item columns ---
        let items_top = body_y + HEADER_H;
        let producers = &character.char_names;
        let my_items: Vec<Item> = character.trade.my_items().to_vec();
        let other_items: Vec<Item> = character.trade.other_items().to_vec();
        let mine = self.draw_item_column(
            ui,
            &my_items,
            x,
            items_top,
            MY_ROW_BASE,
            data,
            producers,
            grf,
            tc,
            my_locked,
        );
        let theirs = self.draw_item_column(
            ui,
            &other_items,
            right_x,
            items_top,
            OTHER_ROW_BASE,
            data,
            producers,
            grf,
            tc,
            other_locked,
        );
        if let Some(item) = mine.or(theirs) {
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item) });
        }

        // --- Add items from inventory onto my column (drop zone) ---
        let my_col_rect = Rect::new(x, items_top, COL_W, TRADE_MAX_SLOTS as f32 * ROW_H);
        if !my_locked
            && let Some((source_id, item_index)) = ui.drop_zone(my_col_rect)
            && source_id == INV_WINDOW_ID
        {
            let index = item_index as u16;
            if !character.trade.has_my_index(index)
                && !character.trade.my_slots_full()
                && let Some(it) = character.inventory.get_item(index)
            {
                let count = it.count;
                if count > 1 {
                    self.open_qty_dialog(index, count, &it.name);
                } else {
                    character.trade.set_pending_add(index, 1);
                    events.push(GameEvent::RequestAddExchangeItem { index, count: 1 });
                }
            }
        }

        // --- Zeny (last row of each column; committed on Lock) ---
        let zeny_y = items_top + (1 + TRADE_MAX_SLOTS) as f32 * ROW_H;
        let baseline = zeny_y - 2.0;
        if my_locked {
            let my_zeny_txt = format!("{}z", character.trade.my_zeny());
            let mw = ui.atlas.measure_text(&my_zeny_txt);
            ui.text(x + COL_W - 36.0 - mw, baseline, &my_zeny_txt, tc);
        } else {
            let input_rect = Rect::new(x + COL_W / 2.0 - 32.0, zeny_y + -18.0, COL_W / 2.0, 18.0);
            ui.text_input(
                ZENY_INPUT_ID,
                input_rect,
                &mut self.zeny_input,
                TextInputBg::Gray,
            );
        }
        let other_zeny_txt = format!("{}z", character.trade.other_zeny());
        let ow = ui.atlas.measure_text(&other_zeny_txt);
        ui.text(x + WIN_W - ow - 36.0, baseline, &other_zeny_txt, tc);

        // --- Footer buttons ---
        let footer_y = body_y + body_h - FOOTER_H;
        let by = footer_y + (FOOTER_H - BTN_H) / 2.0 + 2.0;
        let lock_rect = Rect::new(x + 6.0, by, BTN_W, BTN_H);
        if my_locked {
            draw_disabled(ui, lock_rect, LOCK_BTN_DIS, "Lock", grf, tc);
        } else if ui
            .button(LOCK_BTN_ID, lock_rect, &LOCK_BTN, "Lock")
            .clicked()
        {
            let amount: i64 = self
                .zeny_input
                .text
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0);
            let capped = amount.min(character.inventory.zeny as i64).max(0);
            if capped > 0 {
                character
                    .trade
                    .set_pending_add(TRADE_ZENY_INDEX, capped as i32);
                events.push(GameEvent::RequestAddExchangeItem {
                    index: TRADE_ZENY_INDEX,
                    count: capped as i32,
                });
            }
            events.push(GameEvent::RequestConcludeExchange);
        }

        let trade_rect = Rect::new(x + (WIN_W - BTN_W) / 2.0, by, BTN_W, BTN_H);
        if character.trade.both_locked() {
            if ui
                .button(TRADE_BTN_ID, trade_rect, &TRADE_BTN, "Trade")
                .clicked()
            {
                events.push(GameEvent::RequestExecExchange);
            }
        } else {
            draw_disabled(ui, trade_rect, TRADE_BTN_DIS, "Trade", grf, tc);
        }

        let cancel_rect = Rect::new(x + WIN_W - BTN_W - 6.0, by, BTN_W, BTN_H);
        let cancel = ui.button(CANCEL_BTN_ID, cancel_rect, &CANCEL_BTN, "Cancel");

        // --- Quantity dialog (modal) ---
        if let Some((index, dialog)) = &mut self.qty_dialog {
            match dialog.build(ui) {
                InputDialogResult::Submitted => {
                    let qty = dialog.value_i16().unwrap_or(0);
                    if qty > 0 {
                        let index = *index;
                        character.trade.set_pending_add(index, qty as i32);
                        events.push(GameEvent::RequestAddExchangeItem {
                            index,
                            count: qty as i32,
                        });
                    }
                    self.qty_dialog = None;
                }
                InputDialogResult::Cancel => self.qty_dialog = None,
                InputDialogResult::None => {}
            }
        }

        if cancel.clicked() {
            events.push(GameEvent::RequestCancelExchange);
            character.trade.reset();
            self.zeny_input.text.clear();
            self.zeny_input.cursor_pos = 0;
        }

        ui.has_grf_textures = prev_grf;
        events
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

    fn active_trade() -> Character {
        let mut c = Character::new();
        c.name = "Me".into();
        c.trade.begin("Bob".into(), 2000, 55, 60);
        c
    }

    #[test]
    fn lock_button_sends_conclude_then_cancel_resets() {
        let mut win = TradeWindow::new();
        let mut character = active_trade();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let footer_y = 100.0 + TITLE_H + HEADER_H + TRADE_MAX_SLOTS as f32 * ROW_H + ZENY_H;
        let by = footer_y + (FOOTER_H - BTN_H) / 2.0;

        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = 300.0 + 6.0 + BTN_W / 2.0;
        ctx.mouse_y = by + BTN_H / 2.0;
        ctx.mouse_clicked = true;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestConcludeExchange)),
            "lock must send conclude, got {events:?}"
        );

        // Cancel closes the window locally and notifies the server.
        let mut ctx = UiContext::new(1024.0, 768.0);
        ctx.mouse_x = 300.0 + WIN_W - BTN_W - 6.0 + BTN_W / 2.0;
        ctx.mouse_y = by + BTN_H / 2.0;
        ctx.mouse_clicked = true;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestCancelExchange)),
            "cancel must notify server, got {events:?}"
        );
        assert!(!character.trade.is_active());
    }

    // mB: the glass trade (handheld), built directly (the platform switch is global)

    fn bag_item(index: u16, item_id: u32, count: i16, name: &str) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Etc,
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

    /// A trade with Bob: 30 Jellopies and a Knife in the bag, a worn Hat; Bob offers an Apple x5 and 1,200 z
    fn glass_trade() -> Character {
        let mut c = active_trade();
        c.inventory.zeny = 5000;
        c.inventory.add_item(bag_item(2, 909, 30, "Jellopy"));
        c.inventory.add_item(bag_item(3, 1201, 1, "Knife"));
        let mut hat = bag_item(4, 2220, 1, "Hat");
        hat.wear_state = 256;
        hat.location = 256;
        c.inventory.add_item(hat);
        let mut apple = bag_item(0, 512, 5, "Apple");
        apple.index = 0;
        c.trade.add_other_item(apple);
        c.trade.set_other_zeny(1200);
        c
    }

    fn frame(win: &mut TradeWindow, c: &mut Character, state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut ctx = UiContext::new(size.0, size.1);
        ctx.pad_targets = true;
        ctx.points_per_unit = 1.0;
        if let Some((x, y)) = tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
        }
        let events = {
            let mut ui = test_frame(&mut ctx, state);
            win.build_glass(&mut ui, &mut crate::BuildCtx::test(c, &data))
        };
        nostalre_ui::frame::finish_pad_targets(state);
        events
    }

    fn centre_of(state: &StateCache, id: u32) -> (f32, f32) {
        let t = nostalre_ui::frame::pad_targets_of(state)
            .into_iter()
            .find(|t| t.id == id)
            .unwrap_or_else(|| panic!("no target {id}"));
        (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0)
    }

    fn ids(state: &StateCache) -> Vec<u32> {
        nostalre_ui::frame::pad_targets_of(state).into_iter().map(|t| t.id).collect()
    }

    const LANDSCAPE: (f32, f32) = (1311.0, 603.0);
    const UPRIGHT: (f32, f32) = (603.0, 655.0);

    #[test]
    fn glass_layout_three_columns_wide_two_tabs_narrow() {
        let wide = glass_layout(Rect::new(0.0, 0.0, 1068.0, 420.0), 66.0, false);
        let (b, m, t) = (wide.bag.unwrap(), wide.mine.unwrap(), wide.theirs.unwrap());
        assert!(wide.tabs.is_none());
        assert!(b.x + b.w < m.x && m.x + m.w < t.x && t.x + t.w <= 1068.0 + 0.5, "{b:?} {m:?} {t:?}");
        assert!(m.w >= 300.0 && b.w >= 360.0);
        let offers = glass_layout(Rect::new(0.0, 0.0, 540.0, 420.0), 66.0, false);
        assert!(offers.tabs.is_some() && offers.bag.is_none());
        let (m, t) = (offers.mine.unwrap(), offers.theirs.unwrap());
        assert!(m.w >= 250.0 && m.x + m.w < t.x && m.y >= 66.0);
        let bag = glass_layout(Rect::new(0.0, 0.0, 540.0, 420.0), 66.0, true);
        assert!(bag.bag.is_some_and(|r| r.w == 540.0) && bag.mine.is_none() && bag.theirs.is_none());
    }

    #[test]
    fn only_unworn_items_not_on_the_table_are_offerable() {
        let mut c = glass_trade();
        let names = |c: &Character| offerable(c.inventory.all_items(), &c.trade).iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&c), vec!["Jellopy", "Knife"]);
        let knife = c.inventory.get_item(3).cloned().unwrap();
        c.trade.add_my_item(knife);
        assert_eq!(names(&c), vec!["Jellopy"]);
    }

    #[test]
    fn a_tap_offers_a_single_item_and_asks_how_many_of_a_stack() {
        for size in [LANDSCAPE, UPRIGHT] {
            let mut win = TradeWindow::new();
            let mut c = glass_trade();
            let mut state = StateCache::new();
            frame(&mut win, &mut c, &mut state, size, None);
            if size == UPRIGHT {
                // the offers first; the bag behind its tab
                assert!(!ids(&state).contains(&G_ROW_BASE[0]));
                let at = centre_of(&state, G_TAB_BASE + 1);
                frame(&mut win, &mut c, &mut state, size, Some(at));
                frame(&mut win, &mut c, &mut state, size, None);
            }
            // the Knife (second row): offered at once
            let at = centre_of(&state, G_ROW_BASE[0] + 1);
            let events = frame(&mut win, &mut c, &mut state, size, Some(at));
            assert!(matches!(events.as_slice(), [GameEvent::RequestAddExchangeItem { index: 3, count: 1 }]), "{events:?}");
            // the Jellopies: how many? +1 x... All, then Offer 30
            let at = centre_of(&state, G_ROW_BASE[0]);
            assert!(frame(&mut win, &mut c, &mut state, size, Some(at)).is_empty());
            assert_eq!(win.glass_picker, Some((2, 30, 30)), "the asking tap is not a step");
            frame(&mut win, &mut c, &mut state, size, None);
            assert!(!ids(&state).contains(&G_ROW_BASE[0]), "the rows wait under the question");
            let at = centre_of(&state, G_STEP_BASE);
            frame(&mut win, &mut c, &mut state, size, Some(at));
            assert_eq!(win.glass_picker, Some((2, 20, 30)));
            let at = centre_of(&state, G_PICK_OK_ID.0);
            let events = frame(&mut win, &mut c, &mut state, size, Some(at));
            assert!(matches!(events.as_slice(), [GameEvent::RequestAddExchangeItem { index: 2, count: 20 }]), "{events:?}");
            assert!(win.glass_picker.is_none());
        }
    }

    #[test]
    fn escape_closes_the_question_before_the_trade() {
        let mut win = TradeWindow::new();
        let mut c = glass_trade();
        win.glass_picker = Some((2, 30, 30));
        let data = DataTable::new();
        assert!(win.on_escape(&mut crate::BuildCtx::test(&mut c, &data)).is_empty());
        assert!(win.glass_picker.is_none() && c.trade.is_active());
        let events = win.on_escape(&mut crate::BuildCtx::test(&mut c, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestCancelExchange]));
        assert!(!c.trade.is_active());
    }

    #[test]
    fn lock_sends_the_zeny_then_trade_waits_for_both() {
        let mut win = TradeWindow::new();
        let mut c = glass_trade();
        let mut state = StateCache::new();
        frame(&mut win, &mut c, &mut state, LANDSCAPE, None);
        assert!(ids(&state).contains(&G_ZENY_ID.0), "the zeny field while unlocked");
        win.zeny_input.text = "9000".into();
        let trade = centre_of(&state, G_ACTION_BASE + 2);
        assert!(frame(&mut win, &mut c, &mut state, LANDSCAPE, Some(trade)).is_empty(), "Trade waits for both locks");
        let at = centre_of(&state, G_ACTION_BASE + 1);
        let events = frame(&mut win, &mut c, &mut state, LANDSCAPE, Some(at));
        // kept to the 5,000 carried
        assert!(
            matches!(events.as_slice(), [GameEvent::RequestAddExchangeItem { index: TRADE_ZENY_INDEX, count: 5000 }, GameEvent::RequestConcludeExchange]),
            "{events:?}"
        );
        c.trade.lock(nostalre_game::trade::CONCLUDE_ME);
        c.trade.lock(nostalre_game::trade::CONCLUDE_OTHER);
        frame(&mut win, &mut c, &mut state, LANDSCAPE, None);
        assert!(!ids(&state).contains(&G_ZENY_ID.0), "no field once locked");
        let events = frame(&mut win, &mut c, &mut state, LANDSCAPE, Some(trade));
        assert!(matches!(events.as_slice(), [GameEvent::RequestExecExchange]), "{events:?}");
    }

    #[test]
    fn cancel_and_the_close_end_the_trade() {
        let mut win = TradeWindow::new();
        let mut c = glass_trade();
        let mut state = StateCache::new();
        frame(&mut win, &mut c, &mut state, LANDSCAPE, None);
        let at = centre_of(&state, G_ACTION_BASE);
        let events = frame(&mut win, &mut c, &mut state, LANDSCAPE, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::RequestCancelExchange]), "{events:?}");
        assert!(!c.trade.is_active());
        let mut c = glass_trade();
        frame(&mut win, &mut c, &mut state, LANDSCAPE, None);
        let at = centre_of(&state, G_CLOSE_ID.0);
        let events = frame(&mut win, &mut c, &mut state, LANDSCAPE, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::RequestCancelExchange]), "{events:?}");
    }

    #[test]
    fn every_glass_target_is_a_touch_tall() {
        for size in [LANDSCAPE, UPRIGHT] {
            let mut win = TradeWindow::new();
            let mut c = glass_trade();
            let mut state = StateCache::new();
            frame(&mut win, &mut c, &mut state, size, None);
            for t in nostalre_ui::frame::pad_targets_of(&state) {
                assert!(t.rect.w >= 44.0 && t.rect.h >= 44.0, "{size:?}: target {} is {:?}", t.id, t.rect);
                assert!(t.rect.x >= 0.0 && t.rect.y >= 0.0 && t.rect.x + t.rect.w <= size.0 && t.rect.y + t.rect.h <= size.1, "{size:?}: {} off screen {:?}", t.id, t.rect);
            }
        }
    }


    #[test]
    fn upright_the_shoulders_turn_offers_and_bag() {
        use nostalre_ui::context::PhysicalKeyCode as K;
        let mut win = TradeWindow::new();
        let mut c = glass_trade();
        let mut state = StateCache::new();
        let data = DataTable::new();
        for (key, bag) in [(K::BracketRight, true), (K::BracketLeft, false)] {
            let mut ctx = UiContext::new(UPRIGHT.0, UPRIGHT.1);
            ctx.points_per_unit = 1.0;
            ctx.pressed_codes.push(key);
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build_glass(&mut ui, &mut crate::BuildCtx::test(&mut c, &data));
            assert_eq!(win.glass_bag_tab, bag, "{key:?}");
        }
    }

}
