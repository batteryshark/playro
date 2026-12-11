//! d26 (TODO 14, gear comparison): rAthena's item database as the bundled server has it, read by the client for
//! the comparison cards: `db/re/item_db_equip.yml` (equipment), `item_db_usable.yml` and `item_db_etc.yml` (pB2: every
//! item, for the generated descriptions; d26 kept only the cards), then
//! `db/import/item_db.yml` (overrides), and `db/re/refine.yml` (what each refine adds). On iOS the working
//! directory's `db` is the bundle's `server/db`; elsewhere it is usually missing and the cards fall back to the
//! client's own tables. `NOSTALRE_ITEM_DB_DIR` names another `db` folder.
//!
//! The files are read on a thread of their own the first time `ItemDb::get` is asked (about 8 MB of YAML, a
//! line scan, not a YAML parser: rAthena writes these files in one fixed layout).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// rAthena's equip positions (`EQP_*`, pc.hpp), the item database's `Locations`
pub mod eqp {
    pub const HEAD_LOW: u32 = 0x0001;
    pub const HAND_R: u32 = 0x0002;
    pub const GARMENT: u32 = 0x0004;
    pub const ACC_L: u32 = 0x0008;
    pub const ARMOR: u32 = 0x0010;
    pub const HAND_L: u32 = 0x0020;
    pub const SHOES: u32 = 0x0040;
    pub const ACC_R: u32 = 0x0080;
    pub const HEAD_TOP: u32 = 0x0100;
    pub const HEAD_MID: u32 = 0x0200;
    pub const COSTUME_HEAD_TOP: u32 = 0x0400;
    pub const COSTUME_HEAD_MID: u32 = 0x0800;
    pub const COSTUME_HEAD_LOW: u32 = 0x1000;
    pub const COSTUME_GARMENT: u32 = 0x2000;
    pub const AMMO: u32 = 0x8000;
    pub const SHADOW_ARMOR: u32 = 0x10000;
    pub const SHADOW_WEAPON: u32 = 0x20000;
    pub const SHADOW_SHIELD: u32 = 0x40000;
    pub const SHADOW_SHOES: u32 = 0x80000;
    pub const SHADOW_ACC_R: u32 = 0x100000;
    pub const SHADOW_ACC_L: u32 = 0x200000;
    pub const ACC: u32 = ACC_L | ACC_R;
    pub const ARMS: u32 = HAND_R | HAND_L;

    pub fn from_name(name: &str) -> u32 {
        match name {
            "Head_Low" => HEAD_LOW,
            "Right_Hand" => HAND_R,
            "Garment" => GARMENT,
            "Left_Accessory" => ACC_L,
            "Armor" => ARMOR,
            "Left_Hand" => HAND_L,
            "Shoes" => SHOES,
            "Right_Accessory" => ACC_R,
            "Head_Top" => HEAD_TOP,
            "Head_Mid" => HEAD_MID,
            "Costume_Head_Top" => COSTUME_HEAD_TOP,
            "Costume_Head_Mid" => COSTUME_HEAD_MID,
            "Costume_Head_Low" => COSTUME_HEAD_LOW,
            "Costume_Garment" => COSTUME_GARMENT,
            "Ammo" => AMMO,
            "Shadow_Armor" => SHADOW_ARMOR,
            "Shadow_Weapon" => SHADOW_WEAPON,
            "Shadow_Shield" => SHADOW_SHIELD,
            "Shadow_Shoes" => SHADOW_SHOES,
            "Shadow_Right_Accessory" => SHADOW_ACC_R,
            "Shadow_Left_Accessory" => SHADOW_ACC_L,
            "Both_Hand" => ARMS,
            "Both_Accessory" => ACC,
            _ => 0,
        }
    }

