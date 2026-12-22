//! mF (Goals): the Journal: one glass sheet with five tabs.
//! - Achievements: PlayRO's (900000+) by category on the left, the category's on the right: name, what to do,
//!   a progress bar for the counted ones, the day it was done; the total, the points and the achievement level.
//! - Bestiary: the monsters met (jx: "Show unfound" adds every monster the world spawns as a "???" row: no name,
//!   sprite or stats), by level, with a search and "met / all". The picked one on the right: its sprite, level, HP,
//!   element, race, size, attack and defence, experience, how many defeated, its drops at this server's rates for
//!   your level (an item not found yet "???") and the maps it spawns on, each with Route here.
//! - Cards: the cards collected (jx: "Show unfound" adds the rest as "???"), with a search and "have / all". The
//!   picked one: its illustration, how many in the bag, cart and storage, who drops it (the drop lookup), its
//!   description and the card sets it is in.
//! - Items (jx): every item the character has ever owned (journal.txt's PRJ_items), with a search; the picked one:
//!   where it drops (the lookup below), how many are held, its description. "Where it drops" on an item elsewhere
//!   (Items, the item sheet, the storage, an NPC's item link) opens this page on it.
//! - Stats: time played, monsters defeated, kinds, MVPs, deaths, zeny earned, maps, distance, cards, sets, points.
//!
//! jx, the drop lookup: the monsters that drop the item, the likeliest first, at the chance rAthena rolls
//! (`nostalre_game::journal::drops`: the server's rates when it answers `drops`, the level penalty), each with its
//! spawn maps (the world atlas's spawn rows, a PlayRO mod's only when the server has it on) and Route here. A monster
//! not met is "??? · Lv N · spawns near <town>" unless the Spoilers switch is on (config.json `journal_spoilers`).
//!
//! Touch: tap a tab, a category, a row; the arrows scroll. Controller: console.rs's generic focus walks the tabs,
//! chips, the search, the rows, the details' links and arrows (A taps, B closes); Y (or F on a keyboard) puts the
//! focus in the search, which brings the on-screen keyboard. The data: [`Journal`] (the client feeds it), the
//! server's databases (`nostalre_game::journal::{mobs, cards, achievements}`), the client's tables (names, icons).
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_game::item::{Item, ItemType};
use nostalre_game::item_db::ItemDb;
use nostalre_game::journal::achievements::{AchievementDb, Category};
use nostalre_game::journal::stock::{Kind as StockKind, StockDb, StockDef, script_label};
use nostalre_game::journal::cards::{Combos, describe_bonus};
use nostalre_game::journal::drops::{Penalty, chance};
use nostalre_game::journal::mobs::{MobDb, MobEntry, format_rate};
use nostalre_game::journal::{GoalContext, Journal, format_day, format_minutes};
use nostalre_ui::context::PhysicalKeyCode as KeyCode;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const JOURNAL_WINDOW_ID: WidgetId = WidgetId(9600);
const CLOSE_ID: WidgetId = WidgetId(9601);
const TAB_BASE: u32 = 9602; // 9602..9606
/// jx: "Show unfound", "Spoilers", the search and its ✕
const UNFOUND_ID: WidgetId = WidgetId(9607);
const SPOILERS_ID: WidgetId = WidgetId(9608);
pub const SEARCH_ID: WidgetId = WidgetId(9609);
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(9610), WidgetId(9611));
const DETAIL_SCROLL: (WidgetId, WidgetId) = (WidgetId(9612), WidgetId(9613));
const SEARCH_CLEAR_ID: WidgetId = WidgetId(9614);
/// d60n: the Bestiary's sort chip (a tap goes to the next order)
const SORT_ID: WidgetId = WidgetId(9630);
/// sx: the achievements' two sets (PlayRO, Classic): 9615, 9616
const SET_BASE: u32 = 9615;
const CAT_BASE: u32 = 9620; // 9620..9629
/// The gap between two category rows
const CAT_GAP: f32 = 6.0;

/// ta: the achievement categories' rows under `top` in the left column: one column of finger-tall rows when they fit,
/// else two columns (the column was nine 20-point rows on a phone), each as tall as the room allows (at least 30)
fn category_rects(ui: &UiFrame, n: usize, body: Rect, top: f32, left_w: f32, touch: f32) -> Vec<Rect> {
    let room = (body.y + body.h - top).max(0.0);
    let want = touch.max(44.0);
    let rows_fit = |rows: usize, h: f32| rows as f32 * (h + CAT_GAP) - CAT_GAP <= room;
    let half = (left_w - CAT_GAP) / 2.0;
    // two columns only when a column still holds a label and its count
    let widest = Category::ALL.iter().map(|c| glass::measure_bold(ui, c.label(), 1.0)).fold(0.0, f32::max);
    let (cols, rows) = if rows_fit(n, want) || half < widest + 64.0 { (1, n) } else { (2, n.div_ceil(2)) };
    let h = if rows_fit(rows, want) { want } else { (room / rows as f32 - CAT_GAP).max(30.0).floor() };
    let w = if cols == 1 { left_w } else { half.floor() };
    (0..n)
        .map(|i| {
            let (col, row) = if cols == 1 { (0, i) } else { (i % 2, i / 2) };
            Rect::new(body.x + col as f32 * (w + CAT_GAP), top + row as f32 * (h + CAT_GAP), w, h)
        })
        .collect()
}

/// ta: a category row's tap area: the row and the gap under it, so the rows' tap areas meet with none on two
fn category_hit(r: Rect) -> Rect {
    Rect::new(r.x, r.y, r.w, r.h + CAT_GAP)
}
const ROW_BASE: u32 = 9640; // 9640..9679
const MAX_ROWS: usize = 40;
/// jx: the details' links (a monster, an item, Route here), by the line's place in sight: 9680..9699
const LINK_BASE: u32 = 9680;
const MAX_LINKS: usize = 20;
/// jx: droppers listed at most, and spawn maps each
const MAX_DROPPERS: usize = 12;
const MAX_MAPS: usize = 4;

/// d60n: the Bestiary's orders, one chip that steps through them: by level (the default), by name, by monster id,
/// each up or down
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MobSort {
    #[default]
    LevelUp,
    LevelDown,
    NameUp,
    NameDown,
    IdUp,
    IdDown,
}

impl MobSort {
    fn next(self) -> Self {
        match self {
            MobSort::LevelUp => MobSort::LevelDown,
            MobSort::LevelDown => MobSort::NameUp,
            MobSort::NameUp => MobSort::NameDown,
            MobSort::NameDown => MobSort::IdUp,
            MobSort::IdUp => MobSort::IdDown,
            MobSort::IdDown => MobSort::LevelUp,
        }
    }

    fn label(self) -> &'static str {
        match self {
            MobSort::LevelUp => "Level ↑",
            MobSort::LevelDown => "Level ↓",
            // a hyphen: the bold face has no en dash (it drew "A?Z")
            MobSort::NameUp => "A-Z",
            MobSort::NameDown => "Z-A",
            MobSort::IdUp => "ID ↑",
            MobSort::IdDown => "ID ↓",
        }
    }

    fn order(self, a: &MobEntry, b: &MobEntry) -> std::cmp::Ordering {
        let name = |x: &MobEntry| x.name.to_lowercase();
        let o = match self {
            MobSort::LevelUp | MobSort::LevelDown => a.level.cmp(&b.level).then_with(|| name(a).cmp(&name(b))),
            MobSort::NameUp | MobSort::NameDown => name(a).cmp(&name(b)).then(a.level.cmp(&b.level)),
            MobSort::IdUp | MobSort::IdDown => a.id.cmp(&b.id),
        }
        .then(a.id.cmp(&b.id));
        if matches!(self, MobSort::LevelDown | MobSort::NameDown | MobSort::IdDown) { o.reverse() } else { o }
    }
}

const TABS: [&str; 5] = ["Achievements", "Bestiary", "Cards", "Items", "Stats"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Achievements,
    Bestiary,
    Cards,
    Items,
    Stats,
}

impl Tab {
    fn index(self) -> usize {
        self as usize
    }

    fn from_index(i: usize) -> Tab {
        match i {
            0 => Tab::Achievements,
            1 => Tab::Bestiary,
            2 => Tab::Cards,
            3 => Tab::Items,
            _ => Tab::Stats,
        }
    }

    /// The list (search, pick, offset) of a tab with one: Bestiary 0, Cards 1, Items 2
    fn list(self) -> Option<usize> {
        match self {
            Tab::Bestiary => Some(0),
            Tab::Cards => Some(1),
            Tab::Items => Some(2),
            _ => None,
        }
    }
}

/// Where the client draws the picked monster's sprite this frame
#[derive(Debug, Clone, Copy)]
pub struct SpriteSlot {
    pub mob: u16,
    pub rect: Rect,
    /// Never met: a dark silhouette
    pub silhouette: bool,
    /// The draw call the sprite goes before (over the pane's face)
    pub insert_index: usize,
}

/// One card of the album
#[derive(Debug, Clone)]
struct CardInfo {
    id: u32,
    aegis: String,
    name: String,
}

/// The cards and the sets, once the databases are read
#[derive(Debug, Default)]
struct CardIndex {
    cards: Vec<CardInfo>,
    /// (pieces' ids, the bonus in words)
    sets: Vec<(Vec<u32>, Vec<String>)>,
}

/// A line of a details pane
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Head(String),
    Text(String),
    Soft(String),
    /// A label and its value
    Pair(String, String),
    /// An item's icon (its id; None: none, a "???"), its name, a value on the right; lit or faint; jx: a tap opens
    /// the item's page (`link`)
    Item { icon: Option<u32>, name: String, value: String, lit: bool, link: Option<u32> },
    /// jx: a monster that drops the item: a tap opens its bestiary page (`link`: when it may be shown)
    Mob { label: String, value: String, lit: bool, link: Option<u32> },
    /// jx: a spawn map: its name and count, Route here on its right
    Route { map: String, label: String },
    Gap,
}

/// jx: what a tap on a details line asks for
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Mob(u32),
    Item(u32),
    Route(String),
}

pub struct JournalWindow {
    open: bool,
    /// ta: drawn in the menu's frame (its Journal tab), in this rect: no sheet, veil or ✕ of its own; LT / RT turn
    /// its tabs (LB / RB are the menu's)
    pub embed: Option<Rect>,
    pub journal: Journal,
    tab: Tab,
    category: usize,
    /// sx: the Achievements tab shows the classic (rAthena's stock) ones; their category; their "Show unfound"
    classic: bool,
    classic_cat: usize,
    classic_unfound: bool,
    /// jx: Bestiary and Cards: the unfound too, as "???" (off: only met / owned); ju: Items too
    show_unfound: [bool; 3],
    /// jx: the Spoilers switch (the client keeps it in config.json): unfound shown whole
    pub spoilers: bool,
    /// d60n (playtest: "being able to sort by A to Z would help"): the Bestiary's order, [`MobSort`]
    mob_sort: MobSort,
    /// jx: Bestiary, Cards, Items: the search, the pick, where the list is scrolled to
    search: [TextInput; 3],
    pick: [Option<u32>; 3],
    offset: [usize; 4],
    detail_offset: usize,
    detail_key: Option<(Tab, u32)>,
    cards: Option<CardIndex>,
    /// Every item's id by AegisName (the drops)
    item_ids: Option<HashMap<String, u32>>,
    sprite: Option<SpriteSlot>,
    /// The client: what it told journal.txt, and the monster whose sprite it loaded for the Bestiary
    pub reports: nostalre_game::journal::Reports,
    pub sprite_loaded: Option<u16>,
    asked: HashSet<String>,
    wanted: Vec<String>,
    /// sr: whether the server keeps the journal (the capability handshake); None until it says
    pub server_journal: Option<bool>,
    /// sr: the server has no PlayRO achievements: the tab is hidden
    pub achievements_off: bool,
    /// jx: the server answers `drops` (the handshake's drop-lookup, on): its rates are asked for
    pub drops_server: bool,
    /// jx: the server keeps the items found (journal-items, on)
    pub items_server: bool,
    /// jx: the item a lookup from elsewhere opened (shown on the Items page even when not found)
    lookup: Option<u32>,
    /// ju: every item a monster of this world drops (the Items page's "Show unfound"), once the databases are read
    item_world: Option<Vec<u32>>,
    /// ju: a link was followed (or a lookup opened the page): the controller's focus goes to the picked row
    focus_pick: bool,
    /// d60n: the sort chip tapped this frame
    sort_tapped: bool,
    pad_focus: Option<WidgetId>,
    /// jx: monsters whose rates the client should ask the server for; those asked this session
    rates_wanted: Vec<u32>,
    rates_asked: HashSet<u32>,
    action: Option<Action>,
    events: Vec<GameEvent>,
    /// jx: a lookup opened it over another window (an NPC's dialog, the storage): raised once
    raise: bool,
}

impl Default for JournalWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl JournalWindow {
    /// ta: the Journal in the menu's frame at `r` (its Journal tab up), or out of it (None: closed if it was in it)
    pub fn embed_in(&mut self, r: Option<Rect>) {
        match r {
            Some(r) => {
                self.embed = Some(r);
                self.open = true;
            }
            None if self.embed.take().is_some() => self.open = false,
            None => {}
        }
    }

    /// ta: the open tab and how many, for the menu's controller paging
    pub fn tab_at(&self) -> (usize, usize) {
        (self.tab.index(), TABS.len())
    }

