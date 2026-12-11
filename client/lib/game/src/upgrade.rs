//! nm (d57l, proposal 6): upgrade arrows. Whether a piece of gear in the bag, a shop's buy list or storage beats
//! what the character wears in the slot it would take, by a plain measure a player can check on the item's own card
//! (compare.rs's numbers):
//!
//! - a weapon: its attack for the job (MATK for the Mage, Wizard, Sage, Soul Linker, Acolyte and Priest lines, with
//!   the refine's bonus, as Renewal adds it to both; ATK for everyone else), plus DEF and MDEF;
//! - armour, a shield, a garment, shoes, headgear: DEF and MDEF;
//!
//! each with its refine and cards (CardStats), against the sum of what it would take off (compare::replaced: a
//! two-handed weapon takes the shield too). **Better**: none of the numbers lower and at least one higher (an empty
//! slot counts as 0). **Worse**: none higher, at least one lower. Anything else (more ATK but no shield's DEF, the
//! same numbers, other bonuses only) is no verdict: no arrow. Accessories, costumes, shadow gear and ammunition get
//! none (their worth is in their bonuses, not a number to compare).
//!
//! Only gear the character can wear: identified, not broken, its job (`Jobs`) and class (`Classes`: normal, transcendent,
//! baby, third) allowed, the level in range, no gender rule (the sex is not known here). Jobs past the third
//! classes, the expanded babies and the fourth jobs are not mapped: no arrows for them rather than a wrong one.
use crate::character::Character;
use crate::compare::{self, CardStats};
use crate::item::Item;
use crate::item_bonus::Stat;
use crate::item_db::{ItemDb, ItemDbEntry, eqp};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Worse,
}

/// The class groups of rAthena's `Classes`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassGroup {
    Normal,
    Upper,
    Baby,
    Third,
    ThirdUpper,
}

impl ClassGroup {
    /// The `Classes` keys that include this group
    fn keys(self) -> &'static [&'static str] {
        match self {
            ClassGroup::Normal => &["Normal"],
            ClassGroup::Upper => &["Upper", "All_Upper"],
            ClassGroup::Baby => &["Baby", "All_Baby"],
            ClassGroup::Third => &["Third", "All_Third"],
            ClassGroup::ThirdUpper => &["Third_Upper", "All_Upper", "All_Third"],
        }
    }
}

/// The slots that get a verdict
const JUDGED: u32 = eqp::HEAD_TOP | eqp::HEAD_MID | eqp::HEAD_LOW | eqp::ARMOR | eqp::GARMENT | eqp::SHOES | eqp::ARMS;

/// A job's `Jobs` key in rAthena's item database and its class group (None: not mapped)
pub fn job_key(job: u16) -> Option<(&'static str, ClassGroup)> {
    use ClassGroup::*;
    const SECOND: [&str; 22] = [
        "Novice", "Swordman", "Mage", "Archer", "Acolyte", "Merchant", "Thief", "Knight", "Priest", "Wizard", "Blacksmith", "Hunter", "Assassin",
        "Knight", "Crusader", "Monk", "Sage", "Rogue", "Alchemist", "BardDancer", "BardDancer", "Crusader",
    ];
    // the third jobs by their second (4054 Rune Knight ... 4079 Shadow Chaser, transcendent from 4060 / 4073)
    const THIRD: [&str; 6] = ["Knight", "Wizard", "Hunter", "Priest", "Blacksmith", "Assassin"];
    const THIRD_B: [&str; 7] = ["Crusader", "Sage", "BardDancer", "BardDancer", "Monk", "Alchemist", "Rogue"];
    Some(match job {
        0..=21 => (SECOND[job as usize], Normal),
        23 => ("SuperNovice", Normal),
        24 => ("Gunslinger", Normal),
        25 => ("Ninja", Normal),
        4001..=4022 => (SECOND[(job - 4001) as usize], Upper),
        4023..=4044 => (SECOND[(job - 4023) as usize], Baby),
        4045 => ("SuperNovice", Baby),
        4046 => ("Taekwondo", Normal),
        4047 | 4048 => ("StarGladiator", Normal),
        4049 => ("SoulLinker", Normal),
        4054..=4059 => (THIRD[(job - 4054) as usize], Third),
        4060..=4065 => (THIRD[(job - 4060) as usize], ThirdUpper),
        4066..=4072 => (THIRD_B[(job - 4066) as usize], Third),
        4073..=4079 => (THIRD_B[(job - 4073) as usize], ThirdUpper),
        // the mounted thirds: Rune Knight (dragon), Royal Guard (gryphon), Ranger (warg), Mechanic (Mado)
        4080 => ("Knight", Third),
        4081 => ("Knight", ThirdUpper),
        4082 => ("Crusader", Third),
        4083 => ("Crusader", ThirdUpper),
        4084 => ("Hunter", Third),
        4085 => ("Hunter", ThirdUpper),
        4086 => ("Blacksmith", Third),
        4087 => ("Blacksmith", ThirdUpper),
        4190 => ("SuperNovice", Third),
        4211 | 4212 => ("KagerouOboro", Normal),
        4215 => ("Rebellion", Normal),
        4218 => ("Summoner", Normal),
        4239 => ("StarGladiator", Third),
        4240 => ("SoulLinker", Third),
        _ => return None,
    })
}

