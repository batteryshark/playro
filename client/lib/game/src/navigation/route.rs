//! PlayRO mD: the route finder. `route(world, from, to, options, grids)` finds the shortest way from a cell of one
//! map to a cell of another (or the same) map, through warp portals and, when allowed, a Kafra's teleport or a PlayRO
//! warper, and returns it as legs: walk on this map from here to there, then take this way to the next map.
//!
//! The maps between are judged from the table's walk areas (world.txt); the start and goal maps from their own cells
//! when `grids` gives them (the client: the map it stands on, from its .gat), so a portal across a wall is not taken.
//! Costs are in tenths of a cell walked (a straight step 10, a diagonal 14): a portal costs a few cells more (the map
//! loads), a Kafra or a warper a lot more (their dialog), so walking wins unless it is far longer.
//!
//! See docs/modern/mD.md (PlayRO repo) for the API as other tracks use it (mE's "travel to pin").

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::Arc;

use super::grid::{octile, WalkGrid};
use super::world::{LinkKind, Spot, World};

/// A cell of a map
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub map: String,
    pub x: u16,
    pub y: u16,
}

impl Place {
    pub fn new(map: &str, x: u16, y: u16) -> Self {
        Self { map: bare_map(map), x, y }
    }
}

/// A map's name as the table keeps it: lowercase, no .gat / .rsw
pub fn bare_map(map: &str) -> String {
    let m = map.trim().to_ascii_lowercase();
    m.strip_suffix(".gat").or_else(|| m.strip_suffix(".rsw")).unwrap_or(&m).to_string()
}

/// What a route may use besides walking and portals
#[derive(Debug, Clone, Default)]
pub struct RouteOptions {
    /// Kafra teleports (they cost zeny)
    pub kafra: bool,
    /// PlayRO warpers
    pub warper: bool,
    /// The warper destinations the character has unlocked (maps); None: every one
    pub unlocked: Option<HashSet<String>>,
    /// sr: the server's PlayRO mods (its capability handshake); a portal or teleport of another mod is left out.
    /// None: every one (not known yet)
    pub mods: Option<HashSet<String>>,
}

impl RouteOptions {
    /// Walking and portals only
    pub fn walking() -> Self {
        Self::default()
    }
    /// Everything: Kafras and warpers too
    pub fn all() -> Self {
        Self { kafra: true, warper: true, unlocked: None, mods: None }
    }
}

/// How a leg ends
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hop {
    /// At the goal
    Arrive,
    /// Walk onto the portal at the leg's end: it takes you to `to`
    Portal { to: Place },
    /// Talk to the Kafra at the leg's end, Teleport, `label` (zeny)
    Kafra { to: Place, zeny: u32, label: String },
    /// Talk to the warper at the leg's end, pick `label`
    Warper { to: Place, label: String },
}

impl Hop {
    /// Where the hop lands
    pub fn lands(&self) -> Option<&Place> {
        match self {
            Hop::Arrive => None,
            Hop::Portal { to } | Hop::Kafra { to, .. } | Hop::Warper { to, .. } => Some(to),
        }
    }
}

/// One map of a route: walk from `from` to `to` on `map`, then `hop`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leg {
    pub map: String,
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub hop: Hop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub legs: Vec<Leg>,
    /// In tenths of a cell walked (portals, Kafras and warpers counted at their fixed costs)
    pub cost: u32,
}

impl Route {
    /// The maps it passes through, the first and the last included
    pub fn maps(&self) -> Vec<&str> {
        self.legs.iter().map(|l| l.map.as_str()).collect()
    }
    /// Cells to walk in all (estimated on the maps between)
    pub fn cells(&self) -> u32 {
        self.legs.iter().map(|l| octile(l.to.0 as i32 - l.from.0 as i32, l.to.1 as i32 - l.from.1 as i32) / 10).sum()
    }
}

/// A portal's cost over the cells walked to it: a map loads (tenths of a cell)
pub const PORTAL_COST: u32 = 50;
/// A Kafra's teleport: her dialog and the zeny
pub const KAFRA_COST: u32 = 900;
/// A warper's: its dialog
pub const WARPER_COST: u32 = 700;
/// How far a goal on a cell that cannot be walked looks for one that can
const GOAL_RADIUS: u16 = 4;

/// The maps the route finder may read cells of (the start and goal maps); None: judged from the table
pub type Grids<'a> = &'a dyn Fn(&str) -> Option<Arc<WalkGrid>>;

