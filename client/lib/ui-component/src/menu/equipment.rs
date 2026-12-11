//! Equipment: what you wear, slot by slot, and beside it what in your bag fits the picked slot.
use super::ROW_BASE_ID;
use super::frame::{self, COLUMN_GAP, Hint, ICON, Key, Keys, ROW_H, TABS_H, Textures};
use super::item_detail::{ItemDetail, display_name, icon, item_row};
use crate::BuildCtx;
use crate::hud::style;
use nostalre_game::event::GameEvent;
use nostalre_game::inventory::{EquipmentLocation, InventoryData};
use nostalre_game::item::Item;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// pE: in kRO's paper-doll order: the glass page draws the first six down the left and the rest down the right, so
/// each row pairs as kRO's equipment window does (upper | mid head, armour | lower head, weapon | shield, garment |
/// shoes, accessory | accessory), the ammunition under the left column
const GEAR: [(&str, EquipmentLocation); 11] = [
    ("Upper head", EquipmentLocation::HeadTop),
    ("Armour", EquipmentLocation::Armor),
    ("Weapon", EquipmentLocation::HandRight),
    ("Garment", EquipmentLocation::Garment),
    ("Accessory L", EquipmentLocation::AccessoryLeft),
    ("Ammunition", EquipmentLocation::Ammo),
    ("Mid head", EquipmentLocation::HeadMid),
    ("Lower head", EquipmentLocation::HeadLow),
    ("Shield", EquipmentLocation::HandLeft),
    ("Shoes", EquipmentLocation::Shoes),
    ("Accessory R", EquipmentLocation::AccessoryRight),
];
const COSTUME: [(&str, EquipmentLocation); 10] = [
    ("Upper head", EquipmentLocation::CostumeHeadTop),
    ("Mid head", EquipmentLocation::CostumeHeadMid),
    ("Lower head", EquipmentLocation::CostumeHeadLow),
    ("Garment", EquipmentLocation::CostumeGarment),
    ("Shadow armour", EquipmentLocation::ShadowArmor),
    ("Shadow weapon", EquipmentLocation::ShadowWeapon),
    ("Shadow shield", EquipmentLocation::ShadowShield),
    ("Shadow shoes", EquipmentLocation::ShadowShoes),
    ("Shadow acc. L", EquipmentLocation::ShadowAccL),
    ("Shadow acc. R", EquipmentLocation::ShadowAccR),
];
const TABS: [&str; 4] = ["Gear", "Costume", "Sets", "More"];
/// mH-3: the gear sets (loadouts)
const SETS_TAB: usize = 2;
const MORE_TAB: usize = 3;
/// What the More tab opens: the equipment window's other pages
const MORE: [&str; 2] = ["Titles and damage skins", "Attributes"];
const MORE_HELP: [&str; 2] = [
    "The equipment window: titles, damage skins and what others see.",
    "Equipment Attributes: what your gear adds up to.",
];
const MORE_W: f32 = 420.0;
const SLOT_LABEL_W: f32 = 140.0;
const SLOTS_SHARE: f32 = 0.48;
/// The right column: the picked item on top, the bag under it
const DETAIL_SHARE: f32 = 0.5;
/// The bag's rows start after the slots' ids
const BAG_ROW_OFFSET: u32 = 20;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Focus {
    #[default]
    Slots,
    Bag,
}

#[derive(Default)]
pub(super) struct Equipment {
    tab: usize,
    slot: usize,
    focus: Focus,
    bag: usize,
    bag_offset: usize,
    detail: ItemDetail,
    /// mH-3: a set's new name while it is typed
    renaming: Option<nostalre_ui::text_input::TextInput>,
    /// fx2 (rv2 F27): this frame's paper doll: the draw call the player's sprite goes in at and the room it fits in
    /// (the client draws it there, as the classic equipment window's)
    pub(super) doll: Option<(usize, Rect)>,
}

/// fx2 (rv2 F27): the paper doll in `area`: `n` slots as icon cells down its two sides (the first half on the left),
/// the character's room between them. One column a side (`icon` square, the slot's name beside it in `label_w`) while
/// the cells are at least `min` tall (a finger, 44 pt); otherwise two columns a side of `min`-square icons with the name
/// under each (`label_h` tall), each side's first column filled first so the D-pad's up / down stay in a column. The
/// bool is that second form (names under). None when the character's room would be under [`DOLL_MIN_MID`] wide
pub(super) fn doll_layout(area: Rect, n: usize, icon: f32, label_w: f32, min: f32, label_h: f32) -> Option<(Vec<Rect>, Rect, bool)> {
    let per_col = n.div_ceil(2).max(1);
    let gap = 6.0;
    let pitch = ((area.h + gap) / per_col as f32).floor();
    let cell_h = (pitch - gap).min(icon).floor();
    if cell_h >= min {
        let cell_w = (cell_h + 8.0 + label_w).ceil();
        let mid_w = area.w - 2.0 * (cell_w + gap);
        if mid_w < DOLL_MIN_MID {
            return None;
        }
        let used = per_col as f32 * pitch - gap;
        let top = area.y + ((area.h - used) / 2.0).max(0.0).floor();
        let cells = (0..n)
            .map(|i| {
                let (col, row) = (i / per_col, i % per_col);
                let x = if col == 0 { area.x } else { area.x + area.w - cell_w };
                Rect::new(x, top + row as f32 * pitch, cell_w, cell_h)
            })
            .collect();
        return Some((cells, Rect::new(area.x + cell_w + gap, area.y, mid_w, area.h), false));
    }
    // fx2: two columns a side, a finger's size each, the name under
    let rows = per_col.div_ceil(2);
    let gap = 8.0;
    let room_pitch = ((area.h + gap) / rows as f32).floor();
    // as large as the height and the character's least room allow, never under a finger
    let by_width = (((area.w - DOLL_MIN_MID) / 2.0 - 2.0 * gap) / 2.0).floor();
    let size = (room_pitch - gap - label_h).min(icon).min(by_width).floor();
    if size < min {
        return None;
    }
    let pitch = size + label_h + gap;
    let side_w = 2.0 * size + gap;
    let mid_w = area.w - 2.0 * (side_w + gap);
    if mid_w < DOLL_MIN_MID {
        return None;
    }
    let used = rows as f32 * pitch - gap;
    let top = area.y + ((area.h - used) / 2.0).max(0.0).floor();
    let cells = (0..n)
        .map(|i| {
            let (side, k) = (i / per_col, i % per_col);
            let (sub, row) = (k / rows, k % rows);
            // the left side's first column at the edge, the right side's first column toward the middle (as the
            // one-column doll's right cells face the character)
            let x = if side == 0 { area.x + sub as f32 * (size + gap) } else { area.x + area.w - side_w + sub as f32 * (size + gap) };
            Rect::new(x, top + row as f32 * pitch, size, size)
        })
        .collect();
    Some((cells, Rect::new(area.x + side_w + gap, area.y, mid_w, area.h), true))
}

