//! rf (d57m): the Item Reform window (rAthena's ZC_OPEN_REFORM_UI 0x0b8f), for an `item_reform()` box or a Regenschirm
//! researcher. lx's glass shell (laphine_window.rs): the bag items the reform works on (those the server would refuse
//! dim, with why), and for the pick what it becomes, the refine after, what happens to cards, options and grade, and
//! the materials with have / need. Reform sends CZ_ITEM_REFORM; the rules are rAthena's (nostalre_game::reform), and the
//! button is on only for what the server takes (it answers nothing to a refused request). Closing (Cancel, ✕, B)
//! sends the close (0x0b90), which ends the server's busy state.

use crate::game::laphine_window::{Panes, RowLine, box_head, foot_answer, item_row, panes, start_pressed, text_pane};
use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::{GameEvent, ServerWindow};
use nostalre_game::item::Item;
use nostalre_game::laphine::Blocked;
use nostalre_game::reform::{ReformBase, material_rows};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const REFORM_WINDOW_ID: WidgetId = WidgetId(16500);
const CLOSE_ID: WidgetId = WidgetId(16501);
const ACTION_BASE: u32 = 16502; // 16502..16503
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(16504), WidgetId(16505));
const TEXT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16506), WidgetId(16507));
const ROW_BASE: u32 = 16510; // 16510..16539
const MAX_ROWS: usize = 30;

/// One base item of the reform, resolved by the client
#[derive(Debug, Clone, Default)]
pub struct ReformTarget {
    pub base_id: u32,
    pub base: Option<ReformBase>,
    pub result_id: u32,
    /// (item id, amount)
    pub materials: Vec<(u32, u16)>,
    /// The options it rolls, a line each (laphine_window::option_lines); empty when it rolls none
    pub options: Vec<String>,
}

/// The reform, resolved by the client
#[derive(Debug, Clone, Default)]
pub struct ReformView {
    pub targets: Vec<ReformTarget>,
    /// The base items' names (for "Works on" while none is picked)
    pub target_names: Vec<String>,
}

#[derive(Default)]
pub struct ReformWindow {
    view: Option<ReformView>,
    box_id: u32,
    box_name: String,
    /// The picked item (bag index)
    target: Option<u16>,
    auto_done: bool,
    /// A request is out; the answer re-enables the action
    pub waiting: bool,
    list_offset: usize,
    text_offset: usize,
    actions_x: f32,
    /// The last answer in words, shown in the foot: (text, good)
    pub result: Option<(String, bool)>,
}

fn refined_name(item: &Item) -> String {
    if item.refining_level > 0 { format!("+{} {}", item.refining_level, item.name) } else { item.name.clone() }
}

impl ReformWindow {
    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    pub fn box_id(&self) -> u32 {
        self.box_id
    }

    /// The window shown (for the close request), None while closed
    pub fn window(&self) -> Option<ServerWindow> {
        self.view.as_ref().map(|_| ServerWindow::ItemReform)
    }