/// The jobs whose weapon is measured by MATK
pub fn magic_job(key: &str) -> bool {
    matches!(key, "Mage" | "Wizard" | "Sage" | "SoulLinker" | "Acolyte" | "Priest")
}

/// rAthena's reading of a `Jobs` / `Classes` list: empty allows all; else `All` first, a named key over it
fn allows(list: &[(String, bool)], keys: &[&str]) -> bool {
    if list.is_empty() {
        return true;
    }
    let mut ok = list.iter().find(|(k, _)| k == "All").is_some_and(|(_, v)| *v);
    for (k, v) in list {
        if keys.contains(&k.as_str()) {
            ok = *v;
        }
    }
    ok
}

/// Whether the job (and level) may wear the database's item; a gender rule is a no (the sex is not known here)
pub fn can_wear(e: &ItemDbEntry, job: u16, base_level: u16) -> bool {
    let Some((key, group)) = job_key(job) else {
        return false;
    };
    allows(&e.jobs, &[key])
        && allows(&e.classes, group.keys())
        && e.gender.is_none()
        && base_level >= e.equip_level_min
        && (e.equip_level_max == 0 || base_level <= e.equip_level_max)
}

/// The measure: [attack for the job, DEF, MDEF]
fn measure(card: &CardStats, magic: bool, weapon: bool) -> [i32; 3] {
    let attack = if !weapon {
        0
    } else if magic {
        card.bonuses.get(Stat::Matk) + card.refine_bonus as i32
    } else {
        card.bonuses.get(Stat::Atk)
    };
    [attack, card.bonuses.get(Stat::Def), card.bonuses.get(Stat::Mdef)]
}

/// Better when no number is lower and one is higher; worse the other way round; else none
pub fn judge(new: [i32; 3], old: [i32; 3]) -> Option<Verdict> {
    let up = new.iter().zip(&old).any(|(n, o)| n > o);
    let down = new.iter().zip(&old).any(|(n, o)| n < o);
    match (up, down) {
        (true, false) => Some(Verdict::Better),
        (false, true) => Some(Verdict::Worse),
        _ => None,
    }
}

/// `item` (the bag's, a shop's, storage's) against what `c` wears in its slot, for the job `job`
pub fn verdict(db: &ItemDb, c: &Character, job: u16, item: &Item) -> Option<Verdict> {
    if !item.is_equipment() || item.is_ammunition() || !item.is_identified || item.is_damaged || item.is_equipped() {
        return None;
    }
    let e = db.item(item.item_id)?;
    let loc = if item.location != 0 { item.location } else { e.locations };
    if loc == 0 || loc & !JUDGED != 0 || !can_wear(e, job, c.base_level) {
        return None;
    }
    let (key, _) = job_key(job)?;
    let magic = magic_job(key);
    let new = CardStats::of(Some(db), item);
    let worn = compare::replaced(c, loc, None);
    let mut old = [0; 3];
    for w in worn {
        let card = CardStats::of(Some(db), w);
        let wm = measure(&card, magic, db.item(w.item_id).is_some_and(|we| we.is_weapon()));
        for (o, m) in old.iter_mut().zip(wm) {
            *o += m;
        }
    }
    judge(measure(&new, magic, e.is_weapon()), old)
}

/// The verdicts already worked out, while the character's job, level and worn gear stay the same
#[derive(Default)]
pub struct UpgradeCache {
    key: u64,
    seen: HashMap<(u32, u8, [u32; 4], u32), Option<Verdict>>,
}

