//! PlayRO rt: a route's walk keeps off the warps that are not its own.
//!
//! rAthena fires a warp on any cell of its touch area (npc.cpp `npc_touch_areanpc`: x-xs..x+xs, y-ys..y+ys), on every
//! step. A leg walked along the map's shortest path can cross a door on the way to its own exit: Prontera 168,190 to
//! Prontera Field 6 went east over `prt08` (204,192, span 2,2) into prt_in, and back out the same way (jx, d57h).
//!
//! So each leg's path is planned on the map with every other portal's touch area taken out ([`KeepOff::path`]), and
//! each move sent along it reaches only as far as the server's own path can go without touching one
//! ([`next_clear_waypoint`]): the server plans its own path to the move's end and knows nothing of ours.
//!
//! Left in: the leg's own exit, any portal to the same map as it (a door beside it), a portal under the player (he
//! stands there without being taken) and one over the leg's end.

use std::collections::HashSet;

use super::grid::{next_waypoint, WalkGrid};
use super::route::{Hop, Leg};
use super::world::World;

/// The touch areas a leg's walk keeps off: (x0, y0, x1, y1), both corners in
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeepOff {
    areas: Vec<(u16, u16, u16, u16)>,
}

fn inside(a: &(u16, u16, u16, u16), c: (u16, u16)) -> bool {
    c.0 >= a.0 && c.0 <= a.2 && c.1 >= a.1 && c.1 <= a.3
}

impl KeepOff {
    /// From touch areas (tests, and a caller that knows its own)
    pub fn new(areas: Vec<(u16, u16, u16, u16)>) -> Self {
        Self { areas }
    }

    /// The portals of `leg`'s map to keep off while walking it from `at`; `mods`: the server's PlayRO mods (a
    /// portal of a mod it lacks is not there), None: every one
    pub fn for_leg(world: &World, leg: &Leg, at: (u16, u16), mods: Option<&HashSet<String>>) -> Self {
        let exit_map = match &leg.hop {
            Hop::Portal { to } => Some(to.map.as_str()),
            _ => None,
        };
        let areas = world
            .links
            .iter()
            .filter(|l| l.from.map == leg.map)
            .filter(|l| match (&l.mod_id, mods) {
                (Some(m), Some(mods)) => mods.contains(m),
                _ => true,
            })
            .filter_map(|l| l.touch.map(|t| (t, l.to.map.as_str())))
            .filter(|(t, to)| !inside(t, at) && !inside(t, leg.to) && Some(*to) != exit_map)
            .map(|(t, _)| t)
            .collect();
        Self { areas }
    }

    pub fn areas(&self) -> &[(u16, u16, u16, u16)] {
        &self.areas
    }

    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    /// Whether a step onto `c` fires a portal kept off
    pub fn blocks(&self, c: (u16, u16)) -> bool {
        self.areas.iter().any(|a| inside(a, c))
    }

    /// Whether the rectangle `a`..`b` (both corners in) holds no cell kept off: a move from `a` to `b` the server
    /// walks its own way stays off them (on open ground its path keeps inside that rectangle)
    pub fn clear(&self, a: (u16, u16), b: (u16, u16)) -> bool {
        let r = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
        !self.areas.iter().any(|k| k.0 <= r.2 && r.0 <= k.2 && k.1 <= r.3 && r.1 <= k.3)
    }

    /// The map's cells with the areas kept off taken out
    pub fn grid(&self, g: &WalkGrid) -> WalkGrid {
        g.without(|x, y| self.blocks((x, y)))
    }

    /// The leg's walk from `from` to `to` keeping off the areas; when none does (a corridor only a door's cells
    /// join) the plain shortest walk, flagged false
    pub fn path(&self, g: &WalkGrid, from: (u16, u16), to: (u16, u16)) -> Option<(Vec<(u16, u16)>, bool)> {
        if !self.is_empty()
            && let Some(p) = self.grid(g).path(from, to)
        {
            return Some((p, true));
        }
        g.path(from, to).map(|p| (p, self.is_empty()))
    }
}

/// How far along `path` to send the next move: as [`next_waypoint`], but no farther than a move whose rectangle
/// from `at` is clear of the areas kept off (at least one cell on). The index into `path`.
pub fn next_clear_waypoint(path: &[(u16, u16)], at: (u16, u16), max_step: usize, keep: &KeepOff) -> usize {
    let far = next_waypoint(path, at, max_step);
    if keep.is_empty() || path.is_empty() {
        return far;
    }
    let here = next_waypoint(path, at, 0);
    (here + 1..=far).rev().find(|&i| keep.clear(at, path[i])).unwrap_or((here + 1).min(path.len() - 1))
}

/// Where a route went: the map its leg's hop was to land on, and the map the player is on now. A landing
/// elsewhere (a door crossed by the way, a warper's other row) is a detour: the walk plans again from there, and
/// after `MAX` of them in one walk it stops rather than go round in circles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detours {
    pub count: u8,
}

impl Detours {
    pub const MAX: u8 = 3;

    /// A map change: whether it was a detour (counted)
    pub fn landed(&mut self, expected: Option<&str>, here: &str) -> bool {
        let detour = expected.is_some_and(|e| e != here);
        if detour {
            self.count += 1;
        }
        detour
    }

