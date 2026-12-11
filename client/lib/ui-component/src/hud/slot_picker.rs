//! pH: the slot picker. A long press on an empty hotbar slot (the touch HUD's arc and row) or a held button on the
//! controller's bar opens a glass list of the learnt skills and the usable items in the bag; a pick puts it on that
//! slot at once (what a drop on the bar sends: `hotkey_bar::assign_*`). Touch: a tap picks, the tabs switch, the ✕
//! or a tap beside the sheet closes. Controller (console.rs feeds [`PickerKey`]s): the D-pad moves, LB/RB or
//! Left/Right switch the tab, LT/RT a page, A puts it on, B closes.
use std::collections::HashSet;

use crate::BuildCtx;
use crate::game::hotkey_bar::{assign_item, assign_skill, item_fits, skill_fits};
use crate::glass;
use crate::pad_glyph::{self, PadGlyph, PadStyle};
use nostalre_game::character::Character;
use nostalre_game::data_table::skill_name_table::format_skill_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::hotkey::{HotkeySlotContent, PAD_SET_SLOTS};
use nostalre_game::item::InventoryTab;
use nostalre_game::skill::{SkillEnum, skill_icon_path};
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

pub const SLOT_PICKER_WINDOW_ID: WidgetId = WidgetId(7800);
const CLOSE_ID: WidgetId = WidgetId(7801);
const TAB_SKILLS_ID: WidgetId = WidgetId(7802);
const TAB_ITEMS_ID: WidgetId = WidgetId(7803);
const UP_ID: WidgetId = WidgetId(7804);
const DOWN_ID: WidgetId = WidgetId(7805);
const ROW_BASE_ID: u32 = 7810;
/// Rows on screen at most (ids 7810..7839)
const MAX_ROWS: usize = 30;
/// After it opens, taps wait until no finger has been down for this long (the finger that held the slot lifts
/// over the screen: its late mouse press must not pick a row or close the sheet)
const ARM_MS: u64 = 200;

/// A controller's key for the picker
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKey {
    Up,
    Down,
    PageUp,
    PageDown,
    /// The other tab (Skills / Items)
    Tab,
    /// Put the picked one on the slot
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTab {
    #[default]
    Skills,
    Items,
}

/// One choice in the list
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub what: Pick,
    pub name: String,
    pub icon: Option<String>,
    /// "Lv 10", "× 12"
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Skill(SkillEnum),
    Item { index: u16, item_id: u32 },
}

#[derive(Debug, Default)]
pub struct SlotPicker {
    /// The hotbar slot (0 to 35) being filled; none while closed
    slot: Option<usize>,
    pub tab: PickerTab,
    picked: usize,
    offset: usize,
    keys: Vec<PickerKey>,
    /// `now_ms` since which no finger was down (taps count once it held for ARM_MS)
    quiet_since: Option<u64>,
    armed: bool,
    asked: HashSet<String>,
    wanted: Vec<String>,
    /// What last happened, for the client's log ("open for slot 4", "slot 4 <- Bash (put on)", "closed")
    note: Option<String>,
}

impl SlotPicker {
    /// Opens the picker for hotbar slot `slot`: on the skills, or on the items when no skill of `character` fits
    /// the bar
    pub fn open(&mut self, slot: usize, character: &Character) {
        let has_skills = character.skills.skills().iter().any(skill_fits);
        self.slot = Some(slot);
        self.tab = if has_skills { PickerTab::Skills } else { PickerTab::Items };
        self.picked = 0;
        self.offset = 0;
        self.keys.clear();
        self.quiet_since = None;
        self.armed = false;
        self.note = Some(format!("open for slot {slot}"));
    }

    pub fn close(&mut self) {
        if self.slot.take().is_some() {
            self.note = Some("closed".to_string());
        }
        self.keys.clear();
    }

    pub fn is_open(&self) -> bool {
        self.slot.is_some()
    }

    pub fn slot(&self) -> Option<usize> {
        self.slot
    }

