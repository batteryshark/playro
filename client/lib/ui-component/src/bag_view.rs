//! mH-1: what a bag-like list shows and in what order, shared by Items (the glass menu) and the glass storage
//! (Kafra and guild): the kinds (All, Usable, Equip, Cards, Etc, Favourites), equipment by slot under Equip, and
//! the orders (as picked up / as stored, by kind, by name, by weight, newest first). The picks are kept in
//! config.json (Character's `bag` prefs), so they stay across sessions.
//!
//! A pick is one "stop" (a u8): the kinds and, under Equip, its slots, in the order LT/RT (Items) or LB/RB
//! (storage) walk them on a controller. A touch screen shows the kinds as tabs and the slots as chips under them.
use nostalre_game::item::{InventoryTab, Item};

/// The kinds across the top: their label and their stop
pub const KIND_TABS: [(&str, u8); 6] = [
    ("All", ALL),
    ("Usable", USABLE),
    ("Gear", EQUIP),
    ("Cards", CARDS),
    ("Etc", ETC),
    ("Favourites", FAVOURITES),
];

pub const ALL: u8 = 0;
pub const USABLE: u8 = 1;
/// Equip, every slot; EQUIP + 1 + n: the slot SLOTS[n]
pub const EQUIP: u8 = 2;
/// Equipment by slot: a chip's label and the equip-location bits it takes
pub const SLOTS: [(&str, u32); 9] = [
    ("Weapon", 2),
    ("Shield", 32),
    ("Head", 1 | 256 | 512),
    ("Armour", 16),
    ("Garment", 4),
    ("Shoes", 64),
    ("Accessory", 8 | 128),
    ("Ammo", 32768),
    // costumes and shadow gear
    ("Costume", 1024 | 2048 | 4096 | 8192 | 65536 | 131072 | 262144 | 524288 | 1048576 | 2097152),
];
pub const CARDS: u8 = EQUIP + 1 + SLOTS.len() as u8;
pub const ETC: u8 = CARDS + 1;
pub const FAVOURITES: u8 = ETC + 1;
/// How many stops there are
pub const STOPS: u8 = FAVOURITES + 1;

/// The orders, Items' labels (storage calls the first "As stored")
pub const SORT_LABELS: [&str; 5] = ["As picked up", "By kind", "By name", "By weight", "Newest first"];
pub const STORAGE_SORT_LABELS: [&str; 5] = ["As stored", "By kind", "By name", "By weight", "Newest first"];
pub const SORTS: u8 = SORT_LABELS.len() as u8;

/// The kind tab a stop is under (its index in KIND_TABS)
pub fn tab_of(stop: u8) -> usize {
    match stop {
        ALL => 0,
        USABLE => 1,
        s if (EQUIP..CARDS).contains(&s) => 2,
        CARDS => 3,
        ETC => 4,
        _ => 5,
    }
}

/// The slot chip a stop picks (None: every slot, or not under Equip)
pub fn slot_of(stop: u8) -> Option<usize> {
    (stop > EQUIP && stop < CARDS).then(|| (stop - EQUIP - 1) as usize)
}

/// The stop of a slot chip
pub fn slot_stop(slot: usize) -> u8 {
    EQUIP + 1 + slot as u8
}

/// The next (or previous) stop, around
pub fn step(stop: u8, forward: bool) -> u8 {
    let stop = stop.min(STOPS - 1);
    if forward { (stop + 1) % STOPS } else { (stop + STOPS - 1) % STOPS }
}

/// sv (playtest: "you have to switch through every submenu"): the next (or previous) kind tab, around, skipping Equip's
/// slot chips (Equip lands on all of its slots; the chips stay a tap away). The controller's LB/RB (storage) and
/// LT/RT (Items) step by this
pub fn step_tab(stop: u8, forward: bool) -> u8 {
    let n = KIND_TABS.len();
    let at = tab_of(stop.min(STOPS - 1));
    let next = if forward { (at + 1) % n } else { (at + n - 1) % n };
    KIND_TABS[next].1
}