    pub fn new() -> Self {
        Self {
            open: false,
            embed: None,
            journal: Journal::default(),
            tab: Tab::default(),
            category: 0,
            classic: false,
            classic_cat: 0,
            classic_unfound: false,
            show_unfound: [false; 3],
            spoilers: false,
            mob_sort: MobSort::default(),
            search: [TextInput::new(24, false), TextInput::new(24, false), TextInput::new(24, false)],
            pick: [None; 3],
            offset: [0; 4],
            detail_offset: 0,
            detail_key: None,
            cards: None,
            item_ids: None,
            sprite: None,
            reports: Default::default(),
            sprite_loaded: None,
            asked: HashSet::new(),
            wanted: Vec::new(),
            server_journal: None,
            achievements_off: false,
            drops_server: false,
            items_server: false,
            lookup: None,
            item_world: None,
            focus_pick: false,
            sort_tapped: false,
            pad_focus: None,
            rates_wanted: Vec::new(),
            rates_asked: HashSet::new(),
            action: None,
            events: Vec::new(),
            raise: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// The tab shown (the client's script steps open one)
    pub fn open_on(&mut self, tab: Tab) {
        self.open = true;
        self.tab = tab;
    }

    /// jx: "Where does it drop?": the Items page on `item`, its search cleared so it shows
    pub fn look_up(&mut self, item: u32) {
        self.open = true;
        self.tab = Tab::Items;
        self.lookup = Some(item);
        self.raise = true;
        self.pick[2] = Some(item);
        self.search[2].text.clear();
        self.search[2].cursor_pos = 0;
        self.detail_offset = 0;
        self.focus_pick = true;
    }

    /// ju: the row the controller's focus should move to (the pick, after a link or a lookup), once
    pub fn take_pad_focus(&mut self) -> Option<WidgetId> {
        self.pad_focus.take()
    }

    /// jx: the monsters whose drop rates the server should be asked for (each once a session)
    pub fn take_rate_requests(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.rates_wanted)
    }

    /// jx: the server's drop rules changed: its rates are asked for again
    pub fn forget_rates(&mut self) {
        self.journal.drops.clear();
        self.rates_asked.clear();
    }

    /// The picked monster's sprite, while the Bestiary shows one
    pub fn sprite(&self) -> Option<SpriteSlot> {
        self.sprite.filter(|_| self.open)
    }

    /// Icons and pictures drawn that the client has not been asked to load yet
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    fn want(&mut self, path: &str) {
        if !path.is_empty() && self.asked.insert(path.to_string()) {
            self.wanted.push(path.to_string());
        }
    }

    fn goal_context(&self, ctx: &BuildCtx) -> GoalContext {
        let mvps_by_achievement = AchievementDb::get()
            .map(|db| db.in_category(Category::Mvps).filter(|a| self.journal.is_done(a.id)).count())
            .unwrap_or(0);
        let mvps_by_kills = MobDb::get()
            .map(|db| {
                self.journal
                    .bestiary
                    .iter()
                    .filter(|(id, n)| **n > 0 && db.mob(**id).is_some_and(|m| m.mvp))
                    .count()
            })
            .unwrap_or(0);
        GoalContext {
            base_level: ctx.character.base_level as u32,
            job_level: ctx.character.job_level,
            zeny: ctx.character.inventory.zeny as i64,
            mvps_beaten: mvps_by_achievement.max(mvps_by_kills),
        }
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) {
        self.sprite = None;
        let sheet = match self.embed {
            Some(r) => glass_sheet::embedded(ui, JOURNAL_WINDOW_ID, r),
            None => glass_sheet::open(ui, JOURNAL_WINDOW_ID, "Journal", (1060.0, 640.0)),
        };
        if std::mem::take(&mut self.raise) {
            ui.bring_to_front(JOURNAL_WINDOW_ID);
        }
        let touch = sheet.touch;
        let c = sheet.content;
        // jx: Y on a controller (F on a keyboard) puts the focus in the list's search, which brings the keyboard
        if self.tab.list().is_some() && ui.focused() != Some(SEARCH_ID) && ui.ctx.pressed_codes.contains(&KeyCode::KeyF) {
            ui.set_focus(SEARCH_ID);
        }
        // the tabs across the top (sr: no Achievements on a server without PlayRO's)
        let first = usize::from(self.achievements_off);
        if self.achievements_off && self.tab == Tab::Achievements {
            self.tab = Tab::Bestiary;
        }
        // ju: LB / RB turn the tabs; ta: in the menu's frame LT / RT (PageUp / PageDown), as the menu's screens' own tabs
        let step = if self.embed.is_some() {
            let c = &ui.ctx.pressed_codes;
            i32::from(c.contains(&KeyCode::PageDown)) - i32::from(c.contains(&KeyCode::PageUp))
        } else {
            glass_sheet::offer_shoulder_tabs(ui, JOURNAL_WINDOW_ID);
            glass_sheet::shoulder_step(ui, JOURNAL_WINDOW_ID)
        };
        if step != 0 {
            let i = (self.tab.index() as i32 + step).clamp(first as i32, TABS.len() as i32 - 1) as usize;
            if i != self.tab.index() {
                self.tab = Tab::from_index(i);
                self.detail_offset = 0;
                if ui.focused() == Some(SEARCH_ID) {
                    ui.set_focus(JOURNAL_WINDOW_ID);
                }
            }
        }
        // ta: each tab as wide as its label asks ("Achievements" was a tiny size beside "Items" upright)
        let labels: Vec<&str> = TABS.iter().skip(first).copied().collect();
        let widths = glass::tab_widths(ui, &labels, c.w, 8.0, 220.0);
        for (i, label) in TABS.iter().enumerate().skip(first) {
            let (dx, tw) = widths[i - first];
            let r = Rect::new(c.x + dx, c.y, tw, touch);
            if glass::tab(ui, WidgetId(TAB_BASE + i as u32), r, label, self.tab.index() == i) && self.tab.index() != i {
                self.tab = Tab::from_index(i);
                self.detail_offset = 0;
                if ui.focused() == Some(SEARCH_ID) {
                    ui.set_focus(JOURNAL_WINDOW_ID);
                }
            }
        }
        // ju: a controller's hint bar along the foot (sp's), the body above it
        let mut hints = pad_hints(self.tab);
        if self.embed.is_some() {
            // ta: in the menu, LT / RT turn these tabs ("Pages": LB / RB are the menu's Tabs) and B is the menu's; the
            // menu's one hint row says them (no row of our own)
            for h in &mut hints {
                if h.1 == "Tabs" {
                    *h = (vec![PadGlyph::LT, PadGlyph::RT], "Pages");
                }
            }
            hints.retain(|h| !matches!(h.1, "Close" | "Move" | "Select"));
            glass_sheet::set_embedded_hints(std::mem::take(&mut hints));
        }
        let hints: Vec<(&[PadGlyph], &str)> = hints.iter().map(|(g, t)| (g.as_slice(), *t)).collect();
        let rows = if c.w >= c.h { 1 } else { 2 };
        let hints_h = if sheet.pad_mode && self.embed.is_none() { glass_sheet::hint_bar_h(ui, c.w, &hints, rows) } else { 0.0 };
        let bottom = sheet.foot.y + sheet.foot.h - if hints_h > 0.0 { hints_h + 8.0 } else { 0.0 };
        let body = Rect::new(c.x, c.y + touch + glass_sheet::GAP, c.w, bottom - (c.y + touch + glass_sheet::GAP));
        if hints_h > 0.0 {
            let bar = Rect::new(c.x, bottom + 8.0, c.w, hints_h);
            glass::rule(ui, bar.x + 4.0, bar.y - 5.0, bar.w - 8.0);
            glass_sheet::hint_bar(ui, bar, &hints, rows);
        }
        match self.tab {
            Tab::Achievements => self.achievements(ui, ctx, body, touch),
            Tab::Bestiary => self.bestiary(ui, ctx, body, touch),
            Tab::Cards => self.card_album(ui, ctx, body, touch),
            Tab::Items => self.items(ui, ctx, body, touch),
            Tab::Stats => self.stats(ui, ctx, body),
        }
        self.take_action();
        if sheet.close(ui, CLOSE_ID) {
            self.open = false;
        }
    }

    // ---- Achievements --------------------------------------------------------------------------------------------

    /// sx: the two sets over the categories: PlayRO's own and the classic (rAthena's stock) ones; the y under them
    fn achievement_sets(&mut self, ui: &mut UiFrame, body: Rect, left_w: f32, touch: f32, summary: &str) -> f32 {
        let chip_h = (touch * 0.8).floor();
        let w = ((left_w - 8.0) / 2.0).floor();
        // fx3 (rv3 T16): "Classic achievements" where the chip has room, else "Classic"
        let classic = if glass::measure_bold(ui, "Classic achievements", 1.0) + 28.0 <= w { "Classic achievements" } else { "Classic" };
        for (k, label) in ["PlayRO goals", classic].iter().enumerate() {
            let r = Rect::new(body.x + k as f32 * (w + 8.0), body.y, w, chip_h);
            let on = self.classic == (k == 1);
            if glass::tab(ui, WidgetId(SET_BASE + k as u32), r, label, on) && !on {
                self.classic = k == 1;
                self.offset[0] = 0;
            }
        }
        let y = body.y + chip_h + 6.0;
        let s = glass::fit(ui, summary, left_w, 0.9);
        glass::text(ui, body.x + 4.0, glass::baseline(ui, y, 0.9), &s, glass::INK_SOFT, 0.9);
        y + glass::line(ui, 0.9) + 8.0
    }

    fn achievements(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect, touch: f32) {
        if self.classic {
            self.classic_achievements(ui, ctx, body, touch);
            return;
        }
        let Some(db) = AchievementDb::get() else {
            glass_sheet::empty(ui, body, "Reading the achievements…");
            return;
        };
        let goal_ctx = self.goal_context(ctx);
        let left_w = (body.w * 0.3).min(300.0).floor();
        // the summary over the categories (sx: under the two sets)
        let total = db.list.len();
        let done = db.list.iter().filter(|a| self.journal.is_done(a.id)).count();
        let summary = format!("{done} / {total} done · {} points · Lv {}", self.journal.score, self.journal.level.max(1));
        let top = self.achievement_sets(ui, body, left_w, touch, &summary);
        // the categories
        let cats = Category::ALL;
        let rects = category_rects(ui, cats.len(), body, top, left_w, touch);
        for (i, cat) in cats.iter().enumerate() {
            let r = rects[i];
            let resp = ui.interact(WidgetId(CAT_BASE + i as u32), category_hit(r));
            glass::row(ui, r, self.category == i);
            let n = db.in_category(*cat).count();
            let d = db.in_category(*cat).filter(|a| self.journal.is_done(a.id)).count();
            let b = glass::baseline_in(ui, r, 1.0);
            glass::text_bold(ui, r.x + 12.0, b, cat.label(), glass::INK, 1.0);
            let count = format!("{d} / {n}");
            glass::text_right(ui, r.x + r.w - 12.0, b, &count, if d == n && n > 0 { glass::GOOD } else { glass::INK_SOFT }, 1.0);
            if resp.clicked() && self.category != i {
                self.category = i;
                self.offset[0] = 0;
            }
        }
        // the category's achievements
        let cat = cats[self.category.min(cats.len() - 1)];
        let list: Vec<_> = db.in_category(cat).collect();
        let area = Rect::new(body.x + left_w + glass_sheet::GAP, body.y, body.w - left_w - glass_sheet::GAP, body.h);
        glass::face(ui, area, 16.0);
        let inner = glass::inset(area, 10.0);
        let card_h = (glass::line(ui, 1.0) * 2.0 + 22.0).ceil();
        let gap = 6.0;
        let fit = (((inner.h + gap) / (card_h + gap)).floor() as usize).max(1);
        let gutter = glass::list_gutter(ui);
        self.offset[0] = glass::text_scroll(ui, LIST_SCROLL, inner, gutter, (self.offset[0], fit, list.len()));
        let w = if list.len() > fit { inner.w - gutter - 8.0 } else { inner.w };
        for (slot, a) in list.iter().skip(self.offset[0]).take(fit).enumerate() {
            let r = Rect::new(inner.x, inner.y + slot as f32 * (card_h + gap), w, card_h);
            let state = self.journal.achievements.get(&a.id);
            let is_done = state.is_some_and(|s| s.completed);
            glass::row(ui, r, false);
            // the medal: gold when done
            let m = Rect::new(r.x + 10.0, r.y + (r.h - 22.0) / 2.0, 22.0, 22.0);
            if is_done {
                glass::coin(ui, m);
            } else {
                glass::push(ui, glass::rounded(m, 11.0, glass::rgba(70, 92, 128, 0.22)));
            }
            let tx = m.x + m.w + 12.0;
            let right = r.x + r.w - 12.0;
            let lh1 = glass::line(ui, 1.0);
            let y1 = r.y + 8.0;
            // what is on the right: the day done, or the progress
            let mut right_w = 0.0;
            if let Some(s) = state.filter(|s| s.completed) {
                let day = if s.completed_at > 0 { format_day(s.completed_at as u64) } else { "Done".into() };
                right_w = glass::measure(ui, &day, 1.0) + 12.0;
                glass::text_right(ui, right, glass::baseline(ui, y1, 1.0), &day, glass::GOOD, 1.0);
            } else if let Some((stat, want)) = &a.goal
                && let Some(have) = self.journal.goal_value(stat, &goal_ctx)
            {
                let label = format!("{} / {}", short(have.min(*want)), short(*want));
                let bw = 120.0_f32.min(r.w * 0.25);
                right_w = bw + 12.0;
                glass::text_right(ui, right, glass::baseline(ui, y1, 0.9), &label, glass::INK_SOFT, 0.9);
                let bar = Rect::new(right - bw, y1 + lh1 + 6.0, bw, 6.0);
                glass::bar(ui, bar, have as f32 / (*want).max(1) as f32, glass::BLUE_TOP, glass::BLUE_BOTTOM);
            }
            let name = glass::fit_bold(ui, &a.name, right - right_w - tx, 1.0);
            glass::text_bold(ui, tx, glass::baseline(ui, y1, 1.0), &name, if is_done { glass::INK } else { glass::INK_SOFT }, 1.0);
            // ta: a step or two smaller before it is cut (upright "Defeat your first m…")
            let room = right - right_w - tx;
            let k = [0.9, 0.8, 0.72].into_iter().find(|&k| glass::measure(ui, &a.desc, k) <= room).unwrap_or(0.72);
            let desc = glass::fit(ui, &a.desc, room, k);
            glass::text(ui, tx, glass::baseline(ui, y1 + lh1 + 2.0, k), &desc, glass::INK_SOFT, k);
        }
    }

    // ---- Classic achievements (sx) ---------------------------------------------------------------------------------

    /// rAthena's own achievements: "To claim" and five groups on the left; the group's on the right, each with what it
    /// wants, its progress, its reward and Claim once done. Found-only as the Bestiary: those the server lists (started
    /// or done); "Show unfound" adds the rest as "???" (named with Spoilers on)
    fn classic_achievements(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect, touch: f32) {
        let Some(db) = StockDb::get() else {
            glass_sheet::empty(ui, body, "Reading the achievements…");
            return;
        };
        let left_w = (body.w * 0.3).min(300.0).floor();
        let j = &self.journal;
        let claimable = |a: &StockDef| a.has_reward() && j.unclaimed(a.id);
        let n_claim = db.list.iter().filter(|a| claimable(a)).count();
        let done = db.list.iter().filter(|a| j.is_done(a.id)).count();
        let summary = format!("{n_claim} to claim · {done} / {} done", db.list.len());
        let top = self.achievement_sets(ui, body, left_w, touch, &summary);
        // the categories: To claim, then the five groups
        let n = 1 + StockKind::ALL.len();
        let rects = category_rects(ui, n, body, top, left_w, touch);
        for i in 0..n {
            let r = rects[i];
            let resp = ui.interact(WidgetId(CAT_BASE + i as u32), category_hit(r));
            glass::row(ui, r, self.classic_cat == i);
            let b = glass::baseline_in(ui, r, 1.0);
            let (label, count, good) = if i == 0 {
                ("To claim", n_claim.to_string(), n_claim > 0)
            } else {
                let kind = StockKind::ALL[i - 1];
                let all = db.of_kind(kind).count();
                let d = db.of_kind(kind).filter(|a| self.journal.is_done(a.id)).count();
                (kind.label(), format!("{d} / {all}"), d == all && all > 0)
            };
            glass::text_bold(ui, r.x + 12.0, b, label, glass::INK, 1.0);
            glass::text_right(ui, r.x + r.w - 12.0, b, &count, if good { glass::GOOD } else { glass::INK_SOFT }, 1.0);
            if resp.clicked() && self.classic_cat != i {
                self.classic_cat = i;
                self.offset[0] = 0;
            }
        }
        // the category's achievements, those to claim first
        let area = Rect::new(body.x + left_w + glass_sheet::GAP, body.y, body.w - left_w - glass_sheet::GAP, body.h);
        glass::face(ui, area, 16.0);
        let mut inner = glass::inset(area, 10.0);
        if self.classic_cat > 0 {
            // found-only, as the Bestiary
            let chip_h = (touch * 0.8).floor();
            let mut x = inner.x;
            for (id, label, on) in [(UNFOUND_ID, "Show unfound", self.classic_unfound), (SPOILERS_ID, "Spoilers", self.spoilers)] {
                let w = (glass::measure_bold(ui, label, 0.9) + 36.0).ceil();
                if glass::tab(ui, id, Rect::new(x, inner.y, w, chip_h), label, on) {
                    if id == UNFOUND_ID {
                        self.classic_unfound = !self.classic_unfound;
                        self.offset[0] = 0;
                    } else {
                        self.spoilers = !self.spoilers;
                        self.events.push(GameEvent::JournalSpoilers { on: self.spoilers });
                    }
                }
                x += w + 8.0;
            }
            inner.y += chip_h + 8.0;
            inner.h -= chip_h + 8.0;
        }
        let list = classic_rows(db, &self.journal, self.classic_cat, self.classic_unfound);
        if list.is_empty() {
            let note = match self.classic_cat {
                0 => "Nothing to claim. Done achievements with a reward wait here.",
                _ if self.classic_unfound => "None here.",
                _ => "None found yet. Show unfound lists the rest.",
            };
            glass_sheet::empty(ui, inner, note);
            return;
        }
        // narrow (upright): the name and its words take the card's width; Claim, the day or the progress a row under them
        let lh1 = glass::line(ui, 1.0);
        let narrow = inner.w < 560.0;
        let foot_h = (touch * 0.8).floor();
        let card_h = if narrow { (lh1 * 2.0 + 18.0 + foot_h + 6.0).ceil() } else { (lh1 * 2.0 + 22.0).ceil().max(touch) };
        let gap = 6.0;
        let fit = (((inner.h + gap) / (card_h + gap)).floor() as usize).max(1);
        let gutter = glass::list_gutter(ui);
        self.offset[0] = glass::text_scroll(ui, LIST_SCROLL, inner, gutter, (self.offset[0], fit, list.len()));
        let w = if list.len() > fit { inner.w - gutter - 8.0 } else { inner.w };
        let mobs = nostalre_game::journal::mobs::MobDb::get();
        let mob_name = |aegis: &str| mobs.and_then(|m| m.by_aegis(aegis)).map(|m| m.name.clone());
        let rows: Vec<StockDef> = list.iter().skip(self.offset[0]).take(fit).map(|a| (*a).clone()).collect();
        for (slot, a) in rows.iter().enumerate() {
            let r = Rect::new(inner.x, inner.y + slot as f32 * (card_h + gap), w, card_h);
            let state = self.journal.achievements.get(&a.id).copied();
            let found = state.is_some();
            let shown = found || self.spoilers;
            let is_done = state.is_some_and(|s| s.completed);
            glass::row(ui, r, false);
            let text_h = 2.0 * lh1 + 2.0;
            let y1 = if narrow { r.y + 9.0 } else { r.y + (r.h - text_h) / 2.0 };
            let m = Rect::new(r.x + 10.0, y1 + (text_h - 22.0) / 2.0, 22.0, 22.0);
            if is_done {
                glass::coin(ui, m);
            } else {
                glass::push(ui, glass::rounded(m, 11.0, glass::rgba(70, 92, 128, 0.22)));
            }
            let tx = m.x + m.w + 12.0;
            let right = r.x + r.w - 12.0;
            // where the right part goes: beside the text, or (narrow) the row under it
            let (band_y, band_h) = if narrow { (y1 + text_h + 4.0, foot_h) } else { (r.y + 4.0, r.h - 8.0) };
            let ty = if narrow { band_y + (band_h - lh1) / 2.0 } else { y1 };
            // the right: Claim, the day it was done / claimed, or the progress
            let mut right_w = 0.0;
            match state {
                Some(s) if s.completed && !s.rewarded && a.has_reward() => {
                    let claiming = self.journal.claiming.contains(&a.id);
                    let label = if claiming { "Claiming…" } else { "Claim" };
                    let bw = (glass::measure_bold(ui, label, 1.0) + 40.0).ceil().max(110.0);
                    let bh = (touch * 0.85).floor().min(band_h);
                    let br = Rect::new(right - bw + 6.0, band_y + (band_h - bh) / 2.0, bw, bh);
                    if glass::button_enabled(ui, WidgetId(ROW_BASE + slot as u32), br, label, glass::Kind::Primary, !claiming) {
                        self.events.push(GameEvent::RequestClaimAchievement { achievement_id: a.id });
                    }
                    right_w = bw + 6.0;
                }
                Some(s) if s.completed => {
                    let day = if s.completed_at > 0 { format_day(s.completed_at as u64) } else { "Done".into() };
                    let word = if s.rewarded { format!("Claimed · {day}") } else { day };
                    right_w = glass::measure(ui, &word, 0.9) + 12.0;
                    glass::text_right(ui, right, glass::baseline(ui, ty, 0.9), &word, glass::GOOD, 0.9);
                }
                Some(s) => {
                    if let Some((have, want)) = a.progress(&s.objectives) {
                        let label = format!("{} / {}", short(have), short(want));
                        let bw = if narrow { (r.w * 0.5).floor() } else { 120.0_f32.min(r.w * 0.25) };
                        right_w = bw + 12.0;
                        if narrow {
                            glass::text(ui, tx, glass::baseline(ui, ty, 0.9), &label, glass::INK_SOFT, 0.9);
                            let bar = Rect::new(right - bw, ty + lh1 / 2.0 - 3.0, bw, 6.0);
                            glass::bar(ui, bar, have as f32 / want.max(1) as f32, glass::BLUE_TOP, glass::BLUE_BOTTOM);
                        } else {
                            glass::text_right(ui, right, glass::baseline(ui, y1, 0.9), &label, glass::INK_SOFT, 0.9);
                            let bar = Rect::new(right - bw, y1 + lh1 + 6.0, bw, 6.0);
                            glass::bar(ui, bar, have as f32 / want.max(1) as f32, glass::BLUE_TOP, glass::BLUE_BOTTOM);
                        }
                    }
                }
                None => {}
            }
            let text_w = if narrow { right - tx } else { right - right_w - tx };
            let name = if shown { a.name.clone() } else { "???".to_string() };
            let name = glass::fit_bold(ui, &name, text_w, 1.0);
            glass::text_bold(ui, tx, glass::baseline(ui, y1, 1.0), &name, if is_done { glass::INK } else { glass::INK_SOFT }, 1.0);
            let mut desc = if shown { a.describe(&mob_name) } else { format!("{} · not found yet", a.kind().label()) };
            if shown && a.has_reward() {
                desc = format!("{desc} · {}", self.reward_words(ctx, a));
            }
            let desc = glass::fit(ui, &desc, text_w, 0.9);
            glass::text(ui, tx, glass::baseline(ui, y1 + lh1 + 2.0, 0.9), &desc, glass::INK_SOFT, 0.9);
        }
    }

    /// A classic reward in short words: "Shabby Purse", "Old Violet Box ×2", "Blessing buff", "Title: Poring is Love"
    fn reward_words(&mut self, ctx: &BuildCtx, a: &StockDef) -> String {
        let mut parts = Vec::new();
        if let Some((aegis, n)) = &a.reward.item {
            let name = self.item_id_of(aegis).map_or_else(|| aegis.replace('_', " "), |id| item_name(ctx.data, id));
            parts.push(if *n > 1 { format!("{name} ×{n}") } else { name });
        }
        if let Some(s) = &a.reward.script {
            parts.push(script_label(s));
        }
        if a.reward.title != 0 {
            let t = ctx.data.titles.name(a.reward.title);
            parts.push(format!("Title: {}", if t.is_empty() { a.name.as_str() } else { t }));
        }
        parts.join(" · ")
    }

    // ---- Bestiary ------------------------------------------------------------------------------------------------

    /// jx: whether a monster may be shown whole (met, or the Spoilers switch)
    fn mob_shown(&self, id: u32) -> bool {
        self.spoilers || self.journal.met(id)
    }

    fn bestiary(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect, touch: f32) {
        let Some(db) = MobDb::get() else {
            glass_sheet::empty(ui, body, "Reading the monster book…");
            return;
        };
        // d60n: the sort chip tapped last frame: the new order from the list's top, its first row picked (the old
        // pick kept in sight jumped to the list's end)
        if std::mem::take(&mut self.sort_tapped) {
            self.mob_sort = self.mob_sort.next();
            self.offset[1] = 0;
            self.pick[0] = None;
        }
        // every monster of the world (spawned, or met: a summoned one); "???" unless met or spoilers
        let mut world: Vec<&MobEntry> = db.spawnable().chain(self.journal.bestiary.keys().filter_map(|id| db.mob(*id))).collect();
        world.sort_by_key(|m| m.id);
        world.dedup_by_key(|m| m.id);
        // d60n: the order the sort chip picked (level, name, id; up or down)
        let sort = self.mob_sort;
        world.sort_by(|a, b| sort.order(a, b));
        let met = world.iter().filter(|m| self.journal.met(m.id)).count();
        let query = self.search[0].text.trim().to_lowercase();
        let picked = self.pick[0];
        let list: Vec<&MobEntry> = world
            .iter()
            .copied()
            .filter(|m| listed(self.journal.met(m.id), self.show_unfound[0], picked == Some(m.id), self.mob_shown(m.id), &m.name, &query))
            .collect();
        let defeated = self.journal.kinds_defeated();
        let left_w = (body.w * 0.4).min(400.0).floor();
        let summary = format!("{} / {} met · {defeated} defeated", thousands(met as u64), thousands(world.len() as u64));
        let head = self.list_head(ui, body, left_w, touch, Some(0), &summary, Some(self.mob_sort.label()));
        let area = Rect::new(body.x, head, left_w, body.y + body.h - head);
        if self.pick[0].is_none_or(|p| !list.iter().any(|m| m.id == p)) {
            self.pick[0] = list.first().map(|m| m.id);
        }
        {
            let mob_ids: Vec<u32> = list.iter().map(|m| m.id).collect();
            let rh = touch.max(48.0);
            let mut picked = self.pick[0];
            let mut off = self.offset[1];
            self.step_id_list(ui, &mob_ids, &mut picked, &mut off, area, rh);
            self.pick[0] = picked;
            self.offset[1] = off;
        }
        let mut offset = self.offset[1];
        let rh = touch.max(44.0);
        // ju: the pick kept in sight when it changes (a link followed lands on a row that shows)
        let keep = pick_at(list.iter().map(|m| m.id), self.pick[0]);
        jump_to(self.focus_pick, keep, &mut offset);
        let rows = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, rh, &mut offset, list.len(), keep);
        self.offset[1] = offset;
        self.focus_row(keep, offset);
        for (i, r, tapped, _, _) in rows {
            let m = list[i];
            let known = self.journal.met(m.id);
            let shown = self.mob_shown(m.id);
            glass::row(ui, r, self.pick[0] == Some(m.id));
            let b = glass::baseline_in(ui, r, 1.0);
            let nx = r.x + 74.0;
            if shown {
                let lv = format!("Lv {}", m.level);
                glass::text(ui, r.x + 12.0, b, &lv, glass::INK_SOFT, 0.9);
                let kills = self.journal.defeated(m.id);
                let count = if kills > 0 { format!("×{kills}") } else { String::new() };
                let name = glass::fit_bold(ui, &m.name, r.x + r.w - 12.0 - glass::measure(ui, &count, 0.9) - 8.0 - nx, 1.0);
                glass::text_bold(ui, nx, b, &name, if known { glass::INK } else { glass::INK_FAINT }, 1.0);
                if m.mvp {
                    // a gold dot for an MVP
                    glass::push(ui, glass::rounded(Rect::new(nx - 12.0, r.y + r.h / 2.0 - 3.0, 6.0, 6.0), 3.0, glass::GOLD));
                }
                if !count.is_empty() {
                    glass::text_right(ui, r.x + r.w - 12.0, b, &count, glass::GOOD, 0.9);
                }
            } else {
                // jx: a slot, nothing more: no name, level or sprite
                glass::text_bold(ui, r.x + 12.0, b, "???", glass::INK_FAINT, 1.0);
            }
            if tapped {
                self.pick[0] = Some(m.id);
            }
        }
        if list.is_empty() {
            let note = if !query.is_empty() { "No match" } else { "No monsters met yet" };
            glass_sheet::empty(ui, area, note);
        }
        // the picked monster
        let pane = Rect::new(body.x + left_w + glass_sheet::GAP, body.y, body.w - left_w - glass_sheet::GAP, body.h);
        glass::face(ui, pane, 16.0);
        // ux: the first row's monster until one is picked (the pane was empty)
        if self.pick[0].is_none() {
            self.pick[0] = list.first().map(|m| m.id);
        }
        let Some(m) = self.pick[0].and_then(|id| db.mob(id)) else { return };
        let known = self.journal.met(m.id);
        let shown = self.mob_shown(m.id);
        let ip = 14.0;
        let pic = Rect::new(pane.x + ip, pane.y + ip, 120.0_f32.min(pane.w * 0.3).floor(), 120.0_f32.min(pane.h * 0.4).floor());
        glass::push(ui, glass::rounded(pic, 12.0, glass::rgba(214, 233, 252, 0.6)));
        if shown {
            self.sprite = Some(SpriteSlot { mob: m.id as u16, rect: glass::inset(pic, 6.0), silhouette: false, insert_index: ui.draw_calls.len() });
        } else {
            glass::text_centered(ui, pic.x + pic.w / 2.0, glass::baseline_in(ui, pic, glass::TITLE), "?", glass::INK_FAINT, glass::TITLE);
        }
        let tx = pic.x + pic.w + 14.0;
        let tw = pane.x + pane.w - ip - tx;
        let mut y = pic.y;
        let title = if shown { m.name.clone() } else { "???".to_string() };
        glass::text_bold(ui, tx, glass::baseline(ui, y, glass::TITLE), &glass::fit_bold(ui, &title, tw, glass::TITLE), glass::INK, glass::TITLE);
        y += glass::line(ui, glass::TITLE) + 2.0;
        if shown {
            let mut sub = format!("Lv {}", m.level);
            if m.mvp {
                sub.push_str(" · MVP");
            } else if m.is_boss() {
                sub.push_str(" · Boss");
            }
            glass::text(ui, tx, glass::baseline(ui, y, 1.0), &sub, glass::INK_SOFT, 1.0);
            y += glass::line(ui, 1.0) + 2.0;
        }
        let kills = self.journal.defeated(m.id);
        let k = if known { format!("Defeated: {kills}") } else { "Not met yet".to_string() };
        glass::text_bold(ui, tx, glass::baseline(ui, y, 1.0), &k, if kills > 0 { glass::GOOD } else { glass::INK_SOFT }, 1.0);
        // the details, scrolling under the picture
        let lines = if shown { self.mob_lines(ctx, m, db) } else { unknown_mob_lines(ctx, m) };
        let area = Rect::new(pane.x + ip, pic.y + pic.h + 10.0, pane.w - 2.0 * ip, pane.y + pane.h - ip - (pic.y + pic.h + 10.0));
        self.detail(ui, ctx.data, Tab::Bestiary, m.id, area, &lines, touch);
    }

