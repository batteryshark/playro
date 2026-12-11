use crate::helper::dialog_container::DialogContainer;
use crate::helper::scrollbar::{self, ScrollbarIds};
use crate::helper::window_chrome::{draw_sys_button, draw_titlebar, text_color};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::char_name::CharNameCache;
use nostalre_game::data_table::DataTable;
use nostalre_game::display_name::{
    format_equipment_display_name, format_equipment_display_name_colored,
};
use nostalre_game::event::GameEvent;
use nostalre_game::item::Item;
use nostalre_ui::draw::{self, DrawCall, TextureRef, strip_color_codes, word_wrap};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

pub const ITEM_INFO_WINDOW_ID: WidgetId = WidgetId(1000);
const CLOSE_BTN_ID: WidgetId = WidgetId(1001);
const SCROLL_UP_ID: WidgetId = WidgetId(1002);
const SCROLL_DOWN_ID: WidgetId = WidgetId(1003);
const SCROLL_THUMB_ID: WidgetId = WidgetId(1004);
const CARD_SLOT_BASE_ID: u32 = 1005;
pub const CARD_INFO_WINDOW_ID: WidgetId = WidgetId(1010);
const CARD_INFO_CLOSE_ID: WidgetId = WidgetId(1011);
const CARD_INFO_SCROLL_UP_ID: WidgetId = WidgetId(1012);
const CARD_INFO_SCROLL_DOWN_ID: WidgetId = WidgetId(1013);
const CARD_INFO_SCROLL_THUMB_ID: WidgetId = WidgetId(1014);
const VIEW_BTN_ID: WidgetId = WidgetId(1015);
const CARD_INFO_VIEW_BTN_ID: WidgetId = WidgetId(1016);
const READ_BTN_ID: WidgetId = WidgetId(1017);
pub const CARD_ILLUST_WINDOW_ID: WidgetId = WidgetId(1020);
const CARD_ILLUST_CLOSE_ID: WidgetId = WidgetId(1021);
/// s111: the touch sheets' pictures, and the whole-card view's backdrop (a tap anywhere closes it)
const ART_ID: WidgetId = WidgetId(1022);
const CARD_ART_ID: WidgetId = WidgetId(1023);
const ILLUST_BACKDROP_ID: WidgetId = WidgetId(1024);
/// jx: "Where it drops" on the item's sheet and the card's
const DROPS_BTN_ID: WidgetId = WidgetId(1025);
const CARD_DROPS_BTN_ID: WidgetId = WidgetId(1026);
/// ig: a bag item's sheet actions, 1030 to 1033
const SHEET_ACTION_BASE_ID: u32 = 1030;

const COLLECTION_X: f32 = 10.0;
const COLLECTION_Y: f32 = 11.0;
const COLLECTION_W: f32 = 75.0;
const COLLECTION_H: f32 = 100.0;
const TITLE_X: f32 = 90.0;
const TITLE_Y: f32 = 9.0;
const TITLE_W: f32 = 174.0;
const DESC_X: f32 = 90.0;
const DESC_Y: f32 = 25.0;
const DESC_W: f32 = 170.0;
const TEXT_LINE_H: f32 = 16.0;
const CARD_SECTION_H: f32 = 30.0;
const CARD_ICON_SIZE: f32 = 24.0;
const CLOSE_SIZE: f32 = 11.0;
const FALLBACK_WIN_W: f32 = 280.0;
const FALLBACK_WIN_H: f32 = 120.0;

const TITLE_H_ILLUS: f32 = 17.0;

const COLLECTION_BG_TEX: &str = nostalre_resources::ui::basic::COLLECTION_BG;
const EMPTY_SLOT_TEX: &str = nostalre_resources::ui::EMPTY_CARD_SLOT;
const DISABLED_SLOT_TEX: &str = nostalre_resources::ui::basic::COPARISON_DISABLE_CARD_SLOT;
const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;

const VIEW_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_VIEW,
    hover: nostalre_resources::ui::BTN_VIEW_B,
    pressed: nostalre_resources::ui::BTN_VIEW_A,
};
const VIEW_BTN_W: f32 = 42.0;
const VIEW_BTN_H: f32 = 20.0;
const VIEW_SECTION_H: f32 = 28.0;
const ILLUST_TITLEBAR_H: f32 = 17.0;
const ILLUST_FALLBACK_W: f32 = 306.0;
const ILLUST_FALLBACK_H: f32 = 428.0;

const SLOT_EMPTY: u32 = 0xFFFF;

struct ItemInfoData {
    item_id: u32,
    name: String,
    /// Not redundant: the producer segment is recomposed from it every frame,
    /// since the name only arrives after the window is already open.
    source: Option<Item>,
    collection_path: Option<String>,
    /// s111: a card's illustration (cardbmp) and the item's icon: the picture's first choice and its fallback
    illust_path: Option<String>,
    icon_path: Option<String>,
    is_damaged: bool,
    is_equipment: bool,
    is_card: bool,
    is_book: bool,
    description_lines: Vec<String>,
    slot: [u32; 4],
    slot_count: u8,
    card_icon_paths: [Option<String>; 4],
    /// st: the item's equipment sets as lines (worn pieces lit), and what they were worked out from
    sets: Vec<(String, crate::item_sets::Tint)>,
    sets_key: Option<Vec<(usize, usize)>>,
}

impl ItemInfoData {
    /// st: the sets worked out again with `worn`; whether their lines changed (the text is wrapped again)
    fn refresh_sets(&mut self, data: &DataTable, worn: &[u32]) -> bool {
        if !self.is_equipment && !self.is_card {
            return false;
        }
        let sets = crate::item_sets::sets(data, self.item_id, worn);
        let key = crate::item_sets::key(&sets);
        if self.sets_key.as_ref() == Some(&key) {
            return false;
        }
        self.sets_key = Some(key);
        self.sets = crate::item_sets::lines(&sets);
        true
    }

    /// The description, the sets after it in kRO's colour codes (the desktop window)
    fn full_text(&self) -> String {
        let mut t = self.description_lines.join("\n");
        for (l, tint) in &self.sets {
            t.push('\n');
            if !l.is_empty() {
                t.push_str(tint.code());
                t.push_str(l);
                t.push_str("^000000");
            }
        }
        t
    }
}

struct CardIllustration {
    item_id: u32,
    name: String,
    texture_path: String,
}

pub struct ItemInfoWindow {
    pub has_grf_textures: bool,
    /// Deviation, opt-in: the original game draws the name on one line and lets
    /// it run past the right edge of the window.
    pub wrap_title: bool,
    item: Option<ItemInfoData>,
    wrapped_lines: Vec<String>,
    /// st: the glass sheet's lines with their colours (the description, the sets)
    touch_lines: Vec<(String, [f32; 4])>,
    card_touch_lines: Vec<(String, [f32; 4])>,
    scroll_offset: usize,
    bg_size: (f32, f32),
    card_section_container: DialogContainer,
    card_info: Option<ItemInfoData>,
    card_wrapped_lines: Vec<String>,
    card_scroll_offset: usize,
    card_illustration: Option<CardIllustration>,
    /// iOS: a sheet just shown, to raise over the windows (the menu) once
    raise: bool,
    /// ig: a bag item's sheet (a long press in Items) carries its actions along its foot
    actions: Option<SheetActions>,
}

/// ig: the actions a bag item's sheet offers: the main one's label (Use, Equip, Take off, Insert, Identify...), To
/// bar and Drop when they apply. A tap sends `GameEvent::ItemSheetAction` (0 main, 1 to bar, 2 drop) for Items to do
/// as its own keys (the drop question, the bar picker, activate) and closes the sheet
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetActions {
    pub primary: String,
    pub to_bar: bool,
    pub drop: bool,
}