    /// The slot's name as the cards say it
    pub fn label(pos: u32) -> &'static str {
        match pos {
            HEAD_TOP => "Upper head",
            HEAD_MID => "Mid head",
            HEAD_LOW => "Lower head",
            p if p == HEAD_TOP | HEAD_MID => "Upper and mid head",
            p if p == HEAD_TOP | HEAD_LOW => "Upper and lower head",
            p if p == HEAD_MID | HEAD_LOW => "Mid and lower head",
            p if p == HEAD_TOP | HEAD_MID | HEAD_LOW => "Whole head",
            ARMOR => "Armour",
            HAND_R => "Weapon",
            HAND_L => "Shield",
            ARMS => "Two-handed",
            GARMENT => "Garment",
            SHOES => "Shoes",
            ACC_L => "Left accessory",
            ACC_R => "Right accessory",
            ACC => "Accessory",
            AMMO => "Ammunition",
            p if p & (COSTUME_HEAD_TOP | COSTUME_HEAD_MID | COSTUME_HEAD_LOW | COSTUME_GARMENT) != 0 => "Costume",
            p if p >= SHADOW_ARMOR => "Shadow gear",
            _ => "Equipment",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gender {
    Female,
    Male,
}

/// One item as the server's database has it (only what the cards use)
#[derive(Debug, Clone, Default)]
pub struct ItemDbEntry {
    pub id: u32,
    pub aegis: String,
    pub name: String,
    /// `Type`: Weapon, Armor, Card, ShadowGear, Ammo...
    pub kind: String,
    pub sub_type: String,
    pub weight: u32,
    /// d28b: rAthena's Buy and Sell (Sell 0: half of Buy, as rAthena prices it)
    pub buy: u32,
    pub sell: u32,
    pub attack: u32,
    pub magic_attack: u32,
    pub defense: u32,
    pub range: u32,
    pub slots: u8,
    pub weapon_level: u8,
    pub armor_level: u8,
    pub equip_level_min: u16,
    pub equip_level_max: u16,
    pub refineable: bool,
    /// rf: `Gradable: true` (grade enchant)
    pub gradable: bool,
    pub gender: Option<Gender>,
    /// `EQP_*` bits
    pub locations: u32,
    /// `Jobs` as written (empty: every job)
    pub jobs: Vec<(String, bool)>,
    /// nm: `Classes` as written (Normal, Upper, Baby, Third, All_Third...; empty: every class)
    pub classes: Vec<(String, bool)>,
    pub script: String,
    /// bs: `Flags: BuyingStore: true`: a buying store may buy it
    pub buying_store: bool,
    /// sv: `Trade: NoStorage: true` (quest and bound items): never into the storage
    pub no_storage: bool,
    /// sv: `Trade: NoGuildStorage: true`: never into a guild's storage
    pub no_guild_storage: bool,
    /// pk: `Trade: NoSell: true`: no NPC buys it (the porter leaves it)
    pub no_sell: bool,
}

impl ItemDbEntry {
    /// dx: the fields `over` (an import entry) names on top of this one; a field it leaves at its default stays
    pub fn override_with(&mut self, over: ItemDbEntry) {
        let d = ItemDbEntry::default();
        macro_rules! take {
            ($($f:ident),*) => { $( if over.$f != d.$f { self.$f = over.$f; } )* };
        }
        take!(aegis, name, kind, sub_type, weight, buy, sell, attack, magic_attack, defense, range, slots, weapon_level,
            armor_level, equip_level_min, equip_level_max, gender, locations, jobs, classes, script);
        self.refineable |= over.refineable;
        self.gradable |= over.gradable;
        self.buying_store |= over.buying_store;
        self.no_storage |= over.no_storage;
        self.no_guild_storage |= over.no_guild_storage;
        self.no_sell |= over.no_sell;
    }

    pub fn is_weapon(&self) -> bool {
        self.kind == "Weapon"
    }

    /// What an NPC pays for one (before Overcharge)
    pub fn sell_price(&self) -> u32 {
        if self.sell > 0 { self.sell } else { self.buy / 2 }
    }
}

/// One refine group's bonus (in hundredths) after each refine level, 1 to 20
#[derive(Debug, Clone, Default)]
struct RefineLevels(Vec<u32>);

/// st: one refine level of a group (refine.yml's `RefineLevels`): the refine that reaches it
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefineStep {
    /// The bonus at this level, in hundredths (ATK and MATK for a weapon, DEF for armour), all levels added
    pub bonus: u32,
    /// The over-refine bonus: 0 to this much more ATK, in hundredths
    pub random_bonus: u32,
    /// Blacksmith Blessings that guard a refine to this level
    pub blessings: u32,
    pub chances: Vec<RefineChance>,
}

/// st: one way to refine (refine.yml's `Chances`: Normal, HD, Enriched...)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefineChance {
    pub kind: String,
    /// Success out of 10000
    pub rate: u32,
    pub price: u32,
    /// The ore's AegisName
    pub material: String,
    /// Out of 10000: the item breaks when the refine fails
    pub breaking_rate: u32,
    /// Refine levels lost when the refine fails
    pub downgrade: u32,
}

#[derive(Default)]
pub struct ItemDb {
    items: HashMap<u32, ItemDbEntry>,
    /// (group, weapon or armour level) → bonus per refine level
    refine: HashMap<(String, u8), RefineLevels>,
    /// st: (group, weapon or armour level) → each refine level's bonus and chances (index 0: +1)
    refine_steps: HashMap<(String, u8), Vec<RefineStep>>,
}

static DB: OnceLock<Option<ItemDb>> = OnceLock::new();
static STARTED: std::sync::Once = std::sync::Once::new();

impl ItemDb {
    /// The database once read; the first call starts reading it on a thread and returns None until it is done
    pub fn get() -> Option<&'static ItemDb> {
        if let Some(db) = DB.get() {
            return db.as_ref();
        }
        STARTED.call_once(|| {
            std::thread::Builder::new()
                .name("item-db".into())
                .spawn(|| {
                    let started = std::time::Instant::now();
                    let db = db_dir().and_then(|dir| ItemDb::load(&dir));
                    match &db {
                        Some(db) => tracing::info!(
                            "item db: {} items, {} refine groups read in {:.0} ms",
                            db.items.len(),
                            db.refine.len(),
                            started.elapsed().as_secs_f64() * 1000.0
                        ),
                        None => tracing::info!("item db: no server db folder; comparison cards use the client's tables"),
                    }
                    let _ = DB.set(db);
                })
                .ok();
        });
        None
    }

