//! nm (d57l, proposal 3): "New" marks on the bag's items. A stack is new when it came into the bag since the player
//! last looked: picked up, bought, given by an NPC, traded. Not new:
//!
//! - what the player moves in from the Kafra storage or the cart (the storage or the cart window is open);
//! - a top-up of a stack the bag already had (a 31st Red Potion, a 6th Jellopy): only a stack the bag did not have.
//!
//! A mark clears when the item is looked at: the Items cursor (or a tap) moves onto it, or Items is left after
//! showing it (its tab was open), or the piece is worn. Kept per character in config.json (`new_items`, a new key)
//! as the items' keys (item id, refine and cards: what tells two Knives apart), so they survive a relog.
use crate::item::Item;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// An item's key: "1201", or "1201+4:4001,0,0,0" for a refined or carded one
pub fn key(item: &Item) -> String {
    if item.refining_level == 0 && item.slot == [0; 4] {
        item.item_id.to_string()
    } else {
        let [a, b, c, d] = item.slot;
        format!("{}+{}:{a},{b},{c},{d}", item.item_id, item.refining_level)
    }
}

/// Whether an item the server put in the bag is new: a stack the bag did not have (`had_stack`), not moved in by
/// the player from the storage or the cart
pub fn arrives_new(had_stack: bool, storage_open: bool, cart_open: bool) -> bool {
    !had_stack && !storage_open && !cart_open
}

/// The new items' keys
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NewItems(BTreeSet<String>);

impl NewItems {
    pub fn from_keys(keys: impl IntoIterator<Item = String>) -> Self {
        Self(keys.into_iter().collect())
    }

    pub fn keys(&self) -> Vec<String> {
        self.0.iter().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A bag item (not worn, still there) marked new
    pub fn is_new(&self, item: &Item) -> bool {
        !self.0.is_empty() && !item.is_equipped() && item.count > 0 && self.0.contains(&key(item))
    }

    pub fn mark(&mut self, item: &Item) -> bool {
        self.0.insert(key(item))
    }

    pub fn clear(&mut self, item: &Item) -> bool {
        !self.0.is_empty() && self.0.remove(&key(item))
    }

    /// Clears these keys; true when one was marked
    pub fn clear_keys<'a>(&mut self, keys: impl IntoIterator<Item = &'a String>) -> bool {
        let mut changed = false;
        for k in keys {
            changed |= self.0.remove(k);
        }
        changed
    }

    /// How many of `items` are new
    pub fn count<'a>(&self, items: impl IntoIterator<Item = &'a Item>) -> usize {
        if self.0.is_empty() {
            return 0;
        }
        items.into_iter().filter(|i| self.is_new(i)).count()
    }

    /// Forgets the keys no bag item (not worn) has any more; true when one went
    pub fn prune(&mut self, bag: &[Item]) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let held: BTreeSet<String> = bag.iter().filter(|i| i.count > 0 && !i.is_equipped()).map(key).collect();
        let before = self.0.len();
        self.0.retain(|k| held.contains(k));
        self.0.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    fn item(id: u32, index: u16, count: i16) -> Item {
        let mut i = Item::from_tables(id, ItemType::Etc, &Default::default());
        i.index = index;
        i.count = count;
        i
    }

    #[test]
    fn a_new_stack_is_new_a_top_up_or_a_move_from_storage_is_not() {
        assert!(arrives_new(false, false, false));
        assert!(!arrives_new(true, false, false), "a top-up");
        assert!(!arrives_new(false, true, false), "taken from the storage");
        assert!(!arrives_new(false, false, true), "taken from the cart");
    }

    #[test]
    fn marks_count_clear_and_prune() {
        let mut n = NewItems::default();
        let jellopy = item(909, 2, 3);
        let mut knife = item(1201, 3, 1);
        knife.refining_level = 4;
        knife.slot = [4001, 0, 0, 0];
        assert_eq!(key(&knife), "1201+4:4001,0,0,0");
        assert_eq!(key(&jellopy), "909");
        n.mark(&jellopy);
        n.mark(&knife);
        let plain_knife = item(1201, 4, 1);
        let bag = vec![jellopy.clone(), knife.clone(), plain_knife.clone()];
        assert!(n.is_new(&knife) && !n.is_new(&plain_knife), "the +4 carded one only");
        assert_eq!(n.count(&bag), 2);
        // worn: not new
        let mut worn = knife.clone();
        worn.wear_state = 2;
        assert!(!n.is_new(&worn));
        assert!(n.clear(&jellopy));
        assert_eq!(n.count(&bag), 1);
        // the knife sold: forgotten
        assert!(n.prune(&[plain_knife]));
        assert!(n.is_empty());
    }

    #[test]
    fn kept_as_a_plain_list_of_keys() {
        let mut n = NewItems::from_keys(["909".to_string(), "1201+4:4001,0,0,0".to_string()]);
        let json = serde_json::to_string(&n).unwrap();
        assert_eq!(json, r#"["1201+4:4001,0,0,0","909"]"#);
        let back: NewItems = serde_json::from_str(&json).unwrap();
        assert_eq!(back, n.clone());
        assert!(n.clear_keys(&["909".to_string()]));
        assert!(!NewItems::default().clear_keys(&["909".to_string()]));
    }
}
