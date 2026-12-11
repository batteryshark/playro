//! PlayRO mD: "take me there". A walk to a place on any map: the route finder (nostalre_game::navigation::route)
//! plans the legs from the map the player stands on; each leg is walked in short moves along a full-map A* path (the
//! server's own path gives up past 32 cells), onto its portal; on the next map the rest is planned again. A Kafra's
//! or a warper's leg ends at the NPC: the strip says what to pick, and the walk goes on once the map changes. Any
//! movement input (a tap on the ground, the stick, the keys) stops it, as does a tap on its strip.
//!
//! rt: each leg keeps off the map's other warps (navigation::keep_off): its path goes round their touch areas and
//! each move stops short of one, so the server's own path does not cut across a door. A landing on a map the leg
//! did not lead to is a detour: planned again from there, the walk stopped after `Detours::MAX`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_game::entity::EntityState;
use nostalre_game::navigation::grid::WalkGrid;
use nostalre_game::navigation::keep_off::{next_clear_waypoint, Detours, KeepOff};
use nostalre_game::navigation::route::{bare_map, route, Hop, Place, Route, RouteOptions};
use nostalre_game::navigation::world::World;
use nostalre_network::build_request_move_packet;
use nostalre_ui_component::hud::quest::TravelBanner;

/// Cells along the path each move goes (the server walks at most 32; the client's own search a hundred nodes)
const STEP: usize = 12;
/// The next move goes out this close to the last one's end, so the walk does not stop between moves
const AHEAD: u16 = 4;
/// Standing still this long with a move out: it is sent again
const RESEND: Duration = Duration::from_millis(900);
/// No cell gained in this long: the path is planned again; after `GIVE_UP` such times the walk stops
const STALL: Duration = Duration::from_secs(5);
const GIVE_UP: u8 = 4;
/// Arrived: this near the goal (an NPC's cell is seldom walkable)
const ARRIVED: u16 = 2;
/// On a portal's cell this long without the map changing: step onto it again
const PORTAL_WAIT: Duration = Duration::from_millis(2500);
/// sr: at a Kafra's or warper's place this long with no NPC near it: none there (a server without it), the walk stops
const NPC_WAIT: Duration = Duration::from_secs(4);
/// sr: "near": this many cells from the leg's end
const NPC_NEAR: u16 = 5;

/// A walk under way
#[derive(Debug)]
pub(crate) struct Travel {
    goal: Place,
    /// What the strip calls the goal ("Payon", "Mr. Smith")
    label: String,
    options: RouteOptions,
    route: Option<Route>,
    /// The map the route was planned on
    planned_on: String,
    /// The current leg's cells on this map
    path: Vec<(u16, u16)>,
    /// The last move sent and when
    sent: Option<((u16, u16), Instant)>,
    /// The last cell gained and when
    progress: ((u16, u16), Instant),
    stalls: u8,
    /// Standing at a leg's end (a portal that has not fired yet, a Kafra or warper to talk to) since
    at_hop: Option<Instant>,
    /// rt: the warps the current path keeps off
    keep: KeepOff,
    /// rt: landings off the route
    detours: Detours,
    /// fx3 (rv3 Q2): the quest card's walk: no way found is said on the card (and Quests opens), not in the chat
    pub(crate) for_quest: bool,
}

/// mD: the walk and the cells of the maps it read
#[derive(Debug, Default)]
pub(crate) struct TravelState {
    pub(crate) active: Option<Travel>,
    grids: HashMap<String, Arc<WalkGrid>>,
}

fn chebyshev(a: (u16, u16), b: (u16, u16)) -> u16 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

impl App {
    /// mD: starts walking to `goal` (any map); `label` names it on the strip. Walking and portals first; if they
    /// do not reach it, Kafras and warpers too
    pub(crate) fn travel_to(&mut self, goal: Place, label: String) {
        self.cancel_move_intents();
        let now = Instant::now();
        tracing::info!("travel: to {} {},{} ({label})", goal.map, goal.x, goal.y);
        self.travel.active = Some(Travel {
            goal,
            label,
            options: RouteOptions::walking(),
            route: None,
            planned_on: String::new(),
            path: Vec::new(),
            sent: None,
            progress: ((u16::MAX, u16::MAX), now),
            stalls: 0,
            at_hop: None,
            keep: KeepOff::default(),
            detours: Detours::default(),
            for_quest: false,
        });
    }

