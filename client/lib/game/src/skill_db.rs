//! d27 (TODO 15c): rAthena's skill database as the bundled server has it (`db/re/skill_db.yml`), for the skill
//! preview: each level's SP cost, cast time (variable and fixed), after-cast delay and cooldown. Read on a thread of
//! its own the first time it is asked (a line scan, as item_db.rs does).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What a skill takes at each level (index 0 = level 1); a value the database gives once holds for every level
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkillLevels {
    pub name: String,
    /// dx: the skill's name in words (`Description: Fire Bolt`)
    pub description: String,
    pub max_level: u8,
    pub sp: Vec<i32>,
    /// Milliseconds
    pub cast: Vec<i32>,
    pub fixed_cast: Vec<i32>,
    pub delay: Vec<i32>,
    pub cooldown: Vec<i32>,
}

fn at(v: &[i32], level: u8) -> Option<i32> {
    match v.len() {
        0 => None,
        1 => Some(v[0]),
        _ => v.get(level.max(1) as usize - 1).or(v.last()).copied(),
    }
}

impl SkillLevels {
    pub fn sp(&self, level: u8) -> Option<i32> {
        at(&self.sp, level)
    }
    pub fn cast(&self, level: u8) -> Option<i32> {
        at(&self.cast, level)
    }
    pub fn fixed_cast(&self, level: u8) -> Option<i32> {
        at(&self.fixed_cast, level)
    }
    pub fn delay(&self, level: u8) -> Option<i32> {
        at(&self.delay, level)
    }
    pub fn cooldown(&self, level: u8) -> Option<i32> {
        at(&self.cooldown, level)
    }
}

#[derive(Default)]
pub struct SkillDb {
    skills: HashMap<u32, SkillLevels>,
    /// dx: the ids by constant (`MG_FIREBOLT`)
    by_name: HashMap<String, u32>,
}

static DB: OnceLock<Option<SkillDb>> = OnceLock::new();
static STARTED: std::sync::Once = std::sync::Once::new();

impl SkillDb {
    /// The database once read; the first call starts reading it on a thread and returns None until it is done
    pub fn get() -> Option<&'static SkillDb> {
        if let Some(db) = DB.get() {
            return db.as_ref();
        }
        STARTED.call_once(|| {
            std::thread::Builder::new()
                .name("skill-db".into())
                .spawn(|| {
                    let started = std::time::Instant::now();
                    let dir = std::env::var("NOSTALRE_ITEM_DB_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("db"));
                    let db = SkillDb::load(&dir);
                    if let Some(db) = &db {
                        tracing::info!("skill db: {} skills read in {:.0} ms", db.skills.len(), started.elapsed().as_secs_f64() * 1000.0);
                    }
                    let _ = DB.set(db);
                })
                .ok();
        });
        None
    }

    pub fn load(dir: &Path) -> Option<SkillDb> {
        let text = std::fs::read_to_string(dir.join("re/skill_db.yml")).ok()?;
        Some(SkillDb::from_text(&text))
    }

    pub fn from_text(text: &str) -> SkillDb {
        let skills = parse(text);
        let by_name = skills.iter().map(|(id, s)| (s.name.clone(), *id)).collect();
        SkillDb { skills, by_name }
    }

    /// dx: a skill by its constant (`MG_FIREBOLT`)
    pub fn named(&self, name: &str) -> Option<&SkillLevels> {
        self.skills.get(self.by_name.get(name)?)
    }

