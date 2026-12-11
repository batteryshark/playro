//! rf (d57m): the enchant window (rAthena's `item_enchant(<id>)`: ZC_UI_OPEN_V3 type 10 with the client's lua index),
//! as Torus the Enchant Researcher (rgsr_in, OS weapons) and the Spring Regulator / Snow Flower enchant items open
//! it. What an enchant table takes and gives comes from the bundled server db, as the server reads it:
//! `item_enchant.yml` (re/, then import/ over it). kRO's own copy (`enchantlist.lub`) is not needed. The rules mirror
//! rAthena's `clif_parse_enchantwindow_general / _perfect / _upgrade / _reset` (clif.cpp): the server answers nothing
//! at all to a request it refuses, so the window offers only what it takes.
//!
//! - Random enchant: the first empty slot in `Order` (never a card slot), its price and materials; one of the slot's
//!   enchants for the item's grade (each with its weight).
//! - Perfect enchant: a chosen enchant for that slot, its own price and materials.
//! - Upgrade: an enchanted slot's enchant to the next one, its price and materials.
//! - Reset: every enchant off (the slots past the card slots), at the table's chance.
//!
//! The server sends no item update after any of them (ZC_RESPONSE_ENCHANT says the enchant it put in): the client
//! changes the bag item itself ([`apply`]).

use crate::item::Item;
use crate::laphine::{key_value, lines, num};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// rAthena's MAX_SLOTS
pub const MAX_SLOTS: usize = 4;
/// A chance of 100000 always works
pub const SURE: u32 = 100_000;