    /// d56a, once a frame: the save point asked for when the world map opens (journal.txt answers `PRJ|p|`)
    /// and shown on it; its "Route here" (a way was found) walked, the map closed so the walk shows
    pub(crate) fn world_map_route(&mut self) {
        if self.windows.world_map_window.take_opened() {
            self.journal_send("save");
        }
        self.windows.world_map_window.save_point = self.windows.journal_window.journal.save_point.clone();
        // fw: the fog: the places been to (journal.txt's visited and seeded maps, and yours), remade as they change;
        // none with Map fog off or before the server's list came (a stock server: no fog)
        let journal = &self.windows.journal_window.journal;
        let here = self.game.session.current_map.as_deref().map(nostalre_game::map_key).unwrap_or_default();
        let from = (self.config.comfort.map_fog && journal.synced).then(|| (journal.maps.len(), journal.known.len(), here.clone()));
        if from != self.windows.world_map_window.explored_from {
            let atlas = nostalre_game::world_atlas::atlas();
            let explored = from
                .as_ref()
                .map(|_| nostalre_game::world_atlas::Explored::new(atlas, journal.explored_maps().chain([here.as_str()])));
            match &explored {
                Some(e) => tracing::info!(
                    "world map: fog on, {} places explored ({} visited, {} known from before)",
                    e.len(),
                    journal.maps.len(),
                    journal.known.len()
                ),
                None => tracing::info!("world map: fog off"),
            }
            self.windows.world_map_window.explored = explored;
            self.windows.world_map_window.explored_from = from;
        }
        // wl: the tracked quest's next step as the map's quest pin (the tracker's goal: an NPC's navigation guide,
        // the NPC that moves it on, a hunt's map...), while a quest is tracked
        if self.windows.world_map_window.is_open() {
            let pin = if self.quest_track.hidden {
                None
            } else {
                let (view, goal) = self.quest_tracker_goal();
                view.zip(goal).map(|(v, g)| crate::quests::quest_pin(&v, &g))
            };
            if pin != self.windows.world_map_window.quest_pin {
                tracing::info!("world map: quest pin {pin:?}");
            }
            self.windows.world_map_window.quest_pin = pin;
        }
        let Some(r) = self.windows.world_map_window.route_request.take() else {
            return;
        };
        tracing::info!("world map: route here to {} {},{} ({})", r.map, r.x, r.y, r.label);
        self.travel_to(Place::new(&r.map, r.x, r.y), r.label);
        self.windows.world_map_window.close();
    }

    /// mD: stops the walk, saying why in the chat (None: quietly)
    pub(crate) fn stop_travel(&mut self, why: Option<&str>) {
        if let Some(t) = self.travel.active.take() {
            tracing::info!("travel: stopped ({})", why.unwrap_or("quietly"));
            if let Some(why) = why {
                self.windows.chat_window.add_system(format!("{} ({}).", why, t.label));
            }
        }
    }

    /// mD: a walk the player asked for himself (`src`: the move's source, as move_trace names it) stops the route,
    /// unless the route is waiting at a Kafra or warper (talking to her walks too)
    pub(crate) fn travel_note_walk(&mut self, src: &str) {
        if src == "route" {
            return;
        }
        if let Some(t) = &self.travel.active
            && t.at_hop.is_none()
        {
            let label = t.label.clone();
            tracing::info!("travel: movement input ({src}) stops the walk to {label}");
            self.travel.active = None;
        }
    }

    /// The cells of `map`: the map the player stands on from its .gat, another read from the game data (kept)
    fn travel_grid(&mut self, map: &str) -> Option<Arc<WalkGrid>> {
        if let Some(g) = self.travel.grids.get(map) {
            return Some(g.clone());
        }
        let here = self.game.session.current_map.as_deref().map(bare_map);
        let grid = if here.as_deref() == Some(map) {
            WalkGrid::from_gat(self.game.session.gat.as_ref()?)
        } else {
            let grf = self.grf.as_ref()?;
            let data = grf.read_file(&nostalre_resources::map::gat(map)).ok()?;
            WalkGrid::from_gat(&nostalre_formats::gat::GatFile::parse(&data).ok()?)
        };
        if self.travel.grids.len() > 6 {
            self.travel.grids.clear();
        }
        let grid = Arc::new(grid);
        self.travel.grids.insert(map.to_string(), grid.clone());
        Some(grid)
    }

