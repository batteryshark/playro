//! mF (Goals): the Journal: PlayRO's achievements, the bestiary, the card album and the play statistics.
//!
//! Where it comes from:
//! - Achievements: rAthena's own system (feature.achievement on): the full list at login (0x0a23) and each change
//!   (0x0a24), the state of every achievement the character has started or done. PlayRO's own are 900000 and up
//!   (`db/import/achievement_db.yml`, from ios/scripts/playro-achievements.py): [`achievements`] reads their names,
//!   descriptions and goals from that file.
//! - The counters (kills per monster, deaths, maps, cards, time, distance, zeny earned): permanent character
//!   variables kept by ios/server-data/npc/custom/playro/journal.txt, so they live in the save. The client asks
//!   for them with the `@journal` command and the script answers with `PRJ|` lines (a coloured server message the
//!   client takes out of the chat: [`Journal::apply_line`]); the client reports what only it sees (maps entered,
//!   monsters seen, cells walked, cards owned) the same way ([`Reports`]).
//! - The monster and card data: the bundled server's own `db` ([`mobs`], [`cards`]), as the gear comparison
//!   reads its item database.
pub mod achievements;
pub mod cards;
pub mod drops;
pub mod mobs;
pub mod stock;

use std::collections::{BTreeMap, HashMap, HashSet};

/// The marker the script's lines start with
pub const PREFIX: &str = "PRJ|";
/// PlayRO's own achievements start here (kRO's stay out of the Journal)
pub const FIRST_PLAYRO_ACHIEVEMENT: u32 = 900_000;

/// One achievement's state, as the server sends it
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AchievementState {
    pub id: u32,
    pub completed: bool,
    pub objectives: [i32; 10],
    /// Unix seconds, 0 while not done
    pub completed_at: u32,
    /// sx: its reward was claimed (0x0a25; the entry's `rewarded`)
    pub rewarded: bool,
}

/// What the network gives the Journal
#[derive(Debug, Clone, PartialEq)]
pub enum JournalEvent {
    /// The full list (0x0a23): every achievement started or done; the points and the achievement level
    AchievementList { entries: Vec<AchievementState>, score: i32, level: i16 },
    /// One achievement changed (0x0a24)
    AchievementUpdated { entry: AchievementState, score: i32, level: i16 },
    /// A `PRJ|` line from journal.txt
    Line(String),
}

/// The script's counters
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub kills: u64,
    pub deaths: u64,
    /// MVP kills (each kill, not each MVP)
    pub mvps: u64,
    pub minutes: u64,
    pub walk: u64,
    pub zeny_earned: u64,
    pub sets: u64,
    /// Unix seconds of the first login with the Journal
    pub since: u64,
}

#[derive(Debug, Default)]
pub struct Journal {
    /// The script answered `@journal sync` (the counters are the save's)
    pub synced: bool,
    pub stats: Stats,
    /// Monster id → defeated (0: met, not defeated)
    pub bestiary: HashMap<u32, u32>,
    pub maps: Vec<String>,
    /// Cards ever owned
    pub cards: HashSet<u32>,
    /// Every achievement the server listed, kRO's too
    pub achievements: HashMap<u32, AchievementState>,
    pub score: i32,
    pub level: i16,
    /// The full list came (later changes are news: a toast)
    list_seen: bool,
    /// Achievements done since the client last looked (the toasts)
    pub newly_done: Vec<u32>,
    /// sx: claims sent (0x0a25) and not answered yet (their Claim waits)
    pub claiming: HashSet<u32>,
    /// Cards seen in the storage the last time it was open: id → how many
    pub storage_cards: BTreeMap<u32, u32>,
    /// d56a: the save point (map, x, y): `PRJ|p|map,x,y` (the sync, `@journal save`), for the world map
    pub save_point: Option<(String, u16, u16)>,
    /// fw: maps known from before the fog came (`PRJ|f|map,..`): the save's proof of places (save point, warper
    /// unlocks, where the monsters defeated live) seeded once per character; revealed on the world map, not counted
    /// as visited (no Explorer achievement)
    pub known: Vec<String>,
    /// fw: the character was seeded (`fw=1` in `PRJ|s`); None until the sync says
    pub fog_seeded: Option<bool>,
    /// jx: items ever owned (`PRJ|i|id,..`: journal.txt's PRJ_items, seeded once from the bag, cart and storage)
    pub items: HashSet<u32>,
    /// jx: everything seen in the storage the last time it was open: id → how many
    pub storage_items: BTreeMap<u32, u32>,
    /// jx: the drop rates the server uses (`PRJ|d|`, `PRJ|dm|`), asked for per monster
    pub drops: drops::ServerDrops,
}

