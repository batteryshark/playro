use super::input_dialog::{InputDialog, InputDialogConfig, InputDialogLayout, InputDialogResult};
use crate::Window;
use crate::helper::dialog_container::DialogContainer;
use crate::helper::scrollbar::{self, SCROLLBAR_W, ScrollbarIds};
use crate::helper::window_chrome::{
    SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer, draw_titlebar,
    text_color,
};
use nostalre_game::event::GameEvent;
use nostalre_game::skill::SkillEnum;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

pub const ITEM_LIST_SELECTION_WINDOW_ID: WidgetId = WidgetId(2100);
const OK_ID: WidgetId = WidgetId(2101);
const CANCEL_ID: WidgetId = WidgetId(2102);
const OVERLAY_ID: WidgetId = WidgetId(2103);
const SCROLL_UP_ID: WidgetId = WidgetId(2104);
const SCROLL_DOWN_ID: WidgetId = WidgetId(2105);
const SCROLL_THUMB_ID: WidgetId = WidgetId(2106);
const RESIZE_ID: WidgetId = WidgetId(2107);
const ROW_BASE_ID: u32 = 2110;
const AMOUNT_DIALOG_BASE: u32 = 2190; // uses 2190..2193

const OK_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_OK,
    hover: nostalre_resources::ui::BTN_OK_A,
    pressed: nostalre_resources::ui::BTN_OK_B,
};
const CANCEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};

const WIN_W: f32 = 200.0;
const TITLE_H: f32 = 17.0;
const ROW_H: f32 = 20.0;
const ICON_SIZE: f32 = 18.0;
const PAD: f32 = 6.0;
const FOOTER_H: f32 = 28.0;
const DEFAULT_VISIBLE_ROWS: usize = 4;
const MIN_VISIBLE_ROWS: usize = 2;
const MAX_VISIBLE_ROWS: usize = 16;
const GRIP_W: f32 = 40.0;
const GRIP_H: f32 = 6.0;
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;
const SELECTED_COLOR: [f32; 4] = [0.3, 0.3, 0.5, 0.5];

#[derive(Clone, PartialEq)]
pub enum ListContext {
    /// le (d57): a card's compound list on a handheld (the glass list, not the old card insert window): a row's
    /// `index` is the equipment's bag index; cancelling sends nothing (the old window sent nothing either)
    CardInsert {
        card_index: u16,
    },
    MakingArrow,
    ElementalConverter,
    WeaponRefine,
    RepairWeapon {
        target_aid: u32,
    },
    Identify,
    AutoSpell,
    /// A 0x0442 menu (Auto Shadow Spell): answered with 0x0443 and its `why`
    SkillSelect {
        why: i32,
    },
    SelectPetEgg,
    /// The item list window (0x07e3, its kind: 0 Change Material, 1 or 2 Four Spirit Analysis): every row takes an
    /// amount, and OK answers with all of them (0x07e4)
    ItemListWin {
        kind: i32,
    },
}

#[derive(Clone, Default)]
pub struct ListRow {
    pub name: String,
    pub icon: Option<String>,
    pub index: i16,
    pub item_id: u32,
    pub refine: u8,
    pub cards: [u32; 4],
    pub skill: Option<SkillEnum>,
    /// How many the player has (`ItemListWin`: the most an amount can be)
    pub owned: u16,
    /// The amount chosen (`ItemListWin`)
    pub amount: u16,
}

#[derive(Default)]
pub struct ItemListSelectionWindow {
    has_grf_textures: bool,
    open: bool,
    title: String,
    context: Option<ListContext>,
    rows: Vec<ListRow>,
    selected: usize,
    scroll_offset: usize,
    visible_rows: usize,
    resizing: bool,
    resize_start_mouse: f32,
    resize_start_rows: usize,
    btn_size: (f32, f32),
    container: DialogContainer,
    /// The row an amount is being typed for (`ItemListWin`)
    amount_dialog: Option<(usize, InputDialog)>,
    /// mC: the glass list's pick was tapped once (a second tap on it chooses)
    glass_armed: bool,
}