impl UpgradeCache {
    pub fn get(&mut self, db: &ItemDb, c: &Character, job: u16, item: &Item) -> Option<Verdict> {
        let mut h = DefaultHasher::new();
        (job, c.base_level).hash(&mut h);
        for w in c.inventory.all_items().iter().filter(|i| i.is_equipped()) {
            (w.index, w.item_id, w.wear_state, w.refining_level, w.slot).hash(&mut h);
        }
        let key = h.finish();
        if key != self.key {
            self.key = key;
            self.seen.clear();
        }
        // an equipment item's state that changes the answer: identified / broken / worn
        let state = u32::from(item.is_identified) | u32::from(item.is_damaged) << 1 | u32::from(item.is_equipped()) << 2;
        *self
            .seen
            .entry((item.item_id, item.refining_level, item.slot, item.location << 3 | state))
            .or_insert_with(|| verdict(db, c, job, item))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    const ITEMS: &str = "Body:
  - Id: 1201
    Name: Knife
    Type: Weapon
    Attack: 17
    Slots: 3
    Locations:
      Right_Hand: true
    WeaponLevel: 1
    Jobs:
      All: true
      Novice: false
  - Id: 1202
    Name: Cutter
    Type: Weapon
    Attack: 30
    Locations:
      Right_Hand: true
    WeaponLevel: 1
    Jobs:
      Swordman: true
      Knight: true
  - Id: 1601
    Name: Rod
    Type: Weapon
    Attack: 15
    MagicAttack: 30
    Locations:
      Right_Hand: true
    WeaponLevel: 1
    Jobs:
      Mage: true
      Swordman: true
  - Id: 1116
    Name: Katana
    Type: Weapon
    Attack: 60
    Locations:
      Both_Hand: true
    WeaponLevel: 1
    Jobs:
      Swordman: true
  - Id: 2101
    Name: Guard
    Type: Armor
    Defense: 3
    Locations:
      Left_Hand: true
  - Id: 2301
    Name: Cotton Shirt
    Type: Armor
    Defense: 10
    Locations:
      Armor: true
  - Id: 2302
    Name: Cotton Shirt Plus
    Type: Armor
    Defense: 10
    Locations:
      Armor: true
    Script: |
      bonus bMdef,5;
  - Id: 2303
    Name: Thin Shirt
    Type: Armor
    Defense: 4
    Locations:
      Armor: true
  - Id: 2304
    Name: Glass Shirt
    Type: Armor
    Defense: 12
    Locations:
      Armor: true
    Script: |
      bonus bMdef,-2;
  - Id: 2305
    Name: Third Shirt
    Type: Armor
    Defense: 50
    Locations:
      Armor: true
    Classes:
      All_Third: true
  - Id: 2306
    Name: Heavy Shirt
    Type: Armor
    Defense: 50
    EquipLevelMin: 50
    Locations:
      Armor: true
  - Id: 2307
    Name: Lady Shirt
    Type: Armor
    Defense: 50
    Gender: Female
    Locations:
      Armor: true
  - Id: 2601
    Name: Ring
    Type: Armor
    Defense: 5
    Locations:
      Both_Accessory: true
  - Id: 2220
    Name: Hat
    Type: Armor
    Defense: 2
    Locations:
      Head_Top: true
  - Id: 4001
    Name: Andre Card
    Type: Card
    Script: |
      bonus bBaseAtk,20;
";
    const REFINE: &str = "Body:\n  - Group: Weapon\n    Levels:\n      - Level: 1\n        RefineLevels:\n          - Level: 1\n            Bonus: 200\n          - Level: 2\n            Bonus: 400\n";

    fn item(id: u32, index: u16, kind: ItemType, wear: u32) -> Item {
        let mut i = Item::from_tables(id, kind, &Default::default());
        i.index = index;
        i.wear_state = wear;
        i.is_identified = true;
        i
    }

    fn knight_with(worn: &[(u32, ItemType, u32)]) -> Character {
        let mut c = Character::new();
        c.base_level = 30;
        for (n, &(id, kind, wear)) in worn.iter().enumerate() {
            c.inventory.add_item(item(id, 100 + n as u16, kind, wear));
        }
        c
    }

    const KNIGHT: u16 = 7;

    #[test]
    fn a_stronger_weapon_is_better_a_weaker_one_worse() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let c = knight_with(&[(1201, ItemType::Weapon, eqp::HAND_R)]);
        assert_eq!(verdict(&db, &c, KNIGHT, &item(1202, 1, ItemType::Weapon, 0)), Some(Verdict::Better));
        // the worn knife +2 with an Andre card: 17 + 4 + 20 = 41 ATK beats the Cutter's 30
        let mut c = c;
        let worn = c.inventory.all_items().iter().position(|i| i.item_id == 1201).unwrap();
        let mut k = c.inventory.all_items()[worn].clone();
        k.refining_level = 2;
        k.slot = [4001, 0, 0, 0];
        c.inventory = Default::default();
        c.inventory.add_item(k);
        assert_eq!(verdict(&db, &c, KNIGHT, &item(1202, 1, ItemType::Weapon, 0)), Some(Verdict::Worse));
    }

