//! Items: the bag by kind, a list on the left, the picked item's description beside it.
//!
//! ig (the glass Items): the storage's icon grid (its cells: count, refine, card / rare corner, stash-mark dot; the
//! All tab in sections under small headers) or a list (rows with the same tile and the name in up to two lines),
//! picked by the Grid / List pill and kept (config.json `items_grid`; at first the grid on a wide screen, the list
//! upright, as storage). Marks of the bag's own: worn equipment (the Equip tab lists it too: a navy ring and an "E"),
//! hotbar items (a small blue bar), favourites (a star), junk (greyed, "junk"). Touch: a tap picks, a hold opens the
//! item's full sheet with its actions (Use / Equip / Take off..., To bar, Drop), a double tap uses a healing item or
//! wears / takes off equipment; anything else (wings, branches, boxes, scrolls) opens the sheet instead, so a
//! double tap never teleports. Controller: the D-pad walks the cells (over the headers), A the main action as
//! before, R3 the comparison (equipment) or the full sheet (anything else).
use super::{MAX_CELLS, ROW_BASE_ID};
use super::bar_picker::ToBar;
use super::frame::{self, COLUMN_GAP, Hint, Key, Keys, ROW_H, TABS_H, Textures};
use super::item_detail::{ItemDetail, display_name, item_row};
use crate::BuildCtx;
use crate::game::hotkey_bar::item_fits;
use crate::game::inventory_window::activate;
use crate::helper::format::format_thousands;
use crate::hud::style;
use nostalre_game::character::Character;
use nostalre_game::event::GameEvent;
use nostalre_game::inventory::InventoryData;
use nostalre_game::item::Item;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

use crate::bag_view::{self, KIND_TABS};
const LIST_SHARE: f32 = 0.52;
const EMPTY: &str = "Nothing of this kind in your bag.";
/// ux: the drop picker's field, slider and Max (amount.rs; the steps, Cancel and Drop are the glass menu's)
pub(super) const DROP_FIELD_ID: WidgetId = WidgetId(15250);
pub(super) const DROP_SLIDER_ID: WidgetId = WidgetId(15251);
pub(super) const DROP_MAX_ID: WidgetId = WidgetId(15252);

#[derive(Default)]
pub(super) struct Items {
    /// mH-1: the kind shown (a bag_view stop: All, Usable, Equip or one of its slots, Cards, Etc, Favourites),
    /// kept in Character's bag prefs (config.json)
    filter: u8,
    picked: usize,
    offset: usize,
    detail: ItemDetail,
    /// How many of a stack to drop, while the player says
    dropping: Option<DropPrompt>,
    /// ux: the drop question's picker (the shared one), following `dropping`
    drop_amount: Option<crate::amount::Amount>,
    /// d26: the gear comparison over the screen (controller: R3; keyboard: C), and whether the picked item has one
    compare_on: bool,
    compare_ok: bool,
    /// d28: the bag's order (Character's bag prefs) and whether an item is picked (the L3 Junk prompt)
    sort: u8,
    has_item: bool,
    /// ig: the view this frame (the grid or the list) and the grid's columns (the last frame's)
    pub(super) grid: bool,
    pub(super) cols: usize,
    /// ig: the rows of cells (or list rows) the last frame showed (tests)
    pub(super) rows_shown: usize,
    /// ig: the glass Items lists the worn equipment on the Equip tab (marked); the desktop's does not
    worn_shown: bool,
    /// ig: an action tapped on a long press's sheet, done on the next frame as Items' own key on that item
    pending: Option<(u16, u32, u8)>,
    /// nm: the new items' keys shown on the tabs opened this visit (cleared when Items is left: `take_seen`), and
    /// the item the cursor was on (a new one it moves onto is seen at once)
    seen: std::collections::BTreeSet<String>,
    pick_seen: Option<(u16, u32)>,
    /// pk: the Porter pill beside Grid / List (the menu's porter tile is shown)
    pub(super) porter: bool,
    /// fx2 (rv2 F14): the picked item (its bag index and id): after an action re-sorts the list (a piece taken off
    /// moves from the worn ones to the bag's), the pick follows the item, not the place
    pick_key: Option<(u16, u32)>,
    /// fx2 (rv2 F24): an item that moves the player was used: the menu closes (take_moved)
    moved: bool,
    /// fx2 (rv2 F13): the picked item's main action (the pane's first button), for the controller's hint row
    primary: Option<Primary>,
    /// fx2 (rv2 F46): the order's menu is open under the Sort pill (its rect)
    sort_open: Option<Rect>,
}

/// The drop question: for the item at `index`, as long as it is still that item
struct DropPrompt {
    index: u16,
    item_id: u32,
    count: i16,
    /// The digits typed so far, which replace the count
    typed: Option<i32>,
}

impl DropPrompt {
    /// The asked item as it now stands; `None` once it is gone or another item took its place
    fn item<'a>(&self, inv: &'a InventoryData) -> Option<&'a Item> {
        inv.get_item(self.index)
            .filter(|i| i.item_id == self.item_id && i.count > 0)
    }

    fn update(&mut self, keys: &Keys, typed: &[char], max: i16) {
        let step = if keys.right {
            1
        } else if keys.left {
            -1
        } else if keys.up {
            10
        } else if keys.down {
            -10
        } else {
            0
        };
        if step != 0 {
            self.typed = None;
        }
        self.count = (self.count + step).clamp(1, max);
        // ux: LT one, RT the whole stack
        if keys.prev_tab {
            (self.count, self.typed) = (1, None);
        }
        if keys.next_tab {
            (self.count, self.typed) = (max, None);
        }
        for digit in typed.iter().filter_map(|c| c.to_digit(10)) {
            let number = (self.typed.unwrap_or(0) * 10 + digit as i32).min(i32::from(max));
            self.typed = Some(number);
            self.count = number.clamp(1, i32::from(max)) as i16;
        }
        self.count = self.count.min(max);
    }
}

/// The bag's weight, as "used / most"
pub(super) fn weight(inv: &InventoryData) -> String {
    crate::helper::format::format_load(inv.weight, inv.max_weight)
}

/// The bag's slots, as "used / all"
pub(super) fn slots(inv: &InventoryData) -> String {
    format!("{} / {}", inv.all_items().len(), inv.slots)
}

/// The top line's note: weight, slots and zeny
pub(super) fn summary(c: &Character) -> String {
    let inv = &c.inventory;
    let mut line = format!(
        "Weight {} · {} slots · {} z",
        weight(inv),
        slots(inv),
        format_thousands(i64::from(inv.zeny))
    );
    // d45: the cart's load beside the bag's
    if c.cart_design.is_some() && c.cart.max_weight > 0 {
        line.push_str(&format!(
            " · Cart {} ({}/{})",
            crate::helper::format::format_load(c.cart.weight, c.cart.max_weight),
            c.cart.count,
            c.cart.max_count
        ));
    }
    line
}

/// s111: the Magnifier (item 611)
const MAGNIFIER: u32 = 611;

/// s111: something to identify with: a Magnifier in the bag, or Item Appraisal learned
pub(super) fn can_identify(c: &Character) -> bool {
    c.inventory.all_items().iter().any(|i| i.item_id == MAGNIFIER && i.count > 0)
        || c.skills
            .get_skill(nostalre_game::skill::SkillEnum::McIdentify)
            .is_some_and(|s| s.level > 0)
}

/// s111: Enter on `item` identifies it: not appraised yet, something to do it with, no window taking the item
/// instead (storage, cart, refine)
pub(super) fn identifies(c: &Character, item: &Item) -> bool {
    !item.is_identified
        && !c.refine.is_open()
        && !c.storage.is_open()
        && !c.cart.is_open()
        && can_identify(c)
}

/// s111: the bag's items not appraised yet (Identify all)
pub(super) fn unidentified(c: &Character) -> Vec<u16> {
    let mut list: Vec<u16> = c
        .inventory
        .all_items()
        .iter()
        .filter(|i| !i.is_identified && i.count > 0)
        .map(|i| i.index)
        .collect();
    list.sort_unstable();
    list
}

/// What Enter does with the item, as `activate` decides it
fn action(c: &Character, item: &Item) -> &'static str {
    if identifies(c, item) {
        "identify"
    } else if item.is_equipped() && !c.refine.is_open() && !c.storage.is_open() {
        "take off"
    } else if c.refine.is_open() {
        "refine"
    } else if c.storage.is_open() {
        "store"
    } else if c.cart.is_open() {
        "to cart"
    } else if item.is_equipment() || item.is_ammunition() {
        "equip"
    } else if item.is_card() {
        "insert"
    } else {
        "use"
    }
}

/// fx2 (rv2 F6): items the player can use (potions, wings, scrolls, boxes, food); an Etc item, a pet egg or a
/// quest item has no Use
pub(super) fn usable(item: &Item) -> bool {
    use nostalre_game::item::ItemType;
    matches!(item.item_type, ItemType::Healing | ItemType::Usable | ItemType::DelayConsume | ItemType::Cash)
}

/// fx2 (rv2 F6, F25): the pane's main action, following the item: its verb on A (use, equip, insert, store...); a
/// worn piece's "Take off" on Y (A shows its details: one stray press never undresses); an Etc item's junk mark
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Primary {
    /// `action`'s verb, the blue one, on Enter / A
    Act(&'static str),
    /// a worn piece: Take off, on Del / Y
    TakeOff,
    /// nothing to use: the junk mark, on J / L3, as the full-size action beside Drop
    Junk,
}

pub(super) fn primary(c: &Character, item: &Item) -> Primary {
    match action(c, item) {
        "take off" => Primary::TakeOff,
        "use" if !usable(item) => Primary::Junk,
        verb => Primary::Act(verb),
    }
}

/// fx2 (rv2 F6): the junk button's word: what a tap makes the item (JunkPill::tap)
pub(super) fn junk_verb(pill: super::item_detail::JunkPill) -> &'static str {
    use super::item_detail::JunkPill;
    match pill {
        JunkPill::Off => "mark junk",
        JunkPill::Marked | JunkPill::Auto => "not junk",
        JunkPill::Never => "junk by rules",
    }
}

