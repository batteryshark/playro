//! rf (d57m): the grade enchant window (rAthena's ZC_UI_OPEN type 8, `enchantgradeui`: Sratos in the grade shop,
//! Suribell in the Eden market). lx's glass shell (laphine_window.rs): the bag items that can take a grade (the item
//! db's `Gradable`), and for the pick what the server says it takes (ZC_GRADE_ENCHANT_MATERIAL_LIST, asked for with
//! CZ_GRADE_ENCHANT_SELECT_EQUIPMENT on each pick): its chance, the ways to do it (a material, an amount, zeny; may
//! break), the blessing steps that raise the chance. Enhance sends CZ_GRADE_ENCHANT_REQUEST; the window stays for more
//! (the server keeps it open) and asks again after each answer. Closing (Cancel, ✕, B) sends the close (0x0b5c).

use crate::game::laphine_window::{Panes, RowLine, box_head, foot_answer, item_row, panes, start_pressed, text_pane};
use crate::glass;
use crate::glass_sheet;
use crate::helper::format::format_thousands;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::enchant::{GradeMaterials, MAX_GRADE, grade_letter};
use nostalre_game::event::{GameEvent, ServerWindow};
use nostalre_game::item::Item;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use std::collections::HashSet;

pub const GRADE_WINDOW_ID: WidgetId = WidgetId(16700);
const CLOSE_ID: WidgetId = WidgetId(16701);
const ACTION_BASE: u32 = 16702; // 16702..16703
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(16704), WidgetId(16705));
const TEXT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16706), WidgetId(16707));
const OPT_SCROLL: (WidgetId, WidgetId) = (WidgetId(16708), WidgetId(16709));
const ROW_BASE: u32 = 16710; // 16710..16739
const OPT_BASE: u32 = 16740; // 16740..16769
const MAX_ROWS: usize = 30;

#[derive(Default)]
pub struct GradeWindow {
    /// The item ids that take a grade (the item db's `Gradable`); None while closed
    gradable: Option<HashSet<u32>>,
    target: Option<u16>,
    /// The pick changed: its materials are to be asked for
    ask: bool,
    /// What the server said the pick takes
    materials: Option<GradeMaterials>,
    /// The option picked and the blessing steps
    option: usize,
    steps: u32,
    pub waiting: bool,
    list_offset: usize,
    opt_offset: usize,
    text_offset: usize,
    actions_x: f32,
    pub result: Option<(String, bool)>,
}

fn named(item: &Item) -> String {
    let grade = if item.grade > 0 { format!(" [{}]", grade_letter(item.grade)) } else { String::new() };
    if item.refining_level > 0 { format!("+{} {}{grade}", item.refining_level, item.name) } else { format!("{}{grade}", item.name) }
}

impl GradeWindow {
    pub fn is_open(&self) -> bool {
        self.gradable.is_some()
    }

    pub fn window(&self) -> Option<ServerWindow> {
        self.gradable.as_ref().map(|_| ServerWindow::GradeEnchant)
    }

    pub fn open(&mut self, gradable: HashSet<u32>) {
        *self = Self { gradable: Some(gradable), ..Default::default() };
    }

    pub fn close(&mut self) {
        self.gradable = None;
        self.waiting = false;
    }

    /// The server's list for the pick (one for another item, or one the pick no longer wants, is dropped)
    pub fn set_materials(&mut self, m: GradeMaterials) {
        if m.index.is_none() || m.index == self.target {
            self.materials = Some(m);
            self.option = self.option.min(self.materials.as_ref().map_or(0, |m| m.options.len().saturating_sub(1)));
            self.steps = self.steps.min(self.materials.as_ref().map_or(0, |m| m.blessing_max));
        }
    }

    /// The answer: shown in the foot; the pick's list asked for again (its grade and refine changed)
    pub fn answered(&mut self, line: String, good: bool) {
        self.waiting = false;
        self.result = Some((line, good));
        self.materials = None;
        self.ask = true;
        self.text_offset = 0;
    }

    fn close_event(&mut self) -> Vec<GameEvent> {
        let window = self.window();
        self.close();
        window.map(|window| GameEvent::RequestLaphineClose { window }).into_iter().collect()
    }

