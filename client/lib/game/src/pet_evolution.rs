//! sx (d57m): pet evolution, as rAthena's `pet_evolution` (pet.cpp) does it: a pet may become another (pet_db.yml's
//! `Evolution`: the target monster and the items it takes) when it is Loyal (intimacy 910 and up), wears no
//! accessory, and the bag holds every item. The client asks with CZ_PET_EVOLUTION 0x09fb `len.W egg.L` (the target's
//! egg item) and hears ZC_PET_EVOLUTION_RESULT 0x09fc `result.L` (6 done; else why not).

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// rAthena's PET_INTIMATE_LOYAL
pub const LOYAL: i16 = 910;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evolution {
    /// The monster it becomes (AegisName)
    pub target: String,
    /// (item AegisName, amount)
    pub items: Vec<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetDef {
    pub mob: String,
    pub egg: String,
    pub evolutions: Vec<Evolution>,
}

#[derive(Debug, Default)]
pub struct PetDb {
    /// By monster AegisName, upper case
    pets: HashMap<String, PetDef>,
}

static DB: OnceLock<PetDb> = OnceLock::new();

impl PetDb {
    /// The server's `re/pet_db.yml` (and `import/` over it); empty without the db folder
    pub fn get() -> &'static PetDb {
        DB.get_or_init(|| crate::item_db::db_dir().map(|d| Self::load(&d)).unwrap_or_default())
    }

    pub fn load(dir: &Path) -> PetDb {
        let mut db = PetDb::default();
        for sub in ["re", "import"] {
            if let Ok(text) = std::fs::read_to_string(dir.join(sub).join("pet_db.yml")) {
                db.pets.extend(Self::parse(&text).pets);
            }
        }
        db
    }

    pub fn parse(text: &str) -> PetDb {
        let mut pets: Vec<PetDef> = Vec::new();
        let mut in_evolution = false;
        for line in text.lines() {
            let indent = line.len() - line.trim_start().len();
            let t = line.trim();
            if let Some(m) = line.strip_prefix("  - Mob: ") {
                pets.push(PetDef { mob: m.trim().to_uppercase(), ..Default::default() });
                in_evolution = false;
                continue;
            }
            let Some(cur) = pets.last_mut() else { continue };
            if indent == 4 {
                in_evolution = t == "Evolution:";
                if let Some(v) = t.strip_prefix("EggItem: ") {
                    cur.egg = v.trim().to_string();
                }
                continue;
            }
            if !in_evolution {
                continue;
            }
            if let Some(v) = t.strip_prefix("- Target: ") {
                cur.evolutions.push(Evolution { target: v.trim().to_uppercase(), items: Vec::new() });
            } else if let Some(v) = t.strip_prefix("- Item: ")
                && let Some(e) = cur.evolutions.last_mut()
            {
                e.items.push((v.trim().to_string(), 1));
            } else if let Some(v) = t.strip_prefix("Amount: ")
                && let Some(e) = cur.evolutions.last_mut()
                && let Some(item) = e.items.last_mut()
            {
                item.1 = v.trim().parse().unwrap_or(1);
            }
        }
        PetDb { pets: pets.into_iter().map(|p| (p.mob.clone(), p)).collect() }
    }

    pub fn pet(&self, mob_aegis: &str) -> Option<&PetDef> {
        self.pets.get(&mob_aegis.to_uppercase())
    }
}

/// Why the pet cannot evolve now (the first reason, in rAthena's order)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    NotLoyal,
    Accessory,
    Items,
}

impl Blocked {
    pub fn words(self) -> &'static str {
        match self {
            Blocked::NotLoyal => "Needs Loyal intimacy",
            Blocked::Accessory => "Take off its accessory first",
            Blocked::Items => "Items missing",
        }
    }
}

/// Whether the pet may evolve into `e`; `have` counts an item (AegisName) in the bag
pub fn check(e: &Evolution, intimacy: i16, accessory: bool, have: &dyn Fn(&str) -> u32) -> Option<Blocked> {
    if intimacy < LOYAL {
        Some(Blocked::NotLoyal)
    } else if accessory {
        Some(Blocked::Accessory)
    } else if e.items.iter().any(|(item, n)| have(item) < *n) {
        Some(Blocked::Items)
    } else {
        None
    }
}

/// ZC_PET_EVOLUTION_RESULT in words (rAthena's e_pet_evolution_result)
pub fn result_words(result: u32) -> (bool, &'static str) {
    match result {
        6 => (true, "Evolved"),
        1 => (false, "No pet out"),
        2 => (false, "Not a pet egg"),
        3 => (false, "No such evolution"),
        4 => (false, "Items missing"),
        5 => (false, "Needs Loyal intimacy, no accessory"),
        _ => (false, "Could not evolve"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YML: &str = r#"Body:
  - Mob: PORING
    TameItem: Unripe_Apple
    EggItem: Poring_Egg
    EquipItem: Backpack
    Script: >
      .@i = getpetinfo(PETINFO_INTIMATE);
    Evolution:
      - Target: MASTERING
        ItemRequirements:
          - Item: Leaf_Of_Yggdrasil
            Amount: 10
          - Item: Unripe_Apple
            Amount: 3
  - Mob: MASTERING
    EggItem: Mastering_Egg
  - Mob: FARMILIAR
    EggItem: Familiar_Egg
    Evolution:
      - Target: DRAINLIAR
        ItemRequirements:
          - Item: Red_Gemstone
      - Target: VAMPIRE_BAT
        ItemRequirements:
          - Item: Bat_Cage
            Amount: 2
"#;

    #[test]
    fn evolutions_read_and_check_as_the_server() {
        let db = PetDb::parse(YML);
        let p = db.pet("poring").unwrap();
        assert_eq!(p.egg, "Poring_Egg");
        let e = &p.evolutions[0];
        assert_eq!(e.target, "MASTERING");
        assert_eq!(e.items, vec![("Leaf_Of_Yggdrasil".to_string(), 10), ("Unripe_Apple".to_string(), 3)]);
        assert_eq!(db.pet("MASTERING").unwrap().egg, "Mastering_Egg");
        let f = db.pet("FARMILIAR").unwrap();
        assert_eq!(f.evolutions.len(), 2);
        assert_eq!(f.evolutions[0].items, vec![("Red_Gemstone".to_string(), 1)]);
        let bag = |item: &str| match item {
            "Leaf_Of_Yggdrasil" => 10,
            "Unripe_Apple" => 2,
            _ => 0,
        };
        assert_eq!(check(e, 500, false, &bag), Some(Blocked::NotLoyal));
        assert_eq!(check(e, 950, true, &bag), Some(Blocked::Accessory));
        assert_eq!(check(e, 950, false, &bag), Some(Blocked::Items));
        assert_eq!(check(e, 950, false, &|_| 99), None);
        assert_eq!(result_words(6), (true, "Evolved"));
        assert!(!result_words(4).0);
    }

    #[test]
    fn the_bundled_file_reads_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(file) = here.ancestors().map(|p| p.join("upstream/server/db/re/pet_db.yml")).find(|p| p.exists()) else {
            return;
        };
        let db = PetDb::parse(&std::fs::read_to_string(file).unwrap());
        assert!(db.pets.len() > 100);
        // the live entries (the file has commented-out ones too)
        assert_eq!(db.pets.values().map(|p| p.evolutions.len()).sum::<usize>(), 27);
        assert_eq!(db.pet("PORING").unwrap().evolutions[0].target, "MASTERING");
    }
}
