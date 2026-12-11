//! lx (d57m): the Laphine window, one glass sheet in two modes, for the boxes rAthena opens a window for.
//!
//! - **Synthesis** (a "... Combination Scroll", 0x0a4e): the recipe's materials as bag stacks with have / need, the
//!   picks (the recipe's RequiredRequirementsCount; picked for you when the bag has them, a tap swaps one), what the
//!   box gives (its reward group). Combine sends CZ_REQ_RANDOM_COMBINE_ITEM.
//! - **Upgrade** (a cube or a refining ticket, 0x0ab4): the bag items the box works on (those it can't take dim, with
//!   why), the pick's outcome (the refine, the random options it rolls). Upgrade sends CZ_REQ_RANDOM_UPGRADE_ITEM.
//!
//! The rules are rAthena's (nostalre_game::laphine), so Combine / Upgrade are on only for what the server takes.
//! Closing (Cancel, ✕, B) sends the window's close, which ends the server's busy state.

use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::{GameEvent, ServerWindow};
use nostalre_game::item::Item;
use nostalre_game::laphine::{self, Need, RefineOutcome, SynthRow, Unfit, Upgrade};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const LAPHINE_WINDOW_ID: WidgetId = WidgetId(16400);
const CLOSE_ID: WidgetId = WidgetId(16401);
const ACTION_BASE: u32 = 16402; // 16402..16403
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(16404), WidgetId(16405));
const TEXT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16406), WidgetId(16407));
const ROW_BASE: u32 = 16410; // 16410..16439
const MAX_ROWS: usize = 30;

/// A synthesis box, resolved by the client
#[derive(Debug, Clone, Default)]
pub struct SynthesisView {
    pub needs: Vec<Need>,
    pub required: usize,
    pub min_refine: u8,
    pub max_refine: u8,
    /// What the box gives, a line each ("Worldcup Hat of Honor", "One of:", "  Apple ×5  75%")
    pub gives: Vec<String>,
}

/// An upgrade box, resolved by the client
#[derive(Debug, Clone, Default)]
pub struct UpgradeView {
    pub upgrade: Upgrade,
    pub target_ids: Vec<u32>,
    /// The targets' names (for "Works on" while none is in the bag)
    pub target_names: Vec<String>,
    /// The options it rolls, a line each ("1: ATK 5~45 or ATK % 1~10"); empty when it rolls none
    pub options: Vec<String>,
}

#[derive(Debug, Clone)]
enum Mode {
    Synthesis(SynthesisView),
    Upgrade(UpgradeView),
}

impl Mode {
    fn window(&self) -> ServerWindow {
        match self {
            Mode::Synthesis(_) => ServerWindow::LaphineSynthesis,
            Mode::Upgrade(_) => ServerWindow::LaphineUpgrade,
        }
    }
}

pub struct LaphineWindow {
    mode: Option<Mode>,
    box_id: u32,
    box_name: String,
    /// Synthesis: the picked stacks (bag indices), in the order picked
    picks: Vec<u16>,
    /// Upgrade: the picked item (bag index)
    target: Option<u16>,
    /// The picks were made for the bag (synthesis) or the first target taken (upgrade)
    auto_done: bool,
    /// A request is out; the answer re-enables the action
    pub waiting: bool,
    list_offset: usize,
    text_offset: usize,
    /// Where the foot's pills start (the hints end before it)
    actions_x: f32,
    /// The bag's counts by item id when a synthesis went out (what it gave is the difference)
    pub before: Option<std::collections::HashMap<u32, i32>>,
    /// The upgraded item in words, from its 0x0b43, for the answer's toast
    pub upgraded: Option<String>,
    /// The last answer in words (made / refused), shown in the foot: (text, good)
    pub result: Option<(String, bool)>,
}

impl Default for LaphineWindow {
    fn default() -> Self {
        Self {
            mode: None,
            box_id: 0,
            box_name: String::new(),
            picks: Vec::new(),
            target: None,
            auto_done: false,
            waiting: false,
            list_offset: 0,
            text_offset: 0,
            actions_x: 0.0,
            before: None,
            upgraded: None,
            result: None,
        }
    }
}

