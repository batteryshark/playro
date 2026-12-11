//! cl (d57m): the View wheel's pages and their navigation (Genshin-style radial). Hold View: the wheel opens on its
//! root; the right stick points; letting go of View picks what it points at. A submenu pointed at when View is let
//! go opens and the wheel stays up (A picks, B goes back, View or Menu closes); A while View is held opens a submenu
//! too. LB / RB turn a paged submenu's pages (the emotes), D-pad Left / Right step the pointer.
//!
//! Root, clockwise from the top: Sit / Stand, Emotes, Shortcuts, Gear sets, Items, Minimap, Actions, Chat (qk: by
//! touch, opened by holding Chat, the last slice is Quest instead: it shows the quest tracker's card).
use crate::emotion::EMOTION_TABLE;

/// A wheel page
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelMenu {
    Root,
    Actions,
    Emotes,
    Shortcuts,
    Gear,
    Items,
    Minimap,
}

impl WheelMenu {
    pub fn title(self) -> &'static str {
        match self {
            Self::Root => "Quick menu",
            Self::Actions => "Actions",
            Self::Emotes => "Emotes",
            Self::Shortcuts => "Shortcuts",
            Self::Gear => "Gear sets",
            Self::Items => "Items",
            Self::Minimap => "Minimap",
        }
    }

    /// Slices a page shows at most (more turn pages). d60r: by touch Actions holds up to twelve on one page (its
    /// places come and go: Cart, Storage ...), so nothing but the emotes ever turns a page
    fn per_page(self, env: &WheelEnv) -> usize {
        match self {
            Self::Emotes | Self::Items => 12,
            Self::Actions if env.touch => 12,
            // d60t: the touch root's nine (Chat joined) on one page
            Self::Root if env.touch => 12,
            _ => 8,
        }
    }
}

/// What a leaf does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelAction {
    Chat,
    SitStand,
    /// An index into EMOTION_TABLE
    Emote(usize),
    /// A chat command (/doridori, /bangbang, /bingbing)
    Command(&'static str),
    Quest,
    /// qk: the touch wheel's Quest slice: the tracker's card shows a while (L3 held's peek, by touch)
    QuestPeek,
    Photo,
    AutoPotion,
    WorldMap,
    Journal,
    Quests,
    Cart,
    Companions,
    MercenaryFollow,
    Storage,
    Porter,
    /// A gear set (0-4)
    Gear(u8),
    /// A hotbar slot (the ones no button reaches)
    Slot(usize),
    MapZoomIn,
    MapZoomOut,
    MapSeeThrough,
    MapShowHide,
    /// fx1 (rv1 A4): the camera back to its default turn, tilt and distance (the touch HUD's locate button was)
    CameraReset,
    /// d60p (playtest: "make the wheel the one menu"): the touch wheel's root opens the menu's pages itself
    Character,
    Skills,
    Bag,
    /// The whole menu (its home: Map, Companions, Rules, Mail, Settings ...)
    Menu,
}

/// A slice
#[derive(Debug, Clone, PartialEq)]
pub enum WheelItem {
    Leaf(WheelAction),
    Sub(WheelMenu),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WheelEntry {
    pub item: WheelItem,
    pub label: String,
    /// Faint and not picked (an empty gear set, an empty slot)
    pub enabled: bool,
}

/// What the pages depend on (the client fills it each frame the wheel is up)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WheelEnv {
    /// The five gear sets' names (None: empty)
    pub gear: Vec<Option<String>>,
    pub cart: bool,
    pub companions: bool,
    pub mercenary: bool,
    pub storage: bool,
    pub porter: bool,
    /// The Items page's slots: (slot, filled, its name)
    pub slots: Vec<(usize, bool, String)>,
    pub sitting: bool,
    pub map_hidden: bool,
    pub map_clear: bool,
    /// qk: opened by touch (holding Chat): the root's Chat slice is Quest (a tap of Chat is the chat already)
    pub touch: bool,
}

fn leaf(a: WheelAction, label: impl Into<String>) -> WheelEntry {
    WheelEntry { item: WheelItem::Leaf(a), label: label.into(), enabled: true }
}

