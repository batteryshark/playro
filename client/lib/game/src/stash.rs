//! sv: the storage's "Stash" (Diablo's and Terraria's habits): one press puts away everything the rules pick (cards,
//! gems and ores, rare items, what the storage already keeps, spare equipment, the items marked "always"), never
//! what is worn, on the hotbar, in a gear set, a favourite, marked "never", kept topped up (restock) or a quest item
//! (`Trade: NoStorage`). "Take all" and "Restock" plan the other way, inside the bag's kinds and under the 90%
//! weight line (ow: no attacks from there).
//!
//! The rules and marks are the character's (config.json `stash_prefs`, keyed by character id; a new key, so an
//! older build ignores it). The plans are pure: the storage window shows them before anything moves, and the client
//! sends them one move at a time (client/src/stash.rs).
use crate::item::{InventoryTab, Item};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Blue, yellow and red gemstones, the jewels (Garnet..Cracked Diamond), rough and refined Oridecon and Elunium,
/// Carnium and Bradium, the HD and enriched ores, the four elemental ores (Flame Heart, Mystic Frozen, Rough Wind,
/// Great Nature)
pub const GEMS_AND_ORES: &[u32] = &[
    715, 716, 717, 718, 719, 720, 721, 722, 723, 724, 725, 726, 727, 728, 729, 730, 731, 732, 733, 756, 757, 984, 985,
    994, 995, 996, 997, 6223, 6224, 6240, 6241, 7619, 7620,
];

/// A drop this rare or rarer (in 1/100 %: 50 is 0.5%) makes an etc item "rare"
pub const RARE_DROP_RATE: u32 = 50;

/// The 90% line (ow): a take never carries the bag past it
pub const MAJOR_OVERWEIGHT_PERCENT: i64 = 90;

/// The stash's rules (each one on or off)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StashRules {
    pub cards: bool,
    pub gems: bool,
    pub rare: bool,
    /// Items the storage already keeps (Terraria's "quick stack"): etc items and materials, not usables or ammo
    pub kept_here: bool,
    /// Equipment not worn (off to start with)
    pub spare_gear: bool,
    /// The items marked "always stash"
    pub always: bool,
}

impl Default for StashRules {
    fn default() -> Self {
        Self { cards: true, gems: true, rare: true, kept_here: true, spare_gear: false, always: true }
    }
}

/// Why an item goes, one per rule, in the order they are tried and shown
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    Always,
    Card,
    Gem,
    Rare,
    KeptHere,
    SpareGear,
}

/// The rules as the sheet lists them (and the plan's lines are ordered)
pub const REASONS: [Reason; 6] = [Reason::Card, Reason::Gem, Reason::Rare, Reason::KeptHere, Reason::SpareGear, Reason::Always];

impl Reason {
    /// The rule's name on its toggle
    pub fn label(self) -> &'static str {
        match self {
            Reason::Card => "Cards",
            Reason::Gem => "Gems and ores",
            Reason::Rare => "Rare items",
            Reason::KeptHere => "Already in storage",
            Reason::SpareGear => "Equipment not worn",
            Reason::Always => "Marked Always",
        }
    }

    /// The short tag on a preview line
    pub fn tag(self) -> &'static str {
        match self {
            Reason::Card => "Card",
            Reason::Gem => "Gem",
            Reason::Rare => "Rare",
            Reason::KeptHere => "Kept",
            Reason::SpareGear => "Spare",
            Reason::Always => "Always",
        }
    }

    pub fn on(self, r: &StashRules) -> bool {
        match self {
            Reason::Card => r.cards,
            Reason::Gem => r.gems,
            Reason::Rare => r.rare,
            Reason::KeptHere => r.kept_here,
            Reason::SpareGear => r.spare_gear,
            Reason::Always => r.always,
        }
    }

    pub fn toggle(self, r: &mut StashRules) {
        let f = match self {
            Reason::Card => &mut r.cards,
            Reason::Gem => &mut r.gems,
            Reason::Rare => &mut r.rare,
            Reason::KeptHere => &mut r.kept_here,
            Reason::SpareGear => &mut r.spare_gear,
            Reason::Always => &mut r.always,
        };
        *f = !*f;
    }
}