impl Journal {
    pub fn apply(&mut self, event: JournalEvent) {
        match event {
            JournalEvent::AchievementList { entries, score, level } => {
                // a second list (a map server change) is not news either
                self.achievements = entries.into_iter().map(|e| (e.id, e)).collect();
                self.claiming.retain(|id| !self.achievements.get(id).is_some_and(|a| a.rewarded));
                self.score = score;
                self.level = level;
                self.list_seen = true;
            }
            JournalEvent::AchievementUpdated { entry, score, level } => {
                let was_done = self.achievements.get(&entry.id).is_some_and(|e| e.completed);
                // sx: a classic one is news too (its reward waits in the Journal); the client toasts those with one
                if self.list_seen && entry.completed && !was_done && entry.id != 0 {
                    self.newly_done.push(entry.id);
                }
                if entry.rewarded {
                    self.claiming.remove(&entry.id);
                }
                // 0x0a24 with id 0: only the points and level (rAthena's login update)
                if entry.id != 0 {
                    self.achievements.insert(entry.id, entry);
                }
                self.score = score;
                self.level = level;
            }
            JournalEvent::Line(line) => {
                self.apply_line(&line);
            }
        }
    }

    /// A line from journal.txt; false when it is not one (it stays in the chat)
    pub fn apply_line(&mut self, line: &str) -> bool {
        let Some(rest) = line.trim().strip_prefix(PREFIX) else {
            return false;
        };
        let (kind, body) = rest.split_once('|').unwrap_or((rest, ""));
        match kind {
            "s" => {
                for pair in body.split(';') {
                    let Some((k, v)) = pair.split_once('=') else { continue };
                    let Ok(v) = v.trim().parse::<i64>() else { continue };
                    let v = v.max(0) as u64;
                    let s = &mut self.stats;
                    match k.trim() {
                        "kills" => s.kills = v,
                        "deaths" => s.deaths = v,
                        "mvps" => s.mvps = v,
                        "min" => s.minutes = v,
                        "walk" => s.walk = v,
                        "zeny" => s.zeny_earned = v,
                        "sets" => s.sets = v,
                        "since" => s.since = v,
                        "fw" => self.fog_seeded = Some(v > 0),
                        _ => {}
                    }
                }
            }
            "k" => {
                for pair in body.split(',') {
                    let Some((id, n)) = pair.split_once(':') else { continue };
                    if let (Ok(id), Ok(n)) = (id.trim().parse::<u32>(), n.trim().parse::<u32>()) {
                        let e = self.bestiary.entry(id).or_insert(0);
                        *e = (*e).max(n);
                    }
                }
            }
            "m" => {
                for map in body.split(',').map(str::trim).filter(|m| !m.is_empty()) {
                    if !self.maps.iter().any(|m| m == map) {
                        self.maps.push(map.to_string());
                    }
                }
            }
            "f" => {
                for map in body.split(',').map(str::trim).filter(|m| !m.is_empty()) {
                    if !self.known.iter().any(|m| m == map) {
                        self.known.push(map.to_string());
                    }
                }
            }
            "c" => {
                self.cards.extend(body.split(',').filter_map(|id| id.trim().parse::<u32>().ok()));
            }
            "i" => {
                self.items.extend(body.split(',').filter_map(|id| id.trim().parse::<u32>().ok()).filter(|&id| id > 0));
            }
            "d" => self.drops.apply_mob(body),
            "dm" => self.drops.apply_mvp(body),
            "p" => {
                let mut it = body.split(',').map(str::trim);
                if let (Some(map), Some(x), Some(y)) = (it.next(), it.next(), it.next())
                    && !map.is_empty()
                    && let (Ok(x), Ok(y)) = (x.parse::<u16>(), y.parse::<u16>())
                {
                    self.save_point = Some((map.trim_end_matches(".gat").to_ascii_lowercase(), x, y));
                }
            }
            "e" => self.synced = true,
            _ => {}
        }
        true
    }