    fn item_id_of(&mut self, aegis: &str) -> Option<u32> {
        if self.item_ids.is_none()
            && let Some(db) = ItemDb::get()
        {
            self.item_ids = Some(db.all().map(|e| (e.aegis.clone(), e.id)).collect());
        }
        self.item_ids.as_ref().and_then(|m| m.get(aegis).copied())
    }

    /// jx: whether an item may be named (found: kept by the Journal, held now, a card collected; or spoilers)
    fn item_shown(&self, ctx: &BuildCtx, id: u32) -> bool {
        self.spoilers || self.journal.items.contains(&id) || self.journal.cards.contains(&id) || held(ctx, id) > 0 || self.journal.storage_items.contains_key(&id)
    }

    /// jx: a monster's rates wanted from the server (once a session; only when it answers)
    fn want_rates(&mut self, mob: u32) {
        if self.drops_server && !self.journal.drops.knows(mob) && self.rates_asked.insert(mob) {
            self.rates_wanted.push(mob);
        }
    }

    fn mob_lines(&mut self, ctx: &BuildCtx, m: &MobEntry, db: &MobDb) -> Vec<Line> {
        let mut l = vec![
            Line::Pair("HP".into(), thousands(m.hp)),
            Line::Pair("Element".into(), format!("{} {}", m.element, m.element_level)),
            Line::Pair("Race · Size".into(), format!("{} · {}", m.race, m.size)),
            Line::Pair("ATK".into(), format!("{} ~ {}", m.attack, m.attack.max(m.attack2))),
            Line::Pair("DEF · MDEF".into(), format!("{} · {}", m.defense, m.magic_defense)),
            Line::Pair("Base · Job EXP".into(), format!("{} · {}", thousands(m.base_exp), thousands(m.job_exp))),
            Line::Pair(
                "STR AGI VIT INT DEX LUK".into(),
                m.stats.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" "),
            ),
            Line::Gap,
            Line::Head("Drops".into()),
        ];
        // jx: each drop at the chance rAthena rolls for you (the server's rate when it said, the level gap); an item
        // not found yet "???"
        self.want_rates(m.id);
        let items = ItemDb::get();
        let mut drops: Vec<(String, u32, bool)> = m.drops.iter().map(|(i, r)| (i.clone(), *r, false)).collect();
        drops.extend(m.mvp_drops.iter().map(|(i, r)| (i.clone(), *r, true)));
        if drops.is_empty() {
            l.push(Line::Soft("Nothing.".into()));
        }
        let gap = m.level as i32 - ctx.character.base_level as i32;
        let (mut from_db, mut penalised) = (false, false);
        for (aegis, base, mvp) in drops {
            let id = self.item_id_of(&aegis);
            let server = id.and_then(|id| self.journal.drops.rate(m.id, id));
            let c = chance(base, server, mvp, self.journal.drops.mvp, gap, m.fixed_drop, Penalty::get());
            from_db |= !c.server;
            penalised |= c.penalty != 100;
            let shown = id.is_some_and(|id| self.item_shown(ctx, id));
            let name = {
                let name = id.map(|id| ctx.data.item_name_for(id, true)).filter(|n| !n.is_empty() && !n.starts_with("Unknown") && !n.starts_with("Item #"));
                name.or_else(|| items.and_then(|d| id.and_then(|id| d.item(id))).map(|e| e.name.clone())).unwrap_or_else(|| aegis.replace('_', " "))
            };
            let value = format!("{}{}", format_rate(c.rate), if c.server { "" } else { "*" });
            l.push(drop_line(id, shown, &name, mvp, value));
        }
        rate_notes(&mut l, ctx.character.base_level as u32, from_db, penalised, self.drops_server);
        l.push(Line::Gap);
        l.push(Line::Head("Found in".into()));
        let maps = spawn_maps(m.id, db);
        if maps.is_empty() {
            l.push(Line::Soft("Summoned, or not in this world.".into()));
        }
        for (map, n) in maps.iter().take(12) {
            let label = format!("{} ({map}) ×{n}", crate::hud::place_name(ctx.data, map));
            l.push(Line::Route { map: map.clone(), label });
        }
        if maps.len() > 12 {
            l.push(Line::Soft(format!("and {} more maps", maps.len() - 12)));
        }
        l
    }

    /// jx: "Where does it drop?": the monsters that drop `aegis` (item `id`), the likeliest first at the chance for
    /// you, each with its spawn maps and Route here; one not met (and no spoilers) "??? · Lv N · spawns near <town>"
    fn dropper_lines(&mut self, ctx: &BuildCtx, aegis: &str, id: u32) -> Vec<Line> {
        let mut l = Vec::new();
        let Some(db) = MobDb::get() else {
            l.push(Line::Soft("Reading the monster book…".into()));
            return l;
        };
        let journal = &self.journal;
        let lines = db.drop_lines(aegis, &|mob| journal.met(mob));
        if lines.is_empty() {
            l.push(Line::Soft("No monster in this world drops it.".into()));
            return l;
        }
        let level = ctx.character.base_level as i32;
        let mut rows: Vec<(&MobEntry, bool, nostalre_game::journal::drops::Chance)> = lines
            .iter()
            .map(|(m, base, mvp)| {
                let server = self.journal.drops.rate(m.id, id);
                (*m, *mvp, chance(*base, server, *mvp, self.journal.drops.mvp, m.level as i32 - level, m.fixed_drop, Penalty::get()))
            })
            .collect();
        rows.sort_by(|a, b| b.2.rate.cmp(&a.2.rate).then(a.0.level.cmp(&b.0.level)).then(a.0.id.cmp(&b.0.id)));
        let (mut from_db, mut penalised) = (false, false);
        let total = rows.len();
        for (m, mvp, c) in rows.into_iter().take(MAX_DROPPERS) {
            self.want_rates(m.id);
            from_db |= !c.server;
            penalised |= c.penalty != 100;
            let value = format!("{}{}", format_rate(c.rate), if c.server { "" } else { "*" });
            let maps = spawn_maps(m.id, db);
            if self.mob_shown(m.id) {
                let label = format!("{} · Lv {}{}", m.name, m.level, if mvp { " · MVP reward" } else { "" });
                l.push(Line::Mob { label, value, lit: self.journal.met(m.id), link: Some(m.id) });
                for (map, n) in maps.iter().take(MAX_MAPS) {
                    let label = format!("{} ({map}) ×{n}", crate::hud::place_name(ctx.data, map));
                    l.push(Line::Route { map: map.clone(), label });
                }
                if maps.len() > MAX_MAPS {
                    l.push(Line::Soft(format!("and {} more maps", maps.len() - MAX_MAPS)));
                }
                if maps.is_empty() {
                    l.push(Line::Soft("Summoned, or an event's.".into()));
                }
            } else {
                let near = maps
                    .first()
                    .and_then(|(map, _)| nostalre_game::world_atlas::atlas().nearest_town(map))
                    .map(|t| format!(" · near {}", short_place(crate::hud::place_name(ctx.data, t))))
                    .unwrap_or_default();
                l.push(Line::Mob { label: format!("??? · Lv {}{near}", m.level), value, lit: false, link: None });
            }
        }
        if total > MAX_DROPPERS {
            l.push(Line::Soft(format!("and {} more, rarer", total - MAX_DROPPERS)));
        }
        rate_notes(&mut l, level as u32, from_db, penalised, self.drops_server);
        l
    }

    // ---- Cards ---------------------------------------------------------------------------------------------------

    /// The card album's index once the item and monster databases are read
    fn card_index(&mut self) -> Option<&CardIndex> {
        if self.cards.is_none() {
            let (items, mobs) = (ItemDb::get()?, MobDb::get()?);
            let dropped = mobs.dropped_items();
            let mut by_aegis = HashMap::new();
            let mut cards: Vec<CardInfo> = Vec::new();
            for e in items.all() {
                if e.kind != "Card" {
                    continue;
                }
                by_aegis.insert(e.aegis.clone(), e.id);
                if dropped.contains(e.aegis.as_str()) || self.journal.cards.contains(&e.id) {
                    cards.push(CardInfo { id: e.id, aegis: e.aegis.clone(), name: e.name.clone() });
                }
            }
            cards.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
            let sets = Combos::get()
                .map(|c| {
                    c.card_sets(|p| by_aegis.contains_key(p))
                        .map(|s| (s.pieces.iter().filter_map(|p| by_aegis.get(p).copied()).collect(), describe_bonus(&s.script, &nostalre_game::bonus_text::DbNames)))
                        .collect()
                })
                .unwrap_or_default();
            self.cards = Some(CardIndex { cards, sets });
        }
        self.cards.as_ref()
    }

    /// Card sets whose every card is in the album (None until the databases are read)
    pub fn complete_sets(&mut self) -> Option<usize> {
        let cards = self.journal.cards.clone();
        let index = self.card_index()?;
        Some(index.sets.iter().filter(|(p, _)| !p.is_empty() && p.iter().all(|id| cards.contains(id))).count())
    }

    /// Cards in the bag (in equipment's slots too), the cart and the storage as last seen: id → how many
    fn owned_cards(&self, ctx: &BuildCtx) -> BTreeMap<u32, u32> {
        let mut out = BTreeMap::new();
        let c = &*ctx.character;
        for item in c.inventory.all_items().iter().chain(c.cart.all_items()) {
            if item.item_type == ItemType::Card {
                *out.entry(item.item_id).or_insert(0) += item.count.max(0) as u32;
            }
            for &s in &item.slot {
                if s > 0 && ItemDb::get().and_then(|d| d.item(s)).is_some_and(|e| e.kind == "Card") {
                    *out.entry(s).or_insert(0) += 1;
                }
            }
        }
        for (&id, &n) in &self.journal.storage_cards {
            *out.entry(id).or_insert(0) += n;
        }
        out
    }

    fn step_id_list(
        &self,
        ui: &UiFrame,
        ids: &[u32],
        picked: &mut Option<u32>,
        offset: &mut usize,
        area: Rect,
        row_h: f32,
    ) {
        if ids.is_empty() || ui.focused() == Some(SEARCH_ID) || !(ui.ctx.key_up || ui.ctx.key_down) {
            return;
        }
        let gap = 6.0;
        let vis = (((area.h + gap) / (row_h + gap)).floor() as usize).max(1);
        let cur = picked.and_then(|id| ids.iter().position(|&x| x == id)).unwrap_or(0);
        let next = if ui.ctx.key_down {
            (cur + 1).min(ids.len() - 1)
        } else {
            cur.saturating_sub(1)
        };
        *picked = Some(ids[next]);
        if next < *offset {
            *offset = next;
        } else if next >= *offset + vis {
            *offset = next + 1 - vis;
        }
    }

    fn card_album(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect, touch: f32) {
        let owned = self.owned_cards(ctx);
        if self.card_index().is_none() {
            glass_sheet::empty(ui, body, "Reading the card album…");
            return;
        }
        let index = self.cards.take().unwrap_or_default();
        let collected = &self.journal.cards.clone();
        let found = |id: u32| collected.contains(&id) || owned.contains_key(&id);
        let query = self.search[1].text.trim().to_lowercase();
        let data = ctx.data;
        let picked = self.pick[1];
        let list: Vec<&CardInfo> = index
            .cards
            .iter()
            .filter(|c| listed(found(c.id), self.show_unfound[1], picked == Some(c.id), self.spoilers || found(c.id), &card_name(data, c), &query))
            .collect();
        let sets_done = index.sets.iter().filter(|(p, _)| p.iter().all(|id| collected.contains(id))).count();
        let have = index.cards.iter().filter(|c| found(c.id)).count();
        let left_w = (body.w * 0.42).min(420.0).floor();
        let summary = format!("{} / {} cards · {sets_done} / {} sets", thousands(have as u64), thousands(index.cards.len() as u64), index.sets.len());
        let head = self.list_head(ui, body, left_w, touch, Some(1), &summary, None);
        let area = Rect::new(body.x, head, left_w, body.y + body.h - head);
        if self.pick[1].is_none_or(|p| !list.iter().any(|c| c.id == p)) {
            self.pick[1] = list.first().map(|c| c.id);
        }
        let mut offset = self.offset[2];
        let rh = touch.max(48.0);
        {
            let card_ids: Vec<u32> = list.iter().map(|c| c.id).collect();
            let mut picked = self.pick[1];
            self.step_id_list(ui, &card_ids, &mut picked, &mut offset, area, rh);
            self.pick[1] = picked;
        }
        let keep = pick_at(list.iter().map(|c| c.id), self.pick[1]);
        jump_to(self.focus_pick, keep, &mut offset);
        let rows = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, rh, &mut offset, list.len(), keep);
        self.offset[2] = offset;
        self.focus_row(keep, offset);
        for (i, r, tapped, _, _) in rows {
            let c = list[i];
            let lit = found(c.id);
            let shown = lit || self.spoilers;
            glass::row(ui, r, self.pick[1] == Some(c.id));
            let t = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            glass::tile(ui, t, false);
            if shown {
                let icon = data.item_icon_path(c.id);
                if let Some(p) = &icon {
                    self.want(p);
                }
                let s = (t.w * 0.75).floor();
                glass_sheet::icon(ui, glass::centred_in(t, s, s), icon, !lit);
            }
            let n = owned.get(&c.id).copied().unwrap_or(0);
            let count = if n > 0 { format!("×{n}") } else { String::new() };
            let tx = t.x + t.w + 10.0;
            let name = if shown { card_name(data, c) } else { "???".to_string() };
            let name = glass::fit_bold(ui, &name, r.x + r.w - 12.0 - glass::measure(ui, &count, 0.9) - 8.0 - tx, 1.0);
            let b = glass::baseline_in(ui, r, 1.0);
            glass::text_bold(ui, tx, b, &name, if lit { glass::INK } else { glass::INK_FAINT }, 1.0);
            if !count.is_empty() {
                glass::text_right(ui, r.x + r.w - 12.0, b, &count, glass::GOOD, 0.9);
            }
            if tapped {
                self.pick[1] = Some(c.id);
            }
        }
        if list.is_empty() {
            let note = if !query.is_empty() { "No card collected by that name." } else { "No cards yet. Monsters drop them, rarely." };
            glass_sheet::empty(ui, area, note);
        }
        // the picked card
        let pane = Rect::new(body.x + left_w + glass_sheet::GAP, body.y, body.w - left_w - glass_sheet::GAP, body.h);
        glass::face(ui, pane, 16.0);
        if let Some(c) = self.pick[1].and_then(|id| index.cards.iter().find(|c| c.id == id)) {
            let ip = 14.0;
            let lit = found(c.id);
            let shown = lit || self.spoilers;
            // the illustration (75×105 shown), else the icon large; jx: nothing of one not found (no spoilers)
            let pic = Rect::new(pane.x + ip, pane.y + ip, 90.0, 126.0);
            glass::push(ui, glass::rounded(glass::inset(pic, -2.0), 8.0, glass::GOLD_LIGHT));
            let ill = data.card_illustration.as_ref().and_then(|t| t.illustration_path(c.id)).filter(|_| shown);
            if let Some(p) = &ill {
                self.want(p);
            }
            match ill.filter(|p| crate::art::loaded(p) == Some(true)) {
                Some(p) => glass::image(ui, pic, TextureRef::Named(p.into()), if lit { glass::WHITE } else { [0.35, 0.38, 0.45, 0.8] }),
                None => {
                    glass::push(ui, glass::rounded(pic, 6.0, glass::rgba(246, 242, 232, 1.0)));
                    if shown {
                        glass_sheet::icon(ui, glass::centred_in(pic, 48.0, 48.0), data.item_icon_path(c.id), !lit);
                    } else {
                        glass::text_centered(ui, pic.x + pic.w / 2.0, glass::baseline_in(ui, pic, glass::TITLE), "?", glass::INK_FAINT, glass::TITLE);
                    }
                }
            }
            let tx = pic.x + pic.w + 14.0;
            let tw = pane.x + pane.w - ip - tx;
            let mut y = pic.y;
            let name = if shown { card_name(data, c) } else { "???".to_string() };
            for row in glass::wrap(ui, &name, tw, glass::TITLE).iter().take(2) {
                glass::text_bold(ui, tx, glass::baseline(ui, y, glass::TITLE), row, glass::INK, glass::TITLE);
                y += glass::line(ui, glass::TITLE);
            }
            let state = if collected.contains(&c.id) { "In your album" } else { "Not collected yet" };
            glass::text_bold(ui, tx, glass::baseline(ui, y + 2.0, 1.0), state, if lit { glass::GOOD } else { glass::INK_SOFT }, 1.0);
            y += glass::line(ui, 1.0) + 4.0;
            let bag = count_in(ctx.character.inventory.all_items(), c.id);
            let cart = count_in(ctx.character.cart.all_items(), c.id);
            let storage = self.journal.storage_cards.get(&c.id).copied().unwrap_or(0);
            let where_ = format!("Bag {bag} · Cart {cart} · Storage {storage}");
            glass::text(ui, tx, glass::baseline(ui, y, 0.9), &glass::fit(ui, &where_, tw, 0.9), glass::INK_SOFT, 0.9);
            // who drops it (jx: the drop lookup), the description, the sets
            let mut lines = vec![Line::Head("Dropped by".into())];
            lines.extend(self.dropper_lines(ctx, &c.aegis, c.id));
            if shown {
                lines.push(Line::Gap);
                lines.push(Line::Head("Effect".into()));
                for d in crate::item_text::description_lines(data, c.id, true, ItemType::Card) {
                    let d = nostalre_ui::draw::strip_color_codes(&d);
                    if !d.trim().is_empty() {
                        lines.push(Line::Text(d));
                    }
                }
            }
            let sets: Vec<&(Vec<u32>, Vec<String>)> = index.sets.iter().filter(|(p, _)| p.contains(&c.id)).collect();
            if shown && !sets.is_empty() {
                lines.push(Line::Gap);
                lines.push(Line::Head("Card sets".into()));
                for (pieces, bonus) in sets.iter().take(6) {
                    let done = pieces.iter().filter(|id| collected.contains(id)).count();
                    lines.push(Line::Pair("Set".into(), format!("{done} / {}", pieces.len())));
                    for &p in pieces {
                        let lit = collected.contains(&p);
                        let n = if lit || self.spoilers {
                            index.cards.iter().find(|x| x.id == p).map(|x| card_name(data, x)).unwrap_or_else(|| data.item_name_for(p, true))
                        } else {
                            "???".to_string()
                        };
                        let icon = (lit || self.spoilers).then_some(p);
                        lines.push(Line::Item { icon, name: n, value: if lit { "✓".into() } else { String::new() }, lit, link: None });
                    }
                    if !bonus.is_empty() {
                        lines.push(Line::Soft(format!("Bonus: {}", bonus.join(", "))));
                    }
                }
            }
            let area = Rect::new(pane.x + ip, pic.y + pic.h + 10.0, pane.w - 2.0 * ip, pane.y + pane.h - ip - (pic.y + pic.h + 10.0));
            self.detail(ui, data, Tab::Cards, c.id, area, &lines, touch);
        }
        self.cards = Some(index);
    }

    // ---- Items (jx) ----------------------------------------------------------------------------------------------

    /// ju: every item a monster of this world drops (by id), once the monster and item books are read
    fn item_world(&mut self) -> Option<&Vec<u32>> {
        if self.item_world.is_none() {
            let mobs = MobDb::get()?;
            ItemDb::get()?;
            let aegis: Vec<String> = mobs.dropped_items().into_iter().map(str::to_string).collect();
            let mut ids: Vec<u32> = aegis.iter().filter_map(|a| self.item_id_of(a)).collect();
            ids.sort_unstable();
            ids.dedup();
            self.item_world = Some(ids);
        }
        self.item_world.as_ref()
    }

    /// ju: after a link or a lookup, the controller's focus to the pick's row (`keep` its place, the list at
    /// `offset`, which `rows` has scrolled to show it)
    fn focus_row(&mut self, keep: Option<usize>, offset: usize) {
        if std::mem::take(&mut self.focus_pick)
            && let Some(k) = keep
            && k >= offset
            && k - offset < MAX_ROWS
        {
            self.pad_focus = Some(WidgetId(ROW_BASE + (k - offset) as u32));
        }
    }

    /// The items in the bag, the cart and the storage as last seen: id → how many
    fn held_items(&self, ctx: &BuildCtx) -> BTreeMap<u32, u32> {
        let mut out = BTreeMap::new();
        let c = &*ctx.character;
        for item in c.inventory.all_items().iter().chain(c.cart.all_items()) {
            if item.item_id > 0 {
                *out.entry(item.item_id).or_insert(0) += item.count.max(0) as u32;
            }
        }
        for (&id, &n) in &self.journal.storage_items {
            *out.entry(id).or_insert(0) += n;
        }
        out
    }

    fn items(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect, touch: f32) {
        let data = ctx.data;
        let held = self.held_items(ctx);
        let found: HashSet<u32> = self.journal.items.iter().chain(held.keys()).copied().collect();
        let query = self.search[2].text.trim().to_lowercase();
        let name_of = |id: u32| item_name(data, id);
        // ju: every item a monster of this world drops, for "Show unfound" (as the Bestiary's every monster spawned)
        let world = self.item_world().cloned().unwrap_or_default();
        let (spoilers, lookup, picked) = (self.spoilers, self.lookup, self.pick[2]);
        let list = item_rows(&found, &world, self.show_unfound[2], spoilers, lookup, picked, &query, name_of);
        let left_w = (body.w * 0.42).min(420.0).floor();
        let all = found.iter().chain(world.iter()).collect::<HashSet<_>>().len();
        let summary = if self.items_server || !self.journal.items.is_empty() {
            if world.is_empty() {
                format!("{} items found", thousands(found.len() as u64))
            } else {
                format!("{} / {} items found", thousands(found.len() as u64), thousands(all as u64))
            }
        } else {
            format!("{} items held (this server keeps no list)", thousands(found.len() as u64))
        };
        let head = self.list_head(ui, body, left_w, touch, Some(2), &summary, None);
        let area = Rect::new(body.x, head, left_w, body.y + body.h - head);
        if self.pick[2].is_none_or(|p| !list.iter().any(|(id, _)| *id == p)) {
            self.pick[2] = list.first().map(|(id, _)| *id);
        }
        let mut offset = self.offset[3];
        let rh = touch.max(48.0);
        {
            let item_ids: Vec<u32> = list.iter().map(|(id, _)| *id).collect();
            let mut picked = self.pick[2];
            self.step_id_list(ui, &item_ids, &mut picked, &mut offset, area, rh);
            self.pick[2] = picked;
        }
        let keep = pick_at(list.iter().map(|(id, _)| *id), self.pick[2]);
        jump_to(self.focus_pick, keep, &mut offset);
        let rows = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, rh, &mut offset, list.len(), keep);
        self.offset[3] = offset;
        self.focus_row(keep, offset);
        for (i, r, tapped, _, _) in rows {
            let (id, name) = &list[i];
            let lit = found.contains(id);
            let shown = item_nameable(lit, spoilers, lookup, *id);
            // ju: one not found (no spoilers) a slot, as an unmet monster: no name, no icon
            let name = if shown { name.as_str() } else { "???" };
            glass::row(ui, r, self.pick[2] == Some(*id));
            let t = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            glass::tile(ui, t, false);
            if shown {
                let icon = data.item_icon_path(*id);
                if let Some(p) = &icon {
                    self.want(p);
                }
                let s = (t.w * 0.75).floor();
                glass_sheet::icon(ui, glass::centred_in(t, s, s), icon, !lit);
            }
            let n = held.get(id).copied().unwrap_or(0);
            let count = if n > 0 { format!("×{}", thousands(n as u64)) } else { String::new() };
            let tx = t.x + t.w + 10.0;
            let name = glass::fit_bold(ui, name, r.x + r.w - 12.0 - glass::measure(ui, &count, 0.9) - 8.0 - tx, 1.0);
            let b = glass::baseline_in(ui, r, 1.0);
            glass::text_bold(ui, tx, b, &name, if lit { glass::INK } else if shown { glass::INK_SOFT } else { glass::INK_FAINT }, 1.0);
            if !count.is_empty() {
                glass::text_right(ui, r.x + r.w - 12.0, b, &count, glass::GOOD, 0.9);
            }
            if tapped {
                self.pick[2] = Some(*id);
            }
        }
        if list.is_empty() {
            let note = if !query.is_empty() { "No item found by that name." } else { "Nothing found yet." };
            glass_sheet::empty(ui, area, note);
        }
        // the picked item: where it drops first
        let pane = Rect::new(body.x + left_w + glass_sheet::GAP, body.y, body.w - left_w - glass_sheet::GAP, body.h);
        glass::face(ui, pane, 16.0);
        let Some(id) = self.pick[2] else { return };
        let ip = 14.0;
        let lit = found.contains(&id);
        let shown = item_nameable(lit, spoilers, lookup, id);
        let pic = Rect::new(pane.x + ip, pane.y + ip, 64.0, 64.0);
        glass::tile(ui, pic, false);
        if shown {
            let icon = data.item_icon_path(id);
            if let Some(p) = &icon {
                self.want(p);
            }
            glass_sheet::icon(ui, glass::centred_in(pic, 48.0, 48.0), icon, false);
        } else {
            glass::text_centered(ui, pic.x + pic.w / 2.0, glass::baseline_in(ui, pic, glass::TITLE), "?", glass::INK_FAINT, glass::TITLE);
        }
        let tx = pic.x + pic.w + 14.0;
        let tw = pane.x + pane.w - ip - tx;
        let mut y = pic.y;
        let name = if shown { name_of(id) } else { "???".to_string() };
        glass::text_bold(ui, tx, glass::baseline(ui, y, glass::TITLE), &glass::fit_bold(ui, &name, tw, glass::TITLE), glass::INK, glass::TITLE);
        y += glass::line(ui, glass::TITLE) + 2.0;
        // ux: only "Not found yet" (the list's own mark says found)
        if !lit {
            glass::text_bold(ui, tx, glass::baseline(ui, y, 1.0), "Not found yet", glass::INK_SOFT, 1.0);
            y += glass::line(ui, 1.0) + 2.0;
        }
        let c = &*ctx.character;
        let (bag, cart) = (count_in(c.inventory.all_items(), id), count_in(c.cart.all_items(), id));
        // the storage as last opened this session (left out before it was)
        let mut where_ = format!("Bag {bag}");
        if c.cart_design.is_some() || cart > 0 {
            where_.push_str(&format!(" · Cart {cart}"));
        }
        if !self.journal.storage_items.is_empty() {
            where_.push_str(&format!(" · Storage {}", self.journal.storage_items.get(&id).copied().unwrap_or(0)));
        }
        glass::text(ui, tx, glass::baseline(ui, y, 0.9), &glass::fit(ui, &where_, tw, 0.9), glass::INK_SOFT, 0.9);
        y += glass::line(ui, 0.9);
        let entry = ItemDb::get().and_then(|d| d.item(id));
        let mut lines = vec![Line::Head("Where it drops".into())];
        match entry {
            Some(e) => {
                let aegis = e.aegis.clone();
                lines.extend(self.dropper_lines(ctx, &aegis, id));
            }
            None => lines.push(Line::Soft("Reading the item book…".into())),
        }
        let kind = if entry.is_some_and(|e| e.kind == "Card") { ItemType::Card } else { ItemType::Etc };
        // ju: nothing of what one not found does (no spoilers); where it drops stays (its droppers "???" until met)
        let about: Vec<String> = if shown { crate::item_text::description_lines(data, id, true, kind) } else { Vec::new() }
            .into_iter()
            .map(|d| nostalre_ui::draw::strip_color_codes(&d))
            .filter(|d| !d.trim().is_empty())
            .collect();
        if !about.is_empty() {
            lines.push(Line::Gap);
            lines.push(Line::Head("About".into()));
            lines.extend(about.into_iter().map(Line::Text));
        }
        // ux: under the picture and the holdings line, whichever is lower ("Where it drops" overlapped it)
        let top = (pic.y + pic.h).max(y) + 10.0;
        let area = Rect::new(pane.x + ip, top, pane.w - 2.0 * ip, pane.y + pane.h - ip - top);
        self.detail(ui, data, Tab::Items, id, area, &lines, touch);
    }

    // ---- Stats ---------------------------------------------------------------------------------------------------

    fn stats(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, body: Rect) {
        let j = &self.journal;
        let s = j.stats;
        let goal_ctx = self.goal_context(ctx);
        let ach_total = AchievementDb::get().map(|d| d.list.len()).unwrap_or(0);
        let mut rows: Vec<(&str, String)> = vec![
            ("Time played", format_minutes(s.minutes)),
            ("Monsters defeated", thousands(s.kills)),
            ("Kinds defeated", j.kinds_defeated().to_string()),
            ("Monsters met", j.bestiary.len().to_string()),
            ("MVP kills", thousands(s.mvps)),
            ("MVPs beaten", goal_ctx.mvps_beaten.to_string()),
            ("Deaths", thousands(s.deaths)),
            ("Zeny earned", thousands(s.zeny_earned)),
            ("Maps visited", j.maps.len().to_string()),
            ("Cells walked", thousands(s.walk)),
            ("Cards collected", j.cards.len().to_string()),
            ("Items found", j.items.len().to_string()),
            ("Card sets complete", s.sets.to_string()),
            ("Achievements", format!("{} / {ach_total}", j.playro_done())),
            ("Achievement points", j.score.max(0).to_string()),
        ];
        if s.since > 0 {
            rows.push(("Journal since", format_day(s.since)));
        }
        glass::face(ui, body, 16.0);
        let inner = glass::inset(body, 18.0);
        let cols = if inner.w > 560.0 { 2 } else { 1 };
        let per = rows.len().div_ceil(cols);
        let col_w = ((inner.w - (cols as f32 - 1.0) * 36.0) / cols as f32).floor();
        let lh = (glass::line(ui, glass::BODY) + 10.0).min(inner.h / per as f32).floor();
        for (i, (label, value)) in rows.iter().enumerate() {
            let (col, row) = (i / per, i % per);
            let x = inner.x + col as f32 * (col_w + 36.0);
            let y = inner.y + row as f32 * lh;
            glass_sheet::stat(ui, x, x + col_w, y, label, value, glass::BODY);
            glass::rule(ui, x, y + lh - 5.0, col_w);
        }
        if !j.synced {
            // sr: a server without journal.txt (the capability handshake) keeps none
            let note = if self.server_journal == Some(false) { "This server keeps no journal." } else { "Waiting for the server's counters…" };
            glass::text(ui, inner.x, glass::baseline(ui, inner.y + inner.h - glass::line(ui, 0.9), 0.9), note, glass::INK_FAINT, 0.9);
        }
    }

    // ---- shared --------------------------------------------------------------------------------------------------

    /// jx: over a list: "Show unfound" (Bestiary, Cards; ju: Items) and "Spoilers" chips, the search (Y on a controller, F on a
    /// keyboard puts the focus in it), a summary; returns the y under them
    fn list_head(&mut self, ui: &mut UiFrame, body: Rect, left_w: f32, touch: f32, list: Option<usize>, summary: &str, sort: Option<&str>) -> f32 {
        let chip_h = (touch * 0.8).floor();
        let mut x = body.x;
        let mut chip = |ui: &mut UiFrame, id: WidgetId, label: &str, on: bool| -> bool {
            let w = (glass::measure_bold(ui, label, 0.9) + 36.0).ceil().min(left_w - (x - body.x));
            let r = Rect::new(x, body.y, w, chip_h);
            x += w + 8.0;
            glass::tab(ui, id, r, label, on)
        };
        if let Some(k) = list
            && chip(ui, UNFOUND_ID, "Show unfound", self.show_unfound[k])
        {
            self.show_unfound[k] = !self.show_unfound[k];
            self.offset[1 + k] = 0;
        }
        if chip(ui, SPOILERS_ID, "Spoilers", self.spoilers) {
            self.spoilers = !self.spoilers;
            self.events.push(GameEvent::JournalSpoilers { on: self.spoilers });
        }
        let mut y = body.y + chip_h + 6.0;
        if let Some(k) = list {
            let r = Rect::new(body.x, y, left_w, touch);
            let typing = ui.focused() == Some(SEARCH_ID);
            glass::field(ui, SEARCH_ID, r, &mut self.search[k]);
            if self.search[k].text.is_empty() && !typing {
                glass::text(ui, r.x + 14.0, glass::baseline_in(ui, r, 0.9), "Search", glass::INK_FAINT, 0.9);
                if ui.ctx.pad_labels {
                    use crate::pad_glyph::{self as pg, PadGlyph as G};
                    let gw = pg::width(G::Y, 18.0);
                    pg::draw(ui, pg::PadStyle::Xbox, G::Y, r.x + r.w - gw / 2.0 - 12.0, r.y + r.h / 2.0, 18.0, 1.0);
                }
            } else if !self.search[k].text.is_empty() {
                // a small ✕ clears it
                let cs = (r.h - 12.0).floor();
                let cr = Rect::new(r.x + r.w - cs - 6.0, r.y + 6.0, cs, cs);
                if glass::close(ui, SEARCH_CLEAR_ID, cr) {
                    self.search[k].text.clear();
                    self.search[k].cursor_pos = 0;
                    ui.set_focus(JOURNAL_WINDOW_ID);
                }
            }
            if typing && ui.ctx.key_enter {
                // Return puts the keyboard away
                ui.set_focus(JOURNAL_WINDOW_ID);
            }
            y += touch + 6.0;
        }
        // d60n: the sort chip at the summary line's right end ("Sort  Level ↑"), the summary in what is left
        let mut room = left_w;
        let mut line_h = glass::line(ui, 0.9);
        if let Some(label) = sort {
            let text = format!("Sort  {label}");
            let h = (touch * 0.72).floor();
            let w = (glass::measure_bold(ui, &text, 0.85) + 28.0).ceil();
            let r = Rect::new(body.x + left_w - w, y, w, h);
            if glass::tab_capped(ui, SORT_ID, r, &text, false, 0.85) {
                self.sort_tapped = true;
            }
            room = left_w - w - 8.0;
            line_h = line_h.max(h);
        }
        let s = glass::fit(ui, summary, room, 0.9);
        glass::text(ui, body.x + 4.0, glass::baseline(ui, y + (line_h - glass::line(ui, 0.9)) / 2.0, 0.9), &s, glass::INK_SOFT, 0.9);
        y + line_h + 6.0
    }

    /// A details pane's lines in `area`, scrolling (the arrows on its right while longer than it); jx: a monster,
    /// an item and a spawn map's Route here are links (each a target of its own, so the controller walks them)
    #[allow(clippy::too_many_arguments)]
    fn detail(
        &mut self,
        ui: &mut UiFrame,
        data: &nostalre_game::data_table::DataTable,
        tab: Tab,
        id: u32,
        area: Rect,
        lines: &[Line],
        touch: f32,
    ) {
        if self.detail_key != Some((tab, id)) {
            self.detail_key = Some((tab, id));
            self.detail_offset = 0;
        }
        if area.h < 20.0 {
            return;
        }
        // ul (X10): the pane's thin bar, not a column of arrows
        let gutter = glass::PANE_BAR;
        // jx: a link's line a little taller, for the finger
        let lh = glass::line(ui, 0.95) + 4.0;
        let lh_link = (lh + 6.0).max(if ui.ctx.pad_labels { lh } else { touch * 0.7 }).floor();
        let height = |l: &Line| if matches!(l, Line::Route { .. } | Line::Mob { link: Some(_), .. } | Line::Item { link: Some(_), .. }) { lh_link } else { lh };
        // wrap the text lines to the room left of the arrows
        let width = area.w - gutter - 10.0;
        let mut rows: Vec<Line> = Vec::new();
        for l in lines {
            match l {
                Line::Text(t) => rows.extend(glass::wrap(ui, t, width, 0.95).into_iter().map(Line::Text)),
                Line::Soft(t) => rows.extend(glass::wrap(ui, t, width, 0.95).into_iter().map(Line::Soft)),
                other => rows.push(other.clone()),
            }
        }
        // how many lines fit from an offset (the links taller)
        let fit_from = |from: usize| {
            let (mut h, mut n) = (0.0, 0);
            for l in rows.iter().skip(from) {
                h += height(l);
                if h > area.h {
                    break;
                }
                n += 1;
            }
            n.max(1)
        };
        let fit = fit_from(self.detail_offset.min(rows.len().saturating_sub(1)));
        // ju: the right stick scrolls it (hb's one mechanism: the topmost text pane takes the stick)
        self.detail_offset = glass::pane_scroll(ui, DETAIL_SCROLL, area, (self.detail_offset, fit, rows.len()));
        let fit = fit_from(self.detail_offset);
        let right = area.x + if rows.len() > fit { width } else { area.w };
        let mut y = area.y;
        let mut links = 0;
        for l in rows.iter().skip(self.detail_offset).take(fit) {
            let h = height(l);
            let b = glass::baseline(ui, y + (h - lh) / 2.0, 0.95);
            let row = Rect::new(area.x, y, right - area.x, h);
            let link = |ui: &mut UiFrame, links: &mut usize| -> bool {
                if *links >= MAX_LINKS {
                    return false;
                }
                let resp = ui.interact(WidgetId(LINK_BASE + *links as u32), row);
                *links += 1;
                resp.clicked()
            };
            match l {
                Line::Head(t) => glass::text_bold(ui, area.x, b, t, glass::INK, 0.95),
                Line::Text(t) => glass::text(ui, area.x, b, t, glass::INK, 0.95),
                Line::Soft(t) => glass::text(ui, area.x, b, t, glass::INK_SOFT, 0.95),
                Line::Pair(a, v) => {
                    let vw = glass::measure_bold(ui, v, 0.95);
                    let a = glass::fit(ui, a, right - area.x - vw - 12.0, 0.95);
                    glass::text(ui, area.x, b, &a, glass::INK_SOFT, 0.95);
                    glass::text_bold(ui, right - vw, b, v, glass::INK, 0.95);
                }
                Line::Item { icon, name, value, lit, link: to } => {
                    if to.is_some() {
                        glass::row(ui, row, false);
                        if link(ui, &mut links) {
                            self.action = to.map(Action::Item);
                        }
                    }
                    let s = (lh - 4.0).floor();
                    let icon = icon.and_then(|id| data.item_icon_path(id));
                    if let Some(p) = &icon {
                        self.want(p);
                    }
                    let ix = area.x + 4.0;
                    glass_sheet::icon(ui, Rect::new(ix, y + (h - s) / 2.0, s, s), icon, !lit);
                    let vw = glass::measure_bold(ui, value, 0.95);
                    let name = glass::fit(ui, name, right - ix - s - 8.0 - vw - 16.0, 0.95);
                    glass::text(ui, ix + s + 8.0, b, &name, if *lit { glass::INK } else { glass::INK_FAINT }, 0.95);
                    glass::text_bold(ui, right - vw - 8.0, b, value, if *lit { glass::INK } else { glass::INK_FAINT }, 0.95);
                }
                Line::Mob { label, value, lit, link: to } => {
                    if to.is_some() {
                        glass::row(ui, row, false);
                        if link(ui, &mut links) {
                            self.action = to.map(Action::Mob);
                        }
                    }
                    let vw = glass::measure_bold(ui, value, 0.95);
                    let label = glass::fit_bold(ui, label, right - area.x - vw - 28.0, 0.95);
                    glass::text_bold(ui, area.x + 8.0, b, &label, if *lit { glass::INK } else { glass::INK_SOFT }, 0.95);
                    glass::text_bold(ui, right - vw - 8.0, b, value, glass::INK, 0.95);
                }
                Line::Route { map, label } => {
                    // the map's name; "Route here" a blue pill on the right (the whole line is the target)
                    let pill = "Route here";
                    let pw = (glass::measure_bold(ui, pill, 0.85) + 24.0).ceil();
                    let pr = Rect::new(right - pw - 4.0, y + 3.0, pw, h - 6.0);
                    let tapped = link(ui, &mut links);
                    glass::push(ui, glass::rounded(pr, pr.h / 2.0, glass::GOLD_LIGHT));
                    glass::push(ui, glass::rounded_grad(glass::inset(pr, 1.5), pr.h / 2.0 - 1.5, glass::BLUE_TOP, glass::BLUE_BOTTOM));
                    glass::text_centered(ui, pr.x + pr.w / 2.0, glass::baseline_in(ui, pr, 0.85), pill, glass::WHITE, 0.85);
                    let label = glass::fit(ui, label, pr.x - area.x - 32.0, 0.9);
                    glass::text(ui, area.x + 24.0, b, &label, glass::INK_SOFT, 0.9);
                    if tapped {
                        self.action = Some(Action::Route(map.clone()));
                    }
                }
                Line::Gap => {}
            }
            y += h;
        }
    }

    /// jx: a details link tapped: a monster's page, an item's page, a route
    fn take_action(&mut self) {
        match self.action.take() {
            Some(Action::Mob(id)) => {
                self.tab = Tab::Bestiary;
                self.pick[0] = Some(id);
                self.search[0].text.clear();
                self.search[0].cursor_pos = 0;
                self.detail_offset = 0;
                self.focus_pick = true;
            }
            Some(Action::Item(id)) => self.look_up(id),
            Some(Action::Route(map)) => {
                self.events.push(GameEvent::JournalRoute { map });
                self.open = false;
            }
            None => {}
        }
    }
}

