//! d27 (TODO 15b/c): the targeted monster's matchup and the stat preview, asked of the embedded map server
//! (ios/servers/map_compare.cpp: nostalre_map_matchup / _matchedup, nostalre_map_stat_preview / _previewed), as
//! the gear comparison (compare.rs)

use nostalre_client::{MatchupResult, QueryHook, QueryHooks, StatPreview, StatusTotals};

#[repr(C)]
#[derive(Default)]
struct Matchup {
    status: i32,
    mob_id: i32,
    level: i32,
    def_ele: i32,
    ele_lv: i32,
    race: i32,
    size: i32,
    boss: i32,
    atk_ele: i32,
    attr_rate: i32,
    size_rate: i32,
    weapon: i32,
    hp: i32,
    max_hp: i32,
}

#[repr(C)]
#[derive(Default)]
struct Stat {
    status: i32,
    cost: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Totals {
    v: [i32; 15],
    stats: [i32; 6],
}

unsafe extern "C" {
    fn nostalre_map_matchup(gid: i32) -> u32;
    fn nostalre_map_matchedup(ticket: u32, out: *mut Matchup) -> i32;
    fn nostalre_map_stat_preview(index: i32, n: i32) -> u32;
    fn nostalre_map_stat_previewed(ticket: u32, out: *mut Stat, before: *mut Totals, after: *mut Totals) -> i32;
    fn nostalre_map_set_autoloot(rate: i32);
    fn nostalre_map_set_autoloot_filter(rate: i32, types: u16, ids: *const u32, n: i32);
}

/// d28: the Auto-loot setting: every drop to the bag (on) or on the ground (off)
fn autoloot(on: bool) {
    unsafe { nostalre_map_set_autoloot(if on { 10000 } else { 0 }) }
}

/// mG: Auto-loot with its filter (Settings › Gameplay › Auto-loot takes): the rate, rAthena's autoloottype bits, the
/// @alootid list
fn autoloot_filter(rate: i32, types: u16, ids: &[u32]) {
    unsafe { nostalre_map_set_autoloot_filter(rate, types, ids.as_ptr(), ids.len() as i32) }
}

fn totals(t: Totals) -> StatusTotals {
    let v = t.v;
    StatusTotals {
        atk1: v[0],
        atk2: v[1],
        matk1: v[2],
        matk2: v[3],
        def1: v[4],
        def2: v[5],
        mdef1: v[6],
        mdef2: v[7],
        hit: v[8],
        flee1: v[9],
        flee2: v[10],
        cri: v[11],
        amotion: v[12],
        max_hp: v[13],
        max_sp: v[14],
        stats: t.stats,
    }
}

fn matchup_submit(gid: &u32) -> u32 {
    unsafe { nostalre_map_matchup(*gid as i32) }
}

fn matchup_poll(ticket: u32) -> Option<MatchupResult> {
    let mut m = Matchup::default();
    if unsafe { nostalre_map_matchedup(ticket, &mut m) } == 0 {
        return None;
    }
    Some(MatchupResult {
        status: m.status,
        mob_id: m.mob_id,
        level: m.level,
        def_ele: m.def_ele,
        ele_lv: m.ele_lv,
        race: m.race,
        size: m.size,
        boss: m.boss != 0,
        atk_ele: m.atk_ele,
        attr_rate: m.attr_rate,
        size_rate: m.size_rate,
        weapon: m.weapon,
        hp: m.hp,
        max_hp: m.max_hp,
    })
}

fn stat_submit(key: &(u8, u8)) -> u32 {
    unsafe { nostalre_map_stat_preview(key.0 as i32, key.1 as i32) }
}

fn stat_poll(ticket: u32) -> Option<StatPreview> {
    let (mut s, mut b, mut a) = (Stat::default(), Totals::default(), Totals::default());
    if unsafe { nostalre_map_stat_previewed(ticket, &mut s, &mut b, &mut a) } == 0 {
        return None;
    }
    Some(StatPreview { status: s.status, cost: s.cost, before: totals(b), after: totals(a) })
}

pub fn hooks() -> QueryHooks {
    QueryHooks {
        matchup: QueryHook { submit: matchup_submit, poll: matchup_poll },
        stat: QueryHook { submit: stat_submit, poll: stat_poll },
        autoloot,
        autoloot_filter: Some(autoloot_filter),
    }
}
