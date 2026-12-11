//! pB2 (TODO 28): a description for the items whose English text is missing or only "..." (about 12,000 of the
//! translation's 31,000 entries; the First Aid Kit quest item 7671 among them). Built from what the client knows:
//! the bundled server's item database (`nostalre_game::item_db`, read from the app's `server/db` on every host) for
//! the kind, weight, prices, slots, else the client's own item type.
//!
//! dx (d57o; playtest: "some of the items say special effect or just some generic description"): what an item does is
//! its script in words, every bonus rAthena has ([`nostalre_game::bonus_text`]), never "Has a special effect". Where
//! kRO's own description exists it stays the main text, and an **Effects** section under it adds the lines it does
//! not already say (PlayRO's wings, items whose kRO text is vague); an item without one gets a generated description
//! (kind, effects, slot, weight, price, set). PlayRO's own items (the Kafra Porter Office's bells) have hand-written
//! descriptions.
use nostalre_game::bonus_text::{self, DbNames, Names};
use nostalre_game::data_table::DataTable;
use nostalre_game::item::ItemType;
use nostalre_game::item_db::{ItemDb, ItemDbEntry, eqp};

/// The game's names for the bonus text: the client's English skill and item names, else the server's databases
pub struct GameNames<'a>(pub &'a DataTable);

impl Names for GameNames<'_> {
    fn skill(&self, key: &str) -> Option<String> {
        let own = self.0.skill_name.as_ref().map(|t| t.display_name_or_internal(key)).filter(|n| *n != key && !n.is_empty());
        own.map(str::to_string).or_else(|| DbNames.skill(key))
    }
    fn item(&self, key: &str) -> Option<String> {
        if let Ok(id) = key.parse::<u32>() {
            let n = self.0.item_name_for(id, true);
            if !n.starts_with("Item #") {
                return Some(n);
            }
        }
        DbNames.item(key)
    }
    fn monster(&self, key: &str) -> Option<String> {
        DbNames.monster(key)
    }
}

/// PlayRO's own items: hand-written text in place of kRO's (which is wrong for them) or none, and whether the
/// script's lines follow (a bell's script is a call into PlayRO's NPC script, nothing to read)
fn playro_text(item_id: u32) -> Option<(&'static [&'static str], bool)> {
    Some(match item_id {
        // pk: the Kafra Porter Office's bells (npc/custom/playro/kafra_porter.txt)
        23648 => (
            &[
                "A Kafra bell from the Kafra Porter Office.",
                "Ring it anywhere and a Kafra opens your storage for you.",
                "",
                "Never used up. It will not ring while a monster is after you, or on PvP, War of Emperium and battleground maps.",
                "While it is in your bag the menu's Storage and Bank tiles open your storage and the bank.",
                "",
                "Earned at the Kafra Porter Office in Prontera (169, 192).",
            ],
            false,
        ),
        23647 => (
            &[
                "A porter's bell from the Kafra Porter Office.",
                "Ring it and a porter carries the junk you marked in your bag to town, sells it at the shop price and brings the zeny back after the trip.",
                "",
                "Never used up. The porter leaves favourites and worn, refined or carded items alone.",
                "The menu's Porter tile and the Porter pill in Items send the porter too.",
                "",
                "Earned at the Kafra Porter Office in Prontera after the Kafra Storage Bell.",
            ],
            false,
        ),
        // ws: the Wing Smith's wings whose kRO text is only "..."
        20511 | 20502 | 20509 | 20516 | 20587 => (&["Wings forged by the Wing Smith in Prontera (167, 192)."], true),
        _ => return None,
    })
}

/// Whether `lines` (the client's description) says nothing: no lines, or only "...", rules and the weight line
pub fn says_nothing(lines: &[String]) -> bool {
    !lines.iter().any(|l| {
        let l = strip_codes(l);
        let l = l.trim();
        !(l.is_empty()
            || l.chars().all(|c| c == '.' || c == '_' || c == '-' || c == '…')
            || l.starts_with("Weight")
            || l.starts_with("Class"))
    })
}