/// art (rv4 W5, C2): an empty cell's faint outline of what goes there (a helm, a boot, a ring), when the painted
/// art loaded
fn slot_outline(ui: &mut UiFrame, t: Rect, location: EquipmentLocation) {
    if let Some(p) = crate::painted::slot_outline(location).filter(|_| crate::painted::loaded()) {
        let side = (t.w.min(t.h) * 0.62).floor();
        let ink = crate::glass::INK;
        crate::glass::image(ui, crate::glass::centred_in(t, side, side), nostalre_ui::draw::TextureRef::Named(p.into()), [ink[0], ink[1], ink[2], 0.26]);
    }
}

/// fx2 (rv2 F27): the least width between the doll's columns for the character
const DOLL_MIN_MID: f32 = 120.0;
/// fx2 (rv2 F27): the slot names' size on the doll
const DOLL_LABEL: f32 = 0.85;
/// fx2: the names' size under the icons of the two-column doll
const DOLL_LABEL_UNDER: f32 = 0.72;

fn slots(tab: usize) -> &'static [(&'static str, EquipmentLocation)] {
    match tab {
        0 => &GEAR,
        1 => &COSTUME,
        _ => &[],
    }
}

/// What in the bag can go on `location`
fn fits(inv: &InventoryData, location: EquipmentLocation) -> Vec<&Item> {
    let mask = InventoryData::slot_mask(location);
    inv.all_items()
        .iter()
        .filter(|i| !i.is_equipped() && i.is_identified && i.equip_location() & mask != 0)
        .collect()
}

/// The request to wear `item` on that slot: the slot alone picks which of two an accessory or a second
/// weapon takes (rAthena's `pc_equipitem` keeps `req_pos & EQP_ACC`)
fn equip(item: &Item, location: EquipmentLocation) -> GameEvent {
    GameEvent::RequestEquipItem {
        index: item.index,
        location: item.equip_location() & InventoryData::slot_mask(location),
    }
}

impl Equipment {
    /// d40: B would step back inside the screen (the bag to the slots)
    pub fn in_inner(&self) -> bool {
        self.focus == Focus::Bag || self.renaming.is_some()
    }

    /// fx2 (rv2 F13): what the controller's hint row says A does on this tab: nothing where the pane's own button
    /// carries the A glyph (a piece in the bag: Equip; a set: its Equip), "Choose" on a slot (A moves to the bag's
    /// pieces, which is no pane button), "Open" on More's rows
    pub fn pad_a(&self) -> Option<&'static str> {
        match (self.tab, self.focus) {
            (MORE_TAB, _) => Some("Open"),
            (SETS_TAB, _) | (_, Focus::Bag) => None,
            (_, Focus::Slots) => Some("Choose"),
        }
    }

    /// mH-3: a set's name is being typed (the keyboard is the field's)
    pub fn is_editing(&self) -> bool {
        self.renaming.is_some()
    }

    /// Escape from the bag goes back to the slots
    pub fn back(&mut self) -> bool {
        if self.renaming.take().is_some() {
            return true;
        }
        let was_bag = self.focus == Focus::Bag;
        self.focus = Focus::Slots;
        was_bag
    }

    pub fn footer(&self, ctx: &BuildCtx) -> (String, Vec<Hint>) {
        if self.tab == SETS_TAB {
            return sets_footer(ctx, self.slot, self.renaming.is_some());
        }
        if self.tab == MORE_TAB {
            let hints = vec![Hint::MOVE, Hint::TABS, Hint::OPEN, Hint::BACK];
            return (MORE_HELP[self.slot.min(MORE.len() - 1)].to_string(), hints);
        }
        let inv = &ctx.character.inventory;
        let (label, location) = slots(self.tab)[self.slot.min(slots(self.tab).len() - 1)];
        let name = |item: &Item| display_name(ctx.data, &ctx.character.char_names, item);
        match self.focus {
            Focus::Slots => {
                let worn = inv.equipped_in_slot(location);
                let help = worn.map_or_else(|| format!("{label}: nothing"), name);
                let mut hints = vec![Hint::MOVE, Hint::TABS];
                if !fits(inv, location).is_empty() {
                    hints.push(Hint::tap("Enter", "choose", Key::Enter));
                }
                if worn.is_some() {
                    // fx2 (rv2 F45): one word with Items' ("Take off")
                    hints.push(Hint::tap("Del", "take off", Key::Remove));
                }
                hints.push(Hint::BACK);
                (help, hints)
            }
            Focus::Bag => {
                let help = fits(inv, location)
                    .get(self.bag)
                    .map_or_else(String::new, |item| name(item));
                (
                    help,
                    vec![
                        Hint::MOVE,
                        Hint::tap("Enter", "equip", Key::Enter),
                        Hint::BACK,
                    ],
                )
            }
        }
    }

    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        area: Rect,
        keys: &Keys,
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let clicked = frame::tabs(ui, area.x, area.y, &TABS, self.tab);
        let tab = frame::switch_tab(keys, self.tab, TABS.len(), clicked);
        if tab != self.tab {
            *self = Self {
                tab,
                ..Self::default()
            };
        }
        if self.tab == MORE_TAB {
            return self.more(ui, area, keys, events);
        }
        if self.tab == SETS_TAB {
            let list = Rect::new(area.x, area.y + TABS_H, area.w, area.h - TABS_H);
            let labels: Vec<String> = (0..SETS).map(|i| set_label(ctx, i)).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let picked = frame::list(ui, list, MORE_W, &labels, &mut self.slot, &Keys { enter: false, ..*keys });
            sets_keys(ctx, self.slot, keys, picked.is_some() || keys.enter, events);
            return false;
        }
        let table = slots(self.tab);
        let inv = &ctx.character.inventory;
        let names = |item: &Item| display_name(ctx.data, &ctx.character.char_names, item);

        if self.focus == Focus::Slots {
            self.slot = frame::step(keys, self.slot, table.len());
        }
        let location = table[self.slot].1;
        let bag = fits(inv, location);
        let before = self.bag;
        if self.focus == Focus::Bag {
            self.bag = frame::step(keys, self.bag, bag.len());
        }
        self.bag = self.bag.min(bag.len().saturating_sub(1));
        // the last fitting item went on, or was used up: back to the slots
        if bag.is_empty() {
            self.focus = Focus::Slots;
        }

        let top = area.y + TABS_H;
        let left_w = ((area.w - COLUMN_GAP) * SLOTS_SHARE).floor();
        let worn_in = |loc| inv.equipped_in_slot(loc);
        let mut remove = None;
        for (i, &(label, loc)) in table.iter().enumerate() {
            let rect = Rect::new(area.x, top + i as f32 * ROW_H, left_w, ROW_H);
            let picked = i == self.slot;
            let resp = frame::row(ui, WidgetId(ROW_BASE_ID + i as u32), rect, picked);
            if resp.clicked() {
                self.slot = i;
                self.focus = Focus::Slots;
            }
            let baseline = frame::row_baseline(ui, rect);
            let x = rect.x + frame::ROW_TEXT;
            style::text(ui, x, baseline, label, style::DIM);
            let name_x = x + SLOT_LABEL_W;
            let max_w = rect.x + rect.w - name_x - 8.0;
            let worn = worn_in(loc);
            let weapon_mask = InventoryData::slot_mask(EquipmentLocation::HandRight);
            // a two-handed weapon holds the shield's slot too
            let weapon_in_shield = loc == EquipmentLocation::HandLeft
                && worn.is_some_and(|w| w.wear_state & weapon_mask != 0);
            match worn {
                Some(_) if weapon_in_shield => {
                    style::text(ui, name_x, baseline, "two-handed", style::DIM_MORE)
                }
                Some(item) => {
                    let icon_y = rect.y + ((ROW_H - ICON) / 2.0).floor();
                    icon(ui, item, Rect::new(name_x, icon_y, ICON, ICON));
                    let name = style::fit(ui, &names(item), max_w - ICON - 8.0);
                    style::text(ui, name_x + ICON + 8.0, baseline, &name, style::TEXT);
                }
                None => style::text(ui, name_x, baseline, "none", style::DIM_MORE),
            }
            if resp.double_clicked() {
                remove = worn;
            }
        }
        if keys.remove && self.focus == Focus::Slots {
            remove = worn_in(location);
        }
        if let Some(item) = remove {
            events.push(GameEvent::RequestUnequipItem { index: item.index });
        }

        let x = area.x + left_w + COLUMN_GAP;
        let w = area.x + area.w - x;
        let detail_h = (area.h - TABS_H) * DETAIL_SHARE;
        let detail = Rect::new(x, top, w, detail_h);
        let shown = match self.focus {
            Focus::Slots => worn_in(location),
            Focus::Bag => bag.get(self.bag).copied(),
        };
        match shown {
            Some(item) => {
                let producers = &ctx.character.char_names;
                self.detail
                    .build(ui, ctx.data, producers, item, detail, textures, events);
            }
            None => {
                let note = format!("Nothing on {}.", table[self.slot].0.to_lowercase());
                style::text(ui, x, style::baseline(ui, top), &note, style::DIM);
            }
        }
        let y = frame::section(ui, x, top + detail_h + 12.0, w, "In your bag");
        let list = Rect::new(x, y, w, area.y + area.h - y);
        let visible = (list.h / ROW_H).floor() as usize;
        frame::scroll(
            ui,
            list,
            &mut self.bag_offset,
            self.bag,
            bag.len(),
            visible,
            before != self.bag,
        );
        if bag.is_empty() {
            style::text(
                ui,
                x,
                style::baseline(ui, y),
                "Nothing that fits.",
                style::DIM,
            );
        }
        let mut wear = None;
        for (row, (i, item)) in bag
            .iter()
            .enumerate()
            .skip(self.bag_offset)
            .take(visible)
            .enumerate()
        {
            let rect = Rect::new(x, y + row as f32 * ROW_H, w, ROW_H);
            let picked = self.focus == Focus::Bag && i == self.bag;
            let id = WidgetId(ROW_BASE_ID + BAG_ROW_OFFSET + row as u32);
            let resp = item_row(ui, id, rect, picked, item, &names(item), None);
            if resp.clicked() {
                self.focus = Focus::Bag;
                self.bag = i;
            }
            if resp.double_clicked() {
                wear = Some(*item);
            }
        }

        match self.focus {
            Focus::Slots if (keys.enter || keys.right) && !bag.is_empty() => {
                self.focus = Focus::Bag;
            }
            Focus::Bag if keys.left => self.focus = Focus::Slots,
            Focus::Bag if keys.enter => wear = bag.get(self.bag).copied(),
            _ => {}
        }
        if let Some(item) = wear {
            events.push(equip(item, location));
            self.focus = Focus::Slots;
        }
        false
    }

    /// The More tab: a list of the windows with the rest; true once one opens
    fn more(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        keys: &Keys,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let list = Rect::new(area.x, area.y + TABS_H, area.w, area.h - TABS_H);
        let Some(i) = frame::list(ui, list, MORE_W, &MORE, &mut self.slot, keys) else {
            return false;
        };
        let window = if i == 0 {
            GameEvent::ToggleEquipment
        } else {
            GameEvent::ToggleEquipmentProperties
        };
        events.push(GameEvent::OpenWindow(Box::new(window)));
        true
    }
}