    /// Each frame in the game: plans on a new map, walks the leg in moves, stops at the goal
    pub(crate) fn update_travel(&mut self) {
        if self.travel.active.is_none() || self.game.session.app_state != AppState::InGame {
            return;
        }
        let Some(player) = self.game.world.entities.player() else { return };
        if player.state() == EntityState::Dead {
            self.stop_travel(Some("Walk stopped: you were knocked out"));
            return;
        }
        let me = player.movement.cell_position();
        let moving = player.movement.is_moving();
        let Some(here) = self.game.session.current_map.as_deref().map(bare_map) else { return };
        if self.game.session.gat.is_none() {
            return;
        }
        let now = Instant::now();
        // an NPC talking holds the player (the server and the client walk no one then): wait, no stall counted
        if self.windows.npc_dialog.dialog.is_open() {
            if let Some(t) = self.travel.active.as_mut() {
                t.progress = (me, now);
                t.sent = None;
            }
            return;
        }

        // a new map (or none planned yet): the legs from here
        let replan = self.travel.active.as_ref().is_some_and(|t| t.planned_on != here || t.route.is_none());
        // rt: a new map the leg did not lead to (a door crossed on the way): planned again from here, a few times
        if let Some(t) = self.travel.active.as_mut()
            && !t.planned_on.is_empty()
            && t.planned_on != here
        {
            let expected = t.route.as_ref().and_then(|r| r.legs.first()).and_then(|l| l.hop.lands()).map(|p| p.map.clone());
            if t.detours.landed(expected.as_deref(), &here) {
                tracing::info!(
                    "travel: off the route: on {here} {},{}, not {} ({} time(s)): planned again",
                    me.0,
                    me.1,
                    expected.as_deref().unwrap_or("?"),
                    t.detours.count
                );
                if t.detours.too_many() {
                    self.stop_travel(Some("Walk stopped: the way kept leading off the route"));
                    return;
                }
            }
        }
        if replan {
            let Some(grid) = self.travel_grid(&here) else { return };
            let t = self.travel.active.as_ref().unwrap();
            let goal = t.goal.clone();
            let goal_grid = if goal.map == here { None } else { self.travel_grid(&goal.map) };
            let t = self.travel.active.as_mut().unwrap();
            let grids = |m: &str| {
                if m == here {
                    Some(grid.clone())
                } else if m == goal.map {
                    goal_grid.clone()
                } else {
                    None
                }
            };
            let from = Place::new(&here, me.0, me.1);
            let world = World::shipped();
            // sr (step 6): only the portals of the server's mods, only the warper places unlocked
            t.options.mods = self.server_caps.active_mods();
            t.options.unlocked = self.server_caps.unlocked().cloned();
            let mut found = route(world, &from, &goal, &t.options, &grids);
            if found.is_none() && !t.options.kafra {
                // too far to walk: Kafras and warpers too (sr: warpers only on a server whose handshake says it has
                // them; until it answers, as before: a missing one is given up on at its place, NPC_WAIT)
                t.options = RouteOptions { mods: t.options.mods.take(), unlocked: t.options.unlocked.take(), ..RouteOptions::all() };
                t.options.warper = !self.server_caps.is_known() || self.server_caps.on("warper");
                found = route(world, &from, &goal, &t.options, &grids);
            }
            let Some(found) = found else {
                if t.for_quest {
                    self.stop_travel(None);
                    self.quest_no_route();
                } else {
                    self.stop_travel(Some("No way found from here"));
                }
                return;
            };
            tracing::info!(
                "travel: planned on {here} {},{}: {} leg(s) {:?}, ~{} cells",
                me.0,
                me.1,
                found.legs.len(),
                found.maps(),
                found.cells()
            );
            t.route = Some(found);
            t.planned_on = here.clone();
            t.path.clear();
            t.sent = None;
            t.at_hop = None;
            t.stalls = 0;
            t.progress = (me, now);
        }

        let grid = self.travel_grid(&here);
        let t = self.travel.active.as_mut().unwrap();
        let Some(leg) = t.route.as_ref().and_then(|r| r.legs.first()).cloned() else { return };
        let left = chebyshev(me, leg.to);

        // at the leg's end
        match &leg.hop {
            Hop::Arrive if left <= ARRIVED => {
                let label = t.label.clone();
                tracing::info!("travel: arrived at {here} {},{} ({label})", me.0, me.1);
                self.travel.active = None;
                self.windows.chat_window.add_system(format!("Arrived: {label}."));
                return;
            }
            Hop::Portal { .. } if left == 0 => {
                // the portal fires as the server sees the step; still here a while later: step onto it again
                let since = *t.at_hop.get_or_insert(now);
                if now.duration_since(since) < PORTAL_WAIT {
                    return;
                }
                t.at_hop = Some(now);
                t.sent = None;
                t.stalls += 1;
                if t.stalls >= GIVE_UP {
                    self.stop_travel(Some("Walk stopped: the portal did not take you"));
                }
                return;
            }
            Hop::Kafra { .. } | Hop::Warper { .. } if left <= 3 => {
                let who = if matches!(leg.hop, Hop::Kafra { .. }) { "Kafra" } else { "Warper" };
                let since = *t.at_hop.get_or_insert_with(|| {
                    tracing::info!("travel: at the {who} for {:?}", leg.hop.lands());
                    now
                });
                // sr: no NPC there after a few seconds (a server without PlayRO's warpers, a moved NPC): stop, not wait
                if now.duration_since(since) >= NPC_WAIT {
                    let near = self.game.world.entities.iter().any(|e| {
                        e.entity_type == nostalre_game::entity::EntityType::Npc
                            && chebyshev(e.movement.cell_position(), leg.to) <= NPC_NEAR
                    });
                    if !near {
                        tracing::info!("travel: no NPC within {NPC_NEAR} cells of {},{}: no {who} here", leg.to.0, leg.to.1);
                        self.stop_travel(Some(&format!("Walk stopped: there is no {who} here")));
                    }
                }
                return;
            }
            _ => {}
        }

        // stalled: plan the path again, then give up
        if me != t.progress.0 {
            t.progress = (me, now);
        } else if now.duration_since(t.progress.1) > STALL {
            t.progress = (me, now);
            t.path.clear();
            t.sent = None;
            t.stalls += 1;
            tracing::info!("travel: no progress at {},{} ({} time(s))", me.0, me.1, t.stalls);
            if t.stalls >= GIVE_UP {
                self.stop_travel(Some("Walk stopped: the way is blocked"));
                return;
            }
        }

        // the leg's path, when there is none or the player left it
        let off = t.path.iter().map(|&c| chebyshev(c, me)).min().is_none_or(|d| d > 3);
        if off {
            let Some(g) = grid else { return };
            // rt: round the map's other warps
            let keep = KeepOff::for_leg(World::shipped(), &leg, me, t.options.mods.as_ref());
            match keep.path(&g, me, leg.to) {
                Some((p, kept)) => {
                    if keep != t.keep || !kept {
                        tracing::info!(
                            "travel: leg on {here} to {},{}: keeps off {} warp area(s){}",
                            leg.to.0,
                            leg.to.1,
                            keep.areas().len(),
                            if kept { "" } else { " (no way round them: the plain path)" }
                        );
                    }
                    t.path = p;
                    t.keep = keep;
                }
                None => {
                    // the cell under a portal can be out of the walk area by a step: plan once more from scratch
                    t.route = None;
                    return;
                }
            }
        }
        let wp = t.path[next_clear_waypoint(&t.path, me, STEP, &t.keep)];
        if wp == me {
            return;
        }
        let send = match t.sent {
            None => true,
            Some((last, at)) => {
                let since = now.duration_since(at);
                (last != wp && since > Duration::from_millis(250) && (chebyshev(me, last) <= AHEAD || !moving))
                    || (!moving && since > RESEND)
            }
        };
        if send {
            t.sent = Some((wp, now));
            self.walk_requested("route", wp);
            self.channel.send_packet(build_request_move_packet(wp.0, wp.1, self.active_packetver));
        }
    }

