//! The refine window (rAthena's refine UI, opened by a refiner NPC): kRO's forge. An equipment goes in from the
//! inventory (double-click or drag), the server lists the materials that refine it, the player picks one (and
//! the Blacksmith Blessing where the level takes it) and refines; the forge plays the hammer, then the result.
//! Layout and frame timing as kRO's 2022 client shows them (`refining_renewal/` art).

use super::inventory_window::INV_WINDOW_ID;
use crate::helper::window_chrome::{draw_footer, draw_textured_quad, draw_titlebar, text_color};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_game::refine::{BLACKSMITH_BLESSING, MATERIAL_SLOTS, RefineBlock, refinable};
use nostalre_resources::ui::refining as art;
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const REFINE_WINDOW_ID: WidgetId = WidgetId(6000);
const MATERIAL_BASE: u32 = 6001;
const BLESSING_ID: WidgetId = WidgetId(6006);
const ITEM_SLOT_ID: WidgetId = WidgetId(6007);
const REFINE_ID: WidgetId = WidgetId(6008);
const BACK_ID: WidgetId = WidgetId(6009);
const AGAIN_ID: WidgetId = WidgetId(6010);
const CANCEL_ID: WidgetId = WidgetId(6011);
// pB2 (handheld): the glass refine's widgets
const G_CLOSE_ID: WidgetId = WidgetId(6012);
const G_REFINE_ID: WidgetId = WidgetId(6013);
const G_BACK_ID: WidgetId = WidgetId(6014);
const G_AGAIN_ID: WidgetId = WidgetId(6015);
const G_SCROLL: (WidgetId, WidgetId) = (WidgetId(6016), WidgetId(6017));
const G_BLESSING_ID: WidgetId = WidgetId(6018);
const G_ROW_BASE: u32 = 6020;
const G_ROWS_MAX: usize = 20;
const G_MATERIAL_BASE: u32 = 6040;
// mB: upright, back from the forge to the bag's list
const G_CHANGE_ID: WidgetId = WidgetId(6046);

const WIN_W: f32 = 262.0;
const TITLE_H: f32 = 17.0;
const ART_Y: f32 = TITLE_H + 1.0;
const ART_H: f32 = 301.0;
const FOOTER_H: f32 = 30.0;
const WIN_H: f32 = ART_Y + ART_H + FOOTER_H;

// Positions inside the forge art
const HEX_X0: f32 = 10.0;
const HEX_STEP: f32 = 49.0;
const HEX_Y: f32 = 38.0;
const HEX_W: f32 = 46.0;
const HEX_H: f32 = 53.0;
const BLESSING_X: f32 = 206.0;
// Icons centred in the forge's two hexagons beside the spirit
const CHOSEN_MATERIAL: (f32, f32) = (79.0, 132.0);
const CHOSEN_BLESSING: (f32, f32) = (160.0, 132.0);
const ITEM_SLOT: Rect = Rect {
    x: 106.0,
    y: 185.0,
    w: 50.0,
    h: 45.0,
};
const ITEM_NAME_Y: f32 = 240.0;
const REFINE_BTN: Rect = Rect {
    x: 83.0,
    y: 245.0,
    w: 96.0,
    h: 48.0,
};
const BACK_BTN: Rect = Rect {
    x: 19.0,
    y: 250.0,
    w: 101.0,
    h: 38.0,
};
const AGAIN_BTN: Rect = Rect {
    x: 141.0,
    y: 250.0,
    w: 101.0,
    h: 50.0,
};
const ICON: f32 = 24.0;

// Frame timing: the empty forge loops and an item's panel slides in once at 250 ms a frame; the hammer and the
// result play once at 100 ms, then the result loops at 75 ms
const IDLE_MS: u64 = 250;
const PLAY_MS: u64 = 100;
const RESULT_LOOP_MS: u64 = 75;

const WAIT: [&str; 4] = [art::WAIT_0, art::WAIT_1, art::WAIT_2, art::WAIT_3];
const READY_A: [&str; 3] = [art::READY_A_0, art::READY_A_1, art::READY_A_2];
const READY_B: [&str; 3] = [art::READY_B_0, art::READY_B_1, art::READY_B_2];
const PROCESS_A: [&str; 14] = [
    art::PROCESS_A_0,
    art::PROCESS_A_1,
    art::PROCESS_A_2,
    art::PROCESS_A_3,
    art::PROCESS_A_4,
    art::PROCESS_A_5,
    art::PROCESS_A_6,
    art::PROCESS_A_7,
    art::PROCESS_A_8,
    art::PROCESS_9,
    art::PROCESS_10,
    art::PROCESS_11,
    art::PROCESS_12,
    art::PROCESS_13,
];
const PROCESS_B: [&str; 14] = [
    art::PROCESS_B_0,
    art::PROCESS_B_1,
    art::PROCESS_B_2,
    art::PROCESS_B_3,
    art::PROCESS_B_4,
    art::PROCESS_B_5,
    art::PROCESS_B_6,
    art::PROCESS_B_7,
    art::PROCESS_B_8,
    art::PROCESS_9,
    art::PROCESS_10,
    art::PROCESS_11,
    art::PROCESS_12,
    art::PROCESS_13,
];
const SUCCESS: [&str; 9] = [
    art::SUCCESS_0,
    art::SUCCESS_1,
    art::SUCCESS_2,
    art::SUCCESS_3,
    art::SUCCESS_4,
    art::SUCCESS_5,
    art::SUCCESS_6,
    art::SUCCESS_7,
    art::SUCCESS_8,
];
const SUCCESS_WAIT: [&str; 8] = [
    art::SUCCESS_9,
    art::SUCCESS_10,
    art::SUCCESS_11,
    art::SUCCESS_12,
    art::SUCCESS_13,
    art::SUCCESS_14,
    art::SUCCESS_15,
    art::SUCCESS_16,
];
const FAIL: [&str; 15] = [
    art::FAIL_0,
    art::FAIL_1,
    art::FAIL_2,
    art::FAIL_3,
    art::FAIL_4,
    art::FAIL_5,
    art::FAIL_6,
    art::FAIL_7,
    art::FAIL_8,
    art::FAIL_9,
    art::FAIL_10,
    art::FAIL_11,
    art::FAIL_12,
    art::FAIL_13,
    art::FAIL_14,
];
const FAIL_WAIT: [&str; 5] = [
    art::FAIL_15,
    art::FAIL_16,
    art::FAIL_17,
    art::FAIL_18,
    art::FAIL_19,
];
const SLOT_BLUE: [&str; MATERIAL_SLOTS] = [
    art::SLOT_BLUE_0,
    art::SLOT_BLUE_1,
    art::SLOT_BLUE_2,
    art::SLOT_BLUE_3,
];

