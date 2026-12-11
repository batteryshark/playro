//! st (d57l, ITEM-CONVENTIONS-SWEEP proposal 7): equipment sets. rAthena's item combos (`db/re/item_combos.yml`,
//! then `db/import/item_combos.yml`, read once by the card album's [`crate::journal::cards::Combos`]) looked up by
//! item: which sets an item is a piece of, which pieces are worn, and the set's bonus script in words
//! ([`bonus_lines`]). Card sets are the same combos (a card counts as worn while it sits in worn equipment), so the
//! item sheet of a card lists its card sets the way the album does.

use crate::bonus_text::Names;
use crate::item_db::ItemDb;
use crate::journal::cards::{CardSet, Combos};
use std::collections::HashMap;
use std::sync::OnceLock;

/// One piece of a set
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetPiece {
    /// None: the piece's AegisName is not in the item database
    pub item_id: Option<u32>,
    pub name: String,
    pub worn: bool,
}

/// One set an item belongs to, as worn now
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSet {
    /// "Morrigane", or "" when the pieces share no name
    pub name: String,
    pub pieces: Vec<SetPiece>,
    /// The bonus in words, one line a bonus ([`bonus_lines`])
    pub bonus: Vec<String>,
    /// Every piece is a card
    pub cards: bool,
}

impl ItemSet {
    pub fn worn(&self) -> usize {
        self.pieces.iter().filter(|p| p.worn).count()
    }

    pub fn complete(&self) -> bool {
        self.worn() == self.pieces.len()
    }

    /// "Morrigane set 2/4", "Card set 1/2", "Set of 2 · 1/2"
    pub fn title(&self) -> String {
        let (w, n) = (self.worn(), self.pieces.len());
        match (self.name.is_empty(), self.cards) {
            (false, _) => format!("{} set {w}/{n}", self.name),
            (true, true) => format!("Card set {w}/{n}"),
            (true, false) => format!("Set of {n} · {w}/{n}"),
        }
    }
}

/// The combos by item: built once both the combos and the item database are read
pub struct SetIndex {
    /// Each combo: its pieces (the item ids, None for an unknown AegisName, with that name), its script
    combos: Vec<(Vec<(Option<u32>, String)>, String)>,
    by_item: HashMap<u32, Vec<usize>>,
}

static INDEX: OnceLock<SetIndex> = OnceLock::new();

impl SetIndex {
    /// None until both files are read (each on a thread of its own, started by the first ask)
    pub fn get() -> Option<&'static SetIndex> {
        if let Some(i) = INDEX.get() {
            return Some(i);
        }
        let (combos, db) = (Combos::get(), ItemDb::get());
        let (combos, db) = (combos?, db?);
        Some(INDEX.get_or_init(|| SetIndex::build(&combos.all, db)))
    }

    pub fn build(combos: &[CardSet], db: &ItemDb) -> SetIndex {
        let ids: HashMap<&str, u32> = db.all().map(|e| (e.aegis.as_str(), e.id)).collect();
        SetIndex::build_with(combos, |a| ids.get(a).copied())
    }

    pub fn build_with(combos: &[CardSet], id_of: impl Fn(&str) -> Option<u32>) -> SetIndex {
        let mut out = SetIndex { combos: Vec::new(), by_item: HashMap::new() };
        for c in combos.iter().filter(|c| c.pieces.len() > 1) {
            let pieces: Vec<(Option<u32>, String)> = c.pieces.iter().map(|a| (id_of(a), a.clone())).collect();
            let k = out.combos.len();
            for id in pieces.iter().filter_map(|p| p.0) {
                let v = out.by_item.entry(id).or_default();
                if !v.contains(&k) {
                    v.push(k);
                }
            }
            out.combos.push((pieces, c.script.clone()));
        }
        out
    }

    pub fn has_sets(&self, item_id: u32) -> bool {
        self.by_item.contains_key(&item_id)
    }

    /// The sets `item_id` is a piece of, with `worn` (item ids worn, cards in worn equipment among them; an id
    /// twice when worn twice) lighting their pieces. A combo's alternatives (rAthena lists the same bonus for
    /// other versions of the pieces) show once, the one with the most worn. `name_of`: an item's name; `names`: the
    /// skills', items' and monsters' names for the bonus text
    pub fn sets_of(&self, item_id: u32, worn: &[u32], name_of: impl Fn(u32) -> String, names: &dyn Names) -> Vec<ItemSet> {
        let Some(ks) = self.by_item.get(&item_id) else {
            return Vec::new();
        };
        let mut out: Vec<(String, ItemSet)> = Vec::new();
        for &k in ks {
            let (pieces, script) = &self.combos[k];
            let mut left: HashMap<u32, usize> = HashMap::new();
            for &w in worn {
                *left.entry(w).or_default() += 1;
            }
            let pieces: Vec<SetPiece> = pieces
                .iter()
                .map(|(id, aegis)| {
                    let worn = id.is_some_and(|id| {
                        left.get_mut(&id).is_some_and(|n| {
                            let had = *n > 0;
                            *n = n.saturating_sub(1);
                            had
                        })
                    });
                    let name = id.map(&name_of).filter(|n| !n.is_empty()).unwrap_or_else(|| aegis.replace('_', " "));
                    SetPiece { item_id: *id, name, worn }
                })
                .collect();
            let cards = self.combos[k].0.iter().all(|(_, a)| a.ends_with("_Card"));
            let set = ItemSet { name: set_name(&pieces), pieces, bonus: bonus_lines_with(script, names), cards };
            match out.iter_mut().find(|(s, o)| s == script && o.pieces.len() == set.pieces.len()) {
                Some((_, o)) if set.worn() > o.worn() => *o = set,
                Some(_) => {}
                None => out.push((script.clone(), set)),
            }
        }
        out.into_iter().map(|(_, s)| s).collect()
    }
}

