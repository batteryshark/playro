//! jx: "Where does this drop?": the effective drop chance of an item from a monster, as rAthena rolls it.
//!
//! The data split (docs/modern/jx.md): who drops what, the database's base rates and where each monster spawns are
//! the client's (the bundled server's `db/re/mob_db.yml` and npc files, [`super::mobs`]; the world atlas's spawn
//! rows): they are needed for lists, search and the mystery rows at once, offline. The **rates** are the server's:
//! journal.txt answers `drops <mob,..>` (rule `drop_lookup`) with `PRJ|d|<mob>|<item>:<rate>,..`, rAthena's own
//! numbers after its load-time adjustment (`item_rate_*` by kind and normal/boss/MVP, `mob_item_ratio.yml`, the
//! logarithmic formula, `item_drop_*_min/max`: `getmobdrops`), so the Server Rules' drop rates, PlayRO's db/import
//! and any server's own numbers count. `PRJ|dm|` carries the MVP rewards' adjustment, which `getmobdrops` leaves
//! out. The kill-time part is the client's: Renewal's level penalty (`db/re/level_penalty.yml`, `RENEWAL_DROP`),
//! the 100% cap and the 0.01% floor (`mob_getdroprate`). Player bonuses (Bubble Gum, `bAddMonsterDropItem`...) and
//! `drops_by_luk` (off in stock conf) are not counted.
use super::Lazy;
use std::collections::HashMap;

/// The MVP rewards' adjustment the server uses (`item_rate_mvp`, `item_drop_mvp_min/max`, `item_logarithmic_drops`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MvpAdjust {
    pub rate: u32,
    pub min: u32,
    pub max: u32,
    pub log: bool,
}

/// What the server said: per monster, item id → rate (1/100 %)
#[derive(Debug, Default)]
pub struct ServerDrops {
    pub mobs: HashMap<u32, HashMap<u32, u32>>,
    pub mvp: Option<MvpAdjust>,
}

impl ServerDrops {
    /// `<mob>|<item>:<rate>,..` (an empty list: the monster drops nothing on this server)
    pub fn apply_mob(&mut self, body: &str) {
        let (mob, list) = body.split_once('|').unwrap_or((body, ""));
        let Ok(mob) = mob.trim().parse::<u32>() else { return };
        let mut rates: HashMap<u32, u32> = HashMap::new();
        for pair in list.split(',') {
            let Some((id, rate)) = pair.split_once(':') else { continue };
            if let (Ok(id), Ok(rate)) = (id.trim().parse::<u32>(), rate.trim().parse::<u32>()) {
                let r = rates.entry(id).or_insert(0);
                *r = (*r).max(rate);
            }
        }
        self.mobs.insert(mob, rates);
    }

    /// `<item_rate_mvp>,<min>,<max>,<logarithmic>`
    pub fn apply_mvp(&mut self, body: &str) {
        let v: Vec<u32> = body.split(',').filter_map(|x| x.trim().parse::<i64>().ok()).map(|x| x.max(0) as u32).collect();
        if let [rate, min, max, log, ..] = v[..] {
            self.mvp = Some(MvpAdjust { rate, min, max, log: log != 0 });
        }
    }

    /// Whether the server answered for this monster
    pub fn knows(&self, mob: u32) -> bool {
        self.mobs.contains_key(&mob)
    }

    /// The server's rate of an ordinary drop (None: not asked, or not among its drops)
    pub fn rate(&self, mob: u32, item: u32) -> Option<u32> {
        self.mobs.get(&mob)?.get(&item).copied()
    }

    /// Forgets the rates (the server's drop rules changed)
    pub fn clear(&mut self) {
        self.mobs.clear();
        self.mvp = None;
    }
}

/// rAthena's `mob_drop_adjust`: a base rate under a rate adjustment (100 = as is), linear or Ishizu-Chan's
/// logarithmic, kept between min and max
pub fn adjust(base: u32, rate_adjust: u32, min: u32, max: u32, log: bool) -> u32 {
    let mut rate = base as f64;
    if log && rate_adjust > 0 && rate_adjust != 100 && base > 0 {
        rate = rate * (5.0 - rate.log10()).powf((rate_adjust as f64 / 100.0).ln() / 5f64.ln()) + 0.5;
    } else {
        rate = rate * rate_adjust as f64 / 100.0;
    }
    (rate as i64).clamp(min as i64, max.max(min) as i64) as u32
}