/// kg (playtest: "how do I get between the different filters in the inventory now that we don't tab through them?"):
/// the next (or previous) sub-filter of the kind `stop` is under, around (Equip: All, Weapon ... Costume); a kind
/// without any stays. A controller steps them with View held and LT/RT (LB/RB too in storage)
pub fn step_sub(stop: u8, forward: bool) -> u8 {
    if !has_subs(stop) {
        return stop;
    }
    let n = SLOTS.len() as u8 + 1;
    let at = stop.min(STOPS - 1) - EQUIP;
    EQUIP + if forward { (at + 1) % n } else { (at + n - 1) % n }
}

/// kg: the kind `stop` is under has sub-filters (Equip's slot chips)
pub fn has_subs(stop: u8) -> bool {
    tab_of(stop.min(STOPS - 1)) == 2
}

/// Whether `item` is under `stop`
pub fn matches(item: &Item, stop: u8, favourites: &std::collections::HashSet<u32>) -> bool {
    let equipment = item.is_equipment();
    match stop {
        ALL => true,
        USABLE => item.tab() == InventoryTab::Usable,
        EQUIP => equipment,
        CARDS => item.is_card(),
        ETC => item.tab() == InventoryTab::Etc && !item.is_card() && !item.is_ammunition(),
        FAVOURITES => favourites.contains(&item.item_id),
        s => match slot_of(s) {
            Some(n) => {
                let loc = item.equip_location();
                let (_, bits) = SLOTS[n];
                equipment
                    && loc & bits != 0
                    // a two-handed weapon (both hands) is a weapon, not a shield
                    && !(bits == 32 && loc & 2 != 0)
            }
            None => false,
        },
    }
}

/// The weight of a stack, from the bundled item db (0 when unknown)
fn stack_weight(item: &Item) -> u32 {
    let db = nostalre_game::item_db::ItemDb::get();
    db.and_then(|d| d.item(item.item_id)).map_or(0, |e| e.weight) * item.count.max(1) as u32
}

/// `items` (in the order they came: the bag's as picked up, the storage's as stored) put in `sort`'s order
pub fn sort(items: &mut Vec<&Item>, sort: u8) {
    sort_by(items, sort, stack_weight);
}

fn sort_by(items: &mut Vec<&Item>, sort: u8, weight: impl Fn(&Item) -> u32) {
    match sort {
        1 => items.sort_by_key(|i| (kind_rank(i), i.item_type as u32, i.item_id, i.index)),
        2 => items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.index.cmp(&b.index))),
        3 => items.sort_by(|a, b| weight(b).cmp(&weight(a)).then(a.index.cmp(&b.index))),
        4 => items.reverse(),
        _ => {}
    }
}

/// kg: the sections of a grid's All (kind_rank's order), each with its header's label
pub const SECTION_LABELS: [&str; 4] = ["Usable", "Gear", "Cards", "Etc"];

/// By kind: usable, equipment, cards, the rest (kg: the All grid's sections, SECTION_LABELS)
pub fn kind_rank(item: &Item) -> u8 {
    if item.tab() == InventoryTab::Usable {
        0
    } else if item.is_equipment() {
        1
    } else if item.is_card() {
        2
    } else {
        3
    }
}

/// The items of `all` under `stop` (not worn), in `order`
pub fn listed<'a>(all: &'a [Item], stop: u8, order: u8, favourites: &std::collections::HashSet<u32>) -> Vec<&'a Item> {
    let mut list: Vec<&Item> = all
        .iter()
        .filter(|i| i.count > 0 && !i.is_equipped() && matches(i, stop, favourites))
        .collect();
    sort(&mut list, order);
    list
}

