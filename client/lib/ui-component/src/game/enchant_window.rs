//! rf (d57m): the enchant window (rAthena's ZC_UI_OPEN_V3 type 10, `item_enchant(<table>)`): Torus the Enchant
//! Researcher (rgsr_in, OS weapons), the Spring Regulator and the Snow Flower enchant items. lx's glass shell
//! (laphine_window.rs): the bag items the table works on (those the server would refuse dim, with why); for the pick
//! what it can do, a row each: a random enchant into the next slot, each upgrade of an enchant it has, each perfect
//! enchant, a reset; and for the chosen one the enchants it may give (with their shares), the slots now and the cost
//! with have / need. The rules are rAthena's (nostalre_game::enchant): the button is on only for what the server takes
//! (it answers nothing to a refused request). The server ends the window's state with its answer, so after one the
//! window shows what happened and only closes. Closing (Cancel, ✕, B) sends the close (0x0ba0).

use crate::game::laphine_window::{Panes, RowLine, box_head, foot_answer, item_row, panes, start_pressed, text_pane};
use crate::glass;
use crate::glass_sheet;
use crate::helper::format::format_thousands;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::data_table::DataTable;
use nostalre_game::enchant::{self, Action, Blocked, Cost, EnchantTable, SURE};
use nostalre_game::event::{GameEvent, ServerWindow};
use nostalre_game::item::Item;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use std::collections::HashMap;

pub const ENCHANT_WINDOW_ID: WidgetId = WidgetId(16600);
const CLOSE_ID: WidgetId = WidgetId(16601);
const ACTION_BASE: u32 = 16602; // 16602..16603
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(16604), WidgetId(16605));
const TEXT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16606), WidgetId(16607));
const ACT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16608), WidgetId(16609));
const ROW_BASE: u32 = 16610; // 16610..16639
const ACT_BASE: u32 = 16640; // 16640..16669
const MAX_ROWS: usize = 30;

/// An enchant table, resolved by the client
#[derive(Debug, Clone, Default)]
pub struct EnchantView {
    pub table: EnchantTable,
    /// The target items' ids and card slots (the item db's `Slots`)
    pub targets: Vec<(u32, u8)>,
    /// The targets' names (for "Works on" while none is in the bag)
    pub target_names: Vec<String>,
    /// Every AegisName the table names (lowercase) to its id
    pub ids: HashMap<String, u32>,
}

impl EnchantView {
    fn id(&self, aegis: &str) -> u32 {
        self.ids.get(&aegis.to_lowercase()).copied().unwrap_or(0)
    }

    fn aegis_of(&self, id: u32) -> Option<&str> {
        self.ids.iter().find(|(_, v)| **v == id).map(|(k, _)| k.as_str())
    }

    fn card_slots(&self, item_id: u32) -> u8 {
        self.targets.iter().find(|(id, _)| *id == item_id).map_or(0, |(_, s)| *s)
    }

    fn materials(&self, cost: &Cost) -> Vec<(u32, u16)> {
        cost.materials.iter().map(|(a, n)| (self.id(a), *n)).collect()
    }
}

/// One thing the window can do to the picked item
#[derive(Debug, Clone)]
struct Act {
    action: Action,
    title: String,
    note: String,
    /// The verb on the button
    verb: &'static str,
    /// What it may give and what it costs, a line each
    detail: Vec<(String, [f32; 4])>,
    /// It can be paid
    ok: bool,
}

#[derive(Default)]
pub struct EnchantWindow {
    view: Option<EnchantView>,
    /// The bag item picked
    target: Option<u16>,
    auto_done: bool,
    /// The action picked (its place in the item's list)
    act: usize,
    /// A request is out
    pub waiting: bool,
    /// The request out: (bag index, what it does), for the answer
    pub sent: Option<(u16, enchant::Done)>,
    /// The server answered (its state is over): the window only shows what happened
    pub finished: bool,
    list_offset: usize,
    act_offset: usize,
    text_offset: usize,
    actions_x: f32,
    /// The last answer in words, shown in the foot: (text, good)
    pub result: Option<(String, bool)>,
}

