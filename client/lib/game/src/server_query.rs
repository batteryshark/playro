//! d27 (TODO 15b, 15c): questions the client puts to the embedded map server, as gear comparison does
//! (compare.rs, ios/servers/map_compare.cpp): what the targeted monster is and how the character's attack meets it
//! (`MatchupResult`), and the character's totals with a stat raised (`StatPreview`). The host hands them over
//! (`QueryHooks`); the answers are kept while they are looked at and the character is unchanged (`Asked`).

use crate::compare::StatusTotals;
use std::collections::HashMap;
use std::hash::Hash;

/// The host's way to the map server for one kind of question
pub struct Hook<K, R> {
    pub submit: fn(&K) -> u32,
    pub poll: fn(u32) -> Option<R>,
}

impl<K, R> Clone for Hook<K, R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K, R> Copy for Hook<K, R> {}

/// What the targeted monster is and how the character's attack meets it (the server's own numbers)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MatchupResult {
    /// 0 done; 1 no character; 2 no such monster
    pub status: i32,
    pub mob_id: i32,
    pub level: i32,
    pub def_ele: i32,
    pub ele_lv: i32,
    pub race: i32,
    pub size: i32,
    pub boss: bool,
    /// The attack's element (the weapon's, an endow's, an arrow's)
    pub atk_ele: i32,
    /// attr_fix for the attack's element against the monster's, percent
    pub attr_rate: i32,
    /// The weapon's size modifier against the monster's size, percent
    pub size_rate: i32,
    /// rAthena's weapon type (W_*)
    pub weapon: i32,
    /// d27c: the monster's HP when asked (before any HP packet for it came)
    pub hp: i32,
    pub max_hp: i32,
}

impl MatchupResult {
    /// What the two together make of a normal attack's damage, percent
    pub fn total(&self) -> i32 {
        self.attr_rate * self.size_rate / 100
    }
}

/// The character's totals with a stat raised
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatPreview {
    /// 0 done; 1 no character; 2 past the stat's cap
    pub status: i32,
    pub cost: i32,
    pub before: StatusTotals,
    pub after: StatusTotals,
}

#[derive(Clone, Copy)]
pub struct QueryHooks {
    pub matchup: Hook<u32, MatchupResult>,
    /// (STR..LUK as 0..5, how many points)
    pub stat: Hook<(u8, u8), StatPreview>,
    /// d28: the Auto-loot setting on the character (on: every drop to the bag)
    pub autoloot: fn(bool),
    /// mG: what autoloot takes: (rate in 1/100 %, rAthena's `autoloottype` bits, its `autolootid` list); None: the
    /// host has only the on/off hook
    pub autoloot_filter: Option<fn(i32, u16, &[u32])>,
}

/// One kind of question: the keys drawn this frame, the answers kept for the character as it was asked
pub struct Asked<K, R> {
    wanted: Vec<K>,
    results: HashMap<K, (u64, R)>,
    pending: Option<(K, u64, u32)>,
}

impl<K, R> Default for Asked<K, R> {
    fn default() -> Self {
        Self { wanted: Vec::new(), results: HashMap::new(), pending: None }
    }
}

impl<K: Copy + Eq + Hash + std::fmt::Debug, R: Copy + std::fmt::Debug> Asked<K, R> {
    /// A screen shows `key`'s answer this frame: it, if the server gave one for the character as it is (`now`)
    pub fn want(&mut self, key: K, now: u64) -> Option<R> {
        if !self.wanted.contains(&key) {
            self.wanted.push(key);
        }
        self.results.get(&key).filter(|(f, _)| *f == now).map(|(_, r)| *r)
    }

    /// The last answer for `key`, even for the character as it was (while the new one is worked out)
    pub fn last(&self, key: K) -> Option<R> {
        self.results.get(&key).map(|(_, r)| *r)
    }

    /// Once a frame: takes the answer to the question sent, sends the next one without an answer
    pub fn tick(&mut self, hook: Option<Hook<K, R>>, now: u64, what: &str) {
        let wanted = std::mem::take(&mut self.wanted);
        let Some(hook) = hook else { return };
        if let Some((key, f, ticket)) = self.pending {
            match (hook.poll)(ticket) {
                Some(r) => {
                    tracing::info!("{what}: {key:?} -> {r:?}");
                    self.results.insert(key, (f, r));
                    self.pending = None;
                }
                None => return,
            }
        }
        if !wanted.is_empty() {
            self.results.retain(|k, _| wanted.contains(k));
        }
        if let Some(key) = wanted.iter().find(|k| self.results.get(k).is_none_or(|(f, _)| *f != now)) {
            let ticket = (hook.submit)(key);
            self.pending = Some((*key, now, ticket));
        }
    }
}

/// rAthena's element names (`e_element`), as the client says them
pub fn element_name(e: i32) -> &'static str {
    match e {
        0 => "Neutral",
        1 => "Water",
        2 => "Earth",
        3 => "Fire",
        4 => "Wind",
        5 => "Poison",
        6 => "Holy",
        7 => "Shadow",
        8 => "Ghost",
        9 => "Undead",
        _ => "?",
    }
}

/// rAthena's races (`e_race`)
pub fn race_name(r: i32) -> &'static str {
    match r {
        0 => "Formless",
        1 => "Undead",
        2 => "Brute",
        3 => "Plant",
        4 => "Insect",
        5 => "Fish",
        6 => "Demon",
        7 => "Demi-Human",
        8 => "Angel",
        9 => "Dragon",
        10 => "Human",
        11 => "Doram",
        _ => "?",
    }
}

pub fn size_name(s: i32) -> &'static str {
    match s {
        0 => "Small",
        1 => "Medium",
        2 => "Large",
        _ => "?",
    }
}

/// rAthena's weapon types (`weapon_type`)
pub fn weapon_name(w: i32) -> &'static str {
    match w {
        0 => "Bare hands",
        1 => "Dagger",
        2 => "One-handed sword",
        3 => "Two-handed sword",
        4 => "One-handed spear",
        5 => "Two-handed spear",
        6 => "One-handed axe",
        7 => "Two-handed axe",
        8 => "Mace",
        9 => "Two-handed mace",
        10 => "Staff",
        11 => "Bow",
        12 => "Knuckle",
        13 => "Instrument",
        14 => "Whip",
        15 => "Book",
        16 => "Katar",
        17 => "Revolver",
        18 => "Rifle",
        19 => "Gatling gun",
        20 => "Shotgun",
        21 => "Grenade launcher",
        22 => "Huuma shuriken",
        23 => "Two-handed staff",
        _ => "Weapon",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_sent_once_and_its_answer_kept() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static SENT: AtomicU32 = AtomicU32::new(0);
        fn submit(_: &u32) -> u32 {
            SENT.fetch_add(1, Ordering::SeqCst) + 1
        }
        fn poll(_: u32) -> Option<MatchupResult> {
            Some(MatchupResult { attr_rate: 150, size_rate: 75, ..Default::default() })
        }
        let hook = Hook { submit, poll };
        let mut a: Asked<u32, MatchupResult> = Asked::default();
        assert!(a.want(7, 1).is_none());
        a.tick(Some(hook), 1, "t");
        assert!(a.want(7, 1).is_none());
        a.tick(Some(hook), 1, "t");
        let r = a.want(7, 1).unwrap();
        assert_eq!(r.total(), 112);
        a.tick(Some(hook), 1, "t");
        assert_eq!(SENT.load(Ordering::SeqCst), 1);
        assert_eq!(element_name(8), "Ghost");
        assert_eq!(race_name(1), "Undead");
    }
}