/// sx: the More tab's title picker: "Title" and the one worn, then "No title" and each title the character has (from
/// its claimed achievements) as rows; `focus` the controller's row (0 "No title"), `enter` A pressed on a row.
/// Returns the title to wear (0 for none) when a row is tapped or chosen and it is not the one worn
fn title_pane(ui: &mut UiFrame, ctx: &BuildCtx, pane: Rect, touch: f32, focus: Option<usize>, enter: Option<usize>) -> Option<i32> {
    use crate::glass;
    let titles = &ctx.character.titles;
    let name = |id: i32| ctx.data.titles.name(id).to_string();
    glass::face(ui, pane, 16.0);
    let inner = glass::inset(pane, 14.0);
    let worn = if titles.current == 0 { "None".to_string() } else { name(titles.current) };
    glass::text_bold(ui, inner.x, glass::baseline(ui, inner.y, glass::BODY), "Title", glass::INK, glass::BODY);
    let worn = glass::fit(ui, &worn, inner.w * 0.6, 1.0);
    glass::text_right(ui, inner.x + inner.w, glass::baseline(ui, inner.y, glass::BODY), &worn, glass::INK_SOFT, 1.0);
    let mut y = inner.y + glass::line(ui, glass::BODY) + 10.0;
    let rows: Vec<(i32, String)> = std::iter::once((0, "No title".to_string())).chain(titles.owned().iter().map(|&t| (t, name(t)))).collect();
    if rows.len() == 1 {
        let note = "Claim achievements in the Journal to earn titles.";
        for line in glass::wrap(ui, note, inner.w, 0.9) {
            glass::text(ui, inner.x, glass::baseline(ui, y, 0.9), &line, glass::INK_SOFT, 0.9);
            y += glass::line(ui, 0.9);
        }
        y += 6.0;
    }
    let rh = touch.max(44.0);
    let fit = (((inner.y + inner.h - y) + 6.0) / (rh + 6.0)).floor().max(1.0) as usize;
    let first = focus.map_or(0, |f| f.saturating_sub(fit - 1)).min(rows.len().saturating_sub(fit));
    let mut wear = None;
    for (k, (id, label)) in rows.iter().enumerate().skip(first).take(fit) {
        let r = Rect::new(inner.x, y, inner.w, rh);
        y += rh + 6.0;
        let on = *id == titles.current;
        // the screen's rows after the More tab's two buttons
        let resp = ui.interact(WidgetId(super::ROW_BASE_ID + (MORE.len() + k) as u32), r);
        glass::row(ui, r, focus == Some(k));
        let b = glass::baseline_in(ui, r, 1.0);
        let label = glass::fit(ui, label, r.w - 70.0, 1.0);
        glass::text(ui, r.x + 14.0, b, &label, if on { glass::INK } else { glass::INK_SOFT }, 1.0);
        if on {
            glass::text_right(ui, r.x + r.w - 14.0, b, "Worn", glass::GOOD, 0.9);
        }
        if (resp.clicked() || enter == Some(k)) && !on {
            wear = Some(*id);
        }
    }
    wear
}