/// An item's mark: left to the rules, always stashed, never stashed (locked), or kept topped up in the bag
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Rules,
    Always,
    Never,
    Restock(u16),
}

impl Mark {
    pub fn label(self) -> String {
        match self {
            Mark::Rules => "Auto stash".into(),
            Mark::Always => "Always stash".into(),
            Mark::Never => "Never stash".into(),
            Mark::Restock(n) => format!("Restock {n}"),
        }
    }

    /// The small tag on a row (none for Rules)
    pub fn tag(self) -> Option<String> {
        match self {
            Mark::Rules => None,
            Mark::Always => Some("Always".into()),
            Mark::Never => Some("Never".into()),
            Mark::Restock(n) => Some(format!("Keep {n}")),
        }
    }
}

/// The character's rules and marks (config.json `stash_prefs["<char id>"]`)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StashPrefs {
    pub rules: StashRules,
    pub always: Vec<u32>,
    pub never: Vec<u32>,
    /// (item id, how many to keep in the bag): pulled from the storage when it opens
    pub restock: Vec<(u32, u16)>,
}

/// A restock line keeps at most this many
pub const RESTOCK_MAX: u16 = 30000;

impl StashPrefs {
    pub fn mark(&self, item_id: u32) -> Mark {
        if self.always.contains(&item_id) {
            Mark::Always
        } else if self.never.contains(&item_id) {
            Mark::Never
        } else if let Some((_, n)) = self.restock.iter().find(|(i, _)| *i == item_id) {
            Mark::Restock(*n)
        } else {
            Mark::Rules
        }
    }

    pub fn set_mark(&mut self, item_id: u32, mark: Mark) {
        self.always.retain(|&i| i != item_id);
        self.never.retain(|&i| i != item_id);
        self.restock.retain(|(i, _)| *i != item_id);
        match mark {
            Mark::Rules => {}
            Mark::Always => self.always.push(item_id),
            Mark::Never => self.never.push(item_id),
            Mark::Restock(n) => self.restock.push((item_id, n.clamp(1, RESTOCK_MAX))),
        }
        self.always.sort_unstable();
        self.never.sort_unstable();
        self.restock.sort_unstable();
    }

    /// The next mark: rules, always, never, then restock (only for what the bag uses up: usables and ammo, keeping
    /// `in_bag`, or 10 when none is carried), back to rules
    pub fn cycle(&mut self, item_id: u32, restockable: bool, in_bag: i32) -> Mark {
        let next = match self.mark(item_id) {
            Mark::Rules => Mark::Always,
            Mark::Always => Mark::Never,
            Mark::Never if restockable => Mark::Restock(if in_bag > 0 { in_bag.min(i32::from(RESTOCK_MAX)) as u16 } else { 10 }),
            Mark::Never | Mark::Restock(_) => Mark::Rules,
        };
        self.set_mark(item_id, next);
        next
    }
}

/// What an item is beyond the bag's line, from the server's databases
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    /// `Trade: NoStorage` (or `NoGuildStorage` at a guild's): quest and bound items
    pub no_storage: bool,
    /// mG's glint tiers (slotted equipment, a level 3-4 weapon) or an etc item no monster drops above 0.5%
    pub rare: bool,
    /// One stack's weight (in tenths, as the server counts)
    pub weight: u32,
}

/// Why a matching item stays in the bag
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guard {
    Worn,
    Hotbar,
    GearSet,
    Favourite,
    Never,
    Restock,
    Quest,
}

impl Guard {
    pub fn label(self) -> &'static str {
        match self {
            Guard::Worn => "worn",
            Guard::Hotbar => "on the hotbar",
            Guard::GearSet => "in a gear set",
            Guard::Favourite => "favourite",
            Guard::Never => "Never",
            Guard::Restock => "restocked",
            Guard::Quest => "quest item",
        }
    }
}