/// jx: a monster's drop: named, its icon and a link to its Items page when it may be shown; else "???", no icon and
/// no link (ju: never a link to a row the Items page would draw nameless)
fn drop_line(id: Option<u32>, shown: bool, name: &str, mvp: bool, value: String) -> Line {
    let name = if shown { name } else { "???" };
    let name = if mvp { format!("{name} (MVP)") } else { name.to_string() };
    let id = id.filter(|_| shown);
    Line::Item { icon: id, name, value, lit: shown, link: id }
}

/// ju: whether a list's entry is drawn: a found one; every one with "Show unfound"; the pinned (the pick, a lookup)
/// whatever the switch, so a link followed never lands on a row the list leaves out (the Bestiary's rule since jx).
/// A search matches only a name that may be shown (`nameable`: found, spoilers), so "???" rows give nothing away
fn listed(found: bool, show_unfound: bool, pinned: bool, nameable: bool, name: &str, query: &str) -> bool {
    (show_unfound || found || pinned) && (query.is_empty() || (nameable && name.to_lowercase().contains(query)))
}

/// ju: after a link or a lookup (`jumped`), the list starts at the pick: `rows` keeps a pick in sight only when its
/// place changes, and the three lists share its memory (the Bestiary's row 0 and the Items' row 0 look alike)
fn jump_to(jumped: bool, keep: Option<usize>, offset: &mut usize) {
    if jumped && let Some(k) = keep {
        *offset = k;
    }
}