/// A small five-pointed star (Favourites' mark), filled or as an outline ring of five points
pub fn star(ui: &mut nostalre_ui::frame::UiFrame, cx: f32, cy: f32, r: f32, color: [f32; 4], filled: bool) {
    use crate::glass;
    let point = |k: usize, radius: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        [cx + radius * a.cos(), cy + radius * a.sin()]
    };
    let inner = r * 0.45;
    let centre = [cx, cy];
    if filled {
        for k in 0..10 {
            let (ra, rb) = if k % 2 == 0 { (r, inner) } else { (inner, r) };
            glass::push(ui, glass::triangle(centre, point(k, ra), point(k + 1, rb), color));
        }
    } else {
        let w = (r * 0.18).max(1.2);
        for k in 0..10 {
            let (ra, rb) = if k % 2 == 0 { (r, inner) } else { (inner, r) };
            glass::push(ui, glass::line_mesh(point(k, ra), point(k + 1, rb), w, color));
        }
    }
}

/// mH-1: a row of chips (label, stop), the picked one blue; as many as fit, kept so the picked one shows (the first
/// chip always, an ellipsis where some are left out). Returns the stop of a chip tapped
pub fn chip_strip(ui: &mut nostalre_ui::frame::UiFrame, base_id: u32, r: nostalre_ui::rect::Rect, chips: &[(&str, u8)], picked: u8) -> Option<u8> {
    use crate::glass;
    let gap = 6.0;
    let scale = 0.8;
    let widths: Vec<f32> = chips.iter().map(|(l, _)| (glass::measure_bold(ui, l, scale) + 22.0).ceil()).collect();
    let at = chips.iter().position(|c| c.1 == picked).unwrap_or(0);
    // the window [from, to): starts after the first chip as late as needed for the picked one to fit
    let fits = |from: usize, to: usize| widths[0] + widths[from.max(1)..to].iter().map(|w| w + gap).sum::<f32>() <= r.w;
    let mut from = 1;
    while from < at && !fits(from, at + 1) {
        from += 1;
    }
    let mut to = (at + 1).max(from).min(chips.len());
    while to < chips.len() && fits(from, to + 1) {
        to += 1;
    }
    let mut x = r.x;
    let mut tapped = None;
    for i in std::iter::once(0).chain(from..to) {
        let cr = nostalre_ui::rect::Rect::new(x, r.y, widths[i], r.h);
        let on = chips[i].1 == picked;
        let resp = ui.interact(nostalre_ui::frame::WidgetId(base_id + i as u32), ui.touch_hit(cr));
        let (top, bottom) = if on { (glass::NAVY_TOP, glass::NAVY_BOTTOM) } else { (glass::rgba(255, 255, 255, 0.85), glass::rgba(232, 236, 244, 0.85)) };
        glass::push(ui, glass::rounded(cr, cr.h / 2.0, glass::GOLD_LIGHT));
        glass::push(ui, glass::rounded_grad(glass::inset(cr, 1.5), cr.h / 2.0 - 1.5, top, bottom));
        glass::text_centered(ui, cr.x + cr.w / 2.0, glass::baseline_in(ui, cr, scale), chips[i].0, if on { glass::WHITE } else { glass::INK_SOFT }, scale);
        if resp.clicked() {
            tapped = Some(chips[i].1);
        }
        x += widths[i] + gap;
        if i == 0 && from > 1 {
            glass::text(ui, x - 2.0, glass::baseline_in(ui, cr, scale), "…", glass::INK_FAINT, scale);
            x += glass::measure(ui, "…", scale) + gap;
        }
    }
    if to < chips.len() {
        glass::text(ui, x, glass::baseline_in(ui, r, scale), "…", glass::INK_FAINT, scale);
    }
    tapped
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;
    use std::collections::HashSet;

    fn item(index: u16, item_id: u32, item_type: ItemType, location: u32, name: &str) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type,
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location,
            wear_state: 0,
            name: name.into(),
            resource_name: None,
        }
    }

    fn bag() -> Vec<Item> {
        vec![
            item(2, 501, ItemType::Healing, 0, "Red Potion"),
            item(3, 1201, ItemType::Weapon, 2, "Knife"),
            item(4, 1116, ItemType::Weapon, 34, "Katana"),
            item(5, 2101, ItemType::Armor, 32, "Guard"),
            item(6, 4001, ItemType::Card, 0, "Poring Card"),
            item(7, 909, ItemType::Etc, 0, "Jellopy"),
            item(8, 1750, ItemType::Ammo, 32768, "Arrow"),
            item(9, 2601, ItemType::Armor, 136, "Ring"),
            item(10, 2220, ItemType::Armor, 256, "Hat"),
        ]
    }

    fn ids(list: &[&Item]) -> Vec<u32> {
        list.iter().map(|i| i.item_id).collect()
    }

    #[test]
    fn kinds_and_slots_filter() {
        let b = bag();
        let none = HashSet::new();
        assert_eq!(listed(&b, ALL, 0, &none).len(), 9);
        assert_eq!(ids(&listed(&b, USABLE, 0, &none)), vec![501]);
        assert_eq!(ids(&listed(&b, EQUIP, 0, &none)), vec![1201, 1116, 2101, 1750, 2601, 2220]);
        assert_eq!(ids(&listed(&b, CARDS, 0, &none)), vec![4001]);
        assert_eq!(ids(&listed(&b, ETC, 0, &none)), vec![909]);
        // a two-handed weapon is under Weapon, not Shield
        assert_eq!(ids(&listed(&b, slot_stop(0), 0, &none)), vec![1201, 1116]);
        assert_eq!(ids(&listed(&b, slot_stop(1), 0, &none)), vec![2101]);
        assert_eq!(ids(&listed(&b, slot_stop(2), 0, &none)), vec![2220]);
        assert_eq!(ids(&listed(&b, slot_stop(6), 0, &none)), vec![2601]);
        assert_eq!(ids(&listed(&b, slot_stop(7), 0, &none)), vec![1750]);
        let favs: HashSet<u32> = [909, 1201].into_iter().collect();
        assert_eq!(ids(&listed(&b, FAVOURITES, 0, &favs)), vec![1201, 909]);
    }

    #[test]
    fn worn_items_are_left_out() {
        let mut b = bag();
        b[1].wear_state = 2;
        assert!(!ids(&listed(&b, ALL, 0, &HashSet::new())).contains(&1201));
    }

    #[test]
    fn orders() {
        let b = bag();
        let none = HashSet::new();
        let mut l: Vec<&Item> = b.iter().filter(|i| matches(i, ALL, &none)).collect();
        sort_by(&mut l, 2, |_| 0);
        assert_eq!(l[0].name, "Arrow");
        sort_by(&mut l, 0, |_| 0);
        let mut newest: Vec<&Item> = b.iter().collect();
        sort_by(&mut newest, 4, |_| 0);
        assert_eq!(newest[0].item_id, 2220);
        let mut heavy: Vec<&Item> = b.iter().collect();
        sort_by(&mut heavy, 3, |i| if i.item_id == 909 { 50 } else { 1 });
        assert_eq!(heavy[0].item_id, 909);
        let mut kind: Vec<&Item> = b.iter().rev().collect();
        sort_by(&mut kind, 1, |_| 0);
        assert_eq!(kind[0].item_id, 501);
        assert_eq!(kind.last().unwrap().item_id, 909);
    }

    #[test]
    fn stops_walk_around_and_map_to_tabs() {
        assert_eq!(step(STOPS - 1, true), ALL);
        assert_eq!(step(ALL, false), FAVOURITES);
        assert_eq!(tab_of(slot_stop(3)), 2);
        assert_eq!(slot_of(slot_stop(3)), Some(3));
        assert_eq!(slot_of(EQUIP), None);
        assert_eq!(tab_of(FAVOURITES), 5);
        assert_eq!(KIND_TABS.iter().map(|t| tab_of(t.1)).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
        // sv: by tab: Equip (or any of its slots) to Cards in one step, and back to Equip's all
        assert_eq!(step_tab(USABLE, true), EQUIP);
        assert_eq!(step_tab(EQUIP, true), CARDS);
        assert_eq!(step_tab(slot_stop(4), true), CARDS);
        assert_eq!(step_tab(CARDS, false), EQUIP);
        assert_eq!(step_tab(ALL, false), FAVOURITES);
        assert_eq!(step_tab(FAVOURITES, true), ALL);
        // kg: the sub-filters inside a kind: Equip's slots, around; a kind without any stays
        assert_eq!(step_sub(EQUIP, true), slot_stop(0));
        assert_eq!(step_sub(slot_stop(0), true), slot_stop(1));
        assert_eq!(step_sub(slot_stop(SLOTS.len() - 1), true), EQUIP);
        assert_eq!(step_sub(EQUIP, false), slot_stop(SLOTS.len() - 1));
        assert_eq!(step_sub(CARDS, true), CARDS);
        assert_eq!(step_sub(ALL, false), ALL);
        assert!(has_subs(slot_stop(3)) && !has_subs(USABLE));
    }
}