fn sub(m: WheelMenu) -> WheelEntry {
    WheelEntry { item: WheelItem::Sub(m), label: m.title().into(), enabled: true }
}

/// Every entry of a page (all its pages)
pub fn entries(menu: WheelMenu, env: &WheelEnv) -> Vec<WheelEntry> {
    use WheelAction as W;
    let sit = if env.sitting { "Stand" } else { "Sit" };
    match menu {
        // d60p (playtest: "make the wheel the one menu"): by touch the root is the menu (the side panel is gone).
        // d60r (playtest: "a second page and then it has repeating things"): one page of eight, each thing once: the
        // menu's pages, Emotes, Sit, Actions (everything else, one page) and the whole menu. No Shortcuts by touch
        // (its Map, Journal and Quests sat beside the root's own Quests; Actions holds them now)
        WheelMenu::Root if env.touch => vec![
            leaf(W::Character, "Character"),
            leaf(W::Skills, "Skills"),
            leaf(W::Bag, "Items"),
            leaf(W::Quests, "Quests"),
            // d60t: the chat bar (the landscape HUD's Chat medallion is gone)
            leaf(W::Chat, "Chat"),
            sub(WheelMenu::Emotes),
            leaf(W::SitStand, sit),
            sub(WheelMenu::Actions),
            leaf(W::Menu, "Menu"),
        ],
        WheelMenu::Root => vec![
            leaf(W::SitStand, sit),
            sub(WheelMenu::Emotes),
            sub(WheelMenu::Shortcuts),
            sub(WheelMenu::Gear),
            sub(WheelMenu::Items),
            sub(WheelMenu::Minimap),
            sub(WheelMenu::Actions),
            if env.touch { leaf(W::QuestPeek, "Quest") } else { leaf(W::Chat, "Chat") },
        ],
        // d60r: by touch, Actions is the rest: the map, the journal, the way to the quest, the gear sets and the
        // minimap's page, photo mode, auto-potion, then the places that are there (cart, companions ...); Sit is on
        // the root and the /commands follow the emotes
        WheelMenu::Actions if env.touch => {
            let mut v = vec![
                leaf(W::WorldMap, "Map"),
                leaf(W::Journal, "Journal"),
                leaf(W::Quest, "Go to quest"),
                sub(WheelMenu::Gear),
                sub(WheelMenu::Minimap),
                leaf(W::Photo, "Photo mode"),
                leaf(W::AutoPotion, "Auto-potion"),
            ];
            v.extend(places(env));
            v
        }
        WheelMenu::Actions => vec![
            leaf(W::SitStand, sit),
            leaf(W::Command("/doridori"), "/doridori"),
            leaf(W::Command("/bangbang"), "/bangbang"),
            leaf(W::Command("/bingbing"), "/bingbing"),
            leaf(W::Quest, "Go to quest"),
            leaf(W::Photo, "Photo mode"),
            leaf(W::AutoPotion, "Auto-potion"),
        ],
        WheelMenu::Emotes => {
            let mut v: Vec<WheelEntry> = EMOTION_TABLE.iter().enumerate().map(|(i, e)| leaf(W::Emote(i), format!("/{}", e.command))).collect();
            // d60r: by touch the /commands are the emotes' last (Actions held them)
            if env.touch {
                v.extend(["/doridori", "/bangbang", "/bingbing"].map(|c| leaf(W::Command(c), c)));
            }
            v
        }
        WheelMenu::Shortcuts => {
            let mut v = vec![leaf(W::WorldMap, "Map"), leaf(W::Journal, "Journal"), leaf(W::Quests, "Quests")];
            v.extend(places(env));
            v
        }
        WheelMenu::Gear => (0..crate::loadout::SETS)
            .map(|i| {
                let name = env.gear.get(i).cloned().flatten();
                WheelEntry {
                    item: WheelItem::Leaf(W::Gear(i as u8)),
                    enabled: name.is_some(),
                    label: name.unwrap_or_else(|| format!("Set {} (empty)", i + 1)),
                }
            })
            .collect(),
        WheelMenu::Items => env
            .slots
            .iter()
            .map(|(slot, filled, name)| WheelEntry {
                item: WheelItem::Leaf(W::Slot(*slot)),
                enabled: *filled,
                label: if name.is_empty() { format!("Set {} · slot {} (empty)", slot / 12 + 1, slot % 12 + 1) } else { name.clone() },
            })
            .collect(),
        WheelMenu::Minimap => vec![
            leaf(W::MapZoomIn, "Zoom in"),
            leaf(W::MapShowHide, if env.map_hidden { "Show" } else { "Hide" }),
            leaf(W::MapZoomOut, "Zoom out"),
            leaf(W::MapSeeThrough, if env.map_clear { "Solid" } else { "See-through" }),
            leaf(W::CameraReset, "Reset view"),
        ],
    }
}