    /// A controller's key, read by the next [`build`](Self::build)
    pub fn key(&mut self, key: PickerKey) {
        if self.is_open() {
            self.keys.push(key);
        }
    }

    /// What last happened (the client logs it)
    pub fn take_note(&mut self) -> Option<String> {
        self.note.take()
    }

    /// The icons to load (the client asks each frame)
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    fn want(&mut self, path: &str) {
        if self.asked.insert(path.to_string()) {
            self.wanted.push(path.to_string());
        }
    }

    /// The choices of `tab`: the learnt skills that fit the bar (as the skill list orders them), or the usable
    /// items in the bag (one row per kind: the bar keeps an item by its id)
    pub fn choices(ctx: &BuildCtx, tab: PickerTab) -> Vec<Choice> {
        match tab {
            PickerTab::Skills => ctx
                .character
                .skills
                .skills()
                .iter()
                .filter(|s| skill_fits(s))
                .map(|s| Choice {
                    what: Pick::Skill(s.skill),
                    name: format_skill_display_name(s.skill, ctx.data.skill_name.as_ref()).to_string(),
                    icon: Some(skill_icon_path(s.skill)),
                    note: format!("Lv {}", s.level),
                })
                .collect(),
            PickerTab::Items => {
                let mut seen = HashSet::new();
                ctx.character
                    .inventory
                    .all_items()
                    .iter()
                    .filter(|i| i.count > 0 && i.tab() == InventoryTab::Usable && item_fits(i))
                    .filter(|i| seen.insert(i.item_id))
                    .map(|i| Choice {
                        what: Pick::Item { index: i.index, item_id: i.item_id },
                        name: i.name.clone(),
                        icon: i.icon_path(),
                        note: format!("\u{d7} {}", i.count),
                    })
                    .collect()
            }
        }
    }

    /// Draws the picker while open; the bar's change once a choice is put on the slot
    pub fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(slot) = self.slot else {
            return events;
        };
        // the slot was filled meanwhile (a drop, the server): nothing to pick for
        if ctx.character.hotkeys.get_slot(slot) != HotkeySlotContent::Empty {
            self.close();
            return events;
        }
        let now = ui.ctx.now_ms;
        if ui.ctx.fingers.is_empty() && !ui.ctx.mouse_down {
            let since = *self.quiet_since.get_or_insert(now);
            if now.saturating_sub(since) >= ARM_MS {
                self.armed = true;
            }
        } else {
            self.quiet_since = None;
        }

        let mut choices = Self::choices(ctx, self.tab);
        let mut confirm = false;
        let mut cancel = false;
        for key in std::mem::take(&mut self.keys) {
            match key {
                PickerKey::Up => self.picked = self.picked.saturating_sub(1),
                PickerKey::Down => self.picked = (self.picked + 1).min(choices.len().saturating_sub(1)),
                PickerKey::PageUp => self.picked = self.picked.saturating_sub(6),
                PickerKey::PageDown => self.picked = (self.picked + 6).min(choices.len().saturating_sub(1)),
                PickerKey::Tab => {
                    self.switch_tab();
                    choices = Self::choices(ctx, self.tab);
                }
                PickerKey::Confirm => confirm = true,
                PickerKey::Cancel => cancel = true,
            }
        }
        self.picked = self.picked.min(choices.len().saturating_sub(1));

        // the sheet: over the screen's middle, the world veiled; the whole screen is the window, so no tap goes
        // under it (a tap beside the sheet closes it)
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let touch = ui.touch_min().max(44.0).ceil();
        let overhang = (touch * 0.25).ceil();
        let w = (sw - 2.0 * (touch + overhang)).min(560.0).max(300.0).floor();
        let h = (sh - 16.0 - 2.0 * overhang).min(520.0).max(240.0).floor();
        let rect = glass::centred(sw / 2.0, sh / 2.0, w, h);
        let x_rect = glass::close_rect(rect, touch);
        glass::veil(ui);
        ui.ensure_in_z_order_with(SLOT_PICKER_WINDOW_ID, WindowOrder::Foreground);
        let screen = Rect::new(0.0, 0.0, sw, sh);
        ui.window_fixed(SLOT_PICKER_WINDOW_ID, sw, sh, 0.0, 0.0);
        let outside = ui.interact(SLOT_PICKER_WINDOW_ID, screen);
        let (set, n) = (slot / PAD_SET_SLOTS + 1, slot % PAD_SET_SLOTS + 1);
        let body = glass::sheet(ui, rect, &format!("Slot {n} \u{b7} set {set}"));
        let pad = 16.0;
        let gap = 10.0;