/// ux (audit: the Grid / List pill named the other view): the view's icon, the one a tap turns to: four squares
/// (the grid) or three lines (the list), `s` across, centred on `cx`, `cy`
pub fn view_icon(ui: &mut nostalre_ui::frame::UiFrame, cx: f32, cy: f32, s: f32, grid: bool, color: [f32; 4]) {
    use crate::glass;
    use nostalre_ui::rect::Rect;
    let (x, y) = ((cx - s / 2.0).round(), (cy - s / 2.0).round());
    if grid {
        let c = ((s - 3.0) / 2.0).floor();
        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            glass::push(ui, glass::rounded(Rect::new(x + i * (c + 3.0), y + j * (c + 3.0), c, c), 2.0, color));
        }
    } else {
        let h = (s * 0.16).max(2.0).round();
        for k in 0..3 {
            let ly = y + (k as f32 * (s - h) / 2.0).round();
            glass::push(ui, glass::rounded(Rect::new(x, ly, h, h), h / 2.0, color));
            glass::push(ui, glass::rounded(Rect::new(x + h + 3.0, ly, s - h - 3.0, h), h / 2.0, color));
        }
    }
}

/// ux: the order's icon (three bars, shorter down), `s` high, its left at `x`, centred on `cy`; returns its width
pub fn sort_icon(ui: &mut nostalre_ui::frame::UiFrame, x: f32, cy: f32, s: f32, color: [f32; 4]) -> f32 {
    use crate::glass;
    use nostalre_ui::rect::Rect;
    let h = (s * 0.17).max(2.0).round();
    let y = (cy - s / 2.0).round();
    for (k, w) in [1.0, 0.7, 0.4].into_iter().enumerate() {
        let ly = y + (k as f32 * (s - h) / 2.0).round();
        glass::push(ui, glass::rounded(Rect::new(x, ly, (s * w).round(), h), h / 2.0, color));
    }
    s
}