impl SheetActions {
    /// The buttons: (label, action code, primary)
    fn buttons(&self) -> Vec<(String, u8, bool)> {
        let mut b = vec![(self.primary.clone(), 0, true)];
        if self.to_bar {
            b.push(("To bar".into(), 1, false));
        }
        if self.drop {
            b.push(("Drop".into(), 2, false));
        }
        b
    }
}

impl Default for ItemInfoWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemInfoWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            wrap_title: false,
            item: None,
            wrapped_lines: Vec::new(),
            touch_lines: Vec::new(),
            card_touch_lines: Vec::new(),
            scroll_offset: 0,
            bg_size: (FALLBACK_WIN_W, FALLBACK_WIN_H),
            card_section_container: DialogContainer::new(),
            card_info: None,
            card_wrapped_lines: Vec::new(),
            card_scroll_offset: 0,
            card_illustration: None,
            raise: false,
            actions: None,
        }
    }

    pub fn show(
        &mut self,
        item: &Item,
        data: &DataTable,
        producers: &CharNameCache,
        is_book: bool,
    ) {
        if let Some(current) = &self.item
            && current.item_id == item.item_id
        {
            self.close();
            return;
        }

        // pB2 (TODO 28): a generated description where the client's says nothing ("...")
        let description_lines = crate::item_text::description_lines(data, item.item_id, item.is_identified, item.item_type);

        let slot_count = if item.producer_char_id().is_some() {
            0
        } else {
            data.item_slot_count
                .as_ref()
                .map(|table| table.get_slot_count(item.item_id))
                .unwrap_or(0)
        };

        let collection_path = item
            .resource_name
            .as_ref()
            .map(|name| nostalre_resources::ui::collection::named(name));

        let mut card_icon_paths: [Option<String>; 4] = [None, None, None, None];
        if item.is_equipment() && item.producer_char_id().is_none() {
            for i in 0..4usize {
                let card_id = item.slot[i];
                if card_id != 0 && card_id != SLOT_EMPTY {
                    card_icon_paths[i] = data
                        .item_resource
                        .as_ref()
                        .and_then(|table| table.item_icon_path(card_id));
                }
            }
        }

        self.item = Some(ItemInfoData {
            item_id: item.item_id,
            name: format_equipment_display_name(
                item,
                data.item_slot_count.as_ref(),
                data.card_name.as_ref(),
                producers,
            ),
            source: Some(item.clone()),
            collection_path,
            illust_path: item
                .is_card()
                .then(|| data.card_illustration.as_ref().and_then(|t| t.illustration_path(item.item_id)))
                .flatten(),
            icon_path: item.icon_path(),
            is_damaged: item.is_damaged,
            is_equipment: item.is_equipment(),
            is_card: item.is_card(),
            is_book,
            description_lines,
            slot: item.slot,
            slot_count,
            card_icon_paths,
            sets: Vec::new(),
            sets_key: None,
        });
        self.wrapped_lines.clear();
        self.touch_lines.clear();
        self.scroll_offset = 0;
        self.raise = true;
        self.actions = None;
    }

    /// ig: a bag item's sheet with its actions along its foot (a long press in Items); shown afresh even when the
    /// same item's sheet is up (no toggle)
    pub fn show_with_actions(&mut self, item: &Item, data: &DataTable, producers: &CharNameCache, is_book: bool, actions: SheetActions) {
        self.close();
        self.show(item, data, producers, is_book);
        self.actions = Some(actions);
    }

    /// ig: the actions the open sheet offers (tests)
    pub fn actions(&self) -> Option<&SheetActions> {
        self.actions.as_ref()
    }

    pub fn pending_texture_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        if let Some(data) = &self.item {
            paths.extend(data.illust_path.iter().cloned());
            paths.extend(data.icon_path.iter().cloned());
            if let Some(path) = &data.collection_path {
                paths.push(path.clone());
            }
            for path in data.card_icon_paths.iter().flatten() {
                paths.push(path.clone());
            }
        }
        paths
    }

    pub fn show_card(&mut self, card_id: u32, data: &DataTable) {
        if let Some(current) = &self.card_info
            && current.item_id == card_id
        {
            self.close_card();
            return;
        }

        let name = data
            .item_name
            .as_ref()
            .map(|t| t.get_name_or_id(card_id))
            .unwrap_or_else(|| format!("Item #{card_id}"));

        let resource_name = data
            .item_resource
            .as_ref()
            .and_then(|t| t.get_resource_name(card_id).map(|s| s.to_string()));

        let collection_path = resource_name
            .as_ref()
            .map(|n| nostalre_resources::ui::collection::named(n));

        let description_lines =
            crate::item_text::description_lines(data, card_id, true, nostalre_game::item::ItemType::Card);

        self.card_info = Some(ItemInfoData {
            item_id: card_id,
            name,
            source: None,
            collection_path,
            illust_path: data.card_illustration.as_ref().and_then(|t| t.illustration_path(card_id)),
            icon_path: data.item_resource.as_ref().and_then(|t| t.item_icon_path(card_id)),
            is_damaged: false,
            is_equipment: false,
            is_card: true,
            is_book: false,
            description_lines,
            slot: [0; 4],
            slot_count: 0,
            card_icon_paths: [None, None, None, None],
            sets: Vec::new(),
            sets_key: None,
        });
        self.card_wrapped_lines.clear();
        self.card_touch_lines.clear();
        self.card_scroll_offset = 0;
        self.raise = true;
    }

    pub fn pending_card_texture_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        if let Some(data) = &self.card_info {
            paths.extend(data.illust_path.iter().cloned());
            paths.extend(data.icon_path.iter().cloned());
            paths.extend(data.collection_path.iter().cloned());
        }
        paths
    }

    pub fn close(&mut self) {
        self.item = None;
        self.actions = None;
        self.wrapped_lines.clear();
        self.touch_lines.clear();
        self.scroll_offset = 0;
    }

    pub fn close_card(&mut self) {
        self.card_info = None;
        self.card_wrapped_lines.clear();
        self.card_touch_lines.clear();
        self.card_scroll_offset = 0;
    }

    pub fn show_illustration(&mut self, item_id: u32, name: String, texture_path: String) {
        if let Some(current) = &self.card_illustration
            && current.item_id == item_id
        {
            self.close_illustration();
            return;
        }
        self.card_illustration = Some(CardIllustration {
            item_id,
            name,
            texture_path,
        });
    }

    pub fn close_illustration(&mut self) {
        self.card_illustration = None;
    }

    pub fn pending_illustration_texture_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        if let Some(illust) = &self.card_illustration {
            paths.push(illust.texture_path.clone());
        }
        paths
    }

    pub fn is_open(&self) -> bool {
        self.item.is_some()
    }

    fn view_card_illustration_button(
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
        info_window: InfoWindowResult,
        card_data: &ItemInfoData,
    ) {
        let btn_x = info_window.win_x + 6.0;
        let btn_y = info_window.win_y + 6.0;
        let btn_rect = Rect::new(btn_x, btn_y, VIEW_BTN_W, VIEW_BTN_H);
        let btn_resp = ui.button(CARD_INFO_VIEW_BTN_ID, btn_rect, &VIEW_BTN, "View");
        if btn_resp.clicked() {
            events.push(GameEvent::ShowCardIllustration {
                item_id: card_data.item_id,
            });
        }
    }

    fn read_book_button(
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
        x: f32,
        y: f32,
        item_id: u32,
    ) {
        let rect = Rect::new(x, y, VIEW_BTN_W, VIEW_BTN_H);
        if ui.button(READ_BTN_ID, rect, &VIEW_BTN, "Read").clicked() {
            events.push(GameEvent::ReadBook { item_id });
        }
    }
}

