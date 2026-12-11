//! au (d57l, ITEM-CONVENTIONS-SWEEP proposal 1): auto-potion. With HP (and, separately, SP) under a threshold the
//! player sets, the client drinks the best potion (best_potion: the smallest heal that covers what is missing, else
//! the strongest), as View + A / the potion button would. Client only: the use is the ordinary RequestUseItem, so
//! the server's own item delay and rules apply. Off by default (Settings › Gameplay › Auto-potion).
//!
//! What keeps it from spamming or wasting (the decision here, the client feeds it):
//! - one drink in flight per pool: after a drink it waits for the server's heal (the pool going up), a refusal, or
//!   `WAIT_MAX`; damage taken meanwhile does not count as the answer;
//! - at most one drink each `MIN_GAP` over both pools (HP first);
//! - a refused use (the item's delay, a state the server blocks) backs that pool off for `BACKOFF`;
//! - none while dead or blocked (sitting, vending, an NPC's dialog, storage, a trade, a shop: the client says);
//! - percent heals (Yggdrasil Berry and Seed) are never drunk automatically;
//! - nothing carried for a pool under its threshold: `Step::OutOf` once ("Out of potions"), not again until that
//!   pool has a potion again.
use crate::best_potion::{self, Pool};
use crate::item::Item;
use serde::{Deserialize, Serialize};

/// Settings › Gameplay › Auto-potion (config.json `auto_potion`, a new top-level key: an older build keeps it)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoPotionSettings {
    /// Drink for HP
    pub hp: bool,
    /// ... below this percent of Max HP (5 to 95)
    pub hp_below: u8,
    /// Drink for SP
    pub sp: bool,
    /// ... below this percent of Max SP (5 to 95)
    pub sp_below: u8,
}

impl Default for AutoPotionSettings {
    fn default() -> Self {
        Self { hp: false, hp_below: 40, sp: false, sp_below: 20 }
    }
}

/// The thresholds' range and step (the settings' sliders)
pub const BELOW_MIN: u8 = 5;
pub const BELOW_MAX: u8 = 95;
pub const BELOW_STEP: u8 = 5;

impl AutoPotionSettings {
    pub fn on(&self, pool: Pool) -> bool {
        match pool {
            Pool::Hp => self.hp,
            Pool::Sp => self.sp,
        }
    }

    pub fn set_on(&mut self, pool: Pool, on: bool) {
        match pool {
            Pool::Hp => self.hp = on,
            Pool::Sp => self.sp = on,
        }
    }

    /// The pool's threshold, kept in range
    pub fn below(&self, pool: Pool) -> u8 {
        let b = match pool {
            Pool::Hp => self.hp_below,
            Pool::Sp => self.sp_below,
        };
        b.clamp(BELOW_MIN, BELOW_MAX)
    }

    pub fn any(&self) -> bool {
        self.hp || self.sp
    }

    /// A short line for a toast or the log: "HP < 40%, SP < 20%", "off"
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.hp {
            parts.push(format!("HP < {}%", self.below(Pool::Hp)));
        }
        if self.sp {
            parts.push(format!("SP < {}%", self.below(Pool::Sp)));
        }
        if parts.is_empty() { "off".into() } else { parts.join(", ") }
    }
}

/// The least time between two automatic drinks (either pool), seconds
pub const MIN_GAP: f64 = 0.5;
/// How long a drink waits for the server's heal before another may go, seconds
pub const WAIT_MAX: f64 = 1.5;
/// How long a pool rests after the server refused a use, seconds
pub const BACKOFF: f64 = 2.0;

/// The character's pools now
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vitals {
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
}

impl Vitals {
    fn of(&self, pool: Pool) -> (u32, u32) {
        match pool {
            Pool::Hp => (self.hp, self.max_hp),
            Pool::Sp => (self.sp, self.max_sp),
        }
    }
}

/// What to do this frame
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Drink the best potion for this pool (the decision has noted it as sent)
    Drink(Pool),
    /// This pool is under its threshold with nothing to drink: say so (once)
    OutOf(Pool),
}

