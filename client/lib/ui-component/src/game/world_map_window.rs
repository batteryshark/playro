//! mE: the world map, modern: the continent's fields stitched edge to edge from their own minimaps
//! (`nostalre_game::world_atlas`), the painted kRO map over them when zoomed out (it fades as you come closer),
//! smooth zoom and pan (pinch and drag, the wheel, the controller's sticks and triggers), markers (you and your
//! facing, the party, towns, dungeon ways in, Kafras, warpers, quest marks, a pin of your own), names on focus and
//! regions far out, a search (maps in English, towns, dungeons, NPCs, monsters by the fields they spawn on) nearest
//! first, and a local view for any map (a dungeon's or interior's own minimap with its exits) with a World view of
//! where it is entered. "Route here" asks the client to route (track mD's navigation); no free teleport.
//!
//! One glass sheet over the screen (the game's part when upright), at the HUD's scale.
//!
//! fw: fog of war. With `explored` set (Settings › Comfort › Map fog on, and the server's list of the places the
//! character has been to), a place not yet been to is a dark silhouette with no minimap detail, a soft fog edge where
//! it meets explored land or the sea, no markers, no name ("Unexplored" when picked), out of the search, and its
//! "Route here" says "Not explored yet". The tracked quest's pin still shows (a hint, not a spoiler).