impl ItemListSelectionWindow {
    pub fn new() -> Self {
        Self {
            visible_rows: DEFAULT_VISIBLE_ROWS,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            ..Default::default()
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// mC: drawn as a glass sheet (handheld, not the item list window's amounts): at the HUD's scale, not magnified
    pub fn is_glass(&self) -> bool {
        crate::glass_sheet::glass_look() && !self.takes_amounts()
    }

    pub fn open(&mut self, title: impl Into<String>, context: ListContext, rows: Vec<ListRow>) {
        self.title = title.into();
        self.context = Some(context);
        self.open = !rows.is_empty();
        self.rows = rows;
        self.selected = 0;
        self.scroll_offset = 0;
        self.glass_armed = false;
    }

    fn close(&mut self) {
        self.open = false;
        self.rows.clear();
        self.context = None;
        self.amount_dialog = None;
    }

    /// Every row given an amount, as (inventory index, amount) (`ItemListWin`)
    fn chosen_amounts(&self) -> Vec<(u16, u16)> {
        self.rows
            .iter()
            .filter(|r| r.amount > 0)
            .map(|r| (r.index as u16, r.amount))
            .collect()
    }

    fn takes_amounts(&self) -> bool {
        matches!(self.context, Some(ListContext::ItemListWin { .. }))
    }

    /// Asks how many of the selected row to put in (`ItemListWin`), up to what the player has
    fn ask_amount(&mut self) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        let mut dialog = InputDialog::new(
            InputDialogConfig {
                layout: InputDialogLayout::ItemCount {
                    item_name: row.name.clone(),
                },
                escape_cancels: true,
                default_value: row.owned.to_string(),
                max_len: 6,
                numeric_only: true,
                max_value: Some(i32::from(row.owned)),
            },
            WidgetId(AMOUNT_DIALOG_BASE),
        );
        dialog.init_container(&self.container);
        self.amount_dialog = Some((self.selected, dialog));
    }

    /// The amount prompt's frame: a submitted amount goes on its row, at most what the player has
    fn build_amount_dialog(&mut self, ui: &mut UiFrame) {
        let Some((row, dialog)) = self.amount_dialog.as_mut() else {
            return;
        };
        match dialog.build(ui) {
            InputDialogResult::Submitted => {
                let amount = dialog.value_i32().unwrap_or(0).max(0);
                if let Some(row) = self.rows.get_mut(*row) {
                    row.amount = u16::try_from(amount).unwrap_or(u16::MAX).min(row.owned);
                }
                self.amount_dialog = None;
            }
            InputDialogResult::Cancel => self.amount_dialog = None,
            InputDialogResult::None => {}
        }
    }

    /// The server locks the character (menuskill) while the list is open and only
    /// clears it on a reply. Closing must still answer with an invalid sentinel so
    /// the server's cancel path runs without performing the action.
    pub fn cancel(&mut self, events: &mut Vec<GameEvent>) {
        // Escape while an amount is asked for takes back the prompt alone
        if self.amount_dialog.take().is_some() {
            return;
        }
        if let Some(context) = self.context.clone() {
            let event = match context {
                ListContext::MakingArrow | ListContext::ElementalConverter => {
                    GameEvent::RequestMakingArrow { item_id: 0 }
                }
                ListContext::WeaponRefine => GameEvent::RequestWeaponRefine { index: 0 },
                ListContext::RepairWeapon { .. } => GameEvent::RequestRepairItem {
                    index: -1,
                    item_id: 0,
                    refine: 0,
                    cards: [0; 4],
                },
                ListContext::Identify => GameEvent::RequestIdentifyItem { index: -1 },
                ListContext::AutoSpell => GameEvent::RequestSelectAutoSpell { skill: None },
                ListContext::SkillSelect { why } => {
                    GameEvent::RequestSelectSkill { why, skill: None }
                }
                // Hatching is an item-use, not a menuskill; cancelling needs no reply. Nor a card insert's list.
                ListContext::SelectPetEgg | ListContext::CardInsert { .. } => {
                    self.close();
                    return;
                }
                ListContext::ItemListWin { kind } => GameEvent::RequestItemListWindow {
                    kind,
                    confirmed: false,
                    items: Vec::new(),
                },
            };
            events.push(event);
        }
        self.close();
    }

    /// What OK does, in a word (the glass sheet's pill), and the line over the list
    fn glass_words(&self) -> (&'static str, &'static str) {
        match self.context {
            Some(ListContext::MakingArrow) => ("Make", ""),
            Some(ListContext::ElementalConverter) => ("Make", ""),
            Some(ListContext::WeaponRefine) => ("Refine", ""),
            Some(ListContext::RepairWeapon { .. }) => ("Repair", ""),
            Some(ListContext::Identify) => ("Identify", ""),
            Some(ListContext::AutoSpell) | Some(ListContext::SkillSelect { .. }) => ("Pick", ""),
            Some(ListContext::SelectPetEgg) => ("Hatch", ""),
            Some(ListContext::CardInsert { .. }) => ("Insert", ""),
            _ => ("OK", ""),
        }
    }

    /// mC (handheld): the list as a glass sheet: large rows (icon, name, refine), a tap picks, a double tap or the
    /// pill acts, Cancel or the ✕ answers the server's cancel. Controller: the D-pad walks the rows and pills, A
    /// taps, B cancels (glass_sheet)
    fn build_glass(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        // kg (playtest: the identify list by controller "can't scroll down ... snaps back to the top"): the D-pad and the
        // left stick move the pick (kept in view by glass_sheet::rows, only when it moves), LT/RT five rows, A
        // chooses it; the right stick scrolls (pad_scroll), the touch arrows a row a tap
        let n = self.rows.len();
        if n > 0 {
            use nostalre_ui::context::PhysicalKeyCode as KeyCode;
            let c = &ui.ctx;
            let code = |k| c.pressed_codes.contains(&k);
            let at = self.selected.min(n - 1);
            let to = if c.key_up {
                at.saturating_sub(1)
            } else if c.key_down {
                (at + 1).min(n - 1)
            } else if code(KeyCode::PageUp) {
                at.saturating_sub(5)
            } else if code(KeyCode::PageDown) {
                (at + 5).min(n - 1)
            } else {
                at
            };
            if to != at {
                self.selected = to;
                self.glass_armed = true;
            }
            if c.key_enter {
                self.confirm(&mut events);
                return events;
            }
        }
        let title = if self.title.is_empty() { "Choose".to_string() } else { self.title.clone() };
        let s = glass_sheet::open(ui, ITEM_LIST_SELECTION_WINDOW_ID, &title, (720.0, 600.0));
        let c = s.content;
        let touch = s.touch;
        let (verb, line) = self.glass_words();
        let y = if line.is_empty() { c.y } else { glass_sheet::caption(ui, c.x + 4.0, c.y, line) };
        let area = Rect::new(c.x, y, c.w, c.y + c.h - y);
        glass::face(ui, area, 14.0);
        let inner = glass::inset(area, 8.0);
        let row_h = touch.max(glass::line(ui, 1.0) + 18.0).ceil();
        // hb: the right stick by the one mechanism every glass pane uses (glass_sheet::stick_lines)
        let stick = glass_sheet::stick_lines(ui, ITEM_LIST_SELECTION_WINDOW_ID);
        if stick != 0 {
            self.pad_scroll(stick);
        }
        let mut offset = self.scroll_offset;
        let shown = crate::glass_sheet::rows(ui, (SCROLL_UP_ID, SCROLL_DOWN_ID), ROW_BASE_ID, 20, inner, row_h, &mut offset, self.rows.len(), Some(self.selected));
        self.scroll_offset = offset;
        let mut act = false;
        for (i, r, tapped, double, _) in shown {
            let row = &self.rows[i];
            glass::row(ui, r, i == self.selected);
            let ic = (r.h - 14.0).min(32.0).floor();
            let mut x = r.x + 12.0;
            if let Some(icon) = &row.icon {
                glass_sheet::icon(ui, Rect::new(x, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), Some(icon.clone()), false);
                x += ic + 12.0;
            }
            let name = if row.refine > 0 { format!("+{} {}", row.refine, row.name) } else { row.name.clone() };
            let name = glass::fit_bold(ui, &name, r.x + r.w - 12.0 - x, 1.0);
            glass::text_bold(ui, x, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
            // a tap on the row already picked chooses it (a controller's A twice; touch's second tap)
            if tapped && i == self.selected && self.glass_armed {
                act = true;
            }
            if tapped {
                self.selected = i;
                self.glass_armed = true;
            }
            if double {
                self.selected = i;
                act = true;
            }
        }
        let labels = [(CANCEL_ID, "Cancel", false, true), (OK_ID, verb, true, !self.rows.is_empty())];
        let (tapped, start) = s.actions(ui, &labels);
        s.hints(ui, start, &[(&[G::A], "Pick"), (&[G::RStick], "Scroll")], "");
        match tapped {
            Some(0) => {
                self.cancel(&mut events);
                return events;
            }
            Some(_) => act = true,
            None => {}
        }
        if act {
            self.confirm(&mut events);
            return events;
        }
        if s.close(ui, OVERLAY_ID) {
            self.cancel(&mut events);
        }
        events
    }

    /// kg: the controller's right stick: the list scrolled `rows` (the pick stays where it is)
    pub fn pad_scroll(&mut self, rows: i32) {
        let max = self.rows.len().saturating_sub(1);
        self.scroll_offset = (self.scroll_offset as i64 + i64::from(rows)).clamp(0, max as i64) as usize;
    }

    fn confirm(&mut self, events: &mut Vec<GameEvent>) {
        let (row, context) = match (self.rows.get(self.selected), self.context.clone()) {
            (Some(row), Some(context)) => (row, context),
            _ => {
                self.close();
                return;
            }
        };
        let event = match context {
            ListContext::MakingArrow | ListContext::ElementalConverter => {
                GameEvent::RequestMakingArrow {
                    item_id: row.item_id,
                }
            }
            ListContext::WeaponRefine => GameEvent::RequestWeaponRefine {
                index: row.index as i32,
            },
            ListContext::RepairWeapon { .. } => GameEvent::RequestRepairItem {
                index: row.index,
                item_id: row.item_id,
                refine: row.refine,
                cards: row.cards,
            },
            ListContext::Identify => GameEvent::RequestIdentifyItem { index: row.index },
            ListContext::AutoSpell => GameEvent::RequestSelectAutoSpell { skill: row.skill },
            ListContext::SkillSelect { why } => GameEvent::RequestSelectSkill {
                why,
                skill: row.skill,
            },
            ListContext::SelectPetEgg => GameEvent::RequestSelectPetEgg {
                index: row.index as u16,
            },
            ListContext::CardInsert { card_index } => GameEvent::RequestCardInsert {
                card_index,
                equip_index: row.index as u16,
            },
            ListContext::ItemListWin { kind } => GameEvent::RequestItemListWindow {
                kind,
                confirmed: true,
                items: self.chosen_amounts(),
            },
        };
        events.push(event);
        self.close();
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        // mC (handheld): the glass list (arrows, the elemental converter, identify, repair, refine, auto spell, eggs);
        // the item list window's amounts keep kRO's prompt
        if self.is_glass() {
            return self.build_glass(ui);
        }
        let mut events = Vec::new();
        let asking = self.amount_dialog.is_some();
        if let Some((_, dialog)) = &self.amount_dialog {
            ui.set_modal(&[dialog.win_id()]);
        }

        if !asking && ui.ctx.key_up && self.selected > 0 {
            self.selected -= 1;
        }
        if !asking && ui.ctx.key_down && self.selected + 1 < self.rows.len() {
            self.selected += 1;
        }
        if !asking && ui.ctx.key_enter {
            if self.takes_amounts() {
                self.ask_amount();
            } else {
                self.confirm(&mut events);
                return events;
            }
        }
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);
        let (btn_w, btn_h) = self.btn_size;

        let visible_rows = self.visible_rows.clamp(MIN_VISIBLE_ROWS, MAX_VISIBLE_ROWS);
        let max_scroll = self.rows.len().saturating_sub(visible_rows);
        let list_h = visible_rows as f32 * ROW_H;
        let win_h = TITLE_H + PAD + list_h + PAD + FOOTER_H;
        let dx = ((ui.ctx.screen_width - WIN_W) / 2.0).max(0.0).floor();
        let dy = ((ui.ctx.screen_height - win_h) / 2.0).max(0.0).floor();

        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        ui.interact(OVERLAY_ID, screen);
        ui.ensure_in_z_order_with(ITEM_LIST_SELECTION_WINDOW_ID, WindowOrder::Foreground);
        let win = ui.window_fixed(ITEM_LIST_SELECTION_WINDOW_ID, WIN_W, win_h, dx, dy);
        ui.interact(ITEM_LIST_SELECTION_WINDOW_ID, win);

        draw_titlebar(ui, dx, dy, WIN_W, TITLE_H, grf);
        ui.text(dx + 17.0, dy + TITLE_H - 3.0, &self.title, tc);

        let body_y = dy + TITLE_H;
        let body_h = PAD + list_h + PAD;
        draw_container(ui, dx, body_y, WIN_W, body_h, grf);
        draw_footer(ui, dx, dy + win_h - FOOTER_H, WIN_W, FOOTER_H, grf);

        let has_scroll = max_scroll > 0;
        let list_w = WIN_W - PAD * 2.0 - if has_scroll { SCROLLBAR_W } else { 0.0 };
        let list_x = dx + PAD;
        let list_y = body_y + PAD;

        let content_rect = Rect::new(list_x, list_y, WIN_W - PAD * 2.0, list_h);
        if has_scroll {
            self.scroll_offset = scrollbar::scrollbar(
                ui,
                ScrollbarIds {
                    up: SCROLL_UP_ID,
                    down: SCROLL_DOWN_ID,
                    thumb: SCROLL_THUMB_ID,
                },
                self.scroll_offset,
                visible_rows,
                max_scroll,
                content_rect,
                dx + WIN_W - PAD - SCROLLBAR_W,
                list_y,
                list_h,
            );
        } else {
            self.scroll_offset = 0;
        }

        let mut clicked = None;
        let mut confirm_now = false;
        for vis in 0..visible_rows {
            let idx = self.scroll_offset + vis;
            let Some(row) = self.rows.get(idx) else {
                break;
            };
            let row_y = list_y + vis as f32 * ROW_H;
            let row_rect = Rect::new(list_x, row_y, list_w, ROW_H);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + vis as u32), row_rect);
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() {
                clicked = Some(idx);
            }
            if resp.double_clicked() {
                clicked = Some(idx);
                confirm_now = true;
            }
            if idx == self.selected {
                let (v, i) = draw::quad_vertices(
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    SELECTED_COLOR,
                );
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }
            let mut text_x = row_rect.x + 2.0;
            if let Some(icon) = &row.icon {
                let iy = row_y + (ROW_H - ICON_SIZE) / 2.0;
                let (v, i) = draw::quad_vertices(text_x, iy, ICON_SIZE, ICON_SIZE, [1.0; 4]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::Named(icon.clone().into()),
                });
                text_x += ICON_SIZE + 4.0;
            }
            // only a row given an amount builds a label: the rest draw their name as it is
            if row.amount > 0 {
                let label = format!("{} x {}", row.name, row.amount);
                ui.text(text_x, row_y + ROW_H - 5.0, &label, tc);
            } else {
                ui.text(text_x, row_y + ROW_H - 5.0, &row.name, tc);
            }
        }
        if let Some(idx) = clicked {
            self.selected = idx;
        }
        if confirm_now && self.takes_amounts() {
            self.ask_amount();
        } else if confirm_now {
            self.confirm(&mut events);
            ui.has_grf_textures = prev_grf;
            return events;
        }

        let win_rect = Rect::new(dx, dy, WIN_W, win_h);
        let btns = win_rect.buttons_bottom_right(2, btn_w, btn_h, 5.0, 5.0, 3.0);
        let cancel = ui.button(CANCEL_ID, btns[0], &CANCEL_BTN, "Cancel");
        let ok = ui.button(OK_ID, btns[1], &OK_BTN, "OK");
        if ok.clicked() {
            self.confirm(&mut events);
        } else if cancel.clicked() {
            self.cancel(&mut events);
        }

        let grip_rect = Rect::new(dx + PAD, dy + win_h - GRIP_H, GRIP_W, GRIP_H);
        ui.interact(RESIZE_ID, grip_rect);
        let grip_hovered = grip_rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y);
        if grip_hovered {
            ui.any_interactive_hovered = true;
        }
        if grip_hovered && ui.ctx.mouse_clicked {
            self.resizing = true;
            self.resize_start_mouse = ui.ctx.mouse_y;
            self.resize_start_rows = visible_rows;
        }
        if !ui.ctx.mouse_down {
            self.resizing = false;
        }
        if self.resizing {
            let delta = ((ui.ctx.mouse_y - self.resize_start_mouse) / ROW_H).round() as i32;
            self.visible_rows = (self.resize_start_rows as i32 + delta)
                .clamp(MIN_VISIBLE_ROWS as i32, MAX_VISIBLE_ROWS as i32)
                as usize;
        }
        let grip_color = if grip_hovered || self.resizing {
            [0.6, 0.6, 0.7, 0.9]
        } else {
            [0.5, 0.5, 0.6, 0.8]
        };
        let (gv, gi) = draw::quad_vertices(grip_rect.x, grip_rect.y + 2.0, GRIP_W, 2.0, grip_color);
        ui.draw_calls.push(DrawCall {
            vertices: gv.into(),
            indices: gi.into(),
            texture: TextureRef::White,
        });

        // A prompt opened this frame starts on the next: the key or click that opened it must not answer it too
        if asking {
            self.build_amount_dialog(ui);
        }
        ui.has_grf_textures = prev_grf;
        events
    }
}