impl Window for ItemInfoWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(COLLECTION_BG_TEX) {
            self.bg_size = (w as f32, h as f32);
        }
        self.card_section_container.set_texture_sizes(size_fn);
    }

    fn window_size(&self) -> (f32, f32) {
        let (w, h) = if self.has_grf_textures && self.bg_size.0 > 0.0 {
            self.bg_size
        } else {
            (FALLBACK_WIN_W, FALLBACK_WIN_H)
        };
        let extra = match &self.item {
            Some(item) if item.is_equipment => CARD_SECTION_H,
            Some(item) if item.is_card => VIEW_SECTION_H,
            _ => 0.0,
        };
        (w, h + extra)
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            COLLECTION_BG_TEX,
            EMPTY_SLOT_TEX,
            DISABLED_SLOT_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            VIEW_BTN.normal,
            VIEW_BTN.hover,
            VIEW_BTN.pressed,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths.extend(DialogContainer::grf_texture_paths());
        paths
    }
}

impl InGameWindow for ItemInfoWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        // s111: the whole card first (handheld), then the rest
        if nostalre_resources::platform::handheld() && self.card_illustration.is_some() {
            self.close_illustration();
            return Vec::new();
        }
        self.close();
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let character = &mut *ctx.character;
        let data = ctx.data;
        if self.item.is_none() && self.card_info.is_none() && self.card_illustration.is_none() {
            return Vec::new();
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let bg_size = self.bg_size;
        let mut events = Vec::new();
        if nostalre_resources::platform::handheld() {
            if self.item.is_some() || self.card_info.is_some() {
                self.build_touch(ui, &mut events, character, data);
            }
            // s111: the card whole, over the sheets
            if self.card_illustration.is_some() {
                self.build_illustration_touch(ui);
            }
            ui.has_grf_textures = prev_grf;
            return events;
        }

        if let Some(info) = &mut self.item
            && let Some(source) = info.source.as_ref()
            && source.producer_char_id().is_some()
        {
            info.name = format_equipment_display_name_colored(
                source,
                data,
                &character.char_names,
                name_color(info.is_damaged, grf),
            );
        }

        // st: the sets, worked out again as pieces go on and off
        let worn = nostalre_game::item_sets::worn_ids(character.inventory.all_items());
        if self.item.as_mut().is_some_and(|i| i.refresh_sets(data, &worn)) {
            self.wrapped_lines.clear();
        }
        if self.card_info.as_mut().is_some_and(|i| i.refresh_sets(data, &worn)) {
            self.card_wrapped_lines.clear();
        }

        if self.item.is_some() && !nostalre_resources::platform::handheld() {
            if self.wrapped_lines.is_empty() {
                let full_text = self.item.as_ref().unwrap().full_text();
                self.wrapped_lines = word_wrap(
                    &full_text,
                    DESC_W,
                    |t| ui.atlas.measure_text(&strip_color_codes(t)),
                    false,
                );
            }

            let item_data = self.item.as_ref().unwrap();
            let extra_h = if item_data.is_equipment {
                CARD_SECTION_H
            } else if item_data.is_card {
                VIEW_SECTION_H
            } else {
                0.0
            };

            let ids = InfoWindowIds {
                window: ITEM_INFO_WINDOW_ID,
                close: CLOSE_BTN_ID,
                scroll_up: SCROLL_UP_ID,
                scroll_down: SCROLL_DOWN_ID,
                scroll_thumb: SCROLL_THUMB_ID,
            };
            let result = build_info_window(
                ui,
                item_data,
                &self.wrapped_lines,
                self.scroll_offset,
                &ids,
                grf,
                bg_size,
                extra_h,
                self.wrap_title,
            );
            self.scroll_offset = result.scroll_offset;

            // jx: the Journal's drop lookup, a small button on the window's bottom right
            let item_id = self.item.as_ref().unwrap().item_id;
            // sb: not while a modal window holds the screen (the NPC shop): the Journal would open dead under it
            if !result.closed && droppable(item_id) && !ui.is_modal() {
                let (cw, ch) = if grf { bg_size } else { (FALLBACK_WIN_W, FALLBACK_WIN_H) };
                let r = Rect::new(result.win_x + cw - VIEW_BTN_W - 24.0, result.win_y + ch - VIEW_BTN_H - 6.0, VIEW_BTN_W + 16.0, VIEW_BTN_H);
                if ui.button(DROPS_BTN_ID, r, &VIEW_BTN, "Drops").clicked() {
                    events.push(GameEvent::DropLookup { item_id });
                }
            }
            if result.closed {
                self.close();
            } else if self.item.as_ref().unwrap().is_book {
                let (_cw, ch) = if grf {
                    bg_size
                } else {
                    (FALLBACK_WIN_W, FALLBACK_WIN_H)
                };
                let item_id = self.item.as_ref().unwrap().item_id;
                let bx = result.win_x + COLLECTION_X;
                let by = result.win_y + ch - VIEW_BTN_H - 6.0;
                Self::read_book_button(ui, &mut events, bx, by, item_id);
            } else if self.item.as_ref().unwrap().is_card {
                let card_data = self.item.as_ref().unwrap();

                Self::view_card_illustration_button(ui, &mut events, result, card_data);
            } else if self.item.as_ref().unwrap().is_equipment {
                let item_data = self.item.as_ref().unwrap();
                let (container_w, container_h) = if grf {
                    bg_size
                } else {
                    (FALLBACK_WIN_W, FALLBACK_WIN_H)
                };
                let win_w = container_w;

                let section_y = result.win_y + container_h;

                self.card_section_container.has_grf_textures = grf;
                self.card_section_container.draw(
                    &mut ui.draw_calls,
                    result.win_x,
                    section_y,
                    win_w,
                    CARD_SECTION_H,
                    [1.0, 1.0, 1.0, 1.0],
                );

                let icon_y = section_y + (CARD_SECTION_H - CARD_ICON_SIZE) / 2.0;
                let mut icon_x = result.win_x + 8.0;
                for i in 0..4usize {
                    let card_id = item_data.slot[i];
                    let slot_rect = Rect::new(icon_x, icon_y, CARD_ICON_SIZE, CARD_ICON_SIZE);

                    if i < item_data.slot_count as usize {
                        if card_id != 0 && card_id != SLOT_EMPTY {
                            let tex = item_data.card_icon_paths[i]
                                .as_ref()
                                .map(|p| TextureRef::Named(p.clone().into()))
                                .unwrap_or_else(|| {
                                    if grf {
                                        TextureRef::Named(EMPTY_SLOT_TEX.into())
                                    } else {
                                        TextureRef::White
                                    }
                                });
                            let (v, idx) = draw::quad_vertices(
                                icon_x,
                                icon_y,
                                CARD_ICON_SIZE,
                                CARD_ICON_SIZE,
                                [1.0, 1.0, 1.0, 1.0],
                            );
                            ui.draw_calls.push(DrawCall {
                                vertices: v.into(),
                                indices: idx.into(),
                                texture: tex,
                            });

                            let slot_resp =
                                ui.interact(WidgetId(CARD_SLOT_BASE_ID + i as u32), slot_rect);
                            if slot_resp.hovered() {
                                ui.any_interactive_hovered = true;
                                let card_name = data
                                    .item_name
                                    .as_ref()
                                    .map(|t| t.get_name_or_id(card_id))
                                    .unwrap_or_else(|| format!("Item #{card_id}"));
                                ui.tooltip(icon_x, icon_y - CARD_ICON_SIZE, &card_name);
                            }
                            if slot_resp.right_clicked() {
                                events.push(GameEvent::ShowCardInfo { item_id: card_id });
                            }
                        } else if grf {
                            let (v, idx) = draw::quad_vertices(
                                icon_x,
                                icon_y,
                                CARD_ICON_SIZE,
                                CARD_ICON_SIZE,
                                [1.0, 1.0, 1.0, 1.0],
                            );
                            ui.draw_calls.push(DrawCall {
                                vertices: v.into(),
                                indices: idx.into(),
                                texture: TextureRef::Named(EMPTY_SLOT_TEX.into()),
                            });
                        }
                    } else if grf {
                        let (v, idx) = draw::quad_vertices(
                            icon_x,
                            icon_y,
                            CARD_ICON_SIZE,
                            CARD_ICON_SIZE,
                            [1.0, 1.0, 1.0, 1.0],
                        );
                        ui.draw_calls.push(DrawCall {
                            vertices: v.into(),
                            indices: idx.into(),
                            texture: TextureRef::Named(DISABLED_SLOT_TEX.into()),
                        });
                    }

                    icon_x += CARD_ICON_SIZE + 2.0;
                }
            }
        }

        if self.card_info.is_some() && !nostalre_resources::platform::handheld() {
            if self.card_wrapped_lines.is_empty() {
                let full_text = self.card_info.as_ref().unwrap().full_text();
                self.card_wrapped_lines = word_wrap(
                    &full_text,
                    DESC_W,
                    |t| ui.atlas.measure_text(&strip_color_codes(t)),
                    false,
                );
            }

            let card_data = self.card_info.as_ref().unwrap();
            let ids = InfoWindowIds {
                window: CARD_INFO_WINDOW_ID,
                close: CARD_INFO_CLOSE_ID,
                scroll_up: CARD_INFO_SCROLL_UP_ID,
                scroll_down: CARD_INFO_SCROLL_DOWN_ID,
                scroll_thumb: CARD_INFO_SCROLL_THUMB_ID,
            };
            let result = build_info_window(
                ui,
                card_data,
                &self.card_wrapped_lines,
                self.card_scroll_offset,
                &ids,
                grf,
                bg_size,
                VIEW_SECTION_H,
                self.wrap_title,
            );
            self.card_scroll_offset = result.scroll_offset;

            if result.closed {
                self.close_card();
            } else {
                let card_data = self.card_info.as_ref().unwrap();
                Self::view_card_illustration_button(ui, &mut events, result, card_data);
            }
        }

        if let Some(illust) = &self.card_illustration {
            let illust_w = ILLUST_FALLBACK_W;
            let illust_h = ILLUST_FALLBACK_H;
            let total_h = ILLUST_TITLEBAR_H + illust_h;

            let win = ui.window(CARD_ILLUST_WINDOW_ID, illust_w, total_h, ILLUST_TITLEBAR_H);
            let win_rect = Rect::new(win.x, win.y, illust_w, total_h);
            ui.interact(CARD_ILLUST_WINDOW_ID, win_rect);

            draw_titlebar(ui, win.x, win.y, illust_w, TITLE_H_ILLUS, grf);
            let text_color = text_color(grf);
            ui.text(
                win.x + (17.0),
                win.y + (TITLE_H_ILLUS) - (3.0),
                &illust.name,
                text_color,
            );
            if grf {
                let (_v, _i) =
                    draw::quad_vertices(win.x, win.y, illust_w, total_h, [1.0, 1.0, 1.0, 1.0]);
            } else {
                crate::helper::fallback::window_body(
                    ui,
                    win.x,
                    win.y + TITLE_H_ILLUS,
                    illust_w,
                    illust_h,
                );
            }

            let close_rect = Rect::new(
                win.x + illust_w - CLOSE_SIZE - 3.0,
                win.y + 3.0,
                CLOSE_SIZE,
                CLOSE_SIZE,
            );
            let close_resp = ui.interact(CARD_ILLUST_CLOSE_ID, close_rect);
            if close_resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            draw_sys_button(
                ui,
                close_rect,
                (CLOSE_SIZE, CLOSE_SIZE),
                close_resp.hovered(),
                grf,
                CLOSE_ON_TEX,
                CLOSE_OFF_TEX,
                Some('x'),
            );

            if close_resp.clicked() {
                self.close_illustration();
            } else {
                let img_x = win.x;
                let img_y = win.y + ILLUST_TITLEBAR_H;
                let (v, i) =
                    draw::quad_vertices(img_x, img_y, illust_w, illust_h, [1.0, 1.0, 1.0, 1.0]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(illust.texture_path.clone().into()),
                });
            }
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

struct InfoWindowIds {
    window: WidgetId,
    close: WidgetId,
    scroll_up: WidgetId,
    scroll_down: WidgetId,
    scroll_thumb: WidgetId,
}

fn name_color(is_damaged: bool, grf: bool) -> [f32; 4] {
    if is_damaged {
        [1.0, 0.0, 0.0, 1.0]
    } else if grf {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    }
}

/// Splits the composed name over as many lines as the title box needs, and
/// reopens the colour run a break landed inside on the next line.
fn wrap_title_lines(name: &str, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = word_wrap(name, TITLE_W, measure, false);
    let mut active: Option<String> = None;
    for line in lines.iter_mut() {
        if let Some(code) = &active {
            line.insert_str(0, code);
        }
        if let Some(pos) = line.rfind('^')
            && let Some(hex) = line.get(pos + 1..pos + 7)
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            active = Some(line[pos..pos + 7].to_string());
        }
    }
    lines
}