    pub fn open(&mut self, box_id: u32, box_name: String, view: ReformView) {
        *self = Self { view: Some(view), box_id, box_name, ..Default::default() };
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

    /// The bag items the reform works on: those it takes first, then the rest with why not
    fn rows<'a>(v: &'a ReformView, bag: &'a [Item]) -> Vec<(&'a Item, &'a ReformTarget, Option<Blocked>)> {
        let mut rows: Vec<(&Item, &ReformTarget, Option<Blocked>)> = bag
            .iter()
            .filter_map(|i| v.targets.iter().find(|t| t.base_id == i.item_id).map(|t| (i, t)))
            .map(|(i, t)| (i, t, t.base.as_ref().and_then(|b| b.block(i))))
            .collect();
        rows.sort_by_key(|(i, _, w)| (w.is_some(), i.index));
        rows
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let Some(view) = self.view.clone() else { return Vec::new() };
        let bag: Vec<Item> = ctx.character.inventory.all_items().to_vec();
        let pad: [(&[G], &str); 3] = [(&[G::A], "Pick"), (&[G::RStick], "Scroll"), (&[G::Menu], "Reform")];
        let s = glass_sheet::open_hinted(ui, REFORM_WINDOW_ID, "Item Reform", (1000.0, 620.0), &pad);
        let touch = s.touch;
        let rows = Self::rows(&view, &bag);
        let Panes { left, right, row_h, lh, .. } = panes(ui, s.content, touch, rows.len());
        let mut events = Vec::new();

        if !self.auto_done || self.target.is_some_and(|t| !rows.iter().any(|(i, _, w)| i.index == t && w.is_none())) {
            self.auto_done = true;
            self.target = rows.iter().find(|(_, _, w)| w.is_none()).map(|(i, _, _)| i.index);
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
            let (item, t, why) = rows[i];
            let on = self.target == Some(item.index);
            let (note, note_ink) = match why {
                Some(w) => (w.words(), glass::WARN),
                None => (format!("→ {}", ctx.data.item_name_for(t.result_id, true)), glass::INK_SOFT),
            };
            let line = RowLine { icon: item.icon_path(), name: &refined_name(item), note: &note, note_ink, dim: why.is_some(), on, right: None };
            item_row(ui, r, lh, &line);
            if tapped && why.is_none() && !self.waiting {
                self.target = Some(item.index);
                self.text_offset = 0;
            }
        }

        let picked = self.target.and_then(|t| rows.iter().find(|(i, _, w)| i.index == t && w.is_none())).map(|(i, t, _)| (*i, *t));
        let mut text: Vec<(String, [f32; 4])> = Vec::new();
        let caption;
        let mut short = false;
        match picked {
            Some((item, t)) => {
                caption = "What happens";
                text.push((format!("Becomes  {}", ctx.data.item_name_for(t.result_id, true)), glass::INK));
                if let Some(b) = &t.base {
                    let after = b.refine_after(item.refining_level);
                    let refine = if after == item.refining_level { format!("+{after} kept") } else { format!("+{} → +{after}", item.refining_level) };
                    text.push((format!("Refine  {refine}"), if after < item.refining_level { glass::WARN } else { glass::INK }));
                    let has_cards = item.slot.iter().any(|&c| c != 0);
                    if b.clear_slots && has_cards {
                        text.push(("Cards and enchants  removed".into(), glass::WARN));
                    } else if has_cards {
                        text.push(("Cards  kept".into(), glass::INK));
                    }
                    if t.options.is_empty() {
                        text.push(("Random options  kept".into(), glass::INK));
                    } else {
                        text.push(("Random options  rolled anew:".into(), glass::INK));
                        text.extend(t.options.iter().map(|o| (o.clone(), glass::INK_SOFT)));
                    }
                    if b.remove_grade && item.grade > 0 {
                        text.push(("Grade  removed".into(), glass::WARN));
                    }
                }
                let mats = material_rows(&t.materials, &bag);
                if mats.is_empty() {
                    text.push(("Materials  none".into(), glass::INK));
                } else {
                    text.push(("Materials".into(), glass::INK));
                    for m in &mats {
                        let name = ctx.data.item_name_for(m.item_id, true);
                        let ink = if m.short() { glass::WARN } else { glass::INK_SOFT };
                        text.push((format!("  {name}  {} / {}", m.have, m.amount), ink));
                    }
                }
                short = mats.iter().any(|m| m.short());
                if short {
                    text.push(("Not enough materials.".into(), glass::WARN));
                }
            }
            None => {
                caption = "Works on";
                text.extend(view.target_names.iter().map(|n| (n.clone(), glass::INK_SOFT)));
            }
        }
        let y = box_head(ui, right, touch, lh, ctx.data.item_icon_path(self.box_id), &self.box_name);
        let y = glass_sheet::caption(ui, right.x + 14.0, y, caption);
        let area = Rect::new(right.x + 14.0, y, right.w - 28.0, right.y + right.h - 8.0 - y);
        self.text_offset = text_pane(ui, TEXT_SCROLL, area, &text, self.text_offset);

        let can_go = picked.is_some() && !short && !self.waiting;
        let labels = [(WidgetId(ACTION_BASE), "Cancel", false, true), (WidgetId(ACTION_BASE + 1), "Reform", true, can_go)];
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
        if let Some((item, _)) = picked.filter(|_| go) {
            events.push(GameEvent::RequestItemReform { box_id: self.box_id, index: item.index });
            self.waiting = true;
            self.result = None;
        }
        foot_answer(ui, &s, self.actions_x, self.waiting, self.result.as_ref());
        s.hints(ui, self.actions_x, &pad, "");
        if s.close(ui, CLOSE_ID) {
            events.extend(self.close_event());
        }
        events
    }
}

