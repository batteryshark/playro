//! rf (d57m): Item Reform, the window rAthena opens for an `item_reform()` box (a Thanos Upgrade Box, a Hero's Weapon
//! Modification Box, a refine hammer, an Amp Blueprint) and for the Regenschirm researchers (rgsr_in) and the
//! Lighthalzen reform agent's institute. What a reform takes and makes comes from the bundled server db, as the server
//! reads it: `item_reform.yml` (re/, then import/ over it). Item names are AegisNames, resolved through
//! [`crate::laphine::AegisIds`]. The rules mirror rAthena's `clif_parse_item_reform_start` (clif.cpp), so the window
//! offers only what the server takes: the server answers nothing at all to a request it refuses.
//!
//! The file is read with lx's line scan (laphine.rs), as item_db.rs reads its own.

use crate::item::Item;
use crate::laphine::{self, Blocked, MAX_REFINE, Upgrade, key_value, lines, num};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// One base item a reform takes, and what it becomes (`BaseItems` of an `item_reform.yml` entry)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReformBase {
    pub base: String,
    pub min_refine: u8,
    pub max_refine: u8,
    pub required_options: u8,
    pub cards_allowed: bool,
    /// (AegisName, amount), from the first bag stack of each
    pub materials: Vec<(String, u16)>,
    pub result: String,
    pub change_refine: i16,
    pub option_group: Option<String>,
    pub clear_slots: bool,
    pub remove_grade: bool,
}

impl ReformBase {
    fn new(base: &str) -> Self {
        Self {
            base: base.to_string(),
            min_refine: 0,
            max_refine: MAX_REFINE,
            required_options: 0,
            cards_allowed: true,
            materials: Vec::new(),
            result: String::new(),
            change_refine: 0,
            option_group: None,
            clear_slots: false,
            remove_grade: false,
        }
    }

    /// The server's checks of the item, in its order (identified, not worn, refine in range, cards, options): the
    /// same as a Laphine upgrade's
    pub fn block(&self, item: &Item) -> Option<Blocked> {
        let as_upgrade = Upgrade {
            min_refine: self.min_refine,
            max_refine: self.max_refine,
            cards_allowed: self.cards_allowed,
            required_options: self.required_options,
            ..Default::default()
        };
        laphine::upgrade_block(&as_upgrade, item)
    }

    /// The refine after the reform (rAthena caps it to 0..MAX_REFINE)
    pub fn refine_after(&self, now: u8) -> u8 {
        (i16::from(now) + self.change_refine).clamp(0, i16::from(MAX_REFINE)) as u8
    }
}

/// An `item_reform.yml` entry: the box (or the NPC's reform) and its base items
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reform {
    pub aegis: String,
    pub bases: Vec<ReformBase>,
}

impl Reform {
    /// The base entry for the item `aegis` (rAthena keys them by item: a later entry for the same item updates it)
    pub fn base(&self, aegis: &str) -> Option<&ReformBase> {
        self.bases.iter().find(|b| b.base.eq_ignore_ascii_case(aegis))
    }
}

