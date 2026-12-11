//! mE: the modern world map's data: the outdoor maps stitched edge to edge on one world grid (their minimaps drawn
//! side by side make the continent), where the painted kRO map sits on that grid, where each dungeon's and
//! interior's way in starts, the warps, NPCs and monster spawns the search finds. Generated once from the GRF and
//! the server's scripts by `tools/gen/world_atlas.py` into `atlas.txt` (its header says the format).
//!
//! World coordinates are cells, y down (as the screen): an atlas map's cell (cx, cy) is world
//! (X + cx, Y + h - cy) (a map's cells count y up).

pub mod fog;

pub use fog::Explored;
use std::collections::HashMap;
use std::sync::OnceLock;

const ATLAS: &str = include_str!("atlas.txt");

/// What a map is, as the atlas's generator sorts them by name
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    Town,
    Field,
    Dungeon,
    Interior,
    Other,
}

impl MapKind {
    fn parse(s: &str) -> Self {
        match s {
            "T" => Self::Town,
            "F" => Self::Field,
            "D" => Self::Dungeon,
            "I" => Self::Interior,
            _ => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Town => "Town",
            Self::Field => "Field",
            Self::Dungeon => "Dungeon",
            Self::Interior => "Indoors",
            Self::Other => "Area",
        }
    }
}

/// A map on the atlas: its top-left in world cells and its size
#[derive(Debug, Clone, PartialEq)]
pub struct AtlasMap {
    pub name: String,
    pub w: u16,
    pub h: u16,
    pub x: f32,
    pub y: f32,
    pub kind: MapKind,
}

impl AtlasMap {
    /// A cell of this map in world coordinates
    pub fn world(&self, cx: f32, cy: f32) -> (f32, f32) {
        (self.x + cx, self.y + self.h as f32 - cy)
    }

    /// The world point back as this map's cell
    pub fn cell(&self, wx: f32, wy: f32) -> (f32, f32) {
        (wx - self.x, self.y + self.h as f32 - wy)
    }

    pub fn contains(&self, wx: f32, wy: f32) -> bool {
        wx >= self.x && wy >= self.y && wx < self.x + self.w as f32 && wy < self.y + self.h as f32
    }

    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w as f32 / 2.0, self.y + self.h as f32 / 2.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Warp {
    pub x: u16,
    pub y: u16,
    pub dest: String,
    pub dx: u16,
    pub dy: u16,
    /// sr: the PlayRO mod that opens it (`W@closed-fields`); None: stock
    pub mod_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcKind {
    Kafra,
    Warper,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Npc {
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub kind: NpcKind,
    pub name: String,
    /// sr: the PlayRO mod that puts it there (atlas.txt's `<kind>@<mod>`, docs/SERVER-MODS.md's id); None: stock
    pub mod_id: Option<String>,
}

impl Npc {
    /// sr: whether to show it with the server's mods (None: not known yet, every NPC)
    pub fn shown(&self, mods: Option<&std::collections::HashSet<String>>) -> bool {
        match (&self.mod_id, mods) {
            (Some(m), Some(set)) => set.contains(m),
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spawn {
    pub map: String,
    pub mob_id: u32,
    pub count: u32,
    pub boss: bool,
    pub name: String,
    /// sr: the PlayRO mod whose spawn line it is (`S@closed-fields`); None: stock
    pub mod_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub name: String,
}

/// wl: a land off the continent (Amatsu, Kunlun, the New World...): its maps are atlas maps inside its frame, out in
/// the sea around the continent's painted map; drawn as an island with its name (and kRO's painted inset far out)
#[derive(Debug, Clone, PartialEq)]
pub struct Land {
    pub name: String,
    /// The frame in world cells: top-left and size
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// kRO's painted inset: worldmap_localizing<n>.bmp, panel q (0..3, left to right, top to bottom)
    pub art: Option<(u8, u8)>,
    /// Its main town (the search's pick)
    pub town: String,
}

impl Land {
    pub fn contains(&self, wx: f32, wy: f32) -> bool {
        wx >= self.x && wy >= self.y && wx < self.x + self.w && wy < self.y + self.h
    }

    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// The painted inset's texture and the UVs of its panel (inside the panel's dark border)
    pub fn art_uv(&self) -> Option<(String, [f32; 2], [f32; 2])> {
        let (n, q) = self.art?;
        let tex = format!("data/texture/유저인터페이스/worldmap_localizing{n}.bmp");
        let (bu, bv) = (12.0 / 1280.0, 12.0 / 1024.0);
        let (u0, v0) = (f32::from(q % 2) * 0.5, f32::from(q / 2) * 0.5);
        Some((tex, [u0 + bu, v0 + bv], [u0 + 0.5 - bu, v0 + 0.5 - bv]))
    }
}

/// The painted kRO map's place: image pixel = k * world + o, per axis
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Painted {
    pub kx: f32,
    pub ox: f32,
    pub ky: f32,
    pub oy: f32,
}

impl Painted {
    /// The world rect the painted image (`w` x `h` pixels) covers: (x, y, w, h)
    pub fn world_rect(&self, img_w: f32, img_h: f32) -> (f32, f32, f32, f32) {
        let x0 = -self.ox / self.kx;
        let y0 = -self.oy / self.ky;
        (x0, y0, img_w / self.kx, img_h / self.ky)
    }
}

#[derive(Default)]
pub struct Atlas {
    pub painted: Painted,
    pub maps: Vec<AtlasMap>,
    index: HashMap<String, usize>,
    /// Every known map's size and kind (the atlas's too)
    sizes: HashMap<String, (u16, u16, MapKind)>,
    /// A map off the atlas: the atlas map and cell its warp chain starts from
    entrances: HashMap<String, (String, u16, u16)>,
    aliases: HashMap<String, String>,
    warps: HashMap<String, Vec<Warp>>,
    pub npcs: Vec<Npc>,
    pub spawns: Vec<Spawn>,
    pub regions: Vec<Region>,
    /// wl: the lands off the continent
    pub lands: Vec<Land>,
    /// (min x, min y, max x, max y) of the atlas maps and the lands' frames
    pub bounds: (f32, f32, f32, f32),
}

/// The atlas compiled into the game
pub fn atlas() -> &'static Atlas {
    static ATLAS_CELL: OnceLock<Atlas> = OnceLock::new();
    ATLAS_CELL.get_or_init(|| Atlas::parse(ATLAS))
}

/// Something the search found: where it is, how far, what it is
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub label: String,
    pub detail: String,
    pub kind: HitKind,
    pub map: String,
    /// The cell on `map` it points at (the map's middle for a map)
    pub cell: (u16, u16),
    /// Where it shows on the atlas (an off-atlas map's entrance), and how far that is from the player
    pub world: Option<(f32, f32)>,
    pub distance: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitKind {
    Town,
    Field,
    Dungeon,
    Map,
    Kafra,
    Warper,
    Npc,
    Monster,
    /// wl: a land off the continent (its main town is the hit's map)
    Land,
}

impl HitKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Town => "Town",
            Self::Field => "Field",
            Self::Dungeon => "Dungeon",
            Self::Map => "Map",
            Self::Kafra => "Kafra",
            Self::Warper => "Warper",
            Self::Npc => "NPC",
            Self::Monster => "Monster",
            Self::Land => "Land",
        }
    }
}

/// A list the search offers without typing (a controller's way in): every one of a kind, nearest first
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Towns,
    Dungeons,
    Kafras,
    Warpers,
    /// wl: the lands off the continent (Amatsu, Kunlun...), west to east
    Lands,
}

impl Category {
    pub const ALL: [Category; 5] = [Self::Towns, Self::Lands, Self::Dungeons, Self::Kafras, Self::Warpers];