/// Renewal's drop penalty by level gap (monster level − yours): rAthena's `PenaltyDatabase` filled out as it does
#[derive(Debug, Clone, PartialEq)]
pub struct Penalty {
    /// (difference, rate %) as defined, for normal drops and the MVP rewards
    drop: Vec<(i32, u32)>,
    mvp: Vec<(i32, u32)>,
}

impl Penalty {
    /// Stock `db/re/level_penalty.yml`'s Drop table (no MvpDrop table: the rewards keep their rate)
    pub fn stock() -> Self {
        let drop = vec![(16, 50), (13, 60), (10, 70), (7, 80), (4, 90), (-4, 90), (-7, 80), (-10, 70), (-13, 60), (-16, 50)];
        Self { drop, mvp: Vec::new() }
    }

    /// The `Drop` and `MvpDrop` tables of a level_penalty.yml (a line scan: rAthena writes it in one layout)
    pub fn parse(text: &str, mut into: Penalty) -> Penalty {
        let mut table: Option<&str> = None;
        let mut diff: Option<i32> = None;
        let mut fresh: (bool, bool) = (false, false);
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('#') {
                continue;
            }
            if let Some(kind) = t.strip_prefix("- Type:") {
                table = match kind.trim() {
                    "Drop" => Some("Drop"),
                    "MvpDrop" => Some("MvpDrop"),
                    _ => None,
                };
                diff = None;
                continue;
            }
            let Some(name) = table else { continue };
            if let Some(d) = t.strip_prefix("- Difference:") {
                diff = d.trim().parse().ok();
            } else if let Some(r) = t.strip_prefix("Rate:")
                && let (Some(d), Ok(r)) = (diff.take(), r.trim().parse::<u32>())
            {
                // a file's table replaces what it had (import over re), each table once
                let (list, seen) = if name == "Drop" { (&mut into.drop, &mut fresh.0) } else { (&mut into.mvp, &mut fresh.1) };
                if !*seen {
                    list.clear();
                    *seen = true;
                }
                list.retain(|(x, _)| *x != d);
                list.push((d, r));
            }
        }
        into
    }

    /// The penalty (100 = none) of a normal drop, or an MVP reward, at this gap
    pub fn rate(&self, gap: i32, mvp: bool) -> u32 {
        let table = if mvp { &self.mvp } else { &self.drop };
        // rAthena fills each side from the gap 0 outward: the nearest defined gap between 0 and this one
        let defined = table.iter().filter(|(d, _)| if gap >= 0 { *d >= 0 && *d <= gap } else { *d < 0 && *d >= gap });
        let nearest = if gap >= 0 { defined.max_by_key(|(d, _)| *d) } else { defined.min_by_key(|(d, _)| *d) };
        // gap 0 itself defined counts on both sides
        nearest
            .map(|(_, r)| *r)
            .or_else(|| table.iter().find(|(d, _)| *d == 0).map(|(_, r)| *r))
            .unwrap_or(100)
    }

    /// The bundled server's tables (its db/re, then db/import), the stock one without them
    pub fn get() -> &'static Penalty {
        static P: Lazy<Penalty> = Lazy::new();
        static STOCK: std::sync::OnceLock<Penalty> = std::sync::OnceLock::new();
        P.get("level-penalty", || {
            let dir = super::db_dir()?;
            let mut p = Penalty::stock();
            for f in ["re/level_penalty.yml", "import/level_penalty.yml"] {
                if let Ok(text) = std::fs::read_to_string(dir.join(f)) {
                    p = Penalty::parse(&text, p);
                }
            }
            Some(p)
        })
        .unwrap_or_else(|| STOCK.get_or_init(Penalty::stock))
    }
}

/// A drop chance as the client shows it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chance {
    /// 1/100 % (10000 = always)
    pub rate: u32,
    /// The server's own number (false: the database's base rate, the server did not say)
    pub server: bool,
    /// The level penalty applied (100 = none)
    pub penalty: u32,
}