// --- iOS: the glass equipment screen: the slots in two columns of large rows (each with its item's icon on a tile),
// the tabs over a warm pane at the right with the picked slot's item, what in the bag fits it as tiles, and the
// actions (Equip, Remove) as big buttons
impl Equipment {
    #[allow(clippy::too_many_arguments)]
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        s: &frame::Sheet,
        keys: &Keys,
        hints: &[Hint],
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        use crate::glass;
        use super::item_detail::glass_summary;
        let area = s.content;
        let touch = s.row();
        let gap = s.gap;
        let mut keys = *keys;
        // pI-3: upright the tabs run across the top, the slots under them and the pane under the slots
        let (left, pane) = if s.narrow {
            let body = Rect::new(area.x, area.y + touch + gap, area.w, area.h - touch - gap);
            s.split(body, 0.42, 320.0, 440.0, 0.46)
        } else {
            // fx2 (rv2 F27): the tabs over the list they change (the slots), as Items and Skills; the pane the height.
            // The paper doll (Gear, Costume) takes half the width: the slots at its sides, the character between
            let (left, side) = if self.tab < SETS_TAB {
                s.split(area, 0.5, 380.0, 580.0, 0.0)
            } else {
                s.split(area, 0.42, 320.0, 440.0, 0.0)
            };
            (Rect::new(left.x, area.y + touch + gap, left.w, area.h - touch - gap), side)
        };
        let (tabs_x, tabs_w) = if s.narrow { (area.x, area.w) } else { (left.x, left.w) };

        // the tabs, over the slots
        let tab_w = ((tabs_w - (TABS.len() as f32 - 1.0) * 8.0) / TABS.len() as f32).floor();
        let mut clicked = None;
        for (i, label) in TABS.iter().enumerate() {
            let r = Rect::new(tabs_x + i as f32 * (tab_w + 8.0), area.y, tab_w, touch);
            if glass::tab(ui, WidgetId(super::TAB_BASE_ID + i as u32), r, label, i == self.tab) {
                clicked = Some(i);
            }
        }
        let tab = frame::switch_tab(&keys, self.tab, TABS.len(), clicked);
        if tab != self.tab {
            *self = Self { tab, ..Self::default() };
        }
        if self.tab == SETS_TAB {
            self.sets_glass(ui, ctx, left, pane, touch, &mut keys, hints, textures, events);
            return false;
        }
        if self.tab == MORE_TAB {
            // ux: the two rows say it; sx: the pane beside them is the title picker (the titles of the claimed
            // achievements, "No title" first): a tap or A wears one (0x0a2e)
            let titles = &ctx.character.titles;
            let owned = titles.owned();
            self.slot = frame::step(&keys, self.slot, MORE.len() + 1 + owned.len());
            let mut open = keys.enter.then_some(self.slot);
            // fx2 (rv2 F49): list rows with a chevron (they open another page), not two full-width buttons
            let bh = touch;
            for (i, label) in MORE.iter().enumerate() {
                let r = Rect::new(left.x, left.y + i as f32 * (bh + 6.0), left.w, bh);
                let resp = ui.interact(WidgetId(ROW_BASE_ID + i as u32), r);
                glass::row(ui, r, i == self.slot);
                let label = glass::fit(ui, label, r.w - 40.0, 1.0);
                glass::text(ui, r.x + 12.0, glass::baseline_in(ui, r, 1.0), &label, glass::INK, 1.0);
                glass::chevron(ui, r.x + r.w - 16.0, r.y + r.h / 2.0, 1.0, 0.0, (r.h * 0.18).floor(), glass::INK_SOFT);
                if resp.clicked() {
                    open = Some(i);
                }
            }
            if let Some(wear) = title_pane(ui, ctx, pane, touch, self.slot.checked_sub(MORE.len()), open.and_then(|i| i.checked_sub(MORE.len()))) {
                events.push(GameEvent::RequestChangeTitle { title_id: wear });
                return false;
            }
            let Some(i) = open.filter(|&i| i < MORE.len()) else {
                return false;
            };
            let window = if i == 0 { GameEvent::ToggleEquipment } else { GameEvent::ToggleEquipmentProperties };
            events.push(GameEvent::OpenWindow(Box::new(window)));
            return true;
        }

        let table = slots(self.tab);
        let inv = &ctx.character.inventory;
        let names = |item: &Item| display_name(ctx.data, &ctx.character.char_names, item);
        let worn_in = |loc| inv.equipped_in_slot(loc);
        // st: the worn equipment's sets: a gold star on a slot whose item completes one
        let worn_ids = nostalre_game::item_sets::worn_ids(inv.all_items());
        let sets_of = |item: &Item| crate::item_sets::sets(ctx.data, item.item_id, &worn_ids);

        glass::face(ui, pane, 16.0);
        // the pane's actions first: their taps are this frame's keys ("choose" is a tap on the bag's tiles here)
        let shown_hints: Vec<Hint> = hints.iter().copied().filter(|h| h.label != "choose").collect();
        let buttons = Rect::new(pane.x + 14.0, pane.y + pane.h - 14.0 - touch, pane.w - 28.0, touch);
        if let Some(key) = frame::glass_actions(ui, buttons, &shown_hints) {
            keys.press(key);
        }

        // d20: with a controller the slots are the grid they are drawn in (two columns): up/down in a column,
        // left/right across; right from the right column goes on to the bag (below)
        let per_col_nav = table.len().div_ceil(2);
        let mut to_bag = false;
        if self.focus == Focus::Slots && ui.ctx.pad_labels {
            let (col, row) = (self.slot / per_col_nav, self.slot % per_col_nav);
            let col_len = |c: usize| if c == 0 { per_col_nav.min(table.len()) } else { table.len() - per_col_nav };
            if keys.up {
                self.slot = col * per_col_nav + row.checked_sub(1).unwrap_or(col_len(col) - 1);
            } else if keys.down {
                self.slot = col * per_col_nav + (row + 1) % col_len(col);
            } else if keys.right && col == 0 {
                self.slot = per_col_nav + row.min(col_len(1) - 1);
            } else if keys.left && col == 1 {
                self.slot = row;
            } else if keys.right && col == 1 {
                to_bag = true;
            }
            keys.up = false;
            keys.down = false;
            keys.left = false;
            keys.right = to_bag;
        } else if self.focus == Focus::Slots {
            self.slot = frame::step(&keys, self.slot, table.len());
        }
        let location = table[self.slot.min(table.len() - 1)].1;
        let bag = fits(inv, location);
        if self.focus == Focus::Bag {
            self.bag = frame::step(&keys, self.bag, bag.len());
        }
        self.bag = self.bag.min(bag.len().saturating_sub(1));
        if bag.is_empty() {
            self.focus = Focus::Slots;
        }