/// An item's name with its refine ("+7 Metal Dagger")
fn refined_name(item: &Item) -> String {
    if item.refining_level > 0 { format!("+{} {}", item.refining_level, item.name) } else { item.name.clone() }
}

impl LaphineWindow {
    pub fn is_open(&self) -> bool {
        self.mode.is_some()
    }

    /// The window shown (for the close request), None while closed
    pub fn window(&self) -> Option<ServerWindow> {
        self.mode.as_ref().map(Mode::window)
    }

    pub fn box_id(&self) -> u32 {
        self.box_id
    }

    fn reset(&mut self, box_id: u32, box_name: String) {
        self.box_id = box_id;
        self.box_name = box_name;
        self.picks.clear();
        self.target = None;
        self.auto_done = false;
        self.waiting = false;
        self.list_offset = 0;
        self.text_offset = 0;
        self.result = None;
    }

    pub fn open_synthesis(&mut self, box_id: u32, box_name: String, view: SynthesisView) {
        self.reset(box_id, box_name);
        self.mode = Some(Mode::Synthesis(view));
    }

    pub fn open_upgrade(&mut self, box_id: u32, box_name: String, view: UpgradeView) {
        self.reset(box_id, box_name);
        self.mode = Some(Mode::Upgrade(view));
    }

    /// After an answer: the picks made again for the bag as it is now
    pub fn again(&mut self) {
        self.picks.clear();
        self.target = None;
        self.auto_done = false;
        self.waiting = false;
    }

    pub fn close(&mut self) {
        self.mode = None;
        self.waiting = false;
    }

    fn close_event(&mut self) -> Vec<GameEvent> {
        let window = self.window();
        self.close();
        window.map(|window| GameEvent::RequestLaphineClose { window }).into_iter().collect()
    }

    /// The synthesis' rows over `bag` and the picks as row indices (picks no longer in the bag dropped)
    fn synthesis_rows(&mut self, v: &SynthesisView, bag: &[Item]) -> (Vec<SynthRow>, Vec<usize>) {
        let rows = laphine::synthesis_rows(&v.needs, v.min_refine, v.max_refine, bag);
        if !self.auto_done {
            self.auto_done = true;
            self.picks = laphine::auto_pick(&rows, v.required).iter().filter_map(|&r| rows[r].index).collect();
        }
        let picked: Vec<usize> = self
            .picks
            .iter()
            .filter_map(|&idx| rows.iter().position(|r| r.index == Some(idx) && r.unfit.is_none()))
            .collect();
        self.picks = picked.iter().filter_map(|&r| rows[r].index).collect();
        (rows, picked)
    }