    pub fn label(self) -> &'static str {
        match self {
            Self::Towns => "Towns",
            Self::Dungeons => "Dungeons",
            Self::Kafras => "Kafras",
            Self::Warpers => "Warpers",
            Self::Lands => "Lands",
        }
    }
}

const MAX_HITS: usize = 80;

impl Atlas {
    pub fn parse(text: &str) -> Self {
        let mut a = Atlas::default();
        for line in text.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(7, ' ').collect();
            let num = |i: usize| f.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            let int = |i: usize| f.get(i).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            // sr: `W@closed-fields ...`: a row a PlayRO server mod adds
            let (tag, line_mod) = match f[0].split_once('@') {
                Some((t, m)) => (t, Some(m.to_string())),
                None => (f[0], None),
            };
            match tag {
                "K" => a.painted = Painted { kx: num(1), ox: num(2), ky: num(3), oy: num(4) },
                "M" if f.len() >= 7 => {
                    let m = AtlasMap {
                        name: f[1].to_string(),
                        w: int(2) as u16,
                        h: int(3) as u16,
                        x: num(4),
                        y: num(5),
                        kind: MapKind::parse(f[6]),
                    };
                    a.sizes.insert(m.name.clone(), (m.w, m.h, m.kind));
                    a.index.insert(m.name.clone(), a.maps.len());
                    a.maps.push(m);
                }
                "Z" if f.len() >= 5 => {
                    a.sizes.insert(f[1].to_string(), (int(2) as u16, int(3) as u16, MapKind::parse(f[4])));
                }
                "E" if f.len() >= 5 => {
                    a.entrances.insert(f[1].to_string(), (f[2].to_string(), int(3) as u16, int(4) as u16));
                }
                "A" if f.len() >= 3 => {
                    a.aliases.insert(f[1].to_string(), f[2].to_string());
                }
                "W" if f.len() >= 7 => {
                    a.warps.entry(f[1].to_string()).or_default().push(Warp {
                        x: int(2) as u16,
                        y: int(3) as u16,
                        dest: f[4].to_string(),
                        dx: int(5) as u16,
                        dy: int(6) as u16,
                        mod_id: line_mod.clone(),
                    });
                }
                "N" if f.len() >= 6 => {
                    let name = line.splitn(6, ' ').nth(5).unwrap_or("").to_string();
                    // sr: `P@warper`, `N@healer`: a PlayRO NPC and its mod
                    let (kind, mod_id) = match f[4].split_once('@') {
                        Some((k, m)) => (k, Some(m.to_string())),
                        None => (f[4], None),
                    };
                    a.npcs.push(Npc {
                        map: f[1].to_string(),
                        x: int(2) as u16,
                        y: int(3) as u16,
                        kind: match kind {
                            "K" => NpcKind::Kafra,
                            "P" => NpcKind::Warper,
                            _ => NpcKind::Other,
                        },
                        name,
                        mod_id,
                    });
                }
                "S" if f.len() >= 6 => {
                    let name = line.splitn(6, ' ').nth(5).unwrap_or("").to_string();
                    a.spawns.push(Spawn {
                        map: f[1].to_string(),
                        mob_id: int(2),
                        count: int(3),
                        boss: f[4] == "1",
                        name,
                        mod_id: line_mod.clone(),
                    });
                }
                "L" if f.len() >= 7 => {
                    let name = line.splitn(8, ' ').nth(7).unwrap_or("").to_string();
                    let art = f[5].split_once(':').and_then(|(n, q)| Some((n.parse().ok()?, q.parse().ok()?)));
                    let town = f[6].split(' ').next().unwrap_or("").to_string();
                    a.lands.push(Land { name, x: num(1), y: num(2), w: num(3), h: num(4), art, town });
                }
                "R" if f.len() >= 4 => {
                    let name = line.splitn(4, ' ').nth(3).unwrap_or("").to_string();
                    a.regions.push(Region { x: num(1), y: num(2), name });
                }
                _ => {}
            }
        }
        if !a.maps.is_empty() {
            let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for m in &a.maps {
                b.0 = b.0.min(m.x);
                b.1 = b.1.min(m.y);
                b.2 = b.2.max(m.x + m.w as f32);
                b.3 = b.3.max(m.y + m.h as f32);
            }
            for l in &a.lands {
                b.0 = b.0.min(l.x);
                b.1 = b.1.min(l.y);
                b.2 = b.2.max(l.x + l.w);
                b.3 = b.3.max(l.y + l.h);
            }
            a.bounds = b;
        }
        a
    }

    /// The map an era alternate or copy stands in for (itself otherwise)
    pub fn base<'a>(&'a self, map: &'a str) -> &'a str {
        self.aliases.get(map).map(String::as_str).unwrap_or(map)
    }

    /// d56a: an era copy shown under its base map's own name (izlude_a..d, prt_fild08a..d): left out of search and
    /// the lists, which showed five "Izlude" rows, the copies first (no way there: they open through the eras)
    fn shadowed(&self, map: &str, display: &dyn Fn(&str) -> Option<String>) -> bool {
        let base = self.base(map);
        base != map && self.sizes.contains_key(base) && display(map).is_some_and(|n| Some(n) == display(base))
    }

    /// The atlas map `map` is (or stands in for)
    pub fn place(&self, map: &str) -> Option<&AtlasMap> {
        let key = crate::map_key(map);
        let i = self.index.get(&key).or_else(|| self.index.get(self.base(&key)))?;
        self.maps.get(*i)
    }

    /// wl: the land off the continent `map` is on (or is entered from)
    pub fn land_of(&self, map: &str) -> Option<&Land> {
        let (wx, wy) = self.world_of(map, (0.0, 0.0))?;
        self.lands.iter().find(|l| l.contains(wx, wy))
    }

    /// wl: a land as the search and the Lands list show it: its main town, named by the land
    fn land_hit(&self, land: &Land, display: &dyn Fn(&str) -> Option<String>) -> Hit {
        let mut hit = self.map_hit(&land.town, display);
        let towns: Vec<String> = self
            .maps
            .iter()
            .filter(|m| m.kind == MapKind::Town && land.contains(m.x, m.y))
            .map(|m| display(&m.name).unwrap_or_else(|| m.name.clone()))
            .collect();
        let maps = self.maps.iter().filter(|m| land.contains(m.x, m.y)).count();
        hit.label = land.name.clone();
        hit.kind = HitKind::Land;
        hit.detail = format!("Land · {} · {maps} map{}", towns.join(", "), if maps == 1 { "" } else { "s" });
        hit
    }

    /// The atlas map under a world point
    pub fn map_at(&self, wx: f32, wy: f32) -> Option<&AtlasMap> {
        // the smaller first: a town drawn over the field around it wins
        self.maps
            .iter()
            .filter(|m| m.contains(wx, wy))
            .min_by_key(|m| m.w as u32 * m.h as u32)
    }

    pub fn size(&self, map: &str) -> Option<(u16, u16)> {
        let key = crate::map_key(map);
        self.sizes.get(&key).map(|s| (s.0, s.1))
    }

    pub fn kind(&self, map: &str) -> MapKind {
        let key = crate::map_key(map);
        self.sizes
            .get(&key)
            .or_else(|| self.sizes.get(self.base(&key)))
            .map_or(MapKind::Other, |s| s.2)
    }

    /// Where a map off the atlas is entered from: the atlas map and its cell
    pub fn entrance(&self, map: &str) -> Option<(&AtlasMap, (u16, u16))> {
        let key = crate::map_key(map);
        let (atlas_map, x, y) = self.entrances.get(&key).or_else(|| self.entrances.get(self.base(&key)))?;
        Some((self.place(atlas_map)?, (*x, *y)))
    }

    /// A cell of any map on the atlas: the map's own place, or where its way in starts
    pub fn world_of(&self, map: &str, cell: (f32, f32)) -> Option<(f32, f32)> {
        if let Some(m) = self.place(map) {
            return Some(m.world(cell.0, cell.1));
        }
        let (m, (x, y)) = self.entrance(map)?;
        Some(m.world(x as f32, y as f32))
    }

    pub fn warps(&self, map: &str) -> &[Warp] {
        let key = crate::map_key(map);
        self.warps
            .get(&key)
            .or_else(|| self.warps.get(self.base(&key)))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn npcs_on<'a>(&'a self, map: &'a str) -> impl Iterator<Item = &'a Npc> + 'a {
        let key = crate::map_key(map);
        let base = self.base(&key).to_string();
        self.npcs.iter().filter(move |n| n.map == key || n.map == base)
    }

    /// sr: whether an NPC hit (a search's, a category's) at this cell is shown with the server's mods
    pub fn npc_shown_at(&self, map: &str, cell: (u16, u16), mods: Option<&std::collections::HashSet<String>>) -> bool {
        self.npcs.iter().filter(|n| n.map == map && (n.x, n.y) == cell).all(|n| n.shown(mods))
    }

    pub fn spawns_on<'a>(&'a self, map: &'a str) -> impl Iterator<Item = &'a Spawn> + 'a {
        let key = crate::map_key(map);
        self.spawns.iter().filter(move |s| s.map == key)
    }

    /// jx: where a monster spawns: (map, how many), the most first; `active` says whether a PlayRO mod's spawn lines
    /// count (server_caps::mod_active: an era off, a mod the server lacks); a copy of a map (izlude_a, prt_fild08a)
    /// is left out when its base has the monster too
    pub fn spawn_maps(&self, mob: u32, active: &dyn Fn(Option<&str>) -> bool) -> Vec<(String, u32)> {
        let mut by_map: Vec<(String, u32)> = Vec::new();
        let rows: Vec<&Spawn> = self.spawns.iter().filter(|s| s.mob_id == mob && active(s.mod_id.as_deref())).collect();
        for s in &rows {
            let base = self.base(&s.map);
            if base != s.map && rows.iter().any(|o| o.map == base) {
                continue;
            }
            match by_map.iter_mut().find(|(m, _)| *m == s.map) {
                Some((_, n)) => *n += s.count,
                None => by_map.push((s.map.clone(), s.count)),
            }
        }
        by_map.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        by_map
    }

    /// jx: the town nearest a map (for "spawns near ..."): off the continent its land's main town, else the atlas
    /// town closest to the map (a dungeon: to where its way in starts)
    pub fn nearest_town(&self, map: &str) -> Option<&str> {
        if let Some(land) = self.land_of(map) {
            return Some(land.town.as_str());
        }
        let (wx, wy) = self.world_of(map, (0.0, 0.0)).or_else(|| self.place(map).map(|m| m.centre()))?;
        let (wx, wy) = self.place(map).map(|m| m.centre()).unwrap_or((wx, wy));
        self.maps
            .iter()
            .filter(|m| m.kind == MapKind::Town && self.base(&m.name) == m.name)
            .min_by(|a, b| {
                let (ax, ay) = a.centre();
                let (bx, by) = b.centre();
                let da = (ax - wx).powi(2) + (ay - wy).powi(2);
                let db = (bx - wx).powi(2) + (by - wy).powi(2);
                da.total_cmp(&db)
            })
            .map(|m| m.name.as_str())
    }

    /// Every dungeon way in on an atlas map: the warp's cell and the dungeon it leads to
    pub fn dungeon_entrances<'a>(&'a self, map: &'a str) -> impl Iterator<Item = &'a Warp> + 'a {
        self.warps(map)
            .iter()
            .filter(move |w| self.place(&w.dest).is_none() && self.kind(&w.dest) == MapKind::Dungeon)
    }

    fn hit_kind(&self, map: &str) -> HitKind {
        match self.kind(map) {
            MapKind::Town => HitKind::Town,
            MapKind::Field => HitKind::Field,
            MapKind::Dungeon => HitKind::Dungeon,
            _ => HitKind::Map,
        }
    }

    fn finish(&self, mut hits: Vec<Hit>, from: Option<(f32, f32)>) -> Vec<Hit> {
        for h in &mut hits {
            h.distance = match (from, h.world) {
                (Some((fx, fy)), Some((wx, wy))) => Some(((wx - fx).powi(2) + (wy - fy).powi(2)).sqrt()),
                _ => None,
            };
        }
        hits.sort_by(|a, b| {
            let da = a.distance.unwrap_or(f32::MAX);
            let db = b.distance.unwrap_or(f32::MAX);
            da.total_cmp(&db).then_with(|| a.label.cmp(&b.label))
        });
        hits.truncate(MAX_HITS);
        hits
    }

    fn map_hit(&self, map: &str, display: &dyn Fn(&str) -> Option<String>) -> Hit {
        let (w, h) = self.size(map).unwrap_or((0, 0));
        let cell = (w / 2, h / 2);
        let name = display(map).unwrap_or_else(|| map.to_string());
        let kind = self.hit_kind(map);
        let detail = match self.entrance(map) {
            Some((m, _)) if self.place(map).is_none() => {
                format!("{} · {map} · from {}", kind.label(), display(&m.name).unwrap_or_else(|| m.name.clone()))
            }
            _ => format!("{} · {map}", kind.label()),
        };
        Hit {
            label: name,
            detail,
            kind,
            map: map.to_string(),
            cell,
            world: self.world_of(map, (cell.0 as f32, cell.1 as f32)),
            distance: None,
        }
    }

    /// The maps, NPCs and monsters whose names hold `query` (case aside), nearest to `from` (world) first.
    /// `display` names a map in English (the client's map name table)
    pub fn search(&self, query: &str, from: Option<(f32, f32)>, display: &dyn Fn(&str) -> Option<String>) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        let mut seen_maps = std::collections::HashSet::new();
        for (map, (_, _, kind)) in &self.sizes {
            if matches!(kind, MapKind::Interior | MapKind::Other) && !map.contains(&q) || self.shadowed(map, display) {
                continue;
            }
            let shown = display(map).unwrap_or_default().to_lowercase();
            if (map.contains(&q) || shown.contains(&q)) && self.world_of(map, (0.0, 0.0)).is_some() && seen_maps.insert(map.clone()) {
                hits.push(self.map_hit(map, display));
            }
        }
        for l in &self.lands {
            // (its town already found under the same name: once)
            if l.name.to_lowercase().contains(&q) && !hits.iter().any(|h: &Hit| h.map == l.town && h.label == l.name) {
                hits.push(self.land_hit(l, display));
            }
        }
        for n in &self.npcs {
            if n.name.to_lowercase().contains(&q) {
                let map_name = display(&n.map).unwrap_or_else(|| n.map.clone());
                hits.push(Hit {
                    label: n.name.clone(),
                    detail: format!("NPC · {map_name} {},{}", n.x, n.y),
                    kind: match n.kind {
                        NpcKind::Kafra => HitKind::Kafra,
                        NpcKind::Warper => HitKind::Warper,
                        NpcKind::Other => HitKind::Npc,
                    },
                    map: n.map.clone(),
                    cell: (n.x, n.y),
                    world: self.world_of(&n.map, (n.x as f32, n.y as f32)),
                    distance: None,
                });
            }
        }
        for s in &self.spawns {
            if s.name.to_lowercase().contains(&q) && crate::server_caps::mod_active(s.mod_id.as_deref()) {
                let (w, h) = self.size(&s.map).unwrap_or((0, 0));
                let map_name = display(&s.map).unwrap_or_else(|| s.map.clone());
                hits.push(Hit {
                    label: s.name.clone(),
                    detail: format!("{} · {map_name} · {} there", if s.boss { "Boss" } else { "Monster" }, s.count),
                    kind: HitKind::Monster,
                    map: s.map.clone(),
                    cell: (w / 2, h / 2),
                    world: self.world_of(&s.map, (w as f32 / 2.0, h as f32 / 2.0)),
                    distance: None,
                });
            }
        }
        // the closest of many same-named NPCs (Kafra Employee in every town) all stay: the nearest first
        self.finish(hits, from)
    }

    /// Every town, dungeon, Kafra or warper, nearest first
    pub fn category(&self, cat: Category, from: Option<(f32, f32)>, display: &dyn Fn(&str) -> Option<String>) -> Vec<Hit> {
        let mut hits = Vec::new();
        match cat {
            Category::Lands => {
                // west to east, as the map lays them out (not nearest first)
                let mut lands: Vec<&Land> = self.lands.iter().collect();
                lands.sort_by(|a, b| a.centre().0.total_cmp(&b.centre().0).then(a.y.total_cmp(&b.y)));
                let mut hits: Vec<Hit> = lands.into_iter().map(|l| self.land_hit(l, display)).collect();
                for h in &mut hits {
                    h.distance = from.zip(h.world).map(|((fx, fy), (wx, wy))| ((wx - fx).powi(2) + (wy - fy).powi(2)).sqrt());
                }
                return hits;
            }
            Category::Towns | Category::Dungeons => {
                let want = if cat == Category::Towns { MapKind::Town } else { MapKind::Dungeon };
                let mut seen_entrance = std::collections::HashSet::new();
                for (map, (_, _, kind)) in &self.sizes {
                    if *kind != want || self.world_of(map, (0.0, 0.0)).is_none() || self.shadowed(map, display) {
                        continue;
                    }
                    // a dungeon: its first floor only (the one an atlas warp leads into)
                    if want == MapKind::Dungeon {
                        let first = self.place(map).is_some()
                            || self.entrance(map).is_some_and(|(m, c)| {
                                self.warps(&m.name).iter().any(|w| w.dest == *map && (w.x, w.y) == c)
                            });
                        if !first || !seen_entrance.insert(map.clone()) {
                            continue;
                        }
                    }
                    hits.push(self.map_hit(map, display));
                }
            }
            Category::Kafras | Category::Warpers => {
                let want = if cat == Category::Kafras { NpcKind::Kafra } else { NpcKind::Warper };
                for n in self.npcs.iter().filter(|n| n.kind == want) {
                    let map_name = display(&n.map).unwrap_or_else(|| n.map.clone());
                    hits.push(Hit {
                        label: format!("{} — {map_name}", n.name),
                        detail: format!("{} {},{}", n.map, n.x, n.y),
                        kind: if want == NpcKind::Kafra { HitKind::Kafra } else { HitKind::Warper },
                        map: n.map.clone(),
                        cell: (n.x, n.y),
                        world: self.world_of(&n.map, (n.x as f32, n.y as f32)),
                        distance: None,
                    });
                }
            }
        }
        self.finish(hits, from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn era_copies_under_their_base_name_are_left_out() {
        let a = atlas();
        assert_eq!(a.base("izlude_a"), "izlude");
        let same = |m: &str| Some(if m.starts_with("izlude") { "Izlude".to_string() } else { m.to_string() });
        let towns = a.category(Category::Towns, None, &same);
        assert_eq!(towns.iter().filter(|h| ["izlude", "izlude_a", "izlude_b", "izlude_c", "izlude_d"].contains(&h.map.as_str())).count(), 1, "one Izlude");
        assert!(a.search("izlude", None, &same).iter().all(|h| !["izlude_a", "izlude_b", "izlude_c", "izlude_d"].contains(&h.map.as_str())));
        // without the names (unknown): every map stays
        assert!(a.category(Category::Towns, None, &none).iter().any(|h| h.map == "izlude_a"));
    }

    #[test]
    fn the_compiled_atlas_places_the_continent() {
        let a = atlas();
        assert!(a.maps.len() > 100, "{} maps", a.maps.len());
        let p = a.place("prontera").expect("prontera");
        assert_eq!(p.kind, MapKind::Town);
        // its fields join it edge to edge: prt_fild08 south of it, prt_fild05 west
        let south = a.place("prt_fild08").unwrap();
        assert!(south.y > p.y + p.h as f32 * 0.5, "prt_fild08 south of prontera");
        assert!((south.centre().0 - p.centre().0).abs() < 200.0);
        let west = a.place("prt_fild05").unwrap();
        assert!(west.x < p.x, "prt_fild05 west of prontera");
        // the painted map's fit is sane: kRO's ~58 px fields of ~380 cells
        assert!((a.painted.kx - 0.15).abs() < 0.05 && (a.painted.ky - 0.15).abs() < 0.05);
    }

    #[test]
    fn a_portal_cell_is_the_same_world_point_on_both_sides() {
        let a = atlas();
        // prontera's south gate (156, 22) leads to prt_fild08 (170, 375)
        let (x1, y1) = a.world_of("prontera", (156.0, 22.0)).unwrap();
        let (x2, y2) = a.world_of("prt_fild08", (170.0, 375.0)).unwrap();
        assert!((x1 - x2).abs() < 40.0 && (y1 - y2).abs() < 40.0, "{x1},{y1} vs {x2},{y2}");
    }

    #[test]
    fn era_towns_and_dungeons_find_their_place() {
        let a = atlas();
        assert_eq!(a.place("payo2").map(|m| m.name.as_str()), Some("payon"));
        assert_eq!(a.place("morocc_fut").map(|m| m.name.as_str()), Some("morocc"));
        assert_eq!(a.place("prt_xmas.gat").map(|m| m.name.as_str()), Some("prontera"));
        // a dungeon is off the atlas, but its way in is on it
        assert!(a.place("pay_dun00").is_none());
        let (m, _) = a.entrance("pay_dun00").expect("pay_dun00's entrance");
        assert!(m.name.starts_with("pay"), "{}", m.name);
        assert_eq!(a.kind("pay_dun00"), MapKind::Dungeon);
        assert!(a.world_of("prt_in", (10.0, 10.0)).is_some(), "an interior shows at its town's door");
    }

    #[test]
    fn monsters_search_their_fields_nearest_first() {
        let a = atlas();
        let from = a.world_of("prontera", (150.0, 150.0));
        let hits = a.search("poring", from, &none);
        let porings: Vec<&Hit> = hits.iter().filter(|h| h.label == "Poring").collect();
        assert!(porings.len() >= 3, "{hits:?}");
        let d: Vec<f32> = hits.iter().filter_map(|h| h.distance).collect();
        assert!(d.windows(2).all(|w| w[0] <= w[1]), "sorted by distance");
        assert_eq!(porings[0].kind, HitKind::Monster);
    }

    #[test]
    fn maps_search_by_their_english_name() {
        let a = atlas();
        let display = |m: &str| (m == "moc_fild12").then(|| "Sograt Desert 12".to_string());
        let hits = a.search("sograt", None, &display);
        assert_eq!(hits.first().map(|h| h.map.as_str()), Some("moc_fild12"));
        let kafras = a.category(Category::Kafras, a.world_of("geffen", (120.0, 60.0)), &none);
        assert!(kafras[0].map.starts_with("gef"), "the nearest Kafra is Geffen's: {:?}", kafras[0]);
        let towns = a.category(Category::Towns, None, &none);
        assert!(towns.iter().any(|h| h.map == "prontera"));
        let dungeons = a.category(Category::Dungeons, None, &none);
        assert!(dungeons.iter().any(|h| h.map == "pay_dun00"), "Payon Cave's first floor");
        assert!(!dungeons.iter().any(|h| h.map == "pay_dun03"), "not its lower floors");
    }

    #[test]
    fn the_appraiser_is_in_prontera_only_and_every_healer_stays() {
        // ap, nc (d57): PlayRO's Appraiser (npc/custom/playro/appraiser.txt) stands beside Prontera's Healer only;
        // the Healers stay in every town
        let a = atlas();
        let healers = a.npcs.iter().filter(|n| n.name == "Healer").count();
        assert!(healers >= 40, "{healers}");
        let appraisers: Vec<&Npc> = a.npcs.iter().filter(|n| n.name == "Appraiser").collect();
        assert_eq!(appraisers.iter().map(|n| (n.map.as_str(), n.x, n.y)).collect::<Vec<_>>(), [("prontera", 157, 190)]);
        assert!(a.npcs.iter().any(|n| n.name == "Healer" && n.map == "prontera" && n.x.abs_diff(157).max(n.y.abs_diff(190)) <= 5));
        // the search from Geffen still finds it (in Prontera)
        let from = a.world_of("geffen", (120.0, 60.0));
        let hits = a.search("appraiser", from, &none);
        let ours: Vec<_> = hits.iter().filter(|h| h.label == "Appraiser").map(|h| (h.map.as_str(), h.kind)).collect();
        assert_eq!(ours, [("prontera", HitKind::Npc)], "{hits:?}");
    }

    #[test]
    fn playro_npcs_carry_their_mod_and_hide_without_it() {
        // sr: atlas.txt's `kind@mod`: every warper and healer is PlayRO's; a Kafra and a stock NPC are no mod's
        let a = atlas();
        let warpers: Vec<&Npc> = a.npcs.iter().filter(|n| n.kind == NpcKind::Warper).collect();
        assert_eq!(warpers.len(), 49);
        assert!(warpers.iter().all(|n| n.mod_id.as_deref() == Some("warper")));
        assert!(a.npcs.iter().filter(|n| n.name == "Healer").all(|n| n.mod_id.as_deref() == Some("healer")));
        let mods = |n: &str| a.npcs.iter().find(|x| x.name == n && x.map == "prontera").and_then(|x| x.mod_id.clone());
        assert_eq!(mods("Wing Smith").as_deref(), Some("wing-smith"));
        assert_eq!(mods("Server Settings").as_deref(), Some("server-settings"));
        assert_eq!(mods("Keeper of Ages").as_deref(), Some("era-registry"));
        assert!(a.npcs.iter().filter(|n| n.kind == NpcKind::Kafra).all(|n| n.mod_id.is_none()));
        // shown: not known yet, all; a stock server (no mods), none of them; a PlayRO server, those of its mods
        let w = warpers[0];
        let stock = std::collections::HashSet::new();
        let playro: std::collections::HashSet<String> = ["warper".to_string()].into();
        assert!(w.shown(None) && !w.shown(Some(&stock)) && w.shown(Some(&playro)));
        let kafra = a.npcs.iter().find(|n| n.kind == NpcKind::Kafra).unwrap();
        assert!(kafra.shown(Some(&stock)));
        assert!(!a.npc_shown_at(&w.map, (w.x, w.y), Some(&stock)));
        assert!(a.npc_shown_at(&kafra.map, (kafra.x, kafra.y), Some(&stock)));
    }

    #[test]
    fn a_monsters_spawn_maps_and_the_town_near_them() {
        // jx: the drop lookup's spawns: Poring's maps, the most first; a closed field's spawn lines only with its mod
        let a = atlas();
        let all = |_: Option<&str>| true;
        let poring = a.spawn_maps(1002, &all);
        assert_eq!(poring.first().map(|(m, n)| (m.as_str(), *n)), Some(("prt_fild08", 87)));
        assert!(poring.iter().all(|(m, _)| !m.ends_with('a') || a.base(m) == m));
        let tagged: Vec<&Spawn> = a.spawns.iter().filter(|s| s.mod_id.as_deref() == Some("closed-fields")).collect();
        let mob = tagged[0].mob_id;
        let with = a.spawn_maps(mob, &all).len();
        let without = a.spawn_maps(mob, &|m: Option<&str>| m.is_none()).len();
        assert!(without < with, "{mob}: {without} / {with}");
        // the town near a field, a dungeon (by its way in), an island
        assert!(matches!(a.nearest_town("prt_fild08"), Some("prontera" | "izlude")), "{:?}", a.nearest_town("prt_fild08"));
        assert_eq!(a.nearest_town("pay_dun00"), Some("payon"));
        assert_eq!(a.nearest_town("gef_fild07"), Some("geffen"));
    }

    #[test]
    fn the_wing_smith_is_in_prontera_and_the_search_finds_her() {
        // ws (d57h): PlayRO's Wing Smith (npc/custom/playro/wing_smith.txt) in the row of PlayRO's NPCs in Prontera,
        // beside the Bulk Buyer Clerk; one only
        let a = atlas();
        let smiths: Vec<_> = a.npcs.iter().filter(|n| n.name == "Wing Smith").map(|n| (n.map.as_str(), n.x, n.y)).collect();
        assert_eq!(smiths, [("prontera", 167, 192)]);
        assert!(a.npcs.iter().any(|n| n.name == "Bulk Buyer Clerk" && n.map == "prontera" && n.x.abs_diff(167) <= 2));
        let from = a.world_of("geffen", (120.0, 60.0));
        for q in ["wing", "wing smith", "smith"] {
            let hits = a.search(q, from, &none);
            assert!(hits.iter().any(|h| h.label == "Wing Smith" && h.map == "prontera" && h.kind == HitKind::Npc), "{q}: {hits:?}");
        }
    }

    #[test]
    fn the_fields_renewal_closed_are_open_again_on_the_map() {
        // wx (d57): Fortress Saint Darmain (West)'s north exit and Zenhai Marsh's east exit, painted on their
        // minimaps, lead to Border of Papuchica Forest again (npc/custom/playro/closed_fields.txt), so the atlas
        // draws both exits and places cmd_fild05 north of cmd_fild06, east of cmd_fild03
        let a = atlas();
        let exit = |map: &str, dest: &str| a.warps(map).iter().find(|w| w.dest == dest).map(|w| (w.x, w.y));
        assert_eq!(exit("cmd_fild06", "cmd_fild05"), Some((150, 380)));
        assert_eq!(exit("cmd_fild03", "cmd_fild05"), Some((384, 165)));
        assert_eq!(exit("cmd_fild05", "cmd_fild06"), Some((148, 19)));
        assert_eq!(exit("cmd_fild05", "cmd_fild03"), Some((21, 163)));
        let (f5, f6, f3) = (a.place("cmd_fild05").unwrap(), a.place("cmd_fild06").unwrap(), a.place("cmd_fild03").unwrap());
        assert!(f5.y + 300.0 < f6.y && (f5.x - f6.x).abs() < 60.0, "north of Darmain West: {f5:?} {f6:?}");
        assert!(f5.x > f3.x + 300.0 && (f5.y - f3.y).abs() < 60.0, "east of Zenhai Marsh: {f5:?} {f3:?}");
        // and a warp line with a comment after it is a warp (prt_maze01's "/*To No.1-21*/")
        assert_eq!(exit("prt_maze01", "prt_maze01").is_some(), true);
        assert!(a.warps("prt_maze01").iter().any(|w| (w.x, w.y, w.dx, w.dy) == (22, 194, 16, 31)));
    }

    #[test]
    fn the_closed_fields_have_a_place_of_their_own_on_the_atlas() {
        // hg (d57i): Hugel Field 7 was off the atlas (its warps sit 30-45 cells in from the border, no kRO rect), so
        // standing there showed "You" over Hugel Field 5's dark box and its own visit lit nothing. world_atlas.py's
        // stitch places the closed fields beside their neighbours
        let a = atlas();
        for m in ["hu_fild07", "ein_fild02", "ein_fild10", "gef_fild14", "ra_fild02", "ra_fild07", "ra_fild09",
            "ra_fild10", "ra_fild11", "ra_fild13", "ve_fild05", "yuno_fild10"] {
            assert!(a.place(m).is_some_and(|p| p.name == m), "{m} has no place of its own");
            assert!(a.entrance(m).is_none(), "{m} is still drawn at a way in");
        }
        // Hugel Field 7: south of Hugel Field 5, east of Juno Field 2, north of Juno Field 9 (kRO's slot)
        let (h7, h5) = (a.place("hu_fild07").unwrap(), a.place("hu_fild05").unwrap());
        let (y2, y9) = (a.place("yuno_fild02").unwrap(), a.place("yuno_fild09").unwrap());
        assert!(h7.y > h5.y + 300.0 && (h7.x - h5.x).abs() < 60.0, "south of Hugel Field 5: {h7:?} {h5:?}");
        assert!(h7.x > y2.x + 300.0 && (h7.y - y2.y).abs() < 60.0, "east of Juno Field 2: {h7:?} {y2:?}");
        assert!(y9.y > h7.y + 300.0 && (h7.x - y9.x).abs() < 60.0, "north of Juno Field 9: {h7:?} {y9:?}");
        let e = crate::world_atlas::Explored::new(a, ["hu_fild07"]);
        assert!(e.has(a, "hu_fild07") && !e.has(a, "hu_fild05"));
    }

    #[test]
    fn the_sograt_desert_fields_episode_12_took_out_are_on_the_map() {
        // sd (d57h): moc_fild04-06/08-10/14/15 load again (map_conf.append.txt) with their pre-renewal warps
        // (closed_fields.txt): placed between Prontera's southern fields and Morroc, their exits drawn both ways
        let a = atlas();
        let exit = |map: &str, dest: &str| a.warps(map).iter().find(|w| w.dest == dest).map(|w| (w.x, w.y));
        assert_eq!(exit("prt_fild09", "moc_fild04"), Some((246, 16)));
        assert_eq!(exit("moc_fild04", "prt_fild09"), Some((92, 381)));
        assert_eq!(exit("prt_fild10", "moc_fild05"), Some((263, 20)));
        assert_eq!(exit("moc_fild07", "moc_fild06"), Some((381, 201)));
        assert_eq!(exit("moc_fild16", "moc_fild15").is_some(), true);
        assert_eq!(exit("moc_fild10", "morocc"), Some((19, 207)));
        let p = |m: &str| a.place(m).unwrap_or_else(|| panic!("{m} placed"));
        let (f4, f5, f9, p9) = (p("moc_fild04"), p("moc_fild05"), p("moc_fild09"), p("prt_fild09"));
        assert!(f4.y > p9.y + 300.0 && (f4.x - p9.x).abs() < 250.0, "Desert 4 south of Prontera Field 9: {f4:?} {p9:?}");
        assert!(f5.x + 300.0 < f4.x && (f5.y - f4.y).abs() < 60.0, "Desert 5 west of Desert 4: {f5:?} {f4:?}");
        assert!(f9.y > f5.y + 300.0 && (f9.x - f5.x).abs() < 60.0, "Desert 9 south of Desert 5: {f9:?} {f5:?}");
        // Morroc's own east gate still leads to the Dimensional Rift desert (Renewal's, the Ruined Morroc era's)
        assert_eq!(a.warps("morocc").iter().find(|w| (w.x, w.y) == (299, 207)).map(|w| w.dest.as_str()), Some("moc_fild20"));
    }
}

#[cfg(test)]
mod land_tests {
    use super::*;
    use crate::navigation::route::{Hop, Place, RouteOptions, no_grids, route};
    use crate::navigation::world::World;

    fn none(_: &str) -> Option<String> {
        None
    }

    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    const ISLAND_TOWNS: [&str; 15] = [
        "amatsu", "gonryun", "louyang", "ayothaya", "moscovia", "brasilis", "dewata", "malangdo", "malaya", "eclage",
        "splendide", "manuk", "mora", "dicastes01", "lasagna",
    ];

    #[test]
    fn the_lands_off_the_continent_are_islands_in_the_sea() {
        let a = atlas();
        assert!(a.lands.len() >= 15, "{} lands", a.lands.len());
        let (iw, ih) = (1280.0, 1024.0);
        let painted = a.painted.world_rect(iw, ih);
        for l in &a.lands {
            assert!(!overlap(painted, (l.x, l.y, l.w, l.h)), "{} off the painted continent", l.name);
            for o in a.lands.iter().filter(|o| o.name != l.name) {
                assert!(!overlap((l.x, l.y, l.w, l.h), (o.x, o.y, o.w, o.h)), "{} and {} apart", l.name, o.name);
            }
            // its main town is on it
            let t = a.place(&l.town).unwrap_or_else(|| panic!("{}'s town {}", l.name, l.town));
            assert!(l.contains(t.x, t.y) && l.contains(t.x + t.w as f32 - 1.0, t.y + t.h as f32 - 1.0));
        }
        for town in ISLAND_TOWNS {
            let m = a.place(town).unwrap_or_else(|| panic!("{town} on the atlas"));
            assert_eq!(m.kind, MapKind::Town, "{town}");
            let land = a.land_of(town).unwrap_or_else(|| panic!("{town}'s land"));
            assert!(a.maps.iter().filter(|o| land.contains(o.x, o.y)).all(|o| !overlap((m.x, m.y, m.w as f32, m.h as f32), (o.x + 17.0, o.y + 17.0, o.w as f32 - 34.0, o.h as f32 - 34.0)) || o.name == m.name), "{town} not under another map");
        }
        assert_eq!(a.land_of("gonryun").map(|l| l.name.as_str()), Some("Kunlun"));
        assert!(a.land_of("prontera").is_none());
        // the painted insets kRO made for eight of them
        assert_eq!(a.land_of("amatsu").and_then(|l| l.art), Some((1, 0)));
        assert_eq!(a.land_of("malaya").and_then(|l| l.art), Some((2, 3)));
    }

    #[test]
    fn an_island_stitches_its_fields_and_holds_its_interiors() {
        let a = atlas();
        // Amatsu and its field side by side on one land
        let (town, field) = (a.place("amatsu").unwrap(), a.place("ama_fild01").unwrap());
        assert_eq!(a.land_of("ama_fild01").map(|l| l.name.as_str()), Some("Amatsu"));
        let gap = |p: &AtlasMap, q: &AtlasMap| {
            let dx = (p.x - (q.x + q.w as f32)).max(q.x - (p.x + p.w as f32)).max(0.0);
            let dy = (p.y - (q.y + q.h as f32)).max(q.y - (p.y + p.h as f32)).max(0.0);
            dx.max(dy)
        };
        assert!(gap(town, field) < 40.0, "Amatsu's field joins it");
        // the New World's three towns on one land
        let nw = a.land_of("splendide").unwrap();
        assert_eq!(nw.name, "New World");
        assert_eq!(a.land_of("manuk").map(|l| l.name.as_str()), Some("New World"));
        // a house or dungeon there shows at its door on the island (you, when inside)
        assert_eq!(a.land_of("ama_in02").map(|l| l.name.as_str()), Some("Amatsu"));
        assert_eq!(a.land_of("gon_dun01").map(|l| l.name.as_str()), Some("Kunlun"));
        assert_eq!(a.entrance("lou_dun01").map(|(m, _)| m.name.as_str()), Some("louyang"));
        // you on Amatsu: a world point on its island
        let (wx, wy) = a.world_of("amatsu", (197.0, 86.0)).unwrap();
        assert!(a.land_of("amatsu").unwrap().contains(wx, wy));
        assert_eq!(a.map_at(wx, wy).map(|m| m.name.as_str()), Some("amatsu"));
    }

    #[test]
    fn search_and_the_lands_list_find_the_islands() {
        let a = atlas();
        let display = |m: &str| (m == "gonryun").then(|| "Kunlun".to_string());
        let from = a.world_of("prontera", (150.0, 150.0));
        let hits = a.search("kunlun", from, &display);
        let town: Vec<&Hit> = hits.iter().filter(|h| h.map == "gonryun" && h.label == "Kunlun").collect();
        assert_eq!(town.len(), 1, "the town once (not again as its land): {hits:?}");
        assert!(town[0].world.is_some() && town[0].distance.is_some());
        // a land named apart from its town: "new world" finds the land (Midgard Camp, its seed)
        let nw = a.search("new world", from, &none);
        assert!(nw.iter().any(|h| h.label == "New World" && h.map == "mid_camp"), "{nw:?}");
        let hits = a.search("amatsu", from, &none);
        let town = hits.iter().find(|h| h.map == "amatsu").expect("amatsu");
        assert!(town.world.is_some(), "on the atlas now");
        let lands = a.category(Category::Lands, from, &none);
        assert!(lands.len() >= 15);
        for name in ["Amatsu", "Kunlun", "Louyang", "Ayothaya", "Moscovia", "Brasilis", "Dewata", "Port Malaya", "Malangdo", "New World"] {
            assert!(lands.iter().any(|h| h.label == name), "{name} in Lands: {lands:?}");
        }
        assert!(lands.iter().all(|h| h.detail.starts_with("Land · ") && h.kind == HitKind::Land));
        assert!(Category::ALL.contains(&Category::Lands));
    }

    #[test]
    fn route_here_reaches_every_island_town_from_prontera() {
        let from = Place::new("prontera", 156, 180);
        for town in ISLAND_TOWNS {
            let (w, h) = atlas().size(town).unwrap();
            let to = Place::new(town, w / 2, h / 2);
            let r = route(World::shipped(), &from, &to, &RouteOptions::all(), &no_grids).unwrap_or_else(|| panic!("a way to {town}"));
            assert!(r.legs.iter().any(|l| matches!(l.hop, Hop::Warper { .. } | Hop::Kafra { .. })), "{town}: by warper ({:?})", r.legs);
        }
        // a field on an island: the warper, then its town's gate
        let r = route(World::shipped(), &from, &Place::new("ama_fild01", 200, 200), &RouteOptions::all(), &no_grids).expect("ama_fild01");
        assert!(r.maps().iter().any(|m| *m == "amatsu" || *m == "ama_fild01"));
    }

    #[test]
    fn npc_doors_place_their_dungeons_and_rachel_lines_up_with_its_roads() {
        // wm (d57l): a dungeon entered by an NPC (Thanatos Tower's door, the Culvert's guard) had no way in on the
        // atlas, so standing in it showed no "You"; world_atlas.py now places it by its way out or the NPC's warp
        let a = atlas();
        for (m, door) in [("tha_t01", "hu_fild01"), ("tha_t07", "hu_fild01"), ("prt_sewb1", "prt_fild05"),
            ("gefenia01", "geffen"), ("lhz_dun01", "lighthalzen"), ("ra_san01", "ra_temple")] {
            let (at, _) = a.entrance(m).unwrap_or_else(|| panic!("{m} has a way in"));
            assert_eq!(at.name, door, "{m}");
        }
        // an event room stays off (no "Poring" NPC beside Prontera in the search)
        assert!(a.entrance("poring_w01").is_none());
        // Rachel's east and west gates (y 125) meet the roads into Rachel Fields 11 and 12 (y 226): across a gate the
        // two ends were 76-90 cells out of line (the town slid north)
        let (r, f11, f12) = (a.place("rachel").unwrap(), a.place("ra_fild11").unwrap(), a.place("ra_fild12").unwrap());
        let gate = |m: &AtlasMap, cy: f32| m.y + m.h as f32 - cy;
        assert!((gate(r, 125.0) - gate(f12, 226.0)).abs() < 40.0, "{r:?} {f12:?}");
        assert!((gate(r, 125.0) - gate(f11, 226.0)).abs() < 40.0, "{r:?} {f11:?}");
    }
}
