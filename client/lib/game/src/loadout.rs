//! mH-3: gear loadouts: up to five named sets of what is worn (every slot, ammunition included), saved from what
//! the character wears and put on again with one press, each piece found in the bag (the same refine and cards
//! first, else the same item). Kept with the character: the host stores them in the save's database (cloud save
//! carries them; client loadout hooks), a desktop build in a file keyed by the character's id.
use crate::inventory::InventoryData;
use crate::item::Item;
use serde::{Deserialize, Serialize};

pub const SETS: usize = 5;
/// A set's name: at most this many characters
pub const NAME_MAX: usize = 24;

/// One worn item: what it is (its refine and cards) and where it was worn (the wear bits)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub item_id: u32,
    #[serde(default)]
    pub refine: u8,
    #[serde(default)]
    pub cards: [u32; 4],
    pub location: u32,
    /// The name as shown when it was saved (the missing-piece report)
    #[serde(default)]
    pub name: String,
}

impl Piece {
    fn of(item: &Item) -> Self {
        Self {
            item_id: item.item_id,
            refine: item.refining_level,
            cards: item.slot,
            location: item.wear_state,
            name: item.name.clone(),
        }
    }

    /// The same item exactly: id, refine and cards
    fn exact(&self, item: &Item) -> bool {
        item.item_id == self.item_id && item.refining_level == self.refine && item.slot == self.cards
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loadout {
    pub name: String,
    pub pieces: Vec<Piece>,
    /// le (d57): the hotbar page (0-based) shown when the set was saved, turned to again when it is put on; None in
    /// a set saved before (mH's sets: the page is left as it is). Left out of the JSON when None, and an older
    /// client reading a newer save ignores the key
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotbar_page: Option<u8>,
}

impl Loadout {
    /// "6 pieces" / "6 pieces · hotbar 2"
    pub fn summary(&self) -> String {
        match self.hotbar_page {
            Some(p) => format!("{} pieces · hotbar {}", self.pieces.len(), p + 1),
            None => format!("{} pieces", self.pieces.len()),
        }
    }
}

/// The five sets (None: empty)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loadouts {
    pub sets: Vec<Option<Loadout>>,
    /// The character they belong to (0: none loaded yet)
    #[serde(skip)]
    pub char_id: u32,
}

/// What putting a set on takes: the equip requests (inventory index, location), what is already worn, what the
/// bag lacks
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub equips: Vec<(u16, u32)>,
    pub worn: usize,
    pub missing: Vec<Piece>,
}

/// The default name of set `slot` (0-based)
pub fn default_name(slot: usize) -> String {
    format!("Set {}", slot + 1)
}

impl Loadouts {
    pub fn get(&self, slot: usize) -> Option<&Loadout> {
        self.sets.get(slot).and_then(Option::as_ref)
    }

    fn slot_mut(&mut self, slot: usize) -> &mut Option<Loadout> {
        if self.sets.len() < SETS {
            self.sets.resize(SETS, None);
        }
        &mut self.sets[slot.min(SETS - 1)]
    }

    /// What is worn now becomes set `slot` (its name kept, or the default), with the hotbar page shown now;
    /// false when nothing is worn
    pub fn save(&mut self, slot: usize, inv: &InventoryData, hotbar_page: Option<u8>) -> bool {
        let pieces = capture(inv);
        if pieces.is_empty() {
            return false;
        }
        let set = self.slot_mut(slot);
        let name = set.as_ref().map_or_else(|| default_name(slot), |s| s.name.clone());
        *set = Some(Loadout { name, pieces, hotbar_page });
        true
    }

    pub fn rename(&mut self, slot: usize, name: &str) -> bool {
        let name: String = name.trim().chars().take(NAME_MAX).collect();
        match self.slot_mut(slot) {
            Some(set) => {
                set.name = if name.is_empty() { default_name(slot) } else { name };
                true
            }
            None => false,
        }
    }