/// fx2 (rv2 F24): items that move the player (Fly / Butterfly Wings, their novice and cash kinds, Holy Scroll's
/// teleport, the Wings of Butterfly to a town): the menu closes before the warp, so the new map is not under it
pub(super) const MOVES_PLAYER: [u32; 18] = [
    601, 602, 12003, 12212, 12323, 12324, 12507, 12508, 12509, 12510, 12887, 14582, 14583, 14584, 14585, 23280, 23288, 23338,
];

pub(super) fn moves_player(item: &Item) -> bool {
    MOVES_PLAYER.contains(&item.item_id)
}

/// ig: the sheet's main action's label ("Use", "Take off"...)
pub(super) fn action_label(c: &Character, item: &Item) -> String {
    let a = action(c, item);
    let mut ch = a.chars();
    ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default()
}

/// ig: what a double tap does at once: identify, the open window's move (storage, cart, refine), wear or take off
/// equipment, use a healing item (potions, herbs, food), a card's list; anything else (Fly / Butterfly Wings,
/// branches, boxes, scrolls, etc items) opens the item's sheet instead, where Use is a deliberate tap
pub(super) fn quick_use(c: &Character, item: &Item) -> bool {
    use nostalre_game::item::ItemType;
    identifies(c, item)
        || c.refine.is_open()
        || c.storage.is_open()
        || c.cart.is_open()
        || item.is_equipment()
        || item.is_ammunition()
        || item.is_card()
        || item.item_type == ItemType::Healing
}

/// ig: the item ids on the hotbar (its 36 slots)
pub(super) fn on_bar(c: &Character) -> std::collections::HashSet<u32> {
    use nostalre_game::hotkey::{HOTKEY_TOTAL, HotkeySlotContent};
    (0..HOTKEY_TOTAL)
        .filter_map(|i| match c.hotkeys.get_slot(i) {
            HotkeySlotContent::Item { item_id } => Some(item_id),
            _ => None,
        })
        .collect()
}

/// ig: a cell's or a row's gestures: a tap picks, a double tap uses / wears (or opens the sheet: see quick_use), a
/// hold picks and opens the sheet
fn gesture(c: &Character, (picked, use_index, sheet_for): (&mut usize, &mut Option<usize>, &mut Option<Item>), i: usize, item: &Item, resp: &nostalre_ui::frame::Response) {
    if resp.clicked() {
        *picked = i;
    }
    if resp.double_clicked() {
        if quick_use(c, item) {
            *use_index = Some(i);
        } else {
            *sheet_for = Some(item.clone());
        }
    }
    if resp.right_clicked() {
        *picked = i;
        *sheet_for = Some(item.clone());
    }
}

/// fx2 (rv2 F22): a grid `w` wide of cells at least `min` (a finger's 44 points) with `gap` between: the columns
/// that fit (at most 10: a wide pane's cells grow instead) and the cell that fills the width with them
pub(super) fn fill_cells(w: f32, min: f32, gap: f32) -> (usize, f32) {
    let cols = (((w + gap) / (min + gap)).floor() as usize).clamp(1, 10);
    let cell = ((w - (cols as f32 - 1.0) * gap) / cols as f32).floor().max(min.min(w));
    (cols, cell)
}

/// fx2 (rv2 F14): where the item `key` (bag index, item id) now is in `shown`
pub(super) fn follow(shown: &[&Item], key: (u16, u32)) -> Option<usize> {
    shown.iter().position(|i| (i.index, i.item_id) == key)
}

/// ig: a bag cell's own marks over storage's cell (draw_cell)
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct BagMarks {
    pub worn: bool,
    pub favourite: bool,
    pub junk: bool,
    pub bar: bool,
    /// nm: new since last looked at (a dot top right); beats the worn gear (a green arrow bottom right)
    pub new: bool,
    pub upgrade: bool,
}

/// ig: one of Items' cells: storage's cell (count, refine, card / rare corner, stash dot), then the bag's marks: a
/// worn piece ringed navy with an "E" at the foot's left, a hotbar item's small blue bar at the top's middle, a
/// favourite's gold star at the top left (after the refine), junk greyed with its tag
pub(super) fn bag_cell(ui: &mut UiFrame, r: Rect, item: &Item, picked: bool, mark: nostalre_game::stash::Mark, m: BagMarks) {
    use crate::game::storage_glass::draw_cell;
    use crate::glass;
    let rare = nostalre_game::stash::db_facts(item, false).rare;
    // worn pieces never stash: no dot under the "E"
    let mark = if m.worn || m.junk { nostalre_game::stash::Mark::Rules } else { mark };
    draw_cell(ui, r, item, (picked, true), rare, mark);
    let k = 0.72;
    if m.junk {
        let radius = (r.w * 0.16).floor();
        glass::push(ui, glass::rounded(r, radius, glass::rgba(60, 64, 76, 0.35)));
        let tag = Rect::new(r.x + 3.0, r.y + r.h - glass::line(ui, 0.62) - 5.0, glass::measure_bold(ui, "junk", 0.62) + 8.0, glass::line(ui, 0.62) + 2.0);
        glass::push(ui, glass::rounded(tag, tag.h / 2.0, glass::rgba(70, 74, 88, 0.9)));
        glass::text_bold(ui, tag.x + 4.0, glass::baseline_in(ui, tag, 0.62), "junk", glass::WHITE, 0.62);
    }
    if m.worn {
        let radius = (r.w * 0.16).floor();
        let ring = glass::rgba(40, 70, 150, 0.95);
        for side in [Rect::new(r.x, r.y, r.w, 2.0), Rect::new(r.x, r.y + r.h - 2.0, r.w, 2.0), Rect::new(r.x, r.y, 2.0, r.h), Rect::new(r.x + r.w - 2.0, r.y, 2.0, r.h)] {
            glass::push(ui, glass::rounded(side, 1.0, ring));
        }
        let _ = radius;
        let d = (glass::line(ui, k) + 2.0).ceil();
        let e = Rect::new(r.x + 4.0, r.y + r.h - d - 4.0, d, d);
        glass::push(ui, glass::rounded(e, d / 2.0, ring));
        glass::text_centered(ui, e.x + e.w / 2.0, glass::baseline_in(ui, e, k), "E", glass::WHITE, k);
    }
    if m.bar {
        let (bw, bh) = ((r.w * 0.3).floor().max(12.0), 6.0);
        let b = Rect::new(r.x + ((r.w - bw) / 2.0).floor(), r.y + 3.0, bw, bh);
        glass::push(ui, glass::rounded(b, 3.0, glass::BLUE_BOTTOM));
        for n in 0..3 {
            let sq = Rect::new(b.x + 3.0 + n as f32 * ((bw - 6.0) / 3.0), b.y + 2.0, ((bw - 6.0) / 3.0 - 2.0).max(1.0), 2.0);
            glass::push(ui, glass::rounded(sq, 0.5, glass::WHITE));
        }
    }
    if m.favourite {
        let sr = (r.w * 0.1).clamp(5.0, 9.0);
        let x = if item.refining_level > 0 { r.x + 8.0 + glass::measure_bold(ui, &format!("+{}", item.refining_level), k) + sr } else { r.x + sr + 5.0 };
        bag_view::star(ui, x, r.y + sr + 5.0, sr + 1.5, glass::rgba(120, 84, 20, 0.9), true);
        bag_view::star(ui, x, r.y + sr + 5.0, sr, glass::GOLD, true);
    }
    if m.upgrade && !m.worn {
        crate::item_marks::draw_upgrade(ui, r);
    }
    if m.new {
        crate::item_marks::draw_new(ui, r);
    }
}