struct InfoWindowResult {
    win_x: f32,
    win_y: f32,
    scroll_offset: usize,
    closed: bool,
}

fn build_info_window(
    ui: &mut UiFrame,
    item_data: &ItemInfoData,
    wrapped_lines: &[String],
    scroll_offset: usize,
    ids: &InfoWindowIds,
    grf: bool,
    bg_size: (f32, f32),
    extra_height: f32,
    wrap_title: bool,
) -> InfoWindowResult {
    let (container_w, container_h) = if grf {
        bg_size
    } else {
        (FALLBACK_WIN_W, FALLBACK_WIN_H)
    };
    let win_w = container_w;
    let win_h = container_h + extra_height;

    let title_lines = if wrap_title {
        wrap_title_lines(&item_data.name, |t| {
            ui.atlas.measure_text(&strip_color_codes(t))
        })
    } else {
        Vec::new()
    };
    let title_overflow = title_lines.len().saturating_sub(1) as f32 * TEXT_LINE_H;

    let desc_area_h = (container_h - DESC_Y - title_overflow - 4.0).max(0.0);
    let visible_lines = (desc_area_h / TEXT_LINE_H).floor() as usize;
    let total_lines = wrapped_lines.len();
    let max_scroll = total_lines.saturating_sub(visible_lines);
    let needs_scrollbar = max_scroll > 0;

    let default_x = (ui.ctx.screen_width - win_w) / 2.0;
    let default_y = (ui.ctx.screen_height - win_h) / 2.0;
    ui.ensure_in_z_order_with(ids.window, WindowOrder::Foreground);
    let win = ui.window_at(ids.window, win_w, win_h, container_h, default_x, default_y);

    let win_rect = Rect::new(win.x, win.y, win_w, win_h);
    ui.interact(ids.window, win_rect);

    if grf {
        let (v, i) =
            draw::quad_vertices(win.x, win.y, container_w, container_h, [1.0, 1.0, 1.0, 1.0]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::Named(COLLECTION_BG_TEX.into()),
        });
    } else {
        let (v, i) = draw::quad_vertices(win.x, win.y, win_w, win_h, [0.15, 0.15, 0.20, 0.95]);
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::White,
        });
        let bc = [0.5, 0.5, 0.6, 1.0];
        for (bx, by, bw, bh) in [
            (win.x, win.y, win_w, 1.0),
            (win.x, win.y + win_h - 1.0, win_w, 1.0),
            (win.x, win.y, 1.0, win_h),
            (win.x + win_w - 1.0, win.y, 1.0, win_h),
        ] {
            let (v, i) = draw::quad_vertices(bx, by, bw, bh, bc);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
        }
    }

    if let Some(path) = &item_data.collection_path {
        let (v, i) = draw::quad_vertices(
            win.x + COLLECTION_X,
            win.y + COLLECTION_Y,
            COLLECTION_W,
            COLLECTION_H,
            [1.0, 1.0, 1.0, 1.0],
        );
        ui.draw_calls.push(DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: TextureRef::Named(path.clone().into()),
        });
    }

    let close_rect = Rect::new(
        win.x + container_w - CLOSE_SIZE - 3.0,
        win.y + 3.0,
        CLOSE_SIZE,
        CLOSE_SIZE,
    );
    let close_resp = ui.interact(ids.close, close_rect);
    if close_resp.hovered() {
        ui.any_interactive_hovered = true;
    }
    draw_sys_button(
        ui,
        close_rect,
        (CLOSE_SIZE, CLOSE_SIZE),
        close_resp.hovered(),
        grf,
        CLOSE_ON_TEX,
        CLOSE_OFF_TEX,
        Some('x'),
    );
    let closed = close_resp.clicked();
    if closed {
        return InfoWindowResult {
            win_x: win.x,
            win_y: win.y,
            scroll_offset,
            closed: true,
        };
    }

    let title_color = name_color(item_data.is_damaged, grf);
    let mut title_y = win.y + TITLE_Y + ui.atlas.line_height;
    if title_lines.is_empty() {
        ui.colored_text(win.x + TITLE_X, title_y, &item_data.name, title_color);
    } else {
        for line in &title_lines {
            ui.colored_text(win.x + TITLE_X, title_y, line, title_color);
            title_y += TEXT_LINE_H;
        }
    }

    let text_color = if grf {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [0.9, 0.9, 0.9, 1.0]
    };
    let desc_x = win.x + DESC_X;
    let desc_top = win.y + DESC_Y + title_overflow;
    let start = scroll_offset;
    let end = (start + visible_lines).min(total_lines);
    let mut text_y = desc_top + ui.atlas.line_height;
    for line in &wrapped_lines[start..end] {
        ui.colored_text(desc_x, text_y, line, text_color);
        text_y += TEXT_LINE_H;
    }

    let mut new_scroll = scroll_offset;
    if needs_scrollbar {
        let sb_x = win.x + container_w - scrollbar::SCROLLBAR_W - 1.0;
        let sb_y = desc_top;
        let sb_h = desc_area_h;
        let content_rect = Rect::new(desc_x, desc_top, DESC_W, desc_area_h);
        new_scroll = scrollbar::scrollbar(
            ui,
            ScrollbarIds {
                up: ids.scroll_up,
                down: ids.scroll_down,
                thumb: ids.scroll_thumb,
            },
            scroll_offset,
            visible_lines,
            max_scroll,
            content_rect,
            sb_x,
            sb_y,
            sb_h,
        );
    }

    InfoWindowResult {
        win_x: win.x,
        win_y: win.y,
        scroll_offset: new_scroll,
        closed: false,
    }
}

