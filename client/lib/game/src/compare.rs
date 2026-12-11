//! d26 (TODO 14): gear comparison. Two halves:
//!
//! - the cards (part a): what an item gives, from the server's item database (item_db.rs) and its plain script
//!   bonuses (item_bonus.rs), its refine and its cards, next to what is worn in the slot it would take;
//! - the character's totals before and after (part b): the embedded map server equips the item on its own copy
//!   of the character's state for one status calculation (rAthena's status_calc_pc), then puts everything back,
//!   sending nothing (ios/servers/map_compare.cpp). The client asks through the host's hook (`CompareHook`), at
//!   most one request at a time, and keeps the answers for the items being looked at (`CompareState`).

use crate::character::Character;
use crate::item::Item;
use crate::item_bonus::{self, Bonuses, Stat};
use crate::item_db::{ItemDb, ItemDbEntry, eqp};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// One hypothetical equip: the item as it is (refine, cards), where it is (the inventory's index, the client's
/// numbering; -1 for an item that is not in the bag: a shop's, storage's, a cart's, a trade's) and the slot asked
/// for (0: where the game would put it)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompareSpec {
    pub item_id: u32,
    pub refine: u8,
    pub cards: [u32; 4],
    pub inv_index: i32,
    pub req_pos: u32,
}

impl CompareSpec {
    pub fn of(item: &Item, in_bag: bool, req_pos: u32) -> Self {
        Self {
            item_id: item.item_id,
            refine: item.refining_level,
            cards: item.slot,
            inv_index: if in_bag { item.index as i32 } else { -1 },
            req_pos,
        }
    }
}

/// The totals the status window shows (the server's `clif_updatestatus` values)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatusTotals {
    pub atk1: i32,
    pub atk2: i32,
    pub matk1: i32,
    pub matk2: i32,
    pub def1: i32,
    pub def2: i32,
    pub mdef1: i32,
    pub mdef2: i32,
    pub hit: i32,
    pub flee1: i32,
    pub flee2: i32,
    pub cri: i32,
    /// `amotion`: ASPD is 200 − amotion / 10
    pub amotion: i32,
    pub max_hp: i32,
    pub max_sp: i32,
    /// STR to LUK with their bonuses
    pub stats: [i32; 6],
}

impl StatusTotals {
    /// The character's as the client has them
    pub fn of(c: &Character) -> Self {
        Self {
            atk1: c.atk1,
            atk2: c.atk2,
            matk1: c.matk1,
            matk2: c.matk2,
            def1: c.def1,
            def2: c.def2,
            mdef1: c.mdef1,
            mdef2: c.mdef2,
            hit: c.hit,
            flee1: c.flee1,
            flee2: c.flee2,
            cri: c.critical,
            amotion: c.aspd,
            max_hp: c.max_hp as i32,
            max_sp: c.max_sp as i32,
            stats: [
                c.str as i32 + c.str_bonus as i32,
                c.agi as i32 + c.agi_bonus as i32,
                c.vit as i32 + c.vit_bonus as i32,
                c.int as i32 + c.int_bonus as i32,
                c.dex as i32 + c.dex_bonus as i32,
                c.luk as i32 + c.luk_bonus as i32,
            ],
        }
    }

    pub fn aspd(&self) -> i32 {
        (200.0 - self.amotion as f32 / 10.0).max(0.0).floor() as i32
    }