/// ju: where the pick is in a list (the rows bring it into sight when it changes)
fn pick_at(ids: impl Iterator<Item = u32>, pick: Option<u32>) -> Option<usize> {
    let pick = pick?;
    ids.into_iter().position(|id| id == pick)
}

/// ju: whether an Items row may be named: found, spoilers, or the item a lookup opened (seen where it was asked:
/// the item sheet, an NPC's link, a monster's drop that was named)
fn item_nameable(found: bool, spoilers: bool, lookup: Option<u32>, id: u32) -> bool {
    found || spoilers || lookup == Some(id)
}

/// ju: the Items page's rows (id, name): found ones, the world's every dropped item with "Show unfound", the lookup
/// and the pick always; by name, the lookup first
#[allow(clippy::too_many_arguments)]
fn item_rows(
    found: &HashSet<u32>,
    world: &[u32],
    show_unfound: bool,
    spoilers: bool,
    lookup: Option<u32>,
    pick: Option<u32>,
    query: &str,
    name: impl Fn(u32) -> String,
) -> Vec<(u32, String)> {
    let mut ids: Vec<u32> = found.iter().copied().collect();
    if show_unfound {
        ids.extend(world.iter().copied());
    }
    ids.extend(lookup);
    ids.extend(pick);
    ids.sort_unstable();
    ids.dedup();
    let mut list: Vec<(u32, String)> = ids
        .into_iter()
        .filter_map(|id| {
            let lit = found.contains(&id);
            let pinned = lookup == Some(id) || pick == Some(id);
            let n = name(id);
            listed(lit, show_unfound, pinned, item_nameable(lit, spoilers, lookup, id), &n, query).then_some((id, n))
        })
        .collect();
    list.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
    if let Some(l) = lookup
        && let Some(at) = list.iter().position(|(id, _)| *id == l)
    {
        let it = list.remove(at);
        list.insert(0, it);
    }
    list
}