        // the slots: two columns
        let per_col = table.len().div_ceil(2);
        let rgap = 6.0;
        let col_gap = 10.0;
        let rh = ((left.h - rgap * (per_col as f32 - 1.0)) / per_col as f32).min(touch * 1.3).floor();
        let cw = ((left.w - col_gap) / 2.0).floor();
        let mut remove = None;
        let weapon_mask = InventoryData::slot_mask(EquipmentLocation::HandRight);
        // fx2 (rv2 F27): in landscape the paper doll: the slots as icons down both sides with their names toward the
        // middle, the character standing between (the client draws the sprite at `self.doll`); upright, or where the
        // middle would be too narrow, the rows as before. Same ids, same D-pad walk (two columns)
        let label_w = table.iter().map(|(l, _)| glass::measure(ui, l, DOLL_LABEL)).fold(0.0_f32, f32::max).ceil();
        let doll_label_h = glass::line(ui, DOLL_LABEL_UNDER);
        let doll = if s.narrow { None } else { doll_layout(left, table.len(), touch * 1.3, label_w, touch, doll_label_h) };
        if let Some((_, mid, _)) = &doll {
            let stage = glass::inset(*mid, 4.0);
            glass::face(ui, stage, 14.0);
            // the character's room: its feet a little above the floor, the sprite fitted into it
            let room = Rect::new(stage.x + 8.0, stage.y + 12.0, stage.w - 16.0, stage.h - 36.0);
            self.doll = Some((ui.draw_calls.len(), room));
        }
        for (i, &(label, loc)) in table.iter().enumerate() {
            if let Some((cells, _, under)) = &doll {
                let r = cells[i];
                let resp = ui.interact(WidgetId(ROW_BASE_ID + i as u32), r);
                let picked = i == self.slot;
                if resp.clicked() {
                    self.slot = i;
                    self.focus = Focus::Slots;
                }
                let worn = worn_in(loc);
                let left_side = i < per_col;
                let t = if left_side { Rect::new(r.x, r.y, r.h, r.h) } else { Rect::new(r.x + r.w - r.h, r.y, r.h, r.h) };
                let weapon_in_shield =
                    loc == EquipmentLocation::HandLeft && worn.is_some_and(|w| w.wear_state & weapon_mask != 0);
                match worn {
                    Some(item) if !weapon_in_shield => {
                        let path = item.icon_path();
                        if let Some(p) = &path {
                            textures.want(p);
                        }
                        frame::glass_item_tile(ui, t, path, [1.0; 4], None, picked);
                        if sets_of(item).iter().any(|s| s.complete()) {
                            let star = (t.h * 0.14).floor();
                            crate::bag_view::star(ui, t.x + t.w - 4.0 - star, t.y + 4.0 + star, star, crate::item_sets::SET_GOLD, true);
                        }
                    }
                    _ => {
                        glass::tile(ui, t, picked);
                        if !weapon_in_shield {
                            slot_outline(ui, t, loc);
                        }
                    }
                }
                if picked {
                    glass::push(ui, glass::rounded_ring(glass::inset(t, -3.0), 10.0, 3.0, glass::rgba(40, 110, 236, 1.0)));
                }
                if *under {
                    // fx2: the name under the icon, centred, as wide as the icon and its gap
                    let ink = if worn.is_some() { glass::INK } else { glass::INK_FAINT };
                    let name = glass::fit(ui, label, r.w + 4.0, DOLL_LABEL_UNDER);
                    let nw = glass::measure(ui, &name, DOLL_LABEL_UNDER);
                    glass::text(ui, (r.x + (r.w - nw) / 2.0).floor(), glass::baseline(ui, r.y + r.h + 1.0, DOLL_LABEL_UNDER), &name, ink, DOLL_LABEL_UNDER);
                    if resp.double_clicked() {
                        remove = worn;
                    }
                    continue;
                }
                // the slot's name toward the middle, its worn piece faint under it when there is room
                let lx = if left_side { t.x + t.w + 8.0 } else { r.x };
                let lw = r.w - t.w - 8.0;
                let ink = if worn.is_some() { glass::INK } else { glass::INK_FAINT };
                let name = glass::fit(ui, label, lw, DOLL_LABEL);
                let nw = glass::measure(ui, &name, DOLL_LABEL);
                let nx = if left_side { lx } else { lx + lw - nw };
                glass::text(ui, nx, glass::baseline_in(ui, t, DOLL_LABEL), &name, ink, DOLL_LABEL);
                if resp.double_clicked() {
                    remove = worn;
                }
                continue;
            }
            let (col, row) = (i / per_col, i % per_col);
            let r = Rect::new(left.x + col as f32 * (cw + col_gap), left.y + row as f32 * (rh + rgap), cw, rh);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + i as u32), r);
            let picked = i == self.slot;
            glass::row(ui, r, picked);
            if resp.clicked() {
                self.slot = i;
                self.focus = Focus::Slots;
            }
            let t = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            let worn = worn_in(loc);
            let weapon_in_shield =
                loc == EquipmentLocation::HandLeft && worn.is_some_and(|w| w.wear_state & weapon_mask != 0);
            let tx = t.x + t.w + 10.0;
            let tw = r.x + r.w - 8.0 - tx;
            let two = glass::line(ui, 0.9) + glass::line(ui, 1.0);
            let y0 = r.y + ((r.h - two) / 2.0).floor();
            glass::text(ui, tx, glass::baseline(ui, y0, 0.9), label, glass::INK_SOFT, 0.9);
            let ny = glass::baseline(ui, y0 + glass::line(ui, 0.9), 1.0);
            match worn {
                Some(_) if weapon_in_shield => {
                    glass::tile(ui, t, false);
                    glass::text(ui, tx, ny, "Two-handed weapon", glass::INK_FAINT, 1.0);
                }
                Some(item) => {
                    let path = item.icon_path();
                    if let Some(p) = &path {
                        textures.want(p);
                    }
                    frame::glass_item_tile(ui, t, path, [1.0; 4], None, false);
                    let complete = sets_of(item).iter().any(|s| s.complete());
                    let star = if complete { (glass::line(ui, 1.0) * 0.36).floor() } else { 0.0 };
                    let name = glass::fit_bold(ui, &names(item), tw - if complete { 2.0 * star + 8.0 } else { 0.0 }, 1.0);
                    glass::text_bold(ui, tx, ny, &name, glass::INK, 1.0);
                    if complete {
                        crate::bag_view::star(ui, r.x + r.w - 8.0 - star, r.y + 8.0 + star, star, crate::item_sets::SET_GOLD, true);
                    }
                }
                None => {
                    glass::tile(ui, t, false);
                    slot_outline(ui, t, loc);
                    glass::text(ui, tx, ny, "Empty", glass::INK_FAINT, 1.0);
                }
            }
            if resp.double_clicked() {
                remove = worn;
            }
        }
        if keys.remove && self.focus == Focus::Slots {
            remove = worn_in(location);
        }
        if let Some(item) = remove {
            events.push(GameEvent::RequestUnequipItem { index: item.index });
        }

        // the pane: the shown item, the bag's fitting items
        let pad = 16.0;
        let (px, pw) = (pane.x + pad, pane.w - 2.0 * pad);
        let shown = match self.focus {
            Focus::Slots => worn_in(location),
            Focus::Bag => bag.get(self.bag).copied(),
        };
        let mut y = pane.y + pad;
        let caption = if self.focus == Focus::Bag { format!("To put on: {}", table[self.slot].0) } else { table[self.slot].0.to_string() };
        glass::text_bold(ui, px, glass::baseline(ui, y, 1.0), &caption, glass::INK_SOFT, 1.0);
        y += glass::line(ui, 1.0) + 6.0;
        let acc = Some(InventoryData::slot_mask(location));
        match shown {
            Some(item) => {
                let producers = &ctx.character.char_names;
                // fx2 (rv2 F26): its numbers, and on a piece from the bag each against what is worn there. fy2 (rv4 W5,
                // U8): "Slots 3" left out (the card circles show them); a worn piece's numbers on one line beside its
                // name, in place of its kind (the pane's title says it), so the bag gets the rows
                let worn_one = self.focus == Focus::Slots;
                let lines: Vec<_> = crate::compare::item_key_lines(ctx.character, item, acc, worn_one)
                    .into_iter()
                    .filter(|l| !l.text().starts_with("Slots"))
                    .collect();
                let joined = worn_one.then(|| lines.iter().take(4).map(|l| l.text()).collect::<Vec<_>>().join(" · "));
                y = glass_summary(ui, ctx.data, producers, item, px, y, pw, textures, events, joined.as_deref());
                let lh = glass::line(ui, 1.0);
                for line in lines.iter().take(if worn_one { 0 } else { 4 }) {
                    glass::text(ui, px, glass::baseline(ui, y, 1.0), &line.text(), glass::INK, 1.0);
                    if line.delta() != 0 {
                        crate::compare::delta_pub(ui, px + pw, y, line.delta(), false, 1.0);
                    }
                    y += lh + 2.0;
                }
                // st: the item's sets: "Morrigane set 2/4", a complete one lit gold with its star
                for set in sets_of(item).iter().take(2) {
                    let done = set.complete();
                    let star = (lh * 0.36).floor();
                    let title = if done { format!("{} · complete", set.title()) } else { set.title() };
                    let title = glass::fit_bold(ui, &title, pw - 2.0 * star - 10.0, 1.0);
                    crate::bag_view::star(ui, px + star, y + lh / 2.0, star, if done { crate::item_sets::SET_GOLD } else { glass::INK_FAINT }, done);
                    let ink = if done { crate::item_sets::SET_GOLD } else { glass::INK_SOFT };
                    glass::text_bold(ui, px + 2.0 * star + 8.0, glass::baseline(ui, y, 1.0), &title, ink, 1.0);
                    y += lh + 2.0;
                }
            }
            None => {
                glass::text(ui, px, glass::baseline(ui, y, glass::BODY), "Nothing worn here", glass::INK_FAINT, glass::BODY);
                y += glass::line(ui, glass::BODY) + 8.0;
            }
        }
        let y = frame::glass_section(ui, px - 4.0, y + 4.0, pw + 4.0, "In your bag");
        if bag.is_empty() {
            let strip = Rect::new(px, y, pw, touch);
            glass::text(ui, px, glass::baseline_in(ui, strip, 1.0), "Nothing in your bag fits here", glass::INK_FAINT, 1.0);
        } else {
            // fx2 (rv2 F47): the pieces as rows (icon, name, the key number against what is worn), ending 12 units
            // above the pane's buttons; a finger drags them (the arrows with a controller)
            let rgap = 6.0;
            let row_h = touch;
            let list = Rect::new(px, y, pw, (buttons.y - 12.0 - y).max(row_h));
            let fit = (((list.h + rgap) / (row_h + rgap)).floor() as usize).max(1);
            if self.focus == Focus::Bag {
                self.bag_offset = crate::glass_sheet::in_view(self.bag_offset, self.bag, fit);
            }
            let gutter = glass::list_gutter(ui);
            self.bag_offset = glass::scroll_by(ui, super::BAG_SCROLL, list, gutter, (self.bag_offset, fit, bag.len()), 1);
            let rw = if bag.len() > fit { list.w - gutter - 6.0 } else { list.w };
            let mut wear = None;
            for (k, (i, item)) in bag.iter().enumerate().skip(self.bag_offset).take(fit).enumerate() {
                let r = Rect::new(list.x, list.y + k as f32 * (row_h + rgap), rw, row_h);
                let resp = ui.interact(WidgetId(ROW_BASE_ID + BAG_ROW_OFFSET + k as u32), r);
                let picked = self.focus == Focus::Bag && i == self.bag;
                glass::row(ui, r, picked);
                let path = item.icon_path();
                if let Some(p) = &path {
                    textures.want(p);
                }
                let t = Rect::new(r.x + 4.0, r.y + 4.0, r.h - 8.0, r.h - 8.0);
                frame::glass_item_tile(ui, t, path, [1.0; 4], None, false);
                // the first key number against what is worn ("DEF 3 → 5 ▲2"), on the right
                let key = crate::compare::item_key_lines(ctx.character, item, acc, false).into_iter().next();
                let mut right = r.x + r.w - 10.0;
                if let Some(line) = key {
                    let d = line.delta();
                    let dw = if d != 0 { glass::measure_bold(ui, &format!("{}", d.abs()), 0.9) + glass::line(ui, 0.9) * 0.6 + 8.0 } else { 0.0 };
                    if d != 0 {
                        crate::compare::delta_pub(ui, right, glass::baseline_in(ui, r, 0.9) - glass::line(ui, 0.9) * 0.8, d, false, 0.9);
                    }
                    let text = format!("{} {}", line.label, line.now);
                    let tw = glass::measure(ui, &text, 0.9);
                    glass::text(ui, right - dw - tw, glass::baseline_in(ui, r, 0.9), &text, glass::INK_SOFT, 0.9);
                    right -= dw + tw + 12.0;
                }
                let name_x = t.x + t.w + 10.0;
                let name = glass::fit_bold(ui, &names(item), (right - name_x).max(20.0), 1.0);
                glass::text_bold(ui, name_x, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
                if resp.clicked() {
                    self.focus = Focus::Bag;
                    self.bag = i;
                }
                if resp.double_clicked() {
                    wear = Some(*item);
                }
            }
            match self.focus {
                Focus::Slots if keys.enter || keys.right => self.focus = Focus::Bag,
                Focus::Bag if keys.left => self.focus = Focus::Slots,
                Focus::Bag if keys.enter => wear = bag.get(self.bag).copied(),
                _ => {}
            }
            if let Some(item) = wear {
                events.push(equip(item, location));
                self.focus = Focus::Slots;
            }
        }
        false
    }
}