#[derive(Debug, Clone, Copy, Default)]
struct PoolState {
    /// A drink sent: when, and the pool's lowest value since (the heal is the pool rising above it)
    waiting: Option<(f64, u32)>,
    /// Refused: no drink before this
    rest_until: f64,
    /// "Out of potions" said for this run-out
    out_noted: bool,
}

/// The decision's memory (one per session; `reset` on a map change or a death)
#[derive(Debug, Clone, Default)]
pub struct AutoPotion {
    pools: [PoolState; 2],
    last_drink: Option<f64>,
}

fn slot(pool: Pool) -> usize {
    match pool {
        Pool::Hp => 0,
        Pool::Sp => 1,
    }
}

/// Under the threshold: `cur` below `below` percent of `max`
pub fn under(cur: u32, max: u32, below: u8) -> bool {
    max > 0 && (cur as u64) * 100 < (below as u64) * (max as u64)
}

impl AutoPotion {
    /// The step for now, if any. `blocked`: dead, sitting, vending, or a window the server refuses item use in;
    /// `carried(pool)`: something carried that auto-potion may drink for that pool
    pub fn decide(
        &mut self,
        settings: &AutoPotionSettings,
        v: Vitals,
        now: f64,
        blocked: bool,
        carried: impl Fn(Pool) -> bool,
    ) -> Option<Step> {
        // the answers first, whatever else holds: a heal that came (the pool went up), or the wait ran out
        for pool in [Pool::Hp, Pool::Sp] {
            let (cur, _) = v.of(pool);
            let st = &mut self.pools[slot(pool)];
            if let Some((t, low)) = st.waiting {
                if cur > low || now - t >= WAIT_MAX {
                    st.waiting = None;
                } else {
                    // damage while waiting: the heal is a rise from the lowest seen
                    st.waiting = Some((t, cur));
                }
            }
        }
        if blocked || v.hp == 0 || !settings.any() {
            return None;
        }
        for pool in [Pool::Hp, Pool::Sp] {
            if !settings.on(pool) {
                continue;
            }
            let (cur, max) = v.of(pool);
            if !under(cur, max, settings.below(pool)) {
                continue;
            }
            let st = &mut self.pools[slot(pool)];
            if st.waiting.is_some() || now < st.rest_until {
                continue;
            }
            if !carried(pool) {
                if !st.out_noted {
                    st.out_noted = true;
                    return Some(Step::OutOf(pool));
                }
                continue;
            }
            st.out_noted = false;
            if self.last_drink.is_some_and(|t| now - t < MIN_GAP) {
                return None;
            }
            st.waiting = Some((now, cur));
            self.last_drink = Some(now);
            return Some(Step::Drink(pool));
        }
        None
    }

    /// The server refused the drink for `pool` (its delay, a blocked state): that pool rests a while
    pub fn refused(&mut self, pool: Pool, now: f64) {
        let st = &mut self.pools[slot(pool)];
        st.waiting = None;
        st.rest_until = now + BACKOFF;
    }

    /// The drink for `pool` went nowhere (no item to send after all): no wait for an answer
    pub fn cancelled(&mut self, pool: Pool) {
        self.pools[slot(pool)].waiting = None;
    }

    /// A map change, a death, a respawn: nothing in flight (the out-of-potions note stays said)
    pub fn reset(&mut self) {
        for st in &mut self.pools {
            st.waiting = None;
            st.rest_until = 0.0;
        }
        self.last_drink = None;
    }
}

/// What auto-potion drinks for `pool` from `items`, `missing` short: best_potion's pick without the percent heals
/// (a Yggdrasil Berry is never drunk automatically)
pub fn pick<'a>(items: &'a [Item], missing: u32, heal_of: impl Fn(u32) -> Option<(f32, bool)>) -> Option<(&'a Item, f32)> {
    best_potion::pick(items, missing, |id| heal_of(id).filter(|(_, percent)| !percent))
}