/// The description to show: kRO's own lines with an "Effects" section for what they do not say; else (when they say
/// nothing) a generated one; PlayRO's own items their hand-written text
pub fn description_lines(data: &DataTable, item_id: u32, identified: bool, kind: ItemType) -> Vec<String> {
    let names = GameNames(data);
    let db = ItemDb::get().and_then(|d| d.item(item_id));
    if identified && let Some((text, effects)) = playro_text(item_id) {
        let mut out: Vec<String> = text.iter().map(|l| l.to_string()).collect();
        if effects {
            out.extend(generate(db, kind, &names).into_iter().skip(1));
        } else if let Some(e) = db {
            out.push(String::new());
            out.push(format!("Weight: {}", weight(e.weight)));
        }
        return separators_as_gaps(out);
    }
    let own = data.item_description.as_ref().and_then(|t| t.get(item_id, identified)).map(|l| l.to_vec()).unwrap_or_default();
    if !says_nothing(&own) {
        let mut out = separators_as_gaps(own);
        if identified && let Some(e) = db {
            let extra = new_lines(&out, &bonus_text::lines(&e.script, &names));
            if !extra.is_empty() {
                out.push(String::new());
                out.push(EFFECTS.to_string());
                out.extend(extra);
            }
        }
        return out;
    }
    if !identified {
        // an unidentified item says only what it is
        return separators_as_gaps(vec![format!("{}.", kind_line(kind_of_type(kind), "", 0)), "Not yet identified.".into()]);
    }
    let made = generate(db, kind, &names);
    separators_as_gaps(if made.is_empty() { own } else { made })
}

/// The heading of the generated lines under a description
pub const EFFECTS: &str = "Effects:";

/// `lines` less those kRO's text already says: every number of the line in the text, and most of its words that
/// name something ("Increases physical damage against Demi-Human race monsters by 20%" is said by "Increases physical
/// damage inflicted on Demihuman monsters by 20%"; "STR +2" by "Str + 2")
fn new_lines(own: &[String], lines: &[String]) -> Vec<String> {
    let text = strip_codes(&own.join(" ")).to_lowercase();
    let joined: String = text.chars().filter(|c| c.is_alphanumeric()).collect();
    let numbers = |s: &str| -> Vec<String> {
        s.split(|c: char| !(c.is_ascii_digit() || c == '.')).map(|n| n.trim_matches('.')).filter(|n| !n.is_empty()).map(str::to_string).collect()
    };
    let have = numbers(&text);
    const STOP: [&str; 42] = [
        "increases", "reduces", "decreases", "damage", "physical", "against", "monsters", "monster", "race", "property",
        "the", "and", "with", "when", "chance", "taken", "from", "attacks", "attack", "per", "refine", "refines", "higher",
        "lower", "below", "for", "your", "you", "inflict", "target", "cast", "enables", "every", "size", "restores",
        "grants", "contains", "random", "item", "items", "casts", "level",
    ];
    let said = |l: &String| {
        let l = l.to_lowercase();
        let nums = numbers(&l);
        if !nums.iter().all(|n| have.contains(n)) {
            return false;
        }
        let words: Vec<String> = l
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .map(|w| w.replace('-', ""))
            .filter(|w| w.len() >= 3 && !STOP.contains(&w.as_str()) && !w.chars().all(|c| c.is_ascii_digit()))
            .collect();
        if words.is_empty() {
            return !nums.is_empty();
        }
        let hits = words.iter().filter(|w| joined.contains(w.as_str())).count();
        hits * 2 >= words.len() && hits > 0
    };
    // "Effect: ..." (a call into a script of its own) says less than kRO's text
    lines.iter().filter(|l| !l.starts_with("Effect:") && !said(l)).cloned().collect()
}