/// ux: a pill with the order's icon before `label` (the order's name alone, no "Sort:" / "Order:"): true when tapped.
/// `glyph`: a controller's button for it, drawn before the icon
pub fn sort_pill(
    ui: &mut nostalre_ui::frame::UiFrame,
    id: nostalre_ui::frame::WidgetId,
    r: nostalre_ui::rect::Rect,
    label: &str,
    scale: f32,
    enabled: bool,
    glyph: Option<crate::pad_glyph::PadGlyph>,
) -> bool {
    use crate::glass;
    let tapped = glass::button_scaled(ui, id, r, "", glass::Kind::Secondary, enabled, scale);
    let a = if enabled { 1.0 } else { 0.45 };
    let ink = [glass::INK[0], glass::INK[1], glass::INK[2], a];
    let s = (r.h * 0.36).round();
    let gsize = (r.h * 0.5).clamp(18.0, 30.0).round();
    let gw = glyph.map_or(0.0, |g| crate::pad_glyph::width(g, gsize) + 6.0);
    let tw = glass::measure_bold(ui, label, scale);
    let total = gw + s + 6.0 + tw;
    let mut x = (r.x + ((r.w - total) / 2.0).max(8.0)).round();
    if let Some(g) = glyph {
        crate::pad_glyph::draw(ui, crate::pad_glyph::PadStyle::Xbox, g, x + (gw - 6.0) / 2.0, r.y + r.h / 2.0, gsize, a);
        x += gw;
    }
    sort_icon(ui, x, r.y + r.h / 2.0, s, ink);
    x += s + 6.0;
    let label = glass::fit_bold(ui, label, r.x + r.w - 8.0 - x, scale);
    glass::text_bold(ui, x, glass::baseline_in(ui, r, scale), &label, ink, scale);
    tapped
}