/// What the rules leave alone (built from the character: hotbar items, gear-set pieces, favourites)
#[derive(Debug, Clone, Default)]
pub struct Keep {
    pub hotbar: HashSet<u32>,
    pub gear_sets: HashSet<u32>,
    pub favourites: HashSet<u32>,
}

impl Keep {
    pub fn of(c: &crate::character::Character) -> Self {
        let hotbar = (0..crate::hotkey::HOTKEY_TOTAL)
            .filter_map(|i| match c.hotkeys.get_slot(i) {
                crate::hotkey::HotkeySlotContent::Item { item_id } => Some(item_id),
                _ => None,
            })
            .collect();
        let gear_sets = c.loadouts.sets.iter().flatten().flat_map(|s| s.pieces.iter().map(|p| p.item_id)).collect();
        Self { hotbar, gear_sets, favourites: c.bag.favourites.clone() }
    }
}

/// One move of a plan: the stack at `index` (the bag's for a stash, the storage's for a take), `count` of it
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub index: u16,
    pub item_id: u32,
    pub count: i16,
    pub reason: Option<Reason>,
}

/// A stash's plan: what goes, what the full storage left behind, what a rule matched but a guard kept
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub lines: Vec<Line>,
    /// Stacks a rule picked that found no room (the storage full)
    pub no_room: usize,
    /// Stacks a rule picked that stayed: (item id, why)
    pub kept: Vec<(u32, Guard)>,
    /// For each rule (REASONS' order): how many stacks it would pick, on or off
    pub would: [usize; 6],
}

impl Plan {
    pub fn items(&self) -> i64 {
        self.lines.iter().map(|l| i64::from(l.count)).sum()
    }
}

fn guard(item: &Item, prefs: &StashPrefs, keep: &Keep, facts: &Facts) -> Option<Guard> {
    let id = item.item_id;
    if item.is_equipped() {
        Some(Guard::Worn)
    } else if facts.no_storage {
        Some(Guard::Quest)
    } else if prefs.never.contains(&id) {
        Some(Guard::Never)
    } else if prefs.restock.iter().any(|(i, _)| *i == id) {
        Some(Guard::Restock)
    } else if keep.favourites.contains(&id) {
        Some(Guard::Favourite)
    } else if keep.hotbar.contains(&id) {
        Some(Guard::Hotbar)
    } else if keep.gear_sets.contains(&id) {
        Some(Guard::GearSet)
    } else {
        None
    }
}

/// The rules `item` falls under, first match first (REASONS' order, "always" before them all)
fn reasons(item: &Item, prefs: &StashPrefs, stored: &HashSet<u32>, facts: &Facts) -> Vec<Reason> {
    let mut out = Vec::new();
    if prefs.always.contains(&item.item_id) {
        out.push(Reason::Always);
    }
    if item.is_card() {
        out.push(Reason::Card);
    }
    if GEMS_AND_ORES.contains(&item.item_id) {
        out.push(Reason::Gem);
    }
    if facts.rare && !item.is_card() && item.tab() != InventoryTab::Usable && !item.is_ammunition() {
        out.push(Reason::Rare);
    }
    if stored.contains(&item.item_id) && item.tab() == InventoryTab::Etc && !item.is_ammunition() && !item.is_equipment() {
        out.push(Reason::KeptHere);
    }
    if item.is_equipment() && !item.is_ammunition() {
        out.push(Reason::SpareGear);
    }
    out
}