    /// Kinds of monsters defeated
    pub fn kinds_defeated(&self) -> usize {
        self.bestiary.values().filter(|&&n| n > 0).count()
    }

    pub fn defeated(&self, mob: u32) -> u32 {
        self.bestiary.get(&mob).copied().unwrap_or(0)
    }

    pub fn met(&self, mob: u32) -> bool {
        self.bestiary.contains_key(&mob)
    }

    pub fn is_done(&self, id: u32) -> bool {
        self.achievements.get(&id).is_some_and(|a| a.completed)
    }

    /// sx: done and its reward not claimed yet (whether it has a reward is the database's to say)
    pub fn unclaimed(&self, id: u32) -> bool {
        self.achievements.get(&id).is_some_and(|a| a.completed && !a.rewarded)
    }

    /// sx: the claimed achievements (their titles)
    pub fn rewarded_ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.achievements.values().filter(|a| a.rewarded).map(|a| a.id).collect();
        ids.sort_unstable();
        ids
    }

    /// sx: a claim's answer (0x0a26): a refusal lets Claim be pressed again
    pub fn claim_answered(&mut self, id: u32, ok: bool) {
        self.claiming.remove(&id);
        if ok && let Some(a) = self.achievements.get_mut(&id) {
            a.rewarded = true;
        }
    }

    /// PlayRO's achievements done
    pub fn playro_done(&self) -> usize {
        self.achievements.values().filter(|a| a.completed && a.id >= FIRST_PLAYRO_ACHIEVEMENT).count()
    }

    /// The counter a goal (`# goal: <stat> <n>`) measures; None for one the Journal does not count
    pub fn goal_value(&self, stat: &str, ctx: &GoalContext) -> Option<u64> {
        let s = &self.stats;
        Some(match stat {
            "kills" => s.kills,
            "kinds" => self.kinds_defeated() as u64,
            "deaths" => s.deaths,
            "mvps" => ctx.mvps_beaten as u64,
            "maps" => self.maps.len() as u64,
            "zeny_earned" => s.zeny_earned,
            "cards" => self.cards.len() as u64,
            "sets" => s.sets,
            "minutes" => s.minutes,
            "walk" => s.walk,
            "base" => ctx.base_level as u64,
            "job" => ctx.job_level as u64,
            "zeny" => ctx.zeny.max(0) as u64,
            _ => return None,
        })
    }

    /// Takes the achievements done since the last call (for the toasts)
    pub fn take_newly_done(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.newly_done)
    }

    /// Another character: its counters come with its own sync (the achievement list is replaced by the server's
    /// next one, which may already have come)
    pub fn reset_counters(&mut self) {
        self.synced = false;
        self.stats = Stats::default();
        self.bestiary.clear();
        self.maps.clear();
        self.cards.clear();
        self.storage_cards.clear();
        self.newly_done.clear();
        self.save_point = None;
        self.known.clear();
        self.fog_seeded = None;
        self.items.clear();
        self.storage_items.clear();
        self.drops = drops::ServerDrops::default();
    }

    /// fw: every map the world map shows unfogged: visited, and known from before the fog
    pub fn explored_maps(&self) -> impl Iterator<Item = &str> {
        self.maps.iter().chain(&self.known).map(String::as_str)
    }
}

/// What a goal needs that the Journal does not keep
#[derive(Debug, Clone, Copy, Default)]
pub struct GoalContext {
    pub base_level: u32,
    pub job_level: u32,
    pub zeny: i64,
    /// Different MVPs defeated (the bestiary's MVPs with a kill)
    pub mvps_beaten: usize,
}

/// fw: the longest map list of one `@journal seed` (rAthena drops a command's word past 126 characters)
const SEED_LINE: usize = 110;