/// ux: the width [`sort_pill`] wants for `label`
pub fn sort_pill_w(ui: &nostalre_ui::frame::UiFrame, h: f32, label: &str, scale: f32, glyph: Option<crate::pad_glyph::PadGlyph>) -> f32 {
    let gsize = (h * 0.5).clamp(18.0, 30.0).round();
    let gw = glyph.map_or(0.0, |g| crate::pad_glyph::width(g, gsize) + 6.0);
    (gw + (h * 0.36).round() + 6.0 + crate::glass::measure_bold(ui, label, scale) + 26.0).ceil()
}

/// ux: the Grid / List pill as an icon (the view a tap turns to); `glyph` a controller's button before it
pub fn view_pill(
    ui: &mut nostalre_ui::frame::UiFrame,
    id: nostalre_ui::frame::WidgetId,
    r: nostalre_ui::rect::Rect,
    grid_now: bool,
    enabled: bool,
    glyph: Option<crate::pad_glyph::PadGlyph>,
) -> bool {
    use crate::glass;
    let tapped = glass::button_scaled(ui, id, r, "", glass::Kind::Secondary, enabled, 0.8);
    let a = if enabled { 1.0 } else { 0.45 };
    let ink = [glass::INK[0], glass::INK[1], glass::INK[2], a];
    let s = (r.h * 0.42).round();
    let gsize = (r.h * 0.5).clamp(18.0, 30.0).round();
    let gw = glyph.map_or(0.0, |g| crate::pad_glyph::width(g, gsize) + 6.0);
    let x = (r.x + (r.w - gw - s) / 2.0).round();
    if let Some(g) = glyph {
        crate::pad_glyph::draw(ui, crate::pad_glyph::PadStyle::Xbox, g, x + (gw - 6.0) / 2.0, r.y + r.h / 2.0, gsize, a);
    }
    view_icon(ui, x + gw + s / 2.0, r.y + r.h / 2.0, s, !grid_now, ink);
    tapped
}

/// ux: the width [`view_pill`] wants
pub fn view_pill_w(h: f32, glyph: Option<crate::pad_glyph::PadGlyph>) -> f32 {
    let gsize = (h * 0.5).clamp(18.0, 30.0).round();
    let gw = glyph.map_or(0.0, |g| crate::pad_glyph::width(g, gsize) + 6.0);
    (gw + (h * 0.42).round() + 30.0).ceil().max(h * 1.3)
}

/// ux (audit: "empty" three times): an empty card slot as a hollow socket, a ring in the tile's middle
pub fn socket(ui: &mut nostalre_ui::frame::UiFrame, r: nostalre_ui::rect::Rect) {
    use crate::glass;
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let rad = (r.w.min(r.h) * 0.2).max(5.0);
    let n = 28;
    let at = |k: usize| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        [cx + rad * a.cos(), cy + rad * a.sin()]
    };
    for k in 0..n {
        glass::push(ui, glass::line_mesh(at(k), at(k + 1), 2.0, glass::INK_FAINT));
    }
}

