//! sg (d57l): junk rules and the sell guard (Diablo IV's junk and lock, PoE2's filters, FFXIV's "this item is
//! valuable" confirm).
//!
//! **Junk.** An item is junk when it is marked junk (Items' Junk pill or a controller's L3, the pickup feed's
//! Junk), or an automatic rule picks it:
//! - *Unused materials*: an etc item no known recipe (the server's produce_db: one whose skill the character has
//!   learned, or a cooking recipe whose cookbook it carries), item quest (TODO 29's table) or the Wing Smith needs;
//! - *Gear your job can't wear*: weapons and armour the item db's Jobs leave the character's job out of.
//!
//! The rules never pick (`Protect`): cards, quest items (`Trade: NoStorage`), what a recipe, an item quest or the
//! Wing Smith wants, gems and ores, rare items (level 4 weapons, etc items no monster drops above 0.5%), favourites, hotbar items, gear-set pieces, items marked "never junk", and any one piece refined or with a
//! card in it. A manual mark is the player's call, but the sell guard still keeps its valuable pieces out of a bulk
//! sale.
//!
//! **Sell guard.** A piece worn, a favourite, on the hotbar, in a gear set, refined +5 or more, or with a card in it
//! (`sell_guard`) never goes in a bulk sale (Sell junk, the porter); sold by hand it asks once, naming it.
//!
//! The marks and rules are the character's (config.json `junk_prefs["<char id>"]`, a new key; d28's global
//! `junk_items` only seeds a character that has none). **`junk_set`** is the one answer to "what is junk right
//! now" (the bag's stacks, how many, why) for Sell junk and track pk's porter.
use crate::character::{BagPrefs, Character};
use crate::item::Item;
use crate::stash::Keep;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A sold piece refined this high or higher asks first (and never goes in a bulk sale)
pub const GUARD_REFINE: u8 = 5;

/// The Wing Smith's materials (ios/server-data npc/custom/playro/wing_smith.txt, `.mats$`): Fluff, Feather of Birds,
/// Green Live, Little Evil Wing and Horn, Soft Feather, Peco Peco Feather, Wing of Dragonfly, Rough Wind, Burning
/// Heart, Flame Heart, Witched Starsand, Mystic Frozen, Will of the Darkness, Steel, Oridecon, Valhalla's Flower,
/// Bloody Edge, Evil Horn, Fragment of Darkness, Hand of God
pub const WING_SMITH: &[u32] = &[
    914, 916, 993, 1039, 1038, 7063, 7101, 7064, 996, 7097, 994, 1061, 995, 7340, 999, 984, 7510, 7024, 923, 7798, 1009,
];

/// The automatic rules, each on or off (off to start with: nothing is junk until the player says so)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JunkRules {
    /// Etc items no recipe, item quest or the Wing Smith needs
    pub materials: bool,
    /// Weapons and armour the character's job can't wear
    pub unwearable: bool,
}

/// The character's junk marks, "never junk" list and rules (config.json `junk_prefs["<char id>"]`)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JunkPrefs {
    pub rules: JunkRules,
    /// Item ids marked junk by hand
    pub marks: Vec<u32>,
    /// Item ids never junk (no rule picks them)
    pub never: Vec<u32>,
}

impl JunkPrefs {
    /// The prefs as the bag holds them
    pub fn from_bag(bag: &BagPrefs) -> Self {
        let mut marks: Vec<u32> = bag.junk.iter().copied().collect();
        let mut never: Vec<u32> = bag.never_junk.iter().copied().collect();
        marks.sort_unstable();
        never.sort_unstable();
        Self { rules: bag.junk_rules, marks, never }
    }

    /// Into the bag (on entering the game)
    pub fn apply(&self, bag: &mut BagPrefs) {
        bag.junk = self.marks.iter().copied().collect();
        bag.never_junk = self.never.iter().copied().collect();
        bag.junk_rules = self.rules;
        bag.auto_junk.clear();
    }
}

/// Which rule made an item junk
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Auto {
    Material,
    Unwearable,
}

impl Auto {
    pub fn label(self) -> &'static str {
        match self {
            Auto::Material => "unused material",
            Auto::Unwearable => "your job can't wear it",
        }
    }
}