/// No grids: every map judged from the table
pub fn no_grids(_: &str) -> Option<Arc<WalkGrid>> {
    None
}

#[derive(Clone, Copy, Debug)]
enum Via {
    Start,
    Link(usize),
    Warper { warper: usize, dest: usize },
}

struct Point {
    map: String,
    x: u16,
    y: u16,
    /// The table's walk area (-1 unknown: the start, or a goal)
    area: i32,
    via: Via,
}

/// Finds the cheapest way from `from` to `to`; None when there is none (or a map is unknown to the table and they
/// are not on one walk area of one map)
pub fn route(world: &World, from: &Place, to: &Place, options: &RouteOptions, grids: Grids) -> Option<Route> {
    let from = Place::new(&from.map, from.x, from.y);
    let mut to = Place::new(&to.map, to.x, to.y);
    let from_grid = grids(&from.map);
    let to_grid = if to.map == from.map { from_grid.clone() } else { grids(&to.map) };
    if let Some(g) = &to_grid
        && let Some((x, y)) = g.nearest_walkable(to.x, to.y, GOAL_RADIUS)
    {
        to.x = x;
        to.y = y;
    }
    // Two cells of one map: are they on one walk area? (the start's and goal's maps by their cells when known)
    let joined = |map: &str, a: (u16, u16, i32), b: (u16, u16, i32)| -> bool {
        let grid = if map == from.map { from_grid.as_deref() } else if map == to.map { to_grid.as_deref() } else { None };
        if let Some(g) = grid {
            let near = |c: (u16, u16, i32)| g.nearest_walkable(c.0, c.1, 2).unwrap_or((c.0, c.1));
            return g.connected(near(a), near(b));
        }
        a.2 < 0 || b.2 < 0 || a.2 == b.2
    };

    // the table's exits by map: links (portals, Kafras) and warpers
    let mut exits: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, l) in world.links.iter().enumerate() {
        if matches!(l.kind, LinkKind::Kafra { .. }) && !options.kafra {
            continue;
        }
        // sr: a portal a PlayRO mod adds, on a server without it
        if let (Some(m), Some(mods)) = (&l.mod_id, &options.mods)
            && !mods.contains(m)
        {
            continue;
        }
        exits.entry(l.from.map.as_str()).or_default().push(i);
    }
    let mut warpers: HashMap<&str, Vec<usize>> = HashMap::new();
    if options.warper {
        for (i, w) in world.warpers.iter().enumerate() {
            warpers.entry(w.map.as_str()).or_default().push(i);
        }
    }
    let dests: Vec<usize> = (0..world.destinations.len())
        .filter(|&d| {
            let m = &world.destinations[d].spot.map;
            options.unlocked.as_ref().is_none_or(|u| u.contains(m))
        })
        .collect();

    let mut points = vec![Point { map: from.map.clone(), x: from.x, y: from.y, area: -1, via: Via::Start }];
    let mut best: Vec<u32> = vec![0];
    let mut prev: Vec<usize> = vec![usize::MAX];
    let mut seen_link: HashMap<usize, usize> = HashMap::new();
    let mut seen_dest: HashMap<usize, usize> = HashMap::new();
    // the heap: (cost, point) and the goal as point usize::MAX
    let mut open = BinaryHeap::new();
    open.push(Reverse((0u32, 0usize)));
    let mut goal: Option<(u32, usize)> = None;
    let dist = |a: (u16, u16), b: (u16, u16)| octile(a.0 as i32 - b.0 as i32, a.1 as i32 - b.1 as i32);

    while let Some(Reverse((cost, p))) = open.pop() {
        if p == usize::MAX {
            break;
        }
        if cost > best[p] {
            continue;
        }
        if goal.is_some_and(|(c, _)| c <= cost) {
            break;
        }
        let (map, here) = (points[p].map.clone(), (points[p].x, points[p].y, points[p].area));
        if map == to.map && joined(&map, here, (to.x, to.y, -1)) {
            let c = cost + dist((here.0, here.1), (to.x, to.y));
            if goal.is_none_or(|(g, _)| c < g) {
                goal = Some((c, p));
                open.push(Reverse((c, usize::MAX)));
            }
        }
        let reach = |spot: &Spot, extra: u32| cost + dist((here.0, here.1), (spot.x, spot.y)) + extra;
        let mut pushes: Vec<(Spot, u32, Via)> = Vec::new();
        for &i in exits.get(map.as_str()).map(|v| v.as_slice()).unwrap_or(&[]) {
            let l = &world.links[i];
            if !joined(&map, here, (l.from.x, l.from.y, l.from.area)) {
                continue;
            }
            let extra = match l.kind {
                LinkKind::Portal => PORTAL_COST,
                _ => KAFRA_COST,
            };
            pushes.push((l.to.clone(), reach(&l.from, extra), Via::Link(i)));
        }
        for &w in warpers.get(map.as_str()).map(|v| v.as_slice()).unwrap_or(&[]) {
            let ws = &world.warpers[w];
            if !joined(&map, here, (ws.x, ws.y, ws.area)) {
                continue;
            }
            for &d in &dests {
                let via = Via::Warper { warper: w, dest: d };
                pushes.push((world.destinations[d].spot.clone(), reach(ws, WARPER_COST), via));
            }
        }
        for (spot, c, via) in pushes {
            let slot = match via {
                Via::Link(i) => seen_link.get(&i).copied(),
                Via::Warper { dest, .. } => seen_dest.get(&dest).copied(),
                Via::Start => None,
            };
            let q = match slot {
                Some(q) if best[q] <= c => continue,
                Some(q) => {
                    best[q] = c;
                    prev[q] = p;
                    points[q].via = via;
                    q
                }
                None => {
                    points.push(Point { map: spot.map.clone(), x: spot.x, y: spot.y, area: spot.area, via });
                    best.push(c);
                    prev.push(p);
                    let q = points.len() - 1;
                    match via {
                        Via::Link(i) => {
                            seen_link.insert(i, q);
                        }
                        Via::Warper { dest, .. } => {
                            seen_dest.insert(dest, q);
                        }
                        Via::Start => {}
                    }
                    q
                }
            };
            open.push(Reverse((c, q)));
        }
    }

    let (cost, last) = goal?;
    // back from the goal: each point's way in is the previous leg's hop
    let mut chain = vec![last];
    while prev[*chain.last().unwrap()] != usize::MAX {
        chain.push(prev[*chain.last().unwrap()]);
    }
    chain.reverse();
    let mut legs = Vec::new();
    for (k, &p) in chain.iter().enumerate() {
        let pt = &points[p];
        let (end, hop) = match chain.get(k + 1).map(|&q| points[q].via) {
            None => ((to.x, to.y), Hop::Arrive),
            Some(Via::Link(i)) => {
                let l = &world.links[i];
                let land = Place::new(&l.to.map, l.to.x, l.to.y);
                let hop = match &l.kind {
                    LinkKind::Portal => Hop::Portal { to: land },
                    LinkKind::Kafra { zeny, label } => Hop::Kafra { to: land, zeny: *zeny, label: label.clone() },
                    LinkKind::Warper { label } => Hop::Warper { to: land, label: label.clone() },
                };
                ((l.from.x, l.from.y), hop)
            }
            Some(Via::Warper { warper, dest }) => {
                let (w, d) = (&world.warpers[warper], &world.destinations[dest]);
                let land = Place::new(&d.spot.map, d.spot.x, d.spot.y);
                ((w.x, w.y), Hop::Warper { to: land, label: d.menu_path() })
            }
            Some(Via::Start) => unreachable!(),
        };
        legs.push(Leg { map: pt.map.clone(), from: (pt.x, pt.y), to: end, hop });
    }
    Some(Route { legs, cost })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(text: &str) -> World {
        World::parse(text)
    }

    #[test]
    fn walks_on_one_map_when_it_can() {
        let w = world("M a 20 20\n");
        let r = route(&w, &Place::new("a", 1, 1), &Place::new("a", 10, 5), &RouteOptions::walking(), &no_grids).unwrap();
        assert_eq!(r.legs.len(), 1);
        assert_eq!(r.legs[0].from, (1, 1));
        assert_eq!(r.legs[0].to, (10, 5));
        assert_eq!(r.legs[0].hop, Hop::Arrive);
    }

    #[test]
    fn crosses_maps_through_portals_in_order() {
        let w = world("M a 20 20\nM b 20 20\nM c 20 20\nW a 19 10 0 b 1 10 0\nW b 19 10 0 c 1 10 0\nW b 1 9 0 a 18 10 0\n");
        let r = route(&w, &Place::new("a", 2, 10), &Place::new("c", 10, 10), &RouteOptions::walking(), &no_grids).unwrap();
        assert_eq!(r.maps(), vec!["a", "b", "c"]);
        assert_eq!(r.legs[0].to, (19, 10));
        assert_eq!(r.legs[0].hop, Hop::Portal { to: Place::new("b", 1, 10) });
        assert_eq!(r.legs[1].from, (1, 10));
        assert_eq!(r.legs[1].to, (19, 10));
        assert_eq!(r.legs[2].to, (10, 10));
        assert_eq!(r.legs[2].hop, Hop::Arrive);
    }

    #[test]
    fn a_portal_in_another_walk_area_is_not_taken() {
        // b's west half (area 0) and east half (area 1) are not joined: c is reached only by the long way round d
        let w = world(
            "M a 20 20\nM b 20 20\nM c 20 20\nM d 20 20\n\
             W a 19 10 0 b 1 10 0\nW b 19 10 1 c 1 10 0\n\
             W a 10 19 0 d 10 1 0\nW d 10 19 0 c 10 1 0\n",
        );
        let r = route(&w, &Place::new("a", 10, 10), &Place::new("c", 10, 10), &RouteOptions::walking(), &no_grids).unwrap();
        assert_eq!(r.maps(), vec!["a", "d", "c"]);
    }

    #[test]
    fn the_start_maps_cells_decide_which_portals_it_reaches() {
        // the table says one area, but the map the player stands on has a wall: the east portal is out of reach
        let w = world("M a 5 3\nM b 20 20\nM c 20 20\nW a 4 1 0 b 1 1 0\nW a 0 1 0 c 1 1 0\nW c 2 1 0 b 2 2 0\n");
        let g = Arc::new(WalkGrid::from_rows(&["..#..", "..#..", "..#.."]));
        let grids = move |m: &str| (m == "a").then(|| g.clone());
        let r = route(&w, &Place::new("a", 1, 1), &Place::new("b", 5, 5), &RouteOptions::walking(), &grids).unwrap();
        assert_eq!(r.maps(), vec!["a", "c", "b"]);
    }

    #[test]
    fn a_portal_of_a_mod_the_server_lacks_is_left_out() {
        // sr: world.txt's W@closed-fields rows (closed_fields.txt) only with closed-fields
        let world = World::shipped();
        let tagged: Vec<&crate::navigation::world::Link> =
            world.links.iter().filter(|l| l.mod_id.as_deref() == Some("closed-fields")).collect();
        assert!(tagged.len() >= 100, "{}", tagged.len());
        assert!(world.links.iter().filter(|l| matches!(l.kind, LinkKind::Kafra { .. })).all(|l| l.mod_id.is_none()));
        // Sograt Desert 10 (moc_fild10) is reached only through the reopened fields: not on a stock server
        let no_grids = |_: &str| None;
        let from = Place::new("prt_fild09", 200, 200);
        let to = Place::new("moc_fild10", 200, 200);
        let mut options = RouteOptions::walking();
        assert!(route(world, &from, &to, &options, &no_grids).is_some());
        options.mods = Some(HashSet::new());
        let stock = route(world, &from, &to, &options, &no_grids);
        assert!(stock.as_ref().is_none_or(|r| r.legs.iter().all(|l| !matches!(&l.hop, Hop::Portal { to } if to.map == "moc_fild09" || to.map == "moc_fild10"))), "{stock:?}");
        options.mods = Some(["closed-fields".to_string()].into());
        assert!(route(world, &from, &to, &options, &no_grids).is_some());
    }

    #[test]
    fn kafras_and_warpers_only_when_allowed() {
        let w = world(
            "M a 20 20\nM z 20 20\n\
             K a 5 5 0 z 3 3 0 1200 Zed\n\
             R a 6 6 0\nD z 4 4 0 0 Zed Town\n",
        );
        let walk = route(&w, &Place::new("a", 1, 1), &Place::new("z", 9, 9), &RouteOptions::walking(), &no_grids);
        assert!(walk.is_none());
        let kafra = RouteOptions { kafra: true, ..Default::default() };
        let r = route(&w, &Place::new("a", 1, 1), &Place::new("z", 9, 9), &kafra, &no_grids).unwrap();
        assert_eq!(r.legs[0].hop, Hop::Kafra { to: Place::new("z", 3, 3), zeny: 1200, label: "Zed".into() });
        let warper = RouteOptions { warper: true, ..Default::default() };
        let r = route(&w, &Place::new("a", 1, 1), &Place::new("z", 9, 9), &warper, &no_grids).unwrap();
        assert_eq!(r.legs[0].to, (6, 6));
        assert_eq!(r.legs[0].hop, Hop::Warper { to: Place::new("z", 4, 4), label: "Zed Town".into() });
        let locked = RouteOptions { warper: true, unlocked: Some(HashSet::new()), ..Default::default() };
        assert!(route(&w, &Place::new("a", 1, 1), &Place::new("z", 9, 9), &locked, &no_grids).is_none());
    }

    #[test]
    fn walking_wins_over_a_teleport_when_it_is_short() {
        let w = world("M a 20 20\nM b 20 20\nW a 19 10 0 b 1 10 0\nK a 1 1 0 b 2 10 0 600 Bee\n");
        let r = route(&w, &Place::new("a", 15, 10), &Place::new("b", 5, 10), &RouteOptions::all(), &no_grids).unwrap();
        assert!(matches!(r.legs[0].hop, Hop::Portal { .. }));
    }

    #[test]
    fn a_goal_on_a_wall_moves_to_the_walkable_cell_next_to_it() {
        let w = world("M a 3 3\n");
        let g = Arc::new(WalkGrid::from_rows(&["...", ".#.", "..."]));
        let grids = move |_: &str| Some(g.clone());
        let r = route(&w, &Place::new("a", 0, 0), &Place::new("a", 1, 1), &RouteOptions::walking(), &grids).unwrap();
        assert_ne!(r.legs[0].to, (1, 1));
    }

    #[test]
    fn map_names_are_taken_in_any_case_and_with_an_extension() {
        let w = world("M prontera 20 20\nM izlude 20 20\nW prontera 19 10 0 izlude 1 1 0\n");
        let r = route(&w, &Place::new("Prontera.gat", 1, 1), &Place::new("IZLUDE", 5, 5), &RouteOptions::walking(), &no_grids);
        assert_eq!(r.unwrap().maps(), vec!["prontera", "izlude"]);
    }

    #[test]
    fn the_shipped_world_walks_prontera_to_payon_and_geffen() {
        let w = World::shipped();
        // Prontera's centre to Payon's: south through the fields
        let r = route(w, &Place::new("prontera", 156, 180), &Place::new("payon", 160, 230), &RouteOptions::walking(), &no_grids)
            .expect("a walk from Prontera to Payon");
        assert_eq!(r.legs.first().unwrap().map, "prontera");
        assert_eq!(r.legs.last().unwrap().map, "payon");
        assert!(r.legs.len() >= 3 && r.legs.len() < 12, "{:?}", r.maps());
        for pair in r.legs.windows(2) {
            assert_eq!(pair[0].hop.lands().unwrap().map, pair[1].map, "legs join up");
        }
        let r = route(w, &Place::new("prontera", 156, 180), &Place::new("geffen", 119, 60), &RouteOptions::walking(), &no_grids)
            .expect("a walk from Prontera to Geffen");
        assert_eq!(r.legs.last().unwrap().map, "geffen");
        // into a dungeon: Payon Cave's first floor
        let r = route(w, &Place::new("payon", 160, 230), &Place::new("pay_dun00", 21, 183), &RouteOptions::walking(), &no_grids)
            .expect("a walk into Payon Cave");
        assert_eq!(r.legs.last().unwrap().map, "pay_dun00");
    }

    #[test]
    fn the_shipped_world_uses_a_warper_for_another_continent() {
        let w = World::shipped();
        let r = route(w, &Place::new("prontera", 156, 180), &Place::new("louyang", 217, 100), &RouteOptions::all(), &no_grids)
            .expect("Prontera to Luoyang by warper");
        assert!(r.legs.iter().any(|l| matches!(l.hop, Hop::Warper { .. })), "{:?}", r.legs);
    }

    #[test]
    fn a_warper_leg_to_a_dungeon_floor_names_its_group_then_the_floor() {
        // wg: the warper lists dungeons by group: the strip says what to pick at each level
        let w = World::shipped();
        let r = route(w, &Place::new("izlude", 128, 146), &Place::new("iz_dun02", 236, 204), &RouteOptions::all(), &no_grids)
            .expect("Izlude to Byalan 3 by warper");
        let labels: Vec<&str> = r.legs.iter().filter_map(|l| match &l.hop {
            Hop::Warper { label, .. } => Some(label.as_str()),
            _ => None,
        }).collect();
        assert_eq!(labels, vec!["Byalan Dungeon, Byalan Dungeon 3"], "{:?}", r.legs);
    }
}