// --- mH-3: the Sets tab: five gear sets (nostalre_game::loadout), the picked one's pieces with where each is
// (worn, in the bag, missing) and its actions: Equip (A), Save worn (X), Clear (Y), Rename (R3 / the pill)
use nostalre_game::loadout::{Loadout, SETS};

/// A set's row label (desktop list)
fn set_label(ctx: &BuildCtx, i: usize) -> String {
    match ctx.character.loadouts.get(i) {
        Some(set) => format!("{} ({})", set.name, set.summary()),
        None => format!("Set {} (empty)", i + 1),
    }
}

fn sets_footer(ctx: &BuildCtx, slot: usize, renaming: bool) -> (String, Vec<Hint>) {
    if renaming {
        return ("Type the set's name.".into(), vec![Hint::tap("Enter", "keep", Key::Enter), Hint::CANCEL]);
    }
    let set = ctx.character.loadouts.get(slot);
    let mut hints = vec![Hint::MOVE, Hint::TABS];
    if set.is_some() {
        hints.push(Hint::tap("Enter", "equip", Key::Enter));
    }
    hints.push(Hint::tap("S", if set.is_some() { "save worn" } else { "save" }, Key::ToBar));
    if set.is_some() {
        hints.push(Hint::tap("Del", "clear", Key::Remove));
    }
    hints.push(Hint::BACK);
    let help = match set {
        Some(set) => format!("{}: {}. Equip puts it on from your bag.", set.name, set.summary()),
        None => format!("Set {} is empty: Save keeps what you wear now.", slot + 1),
    };
    (help, hints)
}