fn refined_name(item: &Item) -> String {
    if item.refining_level > 0 { format!("+{} {}", item.refining_level, item.name) } else { item.name.clone() }
}

/// "12%", "0.25%"
fn percent(p: f64) -> String {
    if p >= 1.0 || p == 0.0 { format!("{p:.0}%") } else { format!("{p:.2}%") }
}

impl EnchantWindow {
    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    /// The window shown (for the close request), None while closed
    pub fn window(&self) -> Option<ServerWindow> {
        self.view.as_ref().map(|_| ServerWindow::Enchant)
    }

    /// The table's id (the lua index the server opened it with)
    pub fn table_id(&self) -> u64 {
        self.view.as_ref().map_or(0, |v| v.table.id)
    }

    /// The card slots of `item_id` as the table's view knows them
    pub fn card_slots(&self, item_id: u32) -> u8 {
        self.view.as_ref().map_or(0, |v| v.card_slots(item_id))
    }

    pub fn open(&mut self, view: EnchantView) {
        *self = Self { view: Some(view), ..Default::default() };
    }

    pub fn close(&mut self) {
        self.view = None;
        self.waiting = false;
    }

    fn close_event(&mut self) -> Vec<GameEvent> {
        let window = self.window();
        self.close();
        window.map(|window| GameEvent::RequestLaphineClose { window }).into_iter().collect()
    }