/// Why an item is junk
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    Marked,
    Auto(Auto),
}

impl Why {
    pub fn label(self) -> &'static str {
        match self {
            Why::Marked => "marked junk",
            Why::Auto(a) => a.label(),
        }
    }
}

/// What keeps an item out of the automatic rules
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protect {
    Card,
    Quest,
    ItemQuest,
    WingSmith,
    Recipe,
    GemOre,
    Rare,
    Favourite,
    Hotbar,
    GearSet,
    Never,
}

impl Protect {
    pub fn label(self) -> &'static str {
        match self {
            Protect::Card => "card",
            Protect::Quest => "quest item",
            Protect::ItemQuest => "an item quest wants it",
            Protect::WingSmith => "the Wing Smith wants it",
            Protect::Recipe => "a recipe needs it",
            Protect::GemOre => "gem or ore",
            Protect::Rare => "rare",
            Protect::Favourite => "favourite",
            Protect::Hotbar => "on the hotbar",
            Protect::GearSet => "in a gear set",
            Protect::Never => "marked never junk",
        }
    }
}

/// What the item is, for the rules
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// An etc item
    Material,
    /// A weapon or armour (not ammunition)
    Gear,
    Card,
    #[default]
    Other,
}

/// An item id's facts from the server's databases (`db_facts`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    pub kind: Kind,
    /// `Trade: NoStorage`: a quest or bound item
    pub quest: bool,
    /// A recipe, an item quest, the Wing Smith, the refiner (gems and ores) wants it
    pub needed: Option<Protect>,
    /// Rare: a level 4 weapon, an etc item no monster drops above 0.5% (mG's line)
    pub rare: bool,
    /// The character's job may wear it (gear only; true when unknown)
    pub wearable: bool,
}

/// The rule that would pick an item id, before what protects it
pub fn rule_for(facts: &Facts, rules: &JunkRules) -> Option<Auto> {
    match facts.kind {
        Kind::Material if rules.materials => Some(Auto::Material),
        Kind::Gear if rules.unwearable && !facts.wearable => Some(Auto::Unwearable),
        _ => None,
    }
}

/// What keeps an item id from the rules (the first reason)
pub fn protect(item_id: u32, facts: &Facts, bag: &BagPrefs, keep: &Keep) -> Option<Protect> {
    if facts.kind == Kind::Card {
        Some(Protect::Card)
    } else if facts.quest {
        Some(Protect::Quest)
    } else if let Some(p) = facts.needed {
        Some(p)
    } else if facts.rare {
        Some(Protect::Rare)
    } else if bag.never_junk.contains(&item_id) {
        Some(Protect::Never)
    } else if bag.favourites.contains(&item_id) || keep.favourites.contains(&item_id) {
        Some(Protect::Favourite)
    } else if keep.hotbar.contains(&item_id) {
        Some(Protect::Hotbar)
    } else if keep.gear_sets.contains(&item_id) {
        Some(Protect::GearSet)
    } else {
        None
    }
}

/// The item ids in `bag` the rules make junk (by id; a refined or carded piece of one is still kept, `junk_why`).
/// `facts`: None while the databases load (nothing is picked then)
pub fn auto_junk(bag: &[Item], prefs: &BagPrefs, keep: &Keep, facts: impl Fn(u32) -> Option<Facts>) -> HashMap<u32, Auto> {
    let mut out = HashMap::new();
    if prefs.junk_rules == JunkRules::default() {
        return out;
    }
    let mut seen = HashSet::new();
    for item in bag {
        if !seen.insert(item.item_id) || item.is_card() || item.is_ammunition() {
            continue;
        }
        let Some(f) = facts(item.item_id) else { continue };
        if let Some(rule) = rule_for(&f, &prefs.junk_rules)
            && protect(item.item_id, &f, prefs, keep).is_none()
        {
            out.insert(item.item_id, rule);
        }
    }
    out
}

/// A piece holds a card (not a smith's or a brewer's name in its slots)
pub fn carded(item: &Item) -> bool {
    item.is_equipment() && !item.is_ammunition() && item.producer_char_id().is_none() && item.slot.iter().any(|&c| c != 0 && c != 0xffff)
}

