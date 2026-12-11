//! The bestiary's data: rAthena's monster database as the bundled server has it (`db/re/mob_db.yml`, then
//! `db/import/mob_db.yml`) and where the map server spawns each monster (the monster lines of the npc files it
//! loads: `npc/re/scripts_main.conf` and its imports, `conf/import/map_conf.txt`'s npc lines). A line scan, as
//! the item database's (rAthena writes these files in one layout).

use super::Lazy;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MobEntry {
    pub id: u32,
    pub aegis: String,
    pub name: String,
    pub level: u32,
    pub hp: u64,
    pub base_exp: u64,
    pub job_exp: u64,
    pub mvp_exp: u64,
    pub attack: u32,
    pub attack2: u32,
    pub defense: u32,
    pub magic_defense: u32,
    /// Str Agi Vit Int Dex Luk
    pub stats: [u32; 6],
    pub size: String,
    pub race: String,
    pub element: String,
    pub element_level: u32,
    /// Boss, Normal, Guardian...
    pub class: String,
    /// MvpExp, or Modes: Mvp
    pub mvp: bool,
    /// jx: Modes: FixedItemDrop (no level penalty on its drops)
    pub fixed_drop: bool,
    /// (item AegisName, rate in 1/100 %)
    pub drops: Vec<(String, u32)>,
    pub mvp_drops: Vec<(String, u32)>,
}

impl MobEntry {
    pub fn is_boss(&self) -> bool {
        self.mvp || self.class == "Boss"
    }
}

/// Where a monster lives: (map, how many)
pub type Spawns = Vec<(String, u32)>;

#[derive(Debug, Default)]
pub struct MobDb {
    pub mobs: HashMap<u32, MobEntry>,
    pub spawns: HashMap<u32, Spawns>,
}

static DB: Lazy<MobDb> = Lazy::new();

impl MobDb {
    /// The bundled server's, read on a thread the first time it is asked
    pub fn get() -> Option<&'static MobDb> {
        DB.get("mob-db", || {
            let dir = super::db_dir()?;
            let mut db = MobDb::default();
            for file in ["re/mob_db.yml", "import/mob_db.yml"] {
                if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                    for m in parse_mobs(&text) {
                        db.mobs.insert(m.id, m);
                    }
                }
            }
            if db.mobs.is_empty() {
                return None;
            }
            // the npc files are the server root's (the db folder's parent)
            let root = dir.parent().map(Path::to_path_buf).unwrap_or_default();
            db.spawns = spawns(&root);
            Some(db)
        })
    }

    pub fn mob(&self, id: u32) -> Option<&MobEntry> {
        self.mobs.get(&id)
    }

    /// sx: a monster by its AegisName (any case)
    pub fn by_aegis(&self, aegis: &str) -> Option<&MobEntry> {
        self.mobs.values().find(|m| m.aegis.eq_ignore_ascii_case(aegis))
    }

    /// The monsters a player can meet in this world: those the npc files spawn
    pub fn spawnable(&self) -> impl Iterator<Item = &MobEntry> {
        self.mobs.values().filter(|m| self.spawns.contains_key(&m.id))
    }

    /// The monsters that drop `item` (an AegisName): (monster, rate), the likeliest first
    pub fn droppers(&self, item: &str) -> Vec<(&MobEntry, u32)> {
        let mut out: Vec<(&MobEntry, u32)> = self
            .spawnable()
            .filter_map(|m| {
                m.drops
                    .iter()
                    .chain(m.mvp_drops.iter())
                    .filter(|(i, _)| i == item)
                    .map(|(_, r)| *r)
                    .max()
                    .map(|r| (m, r))
            })
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.level.cmp(&b.0.level)).then(a.0.id.cmp(&b.0.id)));
        out
    }

    /// jx: the monsters that drop `item` (an AegisName), each drop as its own line: (monster, base rate, an MVP
    /// reward), the likeliest first; `also` adds monsters the world does not spawn (met ones: summoned, an event's)
    pub fn drop_lines(&self, item: &str, also: &dyn Fn(u32) -> bool) -> Vec<(&MobEntry, u32, bool)> {
        let mut out: Vec<(&MobEntry, u32, bool)> = Vec::new();
        for m in self.mobs.values().filter(|m| self.spawns.contains_key(&m.id) || also(m.id)) {
            let best = |list: &[(String, u32)]| list.iter().filter(|(i, _)| i == item).map(|(_, r)| *r).max();
            if let Some(r) = best(&m.drops) {
                out.push((m, r, false));
            }
            if let Some(r) = best(&m.mvp_drops) {
                out.push((m, r, true));
            }
        }
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.level.cmp(&b.0.level)).then(a.0.id.cmp(&b.0.id)).then(a.2.cmp(&b.2)));
        out
    }

    /// Every item a spawnable monster drops (AegisNames)
    pub fn dropped_items(&self) -> HashSet<&str> {
        self.spawnable()
            .flat_map(|m| m.drops.iter().chain(m.mvp_drops.iter()).map(|(i, _)| i.as_str()))
            .collect()
    }
}