    /// The upgrade's targets in the bag: the ones it takes first, then the rest with why not
    fn upgrade_rows<'a>(v: &UpgradeView, bag: &'a [Item]) -> Vec<(&'a Item, Option<laphine::Blocked>)> {
        let mut rows: Vec<(&Item, Option<laphine::Blocked>)> = bag
            .iter()
            .filter(|i| v.target_ids.contains(&i.item_id))
            .map(|i| (i, laphine::upgrade_block(&v.upgrade, i)))
            .collect();
        rows.sort_by_key(|(i, b)| (b.is_some(), i.index));
        rows
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let Some(mode) = self.mode.clone() else { return Vec::new() };
        let bag: Vec<Item> = ctx.character.inventory.all_items().to_vec();
        let title = match mode {
            Mode::Synthesis(_) => "Synthesis",
            Mode::Upgrade(_) => "Upgrade",
        };
        let go_label = match mode {
            Mode::Synthesis(_) => "Combine",
            Mode::Upgrade(_) => "Upgrade",
        };
        let pad: [(&[G], &str); 3] = [(&[G::A], "Pick"), (&[G::RStick], "Scroll"), (&[G::Menu], go_label)];
        let s = glass_sheet::open_hinted(ui, LAPHINE_WINDOW_ID, title, (1000.0, 620.0), &pad);
        let touch = s.touch;
        let n = match &mode {
            Mode::Synthesis(v) => laphine::synthesis_rows(&v.needs, v.min_refine, v.max_refine, &bag).len(),
            Mode::Upgrade(v) => Self::upgrade_rows(v, &bag).len(),
        };
        let Panes { left, right, row_h, lh, .. } = panes(ui, s.content, touch, n);

        let mut events = Vec::new();
        let can_go;
        // the pane's text under the box: (line, colour)
        let mut text: Vec<(String, [f32; 4])> = Vec::new();
        let text_caption;
        match &mode {
            Mode::Synthesis(v) => {
                let (rows, picked) = self.synthesis_rows(v, &bag);
                let caption = if v.required > 0 { format!("Materials  {} / {} picked", picked.len(), v.required) } else { "Materials".into() };
                let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, &caption);
                let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
                let mut offset = self.list_offset;
                let shown = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, row_h, &mut offset, rows.len(), None);
                self.list_offset = offset;
                let mut tapped_row = None;
                for (i, r, tapped, _, _) in shown {
                    let row = &rows[i];
                    let on = picked.contains(&i);
                    let dim = row.unfit.is_some();
                    let name = ctx.data.item_name_for(row.item_id, true);
                    let name = if row.refine > 0 { format!("+{} {name}", row.refine) } else { name };
                    let note = match row.unfit {
                        Some(Unfit::Short) if row.index.is_none() => "Not in your bag".to_string(),
                        Some(Unfit::Short) => format!("{} more needed", i32::from(row.amount) - row.have),
                        Some(Unfit::Equipped) => "Equipped".to_string(),
                        Some(Unfit::Refine) => format!("Must be +{} to +{}", v.min_refine, v.max_refine),
                        None if on => "Picked".to_string(),
                        None => "Tap to use".to_string(),
                    };
                    let note_ink = if dim { glass::WARN } else if on { glass::GOOD } else { glass::INK_SOFT };
                    let count = format!("{} / {}", row.have, row.amount);
                    let count_ink = if row.have >= i32::from(row.amount) { glass::INK } else { glass::WARN };
                    let line = RowLine { icon: ctx.data.item_icon_path(row.item_id), name: &name, note: &note, note_ink, dim, on, right: Some((&count, count_ink)) };
                    item_row(ui, r, lh, &line);
                    if tapped {
                        tapped_row = Some(i);
                    }
                }
                if let Some(i) = tapped_row
                    && !self.waiting
                {
                    let mut p = picked.clone();
                    laphine::toggle_pick(&mut p, &rows, i, v.required);
                    self.picks = p.iter().filter_map(|&r| rows[r].index).collect();
                }
                let picked: Vec<usize> = self.picks.iter().filter_map(|&idx| rows.iter().position(|r| r.index == Some(idx))).collect();
                let send = laphine::submission(&rows, &picked, v.required);
                can_go = send.is_some() && !self.waiting;
                text_caption = "Gives";
                text.extend(v.gives.iter().map(|g| (g.clone(), glass::INK)));
                let go = self.tapped_go(ui, &s, "Combine", can_go, &mut events);
                if let Some(items) = send.filter(|_| go) {
                    events.push(GameEvent::RequestLaphineSynthesis { box_id: self.box_id, items });
                    self.waiting = true;
                }
            }
            Mode::Upgrade(v) => {
                let rows = Self::upgrade_rows(v, &bag);
                if !self.auto_done || self.target.is_some_and(|t| !rows.iter().any(|(i, b)| i.index == t && b.is_none())) {
                    self.auto_done = true;
                    self.target = rows.iter().find(|(_, b)| b.is_none()).map(|(i, _)| i.index);
                }
                let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "Pick an item");
                let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
                if rows.is_empty() {
                    glass_sheet::empty(ui, area, "Nothing in your bag it works on.");
                }
                let mut offset = self.list_offset;
                let shown = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, row_h, &mut offset, rows.len(), None);
                self.list_offset = offset;
                for (i, r, tapped, _, _) in shown {
                    let (item, blocked) = rows[i];
                    let on = self.target == Some(item.index);
                    let opts = item.options.iter().filter(|o| o.id != 0).count();
                    let (note, note_ink) = match blocked {
                        Some(b) => (b.words(), glass::WARN),
                        None if opts > 0 => (format!("{opts} random option{}", if opts == 1 { "" } else { "s" }), glass::INK_SOFT),
                        None => (String::new(), glass::INK_SOFT),
                    };
                    let line = RowLine { icon: item.icon_path(), name: &refined_name(item), note: &note, note_ink, dim: blocked.is_some(), on, right: None };
                    item_row(ui, r, lh, &line);
                    if tapped && blocked.is_none() && !self.waiting {
                        self.target = Some(item.index);
                        self.text_offset = 0;
                    }
                }
                let picked = self.target.and_then(|t| rows.iter().find(|(i, b)| i.index == t && b.is_none())).map(|(i, _)| *i);
                match picked {
                    Some(item) => {
                        text_caption = "What happens";
                        text.push((format!("Refine  {}", laphine::refine_outcome(&v.upgrade, item.refining_level).words(item.refining_level)), glass::INK));
                        if item.slot.iter().any(|&c| c != 0) {
                            text.push(("Cards  kept".into(), glass::INK));
                        }
                        if v.options.is_empty() {
                            text.push(("Random options  kept".into(), glass::INK));
                        } else {
                            text.push(("Random options  rolled anew:".into(), glass::INK));
                            text.extend(v.options.iter().map(|o| (o.clone(), glass::INK_SOFT)));
                        }
                        if matches!(laphine::refine_outcome(&v.upgrade, item.refining_level), RefineOutcome::Between(lo, _) if lo < item.refining_level) {
                            text.push(("The refine may go down.".into(), glass::WARN));
                        }
                    }
                    None => {
                        text_caption = "Works on";
                        text.extend(v.target_names.iter().map(|n| (n.clone(), glass::INK_SOFT)));
                    }
                }
                can_go = picked.is_some() && !self.waiting;
                let go = self.tapped_go(ui, &s, "Upgrade", can_go, &mut events);
                if let Some(item) = picked.filter(|_| go) {
                    events.push(GameEvent::RequestLaphineUpgrade { box_id: self.box_id, index: item.index });
                    self.waiting = true;
                }
            }
        }

        // the box and what it does
        let y = box_head(ui, right, touch, lh, ctx.data.item_icon_path(self.box_id), &self.box_name);
        let y = glass_sheet::caption(ui, right.x + 14.0, y, text_caption);
        let area = Rect::new(right.x + 14.0, y, right.w - 28.0, right.y + right.h - 8.0 - y);
        self.text_offset = text_pane(ui, TEXT_SCROLL, area, &text, self.text_offset);

        // the last answer at the foot's left (a toast would be under the sheet)
        foot_answer(ui, &s, self.actions_x, self.waiting, self.result.as_ref());
        s.hints(ui, self.actions_x, &pad, "");
        if s.close(ui, CLOSE_ID) {
            events.extend(self.close_event());
        }
        events
    }

    /// The foot's Cancel and `go` pills; true when `go` was tapped. Cancel closes the window
    fn tapped_go(&mut self, ui: &mut UiFrame, s: &glass_sheet::Sheet, go: &str, enabled: bool, events: &mut Vec<GameEvent>) -> bool {
        let labels = [(WidgetId(ACTION_BASE), "Cancel", false, true), (WidgetId(ACTION_BASE + 1), go, true, enabled)];
        let (tapped, start) = s.actions(ui, &labels);
        self.actions_x = start;
        // a controller's Start (console.rs sends it as Space)
        if enabled && start_pressed(ui) {
            return true;
        }
        match tapped {
            Some(0) => {
                events.extend(self.close_event());
                false
            }
            Some(1) => enabled,
            _ => false,
        }
    }
}