/// Why this one stack is junk now, if it is (marked, or a rule's, and none of this piece's own guards)
pub fn junk_why(item: &Item, bag: &BagPrefs) -> Option<Why> {
    let id = item.item_id;
    if item.is_equipped() || bag.never_junk.contains(&id) || bag.favourites.contains(&id) {
        return None;
    }
    if bag.junk.contains(&id) {
        return Some(Why::Marked);
    }
    let rule = *bag.auto_junk.get(&id)?;
    (item.refining_level == 0 && !carded(item)).then_some(Why::Auto(rule))
}

/// Why a sale of this piece asks first (and a bulk sale leaves it)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SellWhy {
    Worn,
    Favourite,
    Hotbar,
    GearSet,
    Refined(u8),
    Carded,
}

impl SellWhy {
    pub fn label(self) -> String {
        match self {
            SellWhy::Worn => "worn".into(),
            SellWhy::Favourite => "favourite".into(),
            SellWhy::Hotbar => "on the hotbar".into(),
            SellWhy::GearSet => "in a gear set".into(),
            SellWhy::Refined(n) => format!("+{n}"),
            SellWhy::Carded => "has a card".into(),
        }
    }
}

/// The sell guard: why selling this piece needs a second yes (empty: it sells as it is)
pub fn sell_guard(item: &Item, bag: &BagPrefs, keep: &Keep) -> Vec<SellWhy> {
    let id = item.item_id;
    let mut why = Vec::new();
    if item.is_equipped() {
        why.push(SellWhy::Worn);
    }
    if bag.favourites.contains(&id) || keep.favourites.contains(&id) {
        why.push(SellWhy::Favourite);
    }
    if keep.hotbar.contains(&id) {
        why.push(SellWhy::Hotbar);
    }
    if keep.gear_sets.contains(&id) {
        why.push(SellWhy::GearSet);
    }
    if item.refining_level >= GUARD_REFINE {
        why.push(SellWhy::Refined(item.refining_level));
    }
    if carded(item) {
        why.push(SellWhy::Carded);
    }
    why
}

/// fx2 (rv2 F36): the sell guard question's title, the action ("Sell from your hotbar?")
pub fn guard_title(names: &[(String, Vec<SellWhy>)]) -> String {
    match names {
        [(_, why)] if why.len() == 1 => match why[0] {
            SellWhy::Worn => "Sell what you're wearing?".into(),
            SellWhy::Favourite => "Sell a favourite?".into(),
            SellWhy::Hotbar => "Sell from your hotbar?".into(),
            SellWhy::GearSet => "Sell from a gear set?".into(),
            SellWhy::Refined(_) => "Sell a refined piece?".into(),
            SellWhy::Carded => "Sell a carded piece?".into(),
        },
        [_] => "Sell a kept piece?".into(),
        _ => "Sell kept items?".into(),
    }
}

impl SellWhy {
    /// fx2 (rv2 F36): the reason as the end of "X is ...": "on your hotbar", "refined to +7"
    fn phrase(self) -> String {
        match self {
            SellWhy::Worn => "worn".into(),
            SellWhy::Favourite => "a favourite".into(),
            SellWhy::Hotbar => "on your hotbar".into(),
            SellWhy::GearSet => "in a gear set".into(),
            SellWhy::Refined(n) => format!("refined to +{n}"),
            SellWhy::Carded => "carded".into(),
        }
    }
}

/// fx2 (rv2 F36): the sell guard question's body, the consequence ("Red Potion is on your hotbar.")
pub fn guard_body(names: &[(String, Vec<SellWhy>)]) -> String {
    let and = |why: &[SellWhy]| {
        let p: Vec<String> = why.iter().map(|w| w.phrase()).collect();
        match p.as_slice() {
            [] => String::new(),
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        }
    };
    match names {
        [] => String::new(),
        [(name, why)] => format!("{name} is {}.", and(why)),
        many => {
            let list: Vec<String> = many.iter().take(5).map(|(n, w)| format!("{n} ({})", and(w))).collect();
            let more = if many.len() > 5 { format!(" and {} more", many.len() - 5) } else { String::new() };
            format!("The basket holds pieces you keep: {}{more}.", list.join(", "))
        }
    }
}