/// A rate in 1/100 % as "0.01%", "5%", "12.5%"
pub fn format_rate(rate: u32) -> String {
    let whole = rate / 100;
    let frac = rate % 100;
    if frac == 0 {
        format!("{whole}%")
    } else if frac % 10 == 0 {
        format!("{whole}.{}%", frac / 10)
    } else {
        format!("{whole}.{frac:02}%")
    }
}

fn num<T: std::str::FromStr + Default>(v: &str) -> T {
    v.trim().trim_matches('"').parse().unwrap_or_default()
}

/// The monster entries of one mob_db file (`Body:` list items at two spaces, their keys at four)
pub fn parse_mobs(text: &str) -> Vec<MobEntry> {
    #[derive(PartialEq)]
    enum List {
        None,
        Drops,
        MvpDrops,
        Modes,
    }
    let mut out: Vec<MobEntry> = Vec::new();
    let mut list = List::None;
    for line in text.lines() {
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some(id) = line.strip_prefix("  - Id: ") {
            out.push(MobEntry { id: num(id), ..Default::default() });
            list = List::None;
            continue;
        }
        let Some(m) = out.last_mut() else { continue };
        if let Some(kv) = line.strip_prefix("    ")
            && !kv.starts_with(' ')
        {
            let (k, v) = kv.split_once(':').unwrap_or((kv, ""));
            let v = v.trim();
            list = List::None;
            match k {
                "AegisName" => m.aegis = v.to_string(),
                "Name" => m.name = v.trim_matches('"').to_string(),
                "Level" => m.level = num(v),
                "Hp" => m.hp = num(v),
                "BaseExp" => m.base_exp = num(v),
                "JobExp" => m.job_exp = num(v),
                "MvpExp" => {
                    m.mvp_exp = num(v);
                    m.mvp |= m.mvp_exp > 0;
                }
                "Attack" => m.attack = num(v),
                "Attack2" => m.attack2 = num(v),
                "Defense" => m.defense = num(v),
                "MagicDefense" => m.magic_defense = num(v),
                "Str" => m.stats[0] = num(v),
                "Agi" => m.stats[1] = num(v),
                "Vit" => m.stats[2] = num(v),
                "Int" => m.stats[3] = num(v),
                "Dex" => m.stats[4] = num(v),
                "Luk" => m.stats[5] = num(v),
                "Size" => m.size = v.to_string(),
                "Race" => m.race = v.to_string(),
                "Element" => m.element = v.to_string(),
                "ElementLevel" => m.element_level = num(v),
                "Class" => m.class = v.to_string(),
                "Drops" => list = List::Drops,
                "MvpDrops" => list = List::MvpDrops,
                "Modes" => list = List::Modes,
                _ => {}
            }
            continue;
        }
        let t = line.trim();
        match list {
            List::Modes => {
                if t.starts_with("Mvp:") && t.ends_with("true") {
                    m.mvp = true;
                }
                if t.starts_with("FixedItemDrop:") && t.ends_with("true") {
                    m.fixed_drop = true;
                }
            }
            List::Drops | List::MvpDrops => {
                let drops = if list == List::Drops { &mut m.drops } else { &mut m.mvp_drops };
                if let Some(item) = t.strip_prefix("- Item: ") {
                    drops.push((item.trim().to_string(), 0));
                } else if let Some(rate) = t.strip_prefix("Rate: ")
                    && let Some(last) = drops.last_mut()
                {
                    last.1 = num(rate);
                }
            }
            List::None => {}
        }
    }
    out.retain(|m| m.id > 0);
    out
}