    /// Reads the database now (tests, tools)
    pub fn load(dir: &Path) -> Option<ItemDb> {
        let mut db = ItemDb::default();
        let mut any = false;
        // pB2 (TODO 28): every item, usable and etc too, for the descriptions the client's text lacks
        for file in ["re/item_db_equip.yml", "re/item_db_usable.yml", "re/item_db_etc.yml", "import/item_db.yml"] {
            if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                any = true;
                for e in parse_items(&text) {
                    // dx: an import entry changes only the fields it names (itemdb.cpp parseBodyNode); it replaced the
                    // whole item (PlayRO's wings lost their names and kind)
                    match db.items.get_mut(&e.id) {
                        Some(base) if file.starts_with("import/") => base.override_with(e),
                        _ => {
                            db.items.insert(e.id, e);
                        }
                    }
                }
            }
        }
        if let Ok(text) = std::fs::read_to_string(dir.join("re/refine.yml")) {
            db.refine = parse_refine(&text);
            db.refine_steps = parse_refine_steps(&text);
        }
        any.then_some(db)
    }

    pub fn from_text(items: &str, refine: &str) -> ItemDb {
        ItemDb {
            items: parse_items(items).into_iter().map(|e| (e.id, e)).collect(),
            refine: parse_refine(refine),
            refine_steps: parse_refine_steps(refine),
        }
    }

    pub fn item(&self, id: u32) -> Option<&ItemDbEntry> {
        self.items.get(&id)
    }

    /// mG: an item by its name (no case): the exact name, else the one name that contains `name` (the lowest id
    /// when several do)
    pub fn find_name(&self, name: &str) -> Option<&ItemDbEntry> {
        let want = name.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        let mut hits: Vec<&ItemDbEntry> = self.items.values().filter(|e| e.name.to_lowercase().contains(&want)).collect();
        hits.sort_by_key(|e| (e.name.to_lowercase() != want, e.name.len(), e.id));
        hits.first().copied()
    }

    /// mF: every item (the Journal's card album, the drops' names)
    pub fn all(&self) -> impl Iterator<Item = &ItemDbEntry> {
        self.items.values()
    }

    /// st: the item's refine group and level (weapon or armour level), as the server looks them up
    fn refine_group(e: &ItemDbEntry) -> Option<(&'static str, u8)> {
        Some(match e.kind.as_str() {
            "Weapon" => ("Weapon", e.weapon_level.max(1)),
            "Armor" => ("Armor", e.armor_level.max(1)),
            "ShadowGear" if e.locations & eqp::SHADOW_WEAPON != 0 => ("Shadow_Weapon", 1),
            "ShadowGear" => ("Shadow_Armor", 1),
            _ => return None,
        })
    }

    /// st: the item's refine levels, +1 first (empty when it has none)
    pub fn refine_steps(&self, e: &ItemDbEntry) -> &[RefineStep] {
        let Some((group, level)) = Self::refine_group(e) else {
            return &[];
        };
        self.refine_steps
            .get(&(group.to_string(), level))
            .or_else(|| self.refine_steps.get(&(group.to_string(), 1)))
            .map_or(&[], Vec::as_slice)
    }

    /// What `refine` refines add to the item's ATK (weapons) or DEF (armour), as the server's refine table says
    pub fn refine_bonus(&self, e: &ItemDbEntry, refine: u8) -> u32 {
        if refine == 0 {
            return 0;
        }
        let (group, level) = match e.kind.as_str() {
            "Weapon" => ("Weapon", e.weapon_level.max(1)),
            "Armor" => ("Armor", e.armor_level.max(1)),
            "ShadowGear" => {
                if e.locations & eqp::SHADOW_WEAPON != 0 {
                    ("Shadow_Weapon", 1)
                } else {
                    ("Shadow_Armor", 1)
                }
            }
            _ => return 0,
        };
        self.refine
            .get(&(group.to_string(), level))
            .or_else(|| self.refine.get(&(group.to_string(), 1)))
            .and_then(|r| r.0.get(refine as usize - 1).copied())
            .map_or(0, |b| b / 100)
    }
}