// ---- rf: the shell this window and the reform and enchant windows share ----

/// The sheet's two panes: the list (left; on top when upright, as tall as its `list_rows`, at most 55%) and the
/// box's pane, drawn as faces; a list row's height and the body line's
pub(crate) struct Panes {
    pub left: Rect,
    pub right: Rect,
    pub row_h: f32,
    pub lh: f32,
    pub upright: bool,
}

pub(crate) fn panes(ui: &mut UiFrame, c: Rect, touch: f32, list_rows: usize) -> Panes {
    let lh = glass::line(ui, 1.0);
    // upright the panes stack (the list over the box)
    let upright = c.w < c.h * 1.1 || c.w < 900.0;
    let row_h = touch.max(2.0 * lh + 14.0).ceil();
    let (left, right) = if upright {
        // stacked: the list as tall as its rows (one at least, at most 55%), the box's pane the rest
        let n = list_rows.max(1) as f32;
        let want = 10.0 + lh + 8.0 + n * (row_h + 6.0) + 8.0;
        let top_h = want.min((c.h - glass_sheet::GAP) * 0.55).floor();
        (Rect::new(c.x, c.y, c.w, top_h), Rect::new(c.x, c.y + top_h + glass_sheet::GAP, c.w, c.h - top_h - glass_sheet::GAP))
    } else {
        let left_w = ((c.w - glass_sheet::GAP) * 0.55).floor();
        (Rect::new(c.x, c.y, left_w, c.h), Rect::new(c.x + left_w + glass_sheet::GAP, c.y, c.w - left_w - glass_sheet::GAP, c.h))
    };
    glass::face(ui, left, 14.0);
    glass::face(ui, right, 14.0);
    Panes { left, right, row_h, lh, upright }
}