use crate::glass;
use crate::helper::window_chrome::{SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_game::world_atlas::{self, Atlas, AtlasMap, Category, Explored, Hit, HitKind, MapKind, NpcKind};
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;
use std::collections::HashSet;

pub const WORLD_MAP_WINDOW_ID: WidgetId = WidgetId(5800);
const CLOSE_BTN_ID: WidgetId = WidgetId(5801);
const MAP_AREA_ID: WidgetId = WidgetId(5802);
const SEARCH_FIELD_ID: WidgetId = WidgetId(5803);
const TAB_WORLD_ID: WidgetId = WidgetId(5804);
const TAB_LOCAL_ID: WidgetId = WidgetId(5805);
const SEARCH_BTN_ID: WidgetId = WidgetId(5806);
const ZOOM_IN_ID: WidgetId = WidgetId(5807);
const ZOOM_OUT_ID: WidgetId = WidgetId(5808);
const LOCATE_ID: WidgetId = WidgetId(5809);
const ROUTE_ID: WidgetId = WidgetId(5810);
const PIN_ID: WidgetId = WidgetId(5811);
const INSIDE_ID: WidgetId = WidgetId(5812);
const CARD_CLOSE_ID: WidgetId = WidgetId(5813);
const CHIP_BASE: u32 = 5814; // 5 (Category::ALL)
const RESULT_BASE: u32 = 5820; // up to RESULT_ROWS
const RESULT_ROWS: usize = 40;

pub const WORLD_MAP_TEX: &str = nostalre_resources::ui::WORLDMAP;
/// d57b: the fog's dark layer: the painted map without its grid of map borders
pub const WORLD_FOG_TEX: &str = nostalre_resources::ui::WORLDMAP_FOG;
const PLAYER_ARROW_TEX: &str = nostalre_resources::ui::minimap::MAP_ARROW;

/// Fallback until the texture is measured; the real image is 1280x1024.
const IMAGE_W: f32 = 1280.0;
const IMAGE_H: f32 = 1024.0;

/// Zoom is screen units per world cell. The painted map shows alone below `PAINTED_FULL`, fades out by
/// `PAINTED_GONE`; the minimaps load from `MINIMAPS_FROM`
const PAINTED_FULL: f32 = 0.16;
const PAINTED_GONE: f32 = 0.34;
const MINIMAPS_FROM: f32 = 0.13;
const ATLAS_MAX_ZOOM: f32 = 3.0;
/// The zoom the map opens at: your field and its neighbours
const OPEN_ZOOM: f32 = 0.55;
/// Markers (Kafras, warpers, dungeon ways in) from this zoom
const MARKERS_FROM: f32 = 0.3;
/// A tap moving less than this is a tap, not a drag
const TAP_SLOP: f32 = 9.0;
/// A map's width in cells, roughly (the search's distances in maps)
const MAP_CELLS: f32 = 380.0;

const SEA: [f32; 4] = glass::rgba(28, 46, 70, 1.0);
const SEA_DEEP: [f32; 4] = glass::rgba(18, 30, 50, 1.0);
const PLAYER: [f32; 4] = glass::rgba(255, 214, 60, 1.0);
const SELECT: [f32; 4] = glass::rgba(255, 236, 140, 1.0);
const KAFRA: [f32; 4] = glass::rgba(232, 92, 150, 1.0);
const WARPER: [f32; 4] = glass::rgba(146, 96, 232, 1.0);
const DUNGEON: [f32; 4] = glass::rgba(196, 92, 52, 1.0);
const EXIT: [f32; 4] = glass::rgba(70, 170, 240, 1.0);
const QUEST: [f32; 4] = glass::rgba(255, 170, 30, 1.0);
const PIN: [f32; 4] = glass::rgba(230, 60, 60, 1.0);
const NPC_DOT: [f32; 4] = glass::rgba(240, 240, 240, 0.9);
const SAVE: [f32; 4] = glass::rgba(80, 200, 120, 1.0);
/// wl: a land off the continent: its shallows (the frame) and, far out with no painted inset, its maps' ground
const SHALLOWS: [f32; 4] = glass::rgba(44, 72, 102, 1.0);
const SHORE: [f32; 4] = glass::rgba(150, 190, 220, 0.55);
const GROUND: [f32; 4] = glass::rgba(132, 150, 96, 1.0);
/// A land's name shows below this zoom (its towns' names take over closer in)
const LAND_NAMES_TO: f32 = 0.55;
/// fw: a place not yet been to: its land's dark silhouette, the painted map through a dark tint, the fog's soft edge
const FOG_LAND: [f32; 4] = glass::rgba(30, 36, 46, 1.0);
const FOG_TINT: [f32; 3] = [0.16, 0.18, 0.25];
const FOG_EDGE: [f32; 4] = glass::rgba(14, 18, 30, 0.85);
/// fx3 (rv3 W2): the names' priorities where they would overlap: you, then the quest, then towns, then the rest
const LABEL_YOU: u8 = 0;
const LABEL_QUEST: u8 = 1;
const LABEL_TOWN: u8 = 2;
const LABEL_OTHER: u8 = 3;
/// The quest pin's name: the quest's title, this many characters at most
const QUEST_LABEL_CHARS: usize = 24;

thread_local! {
    /// fx3: the names queued this frame (`label_p`)
    /// (priority, its places to try (x, baseline) in order, width, text, alpha)
    static LABELS: std::cell::RefCell<Vec<(u8, Vec<(f32, f32)>, f32, String, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What an unexplored place is called, and what its route says
pub const UNEXPLORED: &str = "Unexplored";
pub const NOT_EXPLORED: &str = "Not explored yet";

/// What the controller pressed while the map is up (the client routes them here: console.rs)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPad {
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L3,
    R3,
    Start,
    Up,
    Down,
    Left,
    Right,
}

/// "Route here": where the player asked to go (the client hands it to the navigation module)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteRequest {
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
enum View {
    Atlas,
    /// One map's own minimap and what is on it
    Local(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cam {
    x: f32,
    y: f32,
    zoom: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct Selection {
    map: String,
    cell: (u16, u16),
    label: String,
    detail: String,
    /// A whole map picked (its outline drawn), not a spot on it
    whole_map: bool,
    /// fw: a place not yet been to: no route
    fogged: bool,
}

#[derive(Default, Clone, Copy)]
struct PadAxes {
    left: [f32; 2],
    right: [f32; 2],
    lt: f32,
    rt: f32,
}

/// Something drawn on the map that a tap or the reticle can pick
struct Mark {
    x: f32,
    y: f32,
    map: String,
    cell: (u16, u16),
    label: String,
    detail: String,
    /// fw: it leads into a place not yet been to (a dungeon's way in)
    fogged: bool,
}

pub struct WorldMapWindow {
    pub has_grf_textures: bool,
    open: bool,
    /// Map the local player is on, without extension.
    pub current_map: Option<String>,
    pub map_width: i32,
    pub map_height: i32,
    pub player_position: Option<(f32, f32)>,
    pub player_direction: u8,
    /// The current map's quest marks (the server's minimap marks): cell and colour
    pub quest_marks: Vec<(u16, u16, [f32; 3])>,
    /// The tracked quest's next step, when the tracker knows one (map, x, y, label): track mD
    pub quest_pin: Option<(String, u16, u16, String)>,
    /// Where the player respawns, when the client knows it
    pub save_point: Option<(String, u16, u16)>,
    /// fw: the places revealed; None: no fog (Map fog off, or the server has not said yet)
    pub explored: Option<Explored>,
    /// sr: the server's PlayRO mods (the capability handshake): a PlayRO NPC (warper, healer...) of a mod it lacks
    /// is not shown; None: not known yet (all shown)
    pub server_mods: Option<std::collections::HashSet<String>>,
    /// sr: the warper's places the character has unlocked (the handshake's `PRS|u|`); None: not known (all)
    pub server_unlocked: Option<std::collections::HashSet<String>>,
    /// fw: what `explored` was made from (the client remakes it when this changes)
    pub explored_from: Option<(usize, usize, String)>,
    /// Set by "Route here"; the client takes it
    pub route_request: Option<RouteRequest>,
    /// The route "Route here" found (track mD's route finder): drawn on the map, summed up on the card
    route: Option<nostalre_game::navigation::route::Route>,
    route_summary: Option<(String, (u16, u16), String)>,
    image_size: (f32, f32),
    requested: HashSet<String>,
    loaded: HashSet<String>,
    view: View,
    cam: Cam,
    goal: Option<Cam>,
    centre_on_open: bool,
    /// fx3: the place `open_at` asked for, shown once the view is centred
    focus: Option<(String, (u16, u16), String)>,
    /// ta: one frame waited for the current map before the view opens on the atlas's middle
    centre_waited: bool,
    just_opened: bool,
    selected: Option<Selection>,
    pin: Option<(String, u16, u16)>,
    search: TextInput,
    search_open: bool,
    /// kb: the controller's Y in the search: its field takes the focus (the on-screen keyboard comes up for it)
    type_search: bool,
    last_query: String,
    category: Option<Category>,
    results: Vec<Hit>,
    result_pick: usize,
    result_top: usize,
    /// The press's start and the pointer's last place while a finger or the mouse drags the map
    drag: Option<((f32, f32), (f32, f32))>,
    drag_far: bool,
    pinch: Option<f32>,
    /// Frames the wheel is left alone after a pinch (the touch layer turns a pinch into wheel notches too)
    pinch_quiet: u8,
    pad: PadAxes,
    pad_presses: Vec<MapPad>,
    last_secs: Option<f32>,
    /// The viewport last frame (pad actions between frames)
    viewport: Rect,
    size: (f32, f32),
}

impl Default for WorldMapWindow {
    fn default() -> Self {
        Self::new()
    }
}

fn display(ctx: &BuildCtx, map: &str) -> Option<String> {
    ctx.data.map_name.as_ref().and_then(|t| t.display_name(map)).map(str::to_string)
}

fn display_or_id(ctx: &BuildCtx, map: &str) -> String {
    // wm: a map the name table lacks goes by the warper's name before its id; a name the warper's only adds to
    // ("Hugel Field", Hugel Field 2's and 6's) is the warper's ("Hugel Field 6"): the boxes, the card and the title
    let warper = nostalre_game::navigation::world::World::shipped().warper_name(map);
    match (display(ctx, map), warper) {
        (Some(d), Some(w)) if w.starts_with(d.as_str()) && w != d => w,
        (Some(d), _) => d,
        (None, Some(w)) => w,
        (None, None) => map.to_string(),
    }
}

/// A distance in cells as the search shows it
pub fn distance_label(d: Option<f32>) -> String {
    match d {
        None => String::new(),
        Some(d) if d < MAP_CELLS * 0.5 => "here".to_string(),
        // fx3 (rv3 W4): whole maps, "away" ("1.1 maps" read as a unit)
        Some(d) => match (d / MAP_CELLS).round().max(1.0) as u32 {
            1 => "1 map away".to_string(),
            n => format!("{n} maps away"),
        },
    }
}

/// `r` cut to `clip`, with its UVs cut alike; none when nothing is left
fn clip_uv(r: Rect, uv0: [f32; 2], uv1: [f32; 2], clip: Rect) -> Option<(Rect, [f32; 2], [f32; 2])> {
    let x0 = r.x.max(clip.x);
    let y0 = r.y.max(clip.y);
    let x1 = (r.x + r.w).min(clip.x + clip.w);
    let y1 = (r.y + r.h).min(clip.y + clip.h);
    if x1 <= x0 || y1 <= y0 || r.w <= 0.0 || r.h <= 0.0 {
        return None;
    }
    let u = |x: f32| uv0[0] + (uv1[0] - uv0[0]) * (x - r.x) / r.w;
    let v = |y: f32| uv0[1] + (uv1[1] - uv0[1]) * (y - r.y) / r.h;
    Some((Rect::new(x0, y0, x1 - x0, y1 - y0), [u(x0), v(y0)], [u(x1), v(y1)]))
}

fn textured(ui: &mut UiFrame, r: Rect, uv0: [f32; 2], uv1: [f32; 2], clip: Rect, tex: &str, color: [f32; 4]) {
    if let Some((r, a, b)) = clip_uv(r, uv0, uv1, clip) {
        let (v, i) = draw::quad_vertices_uv(r.x, r.y, r.w, r.h, a, b, color);
        ui.draw_calls.push(DrawCall { vertices: v.into(), indices: i.into(), texture: TextureRef::Named(tex.to_string().into()) });
    }
}

fn fill_clipped(ui: &mut UiFrame, r: Rect, clip: Rect, color: [f32; 4]) {
    if let Some((r, _, _)) = clip_uv(r, [0.0; 2], [1.0; 2], clip) {
        glass::fill(ui, r, color);
    }
}

/// fw: `r` filled with `rgb` at the alphas of its corners (top-left, top-right, bottom-right, bottom-left), cut to
/// `clip` (the alphas at the cut found along the way)
fn fade_clipped(ui: &mut UiFrame, r: Rect, clip: Rect, rgb: [f32; 4], a: [f32; 4]) {
    let Some((c, _, _)) = clip_uv(r, [0.0; 2], [1.0; 2], clip) else {
        return;
    };
    let at = |x: f32, y: f32| {
        let (u, v) = (((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
        let top = a[0] + (a[1] - a[0]) * u;
        let bottom = a[3] + (a[2] - a[3]) * u;
        rgb[3] * (top + (bottom - top) * v)
    };
    let vtx = |x: f32, y: f32| UiVertex { position: [x, y], tex_coord: [0.5, 0.5], color: [rgb[0], rgb[1], rgb[2], at(x, y)] };
    let (x0, y0, x1, y1) = (c.x, c.y, c.x + c.w, c.y + c.h);
    // a fan about the middle: a corner's fade comes out round, whichever corner holds it
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    glass::push(ui, (vec![vtx(x0, y0), vtx(x1, y0), vtx(x1, y1), vtx(x0, y1), vtx(mx, my)], vec![4, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0]));
}

fn outline_clipped(ui: &mut UiFrame, r: Rect, clip: Rect, width: f32, color: [f32; 4]) {
    fill_clipped(ui, Rect::new(r.x, r.y, r.w, width), clip, color);
    fill_clipped(ui, Rect::new(r.x, r.y + r.h - width, r.w, width), clip, color);
    fill_clipped(ui, Rect::new(r.x, r.y, width, r.h), clip, color);
    fill_clipped(ui, Rect::new(r.x + r.w - width, r.y, width, r.h), clip, color);
}

/// The part of a minimap's square image a `w` x `h` map takes: kRO fits the larger side and centres the other
fn minimap_uv(w: f32, h: f32) -> ([f32; 2], [f32; 2]) {
    let span = w.max(h).max(1.0);
    let (hu, hv) = (w / span / 2.0, h / span / 2.0);
    ([0.5 - hu, 0.5 - hv], [0.5 + hu, 0.5 + hv])
}

fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

impl WorldMapWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            open: false,
            current_map: None,
            map_width: 1,
            map_height: 1,
            player_position: None,
            player_direction: 0,
            quest_marks: Vec::new(),
            quest_pin: None,
            save_point: None,
            explored: None,
            server_mods: None,
            server_unlocked: None,
            explored_from: None,
            route_request: None,
            just_opened: false,
            route: None,
            route_summary: None,
            image_size: (IMAGE_W, IMAGE_H),
            requested: HashSet::new(),
            loaded: HashSet::new(),
            view: View::Atlas,
            cam: Cam { x: 0.0, y: 0.0, zoom: OPEN_ZOOM },
            goal: None,
            centre_on_open: true,
            focus: None,
            centre_waited: false,
            selected: None,
            pin: None,
            search: TextInput::new(40, false),
            search_open: false,
            type_search: false,
            last_query: String::new(),
            category: None,
            results: Vec::new(),
            result_pick: 0,
            result_top: 0,
            drag: None,
            drag_far: false,
            pinch: None,
            pinch_quiet: 0,
            pad: PadAxes::default(),
            pad_presses: Vec::new(),
            last_secs: None,
            viewport: Rect::new(0.0, 0.0, 1.0, 1.0),
            size: (IMAGE_W / 2.0, IMAGE_H / 2.0),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.just_opened = true;
        self.centre_on_open = true;
        self.last_secs = None;
    }

    /// fx3 (rv3 Q3): opens on a place (the quest's next step, "Show on map"): its map's own view where it is not on
    /// the atlas, the place picked with its card (Route here)
    pub fn open_at(&mut self, map: &str, cell: (u16, u16), label: String) {
        self.open();
        self.focus = Some((nostalre_game::map_key(map), cell, label));
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focus = None;
        self.selected = None;
        self.search_open = false;
        self.drag = None;
        self.pinch = None;
        self.pad_presses.clear();
    }

    /// d56a: true once after each opening (the client asks for the save point then)
    pub fn take_opened(&mut self) -> bool {
        std::mem::take(&mut self.just_opened)
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// The controller's sticks (-1..1, y up) and triggers (0..1) this frame, while the map is up
    pub fn pad_axes(&mut self, left: [f32; 2], right: [f32; 2], lt: f32, rt: f32) {
        self.pad = PadAxes { left, right, lt, rt };
    }

    /// A controller button while the map is up
    pub fn pad_press(&mut self, press: MapPad) {
        self.pad_presses.push(press);
    }

    /// Whether the search's text field is up (the client leaves typing to it)
    pub fn searching(&self) -> bool {
        self.open && self.search_open
    }

    /// Client reply to `RequestWorldMapTexture`. `loaded` is false when the GRF
    /// has no such file — most maps have no minimap image.
    pub fn texture_loaded(&mut self, path: &str, loaded: bool) {
        self.requested.insert(path.to_string());
        if loaded {
            self.loaded.insert(path.to_string());
        }
    }

    fn is_loaded(&self, path: &str) -> bool {
        self.loaded.contains(path)
    }

    pub fn on_map_changed(&mut self) {
        self.selected = None;
        self.centre_on_open = true;
        self.quest_marks.clear();
    }

    pub fn minimap_texture_path(map: &str) -> String {
        nostalre_resources::ui::minimap::of(map)
    }

    fn request(&mut self, path: String, events: &mut Vec<GameEvent>) {
        if self.requested.contains(&path) {
            return;
        }
        self.requested.insert(path.clone());
        events.push(GameEvent::RequestWorldMapTexture { path });
    }

    // --- the camera

    fn to_screen(&self, v: Rect, wx: f32, wy: f32) -> (f32, f32) {
        (v.x + v.w / 2.0 + (wx - self.cam.x) * self.cam.zoom, v.y + v.h / 2.0 + (wy - self.cam.y) * self.cam.zoom)
    }

    fn to_world(&self, v: Rect, sx: f32, sy: f32) -> (f32, f32) {
        (self.cam.x + (sx - v.x - v.w / 2.0) / self.cam.zoom, self.cam.y + (sy - v.y - v.h / 2.0) / self.cam.zoom)
    }

    /// The local view's map size (the current map's as the client measured it)
    fn local_size(&self, atlas: &Atlas, map: &str) -> (f32, f32) {
        if self.current_map.as_deref().is_some_and(|c| nostalre_game::same_map(c, map)) && self.map_width > 1 {
            return (self.map_width as f32, self.map_height as f32);
        }
        atlas.size(map).map_or((300.0, 300.0), |(w, h)| (w as f32, h as f32))
    }

    /// The zoom range of the view in `v`
    fn zoom_range(&self, atlas: &Atlas, v: Rect) -> (f32, f32) {
        match &self.view {
            View::Atlas => {
                let (x0, y0, x1, y1) = atlas.bounds;
                let fit = (v.w / (x1 - x0).max(1.0)).min(v.h / (y1 - y0).max(1.0));
                (fit * 0.85, ATLAS_MAX_ZOOM)
            }
            View::Local(map) => {
                let (w, h) = self.local_size(atlas, map);
                let fit = (v.w / w).min(v.h / h);
                (fit * 0.8, (fit * 8.0).max(4.0))
            }
        }
    }

    fn clamp_cam(&self, atlas: &Atlas, v: Rect, mut c: Cam) -> Cam {
        let (zmin, zmax) = self.zoom_range(atlas, v);
        c.zoom = c.zoom.clamp(zmin, zmax);
        let (x0, y0, x1, y1) = match &self.view {
            View::Atlas => atlas.bounds,
            View::Local(map) => {
                let (w, h) = self.local_size(atlas, map);
                (0.0, 0.0, w, h)
            }
        };
        c.x = c.x.clamp(x0, x1);
        c.y = c.y.clamp(y0, y1);
        c
    }

    /// The player's place in the view's coordinates
    fn player_world(&self, atlas: &Atlas) -> Option<(f32, f32)> {
        let map = self.current_map.as_deref()?;
        let (px, py) = self.player_position.unwrap_or((self.map_width as f32 / 2.0, self.map_height as f32 / 2.0));
        match &self.view {
            View::Atlas => atlas.world_of(map, (px, py)),
            View::Local(local) if nostalre_game::same_map(local, map) => {
                let (_, h) = self.local_size(atlas, local);
                Some((px, h - py))
            }
            View::Local(_) => None,
        }
    }

    /// A cell of `map` in the view's coordinates
    fn world_of(&self, atlas: &Atlas, map: &str, cell: (f32, f32)) -> Option<(f32, f32)> {
        match &self.view {
            View::Atlas => atlas.world_of(map, cell),
            View::Local(local) if nostalre_game::same_map(local, map) || atlas.base(local) == map => {
                let (_, h) = self.local_size(atlas, local);
                Some((cell.0, h - cell.1))
            }
            View::Local(_) => None,
        }
    }

    fn fly_to(&mut self, wx: f32, wy: f32, zoom: f32) {
        self.goal = Some(Cam { x: wx, y: wy, zoom });
    }

    /// fx3 (rv3 Q3): the place `open_at` asked for: picked, its card up, the view on it
    fn show_focus(&mut self, ctx: &BuildCtx, atlas: &Atlas, v: Rect, map: &str, cell: (u16, u16), label: String) {
        let view = if atlas.place(map).is_none() { View::Local(map.to_string()) } else { View::Atlas };
        self.set_view(atlas, view, v);
        let detail = format!("{} · {}", display_or_id(ctx, map), atlas.kind(map).label());
        self.selected = Some(Selection { map: map.to_string(), cell, label, detail, whole_map: false, fogged: false });
        if let Some((wx, wy)) = self.world_of(atlas, map, (cell.0 as f32, cell.1 as f32)) {
            let zoom = match self.view {
                View::Atlas => 0.9,
                View::Local(_) => self.cam.zoom,
            };
            self.fly_to(wx, wy, zoom);
        }
    }

    /// fx3 (rv3 W1, W3): the line over the atlas: "Remote Island is not on the world map" where your map is not on
    /// it, "Places appear as you visit them." while under five places are known
    fn atlas_caption(&self, ctx: &BuildCtx, atlas: &Atlas) -> Option<String> {
        if let Some(map) = self.current_map.as_deref()
            && atlas.place(map).is_none()
            && self.player_world(atlas).is_none()
        {
            return Some(format!("{} is not on the world map", display_or_id(ctx, map)));
        }
        self.explored.as_ref().filter(|e| e.len() < 5).map(|_| "Places appear as you visit them.".to_string())
    }

    /// Opens the view on `view`, centred on the player (or the map's middle)
    fn set_view(&mut self, atlas: &Atlas, view: View, v: Rect) {
        self.view = view;
        self.goal = None;
        let (zmin, _) = self.zoom_range(atlas, v);
        match self.view.clone() {
            View::Atlas => {
                let at = self
                    .player_world(atlas)
                    .or_else(|| self.selected.as_ref().and_then(|s| atlas.world_of(&s.map, (s.cell.0 as f32, s.cell.1 as f32))))
                    .unwrap_or_else(|| {
                        let (x0, y0, x1, y1) = atlas.bounds;
                        ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
                    });
                self.cam = Cam { x: at.0, y: at.1, zoom: OPEN_ZOOM.max(zmin) };
            }
            View::Local(map) => {
                let (w, h) = self.local_size(atlas, &map);
                self.cam = Cam { x: w / 2.0, y: h / 2.0, zoom: zmin / 0.8 };
            }
        }
    }

    /// The view the map opens on: the atlas when your map is on it, else your map's own
    fn open_view(&mut self, atlas: &Atlas, v: Rect) {
        let view = match self.current_map.as_deref() {
            Some(map) if atlas.place(map).is_none() => View::Local(nostalre_game::map_key(map)),
            _ => View::Atlas,
        };
        self.set_view(atlas, view, v);
    }

    fn step(&mut self, atlas: &Atlas, v: Rect, dt: f32) {
        // the controller: the left stick pans (faster further out), the right too; the triggers zoom
        let p = self.pad;
        let dead = |a: f32| if a.abs() < 0.18 { 0.0 } else { (a.abs() - 0.18) / 0.82 * a.signum() };
        let (sx, sy) = (dead(p.left[0]) + dead(p.right[0]), dead(p.left[1]) + dead(p.right[1]));
        if sx != 0.0 || sy != 0.0 {
            self.goal = None;
            let speed = 620.0 / self.cam.zoom;
            self.cam.x += sx * speed * dt;
            self.cam.y -= sy * speed * dt;
        }
        let zoom = p.rt - p.lt;
        if zoom.abs() > 0.05 {
            self.goal = None;
            self.cam.zoom *= (zoom * 2.2 * dt).exp();
        }
        if let Some(goal) = self.goal {
            let k = 1.0 - (-dt * 7.0).exp();
            self.cam.x += (goal.x - self.cam.x) * k;
            self.cam.y += (goal.y - self.cam.y) * k;
            self.cam.zoom = (self.cam.zoom.ln() + (goal.zoom.ln() - self.cam.zoom.ln()) * k).exp();
            if (goal.x - self.cam.x).abs() < 0.5 && (goal.y - self.cam.y).abs() < 0.5 && (goal.zoom / self.cam.zoom - 1.0).abs() < 0.01 {
                self.cam = goal;
                self.goal = None;
            }
        }
        self.cam = self.clamp_cam(atlas, v, self.cam);
        if let Some(g) = self.goal {
            self.goal = Some(self.clamp_cam(atlas, v, g));
        }
    }

    /// Zoom by `factor` keeping the world point under (sx, sy) where it is
    fn zoom_about(&mut self, atlas: &Atlas, v: Rect, factor: f32, sx: f32, sy: f32) {
        let before = self.to_world(v, sx, sy);
        let mut c = self.cam;
        c.zoom *= factor;
        c = self.clamp_cam(atlas, v, c);
        self.cam.zoom = c.zoom;
        let after = self.to_world(v, sx, sy);
        self.cam.x += before.0 - after.0;
        self.cam.y += before.1 - after.1;
        self.cam = self.clamp_cam(atlas, v, self.cam);
        self.goal = None;
    }

    // --- fw: the fog

    /// Whether `map` is a place not yet been to (never your own map)
    fn fogged(&self, atlas: &Atlas, map: &str) -> bool {
        let Some(e) = &self.explored else {
            return false;
        };
        if self.current_map.as_deref().is_some_and(|c| {
            nostalre_game::same_map(c, map) || atlas.base(&nostalre_game::map_key(c)) == nostalre_game::map_key(map)
        }) {
            return false;
        }
        !e.has(atlas, map)
    }

    /// wl's land with none of its maps been to
    fn fogged_land(&self, atlas: &Atlas, land: &world_atlas::Land) -> bool {
        let Some(e) = &self.explored else {
            return false;
        };
        let here = self.current_map.as_deref().and_then(|c| atlas.world_of(c, (0.0, 0.0)));
        !e.has_land(atlas, land) && !here.is_some_and(|(x, y)| land.contains(x, y))
    }

    /// The fog's soft edge on a place been to (`m`, its rect `r` on screen): where what lies beyond a stretch of its
    /// border was not been to (or is no map), a dark band fading in over `f` pixels, so the lit land melts into the dark
    fn fog_edges(&self, ui: &mut UiFrame, atlas: &Atlas, v: Rect, m: &AtlasMap, r: Rect, f: f32) {
        const SEGMENTS: usize = 8;
        let probe = 6.0;
        let dark = |wx: f32, wy: f32| atlas.map_at(wx, wy).is_none_or(|n| n.name != m.name && self.fogged(atlas, &n.name));
        let (mw, mh) = (m.w as f32, m.h as f32);
        for i in 0..SEGMENTS {
            let t0 = i as f32 / SEGMENTS as f32;
            let t1 = (i + 1) as f32 / SEGMENTS as f32;
            let tm = (t0 + t1) / 2.0;
            let (sx, sw) = (r.x + r.w * t0, r.w * (t1 - t0));
            let (sy, sh) = (r.y + r.h * t0, r.h * (t1 - t0));
            if dark(m.x + mw * tm, m.y - probe) {
                fade_clipped(ui, Rect::new(sx, r.y, sw, f), v, FOG_EDGE, [1.0, 1.0, 0.0, 0.0]);
            }
            if dark(m.x + mw * tm, m.y + mh + probe) {
                fade_clipped(ui, Rect::new(sx, r.y + r.h - f, sw, f), v, FOG_EDGE, [0.0, 0.0, 1.0, 1.0]);
            }
            if dark(m.x - probe, m.y + mh * tm) {
                fade_clipped(ui, Rect::new(r.x, sy, f, sh), v, FOG_EDGE, [1.0, 0.0, 0.0, 1.0]);
            }
            if dark(m.x + mw + probe, m.y + mh * tm) {
                fade_clipped(ui, Rect::new(r.x + r.w - f, sy, f, sh), v, FOG_EDGE, [0.0, 1.0, 1.0, 0.0]);
            }
        }
    }

    // --- picking

    fn select_hit(&mut self, atlas: &Atlas, hit: &Hit, v: Rect) {
        self.selected = Some(Selection {
            map: hit.map.clone(),
            cell: hit.cell,
            label: hit.label.clone(),
            detail: hit.detail.clone(),
            whole_map: matches!(hit.kind, HitKind::Town | HitKind::Field | HitKind::Dungeon | HitKind::Map | HitKind::Monster | HitKind::Land),
            // fx3 (rv3 W4): an unvisited town found by name still offers its route
            fogged: !matches!(hit.kind, HitKind::Land | HitKind::Town) && self.fogged(atlas, &hit.map),
        });
        // wl: a land: the whole island in view
        if hit.kind == HitKind::Land
            && let Some(l) = atlas.land_of(&hit.map)
        {
            self.view = View::Atlas;
            let (cx, cy) = l.centre();
            self.fly_to(cx, cy, (v.w / l.w).min(v.h / l.h) * 0.9);
            return;
        }
        // on the atlas when it shows there; a map off it (and not the local one) is shown by its way in
        let local_here = matches!(&self.view, View::Local(m) if nostalre_game::same_map(m, &hit.map));
        if !local_here && !matches!(self.view, View::Atlas) {
            self.view = View::Atlas;
        }
        if let Some((wx, wy)) = self.world_of(atlas, &hit.map, (hit.cell.0 as f32, hit.cell.1 as f32)) {
            let zoom = match self.view {
                View::Atlas if atlas.place(&hit.map).is_some() => 0.9,
                View::Atlas => 1.2,
                View::Local(_) => self.cam.zoom.max(self.zoom_range(atlas, v).0 * 2.0),
            };
            self.fly_to(wx, wy, zoom);
        }
    }

    fn map_selection(&self, ctx: &BuildCtx, atlas: &Atlas, map: &AtlasMap, cell: (u16, u16)) -> Selection {
        // fw: a place not been to: no name, nothing about it
        if self.fogged(atlas, &map.name) {
            return Selection { map: map.name.clone(), cell, label: UNEXPLORED.to_string(), detail: NOT_EXPLORED.to_string(), whole_map: true, fogged: true };
        }
        let name = display_or_id(ctx, &map.name);
        let detail = Self::place_detail(ctx, atlas, map);
        Selection { map: map.name.clone(), cell, label: name, detail, whole_map: true, fogged: false }
    }

    /// wm (d57l): the card's line under a place's name: the warper's name where it differs from the title
    /// ("Oz Gorge" titled, "Rachel Field 2" here), its kind, and its monsters, each kind once (a monster with two spawn lines read "Petite
    /// 60 ... Petite 20"), bosses first, then the most numerous; no map id, no counts (UI-POLISH-AUDIT world map)
    fn place_detail(ctx: &BuildCtx, atlas: &Atlas, map: &AtlasMap) -> String {
        let mut parts: Vec<String> = Vec::new();
        let title = display_or_id(ctx, &map.name);
        if let Some(w) = nostalre_game::navigation::world::World::shipped().warper_name(&map.name)
            && title != w
            && !title.starts_with(w.as_str())
        {
            parts.push(w);
        }
        parts.push(map.kind.label().to_string());
        let mut mobs: Vec<(String, bool, u32)> = Vec::new();
        for s in atlas.spawns_on(&map.name).filter(|s| nostalre_game::server_caps::mod_active(s.mod_id.as_deref())) {
            match mobs.iter_mut().find(|m| m.0 == s.name) {
                Some(m) => {
                    m.1 |= s.boss;
                    m.2 += s.count;
                }
                None => mobs.push((s.name.clone(), s.boss, s.count)),
            }
        }
        mobs.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
        if !mobs.is_empty() {
            parts.push(mobs.iter().take(4).map(|m| m.0.as_str()).collect::<Vec<_>>().join(", "));
        }
        parts.join(" · ")
    }

    fn pick_at(&mut self, ctx: &BuildCtx, atlas: &Atlas, v: Rect, marks: &[Mark], sx: f32, sy: f32) {
        let near = marks
            .iter()
            .map(|m| (((m.x - sx).powi(2) + (m.y - sy).powi(2)).sqrt(), m))
            .filter(|(d, _)| *d < 14.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, m)) = near {
            self.selected = Some(Selection {
                map: m.map.clone(),
                cell: m.cell,
                label: m.label.clone(),
                detail: m.detail.clone(),
                whole_map: false,
                fogged: m.fogged,
            });
            return;
        }
        let (wx, wy) = self.to_world(v, sx, sy);
        match &self.view {
            View::Atlas => {
                if let Some(map) = atlas.map_at(wx, wy) {
                    // ux: a tap on the map whose card is up puts the card away (the card has no ✕ of its own)
                    if self.selected.as_ref().is_some_and(|s| s.whole_map && s.map == map.name) {
                        self.selected = None;
                        return;
                    }
                    let (cx, cy) = map.cell(wx, wy);
                    self.selected = Some(self.map_selection(ctx, atlas, map, (cx.max(0.0) as u16, cy.max(0.0) as u16)));
                } else {
                    self.selected = None;
                }
            }
            View::Local(map) => {
                let (w, h) = self.local_size(atlas, map);
                if wx >= 0.0 && wy >= 0.0 && wx < w && wy < h {
                    let cell = (wx as u16, (h - wy) as u16);
                    let fogged = self.fogged(atlas, map);
                    self.selected = Some(Selection {
                        map: map.clone(),
                        cell,
                        label: if fogged { UNEXPLORED.to_string() } else { display_or_id(ctx, map) },
                        detail: if fogged { NOT_EXPLORED.to_string() } else { format!("{} · {},{}", atlas.kind(map).label(), cell.0, cell.1) },
                        whole_map: false,
                        fogged,
                    });
                } else {
                    self.selected = None;
                }
            }
        }
    }

    fn refresh_results(&mut self, ctx: &BuildCtx, atlas: &Atlas) {
        let query = self.search.text.clone();
        let from = self.current_map.as_deref().and_then(|m| {
            let (px, py) = self.player_position.unwrap_or((0.0, 0.0));
            atlas.world_of(m, (px, py))
        });
        let names = |m: &str| display(ctx, m);
        let mut results = if query.trim().is_empty() {
            atlas.category(self.category.unwrap_or(Category::Towns), from, &names)
        } else {
            atlas.search(&query, from, &names)
        };
        // sr: nor a PlayRO NPC the server does not have
        if self.server_mods.is_some() {
            results.retain(|h| {
                !matches!(h.kind, HitKind::Npc | HitKind::Warper) || atlas.npc_shown_at(&h.map, h.cell, self.server_mods.as_ref())
            });
        }
        // fw: the search does not find a place not been to (nor what is on it). fx3 (rv3 W4): a town typed by name
        // is found, "Not visited yet", with its route (a real place never "does not exist")
        if self.explored.is_some() {
            let typed = !query.trim().is_empty();
            results.retain(|h| match h.kind {
                HitKind::Land => atlas.land_of(&h.map).is_none_or(|l| !self.fogged_land(atlas, l)),
                HitKind::Town if typed => true,
                _ => !self.fogged(atlas, &h.map),
            });
        }
        self.results = results;
        self.last_query = query;
        self.result_pick = 0;
        self.result_top = 0;
    }

    fn open_search(&mut self, ctx: &BuildCtx, atlas: &Atlas) {
        self.search_open = true;
        self.search.text.clear();
        self.search.cursor_pos = 0;
        if self.category.is_none() {
            self.category = Some(Category::Towns);
        }
        self.refresh_results(ctx, atlas);
    }

    fn route_here(&mut self, ctx: &BuildCtx) {
        use nostalre_game::navigation::route::{Hop, Place, RouteOptions, no_grids, route};
        use nostalre_game::navigation::world::World;
        let Some(s) = self.selected.clone() else {
            return;
        };
        // fw: no way offered into a place not been to
        if s.fogged {
            self.route_summary = Some((s.map.clone(), s.cell, NOT_EXPLORED.to_string()));
            self.route = None;
            return;
        }
        let mut request = RouteRequest { map: s.map.clone(), x: s.cell.0, y: s.cell.1, label: s.label.clone() };
        let Some(here) = self.current_map.as_deref() else {
            self.route_request = Some(request);
            return;
        };
        let (px, py) = self.player_position.unwrap_or((0.0, 0.0));
        let from = Place::new(here, px.max(0.0) as u16, py.max(0.0) as u16);
        let to = Place::new(&s.map, s.cell.0, s.cell.1);
        // sr: through warpers only when the server has them (the handshake's mods; not known yet: as before, yes)
        let mut options = RouteOptions::all();
        options.warper = self.server_mods.as_ref().is_none_or(|m| m.contains("warper"));
        options.mods = self.server_mods.clone();
        options.unlocked = self.server_unlocked.clone();
        let mut found = route(World::shipped(), &from, &to, &options, &no_grids);
        // d56a: an era copy (izlude_a, payo2...) has no way there of its own: its base map's (an era on redirects
        // the walk on arrival)
        let base = nostalre_game::world_atlas::atlas().base(&s.map).to_string();
        if found.is_none() && base != s.map {
            found = route(World::shipped(), &from, &Place::new(&base, s.cell.0, s.cell.1), &options, &no_grids);
            request.map = base;
        }
        self.route_summary = Some((s.map.clone(), s.cell, match &found {
            None => "No way there found".to_string(),
            Some(r) => {
                let mut zeny = 0;
                let mut by = Vec::new();
                for leg in &r.legs {
                    match &leg.hop {
                        Hop::Kafra { zeny: z, .. } => {
                            zeny += z;
                            by.push("Kafra");
                        }
                        Hop::Warper { .. } => by.push("warper"),
                        _ => {}
                    }
                }
                let maps = r.legs.len();
                let mut t = format!("Route: {} map{} · ~{} steps", maps, if maps == 1 { "" } else { "s" }, r.cells());
                if !by.is_empty() {
                    by.dedup();
                    t.push_str(&format!(" · via {}", by.join(", ")));
                }
                if zeny > 0 {
                    t.push_str(&format!(" · {zeny} z"));
                }
                if let Some(next) = r.legs.first().and_then(|l| l.hop.lands()) {
                    t.push_str(&format!(" · first to {}", display_or_id(ctx, &next.map)));
                }
                t
            }
        }));
        // d56a: a way found: the client walks it (App::travel_to) and closes the map; none: the card says so
        if found.is_some() {
            self.route_request = Some(request);
        }
        self.route = found;
    }

    /// The found route as a line over the view (each leg's walk on the maps the view shows)
    fn draw_route(&self, ui: &mut UiFrame, atlas: &Atlas, v: Rect) {
        let Some(r) = &self.route else {
            return;
        };
        let mut pts: Vec<(f32, f32)> = Vec::new();
        for leg in &r.legs {
            for cell in [leg.from, leg.to] {
                if let Some((wx, wy)) = self.world_of(atlas, &leg.map, (cell.0 as f32, cell.1 as f32)) {
                    pts.push(self.to_screen(v, wx, wy));
                }
            }
        }
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if !(inside(v, a.0, a.1) || inside(v, b.0, b.1)) {
                continue;
            }
            glass::push(ui, glass::line_mesh([a.0, a.1], [b.0, b.1], 5.0, glass::rgba(20, 30, 60, 0.6)));
            glass::push(ui, glass::line_mesh([a.0, a.1], [b.0, b.1], 3.0, glass::rgba(90, 200, 255, 0.95)));
        }
    }

    fn toggle_pin(&mut self) {
        if let Some(s) = &self.selected {
            let same = self.pin.as_ref().is_some_and(|(m, x, y)| *m == s.map && (*x, *y) == s.cell);
            self.pin = if same { None } else { Some((s.map.clone(), s.cell.0, s.cell.1)) };
        }
    }

    /// The local view of the selection's map (or yours), or back to the atlas
    fn toggle_local(&mut self, atlas: &Atlas, v: Rect) {
        match &self.view {
            View::Local(_) => self.set_view(atlas, View::Atlas, v),
            View::Atlas => {
                let map = self
                    .selected
                    .as_ref()
                    .map(|s| s.map.clone())
                    .or_else(|| self.current_map.as_deref().map(nostalre_game::map_key));
                if let Some(map) = map {
                    self.set_view(atlas, View::Local(map), v);
                }
            }
        }
    }

    // --- drawing the map

    fn draw_atlas(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, atlas: &Atlas, v: Rect, events: &mut Vec<GameEvent>, marks: &mut Vec<Mark>) {
        let z = self.cam.zoom;
        let painted_a = ((PAINTED_GONE - z) / (PAINTED_GONE - PAINTED_FULL)).clamp(0.0, 1.0);
        let screen_of = |this: &Self, m: &AtlasMap| {
            let (x, y) = this.to_screen(v, m.x, m.y);
            Rect::new(x, y, m.w as f32 * z, m.h as f32 * z)
        };
        let in_view = |r: &Rect| !(r.x > v.x + v.w || r.y > v.y + v.h || r.x + r.w < v.x || r.y + r.h < v.y);
        // fw: the maps and lands not yet been to
        let fog_maps: HashSet<&str> = if self.explored.is_some() {
            atlas.maps.iter().filter(|m| self.fogged(atlas, &m.name)).map(|m| m.name.as_str()).collect()
        } else {
            HashSet::new()
        };
        let fog_lands: Vec<bool> = atlas.lands.iter().map(|l| self.fogged_land(atlas, l)).collect();
        // wl: the lands off the continent: each an island in its own shallows
        let land_rects: Vec<Rect> = atlas
            .lands
            .iter()
            .map(|l| {
                let (x, y) = self.to_screen(v, l.x, l.y);
                Rect::new(x, y, l.w * z, l.h * z)
            })
            .collect();
        for r in land_rects.iter().filter(|r| in_view(r)) {
            if let Some((c, _, _)) = clip_uv(*r, [0.0; 2], [1.0; 2], v) {
                let rad = (r.w.min(r.h) * 0.08).clamp(4.0, 28.0).min(c.w.min(c.h) / 2.0);
                glass::push(ui, glass::rounded(c, rad, SHALLOWS));
            }
            outline_clipped(ui, *r, v, 1.0, SHORE);
        }
        let fog = self.explored.is_some();
        let tint = |a: f32| [FOG_TINT[0], FOG_TINT[1], FOG_TINT[2], a];
        let painted_ready = self.is_loaded(WORLD_MAP_TEX);
        let (iw, ih) = self.image_size;
        let (pwx, pwy, pww, pwh) = atlas.painted.world_rect(iw, ih);
        let painted_uv = |px: f32, py: f32| [(px - pwx) / pww, (py - pwy) / pwh];
        // fw: under everything, the world in the dark: kRO's painted map through a dark tint (the shape of the land and
        // the sea, no detail), the islands' insets likewise; what was been to is lit over it
        if fog {
            // d57b: from the painted map without kRO's grid of map borders (built by the client; the painted map
            // itself until it is)
            let dark_tex = if self.is_loaded(WORLD_FOG_TEX) {
                WORLD_FOG_TEX
            } else {
                self.request(WORLD_FOG_TEX.to_string(), events);
                WORLD_MAP_TEX
            };
            if self.is_loaded(dark_tex) {
                let (x, y) = self.to_screen(v, pwx, pwy);
                textured(ui, Rect::new(x, y, pww * z, pwh * z), [0.0, 0.0], [1.0, 1.0], v, dark_tex, tint(1.0));
            }
            for (l, r) in atlas.lands.iter().zip(&land_rects).filter(|(_, r)| in_view(r)) {
                match l.art_uv().filter(|(tex, _, _)| self.is_loaded(tex)) {
                    Some((tex, a, b)) => textured(ui, *r, a, b, v, &tex, tint(1.0)),
                    None => {
                        for m in atlas.maps.iter().filter(|m| l.contains(m.x, m.y)) {
                            fill_clipped(ui, screen_of(self, m), v, FOG_LAND);
                        }
                    }
                }
            }
        }
        // the minimaps (the stitched continent and the lands), under the painted maps as they fade; fw: only of the
        // places been to (none asked for of the others)
        if painted_a < 1.0 && z >= MINIMAPS_FROM {
            let mut order: Vec<&AtlasMap> = atlas.maps.iter().filter(|m| !fog_maps.contains(m.name.as_str())).collect();
            // the larger first: a town drawn over the edge of a field around it
            order.sort_by_key(|m| std::cmp::Reverse(m.w as u32 * m.h as u32));
            for m in order {
                let r = screen_of(self, m);
                if !in_view(&r) {
                    continue;
                }
                let tex = Self::minimap_texture_path(&m.name);
                if self.is_loaded(&tex) {
                    let (a, b) = minimap_uv(m.w as f32, m.h as f32);
                    textured(ui, r, a, b, v, &tex, [1.0, 1.0, 1.0, 1.0]);
                } else {
                    fill_clipped(ui, r, v, glass::rgba(58, 74, 60, 0.6));
                    self.request(tex, events);
                }
            }
        }
        if painted_a > 0.0 && painted_ready {
            if fog {
                // fw: the painted map lit only over the places been to
                for m in atlas.maps.iter().filter(|m| !fog_maps.contains(m.name.as_str())) {
                    let r = screen_of(self, m);
                    if in_view(&r) {
                        textured(ui, r, painted_uv(m.x, m.y), painted_uv(m.x + m.w as f32, m.y + m.h as f32), v, WORLD_MAP_TEX, [1.0, 1.0, 1.0, painted_a]);
                    }
                }
            } else {
                let (x, y) = self.to_screen(v, pwx, pwy);
                textured(ui, Rect::new(x, y, pww * z, pwh * z), [0.0, 0.0], [1.0, 1.0], v, WORLD_MAP_TEX, [1.0, 1.0, 1.0, painted_a]);
            }
        }
        // wl: far out, a land is kRO's painted inset of it (Amatsu, Kunlun...), else its maps' ground; fw: lit only
        // over its maps been to
        if painted_a > 0.0 {
            for ((l, r), &fog_land) in atlas.lands.iter().zip(&land_rects).zip(&fog_lands).filter(|((_, r), _)| in_view(r)) {
                if fog_land {
                    continue;
                }
                let art = l.art_uv().filter(|(tex, _, _)| {
                    if self.is_loaded(tex) {
                        true
                    } else {
                        self.request(tex.clone(), events);
                        false
                    }
                });
                match art {
                    Some((tex, a, b)) if fog => {
                        let uv = |px: f32, py: f32| [a[0] + (b[0] - a[0]) * (px - l.x) / l.w, a[1] + (b[1] - a[1]) * (py - l.y) / l.h];
                        for m in atlas.maps.iter().filter(|m| l.contains(m.x, m.y) && !fog_maps.contains(m.name.as_str())) {
                            textured(ui, screen_of(self, m), uv(m.x, m.y), uv(m.x + m.w as f32, m.y + m.h as f32), v, &tex, [1.0, 1.0, 1.0, painted_a]);
                        }
                    }
                    Some((tex, a, b)) => textured(ui, *r, a, b, v, &tex, [1.0, 1.0, 1.0, painted_a]),
                    None => {
                        for m in atlas.maps.iter().filter(|m| l.contains(m.x, m.y) && !fog_maps.contains(m.name.as_str())) {
                            fill_clipped(ui, screen_of(self, m), v, [GROUND[0], GROUND[1], GROUND[2], painted_a]);
                        }
                    }
                }
            }
            // (the insets of the lands not been to are asked for: the dark layer draws them)
            if fog {
                for (l, _) in atlas.lands.iter().zip(&land_rects).filter(|(_, r)| in_view(r)) {
                    if let Some((tex, _, _)) = l.art_uv() {
                        self.request(tex, events);
                    }
                }
            }
        }
        // fw: the fog's soft edge: each place been to fades into the dark where what lies beyond was not
        if fog {
            for m in atlas.maps.iter().filter(|m| !fog_maps.contains(m.name.as_str())) {
                let r = screen_of(self, m);
                if in_view(&r) {
                    let f = (r.w.min(r.h) * 0.16).clamp(4.0, 60.0);
                    self.fog_edges(ui, atlas, v, m, r, f);
                }
            }
        }
        // the selection's map
        if let Some(sel) = &self.selected
            && sel.whole_map
            && let Some(m) = atlas.place(&sel.map)
        {
            outline_clipped(ui, screen_of(self, m), v, 2.0, SELECT);
        }
        // your map
        if let Some(m) = self.current_map.as_deref().and_then(|c| atlas.place(c)) {
            outline_clipped(ui, screen_of(self, m), v, 1.0, glass::rgba(255, 214, 60, 0.7));
        }
        // markers on the maps in view (fw: none on a place not been to)
        if z >= MARKERS_FROM {
            for m in &atlas.maps {
                let r = screen_of(self, m);
                if !in_view(&r) || fog_maps.contains(m.name.as_str()) {
                    continue;
                }
                let mut entrances: Vec<(f32, f32, String)> = Vec::new();
                for w in atlas.dungeon_entrances(&m.name) {
                    let (wx, wy) = m.world(w.x as f32, w.y as f32);
                    if entrances.iter().any(|(ex, ey, d)| *d == w.dest || ((ex - wx).abs() < 12.0 && (ey - wy).abs() < 12.0)) {
                        continue;
                    }
                    entrances.push((wx, wy, w.dest.clone()));
                }
                for (wx, wy, dest) in entrances {
                    let (sx, sy) = self.to_screen(v, wx, wy);
                    // fw: a way in seen from explored land, into a dungeon not been to: "???"
                    let fogged = self.fogged(atlas, &dest);
                    let name = if fogged { "???".to_string() } else { display_or_id(ctx, &dest) };
                    self.marker(ui, v, sx, sy, DUNGEON, "D");
                    if z >= 0.8 {
                        Self::label_beside(ui, v, sx, sy, 12.0, &name, 0.95, LABEL_OTHER);
                    }
                    let cell = atlas.size(&dest).map_or((0, 0), |(w, h)| (w / 2, h / 2));
                    let (label, detail) = if fogged {
                        (UNEXPLORED.to_string(), format!("Dungeon · way in · {NOT_EXPLORED}"))
                    } else {
                        (name, format!("Dungeon · {dest} · way in"))
                    };
                    marks.push(Mark { x: sx, y: sy, map: dest.clone(), cell, label, detail, fogged });
                }
                for n in atlas.npcs_on(&m.name).filter(|n| n.kind != NpcKind::Other && n.shown(self.server_mods.as_ref())) {
                    let (wx, wy) = m.world(n.x as f32, n.y as f32);
                    let (sx, sy) = self.to_screen(v, wx, wy);
                    let (color, glyph) = if n.kind == NpcKind::Kafra { (KAFRA, "K") } else { (WARPER, "W") };
                    self.marker(ui, v, sx, sy, color, glyph);
                    marks.push(Mark { x: sx, y: sy, map: n.map.clone(), cell: (n.x, n.y), label: n.name.clone(), detail: format!("{} · {} {},{}", if n.kind == NpcKind::Kafra { "Kafra" } else { "Warper" }, display_or_id(ctx, &n.map), n.x, n.y), fogged: false });
                }
            }
        }
        // names: the lands' (far out to mid zoom, over their frames), regions far out, towns from mid zoom, every map
        // close in; fw: a land not been to is "???", a map not been to has none
        if z < LAND_NAMES_TO {
            for ((l, r), &fog_land) in atlas.lands.iter().zip(&land_rects).zip(&fog_lands).filter(|((_, r), _)| in_view(r)) {
                let name = if fog_land { "???" } else { l.name.as_str() };
                // only where it fits over its island (the south row's neighbours are close far out)
                if glass::measure_bold(ui, name, 1.0) > r.w * 1.25 + 8.0 {
                    continue;
                }
                let sy = (r.y + 18.0).max(v.y + 16.0).min(r.y + r.h);
                Self::label(ui, v, r.x + r.w / 2.0, sy, name, if fog_land { 0.7 } else { 1.0 });
            }
        }
        if z < 0.26 {
            for r in &atlas.regions {
                // fw: a region's name once a place in it was been to (near its label)
                if fog && !atlas.maps.iter().any(|m| {
                    let (cx, cy) = m.centre();
                    !fog_maps.contains(m.name.as_str()) && (cx - r.x).abs() < 900.0 && (cy - r.y).abs() < 900.0
                }) {
                    continue;
                }
                let (sx, sy) = self.to_screen(v, r.x, r.y);
                Self::label(ui, v, sx, sy, &r.name, 1.0);
            }
        }
        for m in &atlas.maps {
            let town = m.kind == MapKind::Town;
            if !(town && z >= 0.12 || z >= 0.55) || fog_maps.contains(m.name.as_str()) {
                continue;
            }
            let (cx, cy) = m.centre();
            let (sx, sy) = self.to_screen(v, cx, cy);
            let name = display_or_id(ctx, &m.name);
            let a = if town { 1.0 } else { 0.8 };
            Self::label_p(ui, v, sx, sy - if town { 0.0 } else { m.h as f32 * z * 0.38 }, &name, a, if town { LABEL_TOWN } else { LABEL_OTHER });
        }
    }

    fn draw_local(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, atlas: &Atlas, v: Rect, map: &str, events: &mut Vec<GameEvent>, marks: &mut Vec<Mark>) {
        let z = self.cam.zoom;
        let (w, h) = self.local_size(atlas, map);
        let (x, y) = self.to_screen(v, 0.0, 0.0);
        let r = Rect::new(x, y, w * z, h * z);
        // fw: a floor not been to: its shape in the dark, fog all round, nothing on it (the quest pin still shows)
        if self.fogged(atlas, map) {
            let f = (r.w.min(r.h) * 0.10).clamp(12.0, 56.0);
            fill_clipped(ui, r, v, FOG_LAND);
            // a fog rim fading out all round
            let c = FOG_EDGE;
            fade_clipped(ui, Rect::new(r.x, r.y - f, r.w, f), v, c, [0.0, 0.0, 1.0, 1.0]);
            fade_clipped(ui, Rect::new(r.x, r.y + r.h, r.w, f), v, c, [1.0, 1.0, 0.0, 0.0]);
            fade_clipped(ui, Rect::new(r.x - f, r.y, f, r.h), v, c, [0.0, 1.0, 1.0, 0.0]);
            fade_clipped(ui, Rect::new(r.x + r.w, r.y, f, r.h), v, c, [1.0, 0.0, 0.0, 1.0]);
            fade_clipped(ui, Rect::new(r.x - f, r.y - f, f, f), v, c, [0.0, 0.0, 1.0, 0.0]);
            fade_clipped(ui, Rect::new(r.x + r.w, r.y - f, f, f), v, c, [0.0, 0.0, 0.0, 1.0]);
            fade_clipped(ui, Rect::new(r.x + r.w, r.y + r.h, f, f), v, c, [1.0, 0.0, 0.0, 0.0]);
            fade_clipped(ui, Rect::new(r.x - f, r.y + r.h, f, f), v, c, [0.0, 1.0, 0.0, 0.0]);
            glass::text_centered(ui, v.x + v.w / 2.0, v.y + v.h / 2.0, NOT_EXPLORED, glass::rgba(200, 210, 230, 0.9), glass::BODY);
            return;
        }
        let tex = Self::minimap_texture_path(map);
        let shown_tex = if self.is_loaded(&tex) {
            Some(tex)
        } else {
            self.request(tex.clone(), events);
            // an era alternate without its own minimap: its base map's
            let base = Self::minimap_texture_path(atlas.base(map));
            if base != tex {
                if self.is_loaded(&base) {
                    Some(base)
                } else {
                    self.request(base, events);
                    None
                }
            } else {
                None
            }
        };
        match shown_tex {
            Some(t) => {
                let (a, b) = minimap_uv(w, h);
                textured(ui, r, a, b, v, &t, [1.0, 1.0, 1.0, 1.0]);
            }
            None => {
                fill_clipped(ui, r, v, glass::rgba(60, 64, 72, 0.9));
                if self.requested.contains(&Self::minimap_texture_path(map)) {
                    glass::text_centered(ui, v.x + v.w / 2.0, v.y + v.h / 2.0, "No map of this place", glass::WHITE, glass::BODY);
                }
            }
        }
        outline_clipped(ui, r, v, 1.0, glass::rgba(255, 255, 255, 0.35));
        // exits: one marker per destination nearby
        let mut exits: Vec<(f32, f32, String)> = Vec::new();
        for wp in atlas.warps(map).iter().filter(|w| nostalre_game::server_caps::mod_active(w.mod_id.as_deref())) {
            let (wx, wy) = (wp.x as f32, h - wp.y as f32);
            if wp.dest == map || exits.iter().any(|(ex, ey, d)| *d == wp.dest && (ex - wx).abs() < 20.0 && (ey - wy).abs() < 20.0) {
                continue;
            }
            exits.push((wx, wy, wp.dest.clone()));
        }
        for (wx, wy, dest) in exits {
            let (sx, sy) = self.to_screen(v, wx, wy);
            let name = display_or_id(ctx, &dest);
            self.marker(ui, v, sx, sy, EXIT, "");
            Self::label_beside(ui, v, sx, sy, 12.0, &format!("→ {name}"), 0.95, LABEL_OTHER);
            marks.push(Mark { x: sx, y: sy, map: map.to_string(), cell: (wx as u16, (h - wy) as u16), label: format!("Exit to {name}"), detail: format!("Exit · {dest}"), fogged: false });
        }
        for n in atlas.npcs_on(map).filter(|n| n.shown(self.server_mods.as_ref())) {
            let (sx, sy) = self.to_screen(v, n.x as f32, h - n.y as f32);
            match n.kind {
                NpcKind::Kafra => self.marker(ui, v, sx, sy, KAFRA, "K"),
                NpcKind::Warper => self.marker(ui, v, sx, sy, WARPER, "W"),
                NpcKind::Other => {
                    if inside(v, sx, sy) {
                        glass::push(ui, glass::rounded(Rect::new(sx - 3.0, sy - 3.0, 6.0, 6.0), 3.0, NPC_DOT));
                    }
                    // fx3 (rv3 W2): beside its dot, not over it
                    if z >= 2.2 {
                        Self::label_beside(ui, v, sx, sy, 10.0, &n.name, 0.8, LABEL_OTHER);
                    }
                }
            }
            marks.push(Mark { x: sx, y: sy, map: map.to_string(), cell: (n.x, n.y), label: n.name.clone(), detail: format!("NPC · {} {},{}", display_or_id(ctx, map), n.x, n.y), fogged: false });
        }
        // the current map's quest marks
        if self.current_map.as_deref().is_some_and(|c| nostalre_game::same_map(c, map)) {
            for (qx, qy, rgb) in self.quest_marks.clone() {
                let (sx, sy) = self.to_screen(v, qx as f32, h - qy as f32);
                self.marker(ui, v, sx, sy, [rgb[0], rgb[1], rgb[2], 1.0], "!");
                marks.push(Mark { x: sx, y: sy, map: map.to_string(), cell: (qx, qy), label: "Quest".to_string(), detail: format!("Quest mark · {qx},{qy}"), fogged: false });
            }
        }
    }

    /// A round marker with a letter, `color` filled
    fn marker(&self, ui: &mut UiFrame, v: Rect, sx: f32, sy: f32, color: [f32; 4], glyph: &str) {
        if !inside(v, sx, sy) {
            return;
        }
        let d = 15.0;
        glass::push(ui, glass::rounded(Rect::new(sx - d / 2.0 - 1.5, sy - d / 2.0 - 1.5, d + 3.0, d + 3.0), d / 2.0 + 1.5, glass::WHITE));
        glass::push(ui, glass::rounded(Rect::new(sx - d / 2.0, sy - d / 2.0, d, d), d / 2.0, color));
        if !glyph.is_empty() {
            let w = glass::measure_bold(ui, glyph, 0.8);
            glass::text_bold(ui, (sx - w / 2.0).floor(), (sy + 4.0).floor(), glyph, glass::WHITE, 0.8);
        }
    }

    /// A name on the map, centred under (sx, sy), outlined
    fn label(ui: &mut UiFrame, v: Rect, sx: f32, sy: f32, text: &str, alpha: f32) {
        Self::label_p(ui, v, sx, sy, text, alpha, LABEL_OTHER);
    }

    /// fx3 (rv3 W2): a name queued with its priority (`LABEL_*`, lower first): drawn by `flush_labels`, where one
    /// that would overlap a name of higher priority is left out until zoomed in ("Wounde●Swordsman", "Captain
    /// Carocc" over "Lumin" over you)
    fn label_p(ui: &mut UiFrame, v: Rect, sx: f32, sy: f32, text: &str, alpha: f32, prio: u8) {
        let w = glass::measure_bold(ui, text, 1.0);
        let x = (sx - w / 2.0).floor();
        if x < v.x || x + w > v.x + v.w || sy < v.y + 12.0 || sy > v.y + v.h - 2.0 {
            return;
        }
        LABELS.with(|l| l.borrow_mut().push((prio, vec![(x, sy.floor())], w, text.to_string(), alpha)));
    }

    /// fx3 (rv3 W2): a marker's name beside it (a 4-point gap past its disc), right where there is room, else left,
    /// else under it (`below` down from its centre); the first of those clear of the names before it is drawn
    fn label_beside(ui: &mut UiFrame, v: Rect, sx: f32, sy: f32, below: f32, text: &str, alpha: f32, prio: u8) {
        const DISC: f32 = 9.0;
        const GAP: f32 = 4.0;
        let w = glass::measure_bold(ui, text, 1.0);
        let lh = glass::line(ui, 1.0);
        let mid = (sy + lh * 0.35).floor();
        let fits = |x: f32, y: f32| x >= v.x && x + w <= v.x + v.w && y >= v.y + 12.0 && y <= v.y + v.h - 2.0;
        let places: Vec<(f32, f32)> = [
            ((sx + DISC + GAP).floor(), mid),
            ((sx - DISC - GAP - w).floor(), mid),
            ((sx - w / 2.0).floor(), (sy + below).floor()),
        ]
        .into_iter()
        .filter(|&(x, y)| fits(x, y))
        .collect();
        if !places.is_empty() {
            LABELS.with(|l| l.borrow_mut().push((prio, places, w, text.to_string(), alpha)));
        }
    }

    /// fx3 (rv3 W2): the queued names, by priority, none over another
    fn flush_labels(ui: &mut UiFrame) {
        let mut queued = LABELS.with(|l| std::mem::take(&mut *l.borrow_mut()));
        queued.sort_by_key(|q| q.0);
        let lh = glass::line(ui, 1.0);
        let mut kept: Vec<Rect> = Vec::new();
        for (_, places, w, text, alpha) in queued {
            let clear = places.into_iter().find_map(|(x, y)| {
                let r = Rect::new(x - 2.0, y - lh * 0.8 - 1.0, w + 4.0, lh + 2.0);
                (!kept.iter().any(|k| k.x < r.x + r.w && r.x < k.x + k.w && k.y < r.y + r.h && r.y < k.y + k.h)).then_some((x, y, r))
            });
            let Some((x, y, r)) = clear else { continue };
            kept.push(r);
            glass::text_on_world(ui, x, y, &text, alpha);
        }
    }

    /// You, the party, the pin, the quest step, the save point: over either view
    fn draw_people(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, atlas: &Atlas, v: Rect, marks: &mut Vec<Mark>) {
        if let Some(party) = ctx.party {
            let current = self.current_map.clone().unwrap_or_default();
            for member in &party.members {
                if member.aid == ctx.local_aid || !member.online {
                    continue;
                }
                let on_ours = nostalre_game::same_map(&member.map, &current);
                let cell = if on_ours && member.has_live_position {
                    (member.x as f32, member.y as f32)
                } else {
                    atlas.size(&nostalre_game::map_key(&member.map)).map_or((0.0, 0.0), |(w, h)| (w as f32 / 2.0, h as f32 / 2.0))
                };
                let Some((wx, wy)) = self.world_of(atlas, &nostalre_game::map_key(&member.map), cell) else {
                    continue;
                };
                let (sx, sy) = self.to_screen(v, wx, wy);
                if inside(v, sx, sy) {
                    let c = Self::party_color(member.aid);
                    glass::push(ui, glass::rounded(Rect::new(sx - 6.0, sy - 6.0, 12.0, 12.0), 6.0, glass::WHITE));
                    glass::push(ui, glass::rounded(Rect::new(sx - 4.5, sy - 4.5, 9.0, 9.0), 4.5, c));
                    Self::label_beside(ui, v, sx, sy, -9.0, &member.name, 0.95, LABEL_QUEST);
                }
                marks.push(Mark { x: sx, y: sy, map: nostalre_game::map_key(&member.map), cell: (cell.0 as u16, cell.1 as u16), label: member.name.clone(), detail: format!("Party · {}", display_or_id(ctx, &member.map)), fogged: false });
            }
        }
        if let Some((map, x, y, label)) = self.quest_pin.clone()
            && let Some((wx, wy)) = self.world_of(atlas, &map, (x as f32, y as f32))
        {
            let (sx, sy) = self.to_screen(v, wx, wy);
            self.marker(ui, v, sx, sy, QUEST, "!");
            // wl: what the step is, under the pin. fx3 (rv3 W2): the quest's title only, short (the card says the step)
            if inside(v, sx, sy) && self.cam.zoom >= MARKERS_FROM {
                Self::label_beside(ui, v, sx, sy, 13.0, &quest_pin_name(&label), 1.0, LABEL_QUEST);
            }
            marks.push(Mark { x: sx, y: sy, map: map.clone(), cell: (x, y), label: label.clone(), detail: format!("Quest step · {} {x},{y}", display_or_id(ctx, &map)), fogged: false });
        }
        if let Some((map, x, y)) = self.save_point.clone()
            && let Some((wx, wy)) = self.world_of(atlas, &map, (x as f32, y as f32))
        {
            let (sx, sy) = self.to_screen(v, wx, wy);
            self.marker(ui, v, sx, sy, SAVE, "S");
            marks.push(Mark { x: sx, y: sy, map: map.clone(), cell: (x, y), label: "Save point".to_string(), detail: format!("Save point · {}", display_or_id(ctx, &map)), fogged: false });
        }
        if let Some((map, x, y)) = self.pin.clone()
            && let Some((wx, wy)) = self.world_of(atlas, &map, (x as f32, y as f32))
        {
            let (sx, sy) = self.to_screen(v, wx, wy);
            if inside(v, sx, sy) {
                // a map pin: a disc on a stem
                glass::fill(ui, Rect::new(sx - 1.0, sy - 14.0, 2.0, 14.0), glass::INK);
                glass::push(ui, glass::rounded(Rect::new(sx - 8.0, sy - 26.0, 16.0, 16.0), 8.0, glass::WHITE));
                glass::push(ui, glass::rounded(Rect::new(sx - 6.0, sy - 24.0, 12.0, 12.0), 6.0, PIN));
            }
        }
        // you: the arrow and a halo; off the atlas (a dungeon), at its way in, faint
        if let Some((wx, wy)) = self.player_world(atlas) {
            let (sx, sy) = self.to_screen(v, wx, wy);
            if inside(v, sx, sy) {
                let entered_from = matches!(self.view, View::Atlas) && self.current_map.as_deref().is_some_and(|m| atlas.place(m).is_none());
                let halo = 11.0 + (ui.elapsed_secs * 3.0).sin().abs() * 3.0;
                glass::push(ui, glass::rounded(Rect::new(sx - halo, sy - halo, halo * 2.0, halo * 2.0), halo, [PLAYER[0], PLAYER[1], PLAYER[2], 0.35]));
                let angle = crate::game::minimap_window::MinimapWindow::direction_angle(self.player_direction);
                let a = if entered_from { 0.6 } else { 1.0 };
                let (vv, ii) = draw::quad_vertices_rotated(sx, sy, 18.0, angle, [1.0, 1.0, 1.0, a]);
                ui.draw_calls.push(DrawCall { vertices: vv.into(), indices: ii.into(), texture: TextureRef::Named(PLAYER_ARROW_TEX.into()) });
                if entered_from {
                    let name = display_or_id(ctx, self.current_map.as_deref().unwrap_or(""));
                    Self::label_beside(ui, v, sx, sy, 22.0, &format!("You: {name}"), 1.0, LABEL_YOU);
                }
            }
        }
    }

    /// One stable colour per account id: the original gives each party member a
    /// distinguishable dot, with no table behind it.
    fn party_color(aid: u32) -> [f32; 4] {
        const PALETTE: [[f32; 3]; 6] = [
            [0.30, 0.85, 1.00],
            [1.00, 0.60, 0.20],
            [0.55, 1.00, 0.45],
            [1.00, 0.45, 0.85],
            [0.95, 0.90, 0.35],
            [0.60, 0.60, 1.00],
        ];
        let c = PALETTE[(aid as usize) % PALETTE.len()];
        [c[0], c[1], c[2], 1.0]
    }

    /// The sheet and its parts on a screen `sw` x `sh`: (sheet, top bar, viewport)
    fn layout(sw: f32, sh: f32, bar_h: f32) -> (Rect, Rect, Rect) {
        let m = if sw < 700.0 || sh < 420.0 { 6.0 } else { 12.0 };
        let sheet = Rect::new(m, m, (sw - 2.0 * m).max(64.0), (sh - 2.0 * m).max(64.0));
        let bar = Rect::new(sheet.x + 8.0, sheet.y + 6.0, sheet.w - 16.0, bar_h);
        let view = Rect::new(sheet.x + 6.0, bar.y + bar.h + 6.0, sheet.w - 12.0, sheet.h - bar_h - 18.0);
        (sheet, bar, view)
    }

    /// The search panel's rect: a column at the left when wide, the lower half when upright
    fn search_rect(v: Rect) -> Rect {
        if v.h > v.w * 1.1 {
            Rect::new(v.x + 6.0, v.y + v.h * 0.42, v.w - 12.0, v.h * 0.58 - 6.0)
        } else {
            Rect::new(v.x + 6.0, v.y + 6.0, (v.w * 0.42).clamp(260.0, 420.0).min(v.w - 12.0), v.h - 12.0)
        }
    }

    fn card_rect(&self, ui: &UiFrame, v: Rect) -> Rect {
        let w = (v.w - 12.0).min(460.0);
        let h = glass::line(ui, glass::TITLE) + glass::line(ui, 1.0) * 2.0 + 56.0;
        let x = if self.search_open && v.h <= v.w * 1.1 { v.x + v.w - w - 6.0 } else { v.x + 6.0 };
        let y = if self.search_open && v.h > v.w * 1.1 { v.y + 6.0 } else { v.y + v.h - h - 6.0 };
        Rect::new(x, y, w, h)
    }

    fn handle_pad(&mut self, ctx: &BuildCtx, atlas: &Atlas, v: Rect, marks: &[Mark]) -> bool {
        let presses = std::mem::take(&mut self.pad_presses);
        let mut close = false;
        for p in presses {
            if self.search_open {
                match p {
                    MapPad::Up => {
                        self.result_pick = self.result_pick.saturating_sub(1);
                        continue;
                    }
                    MapPad::Down => {
                        self.result_pick = (self.result_pick + 1).min(self.results.len().saturating_sub(1));
                        continue;
                    }
                    MapPad::L1 | MapPad::R1 | MapPad::Left | MapPad::Right => {
                        let i = Category::ALL.iter().position(|c| Some(*c) == self.category).unwrap_or(0);
                        let n = Category::ALL.len();
                        let step = if matches!(p, MapPad::L1 | MapPad::Left) { n - 1 } else { 1 };
                        self.category = Some(Category::ALL[(i + step) % n]);
                        self.search.text.clear();
                        self.search.cursor_pos = 0;
                        self.refresh_results(ctx, atlas);
                        continue;
                    }
                    MapPad::A => {
                        if let Some(hit) = self.results.get(self.result_pick).cloned() {
                            self.select_hit(atlas, &hit, v);
                            if v.h > v.w * 1.1 {
                                self.search_open = false;
                            }
                        }
                        continue;
                    }
                    MapPad::B | MapPad::X => {
                        self.search_open = false;
                        continue;
                    }
                    MapPad::Y => {
                        self.type_search = true;
                        continue;
                    }
                    _ => {}
                }
            }
            match p {
                MapPad::A => {
                    let (cx, cy) = (v.x + v.w / 2.0, v.y + v.h / 2.0);
                    self.pick_at(ctx, atlas, v, marks, cx, cy);
                }
                MapPad::B => {
                    if self.selected.is_some() {
                        self.selected = None;
                    } else {
                        close = true;
                    }
                }
                MapPad::X => self.open_search(ctx, atlas),
                MapPad::Y => self.toggle_local(atlas, v),
                MapPad::Start => self.route_here(ctx),
                MapPad::L3 => self.toggle_pin(),
                MapPad::R3 => {
                    if let Some((wx, wy)) = self.player_world(atlas) {
                        self.fly_to(wx, wy, self.cam.zoom.max(OPEN_ZOOM));
                    }
                }
                MapPad::L1 => self.fly_to(self.cam.x, self.cam.y, self.cam.zoom / 2.0),
                MapPad::R1 => self.fly_to(self.cam.x, self.cam.y, self.cam.zoom * 2.0),
                // the D-pad nudges by a third of the view
                MapPad::Up | MapPad::Down | MapPad::Left | MapPad::Right => {
                    let (dx, dy) = match p {
                        MapPad::Up => (0.0, -1.0),
                        MapPad::Down => (0.0, 1.0),
                        MapPad::Left => (-1.0, 0.0),
                        _ => (1.0, 0.0),
                    };
                    let step = v.w.min(v.h) / 3.0 / self.cam.zoom;
                    let base = self.goal.unwrap_or(self.cam);
                    self.fly_to(base.x + dx * step, base.y + dy * step, base.zoom);
                }
            }
        }
        close
    }
}

impl Window for WorldMapWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }

    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(WORLD_MAP_TEX)
            && w > 0
            && h > 0
        {
            self.image_size = (w as f32, h as f32);
        }
    }

    fn window_size(&self) -> (f32, f32) {
        self.size
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        vec![TITLEBAR_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, PLAYER_ARROW_TEX]
    }
}

impl InGameWindow for WorldMapWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.search_open {
            self.search_open = false;
        } else if self.selected.is_some() {
            self.selected = None;
        } else {
            self.close();
        }
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        let mut events = Vec::new();
        let atlas = world_atlas::atlas();
        if !self.is_loaded(WORLD_MAP_TEX) {
            self.request(WORLD_MAP_TEX.to_string(), &mut events);
        }
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let bar_h = (glass::line(ui, glass::TITLE) + 14.0).max(40.0);
        let (sheet, bar, v) = Self::layout(sw, sh, bar_h);
        self.size = (sheet.w, sheet.h);
        self.viewport = v;
        // ta: the ✕ as every other sheet's: the large one over the sheet's top right corner (it was a small one in the
        // bar); the window takes its whole tap area
        let touch = ui.touch_min().max(44.0).ceil();
        let close_r = {
            let r = glass::close_rect(sheet, touch);
            Rect::new(r.x.min(sw - r.w - 2.0), r.y.max(2.0), r.w, r.h)
        };
        let win_r = glass::union(sheet, ui.touch_hit(close_r));
        let win = ui.window_fixed(WORLD_MAP_WINDOW_ID, win_r.w, win_r.h, win_r.x, win_r.y);
        let _ = win;
        // ta: opened from the portrait deck, the map's first frame came before the client told it where you are
        // (it opened on the atlas's middle, dark and unexplored): the view waits a frame for the map
        if self.centre_on_open && (self.current_map.is_some() || self.centre_waited) {
            self.centre_on_open = false;
            self.centre_waited = false;
            self.open_view(atlas, v);
            if let Some((map, cell, label)) = self.focus.take() {
                self.show_focus(ctx, atlas, v, &map, cell, label);
            }
        } else if self.centre_on_open {
            self.centre_waited = true;
            self.set_view(atlas, View::Atlas, v);
        }
        let now = ui.elapsed_secs;
        let dt = self.last_secs.map_or(0.0, |t| (now - t).clamp(0.0, 0.1));
        self.last_secs = Some(now);
        let pad = ui.ctx.pad_labels;

        // the overlays' places first: the map takes no touch under them
        let card = self.selected.is_some().then(|| self.card_rect(ui, v));
        let search_r = self.search_open.then(|| Self::search_rect(v));
        let btn = 44.0;
        let zoom_col = Rect::new(v.x + v.w - btn - 8.0, v.y + v.h - btn * 3.0 - 24.0, btn, btn * 3.0 + 16.0);
        // (with a margin: a button's touch area reaches past its panel)
        let overlays: Vec<Rect> = [card, search_r, (!pad).then_some(zoom_col)].into_iter().flatten().map(|r| glass::inset(r, -16.0)).collect();
        let over_overlay = |x: f32, y: f32| overlays.iter().any(|r| inside(*r, x, y));

        // touch and mouse: drag pans, pinch and the wheel zoom, a tap picks (on release, if it did not move)
        let (mx, my) = (ui.ctx.mouse_x, ui.ctx.mouse_y);
        let fingers: Vec<(f32, f32)> = ui.ctx.fingers.iter().filter(|f| !f.lifted).map(|f| (f.x, f.y)).collect();
        let area = ui.interact(MAP_AREA_ID, v);
        let mut tap: Option<(f32, f32)> = None;
        if fingers.len() >= 2 {
            let (a, b) = (fingers[0], fingers[1]);
            let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt().max(1.0);
            if let Some(prev) = self.pinch {
                self.zoom_about(atlas, v, d / prev, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            }
            self.pinch = Some(d);
            self.pinch_quiet = 12;
            self.drag_far = true;
            if let Some((start, _)) = self.drag {
                self.drag = Some((start, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)));
            }
        } else {
            self.pinch = None;
            if ui.ctx.mouse_clicked && area.hovered() && !over_overlay(mx, my) {
                self.drag = Some(((mx, my), (mx, my)));
                self.drag_far = false;
                self.goal = None;
            } else if let Some((start, last)) = self.drag {
                if ui.ctx.mouse_down {
                    let (dx, dy) = (mx - last.0, my - last.1);
                    self.cam.x -= dx / self.cam.zoom;
                    self.cam.y -= dy / self.cam.zoom;
                    if ((mx - start.0).powi(2) + (my - start.1).powi(2)).sqrt() > TAP_SLOP {
                        self.drag_far = true;
                    }
                    self.drag = Some((start, (mx, my)));
                } else {
                    if !self.drag_far {
                        tap = Some(start);
                    }
                    self.drag = None;
                }
            }
        }
        let wheel = ui.take_scroll(v);
        let pinching = self.pinch_quiet > 0;
        self.pinch_quiet = self.pinch_quiet.saturating_sub(u8::from(self.pinch.is_none()));
        if wheel != 0.0 && !over_overlay(mx, my) && !pinching {
            self.zoom_about(atlas, v, (wheel * 0.18).exp(), mx, my);
        }
        if area.double_clicked() && !over_overlay(mx, my) {
            let c = self.to_world(v, mx, my);
            self.fly_to(c.0, c.1, self.cam.zoom * 2.0);
        }
        self.step(atlas, v, dt);

        // the sheet and the map
        glass::panel(ui, sheet, 18.0, 1.0);
        glass::push(ui, glass::rounded(v, 12.0, SEA_DEEP));
        glass::push(ui, glass::rounded(glass::inset(v, 2.0), 10.0, SEA));
        let mut marks: Vec<Mark> = Vec::new();
        match self.view.clone() {
            View::Atlas => self.draw_atlas(ui, ctx, atlas, v, &mut events, &mut marks),
            View::Local(map) => self.draw_local(ui, ctx, atlas, v, &map, &mut events, &mut marks),
        }
        self.draw_route(ui, atlas, v);
        self.draw_people(ui, ctx, atlas, v, &mut marks);
        Self::flush_labels(ui);
        // fx3 (rv3 W1, W3): the World tab says why it is dark: your map is not on it (the cabin, Remote Island), or
        // little is known yet
        if matches!(self.view, View::Atlas) && !self.search_open
            && let Some(caption) = self.atlas_caption(ctx, atlas)
        {
            let k = glass::BODY;
            let tw = glass::measure(ui, &caption, k).min(v.w - 60.0);
            let h = (glass::line(ui, k) + 14.0).ceil();
            let r = Rect::new((v.x + (v.w - tw) / 2.0 - 16.0).floor(), v.y + 12.0, (tw + 32.0).ceil(), h);
            glass::panel(ui, r, h / 2.0, 0.92);
            let t = glass::fit(ui, &caption, tw, k);
            glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline_in(ui, r, k), &t, glass::INK, k);
        }
        if let Some(sel) = &self.selected
            && !sel.whole_map
            && let Some((wx, wy)) = self.world_of(atlas, &sel.map, (sel.cell.0 as f32, sel.cell.1 as f32))
        {
            let (sx, sy) = self.to_screen(v, wx, wy);
            if inside(v, sx, sy) {
                let r = 13.0 + (ui.elapsed_secs * 4.0).sin().abs() * 3.0;
                for (i, a) in [(0.0, 0.9), (2.0, 0.5)] {
                    let rr = r + i;
                    glass::push(ui, glass::rounded(Rect::new(sx - rr, sy - rr, rr * 2.0, 2.0), 1.0, [SELECT[0], SELECT[1], SELECT[2], a]));
                    glass::push(ui, glass::rounded(Rect::new(sx - rr, sy + rr - 2.0, rr * 2.0, 2.0), 1.0, [SELECT[0], SELECT[1], SELECT[2], a]));
                    glass::push(ui, glass::rounded(Rect::new(sx - rr, sy - rr, 2.0, rr * 2.0), 1.0, [SELECT[0], SELECT[1], SELECT[2], a]));
                    glass::push(ui, glass::rounded(Rect::new(sx + rr - 2.0, sy - rr, 2.0, rr * 2.0), 1.0, [SELECT[0], SELECT[1], SELECT[2], a]));
                }
            }
        }
        // the controller's reticle: what A picks
        if pad && !self.search_open {
            let (cx, cy) = (v.x + v.w / 2.0, v.y + v.h / 2.0);
            glass::fill(ui, Rect::new(cx - 12.0, cy - 1.0, 9.0, 2.0), glass::WHITE);
            glass::fill(ui, Rect::new(cx + 3.0, cy - 1.0, 9.0, 2.0), glass::WHITE);
            glass::fill(ui, Rect::new(cx - 1.0, cy - 12.0, 2.0, 9.0), glass::WHITE);
            glass::fill(ui, Rect::new(cx - 1.0, cy + 3.0, 2.0, 9.0), glass::WHITE);
        }

        // hover (the mouse) names what is under it; the reticle does for the controller
        // fx3 (rv3 W9): no hover by touch: the last finger's place left a stray "Unexplored" by the Search button
        let hover = !nostalre_resources::platform::handheld() && ui.ctx.fingers.is_empty();
        let probe = if pad { Some((v.x + v.w / 2.0, v.y + v.h / 2.0)) } else { (hover && area.hovered() && !over_overlay(mx, my) && self.drag.is_none()).then_some((mx, my)) };
        if let Some((px, py)) = probe {
            let near = marks.iter().filter(|m| ((m.x - px).powi(2) + (m.y - py).powi(2)).sqrt() < 14.0).min_by(|a, b| {
                let da = (a.x - px).powi(2) + (a.y - py).powi(2);
                let db = (b.x - px).powi(2) + (b.y - py).powi(2);
                da.total_cmp(&db)
            });
            let tip = match (near, &self.view) {
                (Some(m), _) => Some(m.label.clone()),
                (None, View::Atlas) => {
                    let (wx, wy) = self.to_world(v, px, py);
                    atlas.map_at(wx, wy).map(|m| if self.fogged(atlas, &m.name) { UNEXPLORED.to_string() } else { display_or_id(ctx, &m.name) })
                }
                (None, View::Local(_)) => None,
            };
            if let Some(tip) = tip {
                ui.tooltip(px + 10.0, py + 10.0, &tip);
            }
        }

        // taps and the controller's presses
        if let Some((tx, ty)) = tap {
            self.pick_at(ctx, atlas, v, &marks, tx, ty);
        }
        let mut close = self.handle_pad(ctx, atlas, v, &marks);

        // the top bar: the title, World / Local, Search, ✕
        let title = match &self.view {
            View::Atlas => {
                let here = self.current_map.as_deref().map(|m| display_or_id(ctx, m)).unwrap_or_default();
                if here.is_empty() { "Map".to_string() } else { format!("Map · {here}") }
            }
            View::Local(map) if self.fogged(atlas, map) => UNEXPLORED.to_string(),
            View::Local(map) => format!("{} · {}", display_or_id(ctx, map), atlas.kind(map).label()),
        };
        let tab_w = 96.0_f32.min(bar.w / 6.0);
        let tab_h = (bar.h - 6.0).min(36.0);
        let ty = bar.y + (bar.h - tab_h) / 2.0;
        // fx3 (rv3 W4, W11): by touch Search is a square button: the title gets the room
        let search_w = if pad { tab_w } else { tab_h };
        let search_btn = Rect::new(close_r.x - 12.0 - search_w, ty, search_w, tab_h);
        let local_tab = Rect::new(search_btn.x - 14.0 - tab_w, ty, tab_w, tab_h);
        let world_tab = Rect::new(local_tab.x - 4.0 - tab_w, ty, tab_w, tab_h);
        let title_max = world_tab.x - bar.x - 12.0;
        // kb: with a controller too (Y types in it)
        if self.search_open {
            let field = Rect::new(bar.x + 4.0, ty, title_max.max(120.0), tab_h);
            if std::mem::take(&mut self.type_search) {
                ui.set_focus(SEARCH_FIELD_ID);
            }
            glass::field(ui, SEARCH_FIELD_ID, field, &mut self.search);
            if self.search.text.is_empty() && pad && ui.focused() != Some(SEARCH_FIELD_ID) {
                use crate::pad_glyph::{PadGlyph, PadStyle};
                let x = crate::pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::Y], field.x + 12.0, field.y + field.h / 2.0, 20.0, "", glass::INK_FAINT, glass::BODY, 1.0);
                glass::text(ui, x + 2.0, glass::baseline_in(ui, field, glass::BODY), "Type a name", glass::INK_FAINT, glass::BODY);
            } else if self.search.text.is_empty() && ui.focused() != Some(SEARCH_FIELD_ID) {
                glass::text(ui, field.x + 14.0, glass::baseline_in(ui, field, glass::BODY), "Search maps, NPCs, monsters", glass::INK_FAINT, glass::BODY);
            }
        } else {
            // hg: too narrow for "World Map · <map>" (portrait), the map's name alone (the World tab says the rest)
            let title = match &self.view {
                View::Atlas if glass::measure_bold(ui, &title, glass::TITLE) > title_max => {
                    title.strip_prefix("Map · ").map(str::to_string).unwrap_or(title)
                }
                _ => title,
            };
            // ta: a step or two smaller before it is cut, then two lines (upright: "Prontera, Capital…")
            let k = glass::fit_scale(ui, &title, title_max, glass::TITLE);
            let two = (glass::measure_bold(ui, &title, k) > title_max).then(|| title_rows(ui, &title, title_max)).flatten();
            match two {
                Some((a, b, k2)) => {
                    let lh = glass::line(ui, k2);
                    let top = bar.y + ((bar.h - 2.0 * lh) / 2.0).floor();
                    glass::text_bold(ui, bar.x + 6.0, glass::baseline(ui, top, k2), &a, glass::INK, k2);
                    let b = glass::fit_bold(ui, &b, title_max, k2);
                    glass::text_bold(ui, bar.x + 6.0, glass::baseline(ui, top + lh, k2), &b, glass::INK, k2);
                }
                None => {
                    let t = glass::fit_bold(ui, &title, title_max, k);
                    glass::text_bold(ui, bar.x + 6.0, glass::baseline_in(ui, bar, k), &t, glass::INK, k);
                }
            }
        }
        if glass::tab(ui, TAB_WORLD_ID, world_tab, "World", matches!(self.view, View::Atlas)) && !matches!(self.view, View::Atlas) {
            self.set_view(atlas, View::Atlas, v);
        }
        // wm: the controller's buttons as glyphs ("Ⓨ Local"), not typed letters (UI-POLISH-AUDIT world map)
        use crate::pad_glyph::{PadGlyph, PadStyle};
        let local_on = matches!(self.view, View::Local(_));
        if glass::tab(ui, TAB_LOCAL_ID, local_tab, if pad { "" } else { "Area" }, local_on) && matches!(self.view, View::Atlas) {
            self.toggle_local(atlas, v);
        }
        if pad {
            let ink = if local_on { glass::WHITE } else { glass::INK };
            crate::pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::Y, local_tab, "Area", ink, 0.9);
        }
        // fx3 (rv3 W4): Search is a button with a magnifier (it was a pill like the World / Area tabs, and turned blue
        // like them); a controller's keeps its glyph and word
        let search_tapped = if pad {
            glass::tab(ui, SEARCH_BTN_ID, search_btn, "", self.search_open)
        } else {
            let r = search_btn;
            let kind = if self.search_open { glass::Kind::Primary } else { glass::Kind::Secondary };
            let hit = glass::button(ui, SEARCH_BTN_ID, r, "", kind);
            magnifier(ui, r, if self.search_open { glass::WHITE } else { glass::INK });
            hit
        };
        if pad {
            let ink = if self.search_open { glass::WHITE } else { glass::INK };
            crate::pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::X, search_btn, "Search", ink, 0.9);
        }
        if search_tapped {
            if self.search_open {
                self.search_open = false;
            } else {
                self.open_search(ctx, atlas);
                ui.set_focus(SEARCH_FIELD_ID);
            }
        }
        if glass::close(ui, CLOSE_BTN_ID, close_r) {
            close = true;
        }

        // the zoom column (touch and mouse): +, −, you
        if !pad {
            let r_in = Rect::new(zoom_col.x, zoom_col.y, btn, btn);
            let r_out = Rect::new(zoom_col.x, zoom_col.y + btn + 8.0, btn, btn);
            let r_me = Rect::new(zoom_col.x, zoom_col.y + (btn + 8.0) * 2.0, btn, btn);
            // ux: the HUD map's drawn glyphs (+, −, the locate arrow), not "-" and "◎"
            use crate::hud::mobile::Glyph;
            let zin = glass::button(ui, ZOOM_IN_ID, r_in, "", glass::Kind::Secondary);
            Glyph::Plus.draw_ink(ui, r_in, glass::INK, glass::INK);
            if zin {
                self.fly_to(self.cam.x, self.cam.y, self.cam.zoom * 2.0);
            }
            let zout = glass::button(ui, ZOOM_OUT_ID, r_out, "", glass::Kind::Secondary);
            Glyph::Minus.draw_ink(ui, r_out, glass::INK, glass::INK);
            if zout {
                self.fly_to(self.cam.x, self.cam.y, self.cam.zoom / 2.0);
            }
            let me = glass::button(ui, LOCATE_ID, r_me, "", glass::Kind::Primary);
            Glyph::Locate.draw_ink(ui, r_me, glass::WHITE, glass::BLUE_BOTTOM);
            if me && let Some((wx, wy)) = self.player_world(atlas) {
                self.fly_to(wx, wy, self.cam.zoom.max(OPEN_ZOOM));
            }
        }

        // the search panel
        if let Some(sr) = search_r {
            if self.search.text != self.last_query {
                self.refresh_results(ctx, atlas);
            }
            glass::panel(ui, sr, 14.0, 0.97);
            let chip_h = 34.0;
            let gap = 4.0;
            let chips = Category::ALL.len() as f32;
            let chip_w = ((sr.w - 16.0 - gap * (chips - 1.0)) / chips).floor();
            // fx3 (rv3 W4): one text size for the row (the widest label's), not "Dungeons" alone a step smaller
            let widest = Category::ALL.iter().map(|c| glass::measure_bold(ui, c.label(), 1.0)).fold(1.0f32, f32::max);
            let cap = ((chip_w - 12.0) / widest).min(1.0);
            for (i, cat) in Category::ALL.iter().enumerate() {
                let r = Rect::new(sr.x + 8.0 + i as f32 * (chip_w + gap), sr.y + 8.0, chip_w, chip_h);
                let picked = self.search.text.trim().is_empty() && self.category == Some(*cat);
                if glass::tab_capped(ui, WidgetId(CHIP_BASE + i as u32), r, cat.label(), picked, cap) {
                    self.category = Some(*cat);
                    self.search.text.clear();
                    self.search.cursor_pos = 0;
                    self.refresh_results(ctx, atlas);
                }
            }
            let list = Rect::new(sr.x + 6.0, sr.y + chip_h + 16.0, sr.w - 12.0, sr.h - chip_h - 22.0);
            let row_h = (glass::line(ui, glass::BODY) + glass::line(ui, 1.0) + 10.0).floor();
            let rows = ((list.h / row_h).floor() as usize).max(1);
            if self.result_pick < self.result_top {
                self.result_top = self.result_pick;
            } else if self.result_pick >= self.result_top + rows {
                self.result_top = self.result_pick + 1 - rows;
            }
            let scroll = ui.take_scroll(list);
            if scroll != 0.0 && !pad {
                let max_top = self.results.len().saturating_sub(rows);
                self.result_top = (self.result_top as f32 - scroll.signum() * 2.0).clamp(0.0, max_top as f32) as usize;
            }
            if self.results.is_empty() {
                glass::text(ui, list.x + 10.0, glass::baseline(ui, list.y + 8.0, glass::BODY), "Nothing by that name", glass::INK_FAINT, glass::BODY);
            }
            let mut picked_hit = None;
            for (row, i) in (self.result_top..self.results.len()).take(rows.min(RESULT_ROWS)).enumerate() {
                let hit = &self.results[i];
                let r = Rect::new(list.x, list.y + row as f32 * row_h, list.w, row_h - 2.0);
                let picked = pad && i == self.result_pick;
                let resp = ui.interact(WidgetId(RESULT_BASE + row as u32), r);
                glass::row(ui, r, picked || (resp.hovered() && !pad));
                let dist = distance_label(hit.distance);
                let dw = glass::measure(ui, &dist, 1.0);
                let name = glass::fit_bold(ui, &hit.label, r.w - dw - 28.0, glass::BODY);
                glass::text_bold(ui, r.x + 10.0, glass::baseline(ui, r.y + 4.0, glass::BODY), &name, glass::INK, glass::BODY);
                glass::text_right(ui, r.x + r.w - 10.0, glass::baseline(ui, r.y + 4.0, glass::BODY), &dist, glass::INK_SOFT, 1.0);
                // fx3 (rv3 W4): no raw map id ("Town · izlude"); an unvisited town says so
                let rest: Vec<&str> = if hit.kind == HitKind::Town && self.explored.is_some() && self.fogged(atlas, &hit.map) {
                    vec!["Not visited yet"]
                } else {
                    hit.detail.split(" · ").skip(1).filter(|p| !p.eq_ignore_ascii_case(&hit.map)).collect()
                };
                let line = if rest.is_empty() { hit.kind.label().to_string() } else { format!("{} · {}", hit.kind.label(), rest.join(" · ")) };
                let detail = glass::fit(ui, &line, r.w - 20.0, 1.0);
                glass::text(ui, r.x + 10.0, glass::baseline(ui, r.y + 6.0 + glass::line(ui, glass::BODY), 1.0), &detail, glass::INK_SOFT, 1.0);
                if resp.clicked() {
                    picked_hit = Some(i);
                }
            }
            if let Some(i) = picked_hit {
                self.result_pick = i;
                let hit = self.results[i].clone();
                self.select_hit(atlas, &hit, v);
                if v.h > v.w * 1.1 {
                    self.search_open = false;
                }
            }
        }

        // the selection's card
        if let (Some(cr), Some(sel)) = (self.selected.as_ref().map(|_| self.card_rect(ui, v)), self.selected.clone()) {
            glass::panel(ui, cr, 14.0, 0.97);
            let tx = cr.x + 14.0;
            let t = glass::fit_bold(ui, &sel.label, cr.w - 60.0, glass::TITLE);
            glass::text_bold(ui, tx, glass::baseline(ui, cr.y + 8.0, glass::TITLE), &t, glass::INK, glass::TITLE);
            let mut lines = glass::wrap(ui, &sel.detail, cr.w - 28.0, 1.0);
            if let Some((_, _, sum)) = self.route_summary.as_ref().filter(|(m, c, s)| *m == sel.map && *c == sel.cell && *s != sel.detail) {
                lines.truncate(1);
                lines.push(glass::fit(ui, sum, cr.w - 28.0, 1.0));
            }
            for (i, l) in lines.iter().take(2).enumerate() {
                let y = cr.y + 10.0 + glass::line(ui, glass::TITLE) + i as f32 * glass::line(ui, 1.0);
                glass::text(ui, tx, glass::baseline(ui, y, 1.0), l, glass::INK_SOFT, 1.0);
            }
            let bh = 36.0;
            let by = cr.y + cr.h - bh - 8.0;
            let bw = ((cr.w - 28.0 - 16.0) / 3.0).floor();
            // wm: "Route here" with touch and the controller alike (it was "Start Route" by pad); the controller's
            // button drawn as its glyph (Menu, L3, Y) beside the label
            let route_r = Rect::new(tx, by, bw, bh);
            // fw: a place not been to offers no route (Start still says why)
            if glass::button_scaled(ui, ROUTE_ID, route_r, if pad { "" } else { "Route here" }, glass::Kind::Primary, !sel.fogged, 1.0) {
                self.route_here(ctx);
            }
            let pinned = self.pin.as_ref().is_some_and(|(m, x, y)| *m == sel.map && (*x, *y) == sel.cell);
            let pin_label = if pinned { "Unpin" } else { "Pin" };
            let pin_r = Rect::new(tx + bw + 8.0, by, bw, bh);
            if glass::button_scaled(ui, PIN_ID, pin_r, if pad { "" } else { pin_label }, glass::Kind::Secondary, true, 1.0) {
                self.toggle_pin();
            }
            let inside_label = match &self.view {
                View::Atlas => "Open map",
                View::Local(_) => "World",
            };
            let inside_r = Rect::new(tx + (bw + 8.0) * 2.0, by, bw, bh);
            if glass::button_scaled(ui, INSIDE_ID, inside_r, if pad { "" } else { inside_label }, glass::Kind::Secondary, true, 1.0) {
                self.toggle_local(atlas, v);
            }
            if pad {
                let route_ink = if sel.fogged { glass::rgba(255, 255, 255, 0.5) } else { glass::WHITE };
                crate::pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::Menu, route_r, "Route here", route_ink, 1.0);
                crate::pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::L3, pin_r, pin_label, glass::INK, 1.0);
                crate::pad_glyph::button_label(ui, PadStyle::Xbox, PadGlyph::Y, inside_r, inside_label, glass::INK, 1.0);
            }
            // ux: no ✕ of its own under the window's: a tap on the map beside it (B with a pad) closes the card
            let _ = CARD_CLOSE_ID;
        }

        // the controller's hint bar (wm: glyphs, hb's glass_sheet::hint_bar, on a glass strip over the map; it was a
        // line of typed letters "LS move · LT/RT zoom · ...")
        if pad && card.is_none() {
            let hints: Vec<(&[PadGlyph], &str)> = if self.search_open {
                vec![(&[PadGlyph::Dpad], "Pick"), (&[PadGlyph::LB, PadGlyph::RB], "Kind"), (&[PadGlyph::Y], "Type"), (&[PadGlyph::A], "Go"), (&[PadGlyph::B], "Back")]
            } else {
                vec![
                    (&[PadGlyph::LStick], "Move"),
                    (&[PadGlyph::LT, PadGlyph::RT], "Zoom"),
                    (&[PadGlyph::A], "Select"),
                    (&[PadGlyph::X], "Search"),
                    (&[PadGlyph::Y], "Area"),
                    (&[PadGlyph::R3], "You"),
                    (&[PadGlyph::B], "Close"),
                ]
            };
            let w = (v.w - 24.0).min(760.0);
            let h = crate::glass_sheet::hint_bar_h(ui, w - 16.0, &hints, 2) + 8.0;
            let r = Rect::new(v.x + (v.w - w) / 2.0, v.y + v.h - h - 10.0, w, h);
            glass::panel(ui, r, (h / 2.0).min(18.0), 0.9);
            crate::glass_sheet::hint_bar(ui, Rect::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, h - 8.0), &hints, 2);
        }

        if close {
            self.close();
        }
        events
    }
}