/// The keys every Sets page shares: Enter (or `equip`) puts the set on, S saves what is worn, Delete clears
fn sets_keys(ctx: &BuildCtx, slot: usize, keys: &Keys, equip: bool, events: &mut Vec<GameEvent>) {
    let has = ctx.character.loadouts.get(slot).is_some();
    let slot = slot as u8;
    if equip && has {
        events.push(GameEvent::LoadoutEquip { slot });
    }
    if keys.to_bar {
        events.push(GameEvent::LoadoutSave { slot });
    }
    if keys.remove && has {
        events.push(GameEvent::LoadoutClear { slot });
    }
}

/// Where a set's piece is now
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    Worn,
    Bag,
    Missing,
}

fn where_is(inv: &InventoryData, piece: &nostalre_game::loadout::Piece) -> Where {
    let items = inv.all_items();
    if items.iter().any(|i| i.item_id == piece.item_id && i.wear_state == piece.location) {
        Where::Worn
    } else if items.iter().any(|i| i.item_id == piece.item_id && !i.is_equipped() && i.count > 0) {
        Where::Bag
    } else {
        Where::Missing
    }
}

impl Equipment {
    #[allow(clippy::too_many_arguments)]
    fn sets_glass(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        left: Rect,
        pane: Rect,
        touch: f32,
        keys: &mut Keys,
        hints: &[Hint],
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        let sets = &ctx.character.loadouts;
        let inv = &ctx.character.inventory;
        glass::face(ui, pane, 16.0);
        // typing a name: the field has the keys; Enter (or the footer's keep) keeps it
        if let Some(input) = &mut self.renaming {
            if keys.enter || ui.ctx.key_enter {
                let name = input.text.clone();
                self.renaming = None;
                events.push(GameEvent::LoadoutRename { slot: self.slot as u8, name });
            }
            *keys = Keys::default();
        } else {
            let buttons = Rect::new(pane.x + 14.0, pane.y + pane.h - 14.0 - touch, pane.w - 28.0, touch);
            if let Some(key) = frame::glass_actions(ui, buttons, hints) {
                keys.press(key);
            }
            self.slot = frame::step(keys, self.slot, SETS);
        }

        // the five sets down the left
        let rgap = 8.0;
        let rh = ((left.h - rgap * (SETS as f32 - 1.0)) / SETS as f32).min(touch * 1.6).floor();
        let mut equip = keys.enter;
        for i in 0..SETS {
            let r = Rect::new(left.x, left.y + i as f32 * (rh + rgap), left.w, rh);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + i as u32), r);
            glass::row(ui, r, i == self.slot);
            if resp.clicked() && self.renaming.is_none() {
                self.slot = i;
            }
            if resp.double_clicked() && self.renaming.is_none() {
                self.slot = i;
                equip = true;
            }
            let set = sets.get(i);
            let two = glass::line(ui, 1.0) + (r.h * 0.42).floor();
            // ux: an empty set is its name alone, faint and centred in its row (no "Empty" under it)
            let y0 = if set.is_some() { r.y + ((r.h - two) / 2.0).floor().max(4.0) } else { r.y + ((r.h - glass::line(ui, 1.0)) / 2.0).floor() };
            let name = set.map_or_else(|| format!("Set {}", i + 1), |s| s.name.clone());
            let name = glass::fit_bold(ui, &name, r.w * 0.6, 1.0);
            glass::text_bold(ui, r.x + 14.0, glass::baseline(ui, y0, 1.0), &name, if set.is_some() { glass::INK } else { glass::INK_FAINT }, 1.0);
            match set {
                Some(set) => {
                    // the pieces' icons in a strip under the name
                    let s = (r.h * 0.42).floor().min(34.0);
                    let iy = y0 + glass::line(ui, 1.0);
                    let n = (((r.w - 28.0) / (s + 4.0)).floor() as usize).max(1);
                    for (k, piece) in set.pieces.iter().take(n).enumerate() {
                        let t = Rect::new(r.x + 14.0 + k as f32 * (s + 4.0), iy, s, s);
                        let path = icon_of(ctx, piece.item_id);
                        if let Some(p) = &path {
                            textures.want(p);
                            let tint = if where_is(inv, piece) == Where::Missing { [1.0, 1.0, 1.0, 0.35] } else { [1.0; 4] };
                            glass::image(ui, t, nostalre_ui::draw::TextureRef::Named(p.clone().into()), tint);
                        }
                    }
                    let note = set.summary();
                    glass::text_right(ui, r.x + r.w - 14.0, glass::baseline(ui, y0, 0.85), &note, glass::INK_SOFT, 0.85);
                }
                None => {}
            }
        }

        // the pane: the picked set's name (Rename), its pieces
        let pad = 16.0;
        let (px, pw) = (pane.x + pad, pane.w - 2.0 * pad);
        let mut y = pane.y + pad;
        let set: Option<&Loadout> = sets.get(self.slot);
        let title_h = touch.min(48.0);
        match &mut self.renaming {
            Some(input) => {
                let field = Rect::new(px, y, pw, title_h);
                glass::field(ui, super::SET_NAME_ID, field, input);
            }
            None => {
                let name = set.map_or_else(|| format!("Set {}", self.slot + 1), |s| s.name.clone());
                let rename_w = if set.is_some() { (glass::measure_bold(ui, "Rename", 0.85) + 28.0).ceil() } else { 0.0 };
                let name = glass::fit_bold(ui, &name, pw - rename_w - 10.0, glass::TITLE);
                glass::text_bold(ui, px, glass::baseline_in(ui, Rect::new(px, y, pw, title_h), glass::TITLE), &name, glass::INK, glass::TITLE);
                if set.is_some() {
                    let h = (title_h * 0.75).floor();
                    let r = Rect::new(px + pw - rename_w, y + ((title_h - h) / 2.0).floor(), rename_w, h);
                    if ui.ctx.pad_labels {
                        crate::pad_glyph::hint(ui, crate::pad_glyph::PadStyle::Xbox, &[crate::pad_glyph::PadGlyph::R3], r.x, r.y + r.h / 2.0, 18.0, "Rename", glass::INK_SOFT, 0.85, 1.0);
                    } else if glass::button_scaled(ui, super::SET_RENAME_ID, r, "Rename", glass::Kind::Secondary, true, 0.85) {
                        keys.compare = true;
                    }
                }
            }
        }
        y += title_h + 8.0;
        if keys.compare && set.is_some() && self.renaming.is_none() {
            let mut input = nostalre_ui::text_input::TextInput::new(nostalre_game::loadout::NAME_MAX, false);
            // an empty field: the new name is typed from scratch (empty keeps "Set N")
            self.renaming = Some(input);
            ui.set_focus(super::SET_NAME_ID);
        }
        match set {
            Some(set) => {
                let names = |id: u32| ctx.data.item_name.as_ref().map(|t| t.get_name_or_id(id));
                let lh = (glass::line(ui, glass::BODY) + 10.0).max(touch * 0.8).floor();
                let bottom = pane.y + pane.h - 14.0 - touch - 10.0;
                let fit = (((bottom - y) / lh).floor() as usize).max(1);
                for piece in set.pieces.iter().take(fit) {
                    let r = Rect::new(px, y, pw, lh);
                    let s = (lh - 8.0).min(32.0);
                    if let Some(p) = icon_of(ctx, piece.item_id) {
                        textures.want(&p);
                        glass::image(ui, Rect::new(r.x, r.y + ((lh - s) / 2.0).floor(), s, s), nostalre_ui::draw::TextureRef::Named(p.into()), [1.0; 4]);
                    }
                    let (word, ink) = match where_is(inv, piece) {
                        Where::Worn => ("worn", glass::rgba(40, 140, 70, 1.0)),
                        Where::Bag => ("in bag", glass::INK_SOFT),
                        Where::Missing => ("missing", crate::compare::BAD),
                    };
                    let ww = glass::measure_bold(ui, word, 0.85);
                    glass::text_bold(ui, r.x + r.w - ww, glass::baseline_in(ui, r, 0.85), word, ink, 0.85);
                    let mut name = if piece.name.is_empty() { names(piece.item_id).unwrap_or_else(|| format!("Item {}", piece.item_id)) } else { piece.name.clone() };
                    if piece.refine > 0 {
                        name = format!("+{} {name}", piece.refine);
                    }
                    let name = glass::fit(ui, &name, r.w - s - 20.0 - ww, glass::BODY);
                    glass::text(ui, r.x + s + 10.0, glass::baseline_in(ui, r, glass::BODY), &name, glass::INK, glass::BODY);
                    y += lh;
                }
                if set.pieces.len() > fit {
                    glass::text(ui, px, glass::baseline(ui, y, 0.85), &format!("and {} more", set.pieces.len() - fit), glass::INK_FAINT, 0.85);
                }
            }
            // ux: an empty set shows nothing but its Save
            None => {}
        }
        if self.renaming.is_none() {
            sets_keys(ctx, self.slot, keys, equip, events);
        }
    }
}