/// What counts as worn for the sets: the worn equipment and the cards in it
pub fn worn_ids<'a>(items: impl IntoIterator<Item = &'a crate::item::Item>) -> Vec<u32> {
    let mut out = Vec::new();
    for i in items.into_iter().filter(|i| i.is_equipped() && !i.is_ammunition()) {
        out.push(i.item_id);
        if i.producer_char_id().is_none() {
            out.extend(i.slot.iter().copied().filter(|&c| c != 0 && c != 0xFFFF && c < 0xFF00));
        }
    }
    out
}

/// The words the pieces' names start with ("Morrigane's Manteau", "Morrigane's Belt" → "Morrigane"); "" when none
pub fn set_name(pieces: &[SetPiece]) -> String {
    let names: Vec<Vec<&str>> = pieces.iter().map(|p| p.name.split_whitespace().collect()).collect();
    let Some(first) = names.first() else {
        return String::new();
    };
    let mut n = 0;
    while n < first.len() && names.iter().all(|w| w.len() > n + 1 && w[n].eq_ignore_ascii_case(first[n])) {
        n += 1;
    }
    let mut name = first[..n].join(" ");
    for s in ["'s", "’s"] {
        if let Some(t) = name.strip_suffix(s) {
            name = t.to_string();
        }
    }
    let name = name.trim_end_matches([' ', '-', ':', '(', '[']).to_string();
    // a word like "of" or a lone letter names nothing
    if name.chars().filter(|c| c.is_alphanumeric()).count() < 3 { String::new() } else { name }
}

// --- a combo's script in words ---

/// A combo's (or an item's) bonus script in words (dx: [`crate::bonus_text`], every bonus rAthena has; was st's
/// own reader with a "Special effect" line for what it did not know)
pub fn bonus_lines(script: &str) -> Vec<String> {
    crate::bonus_text::lines(script, &crate::bonus_text::NoNames)
}