/// What the client tells journal.txt (`@journal …`): each thing once, a few to a line
#[derive(Debug, Default)]
pub struct Reports {
    maps: HashSet<String>,
    seen: HashSet<u32>,
    cards: HashSet<u32>,
    /// jx: items reported this session
    items: HashSet<u32>,
    sets: u64,
    /// Cells walked not yet reported
    pub walked: u64,
    last_cell: Option<(String, (u16, u16))>,
    /// The character these are for (the client resets them for another)
    pub owner: Option<String>,
    /// When `@journal sync` was sent and how many times
    pub sync_sent: Option<(std::time::Instant, u8)>,
    /// The map last reported or walked on
    pub map: Option<String>,
    /// Frames since the last look at the monsters and the cards
    pub ticks: u32,
    /// fw: the seed of known maps was sent this session
    pub seed_sent: bool,
}

impl Reports {
    /// The commands for a map entered (once a session per map; the script keeps each once anyway)
    pub fn map(&mut self, map: &str, journal: &Journal) -> Option<String> {
        if map.is_empty() || journal.maps.iter().any(|m| m == map) || !self.maps.insert(map.to_string()) {
            return None;
        }
        Some(format!("map {map}"))
    }

    /// Monsters seen that the bestiary does not have: one command for up to 12 of them
    pub fn seen(&mut self, mobs: impl IntoIterator<Item = u32>, journal: &Journal) -> Option<String> {
        let mut new: Vec<u32> = mobs
            .into_iter()
            .filter(|id| !journal.met(*id) && !self.seen.contains(id))
            .collect();
        new.sort_unstable();
        new.dedup();
        new.truncate(12);
        if new.is_empty() {
            return None;
        }
        self.seen.extend(&new);
        Some(format!("seen {}", join(&new)))
    }

    /// Cards owned that the album does not have: one command for up to 12
    pub fn cards(&mut self, owned: impl IntoIterator<Item = u32>, journal: &Journal) -> Option<String> {
        let mut new: Vec<u32> = owned
            .into_iter()
            .filter(|id| !journal.cards.contains(id) && !self.cards.contains(id))
            .collect();
        new.sort_unstable();
        new.dedup();
        new.truncate(12);
        if new.is_empty() {
            return None;
        }
        self.cards.extend(&new);
        Some(format!("card {}", join(&new)))
    }

    /// jx: items owned that the Journal does not have: one command for up to 20 (the script keeps each once)
    pub fn items(&mut self, owned: impl IntoIterator<Item = u32>, journal: &Journal) -> Option<String> {
        let mut new: Vec<u32> = owned
            .into_iter()
            .filter(|id| *id > 0 && !journal.items.contains(id) && !self.items.contains(id))
            .collect();
        new.sort_unstable();
        new.dedup();
        new.truncate(20);
        if new.is_empty() {
            return None;
        }
        self.items.extend(&new);
        Some(format!("item {}", join(&new)))
    }

    /// Card sets complete now, when more than the save knows
    pub fn sets(&mut self, complete: u64, journal: &Journal) -> Option<String> {
        if complete <= journal.stats.sets || complete <= self.sets {
            return None;
        }
        self.sets = complete;
        Some(format!("sets {complete}"))
    }

    /// The player stands on `cell` of `map`: the steps since the last cell (a warp or a new map counts none)
    pub fn step(&mut self, map: &str, cell: (u16, u16)) {
        if let Some((m, last)) = &self.last_cell
            && m == map
        {
            let d = (last.0 as i32 - cell.0 as i32).abs().max((last.1 as i32 - cell.1 as i32).abs());
            // more than a few cells in one look is a teleport, not a walk
            if d <= 3 {
                self.walked += d as u64;
            }
        }
        self.last_cell = Some((map.to_string(), cell));
    }

    /// The walk command once `at_least` cells (or any, when `flush`) are waiting
    pub fn walk(&mut self, at_least: u64, flush: bool) -> Option<String> {
        if self.walked == 0 || (!flush && self.walked < at_least) {
            return None;
        }
        let n = std::mem::take(&mut self.walked);
        Some(format!("walk {n}"))
    }

    pub fn reset(&mut self) {
        *self = Reports::default();
    }