/// An item's icon by its id (the client's resource table)
fn icon_of(ctx: &BuildCtx, item_id: u32) -> Option<String> {
    ctx.data
        .item_resource
        .as_ref()
        .and_then(|t| t.get_resource_name_for(item_id, true))
        .map(nostalre_resources::ui::item::icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fx2 (rv2 F27): the paper doll on a phone on its side (the left half of the menu's content under the tabs):
    /// eleven gear slots down both sides, inside the area, apart, never under a finger's 66 units (two columns a side
    /// with the names under when one would be shorter), the character's room between them; too narrow (upright's
    /// width) falls back to the rows
    #[test]
    fn the_paper_doll_puts_the_slots_at_the_sides_and_the_character_between() {
        let touch = 66.0;
        let label_h = 18.0;
        for (area, two) in [(Rect::new(186.0, 164.0, 452.0, 396.0), true), (Rect::new(30.0, 190.0, 470.0, 420.0), true), (Rect::new(100.0, 140.0, 520.0, 380.0), true), (Rect::new(100.0, 140.0, 520.0, 400.0), true), (Rect::new(80.0, 120.0, 580.0, 560.0), false)] {
            let (cells, mid, under) = doll_layout(area, GEAR.len(), touch * 1.3, 100.0, touch, label_h).expect("fits");
            assert_eq!(under, two, "{area:?}");
            assert_eq!(cells.len(), GEAR.len());
            for (i, c) in cells.iter().enumerate() {
                let bottom = c.y + c.h + if under { label_h } else { 0.0 };
                assert!(c.x >= area.x && c.x + c.w <= area.x + area.w + 0.5 && c.y >= area.y && bottom <= area.y + area.h + 0.5, "{i}: {c:?}");
                assert!(c.h >= touch && c.w >= touch, "{i}: {c:?} under a finger");
                assert!(c.x + c.w <= mid.x || c.x >= mid.x + mid.w, "{i} overlaps the character: {c:?} {mid:?}");
                for d in cells.iter().skip(i + 1) {
                    let apart = c.x + c.w <= d.x || d.x + d.w <= c.x || bottom <= d.y || d.y + d.h + if under { label_h } else { 0.0 } <= c.y;
                    assert!(apart, "{c:?} {d:?}");
                }
            }
            assert!(mid.w >= DOLL_MIN_MID);
            // the D-pad's two halves: the first on the left, the rest on the right; down the first half's column
            // goes down the screen
            let per_col = GEAR.len().div_ceil(2);
            assert!(cells[0].x < mid.x && cells[per_col].x > mid.x);
            assert!(cells[1].y > cells[0].y);
        }
        assert!(doll_layout(Rect::new(0.0, 0.0, 360.0, 400.0), GEAR.len(), touch * 1.3, 100.0, touch, label_h).is_none());
    }

    fn accessory(index: u16) -> Item {
        let mut item = Item::from_tables(
            2601,
            models::enums::item::ItemType::Armor,
            &nostalre_game::data_table::DataTable::new(),
        );
        item.index = index;
        item.location = 136;
        item.is_identified = true;
        item
    }

    #[test]
    fn an_accessory_goes_on_the_slot_picked() {
        let ring = accessory(3);
        assert!(matches!(
            equip(&ring, EquipmentLocation::AccessoryLeft),
            GameEvent::RequestEquipItem {
                index: 3,
                location: 8
            }
        ));
        assert!(matches!(
            equip(&ring, EquipmentLocation::AccessoryRight),
            GameEvent::RequestEquipItem {
                index: 3,
                location: 128
            }
        ));
    }
}