impl Items {
    /// d28: the bag's order (Settings → Gameplay → Bag order, Items' Sort pill); mH-1: the kind from bag_view.
    /// ig (glass): the Equip tab lists the worn pieces (marked), the All grid goes in sections. fx2 (rv2 F25): the worn
    /// pieces last, so the Equip tab's first cell (a controller's landing) is something to put on, not a take-off
    fn shown<'a>(&self, inv: &'a InventoryData, favourites: &std::collections::HashSet<u32>) -> Vec<&'a Item> {
        let mut list = bag_view::listed(inv.all_items(), self.filter, self.sort, favourites);
        if self.worn_shown && bag_view::has_subs(self.filter) {
            let mut worn: Vec<&Item> = inv
                .all_items()
                .iter()
                .filter(|i| i.count > 0 && i.is_equipped() && i.is_equipment() && bag_view::matches(i, self.filter, favourites))
                .collect();
            worn.sort_by_key(|i| i.index);
            list.extend(worn);
        }
        if self.worn_shown && self.grid && self.filter == bag_view::ALL {
            list.sort_by_key(|i| bag_view::kind_rank(i));
        }
        list
    }

    /// ig: an action tapped on a long press's sheet (0 the main action, 1 to bar, 2 drop), done next frame
    /// nm: Items is left: the new items its opened tabs showed count as seen (the client clears their marks)
    pub fn take_seen(&mut self) -> Vec<String> {
        self.pick_seen = None;
        std::mem::take(&mut self.seen).into_iter().collect()
    }

    pub fn sheet_action(&mut self, index: u16, item_id: u32, action: u8) {
        self.pending = Some((index, item_id, action));
    }

    /// fx2 (rv2 F13): what the controller's hint row says A does: nothing where the pane's button carries the A
    /// glyph (Use, Equip...) or A does nothing (an Etc item); "Details" on a worn piece (its Take off is Y)
    pub fn pad_a(&self) -> Option<&'static str> {
        match self.primary {
            Some(Primary::TakeOff) if self.dropping.is_none() => Some("Details"),
            _ => None,
        }
    }

    /// fx2 (rv2 F24): an item that moves the player was just used: the menu should close (true once)
    pub fn take_moved(&mut self) -> bool {
        std::mem::take(&mut self.moved)
    }

    /// mH-1: the kind picked from the character's prefs; a change goes back there and to config.json
    fn sync_filter(&mut self, c: &mut Character, now: u8, events: &mut Vec<GameEvent>) {
        if now != c.bag.filter {
            c.bag.filter = now;
            events.push(GameEvent::BagViewChanged { filter: now, storage_filter: c.bag.storage_filter, storage_sort: c.bag.storage_sort });
        }
        if now != self.filter {
            self.filter = now;
            self.picked = 0;
            self.offset = 0;
            self.pick_key = None;
        }
    }

    /// d28: an item is picked (the controller's L3 Junk prompt)
    pub fn has_pick(&self) -> bool {
        self.has_item
    }

    /// Whether the drop question is up: the screen under it takes no taps
    pub fn asking(&self) -> bool {
        self.dropping.is_some()
    }

    /// d40: B would step back inside the screen (the comparison, the drop question)
    pub fn in_inner(&self) -> bool {
        self.compare_on || self.dropping.is_some()
    }

    /// Escape out of the drop question
    pub fn back(&mut self) -> bool {
        if std::mem::take(&mut self.compare_on) {
            return true;
        }
        self.dropping.take().is_some()
    }

    /// d26: the controller prompt for the comparison while the picked item has one
    pub fn compare_hint(&self) -> Option<&'static str> {
        if !self.compare_ok {
            // ig: R3 opens the full sheet of anything else
            return self.has_item.then_some("Details");
        }
        Some(if self.compare_on { "Hide compare" } else { "Compare" })
    }

    pub fn footer(&self, ctx: &BuildCtx) -> (String, Vec<Hint>) {
        let c = &*ctx.character;
        if let Some((prompt, item)) = self
            .dropping
            .as_ref()
            .and_then(|p| Some((p, p.item(&c.inventory)?)))
        {
            let help = if item.count == 1 {
                format!("Drop {}?", item.name)
            } else {
                format!("Drop how many {}?  {} / {}", item.name, prompt.count, item.count)
            };
            return (
                help,
                vec![Hint::CANCEL, Hint::tap("Enter", "drop", Key::Enter)],
            );
        }
        let shown = self.shown(&c.inventory, &c.bag.favourites);
        let Some(item) = shown.get(self.picked) else {
            return (EMPTY.into(), vec![Hint::TABS, Hint::BACK]);
        };
        // fx2 (rv2 F6, F25): the third hint (the pane's first button, 6332) follows the item
        let third = match primary(c, item) {
            Primary::Act(verb) => Hint::tap("Enter", verb, Key::Enter),
            Primary::TakeOff => Hint::tap("Del", "take off", Key::Remove),
            Primary::Junk => Hint::tap("J", junk_verb(super::item_detail::JunkPill::of(item, &c.bag)), Key::Junk),
        };
        let mut hints = vec![Hint::MOVE, Hint::TABS, third];
        if identifies(c, item) {
            // s111: the to-bar key (S, X) identifies every item not appraised yet, one Magnifier each
            if unidentified(c).len() > 1 {
                hints.push(Hint::tap("S", "identify all", Key::ToBar));
            }
        } else if item_fits(item) {
            hints.push(Hint::TO_BAR);
        }
        // ig: a worn piece (the glass Equip tab) is taken off, never dropped
        if !item.is_equipped() {
            hints.push(Hint::tap("Del", "drop", Key::Remove));
        }
        hints.push(Hint::BACK);
        (display_name(ctx.data, &c.char_names, item), hints)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        ctx: &mut BuildCtx,
        area: Rect,
        keys: &Keys,
        textures: &mut Textures,
        to_bar: &mut Option<ToBar>,
        events: &mut Vec<GameEvent>,
    ) {
        let asked = self.ask(ui, &ctx.character.inventory, keys, events);
        // while it asks, the keys are the question's
        let keys = &if asked { Keys::default() } else { *keys };
        self.filter = ctx.character.bag.filter;
        self.sort = ctx.character.bag.sort;
        let labels = KIND_TABS.map(|(label, _)| label);
        let clicked = frame::tabs(ui, area.x, area.y, &labels, bag_view::tab_of(self.filter));
        let mut now = clicked.map_or(self.filter, |t| KIND_TABS[t].1);
        if keys.next_tab || keys.prev_tab {
            now = bag_view::step_tab(now, keys.next_tab);
        }
        // kg: View held + LT/RT: the kind's sub-filters (Equip's slots)
        if keys.next_sub || keys.prev_sub {
            now = bag_view::step_sub(now, keys.next_sub);
        }
        self.sync_filter(ctx.character, now, events);

        let character = &mut *ctx.character;
        let shown = self.shown(&character.inventory, &character.bag.favourites);
        let before = self.picked;
        self.picked = frame::step(keys, self.picked, shown.len());
        let list = Rect::new(
            area.x,
            area.y + TABS_H,
            (area.w * LIST_SHARE).floor(),
            area.h - TABS_H,
        );
        let visible = (list.h / ROW_H).floor() as usize;
        let follow = before != self.picked;
        frame::scroll(
            ui,
            list,
            &mut self.offset,
            self.picked,
            shown.len(),
            visible,
            follow,
        );

        let mut use_index = keys.enter.then_some(self.picked);
        let rows = shown.iter().enumerate().skip(self.offset).take(visible);
        for (slot, (i, item)) in rows.enumerate() {
            let rect = Rect::new(list.x, list.y + slot as f32 * ROW_H, list.w, ROW_H);
            let id = WidgetId(ROW_BASE_ID + slot as u32);
            let name = display_name(ctx.data, &character.char_names, item);
            let count = (item.count > 1).then(|| format!("× {}", item.count));
            let resp = item_row(
                ui,
                id,
                rect,
                i == self.picked,
                item,
                &name,
                count.as_deref(),
            );
            if resp.clicked() {
                self.picked = i;
            }
            if resp.double_clicked() {
                use_index = Some(i);
            }
        }
        if shown.is_empty() {
            let baseline = style::baseline(ui, list.y);
            style::text(ui, list.x + frame::ROW_TEXT, baseline, EMPTY, style::DIM);
        }

        if let Some(item) = shown.get(self.picked) {
            let x = list.x + list.w + COLUMN_GAP;
            let detail = Rect::new(x, list.y, area.x + area.w - x, list.h);
            let producers = &character.char_names;
            self.detail
                .build(ui, ctx.data, producers, item, detail, textures, events);
        }
        if let Some(item) = use_index.and_then(|i| shown.get(i)) {
            if identifies(character, item) {
                events.push(GameEvent::IdentifyItems { indices: vec![item.index] });
            } else {
                let storage_open = character.storage.is_open();
                events.extend(activate(item, &mut character.refine, storage_open, character.cart.is_open()));
            }
        }
        let picked = shown.get(self.picked);
        if keys.to_bar
            && picked.is_some_and(|i| identifies(character, i))
        {
            events.push(GameEvent::IdentifyItems { indices: unidentified(character) });
        } else if keys.to_bar
            && let Some(item) = picked.filter(|i| item_fits(i))
        {
            *to_bar = Some(ToBar::Item {
                index: item.index,
                item_id: item.item_id,
            });
        }
        // always asked: one stray press of a controller's Y must not drop anything
        if keys.remove
            && let Some(item) = picked
        {
            self.drop_amount = None;
            self.dropping = Some(DropPrompt {
                index: item.index,
                item_id: item.item_id,
                // fx2 (rv2 F37): Drop starts at one (the whole stack was the inviting default)
                count: 1,
                typed: None,
            });
        }
    }

    /// The drop question's keys; true while it asks. It goes away by itself once the item is gone
    fn ask(
        &mut self,
        ui: &UiFrame,
        inv: &InventoryData,
        keys: &Keys,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(prompt) = &mut self.dropping else {
            return false;
        };
        let Some(item) = prompt.item(inv) else {
            self.dropping = None;
            return true;
        };
        prompt.update(keys, &ui.ctx.typed_chars, item.count);
        if keys.enter {
            events.push(GameEvent::RequestDropItem {
                index: prompt.index,
                count: prompt.count,
            });
            self.dropping = None;
        }
        true
    }
}

// --- iOS: the glass inventory (concept-inventory): tabs over a grid of large tiles with the game's icons and
// counts, the picked item on a warm pane at the right with its actions as big buttons, the weight and zeny under
// them
impl Items {
    /// ux: the drop question as the shared amount picker over `within` (the menu's sheet), its keys `keys` (the
    /// menu's: Left/Right one, Up/Down ten, LT/RT one and all, Enter drops); its Cancel steps back
    pub fn drop_glass(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, within: Rect, ids: &crate::amount::AmountIds, keys: &Keys, events: &mut Vec<GameEvent>) {
        use crate::amount::{Amount, Answer, Look};
        let c = &*ctx.character;
        let Some((name, icon, count, max)) = self
            .dropping
            .as_ref()
            .and_then(|p| p.item(&c.inventory).map(|i| (display_name(ctx.data, &c.char_names, i), i.icon_path(), p.count, i.count.max(1))))
        else {
            self.dropping = None;
            self.drop_amount = None;
            return;
        };
        // the keys first (the field, focused for typing, takes its own digits and arrows on touch)
        let mut keys = *keys;
        let typing = ui.focused() == Some(ids.field) && !ui.ctx.pad_labels;
        if typing {
            (keys.left, keys.right, keys.up, keys.down) = (false, false, false, false);
        }
        let typed: Vec<char> = if ui.focused() == Some(ids.field) { Vec::new() } else { ui.ctx.typed_chars.clone() };
        let enter = std::mem::take(&mut keys.enter);
        let (count, max) = match &mut self.dropping {
            Some(p) => {
                p.update(&keys, &typed, max);
                (p.count, max)
            }
            None => (count, max),
        };
        let amount = self.drop_amount.get_or_insert_with(|| Amount::new(i32::from(count), i32::from(max)));
        amount.set_max(i32::from(max));
        if amount.count() != i32::from(count) {
            amount.set(i32::from(count));
        }
        let look = Look { title: "Drop", name: &name, icon, verb: "Drop" };
        let answer = amount.build(ui, within, &look, ids, false);
        let now = amount.count().clamp(1, i32::from(max)) as i16;
        if let Some(p) = &mut self.dropping {
            p.count = now;
        }
        match answer {
            Answer::Cancel => {
                self.dropping = None;
                self.drop_amount = None;
            }
            Answer::Confirm(_) => self.drop_now(events),
            Answer::None if enter => self.drop_now(events),
            Answer::None => {}
        }
    }