/// `item_reform.yml`'s entries; an entry or base item given again updates the fields it names (rAthena's merge)
pub fn parse_reform(text: &str) -> Vec<Reform> {
    let mut out: Vec<Reform> = Vec::new();
    // the base being read (its place in the entry's list)
    let mut cur: Option<usize> = None;
    let mut in_materials = false;
    for (ind, body) in lines(text) {
        let Some((k, v)) = key_value(body) else { continue };
        if ind == 2 && body.starts_with("- Item:") {
            match out.iter().position(|r| r.aegis.eq_ignore_ascii_case(v)) {
                Some(at) => {
                    let r = out.remove(at);
                    out.push(r);
                }
                None => out.push(Reform { aegis: v.to_string(), bases: Vec::new() }),
            }
            cur = None;
            continue;
        }
        let Some(e) = out.last_mut() else { continue };
        if ind == 6 && body.starts_with("- BaseItem:") {
            let at = match e.bases.iter().position(|b| b.base.eq_ignore_ascii_case(v)) {
                Some(at) => at,
                None => {
                    e.bases.push(ReformBase::new(v));
                    e.bases.len() - 1
                }
            };
            cur = Some(at);
            in_materials = false;
            continue;
        }
        let Some(b) = cur.and_then(|at| e.bases.get_mut(at)) else { continue };
        match ind {
            8 => {
                in_materials = k == "Materials";
                match k {
                    "MinimumRefine" => b.min_refine = num::<u8>(v).min(MAX_REFINE),
                    "MaximumRefine" => b.max_refine = num::<u8>(v).min(MAX_REFINE),
                    "RequiredRandomOptions" => b.required_options = num::<u8>(v).min(5),
                    "CardsAllowed" => b.cards_allowed = v == "true",
                    "ResultItem" => b.result = v.to_string(),
                    "ChangeRefine" => b.change_refine = num::<i16>(v).clamp(-i16::from(MAX_REFINE), i16::from(MAX_REFINE)),
                    "RandomOptionGroup" => b.option_group = Some(v.to_string()),
                    "ClearSlots" => b.clear_slots = v == "true",
                    "RemoveEnchantgrade" => b.remove_grade = v == "true",
                    _ => {}
                }
            }
            10 if in_materials && k == "Material" => match b.materials.iter().position(|(m, _)| m.eq_ignore_ascii_case(v)) {
                // given again: its amount (when given) is updated
                Some(at) => {
                    let m = b.materials.remove(at);
                    b.materials.push(m);
                }
                None => b.materials.push((v.to_string(), 1)),
            },
            12 if in_materials && k == "Amount" => {
                if let Some(m) = b.materials.last_mut() {
                    m.1 = num(v);
                }
            }
            _ => {}
        }
    }
    out
}

/// The reforms, read once
#[derive(Default)]
pub struct ReformDb {
    reforms: HashMap<String, Reform>,
}

static DB: OnceLock<ReformDb> = OnceLock::new();

impl ReformDb {
    /// The table from the server's `db` folder (`re/`, then `import/` over it); empty without one
    pub fn get() -> &'static ReformDb {
        DB.get_or_init(|| crate::item_db::db_dir().map(|d| Self::load(&d)).unwrap_or_default())
    }

    pub fn load(dir: &Path) -> ReformDb {
        let text: String = ["re", "import"]
            .iter()
            .filter_map(|sub| std::fs::read_to_string(dir.join(sub).join("item_reform.yml")).ok())
            .collect::<Vec<_>>()
            .join("\n");
        Self::from_text(&text)
    }

    pub fn from_text(text: &str) -> ReformDb {
        ReformDb { reforms: parse_reform(text).into_iter().map(|e| (e.aegis.to_lowercase(), e)).collect() }
    }

    pub fn reform(&self, aegis: &str) -> Option<&Reform> {
        self.reforms.get(&aegis.to_lowercase())
    }
}

/// A material against the bag: what the server looks at is the first stack of the item (`pc_search_inventory`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialRow {
    pub item_id: u32,
    pub amount: u16,
    pub have: i32,
}

impl MaterialRow {
    pub fn short(&self) -> bool {
        self.have < i32::from(self.amount)
    }
}

/// The first bag stack's count of `item_id` (0 without one), as `pc_search_inventory` finds it
pub fn first_stack(bag: &[Item], item_id: u32) -> i32 {
    bag.iter().filter(|i| i.item_id == item_id && i.count > 0).min_by_key(|i| i.index).map_or(0, |i| i32::from(i.count))
}