const REFINE_TEX: ButtonTextures = ButtonTextures {
    normal: art::BT_REFINE_NORMAL,
    hover: art::BT_REFINE_NORMAL,
    pressed: art::BT_REFINE_PRESS,
};
const BACK_TEX: [ButtonTextures; 2] = [
    ButtonTextures {
        normal: art::BT_RETURN_SUCCESS_NORMAL,
        hover: art::BT_RETURN_SUCCESS_NORMAL,
        pressed: art::BT_RETURN_SUCCESS_PRESS,
    },
    ButtonTextures {
        normal: art::BT_RETURN_FAIL_NORMAL,
        hover: art::BT_RETURN_FAIL_NORMAL,
        pressed: art::BT_RETURN_FAIL_PRESS,
    },
];
const AGAIN_TEX: [ButtonTextures; 2] = [
    ButtonTextures {
        normal: art::BT_AGAIN_SUCCESS_NORMAL,
        hover: art::BT_AGAIN_SUCCESS_NORMAL,
        pressed: art::BT_AGAIN_SUCCESS_PRESS,
    },
    ButtonTextures {
        normal: art::BT_AGAIN_FAIL_NORMAL,
        hover: art::BT_AGAIN_FAIL_NORMAL,
        pressed: art::BT_AGAIN_FAIL_PRESS,
    },
];
const AGAIN_DISABLED: [&str; 2] = [art::BT_AGAIN_SUCCESS_DISABLE, art::BT_AGAIN_FAIL_DISABLE];
const CANCEL_TEX: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
};

const RATE_COLOR: [f32; 4] = [
    0x29 as f32 / 255.0,
    0x63 as f32 / 255.0,
    0xde as f32 / 255.0,
    1.0,
];
const NAME_COLOR: [f32; 4] = [
    0x10 as f32 / 255.0,
    0x21 as f32 / 255.0,
    0x42 as f32 / 255.0,
    1.0,
];
const BUTTON_TEXT: [f32; 4] = [
    0x10 as f32 / 255.0,
    0x18 as f32 / 255.0,
    0x39 as f32 / 255.0,
    1.0,
];
const WHITE: [f32; 4] = [1.0; 4];
const DISABLED_TEXT: [f32; 4] = [0.55, 0.6, 0.72, 1.0];
const NOTICE_RED: [f32; 4] = [0.85, 0.1, 0.1, 1.0];
const NOTICE_BLUE: [f32; 4] = [0.1, 0.2, 0.85, 1.0];
const NOTICE_MS: u64 = 3000;

// msgstringtable lines
const MSG_TITLE: u16 = 3241;
const MSG_SUCCESS_RATE: u16 = 3724;
const MSG_UPGRADE_SUCCESS: u16 = 2971;
const MSG_UPGRADE_FAIL: u16 = 2972;
const MSG_RATE: u16 = 3285;
const MSG_BACK: u16 = 2973;
const MSG_USE_BLESSING: u16 = 2967;
const MSG_NO_ZENY: u16 = 2968;
const MSG_NO_BLESSING: u16 = 2969;
const MSG_NOT_REFINABLE: u16 = 2970;
const MSG_NO_MATERIAL: u16 = 3243;
const MSG_DESTROYED: u16 = 3246;

/// What the forge is doing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Empty, or an item in and waiting for the choice
    Ready,
    /// The hammer, until the server answers
    Hammer { since: u64, guarded: bool },
    /// The result: the hammer plays out, then the result's frames from `from` (never before the hammer ends);
    /// `broke`: the item is gone
    Result {
        hammer: u64,
        from: u64,
        guarded: bool,
        success: bool,
        broke: bool,
    },
}

pub struct RefineWindow {
    pub has_grf_textures: bool,
    phase: Phase,
    notice: Option<(u16, bool, u64)>,
    /// The item the panel last slid in for, and when
    ready_for: Option<u16>,
    ready_since: u64,
    /// pB2 (handheld): the bag list's first row shown, and the item it last scrolled to
    glass_offset: usize,
    glass_follow: Option<u16>,
    /// mB: upright, the list shown again over an item already in
    glass_choosing: bool,
    /// fx2 (rv2 F40): the item whose material was picked for the player (the ore held)
    auto_picked: Option<u16>,
}

impl Default for RefineWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl RefineWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            phase: Phase::Ready,
            notice: None,
            ready_for: None,
            ready_since: 0,
            glass_offset: 0,
            glass_follow: None,
            glass_choosing: false,
            auto_picked: None,
        }
    }

    fn close(&mut self, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        ctx.character.refine.close();
        self.phase = Phase::Ready;
        self.notice = None;
        vec![GameEvent::RequestRefineClose]
    }

    fn notify(&mut self, msg_id: u16, error: bool, now: u64) {
        self.notice = Some((msg_id, error, now));
    }

    /// Asks for the refine the choice makes, or says what is missing
    fn refine(&mut self, ctx: &mut BuildCtx, now: u64, events: &mut Vec<GameEvent>) {
        let session = &mut ctx.character.refine;
        match session.request(&ctx.character.inventory) {
            Ok(request) => {
                session.start();
                self.phase = Phase::Hammer {
                    since: now,
                    guarded: session.blessings() > 0,
                };
                self.notice = None;
                events.push(GameEvent::RequestRefine {
                    index: request.index,
                    material: request.material,
                    blessing: request.blessing,
                });
            }
            Err(RefineBlock::NoMaterialChosen) => {}
            Err(RefineBlock::NoMaterial) => self.notify(MSG_NO_MATERIAL, true, now),
            Err(RefineBlock::NoZeny) => self.notify(MSG_NO_ZENY, true, now),
            Err(RefineBlock::NoBlessing) => self.notify(MSG_NO_BLESSING, true, now),
        }
    }

    /// The frame the forge shows now
    fn frame(&self, ctx: &BuildCtx, now: u64) -> &'static str {
        let session = &ctx.character.refine;
        match self.phase {
            Phase::Ready if session.item().is_none() => looped(&WAIT, now, IDLE_MS),
            Phase::Ready => {
                let panel = if session.blessings() > 0 {
                    &READY_A
                } else {
                    &READY_B
                };
                held(panel, now - self.ready_since, IDLE_MS)
            }
            Phase::Hammer { since, guarded } => held(hammer_frames(guarded), now - since, PLAY_MS),
            Phase::Result {
                hammer,
                from,
                guarded,
                success,
                ..
            } => {
                let (play, wait) = if success {
                    (&SUCCESS[..], &SUCCESS_WAIT[..])
                } else {
                    (&FAIL[..], &FAIL_WAIT[..])
                };
                if now < from {
                    held(hammer_frames(guarded), now - hammer, PLAY_MS)
                } else if now - from < play.len() as u64 * PLAY_MS {
                    held(play, now - from, PLAY_MS)
                } else {
                    looped(wait, now, RESULT_LOOP_MS)
                }
            }
        }
    }

    /// Whether the result's frames have played out, so its buttons show
    fn result_shown(&self, now: u64) -> Option<(bool, bool)> {
        match self.phase {
            Phase::Result {
                from,
                success,
                broke,
                ..
            } => {
                let length = if success { SUCCESS.len() } else { FAIL.len() } as u64 * PLAY_MS;
                (now >= from + length).then_some((success, broke))
            }
            _ => None,
        }
    }
}

fn hammer_frames(guarded: bool) -> &'static [&'static str] {
    if guarded { &PROCESS_A } else { &PROCESS_B }
}