impl Window for ReformWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for ReformWindow {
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
    use nostalre_game::reform::ReformDb;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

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

    fn frame(win: &mut ReformWindow, character: &mut Character, w: f32, h: f32, space: bool) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(w, h);
        if space {
            ctx.pressed_codes.push(nostalre_ui::context::PhysicalKeyCode::Space);
        }
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui, &mut crate::BuildCtx::test(character, &data))
    }

    const DB: &str = "Body:\n  - Item: Thanos_W_Reform_1\n    BaseItems:\n      - BaseItem: Thanos_Sword\n        MinimumRefine: 9\n        Materials:\n          - Material: Gray_Shard\n            Amount: 10\n        ResultItem: Thanos_Sword_LT\n        ChangeRefine: -5\n";

    fn lower() -> ReformView {
        let base = ReformDb::from_text(DB).reform("Thanos_W_Reform_1").unwrap().base("Thanos_Sword").cloned();
        ReformView {
            targets: vec![ReformTarget { base_id: 13441, base, result_id: 500030, materials: vec![(6000, 10)], options: vec![] }],
            target_names: vec!["Thanos Sword".into()],
        }
    }

    #[test]
    fn the_reform_takes_the_first_item_it_can_in_both_orientations() {
        let mut character = Character::new();
        character.inventory.add_item(stack(3, 13441, 1));
        let mut good = stack(4, 13441, 1);
        good.refining_level = 9;
        character.inventory.add_item(good);
        character.inventory.add_item(stack(5, 6000, 10));
        let mut win = ReformWindow::default();
        win.open(100591, "Thanos Weapon Reform Cube (Lower)".into(), lower());
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            assert!(frame(&mut win, &mut character, w, h, false).is_empty());
            assert_eq!(win.target, Some(4));
        }
        // Start reforms the pick
        let ev = frame(&mut win, &mut character, 1280.0, 720.0, true);
        assert!(matches!(ev[..], [GameEvent::RequestItemReform { box_id: 100591, index: 4 }]));
        assert!(win.waiting);
        assert_eq!(win.on_escape(&mut crate::BuildCtx::test(&mut character, &DataTable::new())).len(), 1);
        assert!(!win.is_open());
    }

    #[test]
    fn short_materials_or_a_low_refine_send_nothing() {
        let mut character = Character::new();
        let mut good = stack(4, 13441, 1);
        good.refining_level = 9;
        character.inventory.add_item(good);
        character.inventory.add_item(stack(5, 6000, 9));
        let mut win = ReformWindow::default();
        win.open(100591, "Cube".into(), lower());
        assert!(frame(&mut win, &mut character, 1280.0, 720.0, true).is_empty());
        assert_eq!(win.target, Some(4));
        let mut character = Character::new();
        character.inventory.add_item(stack(3, 13441, 1));
        character.inventory.add_item(stack(5, 6000, 10));
        win.open(100591, "Cube".into(), lower());
        assert!(frame(&mut win, &mut character, 430.0, 900.0, true).is_empty());
        assert_eq!(win.target, None);
    }
}