/// ux (audit X1): kRO's separator line, a lone "_" (colour codes around it), drew as an underscore: an empty line
/// (a gap) instead; two gaps in a row are one, and none leads or trails
pub fn separators_as_gaps(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    for l in lines {
        let bare = strip_codes(&l);
        let bare = bare.trim();
        let gap = bare.is_empty() || bare.chars().all(|c| c == '_');
        if gap {
            if out.last().is_some_and(|p| !p.is_empty()) {
                out.push(String::new());
            }
        } else {
            out.push(l);
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

fn strip_codes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '^' && i + 7 <= b.len() && b[i + 1..i + 7].iter().all(|c| c.is_ascii_hexdigit()) {
            i += 7;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// The generated lines: what the item does (a usable one's script read plainly), then its facts. `name_of`: an
/// item's name (for what a box holds); `db_name`: the server's name, when the client's is missing

/// The generated description: what the item is, what it does (its script in words, under "Effects:"), then its
/// facts (attack or defence, slots, level, weight, price, the set it belongs to)
pub fn generate(e: Option<&ItemDbEntry>, kind: ItemType, names: &dyn Names) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(e) = e else {
        // no server database: the kind is all the client knows
        lines.push(format!("{}.", kind_line(kind_of_type(kind), "", 0)));
        return lines;
    };
    let kind_name = if e.kind.is_empty() { kind_of_type(kind) } else { e.kind.as_str() };
    lines.push(format!("{}.", kind_line(kind_name, &e.sub_type, e.locations)));
    let effects = bonus_text::lines(&e.script, names);
    if !effects.is_empty() {
        lines.push(String::new());
        lines.push(EFFECTS.to_string());
        lines.extend(effects);
    }
    lines.push(String::new());
    match kind_name {
        "Weapon" => {
            let mut s = format!("ATK {}", e.attack);
            if e.magic_attack > 0 {
                s.push_str(&format!(" · MATK {}", e.magic_attack));
            }
            if e.weapon_level > 0 {
                s.push_str(&format!(" · Weapon Lv {}", e.weapon_level));
            }
            lines.push(s);
        }
        "Armor" | "ShadowGear" => {
            let mut s = format!("{} · DEF {}", eqp::label(e.locations), e.defense);
            if e.magic_attack > 0 {
                s.push_str(&format!(" · MATK {}", e.magic_attack));
            }
            lines.push(s);
        }
        _ => {}
    }
    if e.slots > 0 {
        lines.push(format!("Slots: {}", e.slots));
    }
    if e.equip_level_min > 1 {
        lines.push(format!("Required level: {}", e.equip_level_min));
    }
    lines.push(format!("Weight: {}", weight(e.weight)));
    if e.buy > 0 || e.sell > 0 {
        lines.push(format!("Price: {} z · sells for {} z", thousands(e.buy.max(e.sell * 2)), thousands(e.sell_price())));
    }
    if let Some(set) = set_line(e.id) {
        lines.push(set);
    }
    lines
}

/// "Part of the Morrigane set (4 pieces)." once the sets are read
fn set_line(item_id: u32) -> Option<String> {
    let index = nostalre_game::item_sets::SetIndex::get()?;
    if !index.has_sets(item_id) {
        return None;
    }
    let sets = index.sets_of(item_id, &[], |id| ItemDb::get().and_then(|d| d.item(id)).map(|e| e.name.clone()).unwrap_or_default(), &bonus_text::NoNames);
    let names: Vec<String> = sets
        .iter()
        .map(|s| if s.name.is_empty() { format!("a set of {}", s.pieces.len()) } else { format!("the {} set ({} pieces)", s.name, s.pieces.len()) })
        .collect();
    (!names.is_empty()).then(|| format!("Part of {}.", names.join(", ")))
}

fn weight(w: u32) -> String {
    if w % 10 == 0 { (w / 10).to_string() } else { format!("{}.{}", w / 10, w % 10) }
}

fn thousands(n: u32) -> String {
    crate::helper::format::format_thousands(i64::from(n))
}

fn kind_of_type(kind: ItemType) -> &'static str {
    match kind {
        ItemType::Healing => "Healing",
        ItemType::Usable | ItemType::DelayConsume | ItemType::Cash => "Usable",
        ItemType::Weapon => "Weapon",
        ItemType::Armor => "Armor",
        ItemType::Card => "Card",
        ItemType::PetEgg => "PetEgg",
        ItemType::PetArmor => "PetArmor",
        ItemType::Ammo => "Ammo",
        ItemType::ShadowGear => "ShadowGear",
        _ => "Etc",
    }
}

fn kind_line(kind: &str, sub: &str, locations: u32) -> String {
    match kind {
        "Healing" => "A restorative item".into(),
        "Usable" | "DelayConsume" | "Cash" => "A usable item".into(),
        "Weapon" if !sub.is_empty() => format!("A weapon ({})", spaced(sub).to_lowercase()),
        "Weapon" => "A weapon".into(),
        "Armor" if locations != 0 => format!("A piece of equipment ({})", eqp::label(locations).to_lowercase()),
        "Armor" => "A piece of equipment".into(),
        "ShadowGear" => "Shadow equipment".into(),
        "Card" => "A card, compounded into a slot of equipment".into(),
        "PetEgg" => "A pet egg".into(),
        "PetArmor" => "Pet equipment".into(),
        "Ammo" => "Ammunition".into(),
        _ => "A miscellaneous item: crafting material, quest item or loot".into(),
    }
}

/// "TwoHandSword" → "Two Hand Sword", "Increase_Agi" → "Increase Agi"
fn spaced(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        out.push(c);
    }
    out.trim().to_string()
}

/// "SC_INCREASEAGI" / "AL_TELEPORT" / "IG_FirstAid" → a name a player reads
#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::item_db::parse_items;

    #[test]
    fn a_lone_underscore_line_is_a_gap() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            separators_as_gaps(l(&["A wing.", "^000088_^000000", "", "Weight: 5", "_"])),
            l(&["A wing.", "", "Weight: 5"])
        );
        assert_eq!(separators_as_gaps(l(&["_", "Fluff"])), l(&["Fluff"]));
    }

    const DB: &str = "Body:
  - Id: 519
    AegisName: Milk
    Name: Milk
    Type: Healing
    Buy: 25
    Weight: 30
    Flags:
      BuyingStore: true
    Script: |
      itemheal rand(27,37),0;
  - Id: 12110
    AegisName: First_Aid_Kit
    Name: First Aid Kit
    Type: Usable
    Buy: 10000
    Weight: 200
    Flags:
      BuyingStore: true
      Container: true
    Script: |
      getgroupitem(IG_FirstAid);
      getgroupitem(IG_FirstAid);
      getgroupitem(IG_FirstAid);
      getgroupitem(IG_FirstAid);
      getgroupitem(IG_FirstAid);
  - Id: 7671
    AegisName: First_Aid_Kit_
    Name: First Aid Kit
    Type: Etc
    Weight: 10
  - Id: 645
    AegisName: Center_Potion
    Name: Concentration Potion
    Type: Usable
    Buy: 800
    Weight: 100
    Script: |
      sc_start SC_ASPDPOTION0,1800000,0;
  - Id: 506
    AegisName: Green_Potion
    Name: Green Potion
    Type: Healing
    Buy: 40
    Weight: 70
    Script: |
      sc_end SC_POISON;
      sc_end SC_SILENCE;