    /// The bag items the table works on: those it takes first, then the rest with why not
    fn rows<'a>(v: &EnchantView, bag: &'a [Item]) -> Vec<(&'a Item, Option<Blocked>)> {
        let mut rows: Vec<(&Item, Option<Blocked>)> = bag
            .iter()
            .filter(|i| v.targets.iter().any(|(id, _)| *id == i.item_id))
            .map(|i| (i, enchant::base_block(&v.table, i)))
            .collect();
        rows.sort_by_key(|(i, b)| (b.is_some(), i.index));
        rows
    }

    /// A cost in a few words ("100,000z · Gray Shard ×10") and a line each with have / need; whether it can be paid
    fn cost_lines(v: &EnchantView, cost: &Cost, zeny: i64, bag: &[Item], data: &DataTable) -> (String, Vec<(String, [f32; 4])>, bool) {
        let mats = v.materials(cost);
        let short = enchant::cost_short(cost.zeny, &mats, zeny, bag);
        let mut words: Vec<String> = Vec::new();
        let mut lines = Vec::new();
        if cost.zeny > 0 {
            words.push(format!("{}z", format_thousands(i64::from(cost.zeny))));
            let ink = if zeny < i64::from(cost.zeny) { glass::WARN } else { glass::INK_SOFT };
            lines.push((format!("  Zeny  {}", format_thousands(i64::from(cost.zeny))), ink));
        }
        for &(id, n) in &mats {
            let name = data.item_name_for(id, true);
            words.push(if n > 1 { format!("{name} ×{n}") } else { name.clone() });
            let have = nostalre_game::reform::first_stack(bag, id);
            let ink = if have < i32::from(n) { glass::WARN } else { glass::INK_SOFT };
            lines.push((format!("  {name}  {have} / {n}"), ink));
        }
        if words.is_empty() {
            words.push("Free".into());
        }
        (words.join(" · "), lines, short.is_empty())
    }

    /// What the window can do to `item`, in the order shown
    fn acts(v: &EnchantView, item: &Item, zeny: i64, bag: &[Item], data: &DataTable) -> Vec<Act> {
        let t = &v.table;
        let card_slots = v.card_slots(item.item_id);
        let mut out = Vec::new();
        // the perfect enchants come after the upgrades (a table may list dozens)
        let mut perfect = Vec::new();
        let paid = |cost: &Cost, detail: &mut Vec<(String, [f32; 4])>| {
            let (words, lines, ok) = Self::cost_lines(v, cost, zeny, bag, data);
            detail.push(("Cost".into(), glass::INK));
            detail.extend(lines);
            if !ok {
                detail.push(("Not enough to pay.".into(), glass::WARN));
            }
            (words, ok)
        };
        if let Some(slot) = enchant::next_slot(t, item, card_slots)
            && let Some(s) = t.slot(slot)
        {
            if let Some(list) = s.enchants_for(item.grade).filter(|l| !l.is_empty()) {
                let mut detail = vec![(format!("Slot {} gets one of:", slot + 1), glass::INK)];
                let shares = enchant::shares(list);
                let mut ranked: Vec<(usize, f64)> = shares.iter().copied().enumerate().collect();
                ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
                detail.extend(ranked.iter().map(|&(k, p)| (format!("  {}  {}", data.item_name_for(v.id(&list[k].0), true), percent(p)), glass::INK_SOFT)));
                let chance = s.total_chance();
                if chance < SURE {
                    detail.push((format!("Works {}; the cost is paid either way.", percent(f64::from(chance) / 1000.0)), glass::WARN));
                }
                let (words, ok) = paid(&s.cost, &mut detail);
                out.push(Act { action: Action::Random, title: "Random enchant".into(), note: format!("Slot {} · {words}", slot + 1), verb: "Enchant", detail, ok });
            }
            for p in &s.perfect {
                let id = v.id(&p.item);
                let name = data.item_name_for(id, true);
                let mut detail = vec![(format!("Slot {} gets {name}.", slot + 1), glass::INK)];
                let (words, ok) = paid(&p.cost, &mut detail);
                perfect.push(Act { action: Action::Perfect(id), title: name, note: format!("Slot {} · {words}", slot + 1), verb: "Enchant", detail, ok });
            }
        }
        for slot in enchant::enchanted_slots(t, item, card_slots) {
            let Some(s) = t.slot(slot) else { continue };
            let now = item.slot[usize::from(slot)];
            let Some(u) = v.aegis_of(now).and_then(|a| s.upgrade_of(a)) else { continue };
            let (from, to) = (data.item_name_for(now, true), data.item_name_for(v.id(&u.to), true));
            let mut detail = vec![(format!("Slot {}: {from} becomes {to}.", slot + 1), glass::INK)];
            let (words, ok) = paid(&u.cost, &mut detail);
            out.push(Act { action: Action::Upgrade(slot), title: format!("{from} → {to}"), note: format!("Slot {} · {words}", slot + 1), verb: "Upgrade", detail, ok });
        }
        out.extend(perfect);
        if let Some(r) = t.reset.as_ref().filter(|r| r.chance > 0)
            && !enchant::enchanted_slots(t, item, card_slots).is_empty()
        {
            let mut detail = vec![("Takes every enchant off.".to_string(), glass::INK)];
            if r.chance < SURE {
                detail.push((format!("Works {}; the cost is paid either way.", percent(f64::from(r.chance) / 1000.0)), glass::WARN));
            }
            let (words, ok) = paid(&r.cost, &mut detail);
            out.push(Act { action: Action::Reset, title: "Remove enchants".into(), note: words, verb: "Remove", detail, ok });
        }
        out
    }

    /// The item's enchant slots now, a line each
    fn slot_lines(v: &EnchantView, item: &Item, data: &DataTable) -> Vec<(String, [f32; 4])> {
        let card_slots = v.card_slots(item.item_id);
        let mut slots: Vec<u8> = v.table.order.clone();
        slots.sort_unstable();
        let mut out = vec![("Enchants now".to_string(), glass::INK)];
        for s in slots.into_iter().filter(|&s| s >= card_slots && usize::from(s) < enchant::MAX_SLOTS) {
            let id = item.slot[usize::from(s)];
            let what = if id == 0 { "empty".to_string() } else { data.item_name_for(id, true) };
            out.push((format!("  Slot {}  {what}", s + 1), if id == 0 { glass::INK_FAINT } else { glass::INK_SOFT }));
        }
        out
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let Some(view) = self.view.clone() else { return Vec::new() };
        let bag: Vec<Item> = ctx.character.inventory.all_items().to_vec();
        let zeny = i64::from(ctx.character.inventory.zeny);
        let pad: [(&[G], &str); 3] = [(&[G::A], "Pick"), (&[G::RStick], "Scroll"), (&[G::Menu], "Go")];
        let s = glass_sheet::open_hinted(ui, ENCHANT_WINDOW_ID, "Enchant", (1000.0, 620.0), &pad);
        let touch = s.touch;
        let rows = Self::rows(&view, &bag);
        let Panes { left, right, row_h, lh, upright } = panes(ui, s.content, touch, rows.len());
        let mut events = Vec::new();

        if !self.finished && (!self.auto_done || self.target.is_some_and(|t| !rows.iter().any(|(i, b)| i.index == t && b.is_none()))) {
            self.auto_done = true;
            self.target = rows.iter().find(|(_, b)| b.is_none()).map(|(i, _)| i.index);
            self.act = 0;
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
            let filled = item.slot.iter().skip(usize::from(view.card_slots(item.item_id))).filter(|&&c| c != 0).count();
            let (note, note_ink) = match blocked {
                Some(b) => (b.words(), glass::WARN),
                None if filled > 0 => (format!("{filled} enchant{}", if filled == 1 { "" } else { "s" }), glass::INK_SOFT),
                None => ("No enchants".to_string(), glass::INK_SOFT),
            };
            let line = RowLine { icon: item.icon_path(), name: &refined_name(item), note: &note, note_ink, dim: blocked.is_some(), on, right: None };
            item_row(ui, r, lh, &line);
            if tapped && blocked.is_none() && !self.waiting && !self.finished && self.target != Some(item.index) {
                self.target = Some(item.index);
                self.act = 0;
                self.act_offset = 0;
                self.text_offset = 0;
            }
        }

        let picked: Option<&Item> = self.target.and_then(|t| rows.iter().find(|(i, b)| i.index == t && (b.is_none() || self.finished))).map(|(i, _)| *i);
        let acts = match picked {
            Some(item) if !self.finished => Self::acts(&view, item, zeny, &bag, ctx.data),
            _ => Vec::new(),
        };
        if self.act >= acts.len() {
            self.act = 0;
        }

        // the pick's head, what it can do, the chosen one's detail
        let px = right.x + 14.0;
        let pw = right.w - 28.0;
        let mut y = match picked {
            Some(item) if !upright => box_head(ui, right, touch, lh, item.icon_path(), &refined_name(item)),
            _ => right.y + 10.0,
        };
        if !acts.is_empty() {
            y = glass_sheet::caption(ui, px, y, "Choose");
            let avail = right.y + right.h - y - 8.0;
            let want = acts.len() as f32 * (row_h + 6.0);
            // most of the pane (the detail scrolls), two rows at least when there are two
            let h = want.min((avail * 0.6).max(2.0 * (row_h + 6.0))).min(avail - 2.0 * lh).max(row_h).floor();
            let area = Rect::new(right.x + 8.0, y, right.w - 16.0, h);
            let mut offset = self.act_offset;
            let shown = glass_sheet::rows(ui, ACT_SCROLL, ACT_BASE, MAX_ROWS, area, row_h, &mut offset, acts.len(), Some(self.act));
            self.act_offset = offset;
            for (i, r, tapped, _, _) in shown {
                let a = &acts[i];
                let icon = match a.action {
                    Action::Perfect(id) => ctx.data.item_icon_path(id),
                    _ => picked.and_then(|p| p.icon_path()),
                };
                let note_ink = if a.ok { glass::INK_SOFT } else { glass::WARN };
                let line = RowLine { icon, name: &a.title, note: &a.note, note_ink, dim: !a.ok, on: i == self.act, right: None };
                item_row(ui, r, lh, &line);
                if tapped && !self.waiting && self.act != i {
                    self.act = i;
                    self.text_offset = 0;
                }
            }
            y = area.y + area.h + 8.0;
        }
        let mut text: Vec<(String, [f32; 4])> = Vec::new();
        let caption = match (picked, acts.get(self.act)) {
            (Some(item), Some(a)) => {
                text.extend(a.detail.iter().cloned());
                text.extend(Self::slot_lines(&view, item, ctx.data));
                "Details"
            }
            (Some(item), None) => {
                text.extend(Self::slot_lines(&view, item, ctx.data));
                if !self.finished {
                    text.push(("Nothing more to do with this item here.".into(), glass::INK_SOFT));
                }
                if upright { "Item" } else { "Details" }
            }
            (None, _) => {
                text.extend(view.target_names.iter().map(|n| (n.clone(), glass::INK_SOFT)));
                "Works on"
            }
        };
        let y = glass_sheet::caption(ui, px, y, caption);
        let area = Rect::new(px, y, pw, right.y + right.h - 8.0 - y);
        self.text_offset = text_pane(ui, TEXT_SCROLL, area, &text, self.text_offset);

        let act = acts.get(self.act);
        let can_go = !self.finished && !self.waiting && act.is_some_and(|a| a.ok);
        let verb = act.map_or("Enchant", |a| a.verb);
        let cancel = if self.finished { "Close" } else { "Cancel" };
        let labels = [(WidgetId(ACTION_BASE), cancel, false, true), (WidgetId(ACTION_BASE + 1), verb, true, can_go)];
        let (tapped, start) = s.actions(ui, &labels);
        self.actions_x = start;
        let go = match tapped {
            Some(0) => {
                events.extend(self.close_event());
                return events;
            }
            Some(1) => can_go,
            _ => can_go && start_pressed(ui),
        };
        if let (Some(item), Some(a)) = (picked.filter(|_| go), act) {
            let card_slots = view.card_slots(item.item_id);
            let done = match a.action {
                Action::Random | Action::Perfect(_) => enchant::next_slot(&view.table, item, card_slots).map(|slot| enchant::Done::Enchant { slot }),
                Action::Upgrade(slot) => Some(enchant::Done::Upgrade { slot }),
                Action::Reset => Some(enchant::Done::Reset),
            };
            if let Some(done) = done {
                events.push(GameEvent::RequestEnchant { table: view.table.id, index: item.index, action: a.action });
                self.sent = Some((item.index, done));
                self.waiting = true;
                self.result = None;
            }
        }
        foot_answer(ui, &s, self.actions_x, self.waiting, self.result.as_ref());
        s.hints(ui, self.actions_x, &pad, "");
        if s.close(ui, CLOSE_ID) {
            events.extend(self.close_event());
        }
        events
    }

    /// The server's answer: the window shows it and only closes from now on
    pub fn answered(&mut self, line: String, good: bool) {
        self.waiting = false;
        self.finished = true;
        self.result = Some((line, good));
        self.text_offset = 0;
    }
}

