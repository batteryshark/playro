//! PlayRO's achievements as `db/import/achievement_db.yml` lists them (ios/scripts/playro-achievements.py): the
//! name, the `# desc:` and `# goal:` comments, the MVP a Battle one wants. The id's thousands are the category.

use super::Lazy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Battle,
    Growth,
    Jobs,
    Mvps,
    Explorer,
    Wealth,
    Smithing,
    Cards,
    Life,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Battle,
        Category::Growth,
        Category::Jobs,
        Category::Mvps,
        Category::Explorer,
        Category::Wealth,
        Category::Smithing,
        Category::Cards,
        Category::Life,
    ];

    pub fn of(id: u32) -> Option<Category> {
        if !(900_000..910_000).contains(&id) {
            return None;
        }
        Category::ALL.get(((id / 1000) % 100) as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Battle => "Battle",
            Category::Growth => "Growth",
            Category::Jobs => "Jobs",
            Category::Mvps => "MVPs",
            Category::Explorer => "Explorer",
            Category::Wealth => "Wealth",
            Category::Smithing => "Smithing",
            Category::Cards => "Cards",
            Category::Life => "Life",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementDef {
    pub id: u32,
    pub name: String,
    pub desc: String,
    /// The counter and the number it wants (the progress bar)
    pub goal: Option<(String, u64)>,
    /// A Battle achievement's monster (AegisName)
    pub mob: Option<String>,
    pub score: u32,
}

impl AchievementDef {
    pub fn category(&self) -> Option<Category> {
        Category::of(self.id)
    }
}

#[derive(Debug, Default)]
pub struct AchievementDb {
    /// In the file's order (the order the Journal lists them)
    pub list: Vec<AchievementDef>,
}

static DB: Lazy<AchievementDb> = Lazy::new();

impl AchievementDb {
    /// The bundled file, read on a thread the first time it is asked (None until then, or with no such file)
    pub fn get() -> Option<&'static AchievementDb> {
        DB.get("achievement-db", || {
            let dir = super::db_dir()?;
            let text = std::fs::read_to_string(dir.join("import/achievement_db.yml")).ok()?;
            let db = AchievementDb::parse(&text);
            (!db.list.is_empty()).then_some(db)
        })
    }

    pub fn parse(text: &str) -> AchievementDb {
        let mut list: Vec<AchievementDef> = Vec::new();
        for line in text.lines() {
            let t = line.trim();
            if let Some(id) = line.strip_prefix("  - Id: ") {
                if let Ok(id) = id.trim().parse() {
                    list.push(AchievementDef {
                        id,
                        name: String::new(),
                        desc: String::new(),
                        goal: None,
                        mob: None,
                        score: 0,
                    });
                }
                continue;
            }
            let Some(cur) = list.last_mut() else { continue };
            if let Some(v) = line.strip_prefix("    Name: ") {
                cur.name = unquote(v).to_string();
            } else if let Some(v) = t.strip_prefix("# desc: ") {
                cur.desc = v.to_string();
            } else if let Some(v) = t.strip_prefix("# goal: ") {
                if let Some((stat, n)) = v.split_once(' ')
                    && let Ok(n) = n.trim().parse()
                {
                    cur.goal = Some((stat.to_string(), n));
                }
            } else if let Some(v) = t.strip_prefix("Mob: ") {
                cur.mob = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("    Score: ") {
                cur.score = v.trim().parse().unwrap_or(0);
            }
        }
        AchievementDb { list }
    }

    pub fn get_def(&self, id: u32) -> Option<&AchievementDef> {
        self.list.iter().find(|a| a.id == id)
    }

    pub fn in_category(&self, cat: Category) -> impl Iterator<Item = &AchievementDef> {
        self.list.iter().filter(move |a| a.category() == Some(cat))
    }

    /// The MVPs the MVP category names (their AegisNames)
    pub fn mvp_aegis(&self) -> impl Iterator<Item = &str> {
        self.in_category(Category::Mvps).filter_map(|a| a.mob.as_deref())
    }
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YML: &str = r#"Header:
  Type: ACHIEVEMENT_DB
  Version: 2

Body:
  - Id: 900001
    Name: "First Blood"
    # desc: Defeat your first monster.
    # goal: kills 1
    Score: 10
  - Id: 901001
    Group: Goal_Level
    Name: "Base Level 10"
    # desc: Reach base level 10.
    # goal: base 10
    Condition: " BaseLevel >= 10 "
    Score: 10
  - Id: 903002
    Group: Battle
    Name: "Baphomet"
    # desc: Defeat Baphomet.
    Targets:
      - Id: 0
        Mob: BAPHOMET
        Count: 1
    Score: 20
"#;

    #[test]
    fn the_generated_file_reads() {
        let db = AchievementDb::parse(YML);
        assert_eq!(db.list.len(), 3);
        let a = &db.list[0];
        assert_eq!((a.id, a.name.as_str(), a.desc.as_str()), (900_001, "First Blood", "Defeat your first monster."));
        assert_eq!(a.goal, Some(("kills".to_string(), 1)));
        assert_eq!(a.category(), Some(Category::Battle));
        let b = db.get_def(903_002).unwrap();
        assert_eq!(b.mob.as_deref(), Some("BAPHOMET"));
        assert_eq!(b.score, 20);
        assert_eq!(b.category(), Some(Category::Mvps));
        assert_eq!(db.in_category(Category::Growth).count(), 1);
        assert_eq!(Category::of(120_001), None);
        assert_eq!(Category::of(908_010), Some(Category::Life));
    }

    #[test]
    fn the_bundled_file_reads_when_present() {
        // the parent repo's generated file, from the client worktree (build/<track>/client) or upstream/client
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(file) = here
            .ancestors()
            .map(|p| p.join("ios/server-data/db/import/achievement_db.yml"))
            .find(|p| p.exists())
        else {
            return;
        };
        let db = AchievementDb::parse(&std::fs::read_to_string(file).unwrap());
        assert!(db.list.len() > 100);
        assert!(db.list.iter().all(|a| !a.name.is_empty() && !a.desc.is_empty() && a.category().is_some()));
        assert!(db.mvp_aegis().count() > 20);
    }
}