/// [`bonus_lines`] with the game's names of skills, items and monsters
pub fn bonus_lines_with(script: &str, names: &dyn Names) -> Vec<String> {
    crate::bonus_text::lines(script, names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::cards::parse_combos;

    const COMBOS: &str = r#"Body:
  - Combos:
      - Combo:
          - Morrigane's_Manteau    # 2519
          - Morrigane's_Belt    # 2650
          - Morrigane's_Pendant    # 2651
          - Morrigane's_Helm    # 5127
      - Combo:
          - Morrigane's_Manteau    # 2519
          - Morrigane's_Belt_    # 2900
          - Morrigane's_Pendant_    # 2901
          - Morrigane's_Helm_S    # 19044
    Script: |
      bonus bStr,2;
      bonus bLuk,9;
      bonus bCritical,13;
      bonus bBaseAtk,18;
      bonus bFlee2,13;
  - Combos:
      - Combo:
          - Morrigane's_Manteau    # 2519
          - Robe_Of_Vituperation    # 15147
    Script: |
      .@r = getequiprefinerycnt(EQI_ARMOR);
      bonus2 bIgnoreDefRaceRate,RC_DemiHuman,15;
      bonus bLuk,3+.@r;
      bonus bCritical,10+.@r;
  - Combos:
      - Combo:
          - Mantis_Card
          - Kukre_Card
    Script: |
      bonus bStr,3;
"#;

    fn ids(a: &str) -> Option<u32> {
        Some(match a {
            "Morrigane's_Manteau" => 2519,
            "Morrigane's_Belt" => 2650,
            "Morrigane's_Pendant" => 2651,
            "Morrigane's_Helm" => 5127,
            "Morrigane's_Belt_" => 2900,
            "Morrigane's_Pendant_" => 2901,
            "Morrigane's_Helm_S" => 19044,
            "Robe_Of_Vituperation" => 15147,
            "Mantis_Card" => 4140,
            "Kukre_Card" => 4107,
            _ => return None,
        })
    }

    fn name(id: u32) -> String {
        match id {
            2519 => "Morrigane's Manteau",
            2650 | 2900 => "Morrigane's Belt",
            2651 | 2901 => "Morrigane's Pendant",
            5127 | 19044 => "Morrigane's Helm",
            15147 => "Robe of Vituperation",
            4140 => "Mantis Card",
            4107 => "Kukre Card",
            _ => "",
        }
        .to_string()
    }

    #[test]
    fn an_items_sets_light_the_worn_pieces() {
        let idx = SetIndex::build_with(&parse_combos(COMBOS), ids);
        assert!(idx.has_sets(2650));
        assert!(!idx.has_sets(1201));
        // the belt alone: Morrigane set 0/4 (the alternative with the same bonus shows once)
        let sets = idx.sets_of(2650, &[], name, &crate::bonus_text::NoNames);
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].title(), "Morrigane set 0/4");
        assert_eq!(sets[0].bonus, vec!["STR +2", "LUK +9", "CRIT +13", "ATK +18", "Perfect dodge +13"]);
        // the manteau worn with the belt: 2/4; its other set (with the robe) 1/2
        let sets = idx.sets_of(2519, &[2519, 2650], name, &crate::bonus_text::NoNames);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].title(), "Morrigane set 2/4");
        assert!(sets[0].pieces[0].worn && sets[0].pieces[1].worn && !sets[0].pieces[2].worn);
        assert_eq!(sets[1].title(), "Set of 2 · 1/2");
        assert_eq!(
            sets[1].bonus,
            vec!["Ignores 15% of the DEF of Demi-Human race monsters", "LUK +3, +1 per refine of the armor", "CRIT +10, +1 per refine of the armor"]
        );
        // the alternative pieces (Belt_, Pendant_, Helm_S) worn: that version is the one shown, complete
        let sets = idx.sets_of(2519, &[2519, 2900, 2901, 19044], name, &crate::bonus_text::NoNames);
        assert!(sets[0].complete());
        assert_eq!(sets[0].pieces[1].item_id, Some(2900));
        // card sets: a card counts while it sits in worn equipment
        let sets = idx.sets_of(4140, &[2301, 4140], name, &crate::bonus_text::NoNames);
        assert_eq!(sets[0].title(), "Card set 1/2");
        assert!(sets[0].cards);
    }

    #[test]
    fn a_piece_worn_once_lights_one_place() {
        let combos = parse_combos(
            "Body:\n  - Combos:\n      - Combo:\n          - Ring\n          - Ring\n    Script: |\n      bonus bDex,1;\n",
        );
        let idx = SetIndex::build_with(&combos, |a| (a == "Ring").then_some(2601));
        assert_eq!(idx.sets_of(2601, &[2601], |_| "Ring".into(), &crate::bonus_text::NoNames)[0].worn(), 1);
        assert!(idx.sets_of(2601, &[2601, 2601], |_| "Ring".into(), &crate::bonus_text::NoNames)[0].complete());
    }

    #[test]
    fn set_names_are_the_shared_words() {
        let p = |n: &str| SetPiece { item_id: None, name: n.into(), worn: false };
        assert_eq!(set_name(&[p("Morrigane's Manteau"), p("Morrigane's Belt")]), "Morrigane");
        assert_eq!(set_name(&[p("Odin's Blessing"), p("Shinobi's Sash")]), "");
        assert_eq!(set_name(&[p("Vidar's Boots"), p("Vidar's Cape"), p("Vidar's Shield")]), "Vidar");
        // the whole of one name is not a shared prefix
        assert_eq!(set_name(&[p("Sword"), p("Sword Guard")]), "");
    }

    #[test]
    fn bonus_scripts_read_in_words() {
        // dx: the reader is bonus_text's (its own tests cover the bonuses); nothing is "Special effect" any more
        assert_eq!(bonus_lines("bonus bStr,2; bonus bMaxHPrate,10;"), vec!["STR +2", "Max HP +10%"]);
        assert_eq!(bonus_lines("if (getrefine()>8) bonus bDex,2;"), vec!["Refine +9 or higher: DEX +2"]);
        assert!(!bonus_lines("bonus bLuk,1; setfoo 1,2; bonus4 bWeird,1,2,3,4;").iter().any(|l| l == "Special effect"));
    }

    #[test]
    fn the_bundled_combos_read_whole_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(dir) = here.ancestors().map(|p| p.join("upstream/server/db")).find(|p| p.join("re/item_combos.yml").exists()) else {
            return;
        };
        let combos = parse_combos(&std::fs::read_to_string(dir.join("re/item_combos.yml")).unwrap());
        let db = ItemDb::load(&dir).expect("db");
        let idx = SetIndex::build(&combos, &db);
        let name = |id: u32| db.item(id).map(|e| e.name.clone()).unwrap_or_default();
        // Morrigane's Belt (2650)
        let sets = idx.sets_of(2650, &[2650, 2519], name, &crate::bonus_text::NoNames);
        assert!(sets.iter().any(|s| s.title() == "Morrigane set 2/4"), "{:?}", sets.iter().map(ItemSet::title).collect::<Vec<_>>());
        // dx: every combo's script reads in words, none as "Special effect"
        for (_, s) in &idx.combos {
            assert!(!bonus_lines(s).iter().any(|l| l == "Special effect"), "{s}");
        }
    }
}
