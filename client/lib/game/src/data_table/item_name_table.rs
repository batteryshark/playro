use std::collections::HashMap;

use nostalre_formats::grf::GrfArchive;
use nostalre_formats::lua_table::{self, ItemInfo};

use crate::data_table::fill_missing;

/// fx3 (rv3 T14): a space before a name's bracketed count or note ("First Aid Box(5)", "Red Potion(Event)")
pub fn tidy_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 1);
    let mut prev: Option<char> = None;
    for c in name.chars() {
        if c == '(' && prev.is_some_and(|p| p.is_alphanumeric()) {
            out.push(' ');
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tidy_tests {
    #[test]
    fn a_count_in_a_name_gets_its_space() {
        assert_eq!(super::tidy_name("First Aid Box(5)"), "First Aid Box (5)");
        assert_eq!(super::tidy_name("Novice Potion (5)"), "Novice Potion (5)");
        assert_eq!(super::tidy_name("Apple"), "Apple");
    }
}

pub struct ItemNameTable {
    identified_entries: HashMap<u32, String>,
    unidentified_entries: HashMap<u32, String>,
}

const IDENTIFIED_PATH: &str = nostalre_resources::table::IDENTIFIED_ITEM_NAME;
const UNIDENTIFIED_PATH: &str = nostalre_resources::table::UNIDENTIFIED_ITEM_NAME;

impl ItemNameTable {
    pub fn from_entries(
        identified_entries: HashMap<u32, String>,
        unidentified_entries: HashMap<u32, String>,
    ) -> Self {
        Self {
            identified_entries,
            unidentified_entries,
        }
    }

    pub fn load(grf: &GrfArchive) -> Self {
        let identified_entries = grf
            .read_file(IDENTIFIED_PATH)
            .map(|data| lua_table::parse_item_name_table(&data))
            .unwrap_or_default();
        let unidentified_entries = grf
            .read_file(UNIDENTIFIED_PATH)
            .map(|data| lua_table::parse_item_name_table(&data))
            .unwrap_or_default();

        // fx3 (rv3 T14): "First Aid Box(5)" -> "First Aid Box (5)"
        let identified_entries: HashMap<u32, String> = identified_entries.into_iter().map(|(k, v)| (k, tidy_name(&v))).collect();
        let unidentified_entries: HashMap<u32, String> = unidentified_entries.into_iter().map(|(k, v)| (k, tidy_name(&v))).collect();
        tracing::info!(
            "Loaded item name tables from GRF: {} identified, {} unidentified",
            identified_entries.len(),
            unidentified_entries.len(),
        );
        if unidentified_entries.is_empty() {
            tracing::warn!(
                "{UNIDENTIFIED_PATH} is missing: unidentified items will show their real name"
            );
        }

        Self {
            identified_entries,
            unidentified_entries,
        }
    }

    /// Names for the items the text tables do not have (newer than them: the 32-bit ids)
    pub fn fill_from_item_info(&mut self, items: &HashMap<u32, ItemInfo>) {
        fill_missing(&mut self.identified_entries, items, |i| &i.identified_name);
        fill_missing(&mut self.unidentified_entries, items, |i| {
            &i.unidentified_name
        });
    }

    pub fn get_name(&self, item_id: u32) -> Option<&str> {
        self.identified_entries.get(&item_id).map(|s| s.as_str())
    }

    pub fn get_name_or_id(&self, item_id: u32) -> String {
        self.identified_entries
            .get(&item_id)
            .cloned()
            .unwrap_or_else(|| format!("Item #{item_id}"))
    }

    pub fn get_name_or_id_for(&self, item_id: u32, is_identified: bool) -> String {
        if is_identified {
            self.identified_entries
                .get(&item_id)
                .cloned()
                .unwrap_or_else(|| format!("Item #{item_id}"))
        } else {
            self.unidentified_entries
                .get(&item_id)
                .or_else(|| self.identified_entries.get(&item_id))
                .cloned()
                .unwrap_or_else(|| format!("Item #{item_id}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_info_fills_only_the_missing_names() {
        let mut table = ItemNameTable::from_entries(
            HashMap::from([(1201, "Knife".to_string())]),
            HashMap::new(),
        );
        let info = |name: &str| ItemInfo {
            identified_name: Some(name.to_string()),
            ..ItemInfo::default()
        };
        table.fill_from_item_info(&HashMap::from([
            (1201, info("나이프")),
            (600025, info("각성 풀포스")),
        ]));
        assert_eq!(table.get_name(1201), Some("Knife"));
        assert_eq!(table.get_name(600025), Some("각성 풀포스"));
    }

    fn make_table() -> ItemNameTable {
        let mut identified = HashMap::new();
        identified.insert(501, "Red Potion".to_string());
        identified.insert(1201, "Knife".to_string());
        let mut unidentified = HashMap::new();
        unidentified.insert(1201, "Unknown Weapon".to_string());
        ItemNameTable {
            identified_entries: identified,
            unidentified_entries: unidentified,
        }
    }

    #[test]
    fn get_name_returns_identified() {
        let table = make_table();
        assert_eq!(table.get_name(501), Some("Red Potion"));
        assert_eq!(table.get_name_or_id(501), "Red Potion");
        assert!(table.get_name(999).is_none());
        assert_eq!(table.get_name_or_id(999), "Item #999");
    }

    #[test]
    fn get_name_or_id_for_dispatches_by_identified() {
        let table = make_table();
        assert_eq!(table.get_name_or_id_for(1201, true), "Knife");
        assert_eq!(table.get_name_or_id_for(1201, false), "Unknown Weapon");
        assert_eq!(table.get_name_or_id_for(501, true), "Red Potion");
        assert_eq!(table.get_name_or_id_for(501, false), "Red Potion");
    }
}