impl Window for EnchantWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for EnchantWindow {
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
    use nostalre_game::enchant::EnchantDb;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    const TABLE: &str = "Body:\n  - Id: 33\n    TargetItems:\n      Beam_Claymore_AD: true\n    Reset:\n      Chance: 100000\n      Price: 500000\n    Order:\n      - Slot: 3\n      - Slot: 2\n    Slots:\n      - Slot: 3\n        Price: 1000\n        Materials:\n          - Material: Evt02\n            Amount: 5\n        Enchants:\n          - Enchantgrade: 0\n            Items:\n              - Item: Sharp1\n                Chance: 3000\n              - Item: Hit1\n                Chance: 1000\n        PerfectEnchants:\n          - Item: Sharp1\n            Price: 100000\n            Materials:\n              - Material: Evt02\n                Amount: 20\n        Upgrades:\n          - Enchant: Sharp1\n            Upgrade: Sharp2\n            Price: 200000\n      - Slot: 2\n        PerfectEnchants:\n          - Item: Hit1\n            Price: 100\n";

    fn stack(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Weapon,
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

    fn view() -> EnchantView {
        let table = EnchantDb::from_text(TABLE).table(33).cloned().unwrap();
        let ids = [("beam_claymore_ad", 500000), ("evt02", 6000), ("sharp1", 4001), ("sharp2", 4002), ("hit1", 4003)]
            .into_iter()
            .map(|(a, i)| (a.to_string(), i))
            .collect();
        EnchantView { table, targets: vec![(500000, 0)], target_names: vec!["Beam Claymore-AD".into()], ids }
    }

    fn frame(win: &mut EnchantWindow, character: &mut Character, w: f32, h: f32, space: bool) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(w, h);
        if space {
            ctx.pressed_codes.push(nostalre_ui::context::PhysicalKeyCode::Space);
        }
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui, &mut crate::BuildCtx::test(character, &data))
    }

    #[test]
    fn the_actions_follow_the_table_and_the_item() {
        let data = DataTable::new();
        let v = view();
        let bag = vec![stack(3, 6000, 30)];
        let mut sword = stack(4, 500000, 1);
        let acts = EnchantWindow::acts(&v, &sword, 1_000_000, &bag, &data);
        let kinds: Vec<Action> = acts.iter().map(|a| a.action).collect();
        assert_eq!(kinds, vec![Action::Random, Action::Perfect(4001)]);
        assert!(acts.iter().all(|a| a.ok));
        // slot 4 enchanted with Sharp1: slot 3's perfect enchant, Sharp1's upgrade, the reset
        sword.slot[3] = 4001;
        let acts = EnchantWindow::acts(&v, &sword, 150_000, &bag, &data);
        let kinds: Vec<(Action, bool)> = acts.iter().map(|a| (a.action, a.ok)).collect();
        assert_eq!(kinds, vec![(Action::Upgrade(3), false), (Action::Perfect(4003), true), (Action::Reset, false)]);
        // full: only the upgrade and the reset
        sword.slot[2] = 4003;
        let acts = EnchantWindow::acts(&v, &sword, 1_000_000, &bag, &data);
        assert_eq!(acts.iter().map(|a| a.action).collect::<Vec<_>>(), vec![Action::Upgrade(3), Action::Reset]);
    }

    #[test]
    fn start_sends_the_chosen_action_in_both_orientations_then_the_answer_ends_it() {
        let mut character = Character::new();
        character.inventory.add_item(stack(3, 6000, 30));
        let mut worn = stack(5, 500000, 1);
        worn.wear_state = 2;
        character.inventory.add_item(worn);
        character.inventory.add_item(stack(4, 500000, 1));
        character.inventory.zeny = 1_000_000;
        let mut win = EnchantWindow::default();
        win.open(view());
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            assert!(frame(&mut win, &mut character, w, h, false).is_empty());
            assert_eq!(win.target, Some(4));
        }
        let ev = frame(&mut win, &mut character, 430.0, 900.0, true);
        assert!(matches!(ev[..], [GameEvent::RequestEnchant { table: 33, index: 4, action: Action::Random }]));
        assert_eq!(win.sent, Some((4, enchant::Done::Enchant { slot: 3 })));
        win.answered("Enchanted: Sharp1".into(), true);
        assert!(frame(&mut win, &mut character, 1280.0, 720.0, true).is_empty());
        assert_eq!(win.window(), Some(ServerWindow::Enchant));
        assert_eq!(win.on_escape(&mut crate::BuildCtx::test(&mut character, &DataTable::new())).len(), 1);
        assert!(!win.is_open());
    }
}