impl Window for ItemListSelectionWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
        self.container.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(OK_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        self.container.set_texture_sizes(size_fn);
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
        ];
        paths.extend(scrollbar::grf_texture_paths());
        paths.extend(InputDialog::grf_texture_paths());
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn row(item_id: u32, index: i16) -> ListRow {
        ListRow {
            name: format!("Item {item_id}"),
            icon: None,
            index,
            item_id,
            refine: 0,
            cards: [0; 4],
            skill: None,
            ..Default::default()
        }
    }

    #[test]
    fn enter_confirms_selected_row_by_context() {
        let mut win = ItemListSelectionWindow::new();
        win.open(
            "Identify",
            ListContext::Identify,
            vec![row(0, 3), row(0, 7)],
        );
        win.selected = 1;

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(!win.is_open());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestIdentifyItem { index: 7 }))
        );
    }

    /// le: a card's compound list: Enter on a row inserts the card into that equipment; cancel sends nothing
    #[test]
    fn a_card_insert_list_inserts_into_the_picked_equipment() {
        let mut win = ItemListSelectionWindow::new();
        win.open("Hydra Card", ListContext::CardInsert { card_index: 9 }, vec![row(1202, 4), row(1201, 6)]);
        win.selected = 1;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(!win.is_open());
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestCardInsert { card_index: 9, equip_index: 6 })), "{}", events.len());
        win.open("Hydra Card", ListContext::CardInsert { card_index: 9 }, vec![row(1202, 4)]);
        let mut events = Vec::new();
        win.cancel(&mut events);
        assert!(!win.is_open() && events.is_empty());
    }

    #[test]
    fn escape_sends_cancel_reply_to_unlock_menuskill() {
        let mut win = ItemListSelectionWindow::new();
        win.open("Make Arrow", ListContext::MakingArrow, vec![row(1750, 0)]);

        let mut events = Vec::new();
        win.cancel(&mut events);

        assert!(!win.is_open());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMakingArrow { item_id: 0 }))
        );
    }

    #[test]
    fn arrow_context_emits_making_arrow_with_item_id() {
        let mut win = ItemListSelectionWindow::new();
        win.open("Make Arrow", ListContext::MakingArrow, vec![row(1750, 0)]);

        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMakingArrow { item_id: 1750 }))
        );
    }

    fn stone(item_id: u32, index: i16, owned: u16) -> ListRow {
        ListRow {
            owned,
            ..row(item_id, index)
        }
    }

    #[test]
    fn the_item_list_window_asks_amounts_and_answers_with_every_chosen_row() {
        let mut win = ItemListSelectionWindow::new();
        win.open(
            "Four Spirit Analysis",
            ListContext::ItemListWin { kind: 1 },
            vec![stone(994, 4, 30), stone(995, 6, 12), stone(996, 9, 5)],
        );
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(
            events.is_empty(),
            "Enter asks for the selected row's amount"
        );
        assert!(win.is_open() && win.amount_dialog.is_some());

        // The amounts as the prompt leaves them: at most what the player has
        win.amount_dialog = None;
        win.rows[0].amount = 30;
        win.rows[2].amount = 5;
        let mut events = Vec::new();
        win.confirm(&mut events);
        assert!(!win.is_open());
        assert!(matches!(
            events.as_slice(),
            [GameEvent::RequestItemListWindow { kind: 1, confirmed: true, items }]
                if items == &vec![(4, 30), (9, 5)]
        ));
    }

    #[test]
    fn escape_takes_back_the_amount_prompt_then_cancels_the_item_list_window() {
        let mut win = ItemListSelectionWindow::new();
        win.open(
            "Change Material",
            ListContext::ItemListWin { kind: 0 },
            vec![stone(940, 4, 45)],
        );
        win.ask_amount();
        let mut events = Vec::new();
        win.cancel(&mut events);
        assert!(events.is_empty() && win.is_open(), "the prompt alone goes");
        win.cancel(&mut events);
        assert!(!win.is_open());
        assert!(matches!(
            events.as_slice(),
            [GameEvent::RequestItemListWindow { kind: 0, confirmed: false, items }] if items.is_empty()
        ));
    }

    fn glass_frame(win: &mut ItemListSelectionWindow, state: &mut StateCache, set: impl FnOnce(&mut UiContext)) -> Vec<GameEvent> {
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.points_per_unit = 2.0 / 3.0;
        ctx.pad_labels = true;
        set(&mut ctx);
        let mut ui = test_frame(&mut ctx, state);
        win.build_glass(&mut ui)
    }

    /// kg (playtest: identifying by controller "I can't scroll down ... it just snaps back to the top"): 20 unidentified
    /// items; the D-pad walks the pick past the rows shown and the list follows; a scroll (the right stick, the
    /// arrows) is not pulled back to the pick; A identifies the one picked. Failed on the old code (the pick kept in
    /// view every frame pulled the scroll back)
    #[test]
    fn the_identify_list_walks_and_scrolls_by_controller() {
        let mut win = ItemListSelectionWindow::new();
        win.open("Identify", ListContext::Identify, (0..20).map(|i| row(1101 + i, 2 + i as i16)).collect());
        let mut state = StateCache::new();
        glass_frame(&mut win, &mut state, |_| {});
        for _ in 0..15 {
            glass_frame(&mut win, &mut state, |c| c.key_down = true);
        }
        assert_eq!(win.selected, 15);
        assert!(win.scroll_offset > 0 && win.scroll_offset <= 15, "the pick in view: offset {}", win.scroll_offset);
        // the right stick back to the top: it stays there, frame after frame
        win.pad_scroll(-20);
        for _ in 0..3 {
            glass_frame(&mut win, &mut state, |_| {});
        }
        assert_eq!(win.scroll_offset, 0, "not pulled back to the pick");
        // down again from the pick: it comes back into view
        glass_frame(&mut win, &mut state, |c| c.key_down = true);
        assert_eq!(win.selected, 16);
        assert!(win.scroll_offset > 0);
        // LT/RT five rows
        glass_frame(&mut win, &mut state, |c| c.pressed_codes.push(nostalre_ui::context::PhysicalKeyCode::PageUp));
        assert_eq!(win.selected, 11);
        let ev = glass_frame(&mut win, &mut state, |c| c.key_enter = true);
        assert!(ev.iter().any(|e| matches!(e, GameEvent::RequestIdentifyItem { index: 13 })), "{ev:?}");
    }
}