/// The potion auto-potion would drink for a character now: (the item, its average heal, the points missing)
pub fn for_character(c: &crate::character::Character, pool: Pool) -> Option<(&Item, f32, u32)> {
    let (cur, max) = match pool {
        Pool::Hp => (c.hp, c.max_hp),
        Pool::Sp => (c.sp, c.max_sp),
    };
    let missing = max.saturating_sub(cur);
    let maxes = (c.max_hp, c.max_sp);
    pick(c.inventory.all_items(), missing, |id| best_potion::heal_of_db(id, pool, maxes)).map(|(i, a)| (i, a, missing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::ItemType;

    fn on(hp: Option<u8>, sp: Option<u8>) -> AutoPotionSettings {
        AutoPotionSettings { hp: hp.is_some(), hp_below: hp.unwrap_or(40), sp: sp.is_some(), sp_below: sp.unwrap_or(20) }
    }

    fn vit(hp: u32, sp: u32) -> Vitals {
        Vitals { hp, max_hp: 1000, sp, max_sp: 200 }
    }

    const ALL: fn(Pool) -> bool = |_| true;
    const NONE: fn(Pool) -> bool = |_| false;

    #[test]
    fn off_by_default_and_reads_old_and_new_configs() {
        let d = AutoPotionSettings::default();
        assert!(!d.hp && !d.sp);
        assert_eq!(d.summary(), "off");
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&d, vit(10, 1), 0.0, false, ALL), None);
        // a config with only part of the key (or none) reads with the defaults for the rest
        let s: AutoPotionSettings = serde_json::from_str(r#"{"hp":true}"#).unwrap();
        assert_eq!(s, AutoPotionSettings { hp: true, ..Default::default() });
        // a threshold out of range is kept in range
        let s = AutoPotionSettings { hp: true, hp_below: 0, sp: true, sp_below: 200 };
        assert_eq!((s.below(Pool::Hp), s.below(Pool::Sp)), (BELOW_MIN, BELOW_MAX));
        assert_eq!(on(Some(60), Some(30)).summary(), "HP < 60%, SP < 30%");
    }

    #[test]
    fn drinks_under_the_threshold_only() {
        let s = on(Some(60), None);
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(600, 200), 0.0, false, ALL), None, "at 60% exactly: not under");
        assert_eq!(a.decide(&s, vit(599, 200), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        assert!(under(1, 3, 34) && !under(1, 3, 33) && !under(0, 0, 50));
    }

    #[test]
    fn one_drink_in_flight_until_the_heal_comes() {
        let s = on(Some(60), None);
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(500, 200), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        // more damage before the heal: still waiting, even after the gap
        assert_eq!(a.decide(&s, vit(450, 200), 0.7, false, ALL), None);
        assert_eq!(a.decide(&s, vit(400, 200), 1.0, false, ALL), None);
        // the heal comes (the pool went up), still under: the next one
        assert_eq!(a.decide(&s, vit(455, 200), 1.1, false, ALL), Some(Step::Drink(Pool::Hp)));
        // no answer at all: another after WAIT_MAX
        assert_eq!(a.decide(&s, vit(455, 200), 1.1 + WAIT_MAX - 0.01, false, ALL), None);
        assert_eq!(a.decide(&s, vit(455, 200), 1.1 + WAIT_MAX, false, ALL), Some(Step::Drink(Pool::Hp)));
    }

    #[test]
    fn a_gap_between_any_two_drinks_hp_first() {
        let s = on(Some(60), Some(50));
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(100, 10), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        // SP is low too, but not in the same moment
        assert_eq!(a.decide(&s, vit(100, 10), 0.2, false, ALL), None);
        assert_eq!(a.decide(&s, vit(100, 10), MIN_GAP, false, ALL), Some(Step::Drink(Pool::Sp)));
    }

    #[test]
    fn heals_in_quick_succession_still_keep_the_gap() {
        let s = on(Some(60), None);
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(100, 200), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        assert_eq!(a.decide(&s, vit(155, 200), 0.1, false, ALL), None, "healed, but within the gap");
        assert_eq!(a.decide(&s, vit(155, 200), 0.5, false, ALL), Some(Step::Drink(Pool::Hp)));
    }

    #[test]
    fn a_refusal_rests_the_pool() {
        let s = on(Some(60), None);
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(100, 200), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        a.refused(Pool::Hp, 0.1);
        assert_eq!(a.decide(&s, vit(100, 200), 1.0, false, ALL), None);
        assert_eq!(a.decide(&s, vit(100, 200), 0.1 + BACKOFF, false, ALL), Some(Step::Drink(Pool::Hp)));
    }

    #[test]
    fn never_while_dead_or_blocked() {
        let s = on(Some(60), Some(60));
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(0, 10), 0.0, false, ALL), None, "dead");
        assert_eq!(a.decide(&s, vit(100, 10), 0.0, true, ALL), None, "sitting, vending, a dialog");
        assert_eq!(a.decide(&s, vit(100, 10), 0.0, false, ALL), Some(Step::Drink(Pool::Hp)));
    }

    #[test]
    fn out_of_potions_is_said_once_per_run_out() {
        let s = on(Some(60), None);
        let mut a = AutoPotion::default();
        assert_eq!(a.decide(&s, vit(100, 200), 0.0, false, NONE), Some(Step::OutOf(Pool::Hp)));
        assert_eq!(a.decide(&s, vit(90, 200), 1.0, false, NONE), None);
        assert_eq!(a.decide(&s, vit(80, 200), 5.0, false, NONE), None);
        // above the threshold and back under: still not said again
        assert_eq!(a.decide(&s, vit(900, 200), 6.0, false, NONE), None);
        assert_eq!(a.decide(&s, vit(80, 200), 7.0, false, NONE), None);
        // potions again (bought): drinks; run out again: said again
        assert_eq!(a.decide(&s, vit(80, 200), 8.0, false, ALL), Some(Step::Drink(Pool::Hp)));
        assert_eq!(a.decide(&s, vit(80, 200), 8.0 + WAIT_MAX, false, NONE), Some(Step::OutOf(Pool::Hp)));
        // HP out does not stop SP
        let s = on(Some(60), Some(60));
        let mut a = AutoPotion::default();
        let hp_only_out = |p: Pool| p == Pool::Sp;
        assert_eq!(a.decide(&s, vit(100, 10), 0.0, false, hp_only_out), Some(Step::OutOf(Pool::Hp)));
        assert_eq!(a.decide(&s, vit(100, 10), 0.0, false, hp_only_out), Some(Step::Drink(Pool::Sp)));
    }

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: ItemType::Healing,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: String::new(),
            resource_name: None,
        }
    }

    fn known(pool: Pool) -> impl Fn(u32) -> Option<(f32, bool)> {
        move |id| {
            let (hp, sp, p) = best_potion::expected(best_potion::known_script(id)?, (1000, 200))?;
            Some((if pool == Pool::Hp { hp } else { sp }, p))
        }
    }

    #[test]
    fn the_smallest_that_covers_and_never_a_berry() {
        let bag = vec![item(2, 501, 10), item(3, 503, 5), item(4, 504, 2), item(5, 607, 1)];
        let hp = known(Pool::Hp);
        // 40 missing: a Red Potion, not the White
        assert_eq!(pick(&bag, 40, &hp).map(|(i, _)| i.item_id), Some(501));
        // 150 missing: the Yellow (205), not the White (365)
        assert_eq!(pick(&bag, 150, &hp).map(|(i, _)| i.item_id), Some(503));
        // only a Berry: nothing (best potion's button would use it; auto-potion does not)
        assert!(pick(&[item(5, 607, 1)], 900, &hp).is_none());
        assert!(pick(&bag[..1], 30, known(Pool::Sp)).is_none());
    }
}