/// The chance of one drop for a character of `player_level`: the server's adjusted rate when it gave one (an MVP
/// reward: the base under the server's MVP adjustment), else the database's; then the level penalty unless the
/// monster's drops are fixed (`FixedItemDrop`), capped at 100% and never under 0.01% (`mob_getdroprate`)
pub fn chance(base: u32, server_rate: Option<u32>, mvp_reward: bool, mvp: Option<MvpAdjust>, gap: i32, fixed: bool, penalty: &Penalty) -> Chance {
    let (rate, server) = match (mvp_reward, server_rate, mvp) {
        (false, Some(r), _) => (r, true),
        (true, _, Some(m)) => (adjust(base, m.rate, m.min, m.max, m.log), true),
        _ => (base, false),
    };
    let p = if fixed { 100 } else { penalty.rate(gap, mvp_reward) };
    let rate = ((rate as u64 * p as u64) / 100).min(10_000) as u32;
    Chance { rate: rate.max(1), server, penalty: p }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_lines_read() {
        let mut d = ServerDrops::default();
        d.apply_mob("1002|909:7000,938:500,909:100");
        d.apply_mvp("100,1,10000,0");
        assert_eq!(d.rate(1002, 909), Some(7000));
        assert_eq!(d.rate(1002, 938), Some(500));
        assert_eq!(d.rate(1002, 1), None);
        assert!(d.knows(1002) && !d.knows(1003));
        d.apply_mob("1003|");
        assert!(d.knows(1003));
        assert_eq!(d.mvp, Some(MvpAdjust { rate: 100, min: 1, max: 10000, log: false }));
        d.clear();
        assert!(!d.knows(1002));
    }

    #[test]
    fn adjust_is_rathenas() {
        // linear: 5x a 0.5% drop, the cap holds
        assert_eq!(adjust(50, 500, 1, 10000, false), 250);
        assert_eq!(adjust(5000, 500, 1, 10000, false), 10000);
        // a rate of 0 under the minimum 1
        assert_eq!(adjust(1, 10, 1, 10000, false), 1);
        // logarithmic: 0.01% at 10x: 1 * (5 - 0)^(ln 10 / ln 5) + 0.5 ~ 10.5 -> 10
        assert_eq!(adjust(1, 1000, 1, 10000, true), 10);
        // 100 leaves it as is either way
        assert_eq!(adjust(1234, 100, 1, 10000, true), 1234);
    }

    #[test]
    fn the_level_penalty_fills_out_as_rathena_does() {
        let p = Penalty::stock();
        assert_eq!(p.rate(0, false), 100);
        assert_eq!(p.rate(3, false), 100);
        assert_eq!(p.rate(4, false), 90);
        assert_eq!(p.rate(9, false), 80);
        assert_eq!(p.rate(40, false), 50);
        assert_eq!(p.rate(-3, false), 100);
        assert_eq!(p.rate(-5, false), 90);
        assert_eq!(p.rate(-15, false), 60);
        assert_eq!(p.rate(-90, false), 50);
        assert_eq!(p.rate(-90, true), 100, "no MvpDrop table: the rewards keep their rate");
    }

    #[test]
    fn a_penalty_file_reads() {
        let yml = "Body:\n  - Type: Exp\n    LevelDifferences:\n      - Difference: 16\n        Rate: 40\n  - Type: Drop\n    LevelDifferences:\n      - Difference: 5\n        Rate: 75\n      - Difference: -5\n        Rate: 85\n  - Type: MvpDrop\n    LevelDifferences:\n      - Difference: 10\n        Rate: 60\n";
        let p = Penalty::parse(yml, Penalty::stock());
        assert_eq!(p.rate(4, false), 100);
        assert_eq!(p.rate(20, false), 75, "the file's table replaced the stock one");
        assert_eq!(p.rate(-6, false), 85);
        assert_eq!(p.rate(12, true), 60);
    }

    #[test]
    fn the_bundled_penalty_is_the_stock_one_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(f) = here.ancestors().map(|p| p.join("upstream/server/db/re/level_penalty.yml")).find(|p| p.exists()) else {
            return;
        };
        let p = Penalty::parse(&std::fs::read_to_string(f).unwrap(), Penalty::stock());
        assert_eq!(p, Penalty::stock());
    }

    #[test]
    fn chances_take_the_servers_rate_and_the_level_gap() {
        let p = Penalty::stock();
        // the server's 3x on a 1% drop, no gap
        let c = chance(100, Some(300), false, None, 0, false, &p);
        assert_eq!(c, Chance { rate: 300, server: true, penalty: 100 });
        // the database's rate when the server did not say; a monster 10 above: 70%
        let c = chance(100, None, false, None, 10, false, &p);
        assert_eq!(c, Chance { rate: 70, server: false, penalty: 70 });
        // fixed drops ignore the gap; the cap and the floor
        assert_eq!(chance(100, None, false, None, 30, true, &p).rate, 100);
        assert_eq!(chance(9000, Some(20000), false, None, 0, false, &p).rate, 10000);
        assert_eq!(chance(1, None, false, None, 30, false, &p).rate, 1);
        // an MVP reward under the server's MVP adjustment (2x)
        let m = Some(MvpAdjust { rate: 200, min: 1, max: 10000, log: false });
        let c = chance(5000, None, true, m, 0, false, &p);
        assert_eq!((c.rate, c.server), (10000, true));
    }
}
