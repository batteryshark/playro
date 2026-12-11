//! Putting a skill or an item on the skill bar from the menu: the bar's four rows of nine drawn over the screen,
//! a slot picked with the arrows or a tap. What it sends is what a drop on the bar sends (`hotkey_bar::assign_*`).
use super::SLOT_BASE_ID;
use super::frame::{self, Hint, Key, Keys, Textures};
use crate::BuildCtx;
use crate::game::hotkey_bar::{
    DOCK_GAP, DOCK_ICON, DOCK_SLOT, assign_item, assign_skill, clear_slot, slot_key,
};
use crate::hud::style;
use nostalre_game::data_table::skill_name_table::format_skill_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::hotkey::{HOTKEY_COLS, HOTKEY_ROWS, HOTKEY_TOTAL, HotkeySlotContent};
use nostalre_game::skill::{SkillEnum, skill_icon_path};
use nostalre_ui::draw;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const SHADE: [f32; 4] = style::shade(0.88);
/// A slot whose item is not in the bag or whose skill is not learnt: still shown, so it is not put over blind
const ABSENT: [f32; 4] = [1.0, 1.0, 1.0, 0.35];
const KEY_GAP: f32 = 4.0;
const ROW_GAP: f32 = 22.0;

/// What goes on the bar
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ToBar {
    /// An inventory item, as long as that index still holds it
    Item {
        index: u16,
        item_id: u32,
    },
    Skill(SkillEnum),
}

pub(super) struct BarPicker {
    what: ToBar,
    slot: usize,
}

impl BarPicker {
    pub fn new(what: ToBar) -> Self {
        Self { what, slot: 0 }
    }

    /// What is going on the bar, by name; `None` once the item has gone from the bag
    fn name<'a>(&self, ctx: &'a BuildCtx) -> Option<&'a str> {
        match self.what {
            ToBar::Item { index, item_id } => ctx
                .character
                .inventory
                .get_item(index)
                .filter(|i| i.item_id == item_id)
                .map(|i| i.name.as_str()),
            ToBar::Skill(skill) => Some(format_skill_display_name(
                skill,
                ctx.data.skill_name.as_ref(),
            )),
        }
    }

    pub fn footer(&self, ctx: &BuildCtx) -> (String, Vec<Hint>) {
        (
            format!("Put {} on a slot.", self.name(ctx).unwrap_or_default()),
            vec![
                Hint::MOVE,
                Hint::tap("Enter", "put", Key::Enter),
                Hint::tap("Del", "empty slot", Key::Remove),
                Hint::CANCEL,
            ],
        )
    }

    /// Draws the bar over `area`; true once the skill or item is on it, or the item is gone
    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        ctx: &mut BuildCtx,
        area: Rect,
        keys: &Keys,
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.name(ctx).is_none() {
            return true;
        }
        style::fill(ui, area, SHADE);

        let (row, col) = (self.slot / HOTKEY_COLS, self.slot % HOTKEY_COLS);
        let row = if keys.up {
            (row + HOTKEY_ROWS - 1) % HOTKEY_ROWS
        } else if keys.down {
            (row + 1) % HOTKEY_ROWS
        } else {
            row
        };
        let col = if keys.left {
            (col + HOTKEY_COLS - 1) % HOTKEY_COLS
        } else if keys.right {
            (col + 1) % HOTKEY_COLS
        } else {
            col
        };
        self.slot = row * HOTKEY_COLS + col;

        let line = style::line(ui);
        let key_h = ui.atlas.line_height;
        let pitch = DOCK_SLOT + DOCK_GAP;
        let grid_w = HOTKEY_COLS as f32 * pitch - DOCK_GAP;
        let row_h = DOCK_SLOT + KEY_GAP + key_h + ROW_GAP;
        let grid_h = HOTKEY_ROWS as f32 * row_h - ROW_GAP;
        let x0 = area.x + ((area.w - grid_w) / 2.0).floor().max(0.0);
        let y0 = area.y + ((area.h - grid_h - line - 12.0) / 2.0).floor().max(0.0);
        style::heading_rule(ui, x0, y0, grid_w, "Skill bar");
        let top = y0 + line + 12.0;

        let mut put = keys.enter.then_some(self.slot);
        for slot in 0..HOTKEY_TOTAL {
            let (r, c) = (slot / HOTKEY_COLS, slot % HOTKEY_COLS);
            let rect = Rect::new(
                x0 + c as f32 * pitch,
                top + r as f32 * row_h,
                DOCK_SLOT,
                DOCK_SLOT,
            );
            let resp = ui.interact(WidgetId(SLOT_BASE_ID + slot as u32), rect);
            if slot == self.slot {
                style::push_white(
                    ui,
                    draw::rounded_rect(
                        rect.x - 2.0,
                        rect.y - 2.0,
                        rect.w + 4.0,
                        rect.h + 4.0,
                        7.0,
                        style::ACCENT,
                    ),
                );
            }
            style::slot(ui, rect, resp.hovered());
            if let Some((path, tint)) = slot_icon(ctx, ctx.character.hotkeys.get_slot(slot)) {
                textures.want(&path);
                let pad = ((DOCK_SLOT - DOCK_ICON) / 2.0).floor();
                let icon = Rect::new(rect.x + pad, rect.y + pad, DOCK_ICON, DOCK_ICON);
                frame::image(ui, icon, path, tint);
            }
            if let Some(code) = slot_key(slot) {
                let label = ui.ctx.key_labels.display(code);
                let w = ui.atlas.measure_text(&label);
                let x = rect.x + ((DOCK_SLOT - w) / 2.0).floor();
                let baseline = rect.y + DOCK_SLOT + KEY_GAP + ui.atlas.ascent;
                style::outlined(ui, x, baseline, &label, style::DIM);
            }
            if resp.clicked() {
                self.slot = slot;
                put = Some(slot);
            }
        }

        if keys.remove {
            events.push(clear_slot(ctx.character, self.slot));
        }
        let Some(slot) = put else {
            return false;
        };
        // d45: a companion's skill: its level (it is not in the character's own list)
        let companion = match self.what {
            ToBar::Skill(skill) => super::skills::companion_skill_level(ctx, skill),
            _ => None,
        };
        let character = &mut *ctx.character;
        let event = match self.what {
            ToBar::Item { index, .. } => assign_item(character, slot, index),
            ToBar::Skill(skill) => {
                assign_skill(character, ctx.data.skill_use_level.as_ref(), slot, skill, companion)
            }
        };
        events.extend(event);
        true
    }
}