pub(crate) fn db_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("NOSTALRE_ITEM_DB_DIR") {
        return Some(PathBuf::from(dir));
    }
    let dir = PathBuf::from("db");
    dir.join("re/item_db_equip.yml").exists().then_some(dir)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v)
}

/// The item entries of one item_db file (`Body:` list items at two spaces, their keys at four)
pub fn parse_items(text: &str) -> Vec<ItemDbEntry> {
    let mut out = Vec::new();
    let mut cur: Option<ItemDbEntry> = None;
    // the open nested key (Jobs, Locations, Script...) and, for Script, its lines
    let mut nested: Option<String> = None;
    let mut script_lines: Vec<String> = Vec::new();
    let flush_script = |cur: &mut Option<ItemDbEntry>, nested: &Option<String>, lines: &mut Vec<String>| {
        if nested.as_deref() == Some("Script")
            && let Some(e) = cur.as_mut()
        {
            e.script = lines.join("\n");
        }
        lines.clear();
    };
    for line in text.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() || trimmed.trim_start().starts_with('#') {
            if nested.as_deref() == Some("Script") {
                script_lines.push(String::new());
            }
            continue;
        }
        let ind = indent(trimmed);
        let body = trimmed.trim_start();
        if ind == 2 && body.starts_with("- Id:") {
            flush_script(&mut cur, &nested, &mut script_lines);
            nested = None;
            if let Some(e) = cur.take() {
                out.push(e);
            }
            let id = body["- Id:".len()..].trim().parse().unwrap_or(0);
            cur = Some(ItemDbEntry { id, refineable: false, ..Default::default() });
            continue;
        }
        if ind < 4 {
            // Header:, Body:, a new section
            flush_script(&mut cur, &nested, &mut script_lines);
            nested = None;
            if ind == 0 {
                if let Some(e) = cur.take() {
                    out.push(e);
                }
            }
            continue;
        }
        let Some(e) = cur.as_mut() else { continue };
        if ind == 4 {
            flush_script(&mut cur, &nested, &mut script_lines);
            nested = None;
            let e = cur.as_mut().unwrap();
            let (key, value) = match body.split_once(':') {
                Some((k, v)) => (k.trim(), v.trim()),
                None => continue,
            };
            let num = || unquote(value).parse::<u32>().unwrap_or(0);
            match key {
                "AegisName" => e.aegis = unquote(value).to_string(),
                "Name" => e.name = unquote(value).to_string(),
                "Type" => e.kind = unquote(value).to_string(),
                "SubType" => e.sub_type = unquote(value).to_string(),
                "Weight" => e.weight = num(),
                "Buy" => e.buy = num(),
                "Sell" => e.sell = num(),
                "Attack" => e.attack = num(),
                "MagicAttack" => e.magic_attack = num(),
                "Defense" => e.defense = num(),
                "Range" => e.range = num(),
                "Slots" => e.slots = num() as u8,
                "WeaponLevel" => e.weapon_level = num() as u8,
                "ArmorLevel" => e.armor_level = num() as u8,
                "EquipLevelMin" => e.equip_level_min = num() as u16,
                "EquipLevelMax" => e.equip_level_max = num() as u16,
                "Refineable" => e.refineable = value == "true",
                "Gradable" => e.gradable = value == "true",
                "Gender" => {
                    e.gender = match value {
                        "Female" => Some(Gender::Female),
                        "Male" => Some(Gender::Male),
                        _ => None,
                    }
                }
                "Jobs" | "Locations" | "Classes" | "Flags" | "Delay" | "Stack" | "NoUse" | "Trade" => {
                    nested = Some(key.to_string())
                }
                "Script" => {
                    if value == "|" || value == "|-" || value.is_empty() {
                        nested = Some("Script".into());
                    } else {
                        e.script = unquote(value).to_string();
                    }
                }
                _ => {}
            }
            continue;
        }
        // nested (six spaces or more)
        match nested.as_deref() {
            Some("Script") => {
                let cut = 6.min(line.len() - line.trim_start().len());
                script_lines.push(line[cut..].to_string());
            }
            Some("Jobs") if ind == 6 => {
                if let Some((k, v)) = body.split_once(':') {
                    e.jobs.push((k.trim().to_string(), v.trim() == "true"));
                }
            }
            Some("Classes") if ind == 6 => {
                if let Some((k, v)) = body.split_once(':') {
                    e.classes.push((k.trim().to_string(), v.trim() == "true"));
                }
            }
            Some("Flags") if ind == 6 => {
                if body.split_once(':').is_some_and(|(k, v)| k.trim() == "BuyingStore" && v.trim() == "true") {
                    e.buying_store = true;
                }
            }
            Some("Trade") if ind == 6 => {
                if let Some((k, v)) = body.split_once(':')
                    && v.trim() == "true"
                {
                    match k.trim() {
                        "NoStorage" => e.no_storage = true,
                        "NoGuildStorage" => e.no_guild_storage = true,
                        "NoSell" => e.no_sell = true,
                        _ => {}
                    }
                }
            }
            Some("Locations") if ind == 6 => {
                if let Some((k, v)) = body.split_once(':')
                    && v.trim() == "true"
                {
                    e.locations |= eqp::from_name(k.trim());
                }
            }
            _ => {}
        }
    }
    flush_script(&mut cur, &nested, &mut script_lines);
    if let Some(e) = cur.take() {
        out.push(e);
    }
    out
}