    /// Why a bag item can't be picked
    fn block(item: &Item) -> Option<&'static str> {
        if !item.is_identified {
            Some("Not appraised")
        } else if item.wear_state != 0 {
            Some("Equipped")
        } else if item.grade >= MAX_GRADE {
            Some("Grade A: the most")
        } else {
            None
        }
    }

    fn rows<'a>(gradable: &HashSet<u32>, bag: &'a [Item]) -> Vec<(&'a Item, Option<&'static str>)> {
        let mut rows: Vec<(&Item, Option<&'static str>)> = bag.iter().filter(|i| gradable.contains(&i.item_id)).map(|i| (i, Self::block(i))).collect();
        rows.sort_by_key(|(i, b)| (b.is_some(), i.index));
        rows
    }

    fn build_sheet(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let Some(gradable) = self.gradable.clone() else { return Vec::new() };
        let bag: Vec<Item> = ctx.character.inventory.all_items().to_vec();
        let zeny = i64::from(ctx.character.inventory.zeny);
        let pad: [(&[G], &str); 3] = [(&[G::A], "Pick"), (&[G::RStick], "Scroll"), (&[G::Menu], "Enhance")];
        let s = glass_sheet::open_hinted(ui, GRADE_WINDOW_ID, "Grade Enchant", (1000.0, 620.0), &pad);
        let touch = s.touch;
        let rows = Self::rows(&gradable, &bag);
        let Panes { left, right, row_h, lh, upright } = panes(ui, s.content, touch, rows.len());
        let mut events = Vec::new();

        if self.target.is_none_or(|t| !rows.iter().any(|(i, b)| i.index == t && b.is_none())) {
            let first = rows.iter().find(|(_, b)| b.is_none()).map(|(i, _)| i.index);
            if first != self.target {
                self.target = first;
                self.ask = true;
                self.materials = None;
            }
        }
        let y = glass_sheet::caption(ui, left.x + 12.0, left.y + 10.0, "Pick an item");
        let area = Rect::new(left.x + 8.0, y, left.w - 16.0, left.y + left.h - 8.0 - y);
        if rows.is_empty() {
            glass_sheet::empty(ui, area, "Nothing in your bag takes a grade.");
        }
        let mut offset = self.list_offset;
        let shown = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, area, row_h, &mut offset, rows.len(), None);
        self.list_offset = offset;
        for (i, r, tapped, _, _) in shown {
            let (item, blocked) = rows[i];
            let on = self.target == Some(item.index);
            let (note, note_ink) = match blocked {
                Some(b) => (b.to_string(), glass::WARN),
                None => (format!("Grade {}", grade_letter(item.grade)), glass::INK_SOFT),
            };
            let line = RowLine { icon: item.icon_path(), name: &named(item), note: &note, note_ink, dim: blocked.is_some(), on, right: None };
            item_row(ui, r, lh, &line);
            if tapped && blocked.is_none() && !self.waiting && !on {
                self.target = Some(item.index);
                self.ask = true;
                self.materials = None;
                self.option = 0;
                self.steps = 0;
                self.text_offset = 0;
            }
        }
        if self.ask
            && !self.waiting
            && let Some(index) = self.target
        {
            self.ask = false;
            events.push(GameEvent::RequestGradeSelect { index });
        }

        let picked: Option<&Item> = self.target.and_then(|t| rows.iter().find(|(i, b)| i.index == t && b.is_none())).map(|(i, _)| *i);
        let px = right.x + 14.0;
        let pw = right.w - 28.0;
        let mut y = match picked {
            Some(item) if !upright => box_head(ui, right, touch, lh, item.icon_path(), &named(item)),
            _ => right.y + 10.0,
        };
        let mut text: Vec<(String, [f32; 4])> = Vec::new();
        let m = self.materials.clone().filter(|m| m.index.is_some() && m.index == self.target);
        let mut can_go = false;
        match (picked, &m) {
            (Some(item), Some(m)) => {
                // the ways to do it, then the blessing's row
                let n_opts = m.options.len();
                let blessing = m.blessing_max > 0 && m.blessing_item != 0;
                let total = n_opts + usize::from(blessing);
                y = glass_sheet::caption(ui, px, y, "Choose");
                let avail = right.y + right.h - y - 8.0;
                let want = total as f32 * (row_h + 6.0);
                let h = want.min((avail * 0.6).max(2.0 * (row_h + 6.0))).min(avail - 2.0 * lh).max(row_h).floor();
                let area = Rect::new(right.x + 8.0, y, right.w - 16.0, h);
                let mut offset = self.opt_offset;
                let shown = glass_sheet::rows(ui, OPT_SCROLL, OPT_BASE, MAX_ROWS, area, row_h, &mut offset, total, Some(self.option));
                self.opt_offset = offset;
                for (k, r, tapped, _, _) in shown {
                    if k < n_opts {
                        let o = m.options[k];
                        let name = ctx.data.item_name_for(o.item_id, true);
                        let title = if o.amount > 1 { format!("{name} ×{}", o.amount) } else { name };
                        let mut note = format!("{}z", format_thousands(i64::from(o.zeny)));
                        if o.breakable {
                            note.push_str(" · may break");
                        }
                        if o.downgrade {
                            note.push_str(" · refine may drop");
                        }
                        let ok = m.needs(k, self.steps).is_some_and(|(items, z, _)| i64::from(z) <= zeny && items.iter().all(|&(id, a)| nostalre_game::reform::first_stack(&bag, id) >= a as i32));
                        let line = RowLine { icon: ctx.data.item_icon_path(o.item_id), name: &title, note: &note, note_ink: if ok { glass::INK_SOFT } else { glass::WARN }, dim: !ok, on: k == self.option, right: None };
                        item_row(ui, r, lh, &line);
                        if tapped && !self.waiting {
                            self.option = k;
                        }
                    } else {
                        let title = format!("Blessing  {} / {}", self.steps, m.blessing_max);
                        let note = format!("{} ×{} · +{}% · tap for more", ctx.data.item_name_for(m.blessing_item, true), m.blessing_amount * self.steps, m.blessing_bonus * self.steps);
                        let line = RowLine { icon: ctx.data.item_icon_path(m.blessing_item), name: &title, note: &note, note_ink: glass::INK_SOFT, dim: false, on: self.steps > 0, right: None };
                        item_row(ui, r, lh, &line);
                        if tapped && !self.waiting {
                            self.steps = (self.steps + 1) % (m.blessing_max + 1);
                        }
                    }
                }
                y = area.y + area.h + 8.0;
                if let Some((items, z, chance)) = m.needs(self.option, self.steps) {
                    let next = grade_letter(item.grade + 1);
                    text.push((format!("Grade  {} → {next}", grade_letter(item.grade)), glass::INK));
                    text.push((format!("Chance  {chance}%"), if chance == 0 { glass::WARN } else { glass::INK }));
                    if item.refining_level > 0 {
                        text.push((format!("Refine  +{} → +0 when it works", item.refining_level), glass::WARN));
                    }
                    let o = m.options[self.option];
                    if o.breakable {
                        text.push(("If it fails, the item may break.".into(), glass::WARN));
                    }
                    if o.downgrade {
                        text.push(("If it fails, the refine may drop.".into(), glass::WARN));
                    }
                    text.push(("Cost".into(), glass::INK));
                    let short_z = zeny < i64::from(z);
                    text.push((format!("  Zeny  {}", format_thousands(i64::from(z))), if short_z { glass::WARN } else { glass::INK_SOFT }));
                    let mut short = short_z;
                    for (id, a) in items {
                        let have = nostalre_game::reform::first_stack(&bag, id);
                        short |= have < a as i32;
                        text.push((format!("  {}  {have} / {a}", ctx.data.item_name_for(id, true)), if have < a as i32 { glass::WARN } else { glass::INK_SOFT }));
                    }
                    if chance == 0 {
                        text.push(("Refine it more first.".into(), glass::WARN));
                    }
                    can_go = !short && chance > 0 && !self.waiting;
                } else {
                    text.push(("This item can't take a grade here.".into(), glass::WARN));
                }
            }
            (Some(_), None) => {
                let cant = self.materials.as_ref().is_some_and(|m| m.index.is_none());
                text.push((if cant { "This item can't take a grade here." } else { "Asking…" }.into(), if cant { glass::WARN } else { glass::INK_SOFT }));
            }
            (None, _) => text.push(("Weapons and armor marked as gradable, refined high enough.".into(), glass::INK_SOFT)),
        }
        let y = glass_sheet::caption(ui, px, y, "Details");
        let area = Rect::new(px, y, pw, right.y + right.h - 8.0 - y);
        self.text_offset = text_pane(ui, TEXT_SCROLL, area, &text, self.text_offset);

        let labels = [(WidgetId(ACTION_BASE), "Cancel", false, true), (WidgetId(ACTION_BASE + 1), "Enhance", true, can_go)];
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
        if go && let Some(item) = picked {
            events.push(GameEvent::RequestGradeEnchant { index: item.index, option: self.option as u32, steps: self.steps });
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

impl Window for GradeWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for GradeWindow {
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
    use nostalre_game::enchant::GradeOption;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn stack(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Armor,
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

    fn frame(win: &mut GradeWindow, character: &mut Character, w: f32, h: f32, space: bool) -> Vec<GameEvent> {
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
    fn a_pick_asks_the_server_then_enhance_sends_the_option_and_blessing() {
        let mut character = Character::new();
        let mut helm = stack(6, 400105, 1);
        helm.refining_level = 11;
        let mut worn = stack(2, 400105, 1);
        worn.wear_state = 256;
        character.inventory.add_item(worn);
        character.inventory.add_item(helm);
        character.inventory.add_item(stack(9, 1000800, 3));
        character.inventory.zeny = 1_000_000;
        let mut win = GradeWindow::default();
        win.open([400105].into_iter().collect());
        let ev = frame(&mut win, &mut character, 1280.0, 720.0, true);
        assert!(matches!(ev[..], [GameEvent::RequestGradeSelect { index: 6 }]));
        // nothing goes before the list comes
        assert!(frame(&mut win, &mut character, 430.0, 900.0, true).is_empty());
        win.set_materials(GradeMaterials {
            index: Some(6),
            chance: 70,
            options: vec![GradeOption { item_id: 1000800, amount: 1, zeny: 175000, breakable: true, ..Default::default() }, GradeOption { item_id: 1000800, amount: 5, zeny: 875000, ..Default::default() }],
            ..Default::default()
        });
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            let ev = frame(&mut win, &mut character, w, h, true);
            assert!(matches!(ev[..], [GameEvent::RequestGradeEnchant { index: 6, option: 0, steps: 0 }]), "{ev:?}");
            win.waiting = false;
        }
        // the answer asks for the item's list again
        win.answered("Grade D".into(), true);
        assert!(matches!(frame(&mut win, &mut character, 1280.0, 720.0, false)[..], [GameEvent::RequestGradeSelect { index: 6 }]));
        assert_eq!(win.on_escape(&mut crate::BuildCtx::test(&mut character, &DataTable::new())).len(), 1);
    }
}