/// The materials (ids and amounts) against the bag
pub fn material_rows(materials: &[(u32, u16)], bag: &[Item]) -> Vec<MaterialRow> {
    materials.iter().map(|&(item_id, amount)| MaterialRow { item_id, amount, have: first_stack(bag, item_id) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFORM: &str = "Header:\n  Type: ITEM_REFORM_DB\n\nBody:\n  - Item: Thanos_Upgrade_Box\n    BaseItems:\n      - BaseItem: Thanos_Sword\n        ResultItem: Thanos_Sword_AD\n      - BaseItem: Thanos_Dagger\n        ResultItem: Thanos_Dagger_AD\n  - Item: Thanos_W_Reform_1\n    BaseItems:\n      - BaseItem: Thanos_Sword\n        MinimumRefine: 9\n        CardsAllowed: false\n        RequiredRandomOptions: 1\n        Materials:\n          - Material: Gray_Shard\n            Amount: 10\n          - Material: Weapon_Stone_1\n        ResultItem: Thanos_Sword_LT\n        ChangeRefine: -5\n        RandomOptionGroup: Group_0\n        ClearSlots: true\n        RemoveEnchantgrade: true\n  - Item: Thanos_Upgrade_Box\n    BaseItems:\n      - BaseItem: Thanos_Sword\n        MaximumRefine: 12\n";

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Weapon,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: String::new(),
            resource_name: None,
        }
    }

    #[test]
    fn reforms_read_as_the_server_reads_them() {
        let db = ReformDb::from_text(REFORM);
        let box_ = db.reform("thanos_upgrade_box").expect("the box");
        assert_eq!(box_.bases.len(), 2);
        // the second Thanos_Upgrade_Box entry updates the sword's base, keeping its result
        let sword = box_.base("Thanos_Sword").unwrap();
        assert_eq!((sword.result.as_str(), sword.max_refine, sword.min_refine), ("Thanos_Sword_AD", 12, 0));
        assert!(sword.cards_allowed && sword.materials.is_empty() && !sword.clear_slots);
        let lower = db.reform("Thanos_W_Reform_1").unwrap().base("Thanos_Sword").unwrap();
        assert_eq!(lower.materials, vec![("Gray_Shard".to_string(), 10), ("Weapon_Stone_1".to_string(), 1)]);
        assert_eq!((lower.min_refine, lower.change_refine, lower.required_options), (9, -5, 1));
        assert_eq!(lower.option_group.as_deref(), Some("Group_0"));
        assert!(!lower.cards_allowed && lower.clear_slots && lower.remove_grade);
    }

    #[test]
    fn the_servers_checks_in_its_order() {
        let db = ReformDb::from_text(REFORM);
        let lower = db.reform("Thanos_W_Reform_1").unwrap().base("Thanos_Sword").unwrap();
        let mut sword = item(5, 13441, 1);
        assert_eq!(lower.block(&sword), Some(Blocked::RefineLow(9)));
        sword.refining_level = 9;
        sword.slot[0] = 4001;
        assert_eq!(lower.block(&sword), Some(Blocked::Cards));
        sword.slot[0] = 0;
        assert_eq!(lower.block(&sword), Some(Blocked::Options(1)));
        sword.options[0].id = 1;
        assert_eq!(lower.block(&sword), None);
        sword.wear_state = 2;
        assert_eq!(lower.block(&sword), Some(Blocked::Equipped));
        sword.wear_state = 0;
        sword.is_identified = false;
        assert_eq!(lower.block(&sword), Some(Blocked::Unidentified));
        let up = db.reform("Thanos_Upgrade_Box").unwrap().base("Thanos_Sword").unwrap();
        let mut plain = item(6, 13441, 1);
        plain.refining_level = 13;
        assert_eq!(up.block(&plain), Some(Blocked::RefineHigh(12)));
    }

    #[test]
    fn refine_change_is_capped_and_materials_are_the_first_stack() {
        let mut b = ReformBase::new("X");
        b.change_refine = -5;
        assert_eq!(b.refine_after(9), 4);
        assert_eq!(b.refine_after(3), 0);
        b.change_refine = 5;
        assert_eq!(b.refine_after(18), MAX_REFINE);
        let bag = vec![item(9, 6000, 3), item(4, 6000, 12), item(7, 7000, 1)];
        let rows = material_rows(&[(6000, 10), (7000, 2), (8000, 1)], &bag);
        assert_eq!(rows.iter().map(|r| (r.have, r.short())).collect::<Vec<_>>(), vec![(12, false), (1, true), (0, true)]);
    }

    /// The bundled server db, when the checkout has it: the boxes the sims use
    #[test]
    fn the_shipped_db_has_the_sims_reforms() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = [here.join("../../../server/db"), here.join("../../../../../upstream/server/db")].into_iter().find(|d| d.exists());
        let Some(dir) = dir else { return };
        if !dir.join("re/item_reform.yml").exists() {
            return;
        }
        let db = ReformDb::load(&dir);
        assert_eq!(db.reform("Thanos_Upgrade_Box").unwrap().base("Thanos_Sword").unwrap().result, "Thanos_Sword_AD");
        let lower = db.reform("Thanos_W_Reform_1").unwrap().base("Thanos_Sword").unwrap();
        assert!(lower.min_refine == 9 && !lower.materials.is_empty());
        assert!(db.reform("OS_Weapon_Reform").is_some());
    }
}