/// What the Stash button would put away: the bag's stacks the rules pick, none a guard keeps, as many as the
/// storage has room for (`free`: its free entries; a stackable already stored needs none)
pub fn plan(bag: &[Item], storage: &[Item], free: usize, prefs: &StashPrefs, keep: &Keep, facts: impl Fn(&Item) -> Facts) -> Plan {
    let stored: HashSet<u32> = storage.iter().filter(|i| i.count > 0).map(|i| i.item_id).collect();
    let mut out = Plan::default();
    let mut room = free;
    let mut lines: Vec<(usize, Line)> = Vec::new();
    for item in bag.iter().filter(|i| i.count > 0) {
        let f = facts(item);
        let all = reasons(item, prefs, &stored, &f);
        if all.is_empty() {
            continue;
        }
        let guarded = guard(item, prefs, keep, &f);
        if guarded.is_none() {
            for r in &all {
                if let Some(k) = REASONS.iter().position(|x| x == r) {
                    out.would[k] += 1;
                }
            }
        }
        let Some(reason) = all.into_iter().find(|r| r.on(&prefs.rules)) else {
            continue;
        };
        if let Some(g) = guarded {
            out.kept.push((item.item_id, g));
            continue;
        }
        let needs_room = !(item.item_type.is_stackable() && stored.contains(&item.item_id));
        if needs_room {
            if room == 0 {
                out.no_room += 1;
                continue;
            }
            room -= 1;
        }
        let order = REASONS.iter().position(|x| *x == reason).unwrap_or(0);
        lines.push((order, Line { index: item.index, item_id: item.item_id, count: item.count, reason: Some(reason) }));
    }
    lines.sort_by_key(|(o, l)| (*o, l.index));
    out.lines = lines.into_iter().map(|(_, l)| l).collect();
    out
}

/// The bag as a take sees it: its weight and limit (tenths), the kinds it holds and may hold
#[derive(Debug, Clone, Copy)]
pub struct Room {
    pub weight: i64,
    pub max_weight: i64,
    pub kinds: usize,
    pub max_kinds: usize,
    /// The weight percent a take stays under
    pub line_percent: i64,
}

impl Room {
    pub fn of_bag(inv: &crate::inventory::InventoryData, line_percent: i64) -> Self {
        Self {
            weight: i64::from(inv.weight),
            max_weight: i64::from(inv.max_weight),
            kinds: inv.all_items().iter().filter(|i| i.count > 0).count(),
            max_kinds: usize::from(inv.slots.max(100)),
            line_percent,
        }
    }

    /// How many of `want` (one weighs `unit`) fit under the line
    fn fits(&self, unit: i64, want: i64) -> i64 {
        if unit <= 0 || self.max_weight <= 0 {
            return want;
        }
        // strictly under the line: weight * 100 < max * line
        let limit = self.max_weight * self.line_percent - 1;
        let spare = limit - self.weight * 100;
        if spare < 0 { 0 } else { (spare / (unit * 100)).min(want) }
    }
}

/// A take's plan: the lines and how many stacks (or parts) stayed behind (the weight line or the bag's kinds)
#[derive(Debug, Clone, Default)]
pub struct TakePlan {
    pub lines: Vec<Line>,
    pub left: usize,
}

/// Take `wanted` ((storage stack, how many)) into the bag: whole stacks while they fit, a part of the one that does
/// not, nothing past the line or the bag's kinds
pub fn take(wanted: &[(&Item, i64)], bag: &[Item], mut room: Room, unit_weight: impl Fn(u32) -> u32) -> TakePlan {
    let mut out = TakePlan::default();
    let mut carried: HashSet<u32> = bag.iter().filter(|i| i.count > 0 && i.item_type.is_stackable()).map(|i| i.item_id).collect();
    for (item, want) in wanted {
        let want = (*want).min(i64::from(item.count));
        if want <= 0 {
            continue;
        }
        let new_kind = !(item.item_type.is_stackable() && carried.contains(&item.item_id));
        if new_kind && room.kinds >= room.max_kinds {
            out.left += 1;
            continue;
        }
        let unit = i64::from(unit_weight(item.item_id));
        let n = room.fits(unit, want);
        if n <= 0 {
            out.left += 1;
            continue;
        }
        if n < want {
            out.left += 1;
        }
        room.weight += unit * n;
        if new_kind {
            room.kinds += 1;
            carried.insert(item.item_id);
        }
        out.lines.push(Line { index: item.index, item_id: item.item_id, count: n as i16, reason: None });
    }
    out
}