/// A list row's content: an item's icon, its name in bold, a note under it, a figure at the right
pub(crate) struct RowLine<'a> {
    pub icon: Option<String>,
    pub name: &'a str,
    pub note: &'a str,
    pub note_ink: [f32; 4],
    pub dim: bool,
    pub on: bool,
    pub right: Option<(&'a str, [f32; 4])>,
}

pub(crate) fn item_row(ui: &mut UiFrame, r: Rect, lh: f32, line: &RowLine) {
    glass::row(ui, r, line.on);
    let ic = (r.h - 14.0).min(36.0).floor();
    glass_sheet::icon(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), line.icon.clone(), line.dim);
    let tx = r.x + ic + 20.0;
    let right_w = if line.right.is_some() { glass::measure_bold(ui, "00000 / 00000", 1.0) + 6.0 } else { 0.0 };
    let name = glass::fit_bold(ui, line.name, r.w - ic - 34.0 - right_w, 1.0);
    let ink = if line.dim { glass::INK_FAINT } else { glass::INK };
    glass::text_bold(ui, tx, glass::baseline(ui, r.y + 7.0, 1.0), &name, ink, 1.0);
    let note = glass::fit(ui, line.note, r.w - ic - 34.0 - right_w, 0.85);
    glass::text(ui, tx, glass::baseline(ui, r.y + 7.0 + lh, 0.85), &note, line.note_ink, 0.85);
    if let Some((figure, ink)) = line.right {
        glass::text_right(ui, r.x + r.w - 14.0, glass::baseline_in(ui, r, 1.0), figure, ink, 1.0);
    }
}

/// The box (or the NPC's work) at the top of the pane `right`: its icon in a medallion, its name beside it (two
/// lines at most); the y under it
pub(crate) fn box_head(ui: &mut UiFrame, right: Rect, touch: f32, lh: f32, icon: Option<String>, name: &str) -> f32 {
    let px = right.x + 14.0;
    let pw = right.w - 28.0;
    let big = (touch * 1.2).floor();
    let ring = Rect::new(px, right.y + 12.0, big, big);
    glass::medallion(ui, ring);
    let inner = (big * 0.6).floor();
    glass_sheet::icon(ui, glass::centred_in(ring, inner, inner), icon, false);
    let name_lines = glass::wrap(ui, name, pw - big - 14.0, 1.0);
    let nl = name_lines.len().min(2);
    let top = ring.y + (big - nl as f32 * lh) / 2.0;
    for (k, l) in name_lines.iter().take(2).enumerate() {
        let l = if k == 1 && name_lines.len() > 2 { glass::fit_bold(ui, &format!("{l} {}", name_lines[2..].join(" ")), pw - big - 14.0, 1.0) } else { l.clone() };
        glass::text_bold(ui, px + big + 14.0, glass::baseline(ui, top + k as f32 * lh, 1.0), &l, glass::INK, 1.0);
    }
    ring.y + big + 12.0
}