    /// The card's rows: (label, value)
    pub fn rows(&self) -> [(&'static str, i32); 16] {
        let s = self.stats;
        [
            ("ATK", self.atk1 + self.atk2),
            ("MATK", self.matk1 + self.matk2),
            ("DEF", self.def1 + self.def2),
            ("MDEF", self.mdef1 + self.mdef2),
            ("HIT", self.hit),
            ("FLEE", self.flee1),
            ("CRIT", self.cri),
            ("ASPD", self.aspd()),
            ("Max HP", self.max_hp),
            ("Max SP", self.max_sp),
            ("STR", s[0]),
            ("AGI", s[1]),
            ("VIT", s[2]),
            ("INT", s[3]),
            ("DEX", s[4]),
            // LUK last; perfect dodge stays out (rarely moves)
            ("LUK", s[5]),
        ]
    }
}

/// Why the character cannot wear it (bits of `CompareResult::why`)
pub mod why {
    pub const LEVEL: u32 = 1;
    pub const GENDER: u32 = 2;
    pub const JOB: u32 = 4;
    pub const OTHER: u32 = 8;
}

/// The server's answer
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompareResult {
    /// 0 done; 1 no character; 2 not equipment; 3 no room in the bag for the look; 4 unknown item
    pub status: i32,
    /// The slots it would take (`EQP_*`)
    pub pos: u32,
    pub equip_ok: bool,
    pub why: u32,
    /// The item ids it would take off
    pub replaced: [u32; 4],
    pub before: StatusTotals,
    pub after: StatusTotals,
}

/// The host's way to the map server: `submit` hands it a request and returns its ticket; `poll` the answer
/// once the server's thread has worked it out
#[derive(Clone, Copy)]
pub struct CompareHook {
    pub submit: fn(&CompareSpec) -> u32,
    pub poll: fn(u32) -> Option<CompareResult>,
}

/// What the screens asked for this frame and what the server answered (kept while the item is looked at)
#[derive(Default)]
pub struct CompareState {
    /// The specs the screens draw this frame (asked in this order)
    pub wanted: Vec<CompareSpec>,
    results: HashMap<CompareSpec, (u64, CompareResult)>,
    pending: Option<(CompareSpec, u64, u32)>,
}

impl CompareState {
    /// A screen draws this item's comparison this frame: its answer if the server gave one for the character as
    /// it is now
    pub fn want(&mut self, spec: CompareSpec, now: u64) -> Option<CompareResult> {
        if !self.wanted.contains(&spec) {
            self.wanted.push(spec);
        }
        self.results.get(&spec).filter(|(f, _)| *f == now).map(|(_, r)| *r)
    }