/// The places that are there now: the cart, companions, the mercenary, storage, the porter
fn places(env: &WheelEnv) -> Vec<WheelEntry> {
    use WheelAction as W;
    [
        (env.cart, W::Cart, "Cart"),
        (env.companions, W::Companions, "Companions"),
        (env.mercenary, W::MercenaryFollow, "Merc: Follow"),
        (env.storage, W::Storage, "Storage"),
        (env.porter, W::Porter, "Porter"),
    ]
    .into_iter()
    .filter(|(has, ..)| *has)
    .map(|(_, a, label)| leaf(a, label))
    .collect()
}

/// What a pick did
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A submenu opened (the wheel stays up)
    Entered,
    /// A leaf: do it (the wheel closes)
    Do(WheelAction),
    /// Nothing pointed at, or a faint slice
    Nothing,
}

/// The wheel's state while it is up
#[derive(Debug, Clone, PartialEq)]
pub struct WheelNav {
    /// The pages open, the root first, each with its page number
    stack: Vec<(WheelMenu, usize)>,
    /// The slice pointed at on the page shown
    pub picked: Option<usize>,
    /// Left open on a submenu after View was let go: A picks, B goes back
    pub sticky: bool,
}

impl Default for WheelNav {
    fn default() -> Self {
        Self::new()
    }
}

impl WheelNav {
    pub fn new() -> Self {
        Self { stack: vec![(WheelMenu::Root, 0)], picked: None, sticky: false }
    }

    pub fn menu(&self) -> WheelMenu {
        self.stack.last().map_or(WheelMenu::Root, |m| m.0)
    }

    pub fn page(&self) -> usize {
        self.stack.last().map_or(0, |m| m.1)
    }

    pub fn depth(&self) -> usize {
        self.stack.len() - 1
    }

    /// Pages of the page shown
    pub fn pages(&self, env: &WheelEnv) -> usize {
        let n = entries(self.menu(), env).len();
        n.div_ceil(self.menu().per_page(env)).max(1)
    }

    /// The slices on the page shown
    pub fn shown(&self, env: &WheelEnv) -> Vec<WheelEntry> {
        let per = self.menu().per_page(env);
        entries(self.menu(), env).into_iter().skip(self.page() * per).take(per).collect()
    }

    /// The right stick (x right, y down): past half tilt it points at the slice that way (slice 0 at the top,
    /// clockwise); let back to the middle the pointer stays
    pub fn point(&mut self, x: f32, y: f32, n: usize) {
        if n == 0 || (x * x + y * y).sqrt() <= 0.5 {
            return;
        }
        let a = x.atan2(-y).rem_euclid(std::f32::consts::TAU);
        self.picked = Some(((a / std::f32::consts::TAU * n as f32).round() as usize) % n);
    }

    /// D-pad Left / Right: the pointer one slice round
    pub fn step(&mut self, by: i32, n: usize) {
        if n == 0 {
            return;
        }
        let at = self.picked.map_or(if by > 0 { n - 1 } else { 0 }, |p| p);
        self.picked = Some((at as i32 + by).rem_euclid(n as i32) as usize);
    }

    /// LB / RB: a paged submenu's page (wrapping); the pointer is kept
    pub fn turn_page(&mut self, by: i32, env: &WheelEnv) {
        let pages = self.pages(env) as i32;
        if let Some(top) = self.stack.last_mut() {
            top.1 = (top.1 as i32 + by).rem_euclid(pages) as usize;
        }
        let n = self.shown(env).len();
        if self.picked.is_some_and(|p| p >= n) {
            self.picked = n.checked_sub(1);
        }
    }