impl ItemInfoWindow {
    /// iOS: the item's (and a card's) information as a glass sheet in the screen's middle (TODO 9: kRO's window was
    /// small, its close 15 points): the item's picture on a warm face, its name large, the card slots as tiles (a
    /// tap shows the card), the description wrapped in reading size with round arrows while it runs longer, Read
    /// or View as a big button, the round ✕ on the corner. A card's sheet comes over the item's, a little lower.
    fn build_touch(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>, character: &mut nostalre_game::character::Character, data: &DataTable) {
        let raise = std::mem::take(&mut self.raise);
        // the world (or the menu) under it dimmed: the sheet is the one thing to read
        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        crate::glass::fill(ui, screen, crate::glass::rgba(10, 16, 34, 0.3));
        // st: the sets, worked out again as pieces go on and off
        let worn = nostalre_game::item_sets::worn_ids(character.inventory.all_items());
        if self.item.as_mut().is_some_and(|i| i.refresh_sets(data, &worn)) {
            self.touch_lines.clear();
        }
        if self.card_info.as_mut().is_some_and(|i| i.refresh_sets(data, &worn)) {
            self.card_touch_lines.clear();
        }
        if let Some(item) = &self.item {
            let ids = TouchIds {
                window: ITEM_INFO_WINDOW_ID,
                art: ART_ID,
                close: CLOSE_BTN_ID,
                scroll: (SCROLL_UP_ID, SCROLL_DOWN_ID),
                button: READ_BTN_ID,
                drops: DROPS_BTN_ID,
            };
            // d26: equipment: the comparison beside the item's information (the cards, "Your character")
            let compared = item.source.as_ref().filter(|s| item.is_equipment && crate::compare::applies(s)).cloned();
            // ig: a bag item's actions along the foot
            let buttons = self.actions.as_ref().filter(|_| item.source.is_some()).map(SheetActions::buttons).unwrap_or_default();
            let (closed, offset, side, tapped) =
                touch_sheet(ui, item, &mut self.touch_lines, self.scroll_offset, &ids, 0.0, raise, events, compared.is_some(), &buttons);
            self.scroll_offset = offset;
            if let (Some(n), Some(source)) = (tapped, &item.source) {
                let action = buttons[n].1;
                events.push(GameEvent::ItemSheetAction { index: source.index, item_id: source.item_id, action });
                self.close();
                return;
            }
            if let (Some(source), Some(side)) = (compared, side) {
                let in_bag = crate::compare::in_bag(character, &source);
                crate::compare::draw(ui, character, data, &source, in_bag, side, true);
            }
            if closed {
                self.close();
            }
        }
        if let Some(card) = &self.card_info {
            let ids = TouchIds {
                window: CARD_INFO_WINDOW_ID,
                art: CARD_ART_ID,
                close: CARD_INFO_CLOSE_ID,
                scroll: (CARD_INFO_SCROLL_UP_ID, CARD_INFO_SCROLL_DOWN_ID),
                button: CARD_INFO_VIEW_BTN_ID,
                drops: CARD_DROPS_BTN_ID,
            };
            let shift = if self.item.is_some() { 28.0 } else { 0.0 };
            let (closed, offset, _, _) = touch_sheet(ui, card, &mut self.card_touch_lines, self.card_scroll_offset, &ids, shift, raise, events, false, &[]);
            self.card_scroll_offset = offset;
            if closed {
                self.close_card();
            }
        }
    }
}

impl ItemInfoWindow {
    /// s111 (handheld): a card's illustration as large as the screen lets it be, its name over it; a tap anywhere
    /// (or B) closes it
    fn build_illustration_touch(&mut self, ui: &mut UiFrame) {
        use crate::glass;
        let Some(illust) = &self.card_illustration else {
            return;
        };
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let screen = Rect::new(0.0, 0.0, sw, sh);
        ui.ensure_in_z_order_with(CARD_ILLUST_WINDOW_ID, WindowOrder::Foreground);
        ui.bring_to_front(CARD_ILLUST_WINDOW_ID);
        ui.window_fixed(CARD_ILLUST_WINDOW_ID, sw, sh, 0.0, 0.0);
        let backdrop = ui.interact(ILLUST_BACKDROP_ID, screen);
        glass::fill(ui, screen, glass::rgba(8, 12, 26, 0.72));
        let title_h = glass::line(ui, glass::TITLE) + 16.0;
        let h = (sh - 2.0 * 16.0 - title_h).floor();
        let w = (h * ILLUST_FALLBACK_W / ILLUST_FALLBACK_H).floor();
        let r = Rect::new(((sw - w) / 2.0).floor(), 16.0 + title_h, w, h);
        let name = strip_color_codes(&illust.name);
        glass::text_centered(ui, sw / 2.0, glass::baseline(ui, 16.0, glass::TITLE), &name, glass::WHITE, glass::TITLE);
        glass::push(ui, glass::rounded(glass::inset(r, -3.0), 10.0, glass::GOLD_LIGHT));
        glass::image(ui, r, TextureRef::Named(illust.texture_path.clone().into()), [1.0; 4]);
        if backdrop.clicked() {
            self.close_illustration();
        }
    }
}