    /// Once a frame (after the screens drew): sends the next wanted spec without an answer, takes the answer of
    /// the one sent, forgets the specs nobody looks at any more
    pub fn tick(&mut self, hook: Option<CompareHook>, now: u64) {
        let wanted = std::mem::take(&mut self.wanted);
        let Some(hook) = hook else { return };
        if let Some((spec, f, ticket)) = self.pending {
            if let Some(r) = (hook.poll)(ticket) {
                tracing::info!("compare: after {:?}", r.after.rows());
                tracing::info!(
                    "compare: {} +{} -> status {} pos {:#x} equip_ok {} why {} ATK {}+{} -> {}+{}, MaxHP {} -> {}",
                    spec.item_id,
                    spec.refine,
                    r.status,
                    r.pos,
                    r.equip_ok,
                    r.why,
                    r.before.atk1,
                    r.before.atk2,
                    r.after.atk1,
                    r.after.atk2,
                    r.before.max_hp,
                    r.after.max_hp
                );
                self.results.insert(spec, (f, r));
                self.pending = None;
            } else {
                return;
            }
        }
        if !wanted.is_empty() {
            self.results.retain(|k, _| wanted.contains(k));
        }
        if let Some(spec) = wanted.iter().find(|s| self.results.get(s).is_none_or(|(f, _)| *f != now)) {
            let ticket = (hook.submit)(spec);
            tracing::info!("compare: asked for {} +{} cards {:?} (bag {}, pos {:#x}) ticket {ticket}", spec.item_id, spec.refine, spec.cards, spec.inv_index, spec.req_pos);
            self.pending = Some((*spec, now, ticket));
        }
    }
}

/// What the character is and wears now, as one number: an answer for another one is stale
pub fn fingerprint(c: &Character) -> u64 {
    let mut h = DefaultHasher::new();
    StatusTotals::of(c).rows().hash(&mut h);
    c.base_level.hash(&mut h);
    for item in c.inventory.all_items().iter().filter(|i| i.is_equipped()) {
        (item.index, item.item_id, item.wear_state, item.refining_level, item.slot).hash(&mut h);
    }
    h.finish()
}

/// One comparison card's numbers
#[derive(Debug, Clone, Default)]
pub struct CardStats {
    pub item_id: u32,
    pub refine: u8,
    /// Where it goes (`EQP_*`), the database's or the item's
    pub locations: u32,
    pub bonuses: Bonuses,
    /// ATK/DEF its refines add (already in `bonuses`)
    pub refine_bonus: u32,
    pub slots: u8,
    /// Tenths, as rAthena keeps it
    pub weight: u32,
    pub req_level: u16,
    pub req_level_max: u16,
    pub gender: Option<crate::item_db::Gender>,
    /// The item has no entry in the database (the cards then show only what the client knows)
    pub unknown: bool,
}

impl CardStats {
    pub fn of(db: Option<&ItemDb>, item: &Item) -> Self {
        let mut c = CardStats {
            item_id: item.item_id,
            refine: item.refining_level,
            locations: item.location,
            ..Default::default()
        };
        let Some(db) = db else {
            c.unknown = true;
            return c;
        };
        let Some(e) = db.item(item.item_id) else {
            c.unknown = true;
            return c;
        };
        if c.locations == 0 {
            c.locations = e.locations;
        }
        c.slots = e.slots;
        c.weight = e.weight;
        c.req_level = e.equip_level_min;
        c.req_level_max = e.equip_level_max;
        c.gender = e.gender;
        let mut b = Bonuses::default();
        add_base(&mut b, e);
        c.refine_bonus = db.refine_bonus(e, item.refining_level);
        if c.refine_bonus > 0 {
            b.add(if e.is_weapon() { Stat::Atk } else { Stat::Def }, c.refine_bonus as i32);
        }
        b.merge(&item_bonus::parse(&e.script));
        // the cards (forged and brewed items carry their maker there instead)
        if item.producer_char_id().is_none() {
            for &card in item.slot.iter().take(e.slots.max(1) as usize) {
                if card == 0 || card == 0xffff {
                    continue;
                }
                if let Some(ce) = db.item(card) {
                    b.merge(&item_bonus::parse(&ce.script));
                }
            }
        }
        b.stats.sort_by_key(|(s, _)| *s);
        c.bonuses = b;
        c
    }
}

fn add_base(b: &mut Bonuses, e: &ItemDbEntry) {
    if e.attack > 0 {
        b.add(Stat::Atk, e.attack as i32);
    }
    if e.magic_attack > 0 {
        b.add(Stat::Matk, e.magic_attack as i32);
    }
    if e.defense > 0 {
        b.add(Stat::Def, e.defense as i32);
    }
}

/// The worn items an item would take off, as the server places it (pc_equipitem): an accessory goes in the free
/// hand, else the right one; any other item off every slot it covers. `slot` picks one of the accessory slots.
pub fn replaced<'a>(c: &'a Character, locations: u32, slot: Option<u32>) -> Vec<&'a Item> {
    let worn: Vec<&Item> = c.inventory.all_items().iter().filter(|i| i.is_equipped()).collect();
    let at = |pos: u32| worn.iter().copied().find(|i| i.wear_state & pos != 0);
    let pos = if locations == eqp::ACC {
        slot.unwrap_or_else(|| if at(eqp::ACC_R).is_some() && at(eqp::ACC_L).is_none() { eqp::ACC_L } else { eqp::ACC_R })
    } else if locations == eqp::SHADOW_ACC_L | eqp::SHADOW_ACC_R {
        slot.unwrap_or(eqp::SHADOW_ACC_L)
    } else {
        locations
    };
    let mut out: Vec<&Item> = Vec::new();
    for i in worn {
        if i.wear_state & pos != 0 && !out.iter().any(|o| o.index == i.index) {
            out.push(i);
        }
    }
    out
}

/// The worn items to show beside an item: both accessories for an accessory, else what it would take off
pub fn shown_equipped<'a>(c: &'a Character, locations: u32) -> Vec<(u32, Option<&'a Item>)> {
    if locations == eqp::ACC {
        let worn: Vec<&Item> = c.inventory.all_items().iter().filter(|i| i.is_equipped()).collect();
        let at = |pos: u32| worn.iter().copied().find(|i| i.wear_state & pos != 0);
        return vec![(eqp::ACC_L, at(eqp::ACC_L)), (eqp::ACC_R, at(eqp::ACC_R))];
    }
    let r = replaced(c, locations, None);
    if r.is_empty() {
        vec![(locations, None)]
    } else {
        r.into_iter().map(|i| (i.wear_state, Some(i))).collect()
    }
}