        // the tabs
        let tab_h = touch;
        let tab_w = ((rect.w - 2.0 * pad - gap) / 2.0).floor();
        let tabs_y = body.y + gap;
        let skills_r = Rect::new(rect.x + pad, tabs_y, tab_w, tab_h);
        let items_r = Rect::new(rect.x + pad + tab_w + gap, tabs_y, tab_w, tab_h);
        let tapped_skills = glass::tab(ui, TAB_SKILLS_ID, skills_r, "Skills", self.tab == PickerTab::Skills);
        let tapped_items = glass::tab(ui, TAB_ITEMS_ID, items_r, "Items", self.tab == PickerTab::Items);

        // the foot: what a tap or the buttons do
        let foot_h = glass::line(ui, 1.0) + 8.0;
        let foot = Rect::new(rect.x + pad, rect.y + rect.h - pad - foot_h, rect.w - 2.0 * pad, foot_h);
        let list = Rect::new(rect.x + pad, tabs_y + tab_h + gap, rect.w - 2.0 * pad, (foot.y - gap - tabs_y - tab_h - gap).max(touch));

        // the rows
        let row_h = touch;
        let rgap = 6.0;
        let fit = (((list.h + rgap) / (row_h + rgap)).floor() as usize).clamp(1, MAX_ROWS);
        if self.picked < self.offset {
            self.offset = self.picked;
        } else if self.picked >= self.offset + fit {
            self.offset = self.picked + 1 - fit;
        }
        let gutter = glass::list_gutter(ui);
        self.offset = glass::scroll(ui, (UP_ID, DOWN_ID), list, gutter, (self.offset, fit, choices.len()));
        let row_w = if choices.len() > fit { list.w - gutter - 8.0 } else { list.w };
        let pad_mode = ui.ctx.pad_labels;
        let mut tapped_row = None;
        for k in 0..fit {
            let i = self.offset + k;
            let Some(choice) = choices.get(i) else { break };
            let r = Rect::new(list.x, list.y + k as f32 * (row_h + rgap), row_w, row_h);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + k as u32), ui.touch_hit(r));
            glass::row(ui, r, pad_mode && i == self.picked);
            let icon = (row_h - 12.0).min(32.0).floor();
            let ir = Rect::new(r.x + 8.0, (r.y + (r.h - icon) / 2.0).floor(), icon, icon);
            if let Some(path) = &choice.icon {
                glass::image(ui, ir, TextureRef::Named(path.clone().into()), glass::WHITE);
            }
            let note_w = glass::measure(ui, &choice.note, glass::BODY);
            glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, glass::BODY), &choice.note, glass::INK_SOFT, glass::BODY);
            let name_x = ir.x + icon + 10.0;
            let name = glass::fit_bold(ui, &choice.name, (r.x + r.w - 24.0 - note_w - name_x).max(20.0), glass::BODY);
            glass::text_bold(ui, name_x, glass::baseline_in(ui, r, glass::BODY), &name, glass::INK, glass::BODY);
            if resp.clicked() && self.armed {
                tapped_row = Some(i);
            }
        }
        if choices.is_empty() {
            let text = match self.tab {
                PickerTab::Skills => "No skill to put on the bar yet.",
                PickerTab::Items => "No usable item in the bag.",
            };
            glass::text(ui, list.x + 12.0, glass::baseline(ui, list.y + 12.0, glass::BODY), text, glass::INK_FAINT, glass::BODY);
        }
        for c in choices.iter().skip(self.offset).take(fit) {
            if let Some(path) = &c.icon {
                self.want(path);
            }
        }

        // the foot's hint
        let cy = foot.y + foot.h / 2.0;
        if pad_mode {
            let mut x = foot.x + 4.0;
            let hints: [(&[PadGlyph], &str); 4] = [
                (&[PadGlyph::Dpad], "Move"),
                (&[PadGlyph::A], "Put on"),
                (&[PadGlyph::LB, PadGlyph::RB], "Skills / Items"),
                (&[PadGlyph::B], "Close"),
            ];
            for (glyphs, text) in hints {
                let w = glyphs.iter().map(|&g| pad_glyph::width(g, 18.0) + 3.0).sum::<f32>() + 4.0 + glass::measure_bold(ui, text, 0.85);
                if x + w > foot.x + foot.w {
                    break;
                }
                x = pad_glyph::hint(ui, PadStyle::Xbox, glyphs, x, cy, 18.0, text, glass::INK_SOFT, 0.85, 1.0) + 18.0;
            }
        } else {
            let t = glass::fit(ui, "Tap one to put it on the slot", foot.w - 8.0, 1.0);
            glass::text(ui, foot.x + 4.0, glass::baseline_in(ui, foot, 1.0), &t, glass::INK_SOFT, 1.0);
        }
        // the ✕ last, over the header's corner
        let closed = glass::close(ui, CLOSE_ID, x_rect) && self.armed;

        if self.armed && (tapped_skills && self.tab != PickerTab::Skills || tapped_items && self.tab != PickerTab::Items) {
            self.switch_tab();
            return events;
        }
        let beside = self.armed && outside.clicked() && !rect.contains(ui.ctx.mouse_x, ui.ctx.mouse_y);
        if cancel || closed || beside {
            self.close();
            return events;
        }
        let choose = tapped_row.or((confirm && !choices.is_empty()).then_some(self.picked));
        if let Some(i) = choose
            && let Some(choice) = choices.get(i)
        {
            let event = match choice.what {
                Pick::Skill(skill) => assign_skill(ctx.character, ctx.data.skill_use_level.as_ref(), slot, skill, None),
                Pick::Item { index, .. } => assign_item(ctx.character, slot, index),
            };
            let said = format!("slot {slot} <- {} ({})", choice.name, if event.is_some() { "put on" } else { "refused" });
            events.extend(event);
            self.close();
            self.note = Some(said);
        }
        events
    }

    fn switch_tab(&mut self) {
        self.tab = match self.tab {
            PickerTab::Skills => PickerTab::Items,
            PickerTab::Items => PickerTab::Skills,
        };
        self.picked = 0;
        self.offset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_wait_for_an_open_picker_and_close_clears_them() {
        let mut p = SlotPicker::default();
        p.key(PickerKey::Down);
        assert!(p.keys.is_empty());
        p.open(14, &Character::new());
        assert_eq!(p.slot(), Some(14));
        p.key(PickerKey::Down);
        assert_eq!(p.keys.len(), 1);
        p.close();
        assert!(!p.is_open());
        assert!(p.keys.is_empty());
    }

    #[test]
    fn no_skill_opens_on_the_items_and_the_tab_switches_back() {
        let mut p = SlotPicker::default();
        p.open(0, &Character::new());
        assert_eq!(p.tab, PickerTab::Items);
        p.picked = 3;
        p.switch_tab();
        assert_eq!(p.tab, PickerTab::Skills);
        assert_eq!(p.picked, 0);
    }

    #[test]
    fn textures_are_asked_once() {
        let mut p = SlotPicker::default();
        p.want("a.bmp");
        p.want("a.bmp");
        p.want("b.bmp");
        assert_eq!(p.take_wanted_textures(), vec!["a.bmp".to_string(), "b.bmp".to_string()]);
        p.want("a.bmp");
        assert!(p.take_wanted_textures().is_empty());
    }
}