struct TouchIds {
    window: WidgetId,
    /// s111: the picture (a card's: tap to see it whole)
    art: WidgetId,
    close: WidgetId,
    scroll: (WidgetId, WidgetId),
    button: WidgetId,
    /// jx: "Where it drops"
    drops: WidgetId,
}

/// jx: whether a monster of this world drops the item (its "Where it drops" button; false until the databases are
/// read)
pub fn droppable(item_id: u32) -> bool {
    let Some(entry) = nostalre_game::item_db::ItemDb::get().and_then(|d| d.item(item_id)) else { return false };
    nostalre_game::journal::mobs::MobDb::get().is_some_and(|db| !db.drop_lines(&entry.aegis, &|_| false).is_empty())
}

/// The description wrapped to `width`, the item's sets after it (st)
fn description_lines(ui: &UiFrame, info: &ItemInfoData, width: f32) -> Vec<(String, [f32; 4])> {
    use crate::glass;
    let full = strip_color_codes(&info.description_lines.join("\n"));
    let wrap = |l: &str, colour: [f32; 4]| -> Vec<(String, [f32; 4])> {
        let w = glass::wrap(ui, l, width, glass::BODY);
        if w.is_empty() { vec![(String::new(), colour)] } else { w.into_iter().map(|r| (r, colour)).collect() }
    };
    let mut lines: Vec<(String, [f32; 4])> = full.lines().flat_map(|l| wrap(l, glass::INK)).collect();
    while lines.last().is_some_and(|l| l.0.trim().is_empty()) {
        lines.pop();
    }
    for (l, tint) in &info.sets {
        lines.extend(wrap(l, tint.glass()));
    }
    lines
}

/// ul (audit: "large and half empty for a short description"): how tall the sheet alone (`w` wide) needs to be: the
/// header, the picture with its buttons beside the name, slots, the description (wrapped here once, into `lines`)
/// and the actions, the controller's hint bar; at least a picture's and a few lines' height
fn content_height(ui: &UiFrame, info: &ItemInfoData, lines: &mut Vec<(String, [f32; 4])>, w: f32, touch: f32, actions: bool) -> f32 {
    use crate::glass;
    let pad = 18.0;
    let (art_w, art_h) = ((COLLECTION_W * 1.5).floor(), (COLLECTION_H * 1.5).floor());
    let tw = w - pad - (pad + art_w + 24.0 + 20.0);
    if lines.is_empty() {
        *lines = description_lines(ui, info, (tw - glass::PANE_BAR - 6.0).max(40.0));
    }
    let buttons = usize::from(droppable(info.item_id)) + usize::from(info.is_book || info.is_card);
    let left = art_h + 24.0 + if buttons > 0 { 10.0 + buttons as f32 * (touch + 8.0) - 8.0 } else { 0.0 };
    let name_rows = glass::wrap(ui, &strip_color_codes(&info.name), tw, glass::TITLE).len().clamp(1, 2) as f32;
    let mut right = name_rows * glass::line(ui, glass::TITLE) + 6.0 + 10.0 + lines.len().max(2) as f32 * glass::line(ui, glass::BODY);
    if info.is_damaged {
        right += glass::line(ui, 1.0);
    }
    if info.is_equipment && info.slot_count > 0 {
        right += touch + 10.0;
    }
    if actions {
        right += touch + 10.0;
    }
    let foot = if ui.ctx.pad_labels {
        use crate::pad_glyph::PadGlyph as G;
        let hints: [(&[G], &str); 2] = [(&[G::RStick], "Scroll"), (&[G::A], "Choose")];
        crate::glass_sheet::hint_bar_h(ui, w - 2.0 * pad, &crate::glass_sheet::bar_hints(&hints), 2) + 12.0
    } else {
        0.0
    };
    (glass::header_height(ui) + 2.0 + pad + left.max(right) + pad + foot + 6.0).ceil()
}