    pub fn skill(&self, id: u32) -> Option<&SkillLevels> {
        self.skills.get(&id)
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The skills of skill_db.yml: `- Id:` at two spaces, keys at four, `Requires:`'s at six; a per-level value as a
/// list of `- Level: n` with `Amount:` or `Time:`
fn parse(text: &str) -> HashMap<u32, SkillLevels> {
    let mut out = HashMap::new();
    let mut id: Option<u32> = None;
    let mut cur = SkillLevels::default();
    // the per-level list being read: which field, at what indent its key was
    let mut list: Option<(&'static str, usize)> = None;
    let mut level: usize = 0;
    let field = |name: &str| -> Option<&'static str> {
        Some(match name {
            "SpCost" => "sp",
            "CastTime" => "cast",
            "FixedCastTime" => "fixed_cast",
            "AfterCastActDelay" => "delay",
            "Cooldown" => "cooldown",
            _ => return None,
        })
    };
    fn slot<'a>(s: &'a mut SkillLevels, f: &str) -> &'a mut Vec<i32> {
        match f {
            "sp" => &mut s.sp,
            "cast" => &mut s.cast,
            "fixed_cast" => &mut s.fixed_cast,
            "delay" => &mut s.delay,
            _ => &mut s.cooldown,
        }
    }
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let ind = indent(line);
        let body = line.trim();
        if ind == 2 && body.starts_with("- Id:") {
            if let Some(i) = id.take() {
                out.insert(i, std::mem::take(&mut cur));
            }
            id = body["- Id:".len()..].trim().parse().ok();
            list = None;
            continue;
        }
        if id.is_none() {
            continue;
        }
        if let Some((f, at_ind)) = list {
            if ind > at_ind {
                if let Some(l) = body.strip_prefix("- Level:") {
                    level = l.trim().parse().unwrap_or(0);
                } else if let Some((k, v)) = body.split_once(':')
                    && matches!(k.trim(), "Amount" | "Time")
                    && level >= 1
                {
                    let v: i32 = v.trim().parse().unwrap_or(0);
                    let slot = slot(&mut cur, f);
                    if slot.len() < level {
                        slot.resize(level, 0);
                    }
                    slot[level - 1] = v;
                }
                continue;
            }
            list = None;
        }
        let Some((k, v)) = body.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if ind == 4 {
            match k {
                "Name" => cur.name = v.to_string(),
                "Description" => cur.description = v.trim_matches('"').to_string(),
                "MaxLevel" => cur.max_level = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        if (ind == 4 || ind == 6)
            && let Some(f) = field(k)
        {
            if v.is_empty() {
                list = Some((f, ind));
                level = 0;
            } else if let Ok(n) = v.parse::<i32>() {
                *slot(&mut cur, f) = vec![n];
            }
        }
    }
    if let Some(i) = id {
        out.insert(i, cur);
    }
    out
}

/// A description's line for `level` ("[Lv 5]: ..." or "Lv 5: ..."), if it has one
pub fn level_line(description: &[String], level: u8) -> Option<String> {
    let tags = [format!("[Lv {level}]"), format!("[Level {level}]"), format!("Lv {level}:"), format!("Level {level}:")];
    description
        .iter()
        .map(|l| l.trim())
        .find(|l| tags.iter().any(|t| l.starts_with(t.as_str())))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB_TEXT: &str = "Body:\n  - Id: 5\n    Name: SM_BASH\n    MaxLevel: 10\n    CastTime: 700\n    Requires:\n      SpCost:\n        - Level: 1\n          Amount: 8\n        - Level: 6\n          Amount: 15\n  - Id: 6\n    Name: SM_PROVOKE\n    MaxLevel: 10\n    Cooldown:\n      - Level: 1\n        Time: 1000\n      - Level: 2\n        Time: 2000\n    Requires:\n      SpCost: 4\n";

    #[test]
    fn levels_are_read_from_lists_and_single_values() {
        let db = SkillDb::from_text(DB_TEXT);
        let bash = db.skill(5).unwrap();
        assert_eq!((bash.name.as_str(), bash.max_level), ("SM_BASH", 10));
        assert_eq!(bash.sp(1), Some(8));
        assert_eq!(bash.sp(6), Some(15));
        assert_eq!(bash.cast(4), Some(700));
        let provoke = db.skill(6).unwrap();
        assert_eq!(provoke.cooldown(2), Some(2000));
        assert_eq!(provoke.sp(9), Some(4));
        let d = vec!["Lots of text".to_string(), "[Lv 2]: ATK 140%".to_string()];
        assert_eq!(level_line(&d, 2).as_deref(), Some("[Lv 2]: ATK 140%"));
        assert_eq!(level_line(&d, 3), None);
    }

    #[test]
    fn the_bundled_skill_db_reads_whole() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../server/db");
        let Some(db) = SkillDb::load(&dir) else { return };
        assert!(db.skills.len() > 1500);
        let bash = db.skill(5).unwrap();
        assert_eq!(bash.sp(10), Some(15));
    }
}