/// What a slot holds, as its icon: faint when the bar could not use it now (`HotkeyBarWindow` leaves those
/// out; here they show, so a slot is never put over unseen)
fn slot_icon(ctx: &BuildCtx, content: HotkeySlotContent) -> Option<(String, [f32; 4])> {
    let c = &*ctx.character;
    let tint = |there: bool| if there { [1.0; 4] } else { ABSENT };
    match content {
        HotkeySlotContent::Skill { skill, .. } => {
            Some((skill_icon_path(skill), tint(c.skills.knows(skill))))
        }
        HotkeySlotContent::Item { item_id } => {
            let held = c.inventory.find_by_item_id(item_id).is_some();
            Some((ctx.data.item_icon_path(item_id)?, tint(held)))
        }
        HotkeySlotContent::Empty => None,
    }
}

impl BarPicker {
    /// iOS: the skill bar as a small glass sheet over the menu: its four rows of nine as tiles (a tap puts the
    /// skill or item there), Empty and Cancel as big buttons (their taps pressed into `keys`); true once it is
    /// on the bar, or the item is gone
    #[allow(clippy::too_many_arguments)]
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        ctx: &mut BuildCtx,
        s: &frame::Sheet,
        keys: &mut Keys,
        hints: &[Hint],
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        use crate::glass;
        let Some(name) = self.name(ctx).map(str::to_string) else {
            return true;
        };
        let pad = 18.0;
        let cell = s.row();
        let cgap = 6.0;
        let grid_w = HOTKEY_COLS as f32 * cell + (HOTKEY_COLS as f32 - 1.0) * cgap;
        let grid_h = HOTKEY_ROWS as f32 * cell + (HOTKEY_ROWS as f32 - 1.0) * cgap;
        let lh = glass::line(ui, glass::BODY);
        let w = grid_w + 2.0 * pad;
        let h = glass::header_height(ui) + pad + lh + 10.0 + grid_h + 14.0 + cell + pad;
        let body = frame::glass_modal(ui, s, w, h, "Hotbar");
        let prompt = glass::fit(ui, &format!("Put {name} on a slot"), body.w - 2.0 * pad, glass::BODY);
        glass::text_centered(ui, body.x + body.w / 2.0, glass::baseline(ui, body.y + pad, glass::BODY), &prompt, glass::INK, glass::BODY);
        let shown: Vec<Hint> = hints.iter().copied().filter(|h| h.label != "put").collect();
        let bw = (cell * 2.4).floor();
        let n = shown.iter().filter(|h| h.key.is_some()).count() as f32;
        let bx = body.x + (body.w - (n * bw + (n - 1.0) * 10.0)) / 2.0;
        let buttons = Rect::new(bx.floor(), body.y + body.h - pad - cell, n * bw + (n - 1.0) * 10.0, cell);
        if let Some(key) = frame::glass_actions(ui, buttons, &shown) {
            keys.press(key);
        }