/// Restock: for each kept line, what the storage tops the bag up with (the bag's count short of the mark)
pub fn restock(prefs: &StashPrefs, bag: &[Item], storage: &[Item], room: Room, unit_weight: impl Fn(u32) -> u32) -> TakePlan {
    let mut carried: HashMap<u32, i64> = HashMap::new();
    for i in bag.iter().filter(|i| i.count > 0 && !i.is_equipped()) {
        *carried.entry(i.item_id).or_default() += i64::from(i.count);
    }
    let wanted: Vec<(&Item, i64)> = prefs
        .restock
        .iter()
        .filter_map(|(id, keep)| {
            let short = i64::from(*keep) - carried.get(id).copied().unwrap_or(0);
            let stack = storage.iter().find(|s| s.item_id == *id && s.count > 0)?;
            (short > 0).then_some((stack, short))
        })
        .collect();
    take(&wanted, bag, room, unit_weight)
}

/// Facts from the bundled server's databases (the item db, the monsters' drops); none while they load
pub fn db_facts(item: &Item, guild: bool) -> Facts {
    let Some(db) = crate::item_db::ItemDb::get() else {
        return Facts::default();
    };
    let Some(e) = db.item(item.item_id) else {
        return Facts::default();
    };
    // qs: our server's solo_item_storage lets the Kafra storage take NoStorage items (a guild's keeps the stock rule)
    let solo = !guild && crate::server_caps::mod_on(crate::server_caps::SOLO_ITEM_STORAGE);
    let no_storage = (e.no_storage && !solo) || (guild && (e.no_storage || e.no_guild_storage));
    let rare = match e.kind.as_str() {
        // mG's beam: slotted equipment or a level 3-4 weapon
        "Weapon" | "Armor" | "ShadowGear" => e.slots > 0 || e.weapon_level >= 3,
        "Etc" => best_drop_rate(&e.aegis).is_some_and(|r| r <= RARE_DROP_RATE),
        _ => false,
    };
    Facts { no_storage, rare, weight: e.weight }
}

/// The likeliest normal drop of an item (AegisName) across the monsters the server spawns, 1/100 %
pub fn best_drop_rate(aegis: &str) -> Option<u32> {
    static BEST: std::sync::OnceLock<HashMap<String, u32>> = std::sync::OnceLock::new();
    if BEST.get().is_none() {
        let mobs = crate::journal::mobs::MobDb::get()?;
        let mut best: HashMap<String, u32> = HashMap::new();
        for m in mobs.spawnable() {
            for (item, rate) in &m.drops {
                let b = best.entry(item.clone()).or_default();
                *b = (*b).max(*rate);
            }
        }
        let _ = BEST.set(best);
    }
    BEST.get()?.get(aegis).copied()
}