/// A looping animation's frame at `now`, `ms` a frame
fn looped(frames: &[&'static str], now: u64, ms: u64) -> &'static str {
    frames[(now / ms) as usize % frames.len()]
}

/// A once-played animation's frame `played` ms in, `ms` a frame, its last frame held
fn held(frames: &[&'static str], played: u64, ms: u64) -> &'static str {
    frames[((played / ms) as usize).min(frames.len() - 1)]
}

fn draw_icon(ui: &mut UiFrame, ctx: &BuildCtx, item_id: u32, x: f32, y: f32) {
    if let Some(path) = ctx.data.item_icon_path(item_id) {
        draw_textured_quad(ui, x, y, ICON, ICON, path);
    }
}

/// One hexagon of the row over the forge: the item's icon, lit when chosen, how many the player carries over how
/// many a refine takes, the name on hover. Whether it was clicked.
fn hex_slot(
    ui: &mut UiFrame,
    ctx: &BuildCtx,
    id: WidgetId,
    hex: Rect,
    item_id: u32,
    needed: u8,
    lit: Option<&'static str>,
) -> bool {
    let response = ui.interact(id, hex);
    if let Some(lit) = lit {
        draw_textured_quad(ui, hex.x, hex.y, hex.w, hex.h, lit);
    }
    draw_icon(ui, ctx, item_id, hex.x + 11.0, hex.y + 14.0);
    let carried = ctx.character.inventory.count_of(item_id);
    ui.text_centered(
        hex.x - 2.0,
        hex.y + HEX_H + 12.0,
        50.0,
        &format!("{carried}/{needed}"),
        NAME_COLOR,
    );
    if response.hovered() {
        ui.any_interactive_hovered = true;
        ui.tooltip(
            hex.x + HEX_W / 2.0,
            hex.y,
            &ctx.data.item_name_for(item_id, true),
        );
    }
    response.clicked()
}

impl RefineWindow {
    /// pB2 (handheld): the refine as a glass sheet at the HUD's scale, not kRO's forge magnified
    pub fn glass_look() -> bool {
        nostalre_resources::platform::handheld()
    }

    /// pB2 (handheld): one sheet over the screen's middle. Left, the equipment in the bag that can be refined (a
    /// tap puts one in); right, the item large, the materials the server offers as tiles (carried, success rate,
    /// zeny), the Blacksmith Blessing where the level takes it, then Refine. Under the hammer "Refining…"; the
    /// result as words in its colour, with Back and Refine again. A controller moves among the rows, tiles and
    /// buttons with the window focus (A taps, B closes).
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx, now: u64) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let title = ctx.data.msg_or(MSG_TITLE, &[], "Refine");
        let title = if title.trim().is_empty() { "Refine".to_string() } else { title };
        // mB: the shared sheet (upright over the game's part; the ✕ left out with a controller: B closes)
        let s = glass_sheet::open(ui, REFINE_WINDOW_ID, &title, (1100.0, 620.0));
        let touch = s.touch;
        let c = s.content;
        let ready = self.phase == Phase::Ready;
        let shown = self.result_shown(now);
        let lh = glass::line(ui, 1.0);
        let item = ctx.character.refine.item().and_then(|index| ctx.character.inventory.get_item(index)).cloned();
        if item.is_none() || !ready {
            self.glass_choosing = false;
        }
        let layout = refine_layout(c, item.is_some() && !self.glass_choosing);
        let narrow = layout.narrow;

        // the bag's equipment that can go in
        if let Some(list) = layout.list {
            glass::face(ui, list, 16.0);
            let y = glass_sheet::caption(ui, list.x + 14.0, list.y + 10.0, "Equipment in your bag");
            let rows_area = Rect::new(list.x + 8.0, y, list.w - 16.0, list.y + list.h - 8.0 - y);
            let items: Vec<nostalre_game::item::Item> =
                ctx.character.inventory.all_items().iter().filter(|i| refinable(i)).cloned().collect();
            let row_h = touch.max(lh + 16.0);
            let mut offset = self.glass_offset;
            // keep the item in the forge in sight
            let keep = if self.glass_follow != ctx.character.refine.item() {
                self.glass_follow = ctx.character.refine.item();
                ctx.character.refine.item().and_then(|ix| items.iter().position(|i| i.index == ix))
            } else {
                None
            };
            let rows = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, rows_area, row_h, &mut offset, items.len(), keep);
            self.glass_offset = offset;
            if items.is_empty() {
                glass_sheet::empty(ui, rows_area, "Nothing to refine");
            }
            for (i, r, tapped, _, right) in rows {
                let item = &items[i];
                let picked = ctx.character.refine.item() == Some(item.index);
                glass::row(ui, r, picked);
                let icon = (row_h - 14.0).min(32.0).floor();
                if let Some(path) = item.icon_path() {
                    glass::image(ui, Rect::new(r.x + 10.0, r.y + ((r.h - icon) / 2.0).floor(), icon, icon), nostalre_ui::draw::TextureRef::Named(path.into()), glass::WHITE);
                }
                // fx2 (rv2 F56): the refine level right-aligned, and only above +0 (every row started "+0")
                let level = refine_tag(item.refining_level);
                let lw = if level.is_empty() { 0.0 } else { glass::measure_bold(ui, &level, 1.0) + 12.0 };
                if !level.is_empty() {
                    glass::text_right(ui, r.x + r.w - 12.0, glass::baseline_in(ui, r, 1.0), &level, glass::BLUE_BOTTOM, 1.0);
                }
                let name = glass::fit_bold(ui, &item.name, r.w - icon - 30.0 - lw, 1.0);
                glass::text_bold(ui, r.x + icon + 20.0, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
                if right {
                    events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
                } else if tapped && ready {
                    self.glass_choosing = false;
                    if !picked {
                        events.push(GameEvent::RequestRefineSelect { index: item.index });
                    }
                }
            }
        }

        // the forge: the item, the materials, the result
        let mut actions: Vec<(WidgetId, String, bool, bool)> = Vec::new();
        let mut act: Vec<u8> = Vec::new(); // 0 refine, 1 back, 2 again, 3 change item
        if let Some(pane) = layout.forge {
            glass::face(ui, pane, 16.0);
            let px = pane.x + 18.0;
            let pw = pane.w - 36.0;
            let mut y = pane.y + 14.0;
            let big = (touch * if narrow { 1.1 } else { 1.3 }).floor();
            match &item {
                Some(it) => {
                    let ring = Rect::new(px, y, big, big);
                    glass::medallion(ui, ring);
                    if let Some(path) = it.icon_path() {
                        let ic = (big * 0.6).floor();
                        glass::image(ui, glass::centred_in(ring, ic, ic), nostalre_ui::draw::TextureRef::Named(path.into()), glass::WHITE);
                    }
                    let name = if shown.is_some_and(|(_, broke)| broke) {
                        ctx.data.msg_or(MSG_DESTROYED, &[], "This item has been destroyed.")
                    } else if ready || shown.is_some() {
                        refined_name(it)
                    } else {
                        // under the hammer the new level waits for the result to play
                        String::from("Refining…")
                    };
                    let name = glass::fit_bold(ui, &name, pw - big - 16.0, glass::TITLE);
                    glass::text_bold(ui, px + big + 16.0, glass::baseline(ui, y + (big - glass::line(ui, glass::TITLE)) / 2.0, glass::TITLE), &name, glass::INK, glass::TITLE);
                }
                None => {
                    // ux: nothing until an equipment is picked (no instructions)
                }
            }
            y += big + 14.0;

            // the materials and the blessing, while choosing
            if ready && item.is_some() {
                let materials = ctx.character.refine.materials().to_vec();
                // fx2 (rv2 F40): the ore you hold is the one picked (once for each item put in)
                let index = item.as_ref().map(|i| i.index);
                if self.auto_picked != index {
                    self.auto_picked = index;
                    let held: Vec<i32> = materials.iter().map(|m| ctx.character.inventory.count_of(m.item_id)).collect();
                    let at = ctx.character.refine.selected_slot();
                    if let Some(slot) = held_pick(&held, at) {
                        ctx.character.refine.select(slot);
                    }
                }
                if materials.is_empty() {
                    self.notice.get_or_insert((MSG_NOT_REFINABLE, true, now));
                }
                let blessings = ctx.character.refine.blessings();
                let n = materials.len() + usize::from(blessings > 0);
                // the rows keep a line under them for the rate, the notice its own at the pane's foot
                let room = (pane.y + pane.h - 12.0 - glass::line(ui, glass::BODY) - 10.0 - y).max(touch);
                let tiles = material_places(Rect::new(px, y, pw, room), n, touch, lh, narrow);
                // fx2 (rv2 F43): one name size for the tiles: the smallest any of them needs ("Enriched Oridecon")
                let name_cap = tiles.first().map_or(1.0, |t| {
                    let room = if t.h < 28.0 + 2.0 * lh + 10.0 { t.w - 28.0 - 28.0 } else { t.w - 28.0 - 26.0 };
                    materials
                        .iter()
                        .map(|m| ctx.data.item_name_for(m.item_id, true))
                        .chain((blessings > 0).then(|| ctx.data.item_name_for(BLACKSMITH_BLESSING, true)))
                        .map(|n| glass::fit_scale(ui, &n, room, 1.0))
                        .fold(1.0, f32::min)
                });
                for (slot, m) in materials.iter().enumerate() {
                    let r = tiles[slot];
                    let picked = ctx.character.refine.selected_slot() == Some(slot);
                    let carried = ctx.character.inventory.count_of(m.item_id);
                    let lines = [
                        ctx.data.item_name_for(m.item_id, true),
                        format!("{}% · {} z", m.chance, format_z(m.zeny)),
                        format!("You have {carried}"),
                    ];
                    if material_tile(ui, WidgetId(G_MATERIAL_BASE + slot as u32), r, ctx.data.item_icon_path(m.item_id), &lines, picked, carried > 0, name_cap) {
                        ctx.character.refine.select(slot);
                    }
                }
                if blessings > 0 {
                    let r = tiles[materials.len()];
                    let carried = ctx.character.inventory.count_of(BLACKSMITH_BLESSING);
                    let on = ctx.character.refine.use_blessing();
                    let lines = [
                        ctx.data.item_name_for(BLACKSMITH_BLESSING, true),
                        format!("Guards it: {blessings} used"),
                        if on { "On".to_string() } else { format!("Off · you have {carried}") },
                    ];
                    if material_tile(ui, G_BLESSING_ID, r, ctx.data.item_icon_path(BLACKSMITH_BLESSING), &lines, on, carried >= i32::from(blessings), name_cap) {
                        ctx.character.refine.toggle_blessing();
                        if ctx.character.refine.use_blessing() {
                            self.notify(MSG_USE_BLESSING, false, now);
                        }
                    }
                }
                y = tiles.iter().map(|t| t.y + t.h).fold(y, f32::max) + 14.0;
            }

            // the result
            match (self.phase, shown) {
                (Phase::Ready, _) => {
                    if let Some(m) = ctx.character.refine.selected().copied() {
                        // ux: the material's card says the rate and the cost; the zeny line only when it is short
                        let have = ctx.character.inventory.zeny.max(0) as u32;
                        if have < m.zeny {
                            let s = format!("You have {} z", format_z(have));
                            glass::text(ui, px, glass::baseline(ui, y, glass::BODY), &s, glass::WARN, glass::BODY);
                            y += glass::line(ui, glass::BODY) + 4.0;
                        }
                    }
                    // st: what the +1 adds, the safe line, what a failure costs (the server's refine table)
                    if let Some(it) = &item {
                        let foot = pane.y + pane.h - 12.0;
                        let (blessing, material) = (ctx.character.refine.use_blessing(), ctx.character.refine.selected().map(|m| m.item_id));
                        for (line, colour) in preview_lines(it, material, blessing) {
                            for l in glass::wrap(ui, &line, pw, 1.0) {
                                if y + lh > foot {
                                    break;
                                }
                                glass::text(ui, px, glass::baseline(ui, y, 1.0), &l, colour, 1.0);
                                y += lh;
                            }
                        }
                    }
                }
                (_, Some((success, broke))) => {
                    let (text, colour) = if success {
                        (ctx.data.msg_or(MSG_UPGRADE_SUCCESS, &[], "Upgrade success!"), glass::GOOD)
                    } else if broke {
                        (ctx.data.msg_or(MSG_DESTROYED, &[], "This item has been destroyed."), glass::WARN)
                    } else {
                        (ctx.data.msg_or(MSG_UPGRADE_FAIL, &[], "Upgrade failed!"), glass::WARN)
                    };
                    let text = glass::fit_bold(ui, &text, pw, glass::TITLE);
                    glass::text_bold(ui, px, glass::baseline(ui, y, glass::TITLE), &text, colour, glass::TITLE);
                }
                _ => {
                    let dots = ".".repeat(1 + (now / 300 % 3) as usize);
                    glass::text_bold(ui, px, glass::baseline(ui, y, glass::TITLE), &format!("The hammer falls{dots}"), glass::INK_SOFT, glass::TITLE);
                }
            }

            // the notice at the pane's foot
            if ctx.character.refine.take_refused() {
                self.notify(MSG_NOT_REFINABLE, true, now);
            }
            if let Some((msg_id, error, since)) = self.notice {
                if !error || now - since < NOTICE_MS {
                    let text = ctx.data.msg_or(msg_id, &[], "");
                    let lines = glass::wrap(ui, &text, pw, 1.0);
                    let n = lines.len().min(2);
                    for (k, l) in lines.iter().take(2).enumerate() {
                        let ly = pane.y + pane.h - 12.0 - (n - k) as f32 * lh;
                        glass::text(ui, px, glass::baseline(ui, ly, 1.0), l, if error { glass::WARN } else { glass::BLUE_BOTTOM }, 1.0);
                    }
                } else {
                    self.notice = None;
                }
            }
        }

        // the actions at the sheet's foot
        if narrow && ready && item.is_some() && layout.list.is_none() {
            actions.push((G_CHANGE_ID, "Change item".into(), false, true));
            act.push(3);
        }
        if ready && item.is_some() && layout.forge.is_some() {
            // fx2 (rv2 F40): the button says why it cannot ("Need 1 Phracon"), not greyed in silence
            let block = ctx.character.refine.request(&ctx.character.inventory).err();
            let material = ctx.character.refine.selected().map(|m| (ctx.data.item_name_for(m.item_id, true), m.zeny));
            let (label, enabled) = refine_button(&title, block, material, ctx.character.refine.blessings());
            actions.push((G_REFINE_ID, label, true, enabled));
            act.push(0);
        }
        if let Some((_, broke)) = shown {
            actions.push((G_BACK_ID, ctx.data.msg_or(MSG_BACK, &[], "Back"), false, true));
            act.push(1);
            let can_again = !broke && ctx.character.refine.request(&ctx.character.inventory).is_ok();
            actions.push((G_AGAIN_ID, "Again".into(), true, can_again));
            act.push(2);
        }
        let labels: Vec<(WidgetId, &str, bool, bool)> = actions.iter().map(|(id, l, p, e)| (*id, l.as_str(), *p, *e)).collect();
        let (tapped, start) = s.actions(ui, &labels);
        match tapped.map(|k| act[k]) {
            Some(0) | Some(2) => self.refine(ctx, now, &mut events),
            Some(1) => {
                if shown.is_some_and(|(_, broke)| broke) {
                    ctx.character.refine.clear_item();
                }
                self.phase = Phase::Ready;
                self.ready_since = now;
            }
            Some(3) => self.glass_choosing = true,
            _ => {}
        }
        let hint = if item.is_none() {
            ""
        } else if ready && ctx.character.refine.selected().is_none() {
            ""
        } else {
            ""
        };
        s.hints(ui, start, &[(&[G::A], "Pick"), (&[G::R3], "Info")], hint);

        // the ✕ last, over the header's corner: closes even under the hammer (the server drops a refused refine)
        if s.close(ui, G_CLOSE_ID) {
            events.extend(self.close(ctx));
        }
        events
    }
}

/// mB: the glass refine's parts in the sheet's content `c`. Wide: the bag's list on the left, the forge on the
/// right. Narrow (upright): one at a time: the list until an item is in (`forging`), then the forge ("Change item"
/// brings the list back)
#[derive(Debug, Clone, Copy)]
pub(crate) struct RefineLayout {
    pub list: Option<Rect>,
    pub forge: Option<Rect>,
    pub narrow: bool,
}

pub(crate) fn refine_layout(c: Rect, forging: bool) -> RefineLayout {
    let gap = crate::glass_sheet::GAP + 2.0;
    if c.w >= 760.0 {
        let left_w = ((c.w - gap) * 0.42).floor();
        return RefineLayout {
            list: Some(Rect::new(c.x, c.y, left_w, c.h)),
            forge: Some(Rect::new(c.x + left_w + gap, c.y, c.w - left_w - gap, c.h)),
            narrow: false,
        };
    }
    if forging {
        RefineLayout { list: None, forge: Some(c), narrow: true }
    } else {
        RefineLayout { list: Some(c), forge: None, narrow: true }
    }
}

/// mB: where `n` material tiles go in `area`: side by side (three lines each) on a wide sheet while each keeps 130 wide; else
/// one under another as single-line rows a touch tall, in two columns when they would not fit in one
pub(crate) fn material_places(area: Rect, n: usize, touch: f32, lh: f32, narrow: bool) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let side = ((area.w - (n as f32 - 1.0) * 10.0) / n as f32).min(230.0).floor();
    if !narrow && side >= 130.0 {
        let th = (touch + 2.0 * lh + 10.0).floor();
        return (0..n).map(|k| Rect::new(area.x + k as f32 * (side + 10.0), area.y, side, th)).collect();
    }
    let h = touch;
    let fit = (((area.h + 8.0) / (h + 8.0)).floor() as usize).max(1);
    let cols = if n > fit { 2 } else { 1 };
    let w = ((area.w - (cols as f32 - 1.0) * 10.0) / cols as f32).floor();
    (0..n).map(|k| Rect::new(area.x + (k % cols) as f32 * (w + 10.0), area.y + (k / cols) as f32 * (h + 8.0), w, h)).collect()
}

/// st: the refine preview's lines and their colours: the +1's gain, the safe line, what a failure costs (warned
/// where the item breaks or drops a level); nothing while the server's database is not read or has no table for it
pub(crate) fn preview_lines(item: &nostalre_game::item::Item, material: Option<u32>, blessing: bool) -> Vec<(String, [f32; 4])> {
    use crate::glass;
    use nostalre_game::refine::RefinePreview;
    let Some(db) = nostalre_game::item_db::ItemDb::get() else {
        return Vec::new();
    };
    let Some(p) = db.item(item.item_id).and_then(|e| RefinePreview::of(db, e, item.refining_level, material, blessing)) else {
        return Vec::new();
    };
    let mut out = vec![(p.gain_line(), glass::INK), (p.safe_line(), if p.next <= p.safe { glass::GOOD } else { glass::INK_SOFT })];
    if let Some((l, warn)) = p.failure_line() {
        out.push((l, if warn { glass::WARN } else { glass::INK_SOFT }));
    }
    out
}

/// "+7 Sword"; ul (audit): "+0 Knife" too, the level the refine starts from
fn refined_name(item: &nostalre_game::item::Item) -> String {
    // fx2 (rv2 F56): "+0" left out
    if item.refining_level > 0 { format!("+{} {}", item.refining_level, item.name) } else { item.name.clone() }
}

/// fx2 (rv2 F56): a row's refine level, "" at +0
pub(crate) fn refine_tag(level: u8) -> String {
    if level > 0 { format!("+{level}") } else { String::new() }
}

/// fx2 (rv2 F40): the material to pick for the player: the picked one if held, else the first held, else none
/// (`held[slot]` the count carried of each)
pub(crate) fn held_pick(held: &[i32], picked: Option<usize>) -> Option<usize> {
    if picked.is_some_and(|p| held.get(p).is_some_and(|&n| n > 0)) {
        return None;
    }
    held.iter().position(|&n| n > 0).filter(|&slot| Some(slot) != picked)
}

/// fx2 (rv2 F40): the refine button's label and whether it takes a tap: the verb when the refine can go, else what is
/// missing ("Need 1 Phracon", "Need 2,000 z", "Pick a material")
pub(crate) fn refine_button(title: &str, block: Option<nostalre_game::refine::RefineBlock>, material: Option<(String, u32)>, blessings: u8) -> (String, bool) {
    use nostalre_game::refine::RefineBlock as B;
    match (block, material) {
        (None, _) => (title.to_string(), true),
        (Some(B::NoMaterial), Some((name, _))) => (format!("Need 1 {name}"), false),
        (Some(B::NoZeny), Some((_, z))) => (format!("Need {} z", format_z(z)), false),
        (Some(B::NoBlessing), _) => (format!("Need {blessings} Blessings"), false),
        _ => ("Pick a material".to_string(), false),
    }
}

fn format_z(z: u32) -> String {
    crate::helper::format::format_thousands(i64::from(z))
}

/// A material's glass tile: its icon and three lines, lit when picked; faint when none is carried. Whether tapped
fn material_tile(
    ui: &mut UiFrame,
    id: WidgetId,
    r: Rect,
    icon: Option<String>,
    lines: &[String; 3],
    picked: bool,
    have: bool,
    name_cap: f32,
) -> bool {
    use crate::glass;
    let resp = ui.interact(id, r);
    glass::tile(ui, r, picked);
    let lh = glass::line(ui, 1.0);
    let ic = 28.0;
    let tint = if have { glass::WHITE } else { [1.0, 1.0, 1.0, 0.45] };
    let ink = if have { glass::INK_SOFT } else { glass::INK_FAINT };
    if r.h < ic + 2.0 * lh + 10.0 {
        // mB: a row a touch tall (upright): the icon, the name over the rate, price and how many you carry
        if let Some(path) = icon {
            glass::image(ui, Rect::new(r.x + 10.0, r.y + ((r.h - ic) / 2.0).floor(), ic, ic), nostalre_ui::draw::TextureRef::Named(path.into()), tint);
        }
        let x = r.x + ic + 18.0;
        let room = r.w - ic - 28.0;
        let rest = format!("{} · {}", lines[1], lines[2]);
        let small = glass::line(ui, 0.9);
        if r.h >= lh + small + 6.0 {
            let top = r.y + ((r.h - lh - small) / 2.0).floor();
            let ns = glass::fit_scale(ui, &lines[0], room, name_cap);
            let name = glass::fit_bold(ui, &lines[0], room, ns);
            glass::text_bold(ui, x, glass::baseline(ui, top, 1.0), &name, glass::INK, ns);
            let rest = glass::fit(ui, &rest, room, 0.9);
            glass::text(ui, x, glass::baseline(ui, top + lh, 0.9), &rest, if have { ink } else { glass::WARN }, 0.9);
        } else {
            let rest_w = glass::measure(ui, &rest, 0.9).min(r.w * 0.55);
            let rest = glass::fit(ui, &rest, rest_w + 1.0, 0.9);
            glass::text_right(ui, r.x + r.w - 10.0, glass::baseline_in(ui, r, 0.9), &rest, ink, 0.9);
            let name = glass::fit_bold(ui, &lines[0], (room - rest_w - 8.0).max(30.0), 1.0);
            glass::text_bold(ui, x, glass::baseline_in(ui, r, 1.0), &name, glass::INK, 1.0);
        }
        return resp.clicked();
    }
    if let Some(path) = icon {
        glass::image(ui, Rect::new(r.x + 10.0, r.y + 10.0, ic, ic), nostalre_ui::draw::TextureRef::Named(path.into()), tint);
    }
    // ul (audit: "Enriched Ori…"): a step or two smaller before the name is cut
    let ns = glass::fit_scale(ui, &lines[0], r.w - ic - 26.0, name_cap);
    let name = glass::fit_bold(ui, &lines[0], r.w - ic - 26.0, ns);
    glass::text_bold(ui, r.x + ic + 18.0, glass::baseline(ui, r.y + 10.0 + (ic - glass::line(ui, ns)) / 2.0, ns), &name, glass::INK, ns);
    for (k, l) in lines[1..].iter().enumerate() {
        let l = glass::fit(ui, l, r.w - 20.0, 1.0);
        // fx2 (rv2 F40): the count of a material you lack in red
        let ink = if k == 1 && !have { glass::WARN } else { ink };
        glass::text(ui, r.x + 10.0, glass::baseline(ui, r.y + 14.0 + ic + k as f32 * lh, 1.0), &l, ink, 1.0);
    }
    resp.clicked()
}

impl Window for RefineWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, WIN_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = art::ALL.to_vec();
        paths.extend([
            crate::helper::window_chrome::TITLEBAR_TEX,
            crate::helper::window_chrome::FOOTER_TEX,
            CANCEL_TEX.normal,
            CANCEL_TEX.hover,
            CANCEL_TEX.pressed,
        ]);
        paths
    }
}