/// sx: the classic achievements a category lists (0 "To claim", then [`StockKind::ALL`]'s), found-only unless
/// `unfound`: those to claim first, then those under way, then those done, then the unfound
fn classic_rows<'a>(db: &'a StockDb, j: &Journal, cat: usize, unfound: bool) -> Vec<&'a StockDef> {
    let mut list: Vec<&StockDef> = match cat {
        0 => db.list.iter().filter(|a| a.has_reward() && j.unclaimed(a.id)).collect(),
        i => db
            .of_kind(StockKind::ALL[(i - 1).min(StockKind::ALL.len() - 1)])
            .filter(|a| unfound || j.achievements.contains_key(&a.id))
            .collect(),
    };
    let rank = |a: &StockDef| match j.achievements.get(&a.id) {
        Some(s) if s.completed && !s.rewarded && a.has_reward() => 0,
        Some(s) if !s.completed => 1,
        Some(_) => 2,
        None => 3,
    };
    list.sort_by_key(|a| rank(a));
    list
}

/// ju: the Journal's controller hints (sp's bar) in hb's order (glass_sheet::bar_hints: Move, Tabs, Scroll, A, Close,
/// the rest), the most needed first
fn pad_hints(tab: Tab) -> Vec<(Vec<PadGlyph>, &'static str)> {
    use PadGlyph as G;
    let mut h = vec![(vec![G::Dpad], "Move"), (vec![G::LB, G::RB], "Tabs")];
    match tab {
        Tab::Stats => {}
        Tab::Achievements => h.push((vec![G::RStick], "Scroll")),
        _ => h.push((vec![G::RStick], "Scroll details")),
    }
    h.push((vec![G::A], "Select"));
    h.push((vec![G::B], "Close"));
    if tab.list().is_some() {
        h.push((vec![G::Y], "Search"));
    }
    h
}