/// Lines of text in `area`, wrapped (a line starting with two spaces indented), the right stick and the arrows
/// scrolling them; the offset kept
pub(crate) fn text_pane(ui: &mut UiFrame, scroll: (WidgetId, WidgetId), area: Rect, text: &[(String, [f32; 4])], offset: usize) -> usize {
    let wrapped: Vec<(String, [f32; 4])> = text
        .iter()
        .flat_map(|(t, ink)| {
            let indent = t.starts_with("  ");
            glass::wrap(ui, t.trim_start(), area.w - 60.0, 0.95)
                .into_iter()
                .enumerate()
                .map(move |(k, l)| (if indent || k > 0 { format!("   {l}") } else { l }, *ink))
                .collect::<Vec<_>>()
        })
        .collect();
    glass::scrolled_tinted_lines(ui, scroll, area, &wrapped, offset, 0.95)
}

/// The last answer at the foot's left, up to the pills at `actions_x` ("Working…" while a request is out)
pub(crate) fn foot_answer(ui: &mut UiFrame, s: &glass_sheet::Sheet, actions_x: f32, waiting: bool, result: Option<&(String, bool)>) {
    let (line, ink) = match result {
        _ if waiting => ("Working…".to_string(), glass::INK_SOFT),
        Some((t, good)) => (t.clone(), if *good { glass::GOOD } else { glass::WARN }),
        None => (String::new(), glass::INK_SOFT),
    };
    if !line.is_empty() && !(s.pad_mode && s.bar_rows == 0) {
        let room = (actions_x - s.foot.x - 16.0).max(40.0);
        let lines = glass::wrap(ui, &line, room, 0.95);
        let lh95 = glass::line(ui, 0.95);
        let top = s.foot.y + (s.foot.h - lines.len().min(2) as f32 * lh95) / 2.0;
        for (k, l) in lines.iter().take(2).enumerate() {
            glass::text_bold(ui, s.foot.x + 4.0, glass::baseline(ui, top + k as f32 * lh95, 0.95), l, ink, 0.95);
        }
    }
}

/// A controller's Start (console.rs sends it as Space) this frame
pub(crate) fn start_pressed(ui: &UiFrame) -> bool {
    ui.ctx.pressed_codes.contains(&nostalre_ui::context::PhysicalKeyCode::Space)
}

/// What a box gives, a line each, from its reward group: every item of an `All` subgroup; "One of:" and each item
/// with its chance for the others. `name` names an AegisName
pub fn gives_lines(groups: &[laphine::SubGroup], name: impl Fn(&str) -> String) -> Vec<String> {
    let mut out = Vec::new();
    for g in groups {
        let amount = |n: u16| if n > 1 { format!(" ×{n}") } else { String::new() };
        if g.all || g.items.len() == 1 {
            out.extend(g.items.iter().map(|i| format!("{}{}", name(&i.aegis), amount(i.amount))));
        } else {
            out.push("One of:".into());
            let total: u32 = g.items.iter().map(|i| i.rate).sum();
            for i in &g.items {
                let chance = if total > 0 { 100.0 * f64::from(i.rate) / f64::from(total) } else { 0.0 };
                let chance = if chance >= 1.0 || chance == 0.0 { format!("{chance:.0}%") } else { format!("{chance:.2}%") };
                out.push(format!("  {}{}  {chance}", name(&i.aegis), amount(i.amount)));
            }
        }
    }
    out
}

/// The options an upgrade rolls, a line a slot ("1: ATK 5~45 or ATK % 1~10"), then the extra ones
pub fn option_lines(g: &laphine::OptionGroup) -> Vec<String> {
    let roll = |r: &laphine::OptionRoll| {
        let label = laphine::option_label(&r.option);
        if r.min == r.max { format!("{label} {}", r.max) } else { format!("{label} {}~{}", r.min, r.max) }
    };
    let mut out: Vec<String> = g
        .slots
        .iter()
        .enumerate()
        .map(|(k, s)| format!("  {}: {}", k + 1, s.iter().map(roll).collect::<Vec<_>>().join(" or ")))
        .collect();
    if g.max_random > 0 && !g.random.is_empty() {
        out.push(format!("  Up to {} more of: {}", g.max_random, g.random.iter().map(roll).collect::<Vec<_>>().join(", ")));
    }
    out
}