";

    fn read(id: u32) -> Vec<String> {
        let items = parse_items(DB);
        let e = items.iter().find(|e| e.id == id);
        generate(e, ItemType::Etc, &bonus_text::NoNames)
    }

    #[test]
    fn milk_reads_as_a_heal() {
        let l = read(519);
        assert_eq!(l[0], "A restorative item.");
        assert_eq!(&l[2..4], ["Effects:", "Restores 27-37 HP"]);
        assert!(l.contains(&"Weight: 3".to_string()), "{l:?}");
        assert!(l.contains(&"Price: 25 z · sells for 12 z".to_string()), "{l:?}");
    }

    #[test]
    fn the_first_aid_kits_read_sensibly() {
        let l = read(12110);
        assert_eq!(l[0], "A usable item.");
        assert_eq!(l[3], "Contains a random item (FirstAid)");
        assert!(l.contains(&"Weight: 20".to_string()));
        let q = read(7671);
        assert!(q[0].starts_with("A miscellaneous item"), "{q:?}");
        assert!(q.contains(&"Weight: 1".to_string()));
        assert!(!q.contains(&EFFECTS.to_string()));
    }

    #[test]
    fn buffs_and_cures_are_named() {
        assert_eq!(read(645)[3], "Grants Attack speed up (Concentration) for 30 min");
        let g = read(506);
        assert_eq!(&g[3..5], ["Cures Poison", "Cures Silence"]);
    }

    #[test]
    fn only_dots_say_nothing() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(says_nothing(&l(&["..."])));
        assert!(says_nothing(&l(&[])));
        assert!(says_nothing(&l(&["...", "^FFFFFF_^000000", "Weight:^009900 1^000000"])));
        assert!(!says_nothing(&l(&["Pasteurized and bottled cow milk.", "Weight: 3"])));
    }

    #[test]
    fn equipment_without_text_gets_its_bonuses_not_a_special_effect() {
        let db = "Body:\n  - Id: 20511\n    AegisName: C_Blue_Fairy_Wing\n    Name: Blue Wings of Fairy\n    Type: Armor\n    Locations:\n      Costume_Garment: true\n    Script: |\n      bonus bAgi,1;\n      bonus2 bAddRace,RC_Demon,5;\n      autobonus \"{ bonus bAspdRate,10; }\",10,5000;\n";
        let items = parse_items(db);
        let l = generate(items.first(), ItemType::Armor, &bonus_text::NoNames);
        assert_eq!(l[0], "A piece of equipment (costume).");
        assert_eq!(&l[2..6], [
            "Effects:",
            "AGI +1",
            "Increases physical damage against Demon race monsters by 5%",
            "1% chance on physical attacks: ASPD +10% for 5 s"
        ]);
        assert!(!l.iter().any(|x| x.to_lowercase().contains("special effect")), "{l:?}");
    }

    #[test]
    fn kros_text_stays_and_effects_add_only_what_it_does_not_say() {
        let own = vec!["A ring of a holy priest.".to_string(), "INT + 2".to_string(), "Weight: 10".to_string()];
        let lines = vec!["INT +2".to_string(), "Increases healing of Heal by 10%".to_string()];
        assert_eq!(new_lines(&own, &lines), vec!["Increases healing of Heal by 10%"]);
    }

    #[test]
    fn playros_bells_have_their_own_words() {
        let (storage, effects) = playro_text(23648).unwrap();
        assert!(!effects);
        assert!(storage.iter().any(|l| l.contains("opens your storage")));
        let (porter, _) = playro_text(23647).unwrap();
        assert!(porter.iter().any(|l| l.contains("junk")));
        // kRO's text for 23647 ("a wanderer appears... selling or buying things") is not PlayRO's porter
        assert!(!porter.iter().any(|l| l.contains("wanderer")));
    }
}