/// jx: the notes under a list of rates: whose rates, the level penalty
fn rate_notes(l: &mut Vec<Line>, level: u32, from_db: bool, penalised: bool, server: bool) {
    if penalised {
        l.push(Line::Soft(format!("For your level ({level}): a monster far above or below you drops less.")));
    }
    if from_db {
        let why = if server { "the server has not said yet" } else { "this server does not say its rates" };
        l.push(Line::Soft(format!("* the monster book's rate ({why}).")));
    }
}

/// jx: where a monster spawns: the world atlas's spawn rows (a PlayRO mod's only while the server has it on), else
/// the bundled server's npc files
fn spawn_maps(mob: u32, db: &MobDb) -> Vec<(String, u32)> {
    let maps = nostalre_game::world_atlas::atlas().spawn_maps(mob, &|m| nostalre_game::server_caps::mod_active(m));
    if !maps.is_empty() {
        return maps;
    }
    db.spawns.get(&mob).cloned().unwrap_or_default()
}

/// A town's name without its title ("Prontera, Capital of Rune-Midgarts": "Prontera")
fn short_place(name: &str) -> &str {
    name.split(',').next().unwrap_or(name).trim()
}

/// How many of an item the bag and the cart hold
fn held(ctx: &BuildCtx, id: u32) -> u32 {
    count_in(ctx.character.inventory.all_items(), id) + count_in(ctx.character.cart.all_items(), id)
}

/// An item's name: the client's table, else the server's item database, else its id
fn item_name(data: &nostalre_game::data_table::DataTable, id: u32) -> String {
    let n = data.item_name_for(id, true);
    if !n.is_empty() && !n.starts_with("Unknown") && !n.starts_with("Item #") {
        return n;
    }
    ItemDb::get().and_then(|d| d.item(id)).map(|e| e.name.clone()).unwrap_or(n)
}

fn unknown_mob_lines(ctx: &BuildCtx, m: &MobEntry) -> Vec<Line> {
    // jx: no name, sprite or stats: only the town it lives near
    let mut l = vec![Line::Soft("Meet this monster to learn about it.".into())];
    let near = MobDb::get()
        .map(|db| spawn_maps(m.id, db))
        .and_then(|maps| maps.first().and_then(|(map, _)| nostalre_game::world_atlas::atlas().nearest_town(map)).map(str::to_string));
    match near {
        Some(t) => l.push(Line::Soft(format!("It lives near {}.", short_place(crate::hud::place_name(ctx.data, &t))))),
        None => l.push(Line::Soft("Nobody knows where it lives.".into())),
    }
    l
}

fn card_name(data: &nostalre_game::data_table::DataTable, c: &CardInfo) -> String {
    let n = data.item_name_for(c.id, true);
    if n.is_empty() || n.starts_with("Unknown") { c.name.clone() } else { n }
}

fn count_in(items: &[Item], id: u32) -> u32 {
    items.iter().filter(|i| i.item_id == id).map(|i| i.count.max(0) as u32).sum()
}

fn thousands(n: u64) -> String {
    crate::helper::format::format_thousands(n.min(i64::MAX as u64) as i64)
}