/// The npc files the map server loads, in its order (`import:` confs followed, `delnpc:` honoured)
pub fn loaded_npc_files(root: &Path) -> Vec<String> {
    fn conf(root: &Path, rel: &str, seen: &mut HashSet<String>, files: &mut Vec<String>) {
        if !seen.insert(rel.to_string()) {
            return;
        }
        let Ok(bytes) = std::fs::read(root.join(rel)) else { return };
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            let line = line.split("//").next().unwrap_or("").trim();
            if let Some(f) = line.strip_prefix("import:") {
                conf(root, f.trim(), seen, files);
            } else if let Some(f) = line.strip_prefix("npc:") {
                let f = f.trim().to_string();
                if !files.contains(&f) {
                    files.push(f);
                }
            } else if let Some(f) = line.strip_prefix("delnpc:") {
                let f = f.trim();
                files.retain(|x| x != f);
            }
        }
    }
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    conf(root, "npc/re/scripts_main.conf", &mut seen, &mut files);
    conf(root, "conf/import/map_conf.txt", &mut seen, &mut files);
    files
}

/// Monster id → the maps the loaded npc files spawn it on, with how many (most first)
pub fn spawns(root: &Path) -> HashMap<u32, Spawns> {
    let mut by_mob: HashMap<u32, BTreeMap<String, u32>> = HashMap::new();
    for f in loaded_npc_files(root) {
        let Ok(bytes) = std::fs::read(root.join(&f)) else { continue };
        for (map, id, n) in spawn_lines(&String::from_utf8_lossy(&bytes)) {
            *by_mob.entry(id).or_default().entry(map).or_default() += n;
        }
    }
    by_mob
        .into_iter()
        .map(|(id, maps)| {
            let mut v: Spawns = maps.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            (id, v)
        })
        .collect()
}