    /// fw: the commands that seed a character's known maps once (`seed a,b,..` a dozen to a line, then `seed done`),
    /// when the sync said it was not seeded yet; `maps` are the client's part (journal.txt adds the save point and the
    /// warper's unlocks itself)
    pub fn seed(&mut self, maps: &[String], journal: &Journal) -> Vec<String> {
        if self.seed_sent || !journal.synced || journal.fog_seeded != Some(false) {
            return Vec::new();
        }
        self.seed_sent = true;
        // rAthena hands a bound command each word of at most 126 characters (npc_do_atcmd_event): a longer list is lost
        let mut out: Vec<String> = Vec::new();
        let mut line = String::new();
        for m in maps {
            if !line.is_empty() && line.len() + 1 + m.len() > SEED_LINE {
                out.push(format!("seed {line}"));
                line.clear();
            }
            if !line.is_empty() {
                line.push(',');
            }
            line.push_str(m);
        }
        if !line.is_empty() {
            out.push(format!("seed {line}"));
        }
        out.push("seed done".to_string());
        out
    }
}

fn join(ids: &[u32]) -> String {
    ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}

/// Minutes as "12 h 05 min"
pub fn format_minutes(minutes: u64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    }
}

/// Unix seconds as a calendar day, "2026-11-11" (UTC)
pub fn format_day(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(id: u32) -> AchievementState {
        AchievementState { id, completed: true, completed_at: 1, ..Default::default() }
    }

    #[test]
    fn script_lines_fill_the_journal() {
        let mut j = Journal::default();
        assert!(j.apply_line("PRJ|s|kills=12;deaths=1;mvps=0;min=75;walk=300;zeny=4500;sets=0;since=1762819200"));
        assert!(j.apply_line("PRJ|k|1002:10,1063:2,1031:0"));
        assert!(j.apply_line("PRJ|m|prontera,prt_fild08"));
        assert!(j.apply_line("PRJ|p|prontera,156,191"));
        assert_eq!(j.save_point, Some(("prontera".to_string(), 156, 191)));
        assert!(j.apply_line("PRJ|p|bad"));
        assert_eq!(j.save_point, Some(("prontera".to_string(), 156, 191)), "a bad line keeps the last");
        assert!(j.apply_line("PRJ|c|4001,4005"));
        assert!(!j.synced);
        assert!(j.apply_line("PRJ|e"));
        assert!(j.synced);
        assert!(!j.apply_line("Welcome to PlayRO"));
        assert_eq!(j.stats.kills, 12);
        assert_eq!(j.stats.minutes, 75);
        assert_eq!(j.stats.since, 1_762_819_200);
        assert_eq!(j.defeated(1002), 10);
        assert!(j.met(1031) && j.defeated(1031) == 0);
        assert_eq!(j.kinds_defeated(), 2);
        assert_eq!(j.maps, vec!["prontera", "prt_fild08"]);
        assert!(j.cards.contains(&4005));
        // a later count never goes back, a later line adds
        j.apply_line("PRJ|k|1002:11");
        j.apply_line("PRJ|m|prontera");
        assert_eq!(j.defeated(1002), 11);
        assert_eq!(j.maps.len(), 2);
    }

    #[test]
    fn only_new_achievements_toast() {
        let mut j = Journal::default();
        // before the list: not news
        j.apply(JournalEvent::AchievementUpdated { entry: done(900_001), score: 10, level: 1 });
        assert!(j.take_newly_done().is_empty());
        j.apply(JournalEvent::AchievementList { entries: vec![done(900_001), done(120_001)], score: 20, level: 1 });
        j.apply(JournalEvent::AchievementUpdated { entry: done(900_001), score: 20, level: 1 });
        j.apply(JournalEvent::AchievementUpdated { entry: done(200_000), score: 30, level: 1 });
        let progress = AchievementState { id: 900_002, objectives: [5, 0, 0, 0, 0, 0, 0, 0, 0, 0], ..Default::default() };
        j.apply(JournalEvent::AchievementUpdated { entry: progress, score: 30, level: 1 });
        j.apply(JournalEvent::AchievementUpdated { entry: done(900_002), score: 40, level: 2 });
        // sx: a classic one (200000) is news too: its reward waits to be claimed
        assert_eq!(j.take_newly_done(), vec![200_000, 900_002]);
        assert_eq!(j.score, 40);
        assert!(j.is_done(900_002));
        assert_eq!(j.playro_done(), 2);
    }

    #[test]
    fn claims_wait_for_their_answer() {
        let mut j = Journal::default();
        j.apply(JournalEvent::AchievementList { entries: vec![done(120_001), done(200_000)], score: 20, level: 1 });
        assert!(j.unclaimed(120_001) && j.unclaimed(200_000) && !j.unclaimed(120_002));
        j.claiming.insert(120_001);
        j.claiming.insert(200_000);
        // refused: Claim comes back
        j.claim_answered(200_000, false);
        assert!(!j.claiming.contains(&200_000) && j.unclaimed(200_000));
        // an item's: the answer, then the entry's update with `rewarded`
        j.claim_answered(120_001, true);
        assert!(!j.unclaimed(120_001));
        // a title's: rAthena sends the whole list again instead
        j.claiming.insert(200_000);
        let claimed = AchievementState { rewarded: true, ..done(200_000) };
        j.apply(JournalEvent::AchievementList { entries: vec![done(120_001), claimed], score: 20, level: 1 });
        assert!(j.claiming.is_empty());
        assert_eq!(j.rewarded_ids(), vec![200_000]);
    }

    #[test]
    fn reports_say_each_thing_once() {
        let mut j = Journal::default();
        j.apply_line("PRJ|k|1002:3");
        j.apply_line("PRJ|m|prontera");
        let mut r = Reports::default();
        assert_eq!(r.map("prontera", &j), None);
        assert_eq!(r.map("prt_fild08", &j).as_deref(), Some("map prt_fild08"));
        assert_eq!(r.map("prt_fild08", &j), None);
        assert_eq!(r.seen([1002, 1063, 1063, 1031], &j).as_deref(), Some("seen 1031,1063"));
        assert_eq!(r.seen([1063], &j), None);
        assert_eq!(r.cards([4001], &j).as_deref(), Some("card 4001"));
        assert_eq!(r.cards([4001], &j), None);
        assert_eq!(r.sets(0, &j), None);
        assert_eq!(r.sets(1, &j).as_deref(), Some("sets 1"));
        assert_eq!(r.sets(1, &j), None);
    }

    #[test]
    fn known_maps_and_the_seed_flag_come_with_the_sync() {
        let mut j = Journal::default();
        j.apply_line("PRJ|s|kills=1;fw=0");
        j.apply_line("PRJ|m|prontera");
        j.apply_line("PRJ|f|payon,pay_fild01");
        j.apply_line("PRJ|f|payon");
        assert_eq!(j.known, vec!["payon", "pay_fild01"]);
        assert_eq!(j.fog_seeded, Some(false));
        let mut r = Reports::default();
        let maps = vec!["pay_fild01".to_string(); 20];
        assert!(r.seed(&maps, &j).is_empty(), "not before the sync's end");
        j.apply_line("PRJ|e");
        let cmds = r.seed(&maps, &j);
        assert_eq!(cmds.len(), 3, "{cmds:?}");
        assert!(cmds[0].starts_with("seed pay_fild01,") && cmds[2] == "seed done");
        assert!(cmds.iter().all(|c| c.len() - "seed ".len() <= SEED_LINE), "each list one word rAthena keeps: {cmds:?}");
        assert_eq!(cmds[..2].iter().map(|c| c.split(',').count()).sum::<usize>(), 20);
        assert!(r.seed(&maps, &j).is_empty(), "once");
        assert_eq!(j.explored_maps().collect::<Vec<_>>(), vec!["prontera", "payon", "pay_fild01"]);
        // a seeded character: nothing to send
        j.apply_line("PRJ|s|fw=1");
        let mut r = Reports::default();
        assert!(r.seed(&maps, &j).is_empty());
        j.reset_counters();
        assert!(j.known.is_empty() && j.fog_seeded.is_none());
    }

    #[test]
    fn items_and_drop_rates_come_from_the_script() {
        // jx: the items found (the sync, a report's answer), the server's rates per monster and its MVP adjustment
        let mut j = Journal::default();
        assert!(j.apply_line("PRJ|i|501,502,909"));
        assert!(j.apply_line("PRJ|i|909,7798"));
        assert_eq!(j.items.len(), 4);
        assert!(j.apply_line("PRJ|d|1002|909:7000,938:500,4001:1"));
        assert!(j.apply_line("PRJ|dm|300,1,10000,0"));
        assert_eq!(j.drops.rate(1002, 909), Some(7000));
        assert_eq!(j.drops.mvp.map(|m| m.rate), Some(300));
        let mut r = Reports::default();
        assert_eq!(r.items([909, 501, 1201, 0, 1201], &j).as_deref(), Some("item 1201"));
        assert_eq!(r.items([1201], &j), None, "each once a session");
        j.reset_counters();
        assert!(j.items.is_empty() && !j.drops.knows(1002));
    }

    #[test]
    fn walking_counts_cells_not_warps() {
        let mut r = Reports::default();
        r.step("prontera", (150, 150));
        r.step("prontera", (151, 151));
        r.step("prontera", (153, 151));
        r.step("prontera", (40, 40)); // teleport
        r.step("prontera", (40, 41));
        r.step("izlude", (40, 42)); // a new map
        assert_eq!(r.walked, 4);
        assert_eq!(r.walk(50, false), None);
        assert_eq!(r.walk(50, true).as_deref(), Some("walk 4"));
        assert_eq!(r.walk(50, true), None);
    }

    #[test]
    fn goals_read_the_counters() {
        let mut j = Journal::default();
        j.apply_line("PRJ|s|kills=150;min=61");
        j.apply_line("PRJ|m|a,b,c");
        let ctx = GoalContext { base_level: 42, job_level: 9, zeny: 1234, mvps_beaten: 2 };
        assert_eq!(j.goal_value("kills", &ctx), Some(150));
        assert_eq!(j.goal_value("maps", &ctx), Some(3));
        assert_eq!(j.goal_value("base", &ctx), Some(42));
        assert_eq!(j.goal_value("mvps", &ctx), Some(2));
        assert_eq!(j.goal_value("refine", &ctx), None);
    }

    #[test]
    fn days_and_minutes_read_well() {
        assert_eq!(format_day(0), "1970-01-01");
        assert_eq!(format_day(1_762_819_200), "2025-11-11");
        assert_eq!(format_minutes(5), "5 min");
        assert_eq!(format_minutes(125), "2 h 05 min");
    }
}