    #[test]
    fn a_magic_job_goes_by_matk() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let c = knight_with(&[(1201, ItemType::Weapon, eqp::HAND_R)]);
        // a Mage: the rod's 30 MATK over the knife's 0
        assert_eq!(verdict(&db, &c, 2, &item(1601, 1, ItemType::Weapon, 0)), Some(Verdict::Better));
        // a Swordman: 15 ATK under 17
        assert_eq!(verdict(&db, &c, 1, &item(1601, 1, ItemType::Weapon, 0)), Some(Verdict::Worse));
    }

    #[test]
    fn a_two_handed_weapon_that_costs_the_shield_is_no_verdict() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let c = knight_with(&[(1201, ItemType::Weapon, eqp::HAND_R), (2101, ItemType::Armor, eqp::HAND_L)]);
        // +43 ATK but -3 DEF
        assert_eq!(verdict(&db, &c, 1, &item(1116, 1, ItemType::Weapon, 0)), None);
        let c = knight_with(&[(1201, ItemType::Weapon, eqp::HAND_R)]);
        assert_eq!(verdict(&db, &c, 1, &item(1116, 1, ItemType::Weapon, 0)), Some(Verdict::Better));
    }

    #[test]
    fn armour_by_def_and_mdef() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let c = knight_with(&[(2301, ItemType::Armor, eqp::ARMOR)]);
        let shirt = |id| item(id, 1, ItemType::Armor, 0);
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2302)), Some(Verdict::Better), "same DEF, more MDEF");
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2303)), Some(Verdict::Worse));
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2304)), None, "more DEF, less MDEF");
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2301)), None, "the same");
        // an empty slot: anything with a number is better
        let bare = knight_with(&[]);
        assert_eq!(verdict(&db, &bare, KNIGHT, &item(2220, 1, ItemType::Armor, 0)), Some(Verdict::Better));
    }

    #[test]
    fn only_what_the_character_can_wear_and_never_accessories() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let c = knight_with(&[(2301, ItemType::Armor, eqp::ARMOR)]);
        let shirt = |id| item(id, 1, ItemType::Armor, 0);
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2305)), None, "third classes only");
        assert_eq!(verdict(&db, &c, 4054, &shirt(2305)), Some(Verdict::Better), "a Rune Knight may");
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2306)), None, "level 50");
        assert_eq!(verdict(&db, &c, KNIGHT, &shirt(2307)), None, "a gender rule");
        assert_eq!(verdict(&db, &c, 0, &item(1201, 1, ItemType::Weapon, 0)), None, "All but Novice");
        assert_eq!(verdict(&db, &c, KNIGHT, &item(1201, 1, ItemType::Weapon, 0)), Some(Verdict::Better));
        assert_eq!(verdict(&db, &c, 2, &item(1202, 1, ItemType::Weapon, 0)), None, "not a Mage's");
        assert_eq!(verdict(&db, &c, KNIGHT, &item(2601, 1, ItemType::Armor, 0)), None, "an accessory");
        let mut unknown = item(1202, 1, ItemType::Weapon, 0);
        unknown.is_identified = false;
        assert_eq!(verdict(&db, &c, KNIGHT, &unknown), None);
        assert_eq!(verdict(&db, &c, 4300, &item(1201, 1, ItemType::Weapon, 0)), None, "an unmapped job");
    }

    #[test]
    fn jobs_map_to_their_keys() {
        assert_eq!(job_key(4008), Some(("Knight", ClassGroup::Upper)));
        assert_eq!(job_key(4030), Some(("Knight", ClassGroup::Baby)));
        assert_eq!(job_key(4063), Some(("Priest", ClassGroup::ThirdUpper)));
        assert_eq!(job_key(4068), Some(("BardDancer", ClassGroup::Third)));
        assert_eq!(job_key(20), Some(("BardDancer", ClassGroup::Normal)));
        assert_eq!(job_key(2), Some(("Mage", ClassGroup::Normal)));
        assert_eq!(job_key(22), None, "Wedding");
    }

    #[test]
    fn the_cache_forgets_when_the_worn_gear_changes() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let mut cache = UpgradeCache::default();
        let mut c = knight_with(&[(2303, ItemType::Armor, eqp::ARMOR)]);
        let shirt = item(2301, 1, ItemType::Armor, 0);
        assert_eq!(cache.get(&db, &c, KNIGHT, &shirt), Some(Verdict::Better));
        c.inventory = Default::default();
        c.inventory.add_item(item(2304, 100, ItemType::Armor, eqp::ARMOR));
        assert_eq!(cache.get(&db, &c, KNIGHT, &shirt), None);
    }
}