/// A price and materials ((AegisName, amount))
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cost {
    pub zeny: u32,
    pub materials: Vec<(String, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Perfect {
    pub item: String,
    pub cost: Cost,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnchantUpgrade {
    pub from: String,
    pub to: String,
    pub cost: Cost,
}

/// One slot of a table
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnchantSlot {
    pub slot: u8,
    /// The random enchant's
    pub cost: Cost,
    pub chance: u32,
    /// Added to `chance` (rAthena adds every grade's, whatever the item's)
    pub grade_bonus: Vec<(u8, u32)>,
    /// By enchant grade: (AegisName, weight)
    pub enchants: Vec<(u8, Vec<(String, u32)>)>,
    pub perfect: Vec<Perfect>,
    pub upgrades: Vec<EnchantUpgrade>,
}

impl EnchantSlot {
    /// The random enchant's chance, out of [`SURE`]
    pub fn total_chance(&self) -> u32 {
        self.chance + self.grade_bonus.iter().map(|(_, c)| c).sum::<u32>()
    }

    /// The enchants the random enchant draws from for an item of `grade`
    pub fn enchants_for(&self, grade: u8) -> Option<&[(String, u32)]> {
        self.enchants.iter().find(|(g, _)| *g == grade).map(|(_, v)| v.as_slice())
    }

    pub fn upgrade_of(&self, enchant: &str) -> Option<&EnchantUpgrade> {
        self.upgrades.iter().find(|u| u.from.eq_ignore_ascii_case(enchant))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reset {
    pub chance: u32,
    pub cost: Cost,
}

/// An `item_enchant.yml` entry (its `Id` is the client's lua index the server opens the window with)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnchantTable {
    pub id: u64,
    pub targets: Vec<String>,
    pub min_refine: u8,
    pub min_grade: u8,
    pub allow_options: bool,
    pub reset: Option<Reset>,
    pub order: Vec<u8>,
    pub slots: Vec<EnchantSlot>,
}

impl EnchantTable {
    pub fn slot(&self, slot: u8) -> Option<&EnchantSlot> {
        self.slots.iter().find(|s| s.slot == slot)
    }
}

/// The section of an entry a line is in
#[derive(Clone, Copy, PartialEq, Eq)]
enum In {
    None,
    Targets,
    Reset,
    ResetMaterials,
    Order,
    Slots,
    SlotMaterials,
    Bonus,
    Enchants,
    Perfect,
    PerfectMaterials,
    Upgrades,
    UpgradeMaterials,
}

/// `item_enchant.yml`'s entries
pub fn parse_enchant(text: &str) -> Vec<EnchantTable> {
    let mut out: Vec<EnchantTable> = Vec::new();
    let mut at = In::None;
    for (ind, body) in lines(text) {
        let Some((k, v)) = key_value(body) else { continue };
        if ind == 2 && body.starts_with("- Id:") {
            let id: u64 = num(v);
            match out.iter().position(|t| t.id == id) {
                Some(p) => {
                    let t = out.remove(p);
                    out.push(t);
                }
                None => out.push(EnchantTable { id, allow_options: true, ..Default::default() }),
            }
            at = In::None;
            continue;
        }
        let Some(t) = out.last_mut() else { continue };
        let material = |cost: &mut Cost, k: &str, v: &str| match k {
            "Material" => cost.materials.push((v.to_string(), 1)),
            "Amount" => {
                if let Some(m) = cost.materials.last_mut() {
                    m.1 = num(v);
                }
            }
            _ => {}
        };
        match ind {
            4 => {
                at = match k {
                    "TargetItems" => In::Targets,
                    "Reset" => {
                        t.reset.get_or_insert_with(Reset::default);
                        In::Reset
                    }
                    "Order" => {
                        // an import's Order replaces the table's
                        t.order.clear();
                        In::Order
                    }
                    "Slots" => In::Slots,
                    _ => In::None,
                };
                match k {
                    "MinimumRefine" => t.min_refine = num(v),
                    "MinimumEnchantgrade" => t.min_grade = num(v),
                    "AllowRandomOptions" => t.allow_options = v != "false",
                    _ => {}
                }
            }
            6 => match at {
                In::Targets => {
                    t.targets.retain(|x| !x.eq_ignore_ascii_case(k));
                    if v != "false" {
                        t.targets.push(k.to_string());
                    }
                }
                In::Reset | In::ResetMaterials => {
                    let r = t.reset.get_or_insert_with(Reset::default);
                    at = In::Reset;
                    match k {
                        "Chance" => r.chance = num(v),
                        "Price" => r.cost.zeny = num(v),
                        "Materials" => at = In::ResetMaterials,
                        _ => {}
                    }
                }
                In::Order if k == "Slot" => t.order.push(num(v)),
                In::Order => {}
                _ if k == "Slot" => {
                    let slot: u8 = num(v);
                    match t.slots.iter().position(|s| s.slot == slot) {
                        Some(p) => {
                            let s = t.slots.remove(p);
                            t.slots.push(s);
                        }
                        None => t.slots.push(EnchantSlot { slot, chance: SURE, ..Default::default() }),
                    }
                    at = In::Slots;
                }
                _ => {}
            },
            8 => match at {
                In::ResetMaterials => {
                    if let Some(r) = t.reset.as_mut() {
                        material(&mut r.cost, k, v);
                    }
                }
                _ => {
                    let Some(s) = t.slots.last_mut() else { continue };
                    at = match k {
                        "Materials" => In::SlotMaterials,
                        "EnchantgradeBonus" => In::Bonus,
                        "Enchants" => In::Enchants,
                        "PerfectEnchants" => In::Perfect,
                        "Upgrades" => In::Upgrades,
                        _ => In::Slots,
                    };
                    match k {
                        "Price" => s.cost.zeny = num(v),
                        "Chance" => s.chance = num(v),
                        _ => {}
                    }
                }
            },
            10 if at == In::ResetMaterials => {
                if let Some(r) = t.reset.as_mut() {
                    material(&mut r.cost, k, v);
                }
            }
            10 | 12 | 14 | 16 => {
                let Some(s) = t.slots.last_mut() else { continue };
                match (at, ind, k) {
                    (In::SlotMaterials, 10 | 12, _) => material(&mut s.cost, k, v),
                    (In::Bonus, 10, "Enchantgrade") => s.grade_bonus.push((num(v), 0)),
                    (In::Bonus, 12, "Chance") => {
                        if let Some(b) = s.grade_bonus.last_mut() {
                            b.1 = num(v);
                        }
                    }
                    (In::Enchants, 10, "Enchantgrade") => s.enchants.push((num(v), Vec::new())),
                    (In::Enchants, 14, "Item") => {
                        if let Some((_, items)) = s.enchants.last_mut() {
                            items.push((v.to_string(), 0));
                        }
                    }
                    (In::Enchants, 16, "Chance") => {
                        if let Some(i) = s.enchants.last_mut().and_then(|(_, items)| items.last_mut()) {
                            i.1 = num(v);
                        }
                    }
                    (In::Perfect | In::PerfectMaterials, 10, "Item") => {
                        s.perfect.push(Perfect { item: v.to_string(), cost: Cost::default() });
                        at = In::Perfect;
                    }
                    (In::Perfect | In::PerfectMaterials, 12, _) => match k {
                        "Price" => {
                            if let Some(p) = s.perfect.last_mut() {
                                p.cost.zeny = num(v);
                            }
                        }
                        "Materials" => at = In::PerfectMaterials,
                        _ => {}
                    },
                    (In::PerfectMaterials, 14 | 16, _) => {
                        if let Some(p) = s.perfect.last_mut() {
                            material(&mut p.cost, k, v);
                        }
                    }
                    (In::Upgrades | In::UpgradeMaterials, 10, "Enchant") => {
                        s.upgrades.push(EnchantUpgrade { from: v.to_string(), ..Default::default() });
                        at = In::Upgrades;
                    }
                    (In::Upgrades | In::UpgradeMaterials, 12, _) => match k {
                        "Upgrade" => {
                            if let Some(u) = s.upgrades.last_mut() {
                                u.to = v.to_string();
                            }
                        }
                        "Price" => {
                            if let Some(u) = s.upgrades.last_mut() {
                                u.cost.zeny = num(v);
                            }
                        }
                        "Materials" => at = In::UpgradeMaterials,
                        _ => {}
                    },
                    (In::UpgradeMaterials, 14 | 16, _) => {
                        if let Some(u) = s.upgrades.last_mut() {
                            material(&mut u.cost, k, v);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// The tables, read once
#[derive(Default)]
pub struct EnchantDb {
    tables: HashMap<u64, EnchantTable>,
}

static DB: OnceLock<EnchantDb> = OnceLock::new();

impl EnchantDb {
    /// The tables from the server's `db` folder (`re/`, then `import/` over it); empty without one
    pub fn get() -> &'static EnchantDb {
        DB.get_or_init(|| crate::item_db::db_dir().map(|d| Self::load(&d)).unwrap_or_default())
    }

    pub fn load(dir: &Path) -> EnchantDb {
        let text: String = ["re", "import"]
            .iter()
            .filter_map(|sub| std::fs::read_to_string(dir.join(sub).join("item_enchant.yml")).ok())
            .collect::<Vec<_>>()
            .join("\n");
        Self::from_text(&text)
    }

    pub fn from_text(text: &str) -> EnchantDb {
        EnchantDb { tables: parse_enchant(text).into_iter().map(|t| (t.id, t)).collect() }
    }

    pub fn table(&self, id: u64) -> Option<&EnchantTable> {
        self.tables.get(&id)
    }
}

// ---- the rules, against a bag item ----

/// Why an item can't be enchanted at all (rAthena's `clif_parse_enchant_basecheck`, in its order; the target id
/// checked by the caller)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    Equipped,
    Damaged,
    RefineLow(u8),
    GradeLow(u8),
    Options,
}

impl Blocked {
    pub fn words(self) -> String {
        match self {
            Blocked::Equipped => "Equipped".into(),
            Blocked::Damaged => "Damaged".into(),
            Blocked::RefineLow(n) => format!("Needs +{n} or more"),
            Blocked::GradeLow(_) => "Grade too low".into(),
            Blocked::Options => "Has random options".into(),
        }
    }
}

pub fn base_block(t: &EnchantTable, item: &Item) -> Option<Blocked> {
    if item.wear_state != 0 {
        return Some(Blocked::Equipped);
    }
    if item.is_damaged {
        return Some(Blocked::Damaged);
    }
    if item.refining_level < t.min_refine {
        return Some(Blocked::RefineLow(t.min_refine));
    }
    if item.grade < t.min_grade {
        return Some(Blocked::GradeLow(t.min_grade));
    }
    if !t.allow_options && item.options.iter().any(|o| o.id != 0) {
        return Some(Blocked::Options);
    }
    None
}

/// The slot the next enchant goes in: the first empty one in `Order`, if it is past the item's `card_slots` and
/// the table has it (else the item is full: no random or perfect enchant)
pub fn next_slot(t: &EnchantTable, item: &Item, card_slots: u8) -> Option<u8> {
    let slot = *t.order.iter().find(|&&s| usize::from(s) < MAX_SLOTS && item.slot[usize::from(s)] == 0)?;
    (slot >= card_slots && t.slot(slot).is_some()).then_some(slot)
}

/// The item's enchanted slots (past its card slots), in the table's order then the rest
pub fn enchanted_slots(t: &EnchantTable, item: &Item, card_slots: u8) -> Vec<u8> {
    let mut slots: Vec<u8> = t.order.clone();
    slots.extend((0..MAX_SLOTS as u8).filter(|s| !t.order.contains(s)));
    slots.into_iter().filter(|&s| s >= card_slots && usize::from(s) < MAX_SLOTS && item.slot[usize::from(s)] != 0).collect()
}

/// A cost against the bag and the purse: (what is short, a line each) — empty when it can be paid
pub fn cost_short(zeny: u32, materials: &[(u32, u16)], purse: i64, bag: &[Item]) -> Vec<Short> {
    let mut out = Vec::new();
    if purse < i64::from(zeny) {
        out.push(Short::Zeny(zeny));
    }
    for &(id, amount) in materials {
        let have = crate::reform::first_stack(bag, id);
        if have < i32::from(amount) {
            out.push(Short::Item(id, i32::from(amount) - have));
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Short {
    Zeny(u32),
    /// The item and how many more
    Item(u32, i32),
}

/// One of the window's requests
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// CZ_REQUEST_RANDOM_ENCHANT: the next slot, an enchant drawn
    Random,
    /// CZ_REQUEST_PERFECT_ENCHANT: the next slot, this enchant
    Perfect(u32),
    /// CZ_REQUEST_UPGRADE_ENCHANT: this slot's enchant to the next
    Upgrade(u8),
    /// CZ_REQUEST_RESET_ENCHANT
    Reset,
}

/// What one of the window's actions did to the item, as the server does it (no update comes): `enchant` is
/// ZC_RESPONSE_ENCHANT's item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    /// Random or perfect: into `slot`
    Enchant { slot: u8 },
    Upgrade { slot: u8 },
    Reset,
}

/// The bag item after a successful `done`
pub fn apply(item: &mut Item, done: Done, enchant: u32, card_slots: u8) {
    match done {
        Done::Enchant { slot } | Done::Upgrade { slot } => {
            if let Some(s) = item.slot.get_mut(usize::from(slot)) {
                *s = enchant;
            }
        }
        Done::Reset => {
            for s in item.slot.iter_mut().skip(usize::from(card_slots)) {
                *s = 0;
            }
        }
    }
}

/// The share of each enchant a random enchant may give (its weight over the slot's), in percent
pub fn shares(enchants: &[(String, u32)]) -> Vec<f64> {
    let total: u64 = enchants.iter().map(|(_, w)| u64::from(*w)).sum();
    enchants.iter().map(|(_, w)| if total == 0 { 0.0 } else { 100.0 * *w as f64 / total as f64 }).collect()
}

// ---- grade enchant (ZC_UI_OPEN type 8, `enchantgradeui`): the server sends what an item takes ----

/// rAthena's MAX_ENCHANTGRADE (A)
pub const MAX_GRADE: u8 = 4;

/// A grade's letter: 0 none, 1 D .. 4 A
pub fn grade_letter(grade: u8) -> &'static str {
    match grade {
        1 => "D",
        2 => "C",
        3 => "B",
        4 => "A",
        _ => "none",
    }
}

/// One way to enhance the grade (GRADE_ENCHANT_MATERIAL): the material, how many, the zeny; on a failure the refine
/// may drop or the item may break
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GradeOption {
    pub item_id: u32,
    pub amount: u32,
    pub zeny: u32,
    pub downgrade: bool,
    pub breakable: bool,
}

/// ZC_GRADE_ENCHANT_MATERIAL_LIST: what the bag item `index` takes (`index` None when it can't be graded)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GradeMaterials {
    pub index: Option<u16>,
    /// The success chance in percent
    pub chance: u32,
    /// The blessing (catalyst): its item, how many a step, the most steps, percent a step
    pub blessing_item: u32,
    pub blessing_amount: u32,
    pub blessing_max: u32,
    pub blessing_bonus: u32,
    pub options: Vec<GradeOption>,
}

impl GradeMaterials {
    /// What option `k` with `steps` blessing steps takes from the bag ((item, amount), merged when the blessing is
    /// the option's own item, as the server merges them) and its chance in percent
    pub fn needs(&self, k: usize, steps: u32) -> Option<(Vec<(u32, u32)>, u32, u32)> {
        let o = self.options.get(k)?;
        let steps = steps.min(self.blessing_max);
        let mut items = vec![(o.item_id, o.amount)];
        if steps > 0 && self.blessing_item != 0 {
            let extra = self.blessing_amount * steps;
            if self.blessing_item == o.item_id {
                items[0].1 += extra;
            } else {
                items.push((self.blessing_item, extra));
            }
        }
        // no chance at this refine: the server refuses it, blessing or not
        let chance = if self.chance == 0 { 0 } else { (self.chance + steps * self.blessing_bonus).min(100) };
        Some((items, o.zeny, chance))
    }
}

/// ZC_GRADE_ENCHANT_ACK's result
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradeResult {
    Up,
    Failed,
    RefineDown,
    Broken,
    Protected,
}

impl GradeResult {
    pub fn from_wire(v: u32) -> Self {
        match v {
            0 => GradeResult::Up,
            2 => GradeResult::RefineDown,
            3 => GradeResult::Broken,
            4 => GradeResult::Protected,
            _ => GradeResult::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "Header:\n  Type: ITEM_ENCHANT_DB\n\nBody:\n  - Id: 33\n    TargetItems:\n      Beam_Claymore_AD: true\n      Meuchler_AD: true\n    MinimumRefine: 7\n    AllowRandomOptions: false\n    Reset:\n      Chance: 100000\n      Price: 100000\n      Materials:\n        - Material: EP17_1_EVT39\n          Amount: 5\n    Order:\n      - Slot: 3\n      - Slot: 2\n    Slots:\n      - Slot: 3\n        Price: 100000\n        Materials:\n          - Material: EP17_1_EVT02\n            Amount: 10\n        Enchants:\n          - Enchantgrade: 0\n            Items:\n              - Item: Str1\n                Chance: 3000\n              - Item: Dex1\n                Chance: 1000\n        PerfectEnchants:\n          - Item: Str2\n            Price: 500000\n            Materials:\n              - Material: EP17_1_EVT39\n                Amount: 20\n        Upgrades:\n          - Enchant: Str1\n            Upgrade: Str2\n            Price: 20000\n            Materials:\n              - Material: EP17_1_EVT02\n                Amount: 3\n      - Slot: 2\n        Chance: 50000\n        EnchantgradeBonus:\n          - Enchantgrade: 1\n            Chance: 1000\n        Enchants:\n          - Enchantgrade: 0\n            Items:\n              - Item: Atk1\n                Chance: 100\n  - Id: 6\n    TargetItems:\n      LoveLove_Balloon: true\n    Order:\n      - Slot: 0\n    Slots:\n      - Slot: 0\n        Price: 10000\n";

    fn item(index: u16, item_id: u32) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Weapon,
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: 7,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: String::new(),
            resource_name: None,
        }
    }

    #[test]
    fn a_table_reads_as_the_server_reads_it() {
        let db = EnchantDb::from_text(TABLE);
        let t = db.table(33).expect("Torus' table");
        assert_eq!(t.targets, vec!["Beam_Claymore_AD", "Meuchler_AD"]);
        assert_eq!((t.min_refine, t.allow_options, t.order.clone()), (7, false, vec![3, 2]));
        let r = t.reset.as_ref().unwrap();
        assert_eq!((r.chance, r.cost.zeny, r.cost.materials.clone()), (SURE, 100_000, vec![("EP17_1_EVT39".into(), 5)]));
        let s3 = t.slot(3).unwrap();
        assert_eq!((s3.cost.zeny, s3.cost.materials.clone(), s3.chance), (100_000, vec![("EP17_1_EVT02".into(), 10)], SURE));
        assert_eq!(s3.enchants_for(0).unwrap(), &[("Str1".to_string(), 3000), ("Dex1".to_string(), 1000)]);
        assert_eq!(s3.perfect[0].item, "Str2");
        assert_eq!((s3.perfect[0].cost.zeny, s3.perfect[0].cost.materials.clone()), (500_000, vec![("EP17_1_EVT39".into(), 20)]));
        let u = s3.upgrade_of("str1").unwrap();
        assert_eq!((u.to.as_str(), u.cost.zeny, u.cost.materials.clone()), ("Str2", 20_000, vec![("EP17_1_EVT02".into(), 3)]));
        let s2 = t.slot(2).unwrap();
        assert_eq!((s2.chance, s2.total_chance(), s2.cost.zeny), (50_000, 51_000, 0));
        let t6 = db.table(6).unwrap();
        assert!(t6.allow_options && t6.reset.is_none() && t6.slot(0).unwrap().enchants.is_empty());
    }

    #[test]
    fn the_next_slot_and_the_checks_follow_the_server() {
        let db = EnchantDb::from_text(TABLE);
        let t = db.table(33).unwrap();
        let mut sword = item(4, 500000);
        assert_eq!(base_block(t, &sword), None);
        assert_eq!(next_slot(t, &sword, 0), Some(3));
        sword.slot[3] = 1111;
        assert_eq!(next_slot(t, &sword, 0), Some(2));
        assert_eq!(enchanted_slots(t, &sword, 0), vec![3]);
        sword.slot[2] = 2222;
        assert_eq!(next_slot(t, &sword, 0), None);
        // a card slot is never an enchant slot
        let mut carded = item(5, 500000);
        carded.slot[3] = 0;
        assert_eq!(next_slot(t, &carded, 4), None);
        carded.refining_level = 6;
        assert_eq!(base_block(t, &carded), Some(Blocked::RefineLow(7)));
        carded.refining_level = 9;
        carded.options[0].id = 3;
        assert_eq!(base_block(t, &carded), Some(Blocked::Options));
        carded.wear_state = 2;
        assert_eq!(base_block(t, &carded), Some(Blocked::Equipped));
    }

    #[test]
    fn costs_and_what_the_client_changes() {
        let bag = vec![item(9, 6000)];
        assert!(cost_short(100, &[(6000, 1)], 100, &bag).is_empty());
        assert_eq!(cost_short(101, &[(6000, 2), (7000, 1)], 100, &bag), vec![Short::Zeny(101), Short::Item(6000, 1), Short::Item(7000, 1)]);
        let mut it = item(4, 500000);
        it.slot = [4001, 0, 0, 0];
        apply(&mut it, Done::Enchant { slot: 3 }, 29000, 1);
        apply(&mut it, Done::Upgrade { slot: 3 }, 29001, 1);
        assert_eq!(it.slot, [4001, 0, 0, 29001]);
        it.slot[2] = 5;
        apply(&mut it, Done::Reset, 0, 1);
        assert_eq!(it.slot, [4001, 0, 0, 0]);
        let s = shares(&[("A".into(), 3000), ("B".into(), 1000)]);
        assert_eq!(s, vec![75.0, 25.0]);
    }

    #[test]
    fn grade_needs_merge_a_blessing_of_the_same_item() {
        let m = GradeMaterials {
            index: Some(4),
            chance: 30,
            blessing_item: 7000,
            blessing_amount: 3,
            blessing_max: 10,
            blessing_bonus: 1,
            options: vec![GradeOption { item_id: 6000, amount: 1, zeny: 175000, breakable: true, ..Default::default() }, GradeOption { item_id: 7000, amount: 5, zeny: 1, ..Default::default() }],
        };
        assert_eq!(m.needs(0, 0), Some((vec![(6000, 1)], 175000, 30)));
        assert_eq!(m.needs(0, 12), Some((vec![(6000, 1), (7000, 30)], 175000, 40)));
        assert_eq!(m.needs(1, 2), Some((vec![(7000, 11)], 1, 32)));
        assert_eq!(m.needs(2, 0), None);
        let none = GradeMaterials { chance: 0, ..m.clone() };
        assert_eq!(none.needs(0, 5).map(|n| n.2), Some(0));
        assert_eq!((grade_letter(0), grade_letter(1), grade_letter(4)), ("none", "D", "A"));
        assert_eq!(GradeResult::from_wire(3), GradeResult::Broken);
    }

    /// The bundled server db, when the checkout has it: Torus' table and the Spring Regulator's
    #[test]
    fn the_shipped_db_has_the_sims_tables() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = [here.join("../../../server/db"), here.join("../../../../../upstream/server/db")].into_iter().find(|d| d.exists());
        let Some(dir) = dir else { return };
        if !dir.join("re/item_enchant.yml").exists() {
            return;
        }
        let db = EnchantDb::load(&dir);
        let t = db.table(33).unwrap();
        assert!(t.targets.iter().any(|x| x == "Beam_Claymore_AD"));
        assert_eq!(t.order, vec![3, 2]);
        let s = t.slot(3).unwrap();
        // Torus offers perfect enchants and upgrades only (no random one)
        assert!(s.enchants_for(0).is_none() && s.perfect.len() >= 4);
        assert_eq!(s.upgrade_of("Sharp1").unwrap().to, "Sharp2");
        assert!(t.reset.as_ref().is_some_and(|r| r.chance > 0));
        let regulator = db.table(24).unwrap();
        assert!(regulator.slots.iter().any(|s| s.enchants_for(0).is_some_and(|e| !e.is_empty())));
        // every table parses into slots with costs
        assert!(db.tables.len() > 100);
    }
}