impl Window for LaphineWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for LaphineWindow {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close_event()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.is_open() {
            return Vec::new();
        }
        self.build_sheet(ui, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::laphine::{GroupItem, OptionGroup, OptionRoll, SubGroup};
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn stack(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Etc,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: format!("Item {item_id}"),
            resource_name: None,
        }
    }

    fn world_cup() -> SynthesisView {
        SynthesisView {
            needs: vec![Need { item_id: 25731, amount: 10 }, Need { item_id: 7109, amount: 50 }],
            required: 2,
            min_refine: 0,
            max_refine: 20,
            gives: vec!["Worldcup Hat of Honor".into()],
        }
    }

    fn frame(win: &mut LaphineWindow, character: &mut Character, w: f32, h: f32) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(w, h);
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui, &mut crate::BuildCtx::test(character, &data))
    }

    #[test]
    fn the_world_cup_scroll_picks_its_materials_in_both_orientations() {
        let mut character = Character::new();
        character.inventory.add_item(stack(2, 23824, 1));
        character.inventory.add_item(stack(3, 25731, 10));
        character.inventory.add_item(stack(4, 7109, 63));
        let mut win = LaphineWindow::default();
        win.open_synthesis(23824, "World Cup Hat of Honor Combination Scroll".into(), world_cup());
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            assert!(frame(&mut win, &mut character, w, h).is_empty());
            assert_eq!(win.picks, vec![3, 4]);
        }
        assert_eq!(win.window(), Some(ServerWindow::LaphineSynthesis));
        assert_eq!(win.on_escape(&mut crate::BuildCtx::test(&mut character, &DataTable::new())).len(), 1);
        assert!(!win.is_open());
    }

    #[test]
    fn a_short_bag_picks_what_it_can() {
        let mut character = Character::new();
        character.inventory.add_item(stack(3, 25731, 10));
        character.inventory.add_item(stack(4, 7109, 20));
        let mut win = LaphineWindow::default();
        win.open_synthesis(23824, "Scroll".into(), world_cup());
        frame(&mut win, &mut character, 1280.0, 720.0);
        assert_eq!(win.picks, vec![3]);
    }

    #[test]
    fn an_upgrade_takes_the_first_target_it_can() {
        let mut character = Character::new();
        let mut worn = stack(5, 13079, 1);
        worn.wear_state = 2;
        character.inventory.add_item(worn);
        character.inventory.add_item(stack(6, 13079, 1));
        let upgrade = Upgrade { result_refine: 7, cards_allowed: true, max_refine: 20, ..Default::default() };
        let mut win = LaphineWindow::default();
        win.open_upgrade(9523, "Metal Refining Ticket".into(), UpgradeView { upgrade, target_ids: vec![13079], target_names: vec!["Metal Dagger".into()], options: vec![] });
        frame(&mut win, &mut character, 1280.0, 720.0);
        assert_eq!(win.target, Some(6));
        frame(&mut win, &mut character, 430.0, 900.0);
        assert_eq!(win.window(), Some(ServerWindow::LaphineUpgrade));
    }

    #[test]
    fn gives_and_options_read_short() {
        let groups = vec![
            SubGroup { all: true, items: vec![GroupItem { aegis: "Glory_FB_Hat".into(), amount: 1, rate: 0 }] },
            SubGroup {
                all: false,
                items: vec![GroupItem { aegis: "Apple".into(), amount: 5, rate: 3 }, GroupItem { aegis: "Banana".into(), amount: 1, rate: 1 }],
            },
        ];
        let lines = gives_lines(&groups, |a| a.replace('_', " "));
        assert_eq!(lines, vec!["Glory FB Hat", "One of:", "  Apple ×5  75%", "  Banana  25%"]);
        let g = OptionGroup {
            slots: vec![vec![OptionRoll { option: "VAR_ATTPOWER".into(), min: 5, max: 45 }, OptionRoll { option: "VAR_ATKPERCENT".into(), min: 1, max: 10 }]],
            max_random: 1,
            random: vec![OptionRoll { option: "VAR_STRAMOUNT".into(), min: 2, max: 2 }],
        };
        assert_eq!(option_lines(&g), vec!["  1: ATK 5~45 or ATK % 1~10", "  Up to 1 more of: STR 2"]);
    }
}