/// The weight of one (tenths), from the item db (0 while it loads or for an unknown item)
pub fn unit_weight(item_id: u32) -> u32 {
    crate::item_db::ItemDb::get().and_then(|d| d.item(item_id)).map_or(0, |e| e.weight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    fn item(index: u16, item_id: u32, item_type: ItemType, count: i16) -> Item {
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
            location: if matches!(item_type, ItemType::Weapon | ItemType::Armor) { 2 } else { 0 },
            wear_state: 0,
            name: format!("item {item_id}"),
            resource_name: None,
        }
    }

    /// A bag: Red Potions (hotbar), a Poring Card, Elunium, Blue Gemstones, Jellopies (also stored), a Knife (worn),
    /// a slotted Sword (rare), a Guard (spare), Arrows, a quest item, an Apple
    fn bag() -> Vec<Item> {
        let mut knife = item(5, 1201, ItemType::Weapon, 1);
        knife.wear_state = 2;
        vec![
            item(2, 501, ItemType::Healing, 30),
            item(3, 4001, ItemType::Card, 2),
            item(4, 985, ItemType::Etc, 3),
            knife,
            item(6, 717, ItemType::Etc, 12),
            item(7, 909, ItemType::Etc, 40),
            item(8, 1102, ItemType::Weapon, 1),
            item(9, 2101, ItemType::Armor, 1),
            item(10, 1750, ItemType::Ammo, 500),
            item(11, 7041, ItemType::Etc, 1),
            item(12, 512, ItemType::Healing, 5),
        ]
    }

    fn facts(i: &Item) -> Facts {
        Facts { no_storage: i.item_id == 7041, rare: i.item_id == 1102, weight: 10 }
    }

    fn keep() -> Keep {
        Keep { hotbar: [501].into_iter().collect(), ..Default::default() }
    }

    fn ids(lines: &[Line]) -> Vec<u32> {
        lines.iter().map(|l| l.item_id).collect()
    }

    #[test]
    fn the_default_rules_stash_cards_gems_rare_and_what_is_stored_and_nothing_guarded() {
        let storage = vec![item(0, 909, ItemType::Etc, 100), item(1, 7041, ItemType::Etc, 1)];
        let p = plan(&bag(), &storage, 50, &StashPrefs::default(), &keep(), facts);
        // cards, gems, rare, kept here; the Guard (spare gear) waits for its rule
        assert_eq!(ids(&p.lines), vec![4001, 985, 717, 1102, 909]);
        assert_eq!(p.items(), 2 + 3 + 12 + 1 + 40);
        assert_eq!(p.lines[3].reason, Some(Reason::Rare));
        assert_eq!(p.lines[4].reason, Some(Reason::KeptHere));
        // never: the worn Knife, the hotbar's potions, the arrows, the Apple, the quest item (stored or not)
        for id in [1201, 501, 1750, 512, 7041, 2101] {
            assert!(!ids(&p.lines).contains(&id), "{id}");
        }
        // the spare-gear rule would take the Sword and the Guard (not the worn Knife)
        assert_eq!(p.would[4], 2);
    }

    #[test]
    fn spare_gear_on_takes_unworn_equipment_but_not_set_pieces_or_favourites() {
        let mut prefs = StashPrefs::default();
        prefs.rules.spare_gear = true;
        let mut k = keep();
        k.gear_sets.insert(2101);
        let p = plan(&bag(), &[], 50, &prefs, &k, facts);
        assert!(ids(&p.lines).contains(&1102));
        assert!(!ids(&p.lines).contains(&2101));
        assert!(!ids(&p.lines).contains(&1201));
        assert!(p.kept.contains(&(2101, Guard::GearSet)));
        assert!(p.kept.contains(&(1201, Guard::Worn)));
        let mut k = keep();
        k.favourites.insert(4001);
        let p = plan(&bag(), &[], 50, &prefs, &k, facts);
        assert!(!ids(&p.lines).contains(&4001));
        assert!(p.kept.contains(&(4001, Guard::Favourite)));
    }

    #[test]
    fn marks_always_never_and_restock() {
        let mut prefs = StashPrefs::default();
        prefs.set_mark(512, Mark::Always);
        prefs.set_mark(4001, Mark::Never);
        prefs.set_mark(985, Mark::Restock(3));
        let p = plan(&bag(), &[], 50, &prefs, &keep(), facts);
        let apple = p.lines.iter().find(|l| l.item_id == 512).unwrap();
        assert_eq!(apple.reason, Some(Reason::Always));
        assert!(!ids(&p.lines).contains(&4001));
        assert!(!ids(&p.lines).contains(&985));
        // always never beats the hotbar
        prefs.set_mark(501, Mark::Always);
        assert!(!ids(&plan(&bag(), &[], 50, &prefs, &keep(), facts).lines).contains(&501));
        // the rule off: the marked Apple stays
        prefs.rules.always = false;
        assert!(!ids(&plan(&bag(), &[], 50, &prefs, &keep(), facts).lines).contains(&512));
    }

    #[test]
    fn the_mark_cycles_and_restock_only_for_what_the_bag_uses_up() {
        let mut prefs = StashPrefs::default();
        assert_eq!(prefs.cycle(501, true, 30), Mark::Always);
        assert_eq!(prefs.cycle(501, true, 30), Mark::Never);
        assert_eq!(prefs.cycle(501, true, 30), Mark::Restock(30));
        assert_eq!(prefs.restock, vec![(501, 30)]);
        assert_eq!(prefs.cycle(501, true, 30), Mark::Rules);
        assert!(prefs.always.is_empty() && prefs.never.is_empty() && prefs.restock.is_empty());
        prefs.cycle(909, false, 4);
        prefs.cycle(909, false, 4);
        assert_eq!(prefs.cycle(909, false, 4), Mark::Rules);
        prefs.cycle(1750, true, 0);
        prefs.cycle(1750, true, 0);
        assert_eq!(prefs.cycle(1750, true, 0), Mark::Restock(10));
    }

    #[test]
    fn a_full_storage_takes_only_what_stacks_onto_its_own() {
        let storage = vec![item(0, 909, ItemType::Etc, 100), item(1, 717, ItemType::Etc, 5)];
        let p = plan(&bag(), &storage, 1, &StashPrefs::default(), &keep(), facts);
        // one free entry: the card; the gems and Jellopies stack onto what is stored; Elunium and the Sword wait
        assert_eq!(ids(&p.lines), vec![4001, 717, 909]);
        assert_eq!(p.no_room, 2);
    }

    #[test]
    fn prefs_read_old_and_partial_json() {
        let p: StashPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(p, StashPrefs::default());
        let p: StashPrefs = serde_json::from_str(r#"{"rules":{"cards":false},"never":[4001],"restock":[[501,30]],"later":1}"#).unwrap();
        assert!(!p.rules.cards && p.rules.gems && !p.rules.spare_gear);
        assert_eq!(p.mark(4001), Mark::Never);
        assert_eq!(p.mark(501), Mark::Restock(30));
    }

    fn room(weight: i64) -> Room {
        Room { weight, max_weight: 10_000, kinds: 3, max_kinds: 5, line_percent: 90 }
    }

    #[test]
    fn a_take_stops_under_the_ninety_percent_line_and_at_the_bags_kinds() {
        let storage = [item(0, 909, ItemType::Etc, 100), item(1, 985, ItemType::Etc, 10), item(2, 4001, ItemType::Card, 1), item(3, 1102, ItemType::Weapon, 1)];
        let wanted: Vec<(&Item, i64)> = storage.iter().map(|i| (i, i64::from(i.count))).collect();
        let bag = [item(5, 909, ItemType::Etc, 1)];
        // 8,500 of 10,000 carried; Jellopies weigh 10: up to 8,999 → 49 of them
        let t = take(&wanted, &bag, room(8_500), |id| if id == 909 { 10 } else { 0 });
        assert_eq!(t.lines[0].count, 49);
        // the bag has 3 of 5 kinds: Elunium and the card fit, the Sword does not
        assert_eq!(ids(&t.lines), vec![909, 985, 4001]);
        assert_eq!(t.left, 2);
        // already at the line: nothing that weighs
        let t = take(&wanted[..1], &bag, room(9_000), |_| 10);
        assert!(t.lines.is_empty());
    }

    #[test]
    fn restock_tops_up_to_the_mark() {
        let mut prefs = StashPrefs::default();
        prefs.set_mark(501, Mark::Restock(30));
        prefs.set_mark(1750, Mark::Restock(500));
        prefs.set_mark(512, Mark::Restock(5));
        let storage = [item(0, 501, ItemType::Healing, 100), item(1, 1750, ItemType::Ammo, 200)];
        let bag = [item(2, 501, ItemType::Healing, 12), item(3, 512, ItemType::Healing, 9)];
        let t = restock(&prefs, &bag, &storage, Room { weight: 0, max_weight: 100_000, kinds: 2, max_kinds: 100, line_percent: 50 }, |_| 1);
        assert_eq!(t.lines.iter().map(|l| (l.item_id, l.count)).collect::<Vec<_>>(), vec![(501, 18), (1750, 200)]);
    }

    #[test]
    fn the_trade_flags_are_read() {
        let text = "Body:\n  - Id: 7041\n    AegisName: Q\n    Name: Q\n    Type: Etc\n    Trade:\n      NoDrop: true\n      NoStorage: true\n  - Id: 909\n    Name: Jellopy\n    Type: Etc\n    Trade:\n      NoGuildStorage: true\n";
        let db = crate::item_db::ItemDb::from_text(text, "");
        assert!(db.item(7041).unwrap().no_storage);
        assert!(!db.item(909).unwrap().no_storage);
        assert!(db.item(909).unwrap().no_guild_storage);
    }
}