    fn drop_now(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(p) = self.dropping.take() {
            events.push(GameEvent::RequestDropItem { index: p.index, count: p.count });
        }
        self.drop_amount = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        ctx: &mut BuildCtx,
        s: &frame::Sheet,
        keys: &Keys,
        hints: &[Hint],
        textures: &mut Textures,
        to_bar: &mut Option<ToBar>,
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        // ux: the drop picker's field lets go of the focus once its question is gone
        if self.dropping.is_none() && ui.focused() == Some(DROP_FIELD_ID) {
            ui.set_focus(super::MENU_WINDOW_ID);
        }
        let area = s.content;
        let touch = s.row();
        let gap = s.gap;
        let mut keys = *keys;
        self.sort = ctx.character.bag.sort;
        // ig: worn pieces on the Equip tab; the grid (as picked, else on a wide screen) or the list
        self.worn_shown = true;
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        self.grid = ctx.character.bag.items_grid.unwrap_or_else(|| crate::game::storage_glass::default_grid(sw, sh));
        // pI-3: upright the picked item's pane goes under the grid
        // ig: upright the grid or list keeps a little more than half (the pane 42%)
        let (list, pane) = s.split(area, 0.4, 300.0, 420.0, 0.42);
        let grid_w = list.w;
        glass::face(ui, pane, 16.0);

        // mH-1: the kinds (All, Usable, Equip, Cards, Etc, Favourites), the slots under Equip as chips; LT/RT walk
        // them all on a controller (Equip's slots included)
        self.filter = ctx.character.bag.filter;
        let n_tabs = KIND_TABS.len() as f32;
        let tab_gap = 8.0;
        let tab_w = ((grid_w - (n_tabs - 1.0) * tab_gap) / n_tabs).min(150.0).floor();
        let mut now = self.filter;
        let on_tab = bag_view::tab_of(self.filter);
        // fy2 (rv4 W8): the kinds as filter chips, a step lower than the buttons (they were as tall as Use)
        let kind_h = (touch * 0.72).floor();
        for (i, (label, stop)) in KIND_TABS.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (tab_w + tab_gap), area.y, tab_w, kind_h);
            // Favourites: a star, too long a word for the narrow tab
            let fav = *stop == bag_view::FAVOURITES;
            if glass::tab(ui, WidgetId(super::TAB_BASE_ID + i as u32), r, if fav { "" } else { label }, i == on_tab) {
                now = *stop;
            }
            if fav {
                let ink = if i == on_tab { glass::WHITE } else { glass::GOLD };
                bag_view::star(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, (kind_h * 0.34).floor(), ink, true);
            }
            // nm: how many new items the tab holds, on its top right corner
            let bag = &ctx.character.bag;
            if !bag.new_items.is_empty() {
                let n = bag.new_items.count(bag_view::listed(ctx.character.inventory.all_items(), *stop, 0, &bag.favourites));
                crate::item_marks::count_badge(ui, r.x + r.w + 2.0, r.y + 5.0, n, 0.62);
            }
        }
        if keys.next_tab || keys.prev_tab {
            now = bag_view::step_tab(now, keys.next_tab);
        }
        // kg: View held + LT/RT: the kind's sub-filters (Equip's slots: All, Weapon ... Costume)
        if keys.next_sub || keys.prev_sub {
            now = bag_view::step_sub(now, keys.next_sub);
        }
        // the second row: Equip's slots (or how many are shown), the order on its right
        let chip_h = (touch * 0.72).floor();
        let row2 = Rect::new(area.x, area.y + kind_h + 8.0, grid_w, chip_h);
        let mut sort_w: f32;
        if !ui.ctx.pad_labels {
            // ux: the order's name with its icon; the view as an icon (the one a tap turns to)
            let label = bag_view::SORT_LABELS[(self.sort as usize).min(bag_view::SORT_LABELS.len() - 1)];
            sort_w = bag_view::sort_pill_w(ui, chip_h, label, 0.8, None);
            let r = Rect::new(row2.x + row2.w - sort_w, row2.y, sort_w, chip_h);
            // fx2 (rv2 F46): a tap opens a small menu of the orders, the current one ticked (it cycled blind)
            if bag_view::sort_pill(ui, super::SORT_ID, r, label, 0.8, true, None) {
                self.sort_open = if self.sort_open.is_some() { None } else { Some(r) };
            } else if self.sort_open.is_some() {
                self.sort_open = Some(r);
            }
            // ig: Grid / List left of the order, kept
            let vw = bag_view::view_pill_w(chip_h, None);
            let vr = Rect::new(r.x - 8.0 - vw, row2.y, vw, chip_h);
            if bag_view::view_pill(ui, super::VIEW_ID, vr, self.grid, true, None) {
                self.grid = !self.grid;
                ctx.character.bag.items_grid = Some(self.grid);
                self.offset = 0;
                events.push(GameEvent::ItemsGridChanged { grid: self.grid });
            }
            sort_w += vw + 8.0;
            // pk: where the junk is marked, the porter that sells it
            if self.porter {
                let pw = (glass::measure_bold(ui, "Porter", 0.8) + 24.0).ceil();
                let pr = Rect::new(vr.x - 8.0 - pw, row2.y, pw, chip_h);
                if glass::button_scaled(ui, super::PORTER_ID, pr, "Porter", glass::Kind::Secondary, true, 0.8) {
                    events.push(GameEvent::SendPorter);
                }
                sort_w += pw + 8.0;
            }
        } else if bag_view::has_subs(now) {
            // kg: on a controller, where the order's name was: how to step Equip's slots (View held + LT/RT)
            use crate::pad_glyph::{self as pg, PadGlyph as G};
            let glyphs = [G::View, G::LT, G::RT];
            let hw = pg::hint_width(ui, &glyphs, 18.0, "", 0.8);
            let ink = if ui.ctx.pad_sub_held { glass::BLUE_BOTTOM } else { glass::INK_SOFT };
            pg::hint(ui, pg::PadStyle::Xbox, &glyphs, row2.x + row2.w - hw - 4.0, row2.y + row2.h / 2.0, 18.0, "", ink, 0.8, 1.0);
            sort_w = hw + 8.0;
        } else {
            let label = bag_view::SORT_LABELS[(self.sort as usize).min(bag_view::SORT_LABELS.len() - 1)];
            glass::text_right(ui, row2.x + row2.w - 4.0, glass::baseline_in(ui, row2, 0.8), label, glass::INK_FAINT, 0.8);
            sort_w = glass::measure(ui, label, 0.8) + 8.0;
        }
        if on_tab == 2 {
            let chips: Vec<(&str, u8)> = std::iter::once(("All", bag_view::EQUIP))
                .chain(bag_view::SLOTS.iter().enumerate().map(|(n, (l, _))| (*l, bag_view::slot_stop(n))))
                .collect();
            let strip = Rect::new(row2.x, row2.y, row2.w - sort_w - 10.0, chip_h);
            // kg: lit while the controller's View is held (LT/RT step the chips then)
            if ui.ctx.pad_labels && ui.ctx.pad_sub_held {
                glass::focus_outline(ui, strip);
            }
            if let Some(stop) = bag_view::chip_strip(ui, super::CHIP_BASE_ID, strip, &chips, now) {
                now = stop;
            }
        } else {
            let count = self.shown(&ctx.character.inventory, &ctx.character.bag.favourites).len();
            // ux (audit X3): the count alone, no gestures in words
            let note = format!("{count} item{}", if count == 1 { "" } else { "s" });
            glass::text(ui, row2.x + 6.0, glass::baseline_in(ui, row2, 0.85), &note, glass::INK_SOFT, 0.85);
        }
        self.sync_filter(ctx.character, now, events);
        // fx2 (rv2 F14): the pick follows its item through a re-sort (taken off, used up elsewhere: then it stays)
        if let Some(key) = self.pick_key {
            let shown = self.shown(&ctx.character.inventory, &ctx.character.bag.favourites);
            if let Some(at) = follow(&shown, key) {
                self.picked = at;
            }
        }
        // ig: an action tapped on a long press's sheet: Items' own key on that item
        if let Some((index, item_id, action)) = self.pending.take() {
            let shown = self.shown(&ctx.character.inventory, &ctx.character.bag.favourites);
            if let Some(at) = shown.iter().position(|i| i.index == index && i.item_id == item_id) {
                self.picked = at;
                keys.press(match action {
                    1 => Key::ToBar,
                    2 => Key::Remove,
                    _ => Key::Enter,
                });
            }
        }

        // the actions first: their taps are this frame's keys
        let character = &*ctx.character;
        let shown_len = self.shown(&character.inventory, &character.bag.favourites).len();
        let foot_h = glass::line(ui, 1.0) + 14.0;
        let buttons = Rect::new(pane.x + 14.0, pane.y + pane.h - foot_h - 10.0 - touch, pane.w - 28.0, touch);
        // ux: while the drop picker is up its own Cancel / Drop are the answers (not a second pair on the pane)
        if shown_len > 0
            && self.dropping.is_none()
            && let Some(key) = frame::glass_actions(ui, buttons, hints)
        {
            keys.press(key);
        }

        // ig: the grid (storage's cells, the All tab in sections) or the list
        let top = row2.y + row2.h + gap;
        let grid = Rect::new(area.x, top, grid_w, list.y + list.h - top);
        let gutter = glass::list_gutter(ui);
        let shown = self.shown(&character.inventory, &character.bag.favourites);
        let bar = on_bar(character);
        let marks = |item: &Item| BagMarks {
            worn: item.is_equipped(),
            favourite: character.bag.favourites.contains(&item.item_id),
            junk: nostalre_game::junk::junk_why(item, &character.bag).is_some(),
            bar: bar.contains(&item.item_id),
            new: character.bag.new_items.is_new(item),
            upgrade: crate::item_marks::upgrade(character, ctx.job_class, item),
        };
        let before = self.picked.min(shown_len.saturating_sub(1));
        let enter = keys.enter;
        let mut use_index = None;
        let mut sheet_for: Option<Item> = None;
        if self.grid {
            use crate::game::storage_glass::{GlassKeys, GridLine, draw_section_header, grid_line_of, grid_lines, grid_move, grid_scroll, section_header_h};
            let cgap = 5.0;
            let header_h = section_header_h(ui);
            let headers = self.filter == bag_view::ALL;
            let sections: Vec<u8> = shown.iter().map(|i| bag_view::kind_rank(i)).collect();
            let used = |cols: usize, cell: f32| -> f32 {
                grid_lines(&sections, cols, headers)
                    .iter()
                    .map(|l| if matches!(l, GridLine::Header { .. }) { header_h } else { cell } + cgap)
                    .sum::<f32>()
                    - cgap
            };
            // fx2 (rv2 F22): the cells fill the grid's width (no empty band at the right) and are never under a
            // finger's 44 points: as many columns as fit at the touch size, then each widened to share the rest;
            // the thin bar (touch) or the arrows (controller, mouse) keep their gutter when the bag scrolls
            let fill = |w: f32| fill_cells(w, touch, cgap);
            let (mut cols, mut cell) = fill(grid.w);
            if used(cols, cell) > grid.h + 0.5 {
                (cols, cell) = fill(grid.w - gutter - 4.0);
            }
            let cols = cols.min(MAX_CELLS);
            self.cols = cols;
            let lines = grid_lines(&sections, cols, headers);
            // the D-pad: a cell each way over the headers; off a row's end, the item before or after
            if shown_len > 0 {
                let k = GlassKeys { up: keys.up, down: keys.down, left: keys.left, right: keys.right, ..Default::default() };
                self.picked = match grid_move(&lines, before, 1, &k) {
                    Some(to) => to,
                    None if keys.left => before.saturating_sub(1),
                    None => (before + 1).min(shown_len - 1),
                };
            }
            if keys.enter {
                use_index = Some(self.picked);
            }
            let keep = if self.picked != before || keys.up || keys.down { grid_line_of(&lines, self.picked).map(|(l, _)| l) } else { None };
            let (offset, _, max) = grid_scroll(&lines, self.offset, keep, grid.h, cell, header_h, cgap);
            let last_screen = lines.len() - max.min(lines.len());
            let offset = glass::scroll(ui, super::ITEMS_SCROLL, grid, gutter, (offset, last_screen, lines.len()));
            let (offset, n_lines, _) = grid_scroll(&lines, offset, None, grid.h, cell, header_h, cgap);
            self.offset = offset;
            let width = cols as f32 * (cell + cgap) - cgap;
            let mut y = grid.y;
            let mut n_cell = 0u32;
            let mut rows_shown = 0;
            for line in lines.iter().skip(offset).take(n_lines) {
                match *line {
                    GridLine::Header { section, count } => {
                        draw_section_header(ui, grid.x, width, y, header_h, section, count);
                        y += header_h + cgap;
                    }
                    GridLine::Cells { start, len } => {
                        rows_shown += 1;
                        for col in 0..len {
                            let i = start + col;
                            let Some(item) = shown.get(i) else { break };
                            if n_cell as usize >= MAX_CELLS {
                                break;
                            }
                            let r = Rect::new(grid.x + col as f32 * (cell + cgap), y, cell, cell);
                            let resp = ui.interact(WidgetId(ROW_BASE_ID + n_cell), r);
                            n_cell += 1;
                            if let Some(path) = item.icon_path() {
                                textures.want(&path);
                            }
                            bag_cell(ui, r, item, i == self.picked, character.stash.mark(item.item_id), marks(item));
                            gesture(character, (&mut self.picked, &mut use_index, &mut sheet_for), i, item, &resp);
                        }
                        y += cell + cgap;
                    }
                }
            }
            self.rows_shown = rows_shown;
        } else {
            // the list: rows with the cell as their tile (its marks), the name in up to two lines
            let row_h = touch.max(52.0).ceil();
            let row_gap = 6.0;
            let rows = ((((grid.h + row_gap) / (row_h + row_gap)).floor()) as usize).clamp(1, MAX_CELLS);
            self.cols = 1;
            self.rows_shown = rows;
            self.picked = frame::step(&keys, before, shown_len);
            if keys.enter {
                use_index = Some(self.picked);
            }
            let mut row_offset = self.offset;
            if before != self.picked || keys.up || keys.down {
                if self.picked < row_offset {
                    row_offset = self.picked;
                } else if self.picked >= row_offset + rows {
                    row_offset = self.picked + 1 - rows;
                }
            }
            row_offset = glass::scroll(ui, super::ITEMS_SCROLL, grid, gutter, (row_offset, rows, shown_len));
            self.offset = row_offset;
            let row_w = if shown_len > rows { grid.w - gutter - 8.0 } else { grid.w };
            for r_i in 0..rows {
                let i = row_offset + r_i;
                let Some(item) = shown.get(i) else { break };
                let r = Rect::new(grid.x, grid.y + r_i as f32 * (row_h + row_gap), row_w, row_h);
                let resp = ui.interact(WidgetId(ROW_BASE_ID + r_i as u32), r);
                glass::row(ui, r, i == self.picked);
                if let Some(path) = item.icon_path() {
                    textures.want(&path);
                }
                let tile = Rect::new(r.x + 4.0, r.y + 4.0, r.h - 8.0, r.h - 8.0);
                bag_cell(ui, tile, item, false, character.stash.mark(item.item_id), marks(item));
                let name_x = tile.x + tile.w + 10.0;
                // fy2 (rv4 W8): the row's right says what kind it is ("Healing", "Weapon", "Headgear"), small and soft,
                // where the name leaves room for it
                let kind = super::item_detail::kind_label(item);
                let kind_w = glass::measure(ui, &kind, 0.85);
                let name = display_name(ctx.data, &character.char_names, item);
                let full = r.x + r.w - 10.0 - name_x;
                let show_kind = !kind.is_empty() && glass::measure(ui, &name, glass::BODY) + 16.0 + kind_w <= full;
                if show_kind {
                    glass::text_right(ui, r.x + r.w - 14.0, glass::baseline_in(ui, r, 0.85), &kind, glass::INK_SOFT, 0.85);
                }
                let room = if show_kind { full - kind_w - 16.0 } else { full };
                let ink = if item.is_identified { glass::INK } else { glass::INK_SOFT };
                if glass::measure(ui, &name, glass::BODY) <= room {
                    glass::text(ui, name_x, glass::baseline_in(ui, r, glass::BODY), &name, ink, glass::BODY);
                } else {
                    let k = 0.9;
                    let lines = crate::game::storage_glass::two_lines(ui, &name, room, k);
                    let lh = glass::line(ui, k);
                    let top = r.y + ((r.h - lh * lines.len() as f32) / 2.0).floor();
                    for (n, l) in lines.iter().enumerate() {
                        glass::text(ui, name_x, glass::baseline(ui, top + n as f32 * lh, k), l, ink, k);
                    }
                }
                gesture(character, (&mut self.picked, &mut use_index, &mut sheet_for), i, item, &resp);
            }
        }
        if shown_len == 0 {
            glass::text(ui, grid.x + 12.0, glass::baseline(ui, grid.y + 12.0, glass::BODY), EMPTY, glass::INK_FAINT, glass::BODY);
        }
        // ig: a hold (or a double tap on what is not used at once) picked the item. ta: no Item Info sheet over Items:
        // its own pane beside the grid shows the picked item with the same actions (Use / Equip, To bar, Drop), and the
        // sheet repeated it all on top
        let _ = sheet_for;

        // the picked item
        match shown.get(self.picked) {
            Some(item) => {
                let text_bottom = buttons.y - 10.0;
                let producers = &character.char_names;
                let junk = super::item_detail::JunkPill::of(item, &character.bag);
                let fav = character.bag.favourites.contains(&item.item_id);
                let mark = character.stash.mark(item.item_id).label();
                let worn = nostalre_game::item_sets::worn_ids(ctx.character.inventory.all_items());
                let m = marks(item);
                let notes = crate::item_marks::explain(m.worn, m.bar, m.upgrade && !m.worn, m.new, m.junk);
                self.detail.build_glass(ui, ctx.data, producers, item, Rect::new(pane.x, pane.y, pane.w, text_bottom - pane.y), textures, events, (junk, fav, &mark, &notes), &worn);
            }
            None => {
                let msg = glass::wrap(ui, EMPTY, pane.w - 40.0, glass::BODY);
                for (n, row) in msg.iter().enumerate() {
                    let y = pane.y + 40.0 + n as f32 * glass::line(ui, glass::BODY);
                    glass::text_centered(ui, pane.x + pane.w / 2.0, glass::baseline(ui, y, glass::BODY), row, glass::INK_FAINT, glass::BODY);
                }
            }
        }
        // the weight and zeny under the actions
        let inv = &character.inventory;
        let fy = pane.y + pane.h - foot_h;
        glass::rule(ui, pane.x + 14.0, fy, pane.w - 28.0);
        let baseline = glass::baseline_in(ui, Rect::new(pane.x, fy, pane.w, foot_h), 1.0);
        let zeny = format!("{} z", format_thousands(i64::from(inv.zeny)));
        let zw = glass::measure_bold(ui, &zeny, 1.0);
        let zx = pane.x + pane.w - 18.0 - zw;
        glass::text_bold(ui, zx, baseline, &zeny, glass::INK, 1.0);
        let coin = (glass::line(ui, 1.0) * 0.75).floor();
        glass::coin(ui, Rect::new(zx - coin - 6.0, (baseline - coin * 0.9).floor(), coin, coin));
        // ux (audit: it ran into the zeny): a step smaller where it would still reach the coin; fy2 (rv4 W8): "Weight"
        // as the home writes it, "Wt" only where the word does not fit
        let room0 = zx - (glass::line(ui, 1.0) * 0.75).floor() - 12.0 - (pane.x + 18.0);
        let long = format!("Weight {}", weight(inv));
        let weight = if glass::measure(ui, &long, 1.0) <= room0 { long } else { format!("Wt {}", weight(inv)) };
        let wcolor = if inv.is_overweight() { glass::WARN } else { glass::INK };
        let room = zx - coin - 12.0 - (pane.x + 18.0);
        let wscale = glass::fit_scale(ui, &weight, room, 1.0);
        let weight = glass::fit(ui, &weight, room, wscale);
        glass::text(ui, pane.x + 18.0, baseline, &weight, wcolor, wscale);

        // what the keys and buttons asked
        let character = &mut *ctx.character;
        let shown = self.shown(&character.inventory, &character.bag.favourites);
        if let Some(item) = use_index.and_then(|i| shown.get(i)) {
            let first = primary(character, item);
            if identifies(character, item) {
                events.push(GameEvent::IdentifyItems { indices: vec![item.index] });
            } else if enter && use_index == Some(self.picked) && first == Primary::TakeOff {
                // fx2 (rv2 F25): A (Enter) on a worn piece shows it; Y (the pane's Take off) takes it off
                events.push(GameEvent::ShowItemInfoDirect { item: Box::new((*item).clone()) });
            } else if enter && use_index == Some(self.picked) && first == Primary::Junk {
                // fx2 (rv2 F6): nothing to use: A does nothing (no silent Use)
            } else {
                let storage_open = character.storage.is_open();
                let event = activate(item, &mut character.refine, storage_open, character.cart.is_open());
                // fx2 (rv2 F24): a wing or a town scroll: the menu closes first
                if matches!(event, Some(GameEvent::RequestUseItem { .. })) && moves_player(item) {
                    self.moved = true;
                }
                events.extend(event);
            }
        }
        let picked = shown.get(self.picked);
        if keys.to_bar
            && picked.is_some_and(|i| identifies(character, i))
        {
            events.push(GameEvent::IdentifyItems { indices: unidentified(character) });
        } else if keys.to_bar
            && let Some(item) = picked.filter(|i| item_fits(i))
        {
            *to_bar = Some(ToBar::Item {
                index: item.index,
                item_id: item.item_id,
            });
        }
        if keys.remove
            && let Some(item) = picked
        {
            if primary(character, item) == Primary::TakeOff {
                // fx2 (rv2 F25): a worn piece's Y (the pane's Take off) takes it off; it is never dropped
                events.push(GameEvent::RequestUnequipItem { index: item.index });
            } else {
                self.drop_amount = None;
                self.dropping = Some(DropPrompt {
                    index: item.index,
                    item_id: item.item_id,
                    // fx2 (rv2 F37): Drop starts at one (the whole stack was the inviting default)
                    count: 1,
                    typed: None,
                });
            }
        }

        // d26: the gear comparison: the picked item's card beside what is worn, over the screen, following the
        // D-pad while it is on (B, R3 or a tap closes it)
        let picked = picked.map(|i| (*i).clone());
        // d28: J (a controller's L3): the picked item marked junk or not
        self.has_item = picked.is_some();
        // mH-1: a controller's L3 walks the item's mark: none, favourite, junk (a favourite is never junk)
        if keys.junk
            && let Some(item) = &picked
        {
            let id = item.item_id;
            // sg: none (or a rule's junk) → favourite → junk → never junk → none
            let pill = super::item_detail::JunkPill::of(item, &character.bag);
            // fx2 (rv2 F6): an Etc item's Junk button (L3 on a controller) walks the junk mark only
            if !ui.ctx.pad_labels || primary(character, item) == Primary::Junk {
                events.extend(pill.tap(id));
            } else if character.bag.never_junk.contains(&id) {
                events.push(GameEvent::NeverJunkToggled { item_id: id });
            } else if character.bag.junk.contains(&id) {
                events.push(GameEvent::NeverJunkToggled { item_id: id });
            } else {
                events.push(GameEvent::FavouriteToggled { item_id: id });
                if character.bag.favourites.contains(&id) {
                    events.push(GameEvent::JunkToggled { item_id: id });
                }
            }
        }
        self.compare_ok = picked.as_ref().is_some_and(crate::compare::applies);
        if keys.compare && self.compare_ok {
            self.compare_on = !self.compare_on;
        } else if keys.compare
            && let Some(item) = &picked
        {
            // ig: R3 on what has no comparison: the item's full sheet
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
        }
        if self.compare_on && (!self.compare_ok || !ui.ctx.pad_labels && ui.ctx.mouse_clicked) {
            self.compare_on = false;
        }
        // nm: the new items this tab shows are seen once Items is left; one the cursor (or a tap) moves onto, at once
        if !character.bag.new_items.is_empty() {
            let shown = self.shown(&character.inventory, &character.bag.favourites);
            for i in &shown {
                if character.bag.new_items.is_new(i) {
                    self.seen.insert(nostalre_game::new_items::key(i));
                }
            }
            let at = shown.get(self.picked).map(|i| (i.index, i.item_id));
            if at.is_some() && self.pick_seen.is_some() && at != self.pick_seen
                && let Some(item) = shown.get(self.picked)
                && character.bag.new_items.clear(item)
            {
                events.push(GameEvent::NewItemsChanged);
            }
        }
        if let Some(i) = self.shown(&character.inventory, &character.bag.favourites).get(self.picked) {
            self.pick_seen = Some((i.index, i.item_id));
        }
        self.pick_key = self.shown(&character.inventory, &character.bag.favourites).get(self.picked).map(|i| (i.index, i.item_id));
        self.primary = self.shown(&character.inventory, &character.bag.favourites).get(self.picked).map(|i| primary(character, i));
        // fx2 (rv2 F46): the order's menu over everything, under its pill
        if let Some(pill) = self.sort_open.filter(|_| !ui.ctx.pad_labels) {
            let row_h = (touch * 0.8).floor();
            let w = bag_view::SORT_LABELS.iter().map(|l| glass::measure_bold(ui, l, 1.0)).fold(0.0_f32, f32::max) + 64.0;
            let menu = Rect::new((pill.x + pill.w - w).max(s.content.x), pill.y + pill.h + 6.0, w, bag_view::SORTS as f32 * row_h + 12.0);
            glass::push(ui, glass::rounded(glass::inset(menu, -2.0), 14.0, glass::rgba(10, 16, 34, 0.25)));
            glass::face(ui, menu, 12.0);
            let mut chosen = None;
            for (n, label) in bag_view::SORT_LABELS.iter().enumerate() {
                let r = Rect::new(menu.x + 6.0, menu.y + 6.0 + n as f32 * row_h, menu.w - 12.0, row_h);
                let on = n == self.sort as usize;
                let resp = ui.interact(WidgetId(super::SORT_OPTION_BASE_ID + n as u32), r);
                glass::row(ui, r, on);
                glass::text(ui, r.x + 30.0, glass::baseline_in(ui, r, 1.0), label, glass::INK, 1.0);
                if on {
                    // the current one's mark: a blue dot before its name (and the row lit)
                    let d = (row_h * 0.22).max(8.0).floor();
                    glass::push(ui, glass::rounded(Rect::new(r.x + 15.0 - d / 2.0, r.y + (r.h - d) / 2.0, d, d), d / 2.0, glass::BLUE_BOTTOM));
                }
                if resp.clicked() {
                    chosen = Some(n as u8);
                }
            }
            if let Some(sort) = chosen {
                if sort != self.sort {
                    events.push(GameEvent::BagSortChanged { sort });
                }
                self.sort_open = None;
            } else if ui.ctx.mouse_clicked && !menu.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) && !pill.contains(ui.ctx.mouse_x, ui.ctx.mouse_y) {
                self.sort_open = None;
            }
        }
        if self.compare_on
            && let Some(item) = picked
        {
            let r = glass::inset(s.content, -4.0);
            let body = glass::sheet(ui, r, "Compare");
            let inner = Rect::new(body.x + 16.0, body.y + 12.0, body.w - 32.0, body.h - 24.0);
            crate::compare::draw(ui, character, ctx.data, &item, true, inner, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Menu;
    use super::*;
    use nostalre_game::keybinding::HotkeyAction;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::item::ItemType;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// The 17 Pro Max at UI scale 200% (a unit 0.67 points): landscape as storage's tests (1,125 x 603 units), upright
    /// the whole screen (the menu fills it: 603 x ~1,180); the smallest phone frame.rs's tests know (375 x 760 at
    /// 100%, 44-unit taps) both ways
    const LANDSCAPE: (f32, f32, f32) = (1125.0, 603.0, 2.0 / 3.0);
    const UPRIGHT: (f32, f32, f32) = (603.0, 1180.0, 2.0 / 3.0);
    const SMALLEST: (f32, f32, f32) = (375.0, 760.0, 1.0);
    const SMALLEST_LANDSCAPE: (f32, f32, f32) = (760.0, 375.0, 1.0);

    fn item(index: u16, item_id: u32, item_type: ItemType, count: i16, location: u32) -> Item {
        let mut i = Item::from_tables(item_id, item_type, &DataTable::new());
        (i.index, i.count, i.is_identified, i.location) = (index, count, true, location);
        i.name = format!("Item {item_id}");
        i
    }

    /// A bag: Red Potion x20 (on the hotbar), Butterfly Wing x5, a Knife, a worn Guard, a card and 30 etc stacks
    fn bag() -> Character {
        let mut c = Character::new();
        c.inventory.add_item(item(2, 501, ItemType::Healing, 20, 0));
        c.inventory.add_item(item(3, 602, ItemType::DelayConsume, 5, 0));
        c.inventory.add_item(item(4, 1201, ItemType::Weapon, 1, 2));
        let mut guard = item(5, 2101, ItemType::Armor, 1, 32);
        guard.wear_state = 32;
        c.inventory.add_item(guard);
        c.inventory.add_item(item(6, 4001, ItemType::Card, 1, 0));
        for n in 0..30 {
            c.inventory.add_item(item(10 + n, 900 + u32::from(n), ItemType::Etc, 3, 0));
        }
        c.hotkeys.set_slot(0, nostalre_game::hotkey::HotkeySlotContent::Item { item_id: 501 });
        c
    }

    fn items_menu() -> Menu {
        let mut menu = Menu::default();
        menu.toggle_for(HotkeyAction::ToggleInventory);
        menu
    }

    fn frame(menu: &mut Menu, c: &mut Character, (w, h, ppu): (f32, f32, f32), state: &mut StateCache, set: impl FnOnce(&mut UiContext)) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut ctx = UiContext::new(w, h);
        ctx.points_per_unit = ppu;
        ctx.trace_targets = true;
        (ctx.mouse_x, ctx.mouse_y) = (1.0, 1.0);
        set(&mut ctx);
        let events = {
            let mut ui = test_frame(&mut ctx, state);
            menu.build_glass(&mut ui, &mut BuildCtx::test(c, &data))
        };
        nostalre_ui::frame::finish_targets(state);
        events
    }

    fn cell(state: &StateCache, n: u32) -> (f32, f32) {
        let r = nostalre_ui::frame::targets_of(state)[&(ROW_BASE_ID + n)];
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    fn hold(at: (f32, f32)) -> impl FnOnce(&mut UiContext) {
        move |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_down, u.mouse_right_clicked) = (true, true);
        }
    }

    fn double_tap(at: (f32, f32)) -> impl FnOnce(&mut UiContext) {
        move |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down, u.mouse_double_clicked) = (true, true, true, true);
        }
    }

    /// ig: the grid at first in landscape (storage's cells: many more than the old tiles), the list upright; the
    /// player's pick kept whatever the shape; the smallest screen still fits both
    #[test]
    fn the_grid_in_landscape_and_the_list_upright_on_the_17_pro_max_and_the_smallest() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let it = &menu.items;
        println!("17 Pro Max landscape: grid {} cols {} rows {}", it.grid, it.cols, it.rows_shown);
        assert!(it.grid && it.cols >= 6 && it.rows_shown >= 3, "{} {} {}", it.grid, it.cols, it.rows_shown);
        // upright (and the small phone's narrow landscape, under storage's 900-unit line) the list at first
        for (size, what, cols) in [(UPRIGHT, "17 Pro Max upright", 6), (SMALLEST, "smallest upright", 4), (SMALLEST_LANDSCAPE, "smallest landscape", 2)] {
            let mut menu = items_menu();
            let mut state = StateCache::new();
            c.bag.items_grid = None;
            frame(&mut menu, &mut c, size, &mut state, |_| {});
            println!("{what}: grid {} rows {}", menu.items.grid, menu.items.rows_shown);
            assert!(!menu.items.grid && menu.items.rows_shown >= 2, "{what}: {}", menu.items.rows_shown);
            c.bag.items_grid = Some(true);
            frame(&mut menu, &mut c, size, &mut state, |_| {});
            println!("{what} grid: cols {} rows {}", menu.items.cols, menu.items.rows_shown);
            assert!(menu.items.grid && menu.items.cols >= cols && menu.items.rows_shown >= 2, "{what}: {} {}", menu.items.cols, menu.items.rows_shown);
        }
        // landscape with List picked: a list
        c.bag.items_grid = Some(false);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(!menu.items.grid && menu.items.rows_shown >= 4);
    }

    /// ig: the Grid / List pill flips the view and asks it kept
    #[test]
    fn the_view_pill_flips_and_is_kept() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let r = nostalre_ui::frame::targets_of(&state)[&super::super::VIEW_ID.0];
        let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        });
        assert!(events.iter().any(|e| matches!(e, GameEvent::ItemsGridChanged { grid: false })), "{events:?}");
        assert_eq!(c.bag.items_grid, Some(false));
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(!menu.items.grid);
    }

    /// ig: the All grid in sections (Usable first); a double tap uses a potion, but a Butterfly Wing's opens its
    /// sheet (no teleport by accident); a hold opens the sheet with the actions (Equip, To bar, Drop)
    #[test]
    fn a_double_tap_uses_a_potion_and_a_wing_asks_through_its_sheet() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let shown = menu.items.shown(&c.inventory, &c.bag.favourites);
        let ranks: Vec<u8> = shown.iter().map(|i| bag_view::kind_rank(i)).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "grouped: {ranks:?}");
        assert_eq!((shown[0].item_id, shown[1].item_id, shown[2].item_id), (501, 602, 1201));
        let events = { let at = cell(&state, 0); frame(&mut menu, &mut c, LANDSCAPE, &mut state, double_tap(at)) };
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestUseItem { index: 2 })), "{events:?}");
        let events = { let at = cell(&state, 1); frame(&mut menu, &mut c, LANDSCAPE, &mut state, double_tap(at)) };
        assert!(!events.iter().any(|e| matches!(e, GameEvent::RequestUseItem { .. })), "{events:?}");
        // ta: the wing is picked (its pane offers Use), no Item Info sheet over Items
        assert!(!events.iter().any(|e| matches!(e, GameEvent::ShowItemSheet { .. })), "{events:?}");
        assert_eq!(menu.items.picked, 1);
        let events = { let at = cell(&state, 2); frame(&mut menu, &mut c, LANDSCAPE, &mut state, hold(at)) };
        assert!(!events.iter().any(|e| matches!(e, GameEvent::ShowItemSheet { .. })), "{events:?}");
        assert_eq!(menu.items.picked, 2, "a hold picks");
        // a double tap on the Knife wears it
        let events = { let at = cell(&state, 2); frame(&mut menu, &mut c, LANDSCAPE, &mut state, double_tap(at)) };
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestEquipItem { index: 4, .. })), "{events:?}");
    }

    /// ig: the Equip tab lists the worn Guard (marked): a double tap takes it off and it offers no Drop. fx2 (rv2
    /// F25): the worn pieces last (the first cell is something to put on); A on a worn piece shows it, Y takes it
    /// off; (F14) the pick follows the piece when the list re-sorts
    #[test]
    fn the_equip_tab_shows_worn_gear_to_take_off() {
        let mut c = bag();
        c.bag.filter = bag_view::EQUIP;
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let shown = menu.items.shown(&c.inventory, &c.bag.favourites);
        assert_eq!(shown.iter().map(|i| i.item_id).collect::<Vec<_>>(), vec![1201, 2101]);
        let events = { let at = cell(&state, 1); frame(&mut menu, &mut c, LANDSCAPE, &mut state, hold(at)) };
        assert!(!events.iter().any(|e| matches!(e, GameEvent::ShowItemSheet { .. })), "ta: no sheet over the pane: {events:?}");
        assert_eq!(menu.items.picked, 1);
        let events = { let at = cell(&state, 1); frame(&mut menu, &mut c, LANDSCAPE, &mut state, double_tap(at)) };
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestUnequipItem { index: 5 })), "{events:?}");
        // F13: the controller's row says what A does on it ("Details"), nothing where the pane's button has A
        assert_eq!(menu.items.pad_a(), Some("Details"));
        // A (Enter) on the worn Guard: its details, not a take-off; Y (Del) takes it off
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_enter = true);
        assert!(!events.iter().any(|e| matches!(e, GameEvent::RequestUnequipItem { .. })), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, GameEvent::ShowItemInfoDirect { .. })), "{events:?}");
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_delete = true);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestUnequipItem { index: 5 })), "{events:?}");
        assert!(!menu.items.asking(), "a worn piece is never asked to drop");
        // F14: the Knife picked and put on: the list re-sorts (the worn last) and the pick goes with the Knife
        let events = { let at = cell(&state, 0); frame(&mut menu, &mut c, LANDSCAPE, &mut state, double_tap(at)) };
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestEquipItem { index: 4, .. })), "{events:?}");
        assert_eq!(menu.items.picked, 0);
        c.inventory.clear_wear_state(5);
        c.inventory.update_wear_state(4, 2);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let shown = menu.items.shown(&c.inventory, &c.bag.favourites);
        assert_eq!(shown.iter().map(|i| i.item_id).collect::<Vec<_>>(), vec![2101, 1201]);
        assert_eq!(shown[menu.items.picked].item_id, 1201, "the pick follows the Knife");
        assert_eq!(menu.items.pad_a(), Some("Details"), "the Knife is worn now");
        // All leaves the worn piece out, as before
        c.bag.filter = bag_view::ALL;
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(!menu.items.shown(&c.inventory, &c.bag.favourites).iter().any(|i| i.item_id == 1201));
    }

    /// ig: an action tapped on the sheet is Items' own key on that item next frame: Drop asks how many, Use uses
    #[test]
    fn the_sheets_actions_are_items_own_keys() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(menu.item_sheet_action(3, 602, 2));
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(menu.items.asking(), "the drop question");
        menu.items.back();
        assert!(menu.item_sheet_action(3, 602, 0));
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestUseItem { index: 3 })), "{events:?}");
        // fx2 (rv2 F24): the Butterfly Wing moves the player: the menu closed with it
        assert!(!menu.is_open(), "the menu closes before the warp");
        let mut menu = items_menu();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        // an item no longer there: nothing
        assert!(menu.item_sheet_action(99, 602, 0));
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(!events.iter().any(|e| matches!(e, GameEvent::RequestUseItem { .. })), "{events:?}");
        menu.close();
        assert!(!menu.item_sheet_action(3, 602, 0));
    }

    /// ig: the D-pad walks the grid's cells over the section headers (Up/Down keep the column), A uses
    #[test]
    fn the_d_pad_walks_the_items_grid() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let cols = menu.items.cols;
        // Usable: 2 cells; Down goes over the Equipment header to the Knife (its row has one), then the card, then Etc
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_down = true);
        assert_eq!(menu.items.picked, 2);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_down = true);
        assert_eq!(menu.items.picked, 3);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_down = true);
        assert_eq!(menu.items.picked, 4);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_right = true);
        assert_eq!(menu.items.picked, 5);
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_down = true);
        assert_eq!(menu.items.picked, 5 + cols);
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_up = true);
        assert!(events.is_empty());
        assert_eq!(menu.items.picked, 5);
    }

    /// nm: the New marks: the tab counts them; the cursor (or a tap) moving onto one sees it at once; leaving Items
    /// sees the rest the opened tab showed, not those on tabs never opened
    #[test]
    fn new_marks_clear_on_a_pick_and_on_leaving_items() {
        let mut c = bag();
        c.bag.filter = bag_view::USABLE;
        let marked: Vec<Item> = c.inventory.all_items().iter().filter(|i| [501, 602, 909].contains(&i.item_id)).cloned().collect();
        for i in &marked {
            c.bag.new_items.mark(i);
        }
        let (potion, wing, etc) = (marked[0].clone(), marked[1].clone(), marked[2].clone());
        assert_eq!(crate::item_marks::new_in_bag(&c), 3);
        assert_eq!(c.bag.new_items.count(bag_view::listed(c.inventory.all_items(), bag_view::USABLE, 0, &c.bag.favourites)), 2);
        let mut menu = items_menu();
        let mut state = StateCache::new();
        // opening it: the potion under the cursor is not seen yet (it did not move there)
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        assert!(!events.iter().any(|e| matches!(e, GameEvent::NewItemsChanged)));
        assert!(c.bag.new_items.is_new(&potion) && c.bag.new_items.is_new(&wing));
        // a tap on the wing: seen at once
        let at = cell(&state, 1);
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        });
        assert!(events.iter().any(|e| matches!(e, GameEvent::NewItemsChanged)), "{events:?}");
        assert!(!c.bag.new_items.is_new(&wing) && c.bag.new_items.is_new(&potion));
        assert!(menu.take_seen_new().is_empty(), "nothing until Items is left");
        // leaving: the potion was shown, the Jellopy's tab never opened
        menu.close();
        let seen = menu.take_seen_new();
        assert!(seen.contains(&"501".to_string()) && !seen.contains(&"909".to_string()), "{seen:?}");
        assert!(c.bag.new_items.clear_keys(&seen));
        assert!(!c.bag.new_items.is_new(&potion));
        assert!(c.bag.new_items.is_new(&etc));
        assert!(menu.take_seen_new().is_empty());
    }

    /// nm: a cell's marks: the New dot (two meshes: its ring and the dot) and the upgrade arrow (two), not on a worn piece
    #[test]
    fn a_cell_draws_the_new_dot_and_the_upgrade_arrow() {
        let knife = item(4, 1201, ItemType::Weapon, 1, 2);
        let calls = |m: BagMarks| {
            let mut ctx = UiContext::new(800.0, 600.0);
            let mut state = StateCache::new();
            let mut ui = test_frame(&mut ctx, &mut state);
            bag_cell(&mut ui, Rect::new(10.0, 10.0, 60.0, 60.0), &knife, false, nostalre_game::stash::Mark::Rules, m);
            ui.draw_calls.len()
        };
        let plain = calls(BagMarks::default());
        assert_eq!(calls(BagMarks { new: true, ..Default::default() }), plain + 2);
        assert_eq!(calls(BagMarks { upgrade: true, ..Default::default() }), plain + 2);
        assert_eq!(calls(BagMarks { new: true, upgrade: true, ..Default::default() }), plain + 4);
        let worn = calls(BagMarks { worn: true, ..Default::default() });
        assert_eq!(calls(BagMarks { worn: true, upgrade: true, ..Default::default() }), worn, "never on what is worn");
    }

    /// nm: the Grid / List pill and the item pane's Drops pill had the same id (6629): a tap on List with equipment
    /// picked opened its drops in the Journal
    #[test]
    fn the_view_pill_has_its_own_id() {
        use super::super::*;
        let ids = [YES_ID, NO_ID, SETTINGS_FIELD_ID, STASH_MARK_ID, COMPARE_ID, JUNK_ID, SORT_ID, ART_ID, FAV_ID, DROPS_ID, VIEW_ID];
        for (n, a) in ids.iter().enumerate() {
            assert!(ids[n + 1..].iter().all(|b| b != a), "{a:?} twice");
        }
    }

    /// fx2 (rv2 F6, F25): the pane's main action follows the item: Use on a potion, Equip on gear, Insert on a card,
    /// Take off (Y) on a worn piece, and on a Jellopy no Use but its junk mark beside Drop
    #[test]
    fn the_main_action_follows_the_item() {
        let c = bag();
        let at = |id: u32| c.inventory.all_items().iter().find(|i| i.item_id == id).unwrap().clone();
        assert_eq!(primary(&c, &at(501)), Primary::Act("use"));
        assert_eq!(primary(&c, &at(602)), Primary::Act("use"));
        assert_eq!(primary(&c, &at(1201)), Primary::Act("equip"));
        assert_eq!(primary(&c, &at(4001)), Primary::Act("insert"));
        assert_eq!(primary(&c, &at(2101)), Primary::TakeOff);
        assert_eq!(primary(&c, &at(909)), Primary::Junk);
        assert!(moves_player(&at(602)) && !moves_player(&at(501)));
        // the Jellopy's buttons: Mark junk and Drop, at the places the scripts tap (6332, 6334)
        let mut c = c;
        c.bag.filter = bag_view::ETC;
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let data = DataTable::new();
        let (_, hints) = menu.items.footer(&BuildCtx::test(&mut c, &data));
        assert_eq!((hints[2].label, hints[2].key), ("mark junk", Some(Key::Junk)));
        assert!(!hints.iter().any(|h| h.key == Some(Key::Enter)), "no Use on a Jellopy");
        assert!(hints.iter().any(|h| h.label == "drop"));
        // A does nothing; the Junk button marks it
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| u.key_enter = true);
        assert!(!events.iter().any(|e| matches!(e, GameEvent::RequestUseItem { .. })), "{events:?}");
    }

    /// fx2 (rv2 F22): the grid's cells fill its width and are never under 44 points (66 units at 200%): on the 17
    /// Pro Max in landscape 8 across, not 7 small ones leaving a band
    #[test]
    fn the_grid_cells_fill_the_width_at_a_fingers_size() {
        for (w, min) in [(600.0, 66.0), (520.0, 66.0), (340.0, 44.0), (1000.0, 66.0), (50.0, 66.0)] {
            let (cols, cell) = fill_cells(w, min, 5.0);
            let used = cols as f32 * cell + (cols as f32 - 1.0) * 5.0;
            assert!(cell >= min.min(w) && used <= w && w - used < cols as f32 + 1.0, "{w}: {cols} x {cell}");
        }
        assert_eq!(fill_cells(600.0, 66.0, 5.0).0, 8);
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let r = nostalre_ui::frame::targets_of(&state)[&ROW_BASE_ID];
        println!("landscape: {} cols, cell {} units", menu.items.cols, r.w);
        assert!(r.w * LANDSCAPE.2 >= 44.0, "a cell is {} points", r.w * LANDSCAPE.2);
    }

    /// fx2 (rv2 F23): Favourite, Junk and the stash mark are one row of chips (same top, a finger's height), and the
    /// Junk chip marks a Jellopy
    #[test]
    fn the_marks_are_a_row_of_chips() {
        let mut c = bag();
        c.bag.filter = bag_view::ETC;
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let t = nostalre_ui::frame::targets_of(&state);
        let (f, j, m) = (t[&super::super::FAV_ID.0], t[&super::super::JUNK_ID.0], t[&super::super::STASH_MARK_ID.0]);
        assert!(f.y == j.y && j.y == m.y && f.x < j.x && j.x < m.x, "{f:?} {j:?} {m:?}");
        assert!(j.h * LANDSCAPE.2 >= 44.0 - 0.5, "a chip's tap is {} pt", j.h * LANDSCAPE.2);
        let at = (j.x + j.w / 2.0, j.y + j.h / 2.0);
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, |u| {
            (u.mouse_x, u.mouse_y) = at;
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        });
        assert!(events.iter().any(|e| matches!(e, GameEvent::JunkToggled { .. })), "{events:?}");
    }

    /// fx2 (rv2 F46): the Sort pill opens a menu of the orders; a row picks one and closes it
    #[test]
    fn the_sort_pill_opens_a_menu_of_orders() {
        let mut c = bag();
        let mut menu = items_menu();
        let mut state = StateCache::new();
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let tap = |r: Rect| move |u: &mut UiContext| {
            (u.mouse_x, u.mouse_y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            (u.mouse_clicked, u.mouse_pressed, u.mouse_down) = (true, true, true);
        };
        let pill = nostalre_ui::frame::targets_of(&state)[&super::super::SORT_ID.0];
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, tap(pill));
        assert!(!events.iter().any(|e| matches!(e, GameEvent::BagSortChanged { .. })), "no blind cycling: {events:?}");
        assert!(menu.items.sort_open.is_some());
        frame(&mut menu, &mut c, LANDSCAPE, &mut state, |_| {});
        let by_name = nostalre_ui::frame::targets_of(&state)[&(super::super::SORT_OPTION_BASE_ID + 2)];
        let events = frame(&mut menu, &mut c, LANDSCAPE, &mut state, tap(by_name));
        assert!(events.iter().any(|e| matches!(e, GameEvent::BagSortChanged { sort: 2 })), "{events:?}");
        assert!(menu.items.sort_open.is_none());
    }

    #[test]
    fn hotbar_items_are_known() {
        let c = bag();
        assert!(on_bar(&c).contains(&501) && !on_bar(&c).contains(&602));
        assert!(quick_use(&c, &item(2, 501, ItemType::Healing, 1, 0)));
        assert!(!quick_use(&c, &item(3, 602, ItemType::DelayConsume, 1, 0)));
        assert!(!quick_use(&c, &item(3, 604, ItemType::Usable, 1, 0)));
    }
}