    /// mD: a navigation link clicked in an NPC's text: walk to its cell (its map's usual spot when it names none)
    pub(crate) fn travel_to_guide(&mut self, nav: &nostalre_game::navigation::Navigation) {
        use nostalre_game::navigation::NavTarget;
        let map = bare_map(&nav.map);
        let cell = match nav.target {
            NavTarget::Cell { x, y } => Some((x.max(0) as u16, y.max(0) as u16)),
            NavTarget::Map | NavTarget::Monster { .. } => World::shipped().default_cell(&map),
        };
        if let Some((x, y)) = cell {
            let label = nostalre_ui_component::hud::place_name(&self.game.data_table, &map).to_string();
            self.travel_to(Place::new(&map, x, y), label);
        }
    }

    /// mD: `/navi <place> [x y]`: walks there; no place stops the walk
    pub(crate) fn navigate_command(&mut self, args: &str) {
        if args.trim().is_empty() {
            if self.travel.active.is_some() {
                self.stop_travel(Some("Walk stopped"));
            } else {
                self.windows.chat_window.add_system("Usage: /navi <map or place> [x y]".to_string());
            }
            return;
        }
        match World::shipped().find_place(args) {
            Some((map, x, y, label)) => {
                let label = label
                    .unwrap_or_else(|| nostalre_ui_component::hud::place_name(&self.game.data_table, &map).to_string());
                self.travel_to(Place::new(&map, x, y), label);
            }
            None => self.windows.chat_window.add_system(format!("No place called \"{}\".", args.trim())),
        }
    }