/// The monster lines of one npc file: (map, monster id, how many). `map,x,y{,xs,ys}<TAB>monster<TAB>Name<TAB>id,amount…`
pub fn spawn_lines(text: &str) -> Vec<(String, u32, u32)> {
    let mut out = Vec::new();
    let mut comment = false;
    for line in text.lines() {
        let mut s = line;
        if comment {
            match s.find("*/") {
                Some(i) => {
                    comment = false;
                    s = &s[i + 2..];
                }
                None => continue,
            }
        }
        if s.trim_start().starts_with("/*") && !s.contains("*/") {
            comment = true;
            continue;
        }
        if s.starts_with("//") {
            continue;
        }
        let cols: Vec<&str> = s.split('\t').collect();
        if cols.len() < 4 || !matches!(cols[1], "monster" | "boss_monster" | "miniboss_monster") {
            continue;
        }
        let Some(map) = cols[0].split(',').next().filter(|m| !m.is_empty()) else { continue };
        let mut nums = cols[3].split(',');
        let (Some(id), Some(n)) = (nums.next(), nums.next()) else { continue };
        let (Ok(id), Ok(n)) = (id.trim().parse::<u32>(), n.trim().parse::<u32>()) else { continue };
        out.push((map.to_string(), id, n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOBS: &str = r#"Body:
  - Id: 1002
    AegisName: PORING
    Name: Poring
    Level: 1
    Hp: 55
    BaseExp: 150
    JobExp: 40
    Attack: 8
    Attack2: 1
    Str: 1
    Luk: 30
    Size: Medium
    Race: Plant
    Element: Water
    ElementLevel: 1
    WalkSpeed: 400
    Drops:
      - Item: Jellopy
        Rate: 7000
      - Item: Poring_Card
        Rate: 1
        StealProtected: true
  - Id: 1039
    AegisName: BAPHOMET
    Name: Baphomet
    Level: 81
    MvpExp: 1
    Class: Boss
    Modes:
      Mvp: true
    MvpDrops:
      - Item: Yggdrasilberry
        Rate: 5000
    Drops:
      - Item: Baphomet_Card
        Rate: 1
"#;

    #[test]
    fn monsters_read() {
        let mobs = parse_mobs(MOBS);
        assert_eq!(mobs.len(), 2);
        let p = &mobs[0];
        assert_eq!((p.id, p.aegis.as_str(), p.name.as_str(), p.level, p.hp), (1002, "PORING", "Poring", 1, 55));
        assert_eq!((p.element.as_str(), p.element_level, p.race.as_str(), p.size.as_str()), ("Water", 1, "Plant", "Medium"));
        assert_eq!(p.stats, [1, 0, 0, 0, 0, 30]);
        assert_eq!(p.drops, vec![("Jellopy".to_string(), 7000), ("Poring_Card".to_string(), 1)]);
        assert!(!p.mvp);
        let b = &mobs[1];
        assert!(b.mvp && b.is_boss());
        assert_eq!(b.mvp_drops, vec![("Yggdrasilberry".to_string(), 5000)]);
        assert_eq!(b.drops.len(), 1);
    }

    #[test]
    fn spawn_lines_read() {
        let text = "// a comment\nprt_fild08,0,0\tmonster\tPoring\t1002,70,0,0,0\n/*\nprt_fild08,0,0\tmonster\tPoring\t1002,5\n*/\nprt_maze03,0,0,0,0\tboss_monster\tBaphomet\t1039,1,7200000,600000,1\nprontera,150,150,4\tscript\tX\t-1,{\n";
        assert_eq!(
            spawn_lines(text),
            vec![("prt_fild08".to_string(), 1002, 70), ("prt_maze03".to_string(), 1039, 1)]
        );
    }

    #[test]
    fn rates_read_as_percent() {
        assert_eq!(format_rate(1), "0.01%");
        assert_eq!(format_rate(7000), "70%");
        assert_eq!(format_rate(1250), "12.5%");
        assert_eq!(format_rate(5), "0.05%");
    }

    #[test]
    fn droppers_are_the_spawned_ones() {
        let mut db = MobDb::default();
        for m in parse_mobs(MOBS) {
            db.mobs.insert(m.id, m);
        }
        db.spawns.insert(1002, vec![("prt_fild08".into(), 70)]);
        assert_eq!(db.droppers("Jellopy").len(), 1);
        assert!(db.droppers("Baphomet_Card").is_empty());
        assert!(db.dropped_items().contains("Poring_Card"));
        // jx: each drop its own line; Baphomet (not spawned) only when asked for
        let lines = db.drop_lines("Jellopy", &|_| false);
        assert_eq!(lines.iter().map(|(m, r, mvp)| (m.id, *r, *mvp)).collect::<Vec<_>>(), vec![(1002, 7000, false)]);
        assert!(db.drop_lines("Yggdrasilberry", &|_| false).is_empty());
        let lines = db.drop_lines("Yggdrasilberry", &|id| id == 1039);
        assert_eq!(lines.iter().map(|(m, r, mvp)| (m.id, *r, *mvp)).collect::<Vec<_>>(), vec![(1039, 5000, true)]);
    }

    #[test]
    fn the_bundled_server_reads_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(root) = here.ancestors().map(|p| p.join("upstream/server")).find(|p| p.join("db/re/mob_db.yml").exists())
        else {
            return;
        };
        let mobs = parse_mobs(&std::fs::read_to_string(root.join("db/re/mob_db.yml")).unwrap());
        assert!(mobs.len() > 2000);
        let s = spawns(&root);
        assert!(s.get(&1002).is_some_and(|v| v.iter().any(|(m, _)| m.starts_with("prt_fild"))));
        assert!(s.contains_key(&1039), "Baphomet spawns");
    }
}