/// fx3 (rv3 W4): a magnifier drawn in `r`: a ring and its handle
fn magnifier(ui: &mut UiFrame, r: Rect, ink: [f32; 4]) {
    let d = (r.w * 0.42).floor();
    let (cx, cy) = (r.x + r.w * 0.45, r.y + r.h * 0.45);
    let rad = d / 2.0;
    let n = 20;
    for i in 0..n {
        let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
        glass::push(ui, glass::line_mesh([cx + rad * a0.cos(), cy + rad * a0.sin()], [cx + rad * a1.cos(), cy + rad * a1.sin()], 2.5, ink));
    }
    let o = d * 0.35;
    glass::push(ui, glass::line_mesh([cx + o, cy + o], [cx + d * 0.75, cy + d * 0.75], 3.0, ink));
}

/// fx3 (rv3 W2): the quest pin's name: the title of "title: step", at most `QUEST_LABEL_CHARS` characters
fn quest_pin_name(label: &str) -> String {
    let title = label.split_once(": ").map_or(label, |(t, _)| t).trim();
    if title.chars().count() <= QUEST_LABEL_CHARS {
        return title.to_string();
    }
    let cut: String = title.chars().take(QUEST_LABEL_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// ta: a title too long for its bar in two lines at a size whose two lines fit the bar's height: (first, rest, scale)
fn title_rows(ui: &UiFrame, title: &str, max: f32) -> Option<(String, String, f32)> {
    let words: Vec<&str> = title.split(' ').collect();
    // fx3 (rv3 W11): the split whose longer line is shortest, when both lines fit ("Ravioli Plain, / Border Post"
    // rather than the first line full and the second cut)
    for k in [0.8, 0.72, 0.64] {
        let best = (1..words.len())
            .map(|n| (words[..n].join(" "), words[n..].join(" ")))
            .map(|(a, b)| {
                let w = glass::measure_bold(ui, &a, k).max(glass::measure_bold(ui, &b, k));
                (w, a, b)
            })
            .filter(|(w, _, _)| *w <= max)
            .min_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, a, b)) = best {
            return Some((a, b, k));
        }
    }
    for k in [0.8, 0.72] {
        let mut first = String::new();
        let mut n = 0;
        for (i, w) in words.iter().enumerate() {
            let next = if first.is_empty() { w.to_string() } else { format!("{first} {w}") };
            if glass::measure_bold(ui, &next, k) > max {
                break;
            }
            first = next;
            n = i + 1;
        }
        if n == 0 || n == words.len() {
            continue;
        }
        return Some((first, words[n..].join(" "), k));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::character::Character;

    /// fx3 (rv3 W11): a long title upright: two balanced lines, nothing cut
    #[test]
    fn a_long_title_takes_two_balanced_lines() {
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(603.0, 1240.0);
        let ui = test_frame(&mut ctx, &mut state);
        let title = "Ravioli Plain, Border Post";
        let max = glass::measure_bold(&ui, "Ravioli Plain,", 0.8) + 4.0;
        let (a, b, k) = title_rows(&ui, title, max).expect("two lines");
        assert_eq!((a.as_str(), b.as_str()), ("Ravioli Plain,", "Border Post"));
        assert!(glass::measure_bold(&ui, &b, k) <= max);
    }
    use nostalre_game::data_table::DataTable;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn frame(win: &mut WorldMapWindow, ctx: &mut UiContext, state: &mut StateCache) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut character = Character::new();
        let mut ui = test_frame(ctx, state);
        let mut build_ctx = crate::BuildCtx::test(&mut character, &data);
        win.build(&mut ui, &mut build_ctx)
    }

    fn at_prontera() -> WorldMapWindow {
        let mut win = WorldMapWindow::new();
        win.open();
        win.texture_loaded(WORLD_MAP_TEX, true);
        win.current_map = Some("prontera".to_string());
        win.map_width = 312;
        win.map_height = 392;
        win.player_position = Some((156.0, 191.0));
        win
    }

    #[test]
    fn opens_on_the_atlas_centred_on_you_and_loads_the_minimaps_in_view() {
        let mut win = at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        let events = frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.view, View::Atlas);
        let you = world_atlas::atlas().world_of("prontera", (156.0, 191.0)).unwrap();
        assert!((win.cam.x - you.0).abs() < 1.0 && (win.cam.y - you.1).abs() < 1.0);
        let wanted: Vec<&String> = events
            .iter()
            .filter_map(|e| match e {
                GameEvent::RequestWorldMapTexture { path } => Some(path),
                _ => None,
            })
            .collect();
        let prontera = WorldMapWindow::minimap_texture_path("prontera");
        assert!(wanted.contains(&&prontera), "{wanted:?}");
        assert!(wanted.len() < 30, "only the maps in view: {}", wanted.len());
    }

    #[test]
    fn a_dungeon_opens_on_its_own_map_and_world_shows_its_way_in() {
        let mut win = WorldMapWindow::new();
        win.open();
        win.current_map = Some("pay_dun00".to_string());
        win.map_width = 200;
        win.map_height = 200;
        win.player_position = Some((20.0, 20.0));
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.view, View::Local("pay_dun00".to_string()));
        let atlas = world_atlas::atlas();
        let v = win.viewport;
        win.set_view(atlas, View::Atlas, v);
        let (m, _) = atlas.entrance("pay_dun00").unwrap();
        assert!(m.contains(win.cam.x, win.cam.y), "the camera at its way in on {}", m.name);
    }

    #[test]
    fn a_drag_pans_and_a_still_tap_selects_the_map_under_it() {
        let mut win = at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let v = win.viewport;
        let (cx, cy) = (v.x + v.w / 2.0, v.y + v.h / 2.0);
        let before = win.cam;
        // press, move 100 units, let go: a pan, no selection
        ctx.mouse_x = cx;
        ctx.mouse_y = cy;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        frame(&mut win, &mut ctx, &mut state);
        ctx.mouse_clicked = false;
        ctx.mouse_x = cx + 100.0;
        frame(&mut win, &mut ctx, &mut state);
        ctx.mouse_down = false;
        frame(&mut win, &mut ctx, &mut state);
        assert!((before.x - win.cam.x - 100.0 / win.cam.zoom).abs() < 1.0, "panned left by the drag");
        assert!(win.selected.is_none());
        // a still tap
        ctx.mouse_x = cx;
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        frame(&mut win, &mut ctx, &mut state);
        ctx.mouse_clicked = false;
        ctx.mouse_down = false;
        frame(&mut win, &mut ctx, &mut state);
        assert!(win.selected.is_some(), "the tap picked the map under it");
    }

    #[test]
    fn the_controller_zooms_with_the_triggers_and_searches() {
        let mut win = at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        ctx.pad_labels = true;
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let z0 = win.cam.zoom;
        win.last_secs = Some(-0.1);
        win.pad_axes([0.0; 2], [0.0; 2], 0.0, 1.0);
        frame(&mut win, &mut ctx, &mut state);
        assert!(win.cam.zoom > z0, "RT zooms in");
        win.pad_axes([0.0; 2], [0.0; 2], 0.0, 0.0);
        win.pad_press(MapPad::X);
        frame(&mut win, &mut ctx, &mut state);
        assert!(win.search_open && !win.results.is_empty(), "X lists the towns");
        assert_eq!(win.results[0].map, "prontera", "nearest first: {:?}", win.results[0]);
        win.pad_press(MapPad::R1);
        frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.category, Some(Category::Lands));
        win.pad_press(MapPad::R1);
        frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.category, Some(Category::Dungeons));
        win.pad_press(MapPad::A);
        frame(&mut win, &mut ctx, &mut state);
        assert!(win.selected.is_some() && win.goal.is_some(), "A flies to the pick");
        win.pad_press(MapPad::Start);
        frame(&mut win, &mut ctx, &mut state);
        assert!(win.route_request.is_some(), "Start asks for a route");
        let (_, _, summary) = win.route_summary.clone().expect("a route summed up");
        assert!(summary.starts_with("Route:"), "{summary}");
        assert!(win.route.as_ref().is_some_and(|r| r.legs.len() >= 2), "Prontera to a dungeon crosses maps");
    }

    /// fx3 (rv3 W2): a marker's name beside it, on its left where the right has no room or is taken, under it last
    #[test]
    fn a_markers_name_goes_beside_it_where_there_is_room() {
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        let v = Rect::new(0.0, 0.0, 800.0, 600.0);
        LABELS.with(|l| l.borrow_mut().clear());
        WorldMapWindow::label_beside(&mut ui, v, 400.0, 300.0, 12.0, "Captain Carocc", 1.0, LABEL_QUEST);
        WorldMapWindow::label_beside(&mut ui, v, 400.0, 300.0, 12.0, "Lumin", 1.0, LABEL_OTHER);
        WorldMapWindow::label_beside(&mut ui, v, 790.0, 300.0, 12.0, "Sailor", 1.0, LABEL_OTHER);
        let queued = LABELS.with(|l| l.borrow().clone());
        let (_, captain, ..) = &queued[0];
        assert_eq!(captain[0], (413.0, captain[0].1), "right of the disc with a 4-point gap");
        let (_, sailor, ..) = &queued[2];
        assert!(sailor[0].0 < 790.0, "no room on the right at the edge: left first");
        // drawn: Lumin (lower priority, same spot) goes to the left of the marker
        WorldMapWindow::flush_labels(&mut ui);
        assert!(LABELS.with(|l| l.borrow().is_empty()));
    }

    #[test]
    fn the_quest_pin_is_named_by_its_title_short() {
        assert_eq!(quest_pin_name("First Battle: Find ship repair materials that was stolen by Poring"), "First Battle");
        assert_eq!(quest_pin_name("Contract with Emily"), "Contract with Emily");
        let long = quest_pin_name("The Mysterious Disappearance of the Royal Jeweller: Talk to Emily");
        assert!(long.chars().count() <= QUEST_LABEL_CHARS && long.ends_with('…'), "{long}");
    }

    #[test]
    fn the_uv_of_a_wide_map_keeps_kros_centring() {
        let (a, b) = minimap_uv(400.0, 200.0);
        assert_eq!(a, [0.0, 0.25]);
        assert_eq!(b, [1.0, 0.75]);
        let clipped = clip_uv(Rect::new(0.0, 0.0, 100.0, 100.0), [0.0, 0.0], [1.0, 1.0], Rect::new(50.0, 0.0, 100.0, 50.0)).unwrap();
        assert_eq!((clipped.0.x, clipped.0.y, clipped.0.w, clipped.0.h), (50.0, 0.0, 50.0, 50.0));
        assert_eq!(clipped.1, [0.5, 0.0]);
        assert_eq!(clipped.2, [1.0, 0.5]);
        assert_eq!(distance_label(Some(100.0)), "here");
        assert_eq!(distance_label(Some(760.0)), "2 maps away");
        assert_eq!(distance_label(Some(420.0)), "1 map away");
    }

    fn requested(events: &[GameEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                GameEvent::RequestWorldMapTexture { path } => Some(path.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn on_an_island_the_map_opens_on_the_atlas_with_you_on_it() {
        let mut win = WorldMapWindow::new();
        win.open();
        win.current_map = Some("amatsu".to_string());
        win.map_width = 316;
        win.map_height = 316;
        win.player_position = Some((197.0, 86.0));
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        let events = frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.view, View::Atlas, "Amatsu is on the atlas now (wl), not a local map alone");
        let atlas = world_atlas::atlas();
        let you = win.player_world(atlas).expect("you on the atlas");
        assert!(atlas.land_of("amatsu").unwrap().contains(you.0, you.1), "you on Amatsu's island");
        assert!((win.cam.x - you.0).abs() < 1.0 && (win.cam.y - you.1).abs() < 1.0, "centred on you");
        let wanted = requested(&events);
        assert!(wanted.contains(&WorldMapWindow::minimap_texture_path("amatsu")) && wanted.contains(&WorldMapWindow::minimap_texture_path("ama_fild01")), "its stitched maps: {wanted:?}");
        // far out: kRO's painted inset of Amatsu over its island
        let l = atlas.land_of("amatsu").unwrap();
        let (cx, cy) = l.centre();
        win.cam = Cam { x: cx, y: cy, zoom: 0.12 };
        let events = frame(&mut win, &mut ctx, &mut state);
        let (art, _, _) = l.art_uv().unwrap();
        assert!(requested(&events).contains(&art), "the painted inset asked for");
    }

    #[test]
    fn the_lands_list_flies_to_an_island_and_routes_there_by_warper() {
        let mut win = at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        ctx.pad_labels = true;
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        win.pad_press(MapPad::X);
        frame(&mut win, &mut ctx, &mut state);
        win.pad_press(MapPad::R1);
        frame(&mut win, &mut ctx, &mut state);
        assert_eq!(win.category, Some(Category::Lands));
        let i = win.results.iter().position(|h| h.label == "Kunlun").expect("Kunlun listed");
        for _ in 0..i {
            win.pad_press(MapPad::Down);
        }
        win.pad_press(MapPad::A);
        frame(&mut win, &mut ctx, &mut state);
        let sel = win.selected.clone().expect("Kunlun picked");
        assert_eq!(sel.map, "gonryun");
        let l = world_atlas::atlas().land_of("gonryun").unwrap();
        let goal = win.goal.expect("flies there");
        assert!(l.contains(goal.x, goal.y), "to the island");
        win.pad_press(MapPad::B);
        win.pad_press(MapPad::Start);
        frame(&mut win, &mut ctx, &mut state);
        let req = win.route_request.clone().expect("Route here asks for a route");
        assert_eq!(req.map, "gonryun");
        let r = win.route.as_ref().expect("a way found");
        assert!(r.legs.iter().any(|l| matches!(l.hop, nostalre_game::navigation::route::Hop::Warper { .. })), "by warper: {:?}", r.legs);
        let (_, _, summary) = win.route_summary.clone().unwrap();
        assert!(summary.contains("via warper"), "{summary}");
    }

    /// A still tap at a screen point (press, release)
    fn tap(win: &mut WorldMapWindow, ctx: &mut UiContext, state: &mut StateCache, x: f32, y: f32) {
        ctx.mouse_x = x;
        ctx.mouse_y = y;
        frame(win, ctx, state);
        ctx.mouse_clicked = true;
        ctx.mouse_down = true;
        frame(win, ctx, state);
        ctx.mouse_clicked = false;
        ctx.mouse_down = false;
        frame(win, ctx, state);
    }

    #[test]
    fn the_tracked_quests_pin_shows_on_the_atlas_and_on_its_local_map() {
        let mut win = at_prontera();
        win.quest_pin = Some(("prontera".to_string(), 150, 180, "Contract with Emily: Talk to Emily".to_string()));
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let atlas = world_atlas::atlas();
        // on the atlas: a tap on it picks it
        let (wx, wy) = win.world_of(atlas, "prontera", (150.0, 180.0)).unwrap();
        let (sx, sy) = win.to_screen(win.viewport, wx, wy);
        tap(&mut win, &mut ctx, &mut state, sx, sy);
        let sel = win.selected.clone().expect("the pin picked on the atlas");
        assert_eq!(sel.label, "Contract with Emily: Talk to Emily");
        assert!(sel.detail.starts_with("Quest step"), "{}", sel.detail);
        // on the map's own (local) view too
        win.selected = None;
        let v = win.viewport;
        win.set_view(atlas, View::Local("prontera".to_string()), v);
        frame(&mut win, &mut ctx, &mut state);
        let (wx, wy) = win.world_of(atlas, "prontera", (150.0, 180.0)).unwrap();
        let (sx, sy) = win.to_screen(win.viewport, wx, wy);
        tap(&mut win, &mut ctx, &mut state, sx, sy);
        assert_eq!(win.selected.as_ref().map(|s| s.label.as_str()), Some("Contract with Emily: Talk to Emily"), "the pin on the local map");
        // a step on an island shows there on the atlas
        win.quest_pin = Some(("ama_fild01".to_string(), 200, 200, "Hunt".to_string()));
        assert!(atlas.world_of("ama_fild01", (200.0, 200.0)).is_some_and(|(x, y)| atlas.land_of("ama_fild01").unwrap().contains(x, y)));
    }

    /// fw: at Prontera with only Prontera (and its Izlude) been to
    fn fogged_at_prontera() -> WorldMapWindow {
        let mut win = at_prontera();
        win.explored = Some(Explored::new(world_atlas::atlas(), ["prontera", "izlude"]));
        win
    }

    fn screen_of_map(win: &WorldMapWindow, map: &str) -> (f32, f32) {
        let m = world_atlas::atlas().place(map).unwrap();
        let (cx, cy) = m.centre();
        win.to_screen(win.viewport, cx, cy)
    }

    #[test]
    fn fog_draws_no_minimap_of_a_place_not_been_to_and_picks_it_as_unexplored() {
        let mut win = fogged_at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        let wanted = requested(&frame(&mut win, &mut ctx, &mut state));
        assert!(wanted.contains(&WorldMapWindow::minimap_texture_path("prontera")), "{wanted:?}");
        assert!(!wanted.contains(&WorldMapWindow::minimap_texture_path("prt_fild08")), "no minimap of a field not been to: {wanted:?}");
        // a tap on the field south of Prontera: "Unexplored", and Route here says why it offers no way
        let (sx, sy) = screen_of_map(&win, "prt_fild08");
        tap(&mut win, &mut ctx, &mut state, sx, sy);
        let sel = win.selected.clone().expect("the field picked");
        assert_eq!((sel.map.as_str(), sel.label.as_str(), sel.detail.as_str(), sel.fogged), ("prt_fild08", UNEXPLORED, NOT_EXPLORED, true));
        win.route_here(&crate::BuildCtx::test(&mut Character::new(), &DataTable::new()));
        assert!(win.route_request.is_none() && win.route.is_none(), "no way into the fog");
        assert_eq!(win.route_summary.as_ref().map(|s| s.2.as_str()), Some(NOT_EXPLORED));
        // with the fog off: the field, its name and a route
        win.explored = None;
        win.selected = None;
        tap(&mut win, &mut ctx, &mut state, sx, sy);
        let sel = win.selected.clone().unwrap();
        assert!(!sel.fogged && sel.label != UNEXPLORED);
        win.route_here(&crate::BuildCtx::test(&mut Character::new(), &DataTable::new()));
        assert!(win.route_request.is_some());
    }

    #[test]
    fn the_fogs_dark_layer_is_the_painted_map_without_its_grid_once_built() {
        let atlas = world_atlas::atlas();
        let mut win = fogged_at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        // asked for once, with the fog on
        assert!(requested(&frame(&mut win, &mut ctx, &mut state)).contains(&WORLD_FOG_TEX.to_string()));
        win.texture_loaded(WORLD_MAP_TEX, true);
        let v = win.viewport;
        win.cam.zoom = 0.2;
        let data = DataTable::new();
        let mut character = Character::new();
        let bctx = crate::BuildCtx::test(&mut character, &data);
        let drawn = |ui: &nostalre_ui::frame::UiFrame, tex: &str| {
            ui.draw_calls.iter().filter(|c| matches!(&c.texture, TextureRef::Named(n) if n.as_ref() == tex)).count()
        };
        // not built yet: the painted map in the dark meanwhile
        let (mut marks, mut events) = (Vec::new(), Vec::new());
        let mut ui = test_frame(&mut ctx, &mut state);
        win.draw_atlas(&mut ui, &bctx, atlas, v, &mut events, &mut marks);
        assert_eq!(drawn(&ui, WORLD_FOG_TEX), 0);
        assert!(drawn(&ui, WORLD_MAP_TEX) >= 1);
        drop(ui);
        // built: the dark layer is drawn from it, the painted map only over the places been to
        win.texture_loaded(WORLD_FOG_TEX, true);
        let (mut marks, mut events) = (Vec::new(), Vec::new());
        let mut ui = test_frame(&mut ctx, &mut state);
        win.draw_atlas(&mut ui, &bctx, atlas, v, &mut events, &mut marks);
        assert_eq!(drawn(&ui, WORLD_FOG_TEX), 1);
        let first = ui.draw_calls.iter().position(|c| matches!(&c.texture, TextureRef::Named(n) if n.as_ref() == WORLD_FOG_TEX));
        let lit = ui.draw_calls.iter().position(|c| matches!(&c.texture, TextureRef::Named(n) if n.as_ref() == WORLD_MAP_TEX));
        assert!(lit.is_none_or(|lit| first.unwrap() < lit), "the dark layer under the lit places");
        // fog off: no dark layer at all
        drop(ui);
        win.explored = None;
        let (mut marks, mut events) = (Vec::new(), Vec::new());
        let mut ui = test_frame(&mut ctx, &mut state);
        win.draw_atlas(&mut ui, &bctx, atlas, v, &mut events, &mut marks);
        assert_eq!(drawn(&ui, WORLD_FOG_TEX), 0);
    }

    #[test]
    fn fog_hides_the_markers_of_a_place_not_been_to() {
        let atlas = world_atlas::atlas();
        let mut win = fogged_at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let v = win.viewport;
        // Payon's Kafra: no marker to pick where the town is
        win.cam = Cam { x: atlas.place("payon").unwrap().centre().0, y: atlas.place("payon").unwrap().centre().1, zoom: 1.0 };
        let mut marks = Vec::new();
        let mut events = Vec::new();
        let data = DataTable::new();
        let mut character = Character::new();
        let bctx = crate::BuildCtx::test(&mut character, &data);
        let mut ui = test_frame(&mut ctx, &mut state);
        win.draw_atlas(&mut ui, &bctx, atlas, v, &mut events, &mut marks);
        assert!(!marks.iter().any(|m| m.map == "payon"), "{:?}", marks.iter().map(|m| &m.label).collect::<Vec<_>>());
        assert!(!requested(&events).contains(&WorldMapWindow::minimap_texture_path("payon")));
        // been there: its Kafra shows
        win.explored = Some(Explored::new(atlas, ["prontera", "payon"]));
        let mut marks = Vec::new();
        win.draw_atlas(&mut ui, &bctx, atlas, v, &mut events, &mut marks);
        assert!(marks.iter().any(|m| m.map == "payon" && m.label.contains("Kafra")));
    }

    #[test]
    fn the_search_finds_an_unvisited_town_by_name_but_nothing_else_not_been_to() {
        let mut win = fogged_at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        ctx.pad_labels = true;
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let data = DataTable::new();
        let mut character = Character::new();
        let bctx = crate::BuildCtx::test(&mut character, &data);
        let atlas = world_atlas::atlas();
        win.open_search(&bctx, atlas);
        assert!(win.results.iter().all(|h| ["prontera", "izlude"].contains(&atlas.base(&h.map))), "towns: {:?}", win.results.iter().map(|h| &h.map).collect::<Vec<_>>());
        assert!(win.results.iter().any(|h| h.map == "prontera"));
        for q in ["payon", "poring", "kafra"] {
            win.search.text = q.to_string();
            win.refresh_results(&bctx, atlas);
            assert!(win.results.iter().all(|h| h.kind == HitKind::Town || !win.fogged(atlas, &h.map)), "{q}: {:?}", win.results.iter().map(|h| &h.map).collect::<Vec<_>>());
        }
        // fx3 (rv3 W4): Payon, not been to, is found by name ("Not visited yet") and offers its route
        win.search.text = "payon".to_string();
        win.refresh_results(&bctx, atlas);
        let payon = win.results.iter().find(|h| h.map == "payon").cloned().expect("Payon found by name");
        assert!(win.results.iter().all(|h| h.kind == HitKind::Town));
        let v = win.viewport;
        win.select_hit(atlas, &payon, v);
        assert!(!win.selected.as_ref().unwrap().fogged, "a town found by name has its route");
        win.category = Some(Category::Lands);
        win.search.text.clear();
        win.refresh_results(&bctx, atlas);
        assert!(win.results.is_empty(), "no land been to");
        // the fog off: all found
        win.explored = None;
        win.search.text = "payon".to_string();
        win.refresh_results(&bctx, atlas);
        assert!(win.results.iter().any(|h| h.map == "payon"));
    }

    #[test]
    fn the_quest_pin_shows_in_the_fog_and_a_dungeon_floor_not_been_to_is_fogged() {
        let atlas = world_atlas::atlas();
        let mut win = fogged_at_prontera();
        win.quest_pin = Some(("payon".to_string(), 150, 150, "Hint: Payon".to_string()));
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let (wx, wy) = win.world_of(atlas, "payon", (150.0, 150.0)).unwrap();
        win.cam.x = wx;
        win.cam.y = wy;
        win.goal = None;
        frame(&mut win, &mut ctx, &mut state);
        let (sx, sy) = win.to_screen(win.viewport, wx, wy);
        tap(&mut win, &mut ctx, &mut state, sx, sy);
        let sel = win.selected.clone().expect("the pin picked in the fog");
        assert_eq!(sel.label, "Hint: Payon");
        assert!(!sel.fogged, "a quest's hint routes");
        // Payon Cave's floor, never been to: its local view has no exits or NPCs to pick
        let v = win.viewport;
        win.selected = None;
        win.set_view(atlas, View::Local("pay_dun01".to_string()), v);
        let mut marks = Vec::new();
        let mut events = Vec::new();
        let data = DataTable::new();
        let mut character = Character::new();
        let bctx = crate::BuildCtx::test(&mut character, &data);
        let mut ui = test_frame(&mut ctx, &mut state);
        win.draw_local(&mut ui, &bctx, atlas, v, "pay_dun01", &mut events, &mut marks);
        assert!(marks.is_empty() && requested(&events).is_empty(), "fogged: nothing on it, no minimap");
        win.explored = Some(Explored::new(atlas, ["prontera", "pay_dun01"]));
        win.draw_local(&mut ui, &bctx, atlas, v, "pay_dun01", &mut events, &mut marks);
        assert!(!marks.is_empty(), "been there: its exits");
    }

    #[test]
    fn a_place_been_to_fades_into_the_fog_at_its_border() {
        let atlas = world_atlas::atlas();
        let mut win = fogged_at_prontera();
        let mut ctx = UiContext::new(1280.0, 720.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let v = win.viewport;
        let m = atlas.place("izlude").unwrap();
        let (x, y) = win.to_screen(v, m.x, m.y);
        let r = Rect::new(x, y, m.w as f32 * win.cam.zoom, m.h as f32 * win.cam.zoom);
        let mut ui = test_frame(&mut ctx, &mut state);
        let before = ui.draw_calls.len();
        win.fog_edges(&mut ui, atlas, v, m, r, 20.0);
        assert!(ui.draw_calls.len() - before >= 8, "Izlude's border fades: {}", ui.draw_calls.len() - before);
        let max_a = ui.draw_calls[before..].iter().flat_map(|c| c.vertices.iter().map(|v| v.color[3])).fold(0.0_f32, f32::max);
        assert!(max_a > 0.5, "dark at the border: {max_a}");
        // all been to around it: no fade
        win.explored = Some(Explored::new(atlas, atlas.maps.iter().map(|m| m.name.as_str())));
        let mut ui = test_frame(&mut ctx, &mut state);
        let before = ui.draw_calls.len();
        win.fog_edges(&mut ui, atlas, v, m, r, 20.0);
        let sea_sides = ui.draw_calls.len() - before;
        assert!(sea_sides < 32, "only where no map lies beyond (the sea): {sea_sides}");
    }

    #[test]
    fn the_whole_frame_fades_a_lit_place_into_the_fog() {
        let atlas = world_atlas::atlas();
        let mut win = WorldMapWindow::new();
        win.open();
        win.texture_loaded(WORLD_MAP_TEX, true);
        win.current_map = Some("izlude".to_string());
        win.map_width = 260;
        win.map_height = 260;
        win.player_position = Some((128.0, 146.0));
        win.texture_loaded(&WorldMapWindow::minimap_texture_path("izlude"), true);
        win.explored = Some(Explored::new(atlas, ["izlude"]));
        let data = DataTable::new();
        let mut character = Character::new();
        let mut ctx = UiContext::new(1280.0, 600.0);
        let mut state = StateCache::new();
        frame(&mut win, &mut ctx, &mut state);
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut bctx = crate::BuildCtx::test(&mut character, &data);
        win.build(&mut ui, &mut bctx);
        let tex = WorldMapWindow::minimap_texture_path("izlude");
        let at = ui.draw_calls.iter().position(|c| matches!(&c.texture, TextureRef::Named(n) if n.as_ref() == tex.as_str())).expect("Izlude's minimap drawn");
        let fades = ui.draw_calls[at + 1..].iter().filter(|c| c.vertices.len() == 5 && c.vertices.iter().any(|v| v.color[3] > 0.5)).count();
        assert!(fades >= 8, "fades after the minimap: {fades} (zoom {})", win.cam.zoom);
    }

    #[test]
    fn the_card_names_the_warpers_place_and_each_monster_once_without_the_map_id() {
        // wm (d57l): the card read "Field · hu_fild07 · Petite 60, Anopheles 30, Yellow Plant 20, Petite 20"
        // (UI-POLISH-AUDIT world map); Hugel Field 6's kRO name "Hugel Field" is Hugel Field 2's too
        let data = DataTable::new();
        let mut character = Character::new();
        let build_ctx = crate::BuildCtx::test(&mut character, &data);
        let atlas = world_atlas::atlas();
        let h7 = atlas.place("hu_fild07").unwrap();
        let d = WorldMapWindow::place_detail(&build_ctx, atlas, h7);
        assert!(!d.contains("hu_fild07"), "{d}");
        assert!(d.starts_with("Field · "), "the title is already the warper's name (no name table here): {d}");
        let mobs: Vec<&str> = d.rsplit(" · ").next().unwrap().split(", ").collect();
        let mut once = mobs.clone();
        once.dedup();
        assert_eq!(mobs.len(), once.len(), "each monster once: {d}");
        assert!(!mobs.iter().any(|m| m.chars().last().is_some_and(|c| c.is_ascii_digit())), "no counts: {d}");
        assert_eq!(display_or_id(&build_ctx, "hu_fild06"), "Hugel Field 6", "no name table: the warper's, not the id");
    }
}