    /// fx3 (rv3 F2): an NPC's navigation guide (navigateto, 0x08e2) on this map, no walk under way: the strip says
    /// where it points ("Follow the guide", the arrow and its steps; the strip's ✕ puts it away), not only the chevrons in a corner. Not where the
    /// quest card's curated step already says it (the cabin, the island). A tap on the strip puts the guide away
    pub(crate) fn guide_banner(&self) -> Option<TravelBanner> {
        if self.travel.active.is_some() {
            return None;
        }
        let nav = self.game.navigation.as_ref()?;
        let here = self.game.session.current_map.as_deref()?;
        let (x, y) = nav.cell_on(here)?;
        let player = self.game.world.entities.player()?;
        let me = player.movement.cell_position();
        if nostalre_game::quest_steps::curated(None, here, me, &|_| 0).is_some() {
            return None;
        }
        let target = (x.max(0) as u16, y.max(0) as u16);
        let (dx, dy) = (target.0 as f32 - me.0 as f32, target.1 as f32 - me.1 as f32);
        let len = (dx * dx + dy * dy).sqrt();
        let arrow = if len < 0.5 {
            Some((0.0, 0))
        } else {
            let (fx, fy) = (me.0 as f32 + 0.5, me.1 as f32 + 0.5);
            let a = self.ground_on_screen(fx, fy);
            let b = self.ground_on_screen(fx + dx / len * 2.0, fy + dy / len * 2.0);
            a.zip(b).map(|(a, b)| ((b.1 - a.1).atan2(b.0 - a.0), len.round() as u32))
        };
        Some(TravelBanner { title: "Follow the guide".to_string(), step: String::new(), arrow })
    }

    /// mD: the strip's view this frame (None: no walk)
    pub(crate) fn travel_banner(&self) -> Option<TravelBanner> {
        let t = self.travel.active.as_ref()?;
        let data = &self.game.data_table;
        let name = |m: &str| nostalre_ui_component::hud::place_name(data, m).to_string();
        let title = format!("To {}", t.label);
        let Some(route) = &t.route else {
            return Some(TravelBanner { title, step: "Finding the way…".into(), arrow: None });
        };
        let leg = route.legs.first()?;
        let maps = route.legs.len() - 1;
        let step = match (&leg.hop, route.legs.get(1)) {
            (Hop::Kafra { label, .. }, _) => format!("Talk to the Kafra · Teleport, {label}"),
            (Hop::Warper { label, .. }, _) => format!("Talk to the Warper · {label}"),
            // ux: the next map is the goal the title names: the distance alone. fx3 (rv3 W5): one grammar for the
            // quest's walk and the map's ("To Emily" / "In Prontera Field 5 · next map", "via Prontera Field 8 · 2
            // maps away"); no "Then" that read as "after Emily"
            (_, Some(next)) if maps == 1 && name(&next.map) == t.label => String::new(),
            (_, Some(next)) if maps == 1 => format!("In {} · next map", name(&next.map)),
            (_, Some(next)) => format!("via {} · {maps} maps away", name(&next.map)),
            _ => String::new(),
        };
        let player = self.game.world.entities.player()?;
        let (px, py) = player.movement.cell_position();
        // the arrow: toward the next move's end along the path (else the leg's end); cells: the path left
        let at = t.path.iter().enumerate().min_by_key(|(_, c)| chebyshev(**c, (px, py))).map_or(0, |(i, _)| i);
        let toward = t.path.get(next_clear_waypoint(&t.path, (px, py), STEP, &t.keep)).copied().unwrap_or(leg.to);
        let cells = if t.path.is_empty() { chebyshev((px, py), leg.to) as u32 } else { (t.path.len() - 1 - at) as u32 };
        let (dx, dy) = (toward.0 as f32 - px as f32, toward.1 as f32 - py as f32);
        let len = (dx * dx + dy * dy).sqrt();
        let arrow = if len < 0.5 {
            Some((0.0, 0))
        } else {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let a = self.ground_on_screen(fx, fy);
            let b = self.ground_on_screen(fx + dx / len * 2.0, fy + dy / len * 2.0);
            a.zip(b).map(|(a, b)| ((b.1 - a.1).atan2(b.0 - a.0), cells))
        };
        Some(TravelBanner { title, step, arrow })
    }
}