        let (row, col) = (self.slot / HOTKEY_COLS, self.slot % HOTKEY_COLS);
        let row = if keys.up { (row + HOTKEY_ROWS - 1) % HOTKEY_ROWS } else if keys.down { (row + 1) % HOTKEY_ROWS } else { row };
        let col = if keys.left { (col + HOTKEY_COLS - 1) % HOTKEY_COLS } else if keys.right { (col + 1) % HOTKEY_COLS } else { col };
        self.slot = row * HOTKEY_COLS + col;
        let x0 = body.x + pad;
        let y0 = body.y + pad + lh + 10.0;
        let mut put = keys.enter.then_some(self.slot);
        for slot in 0..HOTKEY_TOTAL {
            let (r, c) = (slot / HOTKEY_COLS, slot % HOTKEY_COLS);
            let rect = Rect::new(x0 + c as f32 * (cell + cgap), y0 + r as f32 * (cell + cgap), cell, cell);
            let resp = ui.interact(WidgetId(SLOT_BASE_ID + slot as u32), rect);
            glass::tile(ui, rect, slot == self.slot);
            if let Some((path, tint)) = slot_icon(ctx, ctx.character.hotkeys.get_slot(slot)) {
                textures.want(&path);
                let size = frame::icon_fit(cell);
                glass::image(ui, glass::centred_in(rect, size, size), nostalre_ui::draw::TextureRef::Named(path.into()), tint);
            }
            if resp.clicked() {
                self.slot = slot;
                put = Some(slot);
            }
        }
        if keys.remove {
            events.push(clear_slot(ctx.character, self.slot));
        }
        let Some(slot) = put else {
            return false;
        };
        // d45: a companion's skill: its level (it is not in the character's own list)
        let companion = match self.what {
            ToBar::Skill(skill) => super::skills::companion_skill_level(ctx, skill),
            _ => None,
        };
        let character = &mut *ctx.character;
        let event = match self.what {
            ToBar::Item { index, .. } => assign_item(character, slot, index),
            ToBar::Skill(skill) => assign_skill(character, ctx.data.skill_use_level.as_ref(), slot, skill, companion),
        };
        events.extend(event);
        true
    }
}

/// d20: the controller's picker: the bar drawn as the controller (the D-pad's quick slots in a cross, the set's
/// X / Y / B / RT in the face's diamond), each slot with its glyph and what it holds
const PAD_SLOTS: usize = 8;