/// The new card's differences from what it replaces (`others` summed), the rows both have or either has
pub fn deltas(new: &CardStats, others: &[&CardStats]) -> Vec<(Stat, i32, i32)> {
    let mut sum = Bonuses::default();
    for o in others {
        sum.merge(&o.bonuses);
    }
    let mut keys: Vec<Stat> = new.bonuses.stats.iter().map(|(s, _)| *s).collect();
    for (s, _) in &sum.stats {
        if !keys.contains(s) {
            keys.push(*s);
        }
    }
    keys.sort();
    keys.into_iter().map(|s| (s, new.bonuses.get(s), new.bonuses.get(s) - sum.get(s))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_db::ItemDb;
    use models::enums::item::ItemType;

    const ITEMS: &str = "Body:\n  - Id: 1201\n    Name: Knife\n    Type: Weapon\n    Weight: 400\n    Attack: 17\n    Slots: 3\n    Locations:\n      Right_Hand: true\n    WeaponLevel: 1\n    EquipLevelMin: 1\n  - Id: 1202\n    Name: Cutter\n    Type: Weapon\n    Attack: 30\n    Locations:\n      Right_Hand: true\n    WeaponLevel: 1\n    Script: |\n      bonus bStr,1;\n  - Id: 4001\n    Name: Andre Card\n    Type: Card\n    Script: |\n      bonus bBaseAtk,20;\n  - Id: 2626\n    Name: Rosary\n    Type: Armor\n    Locations:\n      Both_Accessory: true\n    Script: |\n      bonus bLuk,4;\n";
    const REFINE: &str = "Body:\n  - Group: Weapon\n    Levels:\n      - Level: 1\n        RefineLevels:\n          - Level: 1\n            Bonus: 200\n          - Level: 2\n            Bonus: 400\n";

    fn item(id: u32, index: u16, wear: u32) -> Item {
        let mut i = Item::from_tables(id, ItemType::Weapon, &Default::default());
        i.index = index;
        i.wear_state = wear;
        i
    }

    #[test]
    fn a_card_counts_refine_and_cards_and_the_deltas_compare_with_the_worn_one() {
        let db = ItemDb::from_text(ITEMS, REFINE);
        let mut knife = item(1201, 2, eqp::HAND_R);
        knife.refining_level = 2;
        knife.slot = [4001, 0, 0, 0];
        let k = CardStats::of(Some(&db), &knife);
        assert_eq!(k.bonuses.get(Stat::Atk), 17 + 4 + 20);
        assert_eq!(k.refine_bonus, 4);
        let cutter = CardStats::of(Some(&db), &item(1202, 3, 0));
        let d = deltas(&cutter, &[&k]);
        assert!(d.contains(&(Stat::Atk, 30, 30 - 41)));
        assert!(d.contains(&(Stat::Str, 1, 1)));
    }

    #[test]
    fn an_accessory_goes_in_the_free_hand_else_the_right() {
        let mut c = Character::new();
        c.inventory.add_item(item(2626, 5, eqp::ACC_R));
        let r = replaced(&c, eqp::ACC, None);
        assert!(r.is_empty(), "the left hand is free");
        c.inventory.add_item(item(2626, 6, eqp::ACC_L));
        let r = replaced(&c, eqp::ACC, None);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].index, 5);
        assert_eq!(shown_equipped(&c, eqp::ACC).len(), 2);
    }

    #[test]
    fn the_state_asks_once_and_keeps_the_answer_while_wanted() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static SUBMITS: AtomicU32 = AtomicU32::new(0);
        fn submit(_: &CompareSpec) -> u32 {
            SUBMITS.fetch_add(1, Ordering::SeqCst) + 1
        }
        fn poll(t: u32) -> Option<CompareResult> {
            Some(CompareResult { pos: t, ..Default::default() })
        }
        let hook = CompareHook { submit, poll };
        let mut s = CompareState::default();
        let spec = CompareSpec { item_id: 1, refine: 0, cards: [0; 4], inv_index: -1, req_pos: 0 };
        assert!(s.want(spec, 7).is_none());
        s.tick(Some(hook), 7);
        assert_eq!(SUBMITS.load(Ordering::SeqCst), 1);
        assert!(s.want(spec, 7).is_none());
        s.tick(Some(hook), 7);
        assert!(s.want(spec, 7).is_some());
        s.tick(Some(hook), 7);
        assert_eq!(SUBMITS.load(Ordering::SeqCst), 1, "kept, not asked again");
        // the character changed: asked again
        assert!(s.want(spec, 8).is_none());
        s.tick(Some(hook), 8);
        assert_eq!(SUBMITS.load(Ordering::SeqCst), 2);
    }
}