/// The question for guarded pieces sold by hand: one names itself and why ("Sell +7 Mjolnir [Poring Card]? (+7,
/// has a card)"), several are listed with why
pub fn guard_question(names: &[(String, Vec<SellWhy>)]) -> String {
    match names {
        [] => String::new(),
        [(name, why)] => format!("Sell {name}? ({})", why.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")),
        many => {
            let list: Vec<String> = many
                .iter()
                .take(5)
                .map(|(n, w)| format!("{n} ({})", w.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")))
                .collect();
            let more = if many.len() > 5 { format!(" and {} more", many.len() - 5) } else { String::new() };
            format!("Sell these too? {}{more}.", list.join(", "))
        }
    }
}

/// One stack of the junk set
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JunkLine {
    /// The bag's index of the stack
    pub index: u16,
    pub item_id: u32,
    pub count: i16,
    pub why: Why,
}

/// The junk set of a bag: every stack that is junk (`junk_why`) and that the sell guard lets go, whole
pub fn junk_set_of(bag: &[Item], prefs: &BagPrefs, keep: &Keep) -> Vec<JunkLine> {
    bag.iter()
        .filter(|i| i.count > 0)
        .filter_map(|i| {
            let why = junk_why(i, prefs)?;
            sell_guard(i, prefs, keep).is_empty().then_some(JunkLine { index: i.index, item_id: i.item_id, count: i.count, why })
        })
        .collect()
}

/// Junk the sell guard keeps out of a bulk sale: (bag index, why)
pub fn junk_kept_of(bag: &[Item], prefs: &BagPrefs, keep: &Keep) -> Vec<(u16, Vec<SellWhy>)> {
    bag.iter()
        .filter(|i| i.count > 0 && junk_why(i, prefs).is_some())
        .filter_map(|i| {
            let why = sell_guard(i, prefs, keep);
            (!why.is_empty()).then_some((i.index, why))
        })
        .collect()
}

/// **The junk set** (sg; track pk's porter calls this): the character's bag stacks that are junk right now (marked
/// or by the rules the client keeps in `bag.auto_junk`), each whole (index, item id, count, why), none the sell
/// guard keeps. Sell junk at a shop sells the ones its list buys.
pub fn junk_set(c: &Character) -> Vec<JunkLine> {
    junk_set_of(c.inventory.all_items(), &c.bag, &Keep::of(c))
}

/// The junk the sell guard keeps out of a bulk sale (bag index, why)
pub fn junk_kept(c: &Character) -> Vec<(u16, Vec<SellWhy>)> {
    junk_kept_of(c.inventory.all_items(), &c.bag, &Keep::of(c))
}

/// One recipe of the server's produce_db (forging, brewing, cooking, arrows...)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// The skill it needs (0: none, cooking: a cookbook)
    pub skill: u32,
    /// Items it needs but keeps (amount 0: a cookbook, a creation guide)
    pub guides: Vec<u32>,
    /// Items it uses up
    pub materials: Vec<u32>,
}

/// produce_db.txt's rows: `ID,ProduceItemID,ItemLV,RequireSkill,RequireSkillLv,MaterialID1,Amount1,...`
pub fn parse_recipes(text: &str) -> Vec<Recipe> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        if f.len() < 7 || f[1] == "0" || f[1].parse::<u32>().is_err() {
            continue;
        }
        let mut r = Recipe { skill: f[3].parse().unwrap_or(0), guides: Vec::new(), materials: Vec::new() };
        for pair in f[5..].chunks(2) {
            let id = pair.first().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            if id == 0 {
                continue;
            }
            if pair.get(1).is_some_and(|a| *a == "0") {
                r.guides.push(id);
            } else {
                r.materials.push(id);
            }
        }
        out.push(r);
    }
    out
}

/// The bundled server's recipes (none while there is no db folder)
pub fn recipes() -> &'static [Recipe] {
    static ALL: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let text = crate::item_db::db_dir()
            .and_then(|d| std::fs::read_to_string(d.join("re/produce_db.txt")).ok())
            .unwrap_or_default();
        parse_recipes(&text)
    })
}