impl InGameWindow for RefineWindow {
    fn wants_escape(&self, ctx: &BuildCtx) -> bool {
        ctx.character.refine.is_open()
    }

    fn on_escape(&mut self, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.close(ctx)
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !ctx.character.refine.is_open() {
            self.phase = Phase::Ready;
            return Vec::new();
        }
        let now = ui.ctx.now_ms;
        let mut events = Vec::new();
        if ctx.character.refine.item() != self.ready_for {
            self.ready_for = ctx.character.refine.item();
            self.ready_since = now;
        }
        if let Some(result) = ctx.character.refine.take_result()
            && let Phase::Hammer { since, guarded } = self.phase
        {
            // rAthena's ITEMREFINING_*: 0 success, 1 broke, 2 downgraded, 3 failed with nothing lost
            self.phase = Phase::Result {
                hammer: since,
                from: now.max(since + PROCESS_A.len() as u64 * PLAY_MS),
                guarded,
                success: result == 0,
                broke: result == 1,
            };
        }

        if Self::glass_look() {
            return self.build_glass(ui, ctx, now);
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let win = ui.window_at(REFINE_WINDOW_ID, WIN_W, WIN_H, TITLE_H, 330.0, 60.0);
        let (ox, oy) = (win.x, win.y);
        ui.interact(REFINE_WINDOW_ID, Rect::new(ox, oy, WIN_W, WIN_H));
        draw_titlebar(ui, ox, oy, WIN_W, TITLE_H, grf);
        let title = ctx.data.msg_or(MSG_TITLE, &[], "Refine");
        ui.text(ox + 18.0, oy + TITLE_H - 4.0, &title, text_color(grf));

        let (ax, ay) = (ox, oy + ART_Y);
        draw_textured_quad(ui, ax, ay, WIN_W, ART_H, self.frame(ctx, now));
        let at = |r: Rect| Rect::new(ax + r.x, ay + r.y, r.w, r.h);

        let item = ctx
            .character
            .refine
            .item()
            .and_then(|index| ctx.character.inventory.get_item(index))
            .cloned();
        let ready = self.phase == Phase::Ready;

        // Over the forge: the chosen material's rate while choosing, nothing under the hammer, then the result
        let shown = self.result_shown(now);
        let plate = match (self.phase, shown) {
            (Phase::Ready, _) => {
                let chance = ctx.character.refine.selected().map_or(0, |m| m.chance);
                Some(
                    ctx.data
                        .msg_or(MSG_SUCCESS_RATE, &[&chance.to_string()], "Success %"),
                )
            }
            (_, Some((true, _))) => Some(ctx.data.msg_or(
                MSG_UPGRADE_SUCCESS,
                &[],
                "Upgrade success!",
            )),
            (_, Some((false, _))) => {
                Some(ctx.data.msg_or(MSG_UPGRADE_FAIL, &[], "Upgrade failed!"))
            }
            _ => None,
        };
        if let Some(plate) = plate {
            ui.text_centered(ax, ay + 26.0, WIN_W, &plate, RATE_COLOR);
        }

        // The materials offered and the Blacksmith Blessing, while choosing
        if ready && item.is_some() {
            let materials = ctx.character.refine.materials().to_vec();
            for (slot, material) in materials.iter().enumerate() {
                let hex = Rect::new(
                    ax + HEX_X0 + slot as f32 * HEX_STEP,
                    ay + HEX_Y,
                    HEX_W,
                    HEX_H,
                );
                let lit =
                    (ctx.character.refine.selected_slot() == Some(slot)).then_some(SLOT_BLUE[slot]);
                let id = WidgetId(MATERIAL_BASE + slot as u32);
                if hex_slot(ui, ctx, id, hex, material.item_id, 1, lit) {
                    ctx.character.refine.select(slot);
                }
            }
            let blessings = ctx.character.refine.blessings();
            if blessings > 0 {
                let hex = Rect::new(ax + BLESSING_X, ay + HEX_Y, HEX_W, HEX_H);
                let lit = ctx.character.refine.use_blessing().then_some(art::SLOT_RED);
                if hex_slot(
                    ui,
                    ctx,
                    BLESSING_ID,
                    hex,
                    BLACKSMITH_BLESSING,
                    blessings,
                    lit,
                ) {
                    ctx.character.refine.toggle_blessing();
                    if ctx.character.refine.use_blessing() {
                        self.notify(MSG_USE_BLESSING, false, now);
                    }
                }
            }
            if materials.is_empty() {
                self.notice.get_or_insert((MSG_NOT_REFINABLE, true, now));
            }
            // The choice beside the spirit
            if let Some(material) = ctx.character.refine.selected().copied() {
                draw_icon(
                    ui,
                    ctx,
                    material.item_id,
                    ax + CHOSEN_MATERIAL.0,
                    ay + CHOSEN_MATERIAL.1,
                );
            }
            if ctx.character.refine.use_blessing() {
                draw_icon(
                    ui,
                    ctx,
                    BLACKSMITH_BLESSING,
                    ax + CHOSEN_BLESSING.0,
                    ay + CHOSEN_BLESSING.1,
                );
            }
        }

        // The item slot: an equipment goes in by drag from the inventory (double-click there too), and comes out
        // by double-click or a drag out of the slot
        let slot = at(ITEM_SLOT);
        let response = ui.interact(ITEM_SLOT_ID, slot);
        if let Some(icon) = item.as_ref().and_then(|item| item.icon_path()) {
            draw_textured_quad(ui, slot.x + 13.0, slot.y + 7.0, ICON, ICON, icon);
        }
        if ready && let Some(item) = item.as_ref() {
            if response.double_clicked() {
                ctx.character.refine.clear_item();
            } else if response.clicked() {
                ui.drag_source(
                    REFINE_WINDOW_ID,
                    item.index as usize,
                    item.icon_path(),
                    (ICON, ICON),
                );
            }
        }
        // The name shows the new level only once the result has played (the server's answer comes first)
        if let Some(item) = item.as_ref().filter(|_| ready || shown.is_some()) {
            let name = if item.refining_level > 0 {
                format!("+{} {}", item.refining_level, item.name)
            } else {
                item.name.clone()
            };
            ui.text_centered(ax, ay + ITEM_NAME_Y, WIN_W, &name, NAME_COLOR);
        }
        if let Some((_, true)) = shown {
            let destroyed = ctx
                .data
                .msg_or(MSG_DESTROYED, &[], "This item has been destroyed.");
            ui.text_centered(ax, ay + ITEM_NAME_Y, WIN_W, &destroyed, NAME_COLOR);
        }
        if ready
            && let Some((source, index)) = ui.drop_zone(slot)
            && source == INV_WINDOW_ID
        {
            let index = index as u16;
            if ctx
                .character
                .inventory
                .get_item(index)
                .is_some_and(refinable)
            {
                events.push(GameEvent::RequestRefineSelect { index });
            } else {
                ctx.character.refine.refuse();
            }
        }
        if ctx.character.refine.take_refused() {
            self.notify(MSG_NOT_REFINABLE, true, now);
        }

        // Refine, with the zeny it costs; greyed until a material is chosen (the empty forge's art has the button)
        if ready {
            let button = at(REFINE_BTN);
            let zeny = ctx.character.refine.selected().map(|m| m.zeny);
            if zeny.is_some() {
                if ui
                    .button(REFINE_ID, button, &REFINE_TEX, "Refine")
                    .clicked()
                {
                    self.refine(ctx, now, &mut events);
                }
            } else if grf && item.is_some() {
                draw_textured_quad(
                    ui,
                    button.x,
                    button.y,
                    button.w,
                    button.h,
                    art::BT_REFINE_DISABLE,
                );
            }
            let color = if zeny.is_some() {
                BUTTON_TEXT
            } else {
                DISABLED_TEXT
            };
            ui.text_centered(button.x, button.y + 19.0, button.w, &title, color);
            if let Some(zeny) = zeny {
                ui.text_right(button.x + 87.0, button.y + 39.0, &zeny.to_string(), WHITE);
            }
        }

        // After the result: Back, and Refine again with the same choice
        if let Some((success, broke)) = shown {
            let style = usize::from(!success);
            let back = at(BACK_BTN);
            let label = ctx.data.msg_or(MSG_BACK, &[], "Back");
            if ui.button(BACK_ID, back, &BACK_TEX[style], &label).clicked() {
                if broke {
                    ctx.character.refine.clear_item();
                }
                self.phase = Phase::Ready;
                self.ready_since = now;
            }
            ui.text_centered(back.x, back.y + 24.0, back.w, &label, BUTTON_TEXT);
            let again = at(AGAIN_BTN);
            let can_again = !broke
                && ctx
                    .character
                    .refine
                    .request(&ctx.character.inventory)
                    .is_ok();
            if can_again {
                if ui
                    .button(AGAIN_ID, again, &AGAIN_TEX[style], &title)
                    .clicked()
                {
                    self.refine(ctx, now, &mut events);
                }
            } else if grf {
                draw_textured_quad(
                    ui,
                    again.x,
                    again.y,
                    again.w,
                    again.h,
                    AGAIN_DISABLED[style],
                );
            }
            if let Some(material) = ctx.character.refine.selected().copied().filter(|_| !broke) {
                ui.text_centered(again.x, again.y + 16.0, again.w, &title, BUTTON_TEXT);
                let rate = ctx
                    .data
                    .msg_or(MSG_RATE, &[&material.chance.to_string()], "Rate");
                ui.text_centered(again.x, again.y + 29.0, again.w, &rate, BUTTON_TEXT);
                ui.text_centered(
                    again.x,
                    again.y + 44.0,
                    again.w,
                    &material.zeny.to_string(),
                    WHITE,
                );
            }
        }

        // The footer: a notice, and Cancel
        let footer_y = oy + ART_Y + ART_H;
        draw_footer(ui, ox, footer_y, WIN_W, FOOTER_H, grf);
        if let Some((msg_id, error, since)) = self.notice {
            if !error || now - since < NOTICE_MS {
                if grf {
                    draw_textured_quad(ui, ox + 5.0, footer_y + 8.0, 14.0, 13.0, art::ICO_NOTICE);
                }
                let text = ctx.data.msg_or(msg_id, &[], "");
                let color = if error { NOTICE_RED } else { NOTICE_BLUE };
                ui.text(ox + 22.0, footer_y + 19.0, &text, color);
            } else {
                self.notice = None;
            }
        }
        let cancel = Rect::new(ox + WIN_W - 47.0, footer_y + 5.0, 42.0, 20.0);
        // Cancel closes even under the hammer: the server drops a refine it refuses without an answer
        if ui
            .button(CANCEL_ID, cancel, &CANCEL_TEX, "Cancel")
            .clicked()
        {
            events.extend(self.close(ctx));
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_wrap_and_played_animations_hold_their_last_frame() {
        assert_eq!(looped(&WAIT, 0, IDLE_MS), art::WAIT_0);
        assert_eq!(looped(&WAIT, 4 * IDLE_MS, IDLE_MS), art::WAIT_0);
        assert_eq!(looped(&WAIT, 5 * IDLE_MS + 1, IDLE_MS), art::WAIT_1);
        assert_eq!(held(&READY_A, 0, IDLE_MS), art::READY_A_0);
        assert_eq!(held(&READY_A, 60 * IDLE_MS, IDLE_MS), art::READY_A_2);
        assert_eq!(held(&SUCCESS, 100 * PLAY_MS, PLAY_MS), art::SUCCESS_8);
    }

    // mB: the glass refine (handheld), built directly
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::event::RefineMaterial;
    use nostalre_game::item::Item;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn at_refiner() -> Character {
        let mut c = Character::new();
        c.inventory.zeny = 50_000;
        let knife = Item {
            grade: 0,
            options: Default::default(),
            index: 3,
            item_id: 1201,
            item_type: models::enums::item::ItemType::Weapon,
            count: 1,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 2,
            wear_state: 0,
            name: "Knife".into(),
            resource_name: None,
        };
        c.inventory.add_item(knife);
        let mut phracon = c.inventory.get_item(3).cloned().unwrap();
        phracon.index = 4;
        phracon.item_id = 1010;
        phracon.item_type = models::enums::item::ItemType::Etc;
        phracon.location = 0;
        phracon.count = 5;
        phracon.name = "Phracon".into();
        c.inventory.add_item(phracon);
        c.refine.open();
        c
    }

    fn frame(win: &mut RefineWindow, c: &mut Character, state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>) -> Vec<GameEvent> {
        let data = DataTable::new();
        let mut ctx = UiContext::new(size.0, size.1);
        ctx.pad_targets = true;
        ctx.points_per_unit = 1.0;
        if let Some((x, y)) = tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
        }
        let events = {
            let mut ui = test_frame(&mut ctx, state);
            win.build_glass(&mut ui, &mut crate::BuildCtx::test(c, &data), 10_000)
        };
        nostalre_ui::frame::finish_pad_targets(state);
        events
    }

    fn centre_of(state: &StateCache, id: u32) -> (f32, f32) {
        let t = nostalre_ui::frame::pad_targets_of(state).into_iter().find(|t| t.id == id).unwrap_or_else(|| panic!("no target {id}"));
        (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0)
    }

    fn ids(state: &StateCache) -> Vec<u32> {
        nostalre_ui::frame::pad_targets_of(state).into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn layout_side_by_side_wide_one_at_a_time_upright() {
        let wide = refine_layout(Rect::new(0.0, 0.0, 1068.0, 440.0), true);
        assert!(wide.list.is_some() && wide.forge.is_some() && !wide.narrow);
        let pick = refine_layout(Rect::new(0.0, 0.0, 540.0, 440.0), false);
        assert!(pick.list.is_some_and(|r| r.w == 540.0) && pick.forge.is_none());
        let forge = refine_layout(Rect::new(0.0, 0.0, 540.0, 440.0), true);
        assert!(forge.list.is_none() && forge.forge.is_some_and(|r| r.w == 540.0));
    }

    #[test]
    fn materials_go_side_by_side_or_as_rows() {
        let wide = material_places(Rect::new(0.0, 0.0, 600.0, 300.0), 3, 66.0, 20.0, false);
        assert!(wide.iter().all(|r| r.y == 0.0 && r.w >= 190.0));
        let rows = material_places(Rect::new(0.0, 0.0, 500.0, 300.0), 3, 66.0, 20.0, true);
        assert!(rows.iter().all(|r| r.x == 0.0 && r.w == 500.0 && r.h == 66.0) && rows[2].y + 66.0 <= 300.0);
        // four that do not fit one under another: two columns
        let two = material_places(Rect::new(0.0, 0.0, 500.0, 150.0), 4, 66.0, 20.0, true);
        assert!(two[1].x > 0.0 && two[3].y + 66.0 <= 150.0, "{two:?}");
    }

    #[test]
    fn upright_the_list_then_the_forge_then_back_to_the_list() {
        let mut win = RefineWindow::new();
        let mut c = at_refiner();
        let mut state = StateCache::new();
        let upright = (603.0, 655.0);
        frame(&mut win, &mut c, &mut state, upright, None);
        assert!(ids(&state).contains(&G_ROW_BASE) && !ids(&state).contains(&G_REFINE_ID.0));
        let at = centre_of(&state, G_ROW_BASE);
        let events = frame(&mut win, &mut c, &mut state, upright, Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::RequestRefineSelect { index: 3 }]), "{events:?}");
        c.refine.set_materials(3, 0, vec![RefineMaterial { item_id: 1010, chance: 100, zeny: 50 }]);
        frame(&mut win, &mut c, &mut state, upright, None);
        assert!(!ids(&state).contains(&G_ROW_BASE), "the forge alone");
        let at = centre_of(&state, G_MATERIAL_BASE);
        frame(&mut win, &mut c, &mut state, upright, Some(at));
        assert_eq!(c.refine.selected_slot(), Some(0));
        let at = centre_of(&state, G_REFINE_ID.0);
        let events = frame(&mut win, &mut c, &mut state, upright, Some(at));
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestRefine { .. })), "{events:?}");
        for t in nostalre_ui::frame::pad_targets_of(&state) {
            assert!(t.rect.w >= 44.0 && t.rect.h >= 44.0 && t.rect.x >= 0.0 && t.rect.x + t.rect.w <= upright.0, "{} {:?}", t.id, t.rect);
        }
        // a fresh pick: Change item shows the list again
        win.phase = Phase::Ready;
        frame(&mut win, &mut c, &mut state, upright, None);
        let at = centre_of(&state, G_CHANGE_ID.0);
        frame(&mut win, &mut c, &mut state, upright, Some(at));
        frame(&mut win, &mut c, &mut state, upright, None);
        assert!(ids(&state).contains(&G_ROW_BASE));
    }

    #[test]
    fn landscape_shows_both_and_the_close() {
        let mut win = RefineWindow::new();
        let mut c = at_refiner();
        c.refine.set_materials(3, 0, vec![RefineMaterial { item_id: 1010, chance: 100, zeny: 50 }]);
        let mut state = StateCache::new();
        frame(&mut win, &mut c, &mut state, (1311.0, 603.0), None);
        let shown = ids(&state);
        assert!(shown.contains(&G_ROW_BASE) && shown.contains(&G_MATERIAL_BASE) && shown.contains(&G_REFINE_ID.0) && shown.contains(&G_CLOSE_ID.0));
        let at = centre_of(&state, G_CLOSE_ID.0);
        let events = frame(&mut win, &mut c, &mut state, (1311.0, 603.0), Some(at));
        assert!(matches!(events.as_slice(), [GameEvent::RequestRefineClose]), "{events:?}");
    }


    /// fx2 (rv2 F40, F56): the button says what is missing; the ore held is picked; "+0" left out
    #[test]
    fn the_refine_button_says_why_and_the_held_ore_is_picked() {
        use nostalre_game::refine::RefineBlock as B;
        let ore = Some(("Phracon".to_string(), 200));
        assert_eq!(refine_button("Refine", None, ore.clone(), 0), ("Refine".to_string(), true));
        assert_eq!(refine_button("Refine", Some(B::NoMaterial), ore.clone(), 0), ("Need 1 Phracon".to_string(), false));
        assert_eq!(refine_button("Refine", Some(B::NoZeny), Some(("Elunium".into(), 2_000)), 0), ("Need 2,000 z".to_string(), false));
        assert_eq!(refine_button("Refine", Some(B::NoMaterialChosen), None, 0).1, false);
        assert_eq!(held_pick(&[0, 3], None), Some(1));
        assert_eq!(held_pick(&[0, 3], Some(0)), Some(1));
        assert_eq!(held_pick(&[2, 3], Some(0)), None);
        assert_eq!(held_pick(&[0, 0], None), None);
        assert_eq!(refine_tag(0), "");
        assert_eq!(refine_tag(7), "+7");
    }
}