    /// A (or View let go): the slice pointed at: a submenu opens, a leaf is done
    pub fn activate(&mut self, env: &WheelEnv) -> Outcome {
        let shown = self.shown(env);
        let Some(entry) = self.picked.and_then(|i| shown.get(i)) else {
            return Outcome::Nothing;
        };
        if !entry.enabled {
            return Outcome::Nothing;
        }
        match entry.item.clone() {
            WheelItem::Sub(m) => {
                self.stack.push((m, 0));
                self.picked = None;
                Outcome::Entered
            }
            WheelItem::Leaf(a) => Outcome::Do(a),
        }
    }

    /// B (or the touch wheel's Back): back a page; false at the root (the wheel closes)
    pub fn back(&mut self, env: &WheelEnv) -> bool {
        if self.stack.len() > 1 {
            let (m, _) = self.stack.pop().unwrap_or((WheelMenu::Root, 0));
            // the pointer back on the submenu left (on the page shown: d60r, by touch the root differs)
            let per = self.menu().per_page(env);
            let all = entries(self.menu(), env);
            self.picked = all.iter().position(|e| e.item == WheelItem::Sub(m)).map(|i| i - self.page() * per).filter(|i| *i < per);
            true
        } else {
            false
        }
    }

    /// The title with the path: "Wheel / Emotes" (the HUD font has no ›)
    pub fn path(&self) -> String {
        self.stack.iter().map(|(m, _)| m.title()).collect::<Vec<_>>().join(" / ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> WheelEnv {
        WheelEnv {
            gear: vec![Some("Kicks".into()), None, Some("Tank".into()), None, None],
            cart: false,
            companions: false,
            mercenary: true,
            storage: true,
            porter: false,
            slots: crate::pad_layout::extra_slots().into_iter().map(|s| (s, s == 8, if s == 8 { "Fly Wing".into() } else { String::new() })).collect(),
            ..Default::default()
        }
    }

    /// ul: an empty slot on the Items page is faint, named for the middle (its disc draws a "+")
    #[test]
    fn an_empty_slot_is_faint_and_named_by_set_and_slot() {
        let page = entries(WheelMenu::Items, &env());
        let empty = page.iter().find(|e| e.item == WheelItem::Leaf(WheelAction::Slot(9))).expect("slot 10 of set 1");
        assert!(!empty.enabled);
        assert_eq!(empty.label, "Set 1 · slot 10 (empty)");
        assert!(page.iter().any(|e| e.label == "Fly Wing" && e.enabled));
    }

    /// d60p: by touch the root is the menu; d60r: on one page, each thing once across the root and Actions (with
    /// every place there), Actions on one page too, and Back lands on the slice left; the controller keeps its root
    #[test]
    fn the_touch_root_is_the_menu() {
        let pad = entries(WheelMenu::Root, &env());
        assert_eq!(pad[7].item, WheelItem::Leaf(WheelAction::Chat));
        let e = WheelEnv { touch: true, cart: true, companions: true, mercenary: true, storage: true, porter: true, ..env() };
        let touch = entries(WheelMenu::Root, &e);
        let labels: Vec<&str> = touch.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Character", "Skills", "Items", "Quests", "Chat", "Emotes", "Sit", "Actions", "Menu"]);
        let mut w = WheelNav::new();
        assert_eq!(w.pages(&e), 1);
        let actions = entries(WheelMenu::Actions, &e);
        let mut seen: Vec<WheelItem> = touch.iter().chain(&actions).map(|x| x.item.clone()).collect();
        let n = seen.len();
        seen.dedup();
        seen.sort_by_key(|i| format!("{i:?}"));
        seen.dedup();
        assert_eq!(seen.len(), n, "nothing twice");
        w.picked = Some(7);
        assert_eq!(w.activate(&e), Outcome::Entered);
        assert_eq!(w.menu(), WheelMenu::Actions);
        assert_eq!(w.pages(&e), 1, "Actions on one page with every place: {}", actions.len());
        assert!(w.back(&e));
        assert_eq!(w.picked, Some(7), "back on Actions");
        // the /commands follow the emotes by touch
        assert!(entries(WheelMenu::Emotes, &e).iter().any(|x| x.label == "/doridori"));
    }

    #[test]
    fn root_points_and_picks_sit() {
        let e = env();
        let mut w = WheelNav::new();
        let n = w.shown(&e).len();
        assert_eq!(n, 8);
        w.point(0.0, -1.0, n); // up
        assert_eq!(w.picked, Some(0));
        assert_eq!(w.activate(&e), Outcome::Do(WheelAction::SitStand));
        w.point(1.0, 0.0, n); // right: slice 2 of 8
        assert_eq!(w.picked, Some(2));
        // a small tilt keeps the pointer
        w.point(0.1, 0.1, n);
        assert_eq!(w.picked, Some(2));
    }

    #[test]
    fn a_submenu_opens_and_b_goes_back() {
        let e = env();
        let mut w = WheelNav::new();
        w.picked = Some(5);
        assert_eq!(w.activate(&e), Outcome::Entered);
        assert_eq!(w.menu(), WheelMenu::Minimap);
        assert_eq!(w.path(), "Quick menu / Minimap");
        assert_eq!(w.picked, None);
        w.point(0.0, 1.0, w.shown(&e).len()); // down: zoom out
        assert_eq!(w.activate(&e), Outcome::Do(WheelAction::MapZoomOut));
        assert!(w.back(&e));
        assert_eq!(w.menu(), WheelMenu::Root);
        assert_eq!(w.picked, Some(5), "the pointer back on Minimap");
        assert!(!w.back(&e), "B at the root closes");
    }

    #[test]
    fn emotes_are_paged_and_all_reachable() {
        let e = env();
        let mut w = WheelNav::new();
        w.picked = Some(1);
        assert_eq!(w.activate(&e), Outcome::Entered);
        let pages = w.pages(&e);
        assert_eq!(pages, EMOTION_TABLE.len().div_ceil(12));
        let mut seen = Vec::new();
        for _ in 0..pages {
            for (i, s) in w.shown(&e).iter().enumerate() {
                if let WheelItem::Leaf(WheelAction::Emote(k)) = s.item {
                    seen.push(k);
                }
                assert!(i < 12);
            }
            w.turn_page(1, &e);
        }
        assert_eq!(w.page(), 0, "the pages wrap");
        seen.sort_unstable();
        assert_eq!(seen, (0..EMOTION_TABLE.len()).collect::<Vec<_>>());
        // the last page is shorter: the pointer stays on it
        w.turn_page(-1, &e);
        w.picked = Some(11);
        let last = w.shown(&e).len();
        w.turn_page(0, &e);
        assert!(w.picked.unwrap() < last);
    }

    #[test]
    fn shortcuts_only_what_is_there_and_gear_faint_when_empty() {
        let e = env();
        let labels: Vec<String> = entries(WheelMenu::Shortcuts, &e).into_iter().map(|x| x.label).collect();
        assert_eq!(labels, ["Map", "Journal", "Quests", "Merc: Follow", "Storage"]);
        let mut w = WheelNav::new();
        w.picked = Some(3);
        assert_eq!(w.activate(&e), Outcome::Entered);
        assert_eq!(w.menu(), WheelMenu::Gear);
        w.picked = Some(1);
        assert_eq!(w.activate(&e), Outcome::Nothing, "an empty set is faint");
        w.picked = Some(2);
        assert_eq!(w.activate(&e), Outcome::Do(WheelAction::Gear(2)));
        // the Items page: the twelve slots no button reaches
        w.back(&e);
        w.picked = Some(4);
        w.activate(&e);
        assert_eq!(w.shown(&e).len(), 12);
        w.picked = Some(0);
        assert_eq!(w.activate(&e), Outcome::Do(WheelAction::Slot(8)));
        w.picked = Some(1);
        assert_eq!(w.activate(&e), Outcome::Nothing);
    }

    #[test]
    fn the_d_pad_steps_round() {
        let mut w = WheelNav::new();
        w.step(1, 8);
        assert_eq!(w.picked, Some(0));
        w.step(-1, 8);
        assert_eq!(w.picked, Some(7));
        w.step(1, 8);
        assert_eq!(w.picked, Some(0));
    }
}