#[cfg(test)]
mod survey {
    use nostalre_game::data_table::DataTable;
    use nostalre_game::data_table::item_description_table::ItemDescriptionTable;
    use nostalre_game::item::ItemType;

    /// dx: the descriptions of every item the server knows, against the client's English text. With
    /// NOSTALRE_ITEM_DB_DIR (the server's `db`, import/ beside re/) and NOSTALRE_ITEM_DESC (idnum2itemdesctable.txt)
    /// set; prints the numbers (`--nocapture`)
    #[test]
    fn dx_survey() {
        let Ok(_) = std::env::var("NOSTALRE_ITEM_DB_DIR") else { return };
        let Ok(desc) = std::env::var("NOSTALRE_ITEM_DESC") else { return };
        let table = nostalre_formats::lua_table::parse_item_description_table(&std::fs::read(desc).unwrap());
        let mut data = DataTable::default();
        data.item_description = Some(ItemDescriptionTable::from_entries(table.clone(), Default::default()));
        let db = loop {
            if let Some(db) = nostalre_game::item_db::ItemDb::get() {
                break db;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let (mut n, mut kro, mut made, mut special, mut gained, mut made_effects, mut scripted, mut leftover) = (0, 0, 0, 0, 0, 0, 0, 0);
        for e in db.all() {
            n += 1;
            let kind = match e.kind.as_str() {
                "Weapon" => ItemType::Weapon,
                "Armor" => ItemType::Armor,
                "Card" => ItemType::Card,
                _ => ItemType::Etc,
            };
            let lines = super::description_lines(&data, e.id, true, kind);
            if std::env::var("DX_SHOW").is_ok_and(|v| v.split(',').any(|x| x == e.id.to_string())) {
                println!("--- {} {}\n{}", e.id, e.name, lines.join("\n"));
            }
            let own = table.get(&e.id).cloned().unwrap_or_default();
            if super::says_nothing(&own) {
                made += 1;
                if lines.iter().any(|l| l == super::EFFECTS) {
                    made_effects += 1;
                }
            } else {
                kro += 1;
                if lines.iter().any(|l| l == super::EFFECTS) {
                    gained += 1;
                    if std::env::var("DX_GAINED").is_ok() && gained % 250 == 0 {
                        println!("+++ {} {}: {:?} || {:?}", e.id, e.name, own.join(" / "), lines.iter().skip_while(|l| *l != super::EFFECTS).collect::<Vec<_>>());
                    }
                }
            }
            // ours, not kRO's own words ("A potion that has a special effect.")
            let own_text = own.join(" ").to_lowercase();
            if lines.iter().any(|l| l.to_lowercase().contains("special effect") && !own_text.contains(&l.to_lowercase())) {
                special += 1;
                println!("special: {} {}", e.id, e.name);
            }
            if !e.script.trim().is_empty() {
                scripted += 1;
                leftover += nostalre_game::bonus_text::leftovers(&e.script).len();
            }
        }
        println!(
            "SURVEY items {n}: kRO text {kro} (with an Effects section {gained}), generated {made} (with effects {made_effects}); \
             'special effect' anywhere {special}; scripts {scripted}, statements not read {leftover}"
        );
        assert_eq!(special, 0);
    }
}