/// The bundled server's `db` folder (the working directory's on iOS, the Mac and the Deck; `NOSTALRE_ITEM_DB_DIR`
/// names another, as for the item database)
pub(crate) fn db_dir() -> Option<std::path::PathBuf> {
    if let Ok(dir) = std::env::var("NOSTALRE_ITEM_DB_DIR") {
        return Some(std::path::PathBuf::from(dir));
    }
    let dir = std::path::PathBuf::from("db");
    dir.join("re").is_dir().then_some(dir)
}

/// Reads something once on a thread of its own the first time it is asked (`None` until it is read)
pub(crate) struct Lazy<T: 'static> {
    cell: std::sync::OnceLock<Option<T>>,
    started: std::sync::Once,
}

impl<T: Send + Sync + 'static> Lazy<T> {
    pub(crate) const fn new() -> Self {
        Self { cell: std::sync::OnceLock::new(), started: std::sync::Once::new() }
    }

    pub(crate) fn get(&'static self, name: &'static str, load: fn() -> Option<T>) -> Option<&'static T> {
        if let Some(v) = self.cell.get() {
            return v.as_ref();
        }
        self.started.call_once(|| {
            std::thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let started = std::time::Instant::now();
                    let v = load();
                    tracing::info!("journal: {name} read in {:.0} ms ({})", started.elapsed().as_secs_f64() * 1000.0,
                        if v.is_some() { "ok" } else { "none" });
                    let _ = self.cell.set(v);
                })
                .ok();
        });
        None
    }
}