/// One glass info sheet; returns whether its ✕ was tapped, the description's first line in sight, (d26,
/// `compare`) the sheet's right part kept for the comparison and (ig) which of `actions` (buttons along the text
/// column's foot) was tapped
#[allow(clippy::too_many_arguments)]
fn touch_sheet(
    ui: &mut UiFrame,
    info: &ItemInfoData,
    lines: &mut Vec<(String, [f32; 4])>,
    offset: usize,
    ids: &TouchIds,
    shift: f32,
    raise: bool,
    events: &mut Vec<GameEvent>,
    compare: bool,
    actions: &[(String, u8, bool)],
) -> (bool, usize, Option<Rect>, Option<usize>) {
    use crate::glass;
    let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let touch = ui.touch_min().max(44.0).ceil();
    let overhang = (touch * 0.25).ceil();
    // ux (from hb: cramped upright): on a narrow screen (upright) the comparison goes under the item's information
    let upright = compare && sw < 760.0;
    let (max_w, max_h) = if upright { (780.0, 1400.0) } else if compare { (1400.0, 700.0) } else { (780.0, 500.0) };
    let w = (sw - 2.0 * (touch + overhang)).min(max_w).floor();
    let room_h = (sh - 16.0 - 2.0 * overhang - shift).min(max_h).floor();
    // ul: alone (no comparison) the sheet is as tall as what it shows (a short description, a short sheet)
    let h = if compare { room_h } else { content_height(ui, info, lines, w, touch, !actions.is_empty()).min(room_h) };
    let full = glass::centred(sw / 2.0 + shift, sh / 2.0 + shift / 2.0, w, h);
    // d26: the item's information on the left, the comparison on the right
    let info_w = if compare && !upright { (w * 0.36).clamp(320.0, 460.0).floor() } else { w };
    let info_h = if upright { (h * 0.44).floor() } else { h };
    let rect = Rect::new(full.x, full.y, info_w, info_h);
    let x_rect = glass::close_rect(full, touch);
    crate::glass_sheet::cover_menu_close(ui);
    let window = glass::union(full, ui.touch_hit(x_rect));
    ui.ensure_in_z_order_with(ids.window, WindowOrder::Foreground);
    if raise {
        ui.bring_to_front(ids.window);
    }
    ui.window_fixed(ids.window, window.w, window.h, window.x, window.y);
    ui.interact(ids.window, window);
    let title = if info.is_card { "Card" } else if compare { "Item info · Compare" } else { "Item info" };
    let body = glass::sheet(ui, full, title);
    let pad = 18.0;
    let top = body.y + pad;
    // hb: a controller's hint bar along the sheet's foot (sp's look): the description by the right stick, A on the
    // focused button, B closes
    let sheet_bottom = {
        use crate::pad_glyph::PadGlyph as G;
        let hints: [(&[G], &str); 2] = [(&[G::RStick], "Scroll"), (&[G::A], "Choose")];
        crate::glass_sheet::foot_bar(ui, full.x + pad, full.y + full.h - pad, full.w - 2.0 * pad, &hints, 2)
    };
    // the information's column ends here (upright: over the comparison)
    let bottom = if upright { rect.y + rect.h - 6.0 } else { sheet_bottom };

    // the picture
    // d26: beside a comparison the picture is smaller and the description runs under it, the info's whole width
    let art_scale = if compare { 1.0 } else { 1.5 };
    let art_w = (COLLECTION_W * art_scale).floor();
    let art_h = (COLLECTION_H * art_scale).floor();
    let face = Rect::new(rect.x + pad, top, art_w + 24.0, art_h + 24.0);
    glass::face(ui, face, 14.0);
    // s111: a card's illustration first (a tap shows it whole), then the collection art, then the icon
    let paths: Vec<String> = info.illust_path.iter().chain(info.collection_path.iter()).cloned().collect();
    match crate::art::pick(&paths) {
        crate::art::Picked::Art(path) => {
            glass::image(ui, glass::centred_in(face, art_w, art_h), TextureRef::Named(path.to_string().into()), [1.0; 4]);
            if crate::art::is_illustration(path) && ui.interact(ids.art, face).clicked() {
                events.push(GameEvent::ShowCardIllustration { item_id: info.item_id });
            }
        }
        crate::art::Picked::Icon => {
            if let Some(icon) = &info.icon_path {
                let s = ((art_w * 0.62) / 12.0).floor().max(2.0) * 12.0;
                glass::image(ui, glass::centred_in(face, s, s), TextureRef::Named(icon.clone().into()), [1.0; 4]);
            }
        }
        crate::art::Picked::Waiting => {}
    }
    // a book's Read, a card's View under the picture
    let button = Rect::new(face.x, bottom - touch, face.w, touch);
    // sb: while a modal window holds the screen (the NPC shop) no link that opens a window outside it (a book's
    // Read, the Journal's Drops): it would open dead under the shop, both windows blocking each other (the playtest
    // soft-lock). A card's View stays (the shop counts the card's windows as its own)
    let links = !ui.is_modal();
    if info.is_book && links {
        if glass::button(ui, ids.button, button, "Read", glass::Kind::Primary) {
            events.push(GameEvent::ReadBook { item_id: info.item_id });
        }
    } else if info.is_card && glass::button(ui, ids.button, button, "View", glass::Kind::Primary) {
        events.push(GameEvent::ShowCardIllustration { item_id: info.item_id });
    }
    // jx: the Journal's drop lookup (above Read / View when there is one)
    if droppable(info.item_id) && links {
        let r = if (info.is_book && links) || info.is_card { Rect::new(button.x, button.y - touch - 8.0, button.w, touch) } else { button };
        if glass::button(ui, ids.drops, r, "Drops", glass::Kind::Secondary) {
            events.push(GameEvent::DropLookup { item_id: info.item_id });
        }
    }

    // the name
    let tx = face.x + face.w + 20.0;
    let tw = rect.x + rect.w - pad - tx;
    let name = strip_color_codes(&info.name);
    let mut y = top;
    let color = if info.is_damaged { glass::WARN } else { glass::INK };
    for row in glass::wrap(ui, &name, tw, glass::TITLE).iter().take(2) {
        glass::text_bold(ui, tx, glass::baseline(ui, y, glass::TITLE), row, color, glass::TITLE);
        y += glass::line(ui, glass::TITLE);
    }
    if info.is_damaged {
        glass::text(ui, tx, glass::baseline(ui, y, 1.0), "Damaged", glass::WARN, 1.0);
        y += glass::line(ui, 1.0);
    }
    y += 6.0;
    // the card slots
    if info.is_equipment && info.slot_count > 0 {
        // d26: the tiles a little smaller where four would not fit (beside a comparison)
        let n = usize::from(info.slot_count).min(4) as f32;
        let touch = touch.min(((tw - 8.0 * (n - 1.0)) / n).floor());
        for i in 0..usize::from(info.slot_count).min(4) {
            let r = Rect::new(tx + i as f32 * (touch + 8.0), y, touch, touch);
            let resp = ui.interact(WidgetId(CARD_SLOT_BASE_ID + i as u32), r);
            glass::tile(ui, r, false);
            let card = info.slot[i];
            match &info.card_icon_paths[i] {
                Some(path) if card != 0 && card != SLOT_EMPTY => {
                    let s = ((touch * 0.62) / 12.0).floor().max(2.0) * 12.0;
                    glass::image(ui, glass::centred_in(r, s, s), TextureRef::Named(path.clone().into()), [1.0; 4]);
                    if resp.clicked() || resp.right_clicked() {
                        events.push(GameEvent::ShowCardInfo { item_id: card });
                    }
                }
                _ => crate::bag_view::socket(ui, r),
            }
        }
        y += touch + 10.0;
    }
    let (tx, tw) = if compare {
        y = y.max(face.y + face.h + 10.0);
        (rect.x + pad, rect.w - 2.0 * pad)
    } else {
        (tx, tw)
    };
    glass::rule(ui, tx, y, tw);
    y += 10.0;

    // ig: a bag item's actions along the text column's foot, the description over them
    let mut tapped = None;
    let mut text_bottom = bottom;
    if !actions.is_empty() {
        let n = actions.len() as f32;
        let gap = 10.0;
        let bw = ((tw - gap * (n - 1.0)) / n).floor();
        // ux: upright, the actions along the sheet's foot (under the comparison), the whole width
        let (tx, tw, foot) = if upright { (full.x + pad, full.w - 2.0 * pad, sheet_bottom) } else { (tx, tw, bottom) };
        let bw = if upright { ((tw - gap * (n - 1.0)) / n).floor() } else { bw };
        for (i, (label, _, primary)) in actions.iter().enumerate() {
            let r = Rect::new(tx + i as f32 * (bw + gap), foot - touch, bw, touch);
            let kind = if *primary { glass::Kind::Primary } else { glass::Kind::Secondary };
            // ux: a step smaller before the label would be cut (upright "To b...")
            let scale = glass::fit_scale(ui, label, r.w - 16.0, glass::TITLE);
            if glass::button_scaled(ui, WidgetId(SHEET_ACTION_BASE_ID + i as u32), r, label, kind, true, scale) {
                tapped = Some(i);
            }
        }
        if !upright {
            text_bottom = bottom - touch - 10.0;
        }
    }
    // the description
    let text = Rect::new(tx, y, tw, (text_bottom - y).max(0.0));
    // ul (X10): the pane's thin bar, not a column of arrows
    let width = (tw - glass::PANE_BAR - 6.0).max(40.0);
    if lines.is_empty() {
        *lines = description_lines(ui, info, width);
    }
    let offset = glass::scrolled_tinted_lines(ui, ids.scroll, text, lines, offset, glass::BODY);
    let closed = glass::close(ui, ids.close, x_rect);
    let side = compare.then(|| {
        if upright {
            glass::rule(ui, full.x + pad, rect.y + rect.h, full.w - 2.0 * pad);
            let foot = if actions.is_empty() { sheet_bottom } else { sheet_bottom - touch - 24.0 };
            return Rect::new(full.x + pad, rect.y + rect.h + 8.0, full.w - 2.0 * pad, foot - rect.y - rect.h - 8.0);
        }
        let x = rect.x + rect.w + 4.0;
        Rect::new(x, top, full.x + full.w - pad - x, bottom - top)
    });
    (closed, offset, side, tapped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::EnumWithNumberValue;
    use models::enums::item::ItemType;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::data_table::item_resource_table::ItemResourceTable;

    fn make_data_table() -> DataTable {
        DataTable::new()
    }

    fn make_item(item_id: u32, item_type: u8, slot: [u32; 4]) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index: 1,
            item_id,
            item_type: ItemType::from_value(item_type as usize),
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot,
            location: 0,
            wear_state: 0,
            name: format!("TestItem{item_id}"),
            resource_name: Some("test_resource".to_string()),
        }
    }

    #[test]
    fn wrapped_title_reopens_the_colour_run_a_break_landed_in() {
        let measure = |t: &str| strip_color_codes(t).chars().count() as f32 * 10.0;
        let name = "^4040E0Producername Something^000000 Chain [1]";

        let lines = wrap_title_lines(name, measure);

        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with("^4040E0"));
        assert!(lines[2].starts_with("^000000"));
        assert_eq!(
            lines
                .iter()
                .map(|l| strip_color_codes(l))
                .collect::<Vec<_>>()
                .join(" "),
            strip_color_codes(name),
        );
    }

    #[test]
    fn show_opens_and_close_closes() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(501, 0, [0; 4]);
        win.show(&item, &data, &CharNameCache::default(), false);
        assert!(win.is_open());
        win.close();
        assert!(!win.is_open());
    }

    #[test]
    fn show_same_item_toggles_off() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(501, 0, [0; 4]);
        win.show(&item, &data, &CharNameCache::default(), false);
        assert!(win.is_open());
        win.show(&item, &data, &CharNameCache::default(), false);
        assert!(!win.is_open());
    }

    #[test]
    fn damaged_item_sets_flag() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let mut item = make_item(1201, 4, [0; 4]);
        item.is_damaged = true;
        win.show(&item, &data, &CharNameCache::default(), false);
        assert!(win.item.as_ref().unwrap().is_damaged);
    }

    #[test]
    fn slot_interpretation() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(1201, 4, [4001, SLOT_EMPTY, 0, 0]);
        win.show(&item, &data, &CharNameCache::default(), false);
        let info = win.item.as_ref().unwrap();
        assert!(info.is_equipment);
        assert_eq!(info.slot[0], 4001);
        assert_eq!(info.slot[1], SLOT_EMPTY);
        assert_eq!(info.slot[2], 0);
    }

    #[test]
    fn collection_path_built_from_resource_name() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(501, 0, [0; 4]);
        win.show(&item, &data, &CharNameCache::default(), false);
        assert_eq!(
            win.item.as_ref().unwrap().collection_path.as_deref(),
            Some("data/texture/유저인터페이스/collection/test_resource.bmp"),
        );
    }

    #[test]
    fn pending_textures_includes_collection_and_cards() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(501, 0, [0; 4]);
        win.show(&item, &data, &CharNameCache::default(), false);
        let paths = win.pending_texture_paths();
        // s111: the icon too (the picture's fallback)
        assert_eq!(paths.len(), 2);
        assert!(paths.iter().any(|p| p.contains("collection/test_resource.bmp")));
        assert!(paths.iter().any(|p| p.contains("item/test_resource.bmp")));
    }

    #[test]
    fn equipment_always_shows_card_section() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(1201, 4, [0; 4]);
        win.show(&item, &data, &CharNameCache::default(), false);
        let info = win.item.as_ref().unwrap();
        assert!(info.is_equipment);
        assert_eq!(info.slot_count, 0);
    }

    #[test]
    fn show_card_opens_and_toggle_closes() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        win.show_card(4025, &data);
        assert!(win.card_info.is_some());
        assert_eq!(win.card_info.as_ref().unwrap().item_id, 4025);
        assert!(!win.card_info.as_ref().unwrap().is_equipment);
        win.show_card(4025, &data);
        assert!(win.card_info.is_none());
    }

    #[test]
    fn close_item_does_not_close_card() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let item = make_item(1201, 4, [4025, 0, 0, 0]);
        win.show(&item, &data, &CharNameCache::default(), false);
        win.show_card(4025, &data);
        assert!(win.is_open());
        assert!(win.card_info.is_some());
        win.close();
        assert!(!win.is_open());
        assert!(win.card_info.is_some());
    }

    #[test]
    fn pending_card_texture_paths_returns_collection() {
        let mut win = ItemInfoWindow::new();
        use std::collections::HashMap;
        let data = DataTable {
            item_resource: Some(ItemResourceTable::from_entries(
                {
                    let mut m = HashMap::new();
                    m.insert(4025u32, "고블린카드".to_string());
                    m
                },
                HashMap::new(),
            )),
            ..DataTable::new()
        };
        win.show_card(4025, &data);
        let paths = win.pending_card_texture_paths();
        // s111: the icon too (the picture's fallback)
        assert_eq!(paths.len(), 2);
        assert!(paths.iter().any(|p| p.contains("collection/고블린카드.bmp")));
    }

    #[test]
    fn card_item_sets_is_card_flag() {
        let mut win = ItemInfoWindow::new();
        let data = make_data_table();
        let card = make_item(4001, 6, [0; 4]);
        win.show(&card, &data, &CharNameCache::default(), false);
        assert!(win.item.as_ref().unwrap().is_card);
        assert!(!win.item.as_ref().unwrap().is_equipment);

        let weapon = make_item(1201, 4, [0; 4]);
        win.show(&weapon, &data, &CharNameCache::default(), false);
        assert!(!win.item.as_ref().unwrap().is_card);
        assert!(win.item.as_ref().unwrap().is_equipment);
    }

    #[test]
    fn show_illustration_opens_and_toggle_closes() {
        let mut win = ItemInfoWindow::new();
        win.show_illustration(
            4001,
            "Test Card".to_string(),
            "data/texture/cardbmp/test.bmp".to_string(),
        );
        assert!(win.card_illustration.is_some());
        assert_eq!(win.card_illustration.as_ref().unwrap().item_id, 4001);

        win.show_illustration(
            4001,
            "Test Card".to_string(),
            "data/texture/cardbmp/test.bmp".to_string(),
        );
        assert!(win.card_illustration.is_none());
    }

    #[test]
    fn show_illustration_switches_to_different_card() {
        let mut win = ItemInfoWindow::new();
        win.show_illustration(4001, "Card A".to_string(), "a.bmp".to_string());
        assert_eq!(win.card_illustration.as_ref().unwrap().item_id, 4001);

        win.show_illustration(4002, "Card B".to_string(), "b.bmp".to_string());
        assert_eq!(win.card_illustration.as_ref().unwrap().item_id, 4002);
    }

    #[test]
    fn pending_illustration_texture_paths() {
        let mut win = ItemInfoWindow::new();
        assert!(win.pending_illustration_texture_paths().is_empty());

        win.show_illustration(
            4001,
            "Test".to_string(),
            "data/texture/cardbmp/test.bmp".to_string(),
        );
        let paths = win.pending_illustration_texture_paths();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0], "data/texture/cardbmp/test.bmp");
    }

    /// ig: a long press's sheet carries the bag item's actions (shown afresh, no toggle); a plain sheet none
    #[test]
    fn a_bag_items_sheet_carries_its_actions() {
        let data = make_data_table();
        let names = nostalre_game::char_name::CharNameCache::default();
        let mut w = ItemInfoWindow::new();
        let item = make_item(501, ItemType::Healing.value() as u8, [0; 4]);
        let acts = SheetActions { primary: "Use".into(), to_bar: true, drop: true };
        w.show_with_actions(&item, &data, &names, false, acts.clone());
        assert_eq!(w.actions(), Some(&acts));
        assert_eq!(acts.buttons().iter().map(|b| b.1).collect::<Vec<_>>(), vec![0, 1, 2]);
        // again on the same item: still up (no toggle)
        w.show_with_actions(&item, &data, &names, false, acts.clone());
        assert!(w.is_open() && w.actions().is_some());
        w.close();
        w.show(&item, &data, &names, false);
        assert!(w.is_open() && w.actions().is_none());
        let worn = SheetActions { primary: "Take off".into(), to_bar: true, drop: false };
        assert_eq!(worn.buttons().iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), vec!["Take off", "To bar"]);
    }
}