/// 1234567 as "1.2M"; fx2 (rv2 F50): below a million one format with the text's ("10,000", not "10.0k" beside a
/// "1000" and "1,000 monsters")
fn short(n: u64) -> String {
    match n {
        0..=999_999 => thousands(n),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

impl Window for JournalWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for JournalWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        // ta: in the menu's frame Escape (B) is the menu's
        self.open && self.embed.is_none()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            self.sprite = None;
            return Vec::new();
        }
        self.build_sheet(ui, ctx);
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// d60n: the Bestiary's orders: level, A-Z, id, each either way; the chip steps through all six and back
    #[test]
    fn the_bestiary_sorts_by_level_name_and_id() {
        let mob = |id: u32, name: &str, level: u32| MobEntry { id, name: name.to_string(), level, ..MobEntry::default() };
        let all = [mob(1002, "Poring", 1), mob(1063, "Lunatic", 3), mob(1113, "Drops", 2), mob(1031, "Poporing", 14)];
        let names = |sort: MobSort| {
            let mut v: Vec<&MobEntry> = all.iter().collect();
            v.sort_by(|a, b| sort.order(a, b));
            v.iter().map(|m| m.name.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(names(MobSort::LevelUp), ["Poring", "Drops", "Lunatic", "Poporing"]);
        assert_eq!(names(MobSort::NameUp), ["Drops", "Lunatic", "Poporing", "Poring"]);
        assert_eq!(names(MobSort::NameDown), ["Poring", "Poporing", "Lunatic", "Drops"]);
        assert_eq!(names(MobSort::IdUp), ["Poring", "Poporing", "Lunatic", "Drops"]);
        assert_eq!(names(MobSort::IdDown), ["Drops", "Lunatic", "Poporing", "Poring"]);
        let mut s = MobSort::default();
        for _ in 0..6 {
            s = s.next();
        }
        assert_eq!(s, MobSort::LevelUp);
    }

    #[test]
    fn numbers_read_short() {
        assert_eq!(short(950), "950");
        assert_eq!(short(12_345), "12,345");
        assert_eq!(short(1_000), "1,000");
        assert_eq!(short(10_000_000), "10.0M");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn categories_go_two_across_rather_than_shrink_below_a_finger() {
        // ta: a phone's landscape Journal had room for nine rows of 30 units (20 points) under the sets
        use nostalre_ui::context::UiContext;
        use nostalre_ui::state::StateCache;
        use nostalre_ui::test_support::test_frame;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1167.0, 603.0);
        let ui = test_frame(&mut ctx, &mut state);
        let body = Rect::new(20.0, 100.0, 1000.0, 430.0);
        let top = 220.0;
        let rects = category_rects(&ui, 9, body, top, 300.0, 58.0);
        assert_eq!(rects.len(), 9);
        let bottom = body.y + body.h;
        for (i, r) in rects.iter().enumerate() {
            assert!(r.y + r.h <= bottom + 0.5, "row {i} {r:?} under the body");
            assert!(category_hit(*r).h >= 44.0, "row {i} {r:?}: tap area under 44");
            for q in &rects[i + 1..] {
                let h = category_hit(*r);
                let meets = h.x < q.x + q.w && q.x < h.x + h.w && h.y < q.y + q.h && q.y < h.y + h.h;
                assert!(!meets, "{r:?} and {q:?}: one tap on two");
            }
        }
        assert!(rects[1].x > rects[0].x, "two across");
        // with room, one column of finger-tall rows
        let tall = Rect::new(20.0, 100.0, 1000.0, 900.0);
        let rects = category_rects(&ui, 9, tall, top, 300.0, 58.0);
        assert!(rects.iter().all(|r| r.x == tall.x && r.h == 58.0));
    }

    #[test]
    fn the_journal_opens_on_a_tab_and_closes_on_escape() {
        let mut w = JournalWindow::new();
        assert!(!w.is_open());
        w.open_on(Tab::Cards);
        assert!(w.is_open() && w.tab == Tab::Cards);
        w.toggle();
        assert!(!w.is_open());
        assert!(w.sprite().is_none());
        assert_eq!(Tab::from_index(1), Tab::Bestiary);
        assert_eq!(Tab::from_index(3), Tab::Items);
        assert_eq!(Tab::from_index(4), Tab::Stats);
    }

    #[test]
    fn found_only_by_default_and_a_lookup_opens_the_items_page() {
        // jx: Bestiary and Cards show only what was found until "Show unfound"; no spoilers
        let mut w = JournalWindow::new();
        assert_eq!(w.show_unfound, [false; 3]);
        assert!(!w.spoilers);
        w.search[2].text = "jello".into();
        w.look_up(7798);
        assert!(w.is_open() && w.tab == Tab::Items);
        assert_eq!((w.lookup, w.pick[2]), (Some(7798), Some(7798)));
        assert!(w.search[2].text.is_empty(), "the search cleared so the item shows");
    }

    #[test]
    fn details_links_open_a_monster_an_item_or_a_route() {
        let mut w = JournalWindow::new();
        w.open_on(Tab::Items);
        w.search[0].text = "por".into();
        w.action = Some(Action::Mob(1002));
        w.take_action();
        assert_eq!((w.tab, w.pick[0]), (Tab::Bestiary, Some(1002)));
        assert!(w.search[0].text.is_empty());
        w.action = Some(Action::Item(909));
        w.take_action();
        assert_eq!((w.tab, w.pick[2]), (Tab::Items, Some(909)));
        w.action = Some(Action::Route("prt_fild08".into()));
        w.take_action();
        assert!(!w.is_open(), "the Journal steps aside for the walk");
        assert!(matches!(&w.events[..], [GameEvent::JournalRoute { map }] if map == "prt_fild08"));
    }

    /// ju (playtest: Feather of Birds by way of a Picky never met): an item not found is "???" and no link in a drop
    /// list; with "Show unfound" every dropped item is a row, nameless and unsearchable without spoilers; a link
    /// followed (spoilers on) lands on a row that is listed, named, in sight and focused, whatever "Show unfound"
    #[test]
    fn unfound_items_list_like_unmet_monsters_and_links_land_in_sight() {
        const FEATHER: u32 = 916;
        let found: HashSet<u32> = [909, 1201].into_iter().collect();
        let world = [705, 909, 914, FEATHER, 7063];
        let name = |id: u32| match id {
            909 => "Jellopy".to_string(),
            916 => "Feather of Birds".to_string(),
            1201 => "Knife".to_string(),
            705 => "Clover".to_string(),
            914 => "Fluff".to_string(),
            _ => format!("Item {id}"),
        };
        let ids = |l: &[(u32, String)]| l.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        // found only (default): the two found
        assert_eq!(ids(&item_rows(&found, &world, false, false, None, None, "", name)), vec![909, 1201]);
        // "Show unfound": every dropped item, by name; unfound unnamed and not found by a search
        let all = item_rows(&found, &world, true, false, None, None, "", name);
        assert_eq!(all.len(), 6);
        assert!(!item_nameable(false, false, None, FEATHER));
        assert!(item_rows(&found, &world, true, false, None, None, "feather", name).is_empty(), "no spoiling by search");
        assert_eq!(ids(&item_rows(&found, &world, true, true, None, None, "feather", name)), vec![FEATHER], "spoilers: searchable");
        // a monster's drop line: "???" and no link unless it may be named
        assert_eq!(
            drop_line(Some(FEATHER), false, "Feather of Birds", false, "5%".into()),
            Line::Item { icon: None, name: "???".into(), value: "5%".into(), lit: false, link: None }
        );
        assert!(matches!(drop_line(Some(FEATHER), true, "Feather of Birds", false, "5%".into()), Line::Item { link: Some(FEATHER), .. }));
        // the link (spoilers on) followed: the Items page on it, listed with "Show unfound" off, first, named
        let mut w = JournalWindow::new();
        w.spoilers = true;
        w.offset[3] = 30;
        w.action = Some(Action::Item(FEATHER));
        w.take_action();
        assert_eq!((w.tab, w.pick[2], w.lookup), (Tab::Items, Some(FEATHER), Some(FEATHER)));
        let rows = item_rows(&found, &world, w.show_unfound[2], w.spoilers, w.lookup, w.pick[2], "", name);
        assert_eq!(rows[0].0, FEATHER, "the lookup first");
        let keep = pick_at(rows.iter().map(|(id, _)| *id), w.pick[2]);
        assert_eq!(keep, Some(0));
        assert!(w.focus_pick);
        jump_to(w.focus_pick, keep, &mut w.offset[3]);
        assert_eq!(w.offset[3], 0, "scrolled back to show it (the list was 30 rows down)");
        let mut o = 0;
        jump_to(true, Some(57), &mut o);
        assert_eq!(o, 57, "a monster far down the Bestiary: the list starts at it");
        jump_to(false, Some(3), &mut o);
        assert_eq!(o, 57, "no jump: the scroll left alone");
        assert!(item_nameable(false, false, w.lookup, FEATHER), "named on its page even with spoilers off later");
        w.focus_row(keep, 0);
        assert_eq!(w.take_pad_focus(), Some(WidgetId(ROW_BASE)), "the controller's focus on the row");
        assert_eq!(w.take_pad_focus(), None, "once");
        // the pick stays listed when "Show unfound" goes off under it (as the Bestiary's)
        let rows = item_rows(&found, &world, false, false, None, Some(7063), "", name);
        assert!(rows.iter().any(|(id, _)| *id == 7063));
        // a monster link: listed though unmet with the switch off, but not by a search it can't be named in
        assert!(listed(false, false, true, true, "Picky", ""));
        assert!(!listed(false, false, false, true, "Picky", ""));
        assert!(!listed(false, true, false, false, "Picky", "pick"));
        assert!(listed(false, true, false, true, "Picky", "pick"));
        let mut w = JournalWindow::new();
        w.action = Some(Action::Mob(1049));
        w.take_action();
        assert!(w.focus_pick);
    }

    /// ju: the hint bar names Search and the details' scroll only on a page with a list
    #[test]
    fn classic_achievements_list_found_ones_and_what_to_claim_first() {
        use nostalre_game::journal::{AchievementState, JournalEvent};
        let db = StockDb::parse(
            "Body:\n  - Id: 120001\n    Group: Adventure\n    Name: A\n    Rewards:\n      Item: Shabby_Purse\n    Score: 10\n  - Id: 120002\n    Group: Adventure\n    Name: B\n    Rewards:\n      Item: Shabby_Purse\n  - Id: 120003\n    Group: Adventure\n    Name: C\n  - Id: 120004\n    Group: Adventure\n    Name: D\n    Rewards:\n      Item: Shabby_Purse\n  - Id: 200001\n    Group: Goal_Level\n    Name: E\n    Rewards:\n      TitleId: 1023\n",
        );
        let mut j = Journal::default();
        let st = |id, completed, rewarded| AchievementState { id, completed, rewarded, completed_at: 1, ..Default::default() };
        j.apply(JournalEvent::AchievementList {
            entries: vec![st(120_002, false, false), st(120_003, true, false), st(120_004, true, false), st(200_001, true, true)],
            score: 0,
            level: 1,
        });
        let ids = |v: Vec<&StockDef>| v.iter().map(|a| a.id).collect::<Vec<_>>();
        // To claim: done, a reward, not claimed (C has no reward, E is claimed)
        assert_eq!(ids(classic_rows(&db, &j, 0, false)), vec![120_004]);
        // Explore, found only: to claim, under way, done
        assert_eq!(ids(classic_rows(&db, &j, 1, false)), vec![120_004, 120_002, 120_003]);
        // with the unfound, last
        assert_eq!(ids(classic_rows(&db, &j, 1, true)), vec![120_004, 120_002, 120_003, 120_001]);
        assert_eq!(ids(classic_rows(&db, &j, 3, false)), vec![200_001]);
    }

    #[test]
    fn the_classic_set_draws_without_its_database() {
        use nostalre_ui::state::StateCache;
        let mut c = nostalre_game::character::Character::default();
        let data = nostalre_game::data_table::DataTable::default();
        let mut state = StateCache::new();
        let mut ui_ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
        let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
        let mut ctx = BuildCtx::test(&mut c, &data);
        let mut w = JournalWindow::new();
        w.open_on(Tab::Achievements);
        w.classic = true;
        let _ = InGameWindow::build(&mut w, &mut ui, &mut ctx);
        assert!(w.is_open());
    }

    #[test]
    fn the_hint_bar_fits_the_tab() {
        let has = |t: Tab, s: &str| pad_hints(t).iter().any(|(_, l)| *l == s);
        assert!(has(Tab::Items, "Search") && has(Tab::Items, "Scroll details") && has(Tab::Bestiary, "Tabs"));
        assert!(!has(Tab::Stats, "Search") && !has(Tab::Stats, "Scroll details"));
        assert!(has(Tab::Achievements, "Scroll") && has(Tab::Stats, "Close"));
    }

    #[test]
    fn rates_are_asked_once_and_only_of_a_server_that_answers() {
        let mut w = JournalWindow::new();
        w.want_rates(1002);
        assert!(w.take_rate_requests().is_empty(), "no drop-lookup: nothing asked");
        w.drops_server = true;
        w.want_rates(1002);
        w.want_rates(1002);
        assert_eq!(w.take_rate_requests(), vec![1002]);
        w.journal.apply_line("PRJ|d|1113|909:500");
        w.want_rates(1113);
        assert!(w.take_rate_requests().is_empty(), "known already");
        w.forget_rates();
        w.want_rates(1002);
        assert_eq!(w.take_rate_requests(), vec![1002], "asked again after the rules changed");
    }

    #[test]
    fn rate_notes_say_whose_rates() {
        let mut l = Vec::new();
        rate_notes(&mut l, 45, true, true, false);
        assert_eq!(l.len(), 2);
        assert!(matches!(&l[1], Line::Soft(t) if t.contains("does not say")));
        let mut l = Vec::new();
        rate_notes(&mut l, 45, false, false, true);
        assert!(l.is_empty());
    }
}