    pub fn clear(&mut self, slot: usize) -> bool {
        self.slot_mut(slot).take().is_some()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str, char_id: u32) -> Self {
        let mut l: Loadouts = serde_json::from_str(text).unwrap_or_default();
        l.sets.resize(SETS, None);
        l.char_id = char_id;
        l
    }
}

/// What is worn now, slot by slot (costumes and ammunition too)
pub fn capture(inv: &InventoryData) -> Vec<Piece> {
    inv.all_items().iter().filter(|i| i.is_equipped()).map(Piece::of).collect()
}

impl Loadout {
    /// What putting this set on takes, given the bag as it is
    pub fn plan(&self, inv: &InventoryData) -> Plan {
        let mut plan = Plan::default();
        let mut taken: Vec<u16> = Vec::new();
        // the weapon before the shield (a two-handed weapon takes both hands), the rest after
        let mut pieces: Vec<&Piece> = self.pieces.iter().collect();
        pieces.sort_by_key(|p| if p.location & 2 != 0 { 0 } else { 1 });
        for piece in pieces {
            let items = inv.all_items();
            // already worn there: the same item on the same slots
            if items.iter().any(|i| i.wear_state & piece.location != 0 && i.item_id == piece.item_id && i.wear_state == piece.location) {
                plan.worn += 1;
                continue;
            }
            let free = |i: &&Item| !i.is_equipped() && i.count > 0 && !taken.contains(&i.index) && i.is_identified;
            let found = items
                .iter()
                .filter(free)
                .find(|i| piece.exact(i))
                .or_else(|| items.iter().filter(free).find(|i| i.item_id == piece.item_id));
            match found {
                Some(item) => {
                    let location = match item.equip_location() & piece.location {
                        0 => piece.location,
                        l => l,
                    };
                    if !item.item_type.is_stackable() {
                        taken.push(item.index);
                    }
                    plan.equips.push((item.index, location));
                }
                None => plan.missing.push(piece.clone()),
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    fn item(index: u16, item_id: u32, item_type: ItemType, location: u32, wear: u32, refine: u8) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type,
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: refine,
            slot: [0; 4],
            location,
            wear_state: wear,
            name: format!("item {item_id}"),
            resource_name: None,
        }
    }

    #[test]
    fn save_then_put_on_from_the_bag() {
        let mut inv = InventoryData::default();
        inv.add_item(item(2, 1201, ItemType::Weapon, 2, 2, 7));
        inv.add_item(item(3, 2101, ItemType::Armor, 32, 32, 0));
        inv.add_item(item(4, 2601, ItemType::Armor, 136, 128, 0));
        let mut ammo = item(5, 1750, ItemType::Ammo, 32768, 32768, 0);
        ammo.count = 200;
        inv.add_item(ammo);
        let mut sets = Loadouts::default();
        assert!(sets.save(0, &inv, None));
        let set = sets.get(0).unwrap();
        assert_eq!(set.name, "Set 1");
        assert_eq!(set.pieces.len(), 4);
        // all worn: nothing to do
        let plan = set.plan(&inv);
        assert_eq!((plan.worn, plan.equips.len(), plan.missing.len()), (4, 0, 0));
        // everything taken off; a +0 Knife beside the +7 one: the +7 is picked
        let mut bag = InventoryData::default();
        bag.add_item(item(9, 1201, ItemType::Weapon, 2, 0, 0));
        bag.add_item(item(2, 1201, ItemType::Weapon, 2, 0, 7));
        bag.add_item(item(4, 2601, ItemType::Armor, 136, 0, 0));
        let mut ammo = item(5, 1750, ItemType::Ammo, 32768, 0, 0);
        ammo.count = 50;
        bag.add_item(ammo);
        let plan = set.plan(&bag);
        assert_eq!(plan.equips, vec![(2, 2), (4, 128), (5, 32768)]);
        assert_eq!(plan.missing.len(), 1);
        assert_eq!(plan.missing[0].item_id, 2101);
    }

    #[test]
    fn only_the_same_item_stands_in() {
        let mut inv = InventoryData::default();
        inv.add_item(item(2, 1201, ItemType::Weapon, 2, 2, 7));
        let mut sets = Loadouts::default();
        sets.save(1, &inv, None);
        let mut bag = InventoryData::default();
        bag.add_item(item(3, 1201, ItemType::Weapon, 2, 0, 0));
        assert_eq!(sets.get(1).unwrap().plan(&bag).equips, vec![(3, 2)]);
        let mut other = InventoryData::default();
        other.add_item(item(3, 1202, ItemType::Weapon, 2, 0, 0));
        assert_eq!(sets.get(1).unwrap().plan(&other).missing.len(), 1);
    }

    /// le: a set keeps the hotbar page it was saved on; mH's sets (no page in their JSON) still read, page None,
    /// and are written back without one
    #[test]
    fn the_hotbar_page_goes_with_the_set_and_old_sets_still_read() {
        let mut inv = InventoryData::default();
        inv.add_item(item(2, 1201, ItemType::Weapon, 2, 2, 0));
        let mut sets = Loadouts::default();
        assert!(sets.save(0, &inv, Some(2)));
        let json = sets.to_json();
        assert!(json.contains("\"hotbar_page\":2"), "{json}");
        let back = Loadouts::from_json(&json, 7);
        assert_eq!(back.get(0).unwrap().hotbar_page, Some(2));
        assert_eq!(back.get(0).unwrap().summary(), "1 pieces · hotbar 3");
        // an mH save (build/mH/loadouts-mH-d.txt's shape)
        let mh = r#"{"sets":[{"name":"Set 1","pieces":[{"item_id":1201,"refine":0,"cards":[0,0,0,0],"location":2,"name":"Knife"}]},null,null,null,null]}"#;
        let old = Loadouts::from_json(mh, 7);
        assert_eq!(old.get(0).unwrap().pieces.len(), 1);
        assert_eq!(old.get(0).unwrap().hotbar_page, None);
        assert!(!old.to_json().contains("hotbar_page"));
        // and what this writes, read as mH's struct read it (no field for the page: ignored)
        #[derive(serde::Deserialize)]
        struct MhLoadout {
            name: String,
            pieces: Vec<Piece>,
        }
        #[derive(serde::Deserialize)]
        struct MhSets {
            sets: Vec<Option<MhLoadout>>,
        }
        let read: MhSets = serde_json::from_str(&json).unwrap();
        let first = read.sets[0].as_ref().unwrap();
        assert_eq!((first.name.as_str(), first.pieces.len()), ("Set 1", 1));
    }

    #[test]
    fn names_and_json_round_trip() {
        let mut inv = InventoryData::default();
        inv.add_item(item(2, 1201, ItemType::Weapon, 2, 2, 0));
        let mut sets = Loadouts::default();
        assert!(!sets.rename(2, "PvM"), "an empty set has no name to change");
        sets.save(2, &inv, None);
        assert!(sets.rename(2, "  Bow hunting with a very long name indeed  "));
        assert_eq!(sets.get(2).unwrap().name.chars().count(), NAME_MAX);
        sets.rename(2, "");
        assert_eq!(sets.get(2).unwrap().name, "Set 3");
        sets.rename(2, "PvM");
        let back = Loadouts::from_json(&sets.to_json(), 7);
        assert_eq!(back.sets.len(), SETS);
        assert_eq!(back.get(2).unwrap().name, "PvM");
        assert_eq!(back.char_id, 7);
        assert!(Loadouts::from_json("not json", 7).get(0).is_none());
        let mut back = back;
        assert!(back.clear(2));
        assert!(back.get(2).is_none());
        // nothing worn: nothing saved
        assert!(!back.save(0, &InventoryData::default(), None));
    }
}
