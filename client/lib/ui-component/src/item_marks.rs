//! nm (d57l): two marks on item cells, beside ig's (worn "E" and stash dot bottom left, refine and favourite star top
//! left, hotbar bar top middle, card / rare corner top right, count bottom right, junk greyed):
//!
//! - **New** (proposal 3): a small orange-red dot with a white ring in the top right corner, over the rarity
//!   corner's tip (nostalre_game::new_items says what is new);
//! - **Upgrade** (proposal 6): a green ▲ with a white ring in the bottom right corner, where a count would go
//!   (equipment never stacks, so never has one) (nostalre_game::upgrade says what beats the worn gear). Worse gets no
//!   mark: a red ▼ on most of the bag would be noise; the item's comparison still shows it.
//!
//! The same orange-red counts the new items on Items' tabs, the menu's Inventory tab and tile, and the HUD.
use crate::glass;
use nostalre_game::character::Character;
use nostalre_game::item::Item;
use nostalre_game::upgrade::{UpgradeCache, Verdict};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;
use std::sync::Mutex;

/// The badges' and the New dot's colour (the menu's points badge)
pub const NEW: [f32; 4] = glass::rgba(232, 92, 52, 1.0);

static UPGRADES: Mutex<Option<UpgradeCache>> = Mutex::new(None);

/// Whether `item` beats what `c` wears in its slot, for the job `job` (false until the item database is read)
pub fn upgrade(c: &Character, job: u16, item: &Item) -> bool {
    if !item.is_equipment() || item.is_equipped() {
        return false;
    }
    let Some(db) = nostalre_game::item_db::ItemDb::get() else {
        return false;
    };
    // fx2 (rv2 F44): only against something worn: a piece for an empty slot is no upgrade mark (it lit 7 of 9)
    let locations = if item.location != 0 { item.location } else { db.item(item.item_id).map_or(0, |e| e.locations) };
    if !fills_occupied(c, locations) {
        return false;
    }
    UPGRADES
        .lock()
        .map(|mut u| u.get_or_insert_with(UpgradeCache::default).get(db, c, job, item) == Some(Verdict::Better))
        .unwrap_or(false)
}

/// fx2 (rv2 F44): something is worn where a piece for `locations` would go (an accessory: in either hand)
pub fn fills_occupied(c: &Character, locations: u32) -> bool {
    use nostalre_game::item_db::eqp;
    if locations == eqp::ACC {
        return c.inventory.all_items().iter().any(|i| i.is_equipped() && i.wear_state & eqp::ACC != 0);
    }
    !nostalre_game::compare::replaced(c, locations, None).is_empty()
}

/// fx2 (rv2 F44): the marks a bag cell carries, in words for the item's pane (the cells' corners have no legend)
pub fn explain(worn: bool, bar: bool, upgrade: bool, new: bool, junk: bool) -> String {
    let mut out: Vec<&str> = Vec::new();
    if worn {
        out.push("E: worn");
    }
    if new {
        out.push("New");
    }
    if upgrade {
        out.push("Green arrow: better than what you wear");
    }
    if bar {
        out.push("On your hotbar");
    }
    if junk {
        out.push("Junk");
    }
    out.join(" · ")
}

/// The New dot in a cell's top right corner
pub fn draw_new(ui: &mut UiFrame, r: Rect) {
    let d = (r.w * 0.17).clamp(7.0, 11.0).floor();
    let dr = Rect::new(r.x + r.w - d - 3.0, r.y + 3.0, d, d);
    glass::push(ui, glass::rounded(glass::inset(dr, -1.5), d / 2.0 + 1.5, glass::WHITE));
    glass::push(ui, glass::rounded(dr, d / 2.0, NEW));
}

/// The upgrade arrow in a cell's bottom right corner
pub fn draw_upgrade(ui: &mut UiFrame, r: Rect) {
    let s = (r.w * 0.26).clamp(10.0, 16.0).floor();
    let (x1, y1) = (r.x + r.w - 4.0, r.y + r.h - 4.0);
    let (x0, y0) = (x1 - s, y1 - s * 0.9);
    let o = 1.8;
    glass::push(ui, glass::triangle([(x0 + x1) / 2.0, y0 - o * 1.4], [x1 + o, y1 + o * 0.7], [x0 - o, y1 + o * 0.7], glass::WHITE));
    glass::push(ui, glass::triangle([(x0 + x1) / 2.0, y0], [x1, y1], [x0, y1], glass::GOOD));
}

/// A count pill ("3", "99+") with its right edge at `right`, centred on `cy`; its width
pub fn count_badge(ui: &mut UiFrame, right: f32, cy: f32, n: usize, scale: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let t = if n > 99 { "99+".to_string() } else { n.to_string() };
    let h = (glass::line(ui, scale) + 2.0).ceil();
    let w = (glass::measure_bold(ui, &t, scale) + 10.0).max(h).ceil();
    let b = Rect::new(right - w, (cy - h / 2.0).floor(), w, h);
    glass::push(ui, glass::rounded(glass::inset(b, -1.5), h / 2.0 + 1.5, glass::WHITE));
    glass::push(ui, glass::rounded(b, h / 2.0, NEW));
    glass::text_bold(ui, (b.x + (w - glass::measure_bold(ui, &t, scale)) / 2.0).floor(), glass::baseline_in(ui, b, scale), &t, glass::WHITE, scale);
    w
}

/// How many of the bag's stacks are new
pub fn new_in_bag(c: &Character) -> usize {
    c.bag.new_items.count(c.inventory.all_items())
}

#[cfg(test)]
mod fx2_tests {
    use super::*;
    use nostalre_game::item::ItemType;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::item_db::eqp;

    /// fx2 (rv2 F44): an upgrade mark only where something is worn; the marks in words
    #[test]
    fn upgrades_need_something_worn_and_the_marks_are_explained() {
        let mut c = Character::new();
        assert!(!fills_occupied(&c, eqp::HEAD_TOP));
        let mut hat = Item::from_tables(2220, ItemType::Armor, &DataTable::new());
        (hat.index, hat.count, hat.location, hat.wear_state) = (3, 1, eqp::HEAD_TOP, eqp::HEAD_TOP);
        c.inventory.add_item(hat);
        assert!(fills_occupied(&c, eqp::HEAD_TOP));
        assert!(!fills_occupied(&c, eqp::ARMOR));
        assert!(!fills_occupied(&c, eqp::ACC));
        assert_eq!(explain(true, true, false, false, false), "E: worn · On your hotbar");
        assert_eq!(explain(false, false, false, false, false), "");
    }
}
