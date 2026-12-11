//! fx1 (rv1 B4/B5, playtest 17 Nov 2026): the one action button's choice: Attack, Talk or Pick up.
//!
//! 1. The button always shows what a press will do (`decide`'s answer, drawn as icon and label).
//! 2. An explicit target wins: a monster is attacked, an NPC talked to, an item picked up.
//! 3. With none: a monster in reach is attacked (combat first); else the nearer of an item and an NPC in reach, an
//!    item first on a tie (a pickup is instant: the next press then talks).
//! 4. Pick up gathers every item in reach in one go (the client's queue), so a pile beside an NPC takes one press.
//! 5. The target cycle takes items and NPCs in reach while no monster is (`cycle_pool`).

/// What the button does
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    Attack,
    Talk,
    PickUp,
}

impl Act {
    /// The button's label
    pub fn label(self) -> &'static str {
        match self {
            Act::Attack => "Attack",
            Act::Talk => "Talk",
            Act::PickUp => "Pick up",
        }
    }
}

/// Something in reach the button could act on: what, which, how far (cells, Chebyshev)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Near {
    pub act: Act,
    pub id: u32,
    pub dist: i32,
}

/// Rule 2 then 3: the explicit target (still there), else a monster in reach (the nearest), else the nearer of an
/// item and an NPC, an item on a tie. None: nothing to act on (the button still reads Attack)
pub fn decide(target: Option<(Act, u32)>, near: &[Near]) -> Option<(Act, u32)> {
    if target.is_some() {
        return target;
    }
    if let Some(m) = near.iter().filter(|n| n.act == Act::Attack).min_by_key(|n| (n.dist, n.id)) {
        return Some((Act::Attack, m.id));
    }
    let tie = |a: Act| if a == Act::PickUp { 0 } else { 1 };
    near.iter()
        .filter(|n| n.act != Act::Attack)
        .min_by_key(|n| (n.dist, tie(n.act), n.id))
        .map(|n| (n.act, n.id))
}

/// Rule 5: what the target button cycles through: the monsters in reach, or, with none, the items and NPCs, nearest
/// first
pub fn cycle_pool(near: &[Near]) -> Vec<(Act, u32)> {
    let monsters = near.iter().any(|n| n.act == Act::Attack);
    let mut pool: Vec<&Near> = near.iter().filter(|n| (n.act == Act::Attack) == monsters).collect();
    pool.sort_by_key(|n| (n.dist, n.id));
    pool.into_iter().map(|n| (n.act, n.id)).collect()
}

/// Rule 3's order for the controller's soft target: monsters first, then items and NPCs by distance (an item first on
/// a tie), other players last. Lower is picked first
pub fn rank(act: Option<Act>) -> u8 {
    match act {
        Some(Act::Attack) => 0,
        Some(Act::PickUp | Act::Talk) => 1,
        None => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(act: Act, id: u32, dist: i32) -> Near {
        Near { act, id, dist }
    }

    #[test]
    fn an_explicit_target_wins() {
        // a targeted NPC with an item nearer: Talk
        let near = [n(Act::PickUp, 1, 1), n(Act::Talk, 2, 4)];
        assert_eq!(decide(Some((Act::Talk, 2)), &near), Some((Act::Talk, 2)));
        // a targeted item with a monster in reach: Pick up
        let near = [n(Act::Attack, 3, 2), n(Act::PickUp, 1, 3)];
        assert_eq!(decide(Some((Act::PickUp, 1)), &near), Some((Act::PickUp, 1)));
    }

    #[test]
    fn a_monster_in_reach_comes_first() {
        // monster and NPC: Attack, though the NPC is nearer
        let near = [n(Act::Talk, 2, 1), n(Act::Attack, 3, 6)];
        assert_eq!(decide(None, &near), Some((Act::Attack, 3)));
        // two monsters: the nearer
        let near = [n(Act::Attack, 3, 6), n(Act::Attack, 4, 2), n(Act::PickUp, 1, 1)];
        assert_eq!(decide(None, &near), Some((Act::Attack, 4)));
    }

    #[test]
    fn with_no_monster_the_nearer_of_item_and_npc_an_item_on_a_tie() {
        assert_eq!(decide(None, &[n(Act::PickUp, 1, 2), n(Act::Talk, 2, 2)]), Some((Act::PickUp, 1)));
        assert_eq!(decide(None, &[n(Act::Talk, 2, 2), n(Act::PickUp, 1, 2)]), Some((Act::PickUp, 1)));
        assert_eq!(decide(None, &[n(Act::PickUp, 1, 3), n(Act::Talk, 2, 1)]), Some((Act::Talk, 2)));
        assert_eq!(decide(None, &[n(Act::PickUp, 1, 1), n(Act::Talk, 2, 3)]), Some((Act::PickUp, 1)));
        assert_eq!(decide(None, &[]), None);
    }

    #[test]
    fn the_cycle_takes_items_and_npcs_only_without_monsters() {
        let near = [n(Act::Talk, 2, 1), n(Act::Attack, 3, 6), n(Act::PickUp, 1, 2)];
        assert_eq!(cycle_pool(&near), vec![(Act::Attack, 3)]);
        let near = [n(Act::Talk, 2, 3), n(Act::PickUp, 1, 2)];
        assert_eq!(cycle_pool(&near), vec![(Act::PickUp, 1), (Act::Talk, 2)]);
    }

    #[test]
    fn the_soft_target_ranks_monsters_first() {
        assert!(rank(Some(Act::Attack)) < rank(Some(Act::Talk)));
        assert_eq!(rank(Some(Act::Talk)), rank(Some(Act::PickUp)));
        assert!(rank(Some(Act::PickUp)) < rank(None));
    }
}