/// refine.yml: `- Group: Weapon` / `Levels:` / `- Level: 1` (weapon or armour level) / `RefineLevels:` /
/// `- Level: n` + `Bonus: b`
fn parse_refine(text: &str) -> HashMap<(String, u8), RefineLevels> {
    let mut out: HashMap<(String, u8), RefineLevels> = HashMap::new();
    let mut group = String::new();
    let mut level: Option<u8> = None;
    let mut refine_level: Option<usize> = None;
    for line in text.lines() {
        let ind = indent(line);
        let body = line.trim();
        if let Some(g) = body.strip_prefix("- Group:") {
            group = g.trim().to_string();
            level = None;
            continue;
        }
        if let Some(l) = body.strip_prefix("- Level:") {
            let n: u32 = l.trim().parse().unwrap_or(0);
            if ind <= 6 {
                level = Some(n as u8);
                refine_level = None;
            } else {
                refine_level = Some(n as usize);
            }
            continue;
        }
        if let Some(b) = body.strip_prefix("Bonus:")
            && let (Some(l), Some(r)) = (level, refine_level)
            && r >= 1
        {
            let v = out.entry((group.clone(), l)).or_default();
            if v.0.len() < r {
                v.0.resize(r, 0);
            }
            v.0[r - 1] = b.trim().parse().unwrap_or(0);
        }
    }
    // a level without its own Bonus keeps the one before
    for v in out.values_mut() {
        for i in 1..v.0.len() {
            if v.0[i] == 0 {
                v.0[i] = v.0[i - 1];
            }
        }
    }
    out
}