    pub fn too_many(&self) -> bool {
        self.count >= Self::MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::route::Place;

    /// A street 40 wide, a door's touch area (5x5, like prt08) in its middle row, the way east past it
    fn street() -> WalkGrid {
        WalkGrid::from_rows(&[".".repeat(40).as_str(); 15])
    }

    fn crosses(path: &[(u16, u16)], keep: &KeepOff) -> bool {
        path.iter().any(|&c| keep.blocks(c))
    }

    #[test]
    fn a_legs_walk_goes_round_a_door_not_its_own() {
        // rt (jx): the shortest walk from (2,7) to the exit at (38,7) goes straight over the door at 20,7
        let g = street();
        let keep = KeepOff::new(vec![(18, 5, 22, 9)]);
        let plain = g.path((2, 7), (38, 7)).unwrap();
        assert!(crosses(&plain, &keep), "the old walk crosses the door");
        let (p, kept) = keep.path(&g, (2, 7), (38, 7)).unwrap();
        assert!(kept);
        assert!(!crosses(&p, &keep), "{p:?}");
        assert_eq!((p.first(), p.last()), (Some(&(2, 7)), Some(&(38, 7))));
    }

    #[test]
    fn a_door_that_closes_the_only_way_falls_back_to_the_plain_walk() {
        let g = WalkGrid::from_rows(&["#####", ".....", "#####"]);
        let keep = KeepOff::new(vec![(2, 1, 2, 1)]);
        let (p, kept) = keep.path(&g, (0, 1), (4, 1)).unwrap();
        assert!(!kept);
        assert_eq!(p.len(), 5);
    }

    #[test]
    fn moves_stop_short_of_a_rectangle_that_holds_a_door() {
        let g = street();
        let keep = KeepOff::new(vec![(18, 5, 22, 9)]);
        let (p, _) = keep.path(&g, (2, 7), (38, 7)).unwrap();
        let mut at = (2, 7);
        let mut moves = 0;
        while at != (38, 7) {
            let i = next_clear_waypoint(&p, at, 12, &keep);
            let wp = p[i];
            assert!(keep.clear(at, wp), "a move from {at:?} to {wp:?} spans the door");
            assert_ne!(wp, at);
            at = wp;
            moves += 1;
            assert!(moves < 40);
        }
        // the old moves (12 cells along the path, whatever lies between) span the door: the server cuts across it
        let mut at = (2, 7);
        let mut spans = false;
        while at != (38, 7) {
            let wp = p[next_waypoint(&p, at, 12)];
            spans |= !keep.clear(at, wp);
            at = wp;
        }
        assert!(spans);
    }

    #[test]
    fn the_legs_own_exit_its_neighbours_and_the_cell_underfoot_are_left_in() {
        let w = World::parse(
            "M a 40 15\nM b 10 10\nM c 10 10\nM in 10 10\n\
             W a 39 7 0 b 1 1 0 39 7 0 2\n\
             W a 39 2 0 b 1 5 0 39 2 0 1\n\
             W a 20 7 0 in 1 1 0 20 7 2 2\n\
             W a 2 7 0 c 1 1 0 2 7 1 1\n\
             W@closed-fields a 30 2 0 c 1 1 0 30 2 1 1\n",
        );
        let leg = Leg { map: "a".into(), from: (2, 7), to: (39, 7), hop: Hop::Portal { to: Place::new("b", 1, 1) } };
        let keep = KeepOff::for_leg(&w, &leg, (2, 7), None);
        // kept off: the door to `in` and the closed field's portal (every mod while the server is not known)
        assert_eq!(keep.areas(), &[(18, 5, 22, 9), (29, 1, 31, 3)]);
        // a server without closed-fields has no such portal
        let keep = KeepOff::for_leg(&w, &leg, (2, 7), Some(&HashSet::new()));
        assert_eq!(keep.areas(), &[(18, 5, 22, 9)]);
        // walking to the goal on the map: every portal but the one underfoot
        let arrive = Leg { map: "a".into(), from: (2, 7), to: (10, 7), hop: Hop::Arrive };
        assert_eq!(KeepOff::for_leg(&w, &arrive, (2, 7), Some(&HashSet::new())).areas().len(), 3);
    }

    #[test]
    fn prontera_east_keeps_off_the_door_prt08() {
        // rt (jx): the leg from Prontera 168,190 to Prontera Field 6 keeps off prt08 (202..206 x 190..194)
        let w = World::shipped();
        let exit = w.links.iter().find(|l| l.from.map == "prontera" && l.to.map == "prt_fild06").expect("the east gate");
        let leg = Leg {
            map: "prontera".into(),
            from: (168, 190),
            to: (exit.from.x, exit.from.y),
            hop: Hop::Portal { to: Place::new("prt_fild06", exit.to.x, exit.to.y) },
        };
        let keep = KeepOff::for_leg(w, &leg, (168, 190), None);
        assert!(keep.blocks((204, 192)) && keep.blocks((202, 190)) && keep.blocks((206, 194)));
        assert!(!keep.blocks(leg.to), "its own exit");
        assert!(!keep.clear((168, 190), (210, 192)), "a straight move east spans the door");
    }

    #[test]
    fn a_landing_elsewhere_is_a_detour_and_three_stop_the_walk() {
        let mut d = Detours::default();
        assert!(!d.landed(Some("prt_fild06"), "prt_fild06"));
        assert!(!d.landed(None, "prontera"), "the first plan");
        assert!(d.landed(Some("prt_fild06"), "prt_in"));
        assert!(!d.too_many());
        d.landed(Some("prontera"), "prt_in");
        d.landed(Some("prontera"), "prt_in");
        assert!(d.too_many());
    }
}