/// What the recipes the character knows use up: a recipe is known when the character has learned its skill, or
/// (no skill: cooking) carries one of its guides (a cookbook) in the bag or the storage
pub fn known_recipe_materials(recipes: &[Recipe], skills: &HashSet<u32>, carried: &HashSet<u32>) -> HashSet<u32> {
    recipes
        .iter()
        .filter(|r| if r.skill != 0 { skills.contains(&r.skill) } else { r.guides.is_empty() || r.guides.iter().any(|g| carried.contains(g)) })
        .flat_map(|r| r.materials.iter().copied())
        .collect()
}

/// `known_recipe_materials` for the character as it is
pub fn character_recipe_materials(c: &Character) -> HashSet<u32> {
    let skills: HashSet<u32> = c.skills.skills().iter().filter(|s| s.level > 0).map(|s| s.skill.id()).collect();
    let carried: HashSet<u32> = c.inventory.all_items().iter().chain(c.storage.all_items()).map(|i| i.item_id).collect();
    known_recipe_materials(recipes(), &skills, &carried)
}

/// The items an item quest (TODO 29) asks for
fn item_quest_materials() -> &'static HashSet<u32> {
    static SET: std::sync::OnceLock<HashSet<u32>> = std::sync::OnceLock::new();
    SET.get_or_init(|| crate::data_table::item_quest_table::item_quests().values().flat_map(|q| q.items.iter().map(|(i, _)| *i)).collect())
}

/// rAthena's item db `Jobs` key for a job id (its line's second job; None when unknown: then anything fits)
pub fn job_key(job: u16) -> Option<&'static str> {
    if job == 4308 {
        return Some("Spirit_Handler");
    }
    let second = crate::equipment_properties::jobs::category_job(2, job);
    Some(match second {
        0 => "Novice",
        1 => "Swordman",
        2 => "Mage",
        3 => "Archer",
        4 => "Acolyte",
        5 => "Merchant",
        6 => "Thief",
        7 | 13 | 4014 | 4036 => "Knight",
        8 => "Priest",
        9 => "Wizard",
        10 => "Blacksmith",
        11 => "Hunter",
        12 => "Assassin",
        14 | 21 | 4022 | 4044 => "Crusader",
        15 => "Monk",
        16 => "Sage",
        17 => "Rogue",
        18 => "Alchemist",
        19 | 20 => "BardDancer",
        23 => "SuperNovice",
        24 => "Gunslinger",
        25 => "Ninja",
        4046 => "Taekwon",
        4047 | 4048 => "StarGladiator",
        4049 => "SoulLinker",
        4211 | 4212 => "KagerouOboro",
        4215 => "Rebellion",
        4218 => "Summoner",
        _ => return None,
    })
}

/// Whether the item db's Jobs let `job` wear it (All, then the job's own key; no Jobs: anyone; unknown job: yes)
pub fn job_can_wear(jobs: &[(String, bool)], job: Option<u16>) -> bool {
    let Some(key) = job.and_then(job_key) else { return true };
    if jobs.is_empty() {
        return true;
    }
    let mut ok = jobs.iter().find(|(k, _)| k == "All").is_some_and(|(_, v)| *v);
    if let Some((_, v)) = jobs.iter().find(|(k, _)| k == key) {
        ok = *v;
    }
    ok
}