impl BarPicker {
    /// The controller's picker (controller mode): X, Y or RT put it straight on that button's slot of the set shown
    /// (`direct`, the face's index); hold LT (set 2) or LT+LB (set 3) to show another set (`set`); the D-pad moves
    /// to any of the eight (B's and the quick slots too) and A puts it there. True when done
    #[allow(clippy::too_many_arguments)]
    pub fn build_pad(
        &mut self,
        ui: &mut UiFrame,
        ctx: &mut BuildCtx,
        s: &frame::Sheet,
        keys: &Keys,
        set: u8,
        direct: Option<u8>,
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        use crate::glass;
        use crate::pad_glyph::{self, PadGlyph, PadStyle};
        use nostalre_game::hotkey::PAD_SET_SLOTS;
        let Some(name) = self.name(ctx).map(str::to_string) else {
            return true;
        };
        let set = usize::from(set.min(2));
        let pad = 20.0;
        let lh = glass::line(ui, glass::BODY);
        let size = (s.row() * 0.85).floor();
        let arm = (size + 8.0).floor();
        let cluster = 2.0 * arm + size;
        let w = (2.0 * cluster + 3.0 * pad + 160.0).max(600.0);
        let h = glass::header_height(ui) + pad + 3.0 * lh + 28.0 + cluster + 24.0 + 30.0 + pad;
        let body = frame::glass_modal(ui, s, w, h, "Hotbar");
        let cx = body.x + body.w / 2.0;
        let prompt = glass::fit(ui, &format!("Put {name} on a button"), body.w - 2.0 * pad, glass::BODY);
        glass::text_centered(ui, cx, glass::baseline(ui, body.y + pad, glass::BODY), &prompt, glass::INK, glass::BODY);
        // ux: the buttons as glyphs, not a sentence
        // cl: LB / RB the set (every set's eight is reachable, B's and the D-pad's too)
        let hints: [(&[PadGlyph], &str); 4] =
            [(&[PadGlyph::X, PadGlyph::Y, PadGlyph::RT], "Put"), (&[PadGlyph::Dpad], "Pick"), (&[PadGlyph::A], "Put"), (&[PadGlyph::LB, PadGlyph::RB], "Set")];
        crate::glass_sheet::hint_bar(ui, Rect::new(body.x + pad, body.y + pad + lh + 4.0, body.w - 2.0 * pad, lh + 4.0), &hints, 1);

        // the two clusters: the quick slots left, the set's face right
        let top = body.y + pad + 3.0 * lh + 28.0;
        let lc = (body.x + pad + 50.0 + cluster / 2.0, top + cluster / 2.0);
        let rc = (body.x + body.w - pad - 70.0 - cluster / 2.0, top + cluster / 2.0);
        let at = |c: (f32, f32), dx: f32, dy: f32| Rect::new((c.0 + dx * arm - size / 2.0).floor(), (c.1 + dy * arm - size / 2.0).floor(), size, size);
        let y = at(rc, 0.0, -1.0);
        let b = at(rc, 1.0, 0.0);
        // X, Y, B, RT, then the D-pad's Up, Right, Down, Left
        let rects: [Rect; PAD_SLOTS] = [
            at(rc, -1.0, 0.0),
            y,
            b,
            Rect::new(b.x + size * 0.55, y.y - size * 0.15, (size * 0.86).floor(), (size * 0.86).floor()),
            at(lc, 0.0, -1.0),
            at(lc, 1.0, 0.0),
            at(lc, 0.0, 1.0),
            at(lc, -1.0, 0.0),
        ];
        // d20: the bottom-bar HUD: the same straight bar (the D-pad's four, then X Y B RT)
        let rects = if ui.ctx.pad_bar {
            let bs = (size * 0.9).floor();
            let g8 = 8.0;
            let total = 8.0 * bs + 7.0 * g8 + 24.0;
            let x0 = (body.x + (body.w - total) / 2.0).floor();
            let y = (top + cluster / 2.0 - bs / 2.0).floor();
            let at = |i: usize| {
                let k = i as f32;
                let extra = if i >= 4 { 24.0 } else { 0.0 };
                Rect::new(x0 + k * (bs + g8) + extra, y, bs, bs)
            };
            [at(4), at(5), at(6), at(7), at(0), at(1), at(2), at(3)]
        } else {
            rects
        };
        let glyphs = [PadGlyph::X, PadGlyph::Y, PadGlyph::B, PadGlyph::RT, PadGlyph::Up, PadGlyph::Right, PadGlyph::Down, PadGlyph::Left];
        // cl: the D-pad follows the set: its four are the set's slots 5-8
        let slot_of = |i: usize| PAD_SET_SLOTS * set + i;

        // the D-pad moves the focus to the nearest slot that way
        self.slot = self.slot.min(PAD_SLOTS - 1);
        let dir = if keys.up {
            Some((0.0, -1.0))
        } else if keys.down {
            Some((0.0, 1.0))
        } else if keys.left {
            Some((-1.0, 0.0))
        } else if keys.right {
            Some((1.0, 0.0))
        } else {
            None
        };
        if let Some((dx, dy)) = dir {
            let c = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let from = c(rects[self.slot]);
            let best = (0..PAD_SLOTS)
                .filter(|&i| i != self.slot)
                .filter_map(|i| {
                    let p = c(rects[i]);
                    let (vx, vy) = (p.0 - from.0, p.1 - from.1);
                    let along = vx * dx + vy * dy;
                    (along > 4.0).then_some((along + 2.5 * (vx * dy - vy * dx).abs(), i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, i)) = best {
                self.slot = i;
            }
        }

        let set_label = ["Set 1", "Set 2 (LT)", "Set 3 (LT + LB)"][set];
        if ui.ctx.pad_bar {
            let qx = (rects[4].x + rects[7].x + rects[7].w) / 2.0;
            let sx = (rects[0].x + rects[3].x + rects[3].w) / 2.0;
            let ty = rects[0].y - lh - 6.0;
            glass::text_centered(ui, qx, glass::baseline(ui, ty, 0.9), "D-pad", glass::INK_SOFT, 0.9);
            glass::text_centered(ui, sx, glass::baseline(ui, ty, 0.9), set_label, glass::INK, 0.9);
        } else {
            glass::text_centered(ui, lc.0, glass::baseline(ui, top - lh - 2.0, 0.9), "D-pad", glass::INK_SOFT, 0.9);
            glass::text_centered(ui, rc.0, glass::baseline(ui, top - lh - 2.0, 0.9), set_label, glass::INK, 0.9);
            pad_glyph::draw(ui, PadStyle::Xbox, PadGlyph::Dpad, lc.0, lc.1, 30.0, 0.8);
        }
        let mut put = keys.enter.then_some(self.slot);
        if let Some(face) = direct {
            put = Some(usize::from(face.min(3)));
        }
        for (i, r) in rects.iter().enumerate() {
            let resp = ui.interact(WidgetId(SLOT_BASE_ID + i as u32), *r);
            glass::tile(ui, *r, i == self.slot);
            if let Some((path, tint)) = slot_icon(ctx, ctx.character.hotkeys.get_slot(slot_of(i))) {
                textures.want(&path);
                let icon = frame::icon_fit(r.w);
                glass::image(ui, glass::centred_in(*r, icon, icon), nostalre_ui::draw::TextureRef::Named(path.into()), tint);
            }
            pad_glyph::draw(ui, PadStyle::Xbox, glyphs[i], r.x + r.w / 2.0, r.y + r.h, 22.0, 1.0);
            if resp.clicked() {
                self.slot = i;
                put = Some(i);
            }
        }
        // the sets: how to see the others
        let hint_y = top + cluster + 30.0;
        pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::LB, PadGlyph::RB], body.x + pad, hint_y, 20.0, "Set 1 / 2 / 3", glass::INK_SOFT, 0.9, 1.0);
        let x2 = body.x + pad + 180.0;
        pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::LT], x2, hint_y, 20.0, "Set 2 (+LB: Set 3)", glass::INK_SOFT, 0.9, 1.0);
        let x3 = x2 + 200.0;
        pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::B], x3, hint_y, 20.0, "Back", glass::INK_SOFT, 0.9, 1.0);

        let Some(i) = put else {
            return false;
        };
        let slot = slot_of(i);
        // d45: a companion's skill: its level (it is not in the character's own list)
        let companion = match self.what {
            ToBar::Skill(skill) => super::skills::companion_skill_level(ctx, skill),
            _ => None,
        };
        let character = &mut *ctx.character;
        let event = match self.what {
            ToBar::Item { index, .. } => assign_item(character, slot, index),
            ToBar::Skill(skill) => assign_skill(character, ctx.data.skill_use_level.as_ref(), slot, skill, companion),
        };
        events.extend(event);
        true
    }
}