/// st: refine.yml's levels whole: each group and item level's refine levels with their bonus and chances
fn parse_refine_steps(text: &str) -> HashMap<(String, u8), Vec<RefineStep>> {
    let mut out: HashMap<(String, u8), Vec<RefineStep>> = HashMap::new();
    let mut group = String::new();
    let mut level: Option<u8> = None;
    let mut step: Option<usize> = None;
    let mut in_chances = false;
    for line in text.lines() {
        let body = line.trim();
        if body.starts_with('#') || body.is_empty() {
            continue;
        }
        let ind = indent(line);
        if let Some(g) = body.strip_prefix("- Group:") {
            group = g.trim().to_string();
            level = None;
            step = None;
            continue;
        }
        if let Some(l) = body.strip_prefix("- Level:") {
            let n: u32 = l.trim().parse().unwrap_or(0);
            in_chances = false;
            if ind <= 6 {
                level = Some(n as u8);
                step = None;
            } else if n >= 1
                && let Some(lv) = level
            {
                let v = out.entry((group.clone(), lv)).or_default();
                if v.len() < n as usize {
                    v.resize(n as usize, RefineStep::default());
                }
                step = Some(n as usize - 1);
            }
            continue;
        }
        let (Some(lv), Some(i)) = (level, step) else { continue };
        let Some(st) = out.get_mut(&(group.clone(), lv)).and_then(|v| v.get_mut(i)) else { continue };
        let (key, value) = match body.trim_start_matches("- ").split_once(':') {
            Some((k, v)) => (k.trim(), v.trim()),
            None => continue,
        };
        let num = || value.parse::<u32>().unwrap_or(0);
        if body.starts_with("- Type:") {
            in_chances = true;
            st.chances.push(RefineChance { kind: value.to_string(), ..Default::default() });
            continue;
        }
        match key {
            "Chances" => in_chances = true,
            "Bonus" if !in_chances => st.bonus = num(),
            "RandomBonus" if !in_chances => st.random_bonus = num(),
            "BlacksmithBlessingAmount" if !in_chances => st.blessings = num(),
            _ if in_chances => {
                if let Some(c) = st.chances.last_mut() {
                    match key {
                        "Rate" => c.rate = num(),
                        "Price" => c.price = num(),
                        "Material" => c.material = value.to_string(),
                        "BreakingRate" => c.breaking_rate = num(),
                        "DowngradeAmount" => c.downgrade = num(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    // a level without its own Bonus keeps the one before
    for v in out.values_mut() {
        for i in 1..v.len() {
            if v[i].bonus == 0 {
                v[i].bonus = v[i - 1].bonus;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_import_entry_changes_only_what_it_names() {
        let base = "Body:\n  - Id: 20511\n    AegisName: Blue_Fairy_Wing\n    Name: Blue Wings of Fairy\n    Type: Armor\n    Weight: 10\n";
        let over = "Body:\n  - Id: 20511\n    Script: |\n      bonus bAgi,1;\n";
        let mut e = parse_items(base).remove(0);
        e.override_with(parse_items(over).remove(0));
        assert_eq!(e.name, "Blue Wings of Fairy");
        assert_eq!(e.kind, "Armor");
        assert_eq!(e.weight, 10);
        assert_eq!(e.script, "bonus bAgi,1;");
    }

    use super::*;

    const ITEMS: &str = "Header:\n  Type: ITEM_DB\n  Version: 3\n\nBody:\n  - Id: 1201\n    AegisName: Knife\n    Name: Knife\n    Type: Weapon\n    SubType: Dagger\n    Weight: 400\n    Attack: 17\n    Slots: 3\n    Jobs:\n      Novice: true\n      Thief: true\n    Locations:\n      Right_Hand: true\n    WeaponLevel: 1\n    EquipLevelMin: 1\n    Refineable: true\n  - Id: 2626\n    AegisName: Rosary\n    Name: Rosary\n    Type: Armor\n    Locations:\n      Both_Accessory: true\n    Script: |\n      bonus bLuk,4;\n      bonus bMdef,5;\n  - Id: 2301\n    AegisName: Cotton_Shirt\n    Name: Cotton Shirt\n    Type: Armor\n    Defense: 10\n    Gender: Female\n    Locations:\n      Armor: true\n    ArmorLevel: 1\n";
    const REFINE: &str = "Body:\n  - Group: Weapon\n    Levels:\n      - Level: 1\n        RefineLevels:\n          - Level: 1\n            Bonus: 200\n          - Level: 2\n            Bonus: 400\n";

    #[test]
    fn the_item_db_is_read_line_by_line() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let knife = db.item(1201).unwrap();
        assert_eq!((knife.attack, knife.slots, knife.weight, knife.locations), (17, 3, 400, eqp::HAND_R));
        assert_eq!(knife.jobs.len(), 2);
        assert!(knife.refineable);
        let rosary = db.item(2626).unwrap();
        assert_eq!(rosary.locations, eqp::ACC);
        assert_eq!(rosary.script, "bonus bLuk,4;\nbonus bMdef,5;");
        assert_eq!(db.item(2301).unwrap().gender, Some(Gender::Female));
        assert_eq!(db.refine_bonus(knife, 2), 4);
    }

    /// bs: what a buying store may buy (`Flags: BuyingStore`), the other flags beside it ignored
    #[test]
    fn the_buying_store_flag_is_read() {
        let text = "Body:\n  - Id: 909\n    AegisName: Jellopy\n    Name: Jellopy\n    Type: Etc\n    Flags:\n      BuyingStore: true\n  - Id: 12110\n    Name: First Aid Kit\n    Flags:\n      Container: true\n      BuyingStore: true\n  - Id: 6377\n    Name: Buy Market Permit\n    Trade:\n      NoDrop: true\n  - Id: 7671\n    Name: Kit\n    Flags:\n      BuyingStore: false\n";
        let db = ItemDb::from_text(text, "");
        assert!(db.item(909).unwrap().buying_store);
        assert!(db.item(12110).unwrap().buying_store);
        assert!(!db.item(6377).unwrap().buying_store);
        assert!(!db.item(7671).unwrap().buying_store);
    }

    /// The real files when the server tree is beside the client (upstream/server/db)
    #[test]
    fn the_bundled_item_db_reads_whole() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../server/db");
        let Some(db) = ItemDb::load(&dir) else { return };
        assert!(db.items.len() > 12000, "{}", db.items.len());
        let knife = db.item(1201).unwrap();
        assert_eq!((knife.attack, knife.slots), (17, 3));
        let card = db.item(4001).unwrap();
        assert_eq!(card.kind, "Card");
        assert!(!card.script.is_empty());
        assert!(db.refine_bonus(knife, 7) > 0);
        assert!(db.items.values().filter(|e| e.locations == eqp::ACC).count() > 100);
    }
}