/// An item id's facts from the bundled server's databases (None while they load or for an unknown item).
/// `job`: the character's job id (None: unknown); `recipe_needs`: what its known recipes use
/// (`character_recipe_materials`)
pub fn db_facts(item_id: u32, job: Option<u16>, recipe_needs: &HashSet<u32>) -> Option<Facts> {
    let db = crate::item_db::ItemDb::get()?;
    let e = db.item(item_id)?;
    let kind = match e.kind.as_str() {
        "Etc" => Kind::Material,
        "Weapon" | "Armor" | "ShadowGear" => Kind::Gear,
        "Card" => Kind::Card,
        _ => Kind::Other,
    };
    let needed = if WING_SMITH.contains(&item_id) {
        Some(Protect::WingSmith)
    } else if item_quest_materials().contains(&item_id) {
        Some(Protect::ItemQuest)
    } else if recipe_needs.contains(&item_id) {
        Some(Protect::Recipe)
    } else if crate::stash::GEMS_AND_ORES.contains(&item_id) {
        Some(Protect::GemOre)
    } else {
        None
    };
    let rare = match kind {
        Kind::Gear => e.weapon_level >= 4,
        Kind::Material => crate::stash::best_drop_rate(&e.aegis).is_some_and(|r| r <= crate::stash::RARE_DROP_RATE),
        _ => false,
    };
    Some(Facts { kind, quest: e.no_storage, needed, rare, wearable: kind != Kind::Gear || job_can_wear(&e.jobs, job) })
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

    fn facts(kind: Kind) -> Facts {
        Facts { kind, wearable: true, ..Default::default() }
    }

    /// Jellopy (an unused material), a Rod (a Swordman can't wear it), a Knife (he can), a quest item, Fluff (the
    /// Wing Smith's), an Oridecon (gem/ore), a rare etc item, a card
    fn db(id: u32) -> Option<Facts> {
        Some(match id {
            909 => facts(Kind::Material),
            1601 => Facts { wearable: false, ..facts(Kind::Gear) },
            1201 => facts(Kind::Gear),
            7000 => Facts { quest: true, ..facts(Kind::Material) },
            914 => Facts { needed: Some(Protect::WingSmith), ..facts(Kind::Material) },
            984 => Facts { needed: Some(Protect::GemOre), ..facts(Kind::Material) },
            7444 => Facts { rare: true, ..facts(Kind::Material) },
            1500 => Facts { wearable: false, rare: true, ..facts(Kind::Gear) },
            4001 => facts(Kind::Card),
            501 => facts(Kind::Other),
            _ => return None,
        })
    }

    fn bag() -> Vec<Item> {
        vec![
            item(2, 909, ItemType::Etc, 40),
            item(3, 1601, ItemType::Weapon, 1),
            item(4, 1201, ItemType::Weapon, 1),
            item(5, 7000, ItemType::Etc, 1),
            item(6, 914, ItemType::Etc, 12),
            item(7, 984, ItemType::Etc, 2),
            item(8, 7444, ItemType::Etc, 1),
            item(9, 1500, ItemType::Weapon, 1),
            item(10, 4001, ItemType::Card, 1),
            item(11, 501, ItemType::Healing, 5),
        ]
    }

    fn rules(materials: bool, unwearable: bool) -> BagPrefs {
        BagPrefs { junk_rules: JunkRules { materials, unwearable }, ..Default::default() }
    }

    #[test]
    fn the_rules_pick_unused_materials_and_unwearable_gear_and_nothing_protected() {
        let keep = Keep::default();
        assert!(auto_junk(&bag(), &BagPrefs::default(), &keep, db).is_empty(), "rules off: nothing");
        let m = auto_junk(&bag(), &rules(true, false), &keep, db);
        assert_eq!(m.keys().copied().collect::<HashSet<_>>(), HashSet::from([909]), "Jellopy only: not the quest item, Fluff, ore, rare");
        let g = auto_junk(&bag(), &rules(false, true), &keep, db);
        assert_eq!(g.into_iter().collect::<Vec<_>>(), vec![(1601, Auto::Unwearable)], "the Rod, not the Knife, not the rare piece");
        let both = auto_junk(&bag(), &rules(true, true), &keep, db);
        assert_eq!(both.len(), 2);
        assert!(!both.contains_key(&4001) && !both.contains_key(&501), "never a card or a potion");
    }

    #[test]
    fn favourites_hotbar_gear_sets_and_never_keep_an_item_from_the_rules() {
        let mut prefs = rules(true, true);
        prefs.never_junk.insert(909);
        let keep = Keep { hotbar: HashSet::from([1601]), ..Default::default() };
        assert!(auto_junk(&bag(), &prefs, &keep, db).is_empty());
        let mut prefs = rules(true, true);
        prefs.favourites.insert(909);
        let keep = Keep { gear_sets: HashSet::from([1601]), ..Default::default() };
        assert!(auto_junk(&bag(), &prefs, &keep, db).is_empty());
    }

    #[test]
    fn a_refined_or_carded_piece_of_auto_junk_is_kept_but_a_marked_one_is_junk_until_the_guard() {
        let mut prefs = rules(false, true);
        prefs.auto_junk = auto_junk(&bag(), &prefs, &Keep::default(), db);
        let mut rod = item(3, 1601, ItemType::Weapon, 1);
        assert_eq!(junk_why(&rod, &prefs), Some(Why::Auto(Auto::Unwearable)));
        rod.refining_level = 1;
        assert_eq!(junk_why(&rod, &prefs), None, "refined: kept from the rule");
        rod.refining_level = 0;
        rod.slot = [4001, 0, 0, 0];
        assert_eq!(junk_why(&rod, &prefs), None, "carded: kept from the rule");
        prefs.junk.insert(1601);
        assert_eq!(junk_why(&rod, &prefs), Some(Why::Marked), "marked by hand: junk");
        let keep = Keep::default();
        assert_eq!(sell_guard(&rod, &prefs, &keep), vec![SellWhy::Carded]);
        assert!(junk_set_of(&[rod.clone()], &prefs, &keep).is_empty(), "but no bulk sale takes it");
        assert_eq!(junk_kept_of(&[rod], &prefs, &keep), vec![(3, vec![SellWhy::Carded])]);
        let mut worn = item(4, 1201, ItemType::Weapon, 1);
        prefs.junk.insert(1201);
        worn.wear_state = 2;
        assert_eq!(junk_why(&worn, &prefs), None, "worn: never junk");
    }

    #[test]
    fn the_sell_guard_names_favourites_worn_hotbar_sets_refine_5_and_cards() {
        let mut prefs = BagPrefs::default();
        prefs.favourites.insert(1201);
        let keep = Keep { hotbar: HashSet::from([501]), gear_sets: HashSet::from([1601]), ..Default::default() };
        let mut knife = item(4, 1201, ItemType::Weapon, 1);
        assert_eq!(sell_guard(&knife, &prefs, &keep), vec![SellWhy::Favourite]);
        assert_eq!(sell_guard(&item(11, 501, ItemType::Healing, 5), &prefs, &keep), vec![SellWhy::Hotbar]);
        assert_eq!(sell_guard(&item(3, 1601, ItemType::Weapon, 1), &prefs, &keep), vec![SellWhy::GearSet]);
        let mut sword = item(12, 1101, ItemType::Weapon, 1);
        sword.refining_level = 4;
        assert!(sell_guard(&sword, &prefs, &keep).is_empty(), "+4 sells");
        sword.refining_level = 7;
        sword.slot = [4001, 0, 0, 0];
        assert_eq!(sell_guard(&sword, &prefs, &keep), vec![SellWhy::Refined(7), SellWhy::Carded]);
        knife.wear_state = 2;
        assert!(sell_guard(&knife, &prefs, &keep).contains(&SellWhy::Worn));
        // a smith's name in the slots is no card
        let mut forged = item(13, 1101, ItemType::Weapon, 1);
        forged.slot = [0x00ff, 0, 150000 & 0xffff, 150000 >> 16];
        assert!(!carded(&forged));
        // an empty slot (0xffff never) or a potion: no card
        assert!(!carded(&item(11, 501, ItemType::Healing, 5)));
    }

    #[test]
    fn the_guard_question_is_titled_with_the_action() {
        let one = [("Red Potion".to_string(), vec![SellWhy::Hotbar])];
        assert_eq!(guard_title(&one), "Sell from your hotbar?");
        assert_eq!(guard_body(&one), "Red Potion is on your hotbar.");
        let two = [("+7 Mjolnir".to_string(), vec![SellWhy::Refined(7), SellWhy::Carded])];
        assert_eq!(guard_title(&two), "Sell a kept piece?");
        assert_eq!(guard_body(&two), "+7 Mjolnir is refined to +7 and carded.");
        let many = [one[0].clone(), two[0].clone()];
        assert_eq!(guard_title(&many), "Sell kept items?");
        assert!(guard_body(&many).contains("Red Potion (on your hotbar)"));
    }

    #[test]
    fn the_guard_question_names_one_or_lists_several() {
        assert_eq!(guard_question(&[("+7 Mjolnir [Poring Card]".into(), vec![SellWhy::Refined(7), SellWhy::Carded])]), "Sell +7 Mjolnir [Poring Card]? (+7, has a card)");
        let q = guard_question(&[("+7 Mjolnir [Poring Card]".into(), vec![SellWhy::Refined(7), SellWhy::Carded]), ("Knife".into(), vec![SellWhy::Favourite])]);
        assert_eq!(q, "Sell these too? +7 Mjolnir [Poring Card] (+7, has a card), Knife (favourite).");
    }

    #[test]
    fn the_junk_set_is_every_junk_stack_whole() {
        let mut prefs = rules(true, true);
        prefs.junk.insert(501);
        prefs.auto_junk = auto_junk(&bag(), &prefs, &Keep::default(), db);
        let set = junk_set_of(&bag(), &prefs, &Keep::default());
        let got: Vec<(u16, u32, i16, Why)> = set.iter().map(|l| (l.index, l.item_id, l.count, l.why)).collect();
        assert_eq!(
            got,
            vec![(2, 909, 40, Why::Auto(Auto::Material)), (3, 1601, 1, Why::Auto(Auto::Unwearable)), (11, 501, 5, Why::Marked)]
        );
    }

    #[test]
    fn jobs_read_as_rathena_does() {
        let jobs = |v: &[(&str, bool)]| v.iter().map(|(k, b)| (k.to_string(), *b)).collect::<Vec<_>>();
        // a Rod: mages and acolytes' lines
        let rod = jobs(&[("Acolyte", true), ("Mage", true), ("Priest", true), ("Wizard", true)]);
        assert!(!job_can_wear(&rod, Some(1)), "Swordman");
        assert!(job_can_wear(&rod, Some(2)), "Mage");
        assert!(job_can_wear(&rod, Some(4010)), "High Wizard (the Wizard key)");
        assert!(job_can_wear(&rod, Some(4055)), "Warlock (the Wizard key)");
        // All but the Novice
        let all = jobs(&[("All", true), ("Novice", false), ("SuperNovice", false)]);
        assert!(job_can_wear(&all, Some(7)) && !job_can_wear(&all, Some(0)) && !job_can_wear(&all, Some(23)));
        assert!(job_can_wear(&[], Some(1)), "no Jobs: anyone");
        assert!(job_can_wear(&rod, None), "unknown job: kept");
        assert_eq!(job_key(4008), Some("Knight"), "Lord Knight");
        assert_eq!(job_key(20), Some("BardDancer"), "Dancer");
    }

    #[test]
    fn only_the_recipes_the_character_knows_keep_their_materials() {
        let r = parse_recipes("// c\n0,1101,1,99,1,998,2\n1,1201,1,94,1,998,1,909,10 // x\n2,0,1,1,1,999,1\n52,12041,11,0,0,7472,0,514,3\nbad\n");
        assert_eq!(r.len(), 3);
        assert_eq!(r[2], Recipe { skill: 0, guides: vec![7472], materials: vec![514] });
        let none = known_recipe_materials(&r, &HashSet::new(), &HashSet::new());
        assert!(none.is_empty(), "a Knight forges nothing and has no cookbook: Jellopy is unused");
        let smith = known_recipe_materials(&r, &HashSet::from([94]), &HashSet::new());
        assert_eq!(smith, HashSet::from([998, 909]), "a smith with the Knife's forging skill keeps Iron and Jellopy");
        let cook = known_recipe_materials(&r, &HashSet::new(), &HashSet::from([7472]));
        assert_eq!(cook, HashSet::from([514]), "a cookbook carried keeps its ingredients");
    }

    #[test]
    fn prefs_round_trip_through_the_bag_and_json() {
        let p = JunkPrefs { rules: JunkRules { materials: true, unwearable: false }, marks: vec![909], never: vec![914] };
        let mut bag = BagPrefs::default();
        p.apply(&mut bag);
        assert_eq!(JunkPrefs::from_bag(&bag), p);
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<JunkPrefs>(&json).unwrap(), p);
        assert_eq!(serde_json::from_str::<JunkPrefs>("{}").unwrap(), JunkPrefs::default());
    }
}
