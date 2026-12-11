//! fw: fog of war on the world map. A place the character has not been to is drawn as a dark shape with no detail,
//! has no markers, is left out of the search and offers no route ("Not explored yet"). What counts as been to: the
//! maps journal.txt keeps as visited (`PRJ_maps$`, the client reports each map entered) and the maps it seeded once
//! per character from the save's proof of places (`PRJ_known$`: the save point, the warper's unlocks, and the client's
//! part from [`seed_maps`]: where the monsters the character defeated live).
use super::{Atlas, Land, MapKind};
use std::collections::{HashMap, HashSet};

/// The places revealed on the world map
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Explored {
    maps: HashSet<String>,
}

impl Explored {
    /// `visited`: map names as the server and the client give them (any case, with or without `.gat`). An era copy
    /// or alternate visited reveals its base map too (izlude_a: Izlude)
    pub fn new<'a>(atlas: &Atlas, visited: impl IntoIterator<Item = &'a str>) -> Self {
        let mut maps = HashSet::new();
        for m in visited {
            let key = crate::map_key(m);
            if key.is_empty() {
                continue;
            }
            maps.insert(atlas.base(&key).to_string());
            maps.insert(key);
        }
        Self { maps }
    }

    /// Whether `map` (or the base map it stands in for) is revealed
    pub fn has(&self, atlas: &Atlas, map: &str) -> bool {
        let key = crate::map_key(map);
        self.maps.contains(&key) || self.maps.contains(atlas.base(&key))
    }

    /// wl's lands: revealed once any map on it is
    pub fn has_land(&self, atlas: &Atlas, land: &Land) -> bool {
        atlas.maps.iter().any(|m| land.contains(m.x, m.y) && self.maps.contains(&m.name))
    }

    pub fn len(&self) -> usize {
        self.maps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.maps.is_empty()
    }
}

/// A map seen as one kind of monster's only few homes: defeating it there proves the place
const DISTINCT_HOMES: usize = 3;

/// fw: the maps an old character has obviously been to, beyond what the server's seed knows (its save point and the
/// warper's unlocks): where the monsters it defeated live, and the way to a dungeon floor known.
///
/// - A map holding a defeated monster that lives on at most three maps (most monsters past the starter fields, every
///   boss), or where at least half the kinds living there (two or more) were defeated.
/// - Of a dungeon floor known (`known` or found here), the floors above it (pay_dun03: pay_dun00..02) and the atlas
///   map its way in starts from.
///
/// Over-revealing a little is better than hiding a place the player knows. Returns maps not already in `known`,
/// sorted.
pub fn seed_maps(atlas: &Atlas, defeated: &HashSet<u32>, known: &HashSet<String>) -> Vec<String> {
    let mut homes: HashMap<u32, HashSet<&str>> = HashMap::new();
    let mut kinds: HashMap<&str, HashSet<u32>> = HashMap::new();
    for s in atlas.spawns.iter().filter(|s| s.count > 0) {
        homes.entry(s.mob_id).or_default().insert(&s.map);
        kinds.entry(&s.map).or_default().insert(s.mob_id);
    }
    let mut found: HashSet<String> = HashSet::new();
    for (map, here) in &kinds {
        let beaten: Vec<u32> = here.iter().copied().filter(|m| defeated.contains(m)).collect();
        let distinct = beaten.iter().any(|m| homes.get(m).is_some_and(|h| h.len() <= DISTINCT_HOMES));
        let most = beaten.len() >= 2 && beaten.len() * 2 >= here.len();
        if distinct || most {
            found.insert(map.to_string());
        }
    }
    // dungeon floors: the ones above, and where the way in starts
    let floors: Vec<String> = found.iter().chain(known.iter()).cloned().collect();
    for map in floors {
        if atlas.kind(&map) != MapKind::Dungeon {
            continue;
        }
        let digits = map.chars().rev().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            let (stem, num) = map.split_at(map.len() - digits);
            if let Ok(n) = num.parse::<u32>() {
                for k in 0..n {
                    let above = format!("{stem}{k:0digits$}");
                    if atlas.size(&above).is_some() && atlas.kind(&above) == MapKind::Dungeon {
                        found.insert(above);
                    }
                }
            }
        }
        if atlas.place(&map).is_none()
            && let Some((way_in, _)) = atlas.entrance(&map)
        {
            found.insert(way_in.name.clone());
        }
    }
    let mut out: Vec<String> = found.into_iter().filter(|m| !known.contains(m)).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_atlas::atlas;

    fn set(maps: &[&str]) -> HashSet<String> {
        maps.iter().map(|m| m.to_string()).collect()
    }

    #[test]
    fn a_visited_map_is_revealed_with_its_base_and_any_spelling() {
        let a = atlas();
        let e = Explored::new(a, ["Prontera.gat", "izlude_a"]);
        assert!(e.has(a, "prontera"));
        assert!(e.has(a, "izlude"), "an era copy reveals its base");
        assert!(e.has(a, "izlude_b"), "and the base its other copies");
        assert!(!e.has(a, "payon"));
        assert!(!e.has(a, "prt_fild08"));
    }

    #[test]
    fn a_land_is_revealed_by_any_of_its_maps() {
        let a = atlas();
        let amatsu = a.lands.iter().find(|l| l.town == "amatsu").expect("Amatsu");
        assert!(!Explored::new(a, ["prontera"]).has_land(a, amatsu));
        assert!(Explored::new(a, ["ama_fild01"]).has_land(a, amatsu));
    }

    #[test]
    fn defeated_monsters_seed_their_few_homes_not_every_poring_field() {
        let a = atlas();
        // Poring (1002) lives on many fields: alone it proves none
        let poring: HashSet<u32> = [1002].into();
        let seeded = seed_maps(a, &poring, &HashSet::new());
        let poring_maps = a.spawns.iter().filter(|s| s.mob_id == 1002).count();
        assert!(poring_maps > DISTINCT_HOMES);
        assert!(seeded.len() < poring_maps, "{seeded:?}");
        // a monster of few homes proves them (and a dungeon floor the floors above it)
        let few = a
            .spawns
            .iter()
            .filter(|s| a.kind(&s.map) == MapKind::Dungeon)
            .find(|s| a.spawns.iter().filter(|t| t.mob_id == s.mob_id).count() == 1 && s.map.ends_with('3'))
            .expect("a monster living on one dungeon floor");
        let seeded = seed_maps(a, &[few.mob_id].into(), &HashSet::new());
        assert!(seeded.contains(&few.map), "{seeded:?}");
        let stem = few.map.trim_end_matches(|c: char| c.is_ascii_digit());
        assert!(seeded.iter().any(|m| m != &few.map && m.starts_with(stem)), "the floors above: {seeded:?}");
    }

    #[test]
    fn a_known_dungeon_floor_reveals_the_floors_above_and_its_way_in() {
        let a = atlas();
        let seeded = seed_maps(a, &HashSet::new(), &set(&["pay_dun02"]));
        assert!(seeded.contains(&"pay_dun00".to_string()) && seeded.contains(&"pay_dun01".to_string()), "{seeded:?}");
        assert!(!seeded.contains(&"pay_dun02".to_string()), "known already");
        assert!(!seeded.contains(&"pay_dun03".to_string()), "not the floors below");
        let way_in = a.entrance("pay_dun00").map(|(m, _)| m.name.clone()).expect("Payon Cave's way in");
        assert!(seeded.contains(&way_in), "{seeded:?}");
    }

    #[test]
    fn a_new_character_seeds_nothing() {
        assert!(seed_maps(atlas(), &HashSet::new(), &set(&["izlude"])).is_empty());
    }
}
