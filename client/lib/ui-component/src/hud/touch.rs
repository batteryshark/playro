//! The on-screen controls of a touch screen (the design canvas, "Touch HUD" and "Camera on controller and
//! touch"): a move stick bottom left with the camera's turn buttons over it, Attack bottom right with four
//! skills in an arc, three more slots beside them, the hotbar set; zoom and reset beside the minimap. Over the
//! arc, while an NPC is in reach, a Talk button with its name.
//!
//! Several fingers work at once. A finger that lands on a control (and not on a window drawn over it) is the
//! controls' until it lifts: the client never makes it the mouse (`touch_zones`), and only such fingers press
//! the controls, so a finger walking the world does not press what it slides over.
use super::style;
use nostalre_game::hotkey::{HotkeySlotContent, PAD_SET_SLOTS, PAD_SETS};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const STICK_ID: WidgetId = WidgetId(7010);
const TURN_LEFT_ID: WidgetId = WidgetId(7011);
const TURN_RIGHT_ID: WidgetId = WidgetId(7012);
pub const ZOOM_IN_ID: WidgetId = WidgetId(7013);
pub const ZOOM_OUT_ID: WidgetId = WidgetId(7014);
pub const RESET_ID: WidgetId = WidgetId(7015);
pub const ATTACK_ID: WidgetId = WidgetId(7016);
pub const SET_ID: WidgetId = WidgetId(7017);
pub const TALK_ID: WidgetId = WidgetId(7018);
/// The slot buttons: the arc's four, then the three beside it, 7020 to 7026
pub const SLOT_BASE_ID: u32 = 7020;
/// The iOS HUD's (mobile.rs, which shares the ids above): its rail's six, 7030 to 7035, top to bottom
pub const RAIL_BASE_ID: u32 = 7030;
pub const CHAT_ID: WidgetId = WidgetId(7036);
pub const TARGET_ID: WidgetId = WidgetId(7037);
/// The iOS HUD's rail handle (under the status card) and its portrait: each opens or closes the rail
pub const HANDLE_ID: WidgetId = WidgetId(7038);
pub const PORTRAIT_ID: WidgetId = WidgetId(7039);
/// iOS HUD (d13): the map's collapse handle, and the collapsed map's compass medallion that brings it back
pub const MAP_HANDLE_ID: WidgetId = WidgetId(7019);
pub const MAP_MEDALLION_ID: WidgetId = WidgetId(7027);
/// ts: the iOS HUD's outer slots' page switch (5-8 / 9-12); its fourth outer slot is 7028 (`SLOT_BASE_ID` + 7 would be
/// the medallion's: see `slot_id`)
pub const PAGE_ID: WidgetId = WidgetId(7029);

/// ts: the `i`th slot button's id: 7020 to 7026, then 7028 (7027 is the map's medallion)
pub const fn slot_id(i: usize) -> WidgetId {
    if i < 7 { WidgetId(SLOT_BASE_ID + i as u32) } else { WidgetId(7028 + (i as u32 - 7)) }
}

/// The mouse's id among the fingers: a desktop trying the controls
const MOUSE: u64 = u64::MAX;
/// The most fingers the controls follow at once
pub(super) const MAX_POINTERS: usize = 10;
// Sized for a thumb on a handheld (a 5.5" 1080p screen at Android's 150%: one unit about 0.1 mm), the stick
// about 20 mm across and in from the corner, where the thumb rests rather than at the screen's edge
const MARGIN: f32 = 24.0;
const STICK_MARGIN: f32 = 48.0;
const STICK_R: f32 = 96.0;
const KNOB_R: f32 = 36.0;
const STICK_BOTTOM: f32 = 52.0;
const TURN_SIZE: f32 = 54.0;
const SMALL_SIZE: f32 = 44.0;
const GAP: f32 = 10.0;
const ATTACK_SIZE: f32 = 108.0;
/// Clear of the wallet, bottom right
const ATTACK_BOTTOM: f32 = 104.0;
/// From the screen's right edge to Attack's
const ATTACK_RIGHT: f32 = MARGIN + 20.0;
const SKILL_SIZE: f32 = 66.0;
const ARC_R: f32 = 126.0;
/// The arc's skills, degrees round from the left of Attack to above it
const ARC_DEG: [f32; 4] = [190.0, 155.0, 120.0, 85.0];
const SET_DEG: f32 = 50.0;
const SET_R: f32 = 112.0;
const SET_SIZE: f32 = 42.0;
const SET_LABELS: [&str; PAD_SETS as usize] = ["1/3", "2/3", "3/3"];
const ITEM_SIZE: f32 = 56.0;
const ICON: f32 = 38.0;
/// iOS: Talk is a round button over the stick, between the turn buttons (`Layout::new`)
fn round_talk() -> bool {
    nostalre_resources::platform::handheld()
}
const TALK_W: f32 = 170.0;
const TALK_H: f32 = 46.0;
/// Room left and right of the NPC's name in the Talk button
const TALK_PAD: f32 = 16.0;
const HELD: [f32; 4] = style::faded(style::ACCENT, 0.35);
const STICK_RING: [f32; 4] = style::faded(style::ACCENT, 0.4);
const STICK_BASE: [f32; 4] = style::shade(0.3);
/// The arc's four and the three beside it
pub const SLOT_BUTTONS: usize = 7;

/// The room the stick and the turn buttons over it take at the bottom left: the chat goes above
pub const LEFT_COLUMN_H: f32 = STICK_BOTTOM + 2.0 * STICK_R + GAP + TURN_SIZE + GAP;

/// A hotbar slot as an on-screen button shows it
#[derive(Debug, Clone, PartialEq)]
pub struct SlotFace {
    pub icon: String,
    /// An item's count, a skill's level
    pub count: Option<String>,
    /// What it was made from: it is made again only when these change
    pub content: HotkeySlotContent,
    pub amount: i32,
    /// d43: a combo skill's window (Taekwon kicks, Monk combos), set each frame: faint while it waits, pulsing
    /// while it is open
    pub combo: nostalre_game::combo_window::ComboMark,
    /// d44: its skill's delay running: (seconds left, share left 1 to 0), set each frame
    pub cooldown: Option<(f32, f32)>,
    /// d44: a press held back for that delay this many seconds ago (a short "not ready" flash)
    pub refused: Option<f32>,
}

impl SlotFace {
    /// mf: the element its skill takes at the slot's level where one icon covers several (Mild Wind, Stem Spear)
    pub fn element(&self) -> Option<u8> {
        match self.content {
            HotkeySlotContent::Skill { skill, level } => nostalre_game::element_mark::skill_element(skill, level),
            _ => None,
        }
    }

    /// mf: its element's corner on the icon drawn in `icon`
    pub fn element_corner(&self, ui: &mut nostalre_ui::frame::UiFrame, icon: nostalre_ui::rect::Rect, alpha: f32) {
        if let Some(e) = self.element() {
            crate::element_badge::corner(ui, icon, e, alpha);
        }
    }
}

/// The slots the controls show, set by the client while they are on screen
#[derive(Debug, Clone, Default)]
pub struct TouchSlots {
    /// d60h: the camera off its starting view (turned, tilted or zoomed): how far it is turned from that view's
    /// heading (degrees, clockwise); None at the starting view (no compass on the map)
    pub camera_turn: Option<f32>,
    /// The hotbar set
    pub set: u8,
    /// ts: the set's twelve slots (the Android layout's buttons show the first seven; the iOS HUD's arc and its
    /// outer four in two pages, all twelve)
    pub faces: [Option<SlotFace>; PAD_SET_SLOTS],
    /// The NPC a tap on Talk talks to, by name ("" when it has none yet); no Talk button without one
    pub talk: Option<String>,
    /// fx1 (rv1 B2): a skill waiting for its target by touch: its name, and the set's slot (0 to 11) holding it
    pub armed: Option<(String, Option<usize>)>,
    /// fx1 (rv1 B4, playtest): what the one action button does now (Attack, Talk, Pick up): its icon and label
    pub act: Option<nostalre_game::context_action::Act>,
}

impl TouchSlots {
    /// The hotbar slot (0 to 35) of the set's `i`th slot (0 to 11)
    pub fn slot(&self, i: usize) -> usize {
        PAD_SET_SLOTS * self.set as usize + i
    }
}

/// What the on-screen controls ask this frame
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchInput {
    /// The move stick, -1 to 1 each way, y down
    pub stick: (f32, f32),
    /// -1 left, 1 right, while held
    pub turn: f32,
    /// -1 in, 1 out, while held
    pub zoom: f32,
    pub reset: bool,
    pub attack: bool,
    /// The set's `i`th slot (0 to 11) tapped (see [`TouchSlots::slot`])
    pub slot: Option<usize>,
    /// pH: the set's `i`th slot, empty, its button held down past [`SLOT_HOLD_MS`]: the slot picker opens for it
    pub slot_hold: Option<usize>,
    pub next_set: bool,
    pub talk: bool,
    /// iOS HUD: the crosshair, the next monster in reach
    pub cycle_target: bool,
    /// fx1 (rv1 B2): the armed skill's ✕ was tapped
    pub cancel_armed: bool,
}

/// A finger the controls own, or the mouse while its button is down
#[derive(Clone, Copy, Default)]
pub(super) struct Pointer {
    pub(super) id: u64,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) landed: bool,
    /// tw: lifted since the last frame (still seen this frame)
    pub(super) lifted: bool,
}

/// Where each control goes on this screen
struct Layout {
    stick: (f32, f32),
    turn_left: Rect,
    turn_right: Rect,
    zoom_in: Rect,
    zoom_out: Rect,
    reset: Rect,
    attack: Rect,
    set: Rect,
    slots: [Rect; SLOT_BUTTONS],
    /// While an NPC is in reach
    talk: Option<Rect>,
}

impl Layout {
    /// `minimap`: where the HUD drew it; `dock`: the skill rows' rectangle, which the slot row keeps clear of;
    /// `talk`: an NPC is in reach
    fn new(w: f32, h: f32, minimap: Rect, dock: Rect, talk: bool) -> Self {
        let stick = (STICK_MARGIN + STICK_R, h - STICK_BOTTOM - STICK_R);
        let turn_top = stick.1 - STICK_R - GAP - TURN_SIZE;
        let column = minimap.x - GAP - SMALL_SIZE;
        let small = |i: f32| {
            let y = minimap.y + i * (SMALL_SIZE + GAP);
            Rect::new(column, y, SMALL_SIZE, SMALL_SIZE)
        };
        let (ax, ay) = (
            w - ATTACK_RIGHT - ATTACK_SIZE / 2.0,
            h - ATTACK_BOTTOM - ATTACK_SIZE / 2.0,
        );
        let round = |deg: f32, r: f32, size: f32| {
            let (sin, cos) = deg.to_radians().sin_cos();
            centred(ax + r * cos, ay - r * sin, size)
        };
        let mut slots = [Rect::new(0.0, 0.0, 0.0, 0.0); SLOT_BUTTONS];
        for (slot, deg) in slots.iter_mut().zip(ARC_DEG) {
            *slot = round(deg, ARC_R, SKILL_SIZE);
        }
        // the three beside the arc, right to left; above the skill rows when they would meet them
        let first = slots[0].x - GAP;
        let row_y = ay + ATTACK_SIZE / 2.0 - ITEM_SIZE;
        let leftmost = first - 3.0 * (ITEM_SIZE + GAP) + GAP;
        let row_y = if leftmost < dock.x + dock.w + GAP && row_y + ITEM_SIZE > dock.y {
            dock.y - GAP - ITEM_SIZE
        } else {
            row_y
        };
        for (i, slot) in slots[4..].iter_mut().enumerate() {
            let x = first - (i as f32 + 1.0) * (ITEM_SIZE + GAP) + GAP;
            *slot = Rect::new(x, row_y, ITEM_SIZE, ITEM_SIZE);
        }
        // over the arc's top skill, at Attack's right edge
        let arc_top = ay - ARC_R * ARC_DEG[3].to_radians().sin() - SKILL_SIZE / 2.0;
        // iOS: a round button the arc's skills' size between the turn buttons, over the stick (the pill over
        // the arc covered the map's name and coordinates under the minimap on a phone)
        let talk = talk.then(|| {
            if round_talk() {
                centred(stick.0, turn_top + TURN_SIZE / 2.0, SKILL_SIZE)
            } else {
                Rect::new(
                    w - ATTACK_RIGHT - TALK_W,
                    (arc_top - GAP - TALK_H).floor(),
                    TALK_W,
                    TALK_H,
                )
            }
        });
        Self {
            talk,
            stick,
            turn_left: Rect::new(STICK_MARGIN, turn_top, TURN_SIZE, TURN_SIZE),
            turn_right: Rect::new(
                STICK_MARGIN + 2.0 * STICK_R - TURN_SIZE,
                turn_top,
                TURN_SIZE,
                TURN_SIZE,
            ),
            zoom_in: small(0.0),
            zoom_out: small(1.0),
            reset: small(2.0),
            attack: centred(ax, ay, ATTACK_SIZE),
            set: round(SET_DEG, SET_R, SET_SIZE),
            slots,
        }
    }

    fn stick_base(&self) -> Rect {
        centred(self.stick.0, self.stick.1, 2.0 * STICK_R)
    }

    fn zones(&self) -> impl Iterator<Item = Rect> + '_ {
        let fixed = [
            self.stick_base(),
            self.turn_left,
            self.turn_right,
            self.zoom_in,
            self.zoom_out,
            self.reset,
            self.attack,
            self.set,
        ];
        fixed.into_iter().chain(self.slots).chain(self.talk)
    }
}

/// The controls' state between frames: the fingers they own, which holds the stick, where they were
#[derive(Debug, Default)]
pub struct TouchControls {
    /// Fingers that landed on a control, until they lift
    pub(super) owned: Vec<u64>,
    pub(super) stick: Option<u64>,
    /// Where each control is: a finger landing in one is not the mouse. Kept while a controller hides the
    /// controls, so the first finger back lands on them
    pub(super) zones: Vec<Rect>,
    /// pB: an empty slot was tapped: how to fill one shows above the slots until this time (ms), and once on
    /// the first frame the slots are all empty
    /// pH: a finger landed on an empty slot button: (finger, button, `now_ms` it landed); a hold past
    /// [`SLOT_HOLD_MS`] opens the slot picker
    pub(super) slot_hold: Option<(u64, usize, u64)>,
    /// ts: the iOS HUD's outer four show the set's slots 5-8 (page 0) or 9-12 (page 1)
    pub(super) outer_page: u8,
    /// tw: a finger on Chat: (finger, `now_ms` it landed); lifted soon it is the chat, held it opens the wheel
    pub(super) chat_hold: Option<(u64, u64)>,
    /// tw: the wheel opened by touch: its fingers (the controls take none while it is up)
    pub(super) wheel: Option<nostalre_game::touch_wheel::TouchWheel>,
    /// tw: Chat was held: the client opens the wheel (taken by it)
    pub(super) wheel_opened: bool,
    /// tw: what the fingers asked of the wheel (taken by the client)
    pub(super) wheel_events: Vec<nostalre_game::touch_wheel::TouchWheelEvent>,
    /// tw: where Chat was drawn this frame (its one-time hint goes by it)
    pub(super) chat_at: Option<Rect>,
}

/// pH: how long a finger stays on an empty slot before the picker opens (ms)
pub const SLOT_HOLD_MS: u64 = 450;

impl TouchControls {
    pub fn zones(&self) -> &[Rect] {
        &self.zones
    }

    /// No controls on this screen (the menu, the classic HUD, out of the game): no finger is theirs
    pub fn hide(&mut self) {
        self.owned.clear();
        self.stick = None;
        self.slot_hold = None;
        self.chat_hold = None;
        self.wheel = None;
        self.zones.clear();
    }

    /// tw: Chat (the landscape HUD's medallion, the portrait deck's button): a tap is the chat on its lift; a hold
    /// past [`HOLD_MS`](nostalre_game::touch_wheel::HOLD_MS) opens the wheel where the finger is (`wheel_opened`);
    /// a finger slid off it is neither. `busy`: an NPC talking (inert)
    pub(super) fn chat_press(&mut self, ui: &mut UiFrame, id: WidgetId, r: Rect, ptrs: &[Pointer], busy: bool, hold_wheel: bool) -> Press {
        let p = self.press(ui, id, r, ptrs);
        self.chat_at = Some(r);
        if busy {
            self.chat_hold = None;
            return Press { held: false, tapped: false };
        }
        let now = ui.ctx.now_ms;
        if self.chat_hold.is_none()
            && let Some(f) = ptrs.iter().find(|f| f.landed && r.contains(f.x, f.y))
        {
            self.chat_hold = Some((f.id, now));
        }
        let mut tapped = false;
        if let Some((finger, since)) = self.chat_hold {
            match ptrs.iter().find(|f| f.id == finger) {
                Some(f) if f.lifted => {
                    self.chat_hold = None;
                    tapped = r.contains(f.x, f.y);
                }
                Some(f) if !r.contains(f.x, f.y) => self.chat_hold = None,
                // d60j (playtest: a hidden menu "has no affordance"): landscape a hold is nothing (the rail's More opens
                // the wheel); the upright deck has no rail and keeps it
                Some(f) if hold_wheel && now.saturating_sub(since) >= nostalre_game::touch_wheel::HOLD_MS => {
                    self.chat_hold = None;
                    self.wheel = Some(nostalre_game::touch_wheel::TouchWheel::held(f.id, f.x, f.y));
                    self.wheel_opened = true;
                }
                Some(_) => {}
                None => self.chat_hold = None,
            }
        }
        Press { held: p.held, tapped }
    }

    /// tw: Chat was held long enough: open the wheel (once)
    pub fn take_wheel_opened(&mut self) -> bool {
        std::mem::take(&mut self.wheel_opened)
    }

    /// tw: what the fingers asked of the touch wheel since the last take
    pub fn take_wheel_events(&mut self) -> Vec<nostalre_game::touch_wheel::TouchWheelEvent> {
        std::mem::take(&mut self.wheel_events)
    }

    /// A controller is in use: the controls are not drawn, but their places stay known
    pub fn rest(&mut self, ui: &UiFrame, minimap: Rect, dock: Rect) {
        let layout = Layout::new(
            ui.ctx.screen_width,
            ui.ctx.screen_height,
            minimap,
            dock,
            false,
        );
        self.owned.clear();
        self.stick = None;
        self.zones.clear();
        self.zones.extend(layout.zones());
    }

    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        minimap: Rect,
        dock: Rect,
        slots: &TouchSlots,
    ) -> TouchInput {
        let (w, h) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let layout = Layout::new(w, h, minimap, dock, slots.talk.is_some());
        self.zones.clear();
        self.zones.extend(layout.zones());
        let (ptrs, count) = self.pointers(ui);
        let ptrs = &ptrs[..count];
        let mut out = TouchInput::default();

        // shapes first, then the icons, then the text: few texture changes, few draw calls
        out.stick = self.stick(ui, layout.stick, ptrs);
        let press = |ui: &mut UiFrame, id, r| self.press(ui, id, r, ptrs);
        let turn_left = press(ui, TURN_LEFT_ID, layout.turn_left);
        let turn_right = press(ui, TURN_RIGHT_ID, layout.turn_right);
        let zoom_in = press(ui, ZOOM_IN_ID, layout.zoom_in);
        let zoom_out = press(ui, ZOOM_OUT_ID, layout.zoom_out);
        let reset = press(ui, RESET_ID, layout.reset);
        let attack = press(ui, ATTACK_ID, layout.attack);
        let set = press(ui, SET_ID, layout.set);
        let talk = layout.talk.map(|r| (r, press(ui, TALK_ID, r)));
        let mut slot_presses = [Press::default(); SLOT_BUTTONS];
        for (i, p) in slot_presses.iter_mut().enumerate() {
            *p = press(ui, WidgetId(SLOT_BASE_ID + i as u32), layout.slots[i]);
        }

        for (r, p) in [
            (layout.turn_left, turn_left),
            (layout.turn_right, turn_right),
            (layout.zoom_in, zoom_in),
            (layout.zoom_out, zoom_out),
            (layout.reset, reset),
            (layout.attack, attack),
            (layout.set, set),
        ] {
            round_button(ui, r, p.held);
        }
        if let Some((r, p)) = talk.filter(|_| round_talk()) {
            round_button(ui, r, p.held);
        }
        if let Some((r, p)) = talk.filter(|_| !round_talk()) {
            style::pill_button(ui, r);
            if p.held {
                style::push_white(
                    ui,
                    draw::rounded_rect(
                        r.x + 1.0,
                        r.y + 1.0,
                        r.w - 2.0,
                        r.h - 2.0,
                        r.h * 0.5 - 1.0,
                        HELD,
                    ),
                );
            }
        }
        for (i, (r, p)) in layout.slots.iter().zip(&slot_presses).enumerate() {
            // d43: a combo skill's window (a Taekwon kick, a Monk combo): the halo behind
            let combo = slots.faces[i].as_ref().map(|f| f.combo).unwrap_or_default();
            let radius = if i < ARC_DEG.len() { r.w / 2.0 } else { 6.0 };
            super::combo::halo(ui, *r, radius, combo, 1.0);
            if i < ARC_DEG.len() {
                round_button(ui, *r, p.held);
            } else {
                style::slot(ui, *r, p.held);
            }
        }
        Icon::Left.draw(ui, layout.turn_left);
        Icon::Right.draw(ui, layout.turn_right);
        Icon::Plus.draw(ui, layout.zoom_in);
        Icon::Minus.draw(ui, layout.zoom_out);
        Icon::Reset.draw(ui, layout.reset);
        for (r, face) in layout.slots.iter().zip(&slots.faces) {
            if let Some(face) = face {
                slot_icon(ui, *r, &face.icon, super::combo::icon_alpha(face.combo));
                face.element_corner(ui, *r, 1.0);
                super::combo::timer(ui, *r, face.combo, 1.0);
                super::combo::delay(ui, *r, true, face.cooldown, face.refused, 1.0);
            }
        }
        label(ui, layout.attack, "Attack");
        if let (Some((r, _)), Some(name)) = (talk, &slots.talk) {
            let text = if round_talk() || name.is_empty() {
                "Talk".to_string()
            } else {
                format!("Talk · {name}")
            };
            label(ui, r, &fit(ui, &text, r.w - 2.0 * TALK_PAD));
        }
        label(
            ui,
            layout.set,
            SET_LABELS[slots.set as usize % SET_LABELS.len()],
        );
        for (i, (r, face)) in layout.slots.iter().zip(&slots.faces).enumerate() {
            if let Some(count) = face.as_ref().and_then(|f| f.count.as_deref()) {
                let inset = if i < ARC_DEG.len() { 10.0 } else { 4.0 };
                let baseline = r.y + r.h - 4.0;
                style::text_right(ui, r.x + r.w - inset, baseline, count, style::TEXT);
            }
        }

        out.turn = f32::from(turn_right.held) - f32::from(turn_left.held);
        out.zoom = f32::from(zoom_out.held) - f32::from(zoom_in.held);
        out.reset = reset.tapped;
        out.attack = attack.tapped;
        out.next_set = set.tapped;
        out.slot = slot_presses.iter().position(|p| p.tapped);
        out.talk = talk.is_some_and(|(_, p)| p.tapped);
        out
    }

    /// The fingers the controls own: kept while down, taken when they land on a control and not on a window.
    /// On a desktop the mouse while its button is down
    pub(super) fn pointers(&mut self, ui: &UiFrame) -> ([Pointer; MAX_POINTERS], usize) {
        let fingers = &ui.ctx.fingers;
        self.owned.retain(|id| fingers.iter().any(|f| f.id == *id));
        // tw: the touch wheel up: every finger is its (it reads them itself); the controls under it take none
        if self.wheel.is_some() {
            return ([Pointer::default(); MAX_POINTERS], 0);
        }
        for f in fingers.iter().filter(|f| f.landed) {
            let on_control = self.zones.iter().any(|r| r.contains(f.x, f.y));
            if on_control && !ui.window_over(f.x, f.y) && !self.owned.contains(&f.id) {
                self.owned.push(f.id);
            }
        }
        let mut out = [Pointer::default(); MAX_POINTERS];
        let mut count = 0;
        let owned = fingers.iter().filter(|f| self.owned.contains(&f.id));
        for (slot, f) in out.iter_mut().zip(owned) {
            *slot = Pointer {
                id: f.id,
                x: f.x,
                y: f.y,
                landed: f.landed,
                lifted: f.lifted,
            };
            count += 1;
        }
        let c = &ui.ctx;
        // the mouse tries the controls on a desktop; never on iOS, where a tap's mouse press arrives once the
        // finger is lifted and must not press a control under a window
        let desktop = !crate::menu::HANDHELD && !nostalre_resources::platform::handheld() && fingers.is_empty();
        if desktop && (c.mouse_down || c.mouse_pressed) && !ui.window_over(c.mouse_x, c.mouse_y) {
            out[0] = Pointer {
                id: MOUSE,
                x: c.mouse_x,
                y: c.mouse_y,
                landed: c.mouse_pressed,
                lifted: !c.mouse_down,
            };
            count = 1;
        }
        (out, count)
    }

    /// The stick: a finger that lands on it holds it until lifted, wherever it goes; returns where it points
    fn stick(&mut self, ui: &mut UiFrame, (cx, cy): (f32, f32), ptrs: &[Pointer]) -> (f32, f32) {
        let base = centred(cx, cy, 2.0 * STICK_R);
        ui.interact(STICK_ID, base);
        let held = self
            .stick
            .and_then(|id| ptrs.iter().find(|p| p.id == id))
            .or_else(|| ptrs.iter().find(|p| p.landed && base.contains(p.x, p.y)));
        self.stick = held.map(|p| p.id);
        let v = held.map_or((0.0, 0.0), |p| {
            unit((p.x - cx) / STICK_R, (p.y - cy) / STICK_R)
        });
        style::push_white(ui, circle(base, STICK_RING));
        style::push_white(ui, circle(inset(base), STICK_BASE));
        let travel = STICK_R - KNOB_R;
        let knob = centred(cx + v.0 * travel, cy + v.1 * travel, 2.0 * KNOB_R);
        round_button(ui, knob, held.is_some());
        v
    }

    /// Where the owned fingers are on `r`: one held on it, one landed on it this frame. Not the stick's
    pub(super) fn press(&self, ui: &mut UiFrame, id: WidgetId, r: Rect, ptrs: &[Pointer]) -> Press {
        ui.interact(id, r);
        let mut press = Press::default();
        for p in ptrs
            .iter()
            .filter(|p| Some(p.id) != self.stick && r.contains(p.x, p.y))
        {
            press.held = true;
            press.tapped |= p.landed;
        }
        press
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Press {
    pub(super) held: bool,
    pub(super) tapped: bool,
}

/// (x, y) cut to length 1 at most
pub(super) fn unit(x: f32, y: f32) -> (f32, f32) {
    let len = (x * x + y * y).sqrt();
    if len > 1.0 {
        (x / len, y / len)
    } else {
        (x, y)
    }
}

pub(super) fn centred(cx: f32, cy: f32, size: f32) -> Rect {
    let corner = |c: f32| (c - size / 2.0).floor();
    Rect::new(corner(cx), corner(cy), size, size)
}

fn inset(r: Rect) -> Rect {
    Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0)
}

fn circle(r: Rect, color: [f32; 4]) -> style::Mesh {
    draw::rounded_rect(r.x, r.y, r.w, r.h, r.w * 0.5, color)
}

/// A round button, lit while held
fn round_button(ui: &mut UiFrame, r: Rect, held: bool) {
    style::badge(ui, r.x, r.y, r.w, "");
    if held {
        style::push_white(ui, circle(inset(r), HELD));
    }
}

fn slot_icon(ui: &mut UiFrame, r: Rect, icon: &str, alpha: f32) {
    let (x, y) = (
        (r.x + (r.w - ICON) / 2.0).floor(),
        (r.y + (r.h - ICON) / 2.0).floor(),
    );
    let (v, i) = draw::quad_vertices(x, y, ICON, ICON, [1.0, 1.0, 1.0, alpha]);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::Named(icon.to_string().into()),
    });
}

/// `text` cut to `max` wide in bold, an ellipsis where it was cut
fn fit(ui: &UiFrame, text: &str, max: f32) -> String {
    if style::measure_bold(ui, text) <= max {
        return text.to_string();
    }
    let mut cut: String = text.to_string();
    while !cut.is_empty() && style::measure_bold(ui, &format!("{cut}…")) > max {
        cut.pop();
    }
    format!("{}…", cut.trim_end())
}

/// Bold text in the middle of `r`
fn label(ui: &mut UiFrame, r: Rect, text: &str) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let baseline = style::baseline(ui, cy - style::line(ui) / 2.0);
    let x = cx - style::measure_bold(ui, text) / 2.0;
    style::text_bold(ui, x.floor(), baseline, text, style::TEXT);
}

#[derive(Clone, Copy)]
enum Icon {
    Left,
    Right,
    Plus,
    Minus,
    Reset,
}

impl Icon {
    fn draw(self, ui: &mut UiFrame, r: Rect) {
        let size = (r.w * 0.34).floor();
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let bar = |ui: &mut UiFrame, x: f32, y: f32, bw: f32, bh: f32| {
            style::fill(ui, Rect::new(x.floor(), y.floor(), bw, bh), style::TEXT);
        };
        let top = cy - size / 2.0;
        match self {
            Icon::Left => style::caret_left(ui, cx - size * 0.45, top, size, style::TEXT),
            Icon::Right => style::caret(ui, cx - size * 0.35, top, size, style::TEXT),
            Icon::Plus => {
                bar(ui, cx - size / 2.0, cy - 1.0, size, 2.0);
                bar(ui, cx - 1.0, top, 2.0, size);
            }
            Icon::Minus => bar(ui, cx - size / 2.0, cy - 1.0, size, 2.0),
            Icon::Reset => style::dot(ui, cx - size / 4.0, cy - size / 4.0, size / 2.0, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        let minimap = Rect::new(1300.0, 14.0, 190.0, 190.0);
        let dock = Rect::new(500.0, 700.0, 534.0, 50.0);
        Layout::new(1536.0, 864.0, minimap, dock, true)
    }

    /// tw: Chat: a tap is the chat on its lift; held past HOLD_MS it opens the wheel (and the controls under the
    /// wheel take no finger); a finger slid off is neither
    #[test]
    fn chat_tapped_is_the_chat_on_lift_and_a_hold_opens_no_wheel() {
        use nostalre_ui::context::{Finger, UiContext};
        use nostalre_ui::state::StateCache;
        let chat = Rect::new(8.0, 500.0, 64.0, 64.0);
        let finger = |x: f32, landed: bool, lifted: bool| Finger { id: 3, x, y: 530.0, landed, lifted };
        let mut state = StateCache::new();
        let run = |c: &mut TouchControls, state: &mut StateCache, now: u64, f: Finger| {
            let mut ctx = UiContext::new(1167.0, 603.0);
            ctx.now_ms = now;
            ctx.fingers = vec![f];
            let mut ui = nostalre_ui::test_support::test_frame(&mut ctx, state);
            c.zones = vec![chat];
            let (ptrs, n) = c.pointers(&ui);
            let p = c.chat_press(&mut ui, CHAT_ID, chat, &ptrs[..n], false, false);
            (p.tapped, n)
        };
        // a tap: nothing on landing, the chat on the lift
        let mut c = TouchControls::default();
        assert_eq!(run(&mut c, &mut state, 1000, finger(40.0, true, false)).0, false);
        assert_eq!(run(&mut c, &mut state, 1120, finger(40.0, false, true)).0, true);
        assert!(!c.take_wheel_opened());
        // a tap within one frame (landed and lifted together): still the chat
        let mut c = TouchControls::default();
        assert_eq!(run(&mut c, &mut state, 1000, finger(40.0, true, true)).0, true);
        // d60j: held: no wheel (the rail's More opens it); lifted on Chat, still the chat
        let mut c = TouchControls::default();
        run(&mut c, &mut state, 1000, finger(40.0, true, false));
        assert_eq!(run(&mut c, &mut state, 1000 + nostalre_game::touch_wheel::HOLD_MS, finger(41.0, false, false)).0, false);
        assert!(!c.take_wheel_opened());
        assert_eq!(run(&mut c, &mut state, 1600, finger(41.0, false, true)).0, true);
        // slid off before the hold: neither
        let mut c = TouchControls::default();
        run(&mut c, &mut state, 1000, finger(40.0, true, false));
        run(&mut c, &mut state, 1100, finger(200.0, false, false));
        assert_eq!(run(&mut c, &mut state, 1600, finger(40.0, false, true)).0, false);
        assert!(!c.take_wheel_opened());
    }

    #[test]
    fn a_set_holds_twelve_slots() {
        let slots = TouchSlots {
            set: 2,
            ..TouchSlots::default()
        };
        assert_eq!(slots.slot(0), 24);
        assert_eq!(slots.slot(6), 30);
        assert_eq!(slots.slot(11), 35);
        assert_eq!(slots.faces.len(), PAD_SET_SLOTS);
        assert_eq!(SET_LABELS.len(), PAD_SETS as usize);
    }

    #[test]
    fn the_stick_reads_at_most_full_tilt() {
        assert_eq!(unit(0.5, 0.0), (0.5, 0.0));
        let (x, y) = unit(3.0, 4.0);
        assert!((x - 0.6).abs() < 1e-6 && (y - 0.8).abs() < 1e-6);
    }

    #[test]
    fn no_two_controls_overlap() {
        no_overlap(layout());
    }

    #[test]
    fn no_two_controls_overlap_on_a_handheld() {
        // a 1080p handheld at Android's 150%, its minimap and skill rows where the HUD draws them there
        let minimap = Rect::new(1077.0, 40.0, 187.0, 187.0);
        let dock = Rect::new(390.0, 583.0, 500.0, 137.0);
        no_overlap(Layout::new(1280.0, 720.0, minimap, dock, true));
    }

    fn no_overlap(layout: Layout) {
        // the controls are round (the slot row's squares fit in their circle as well): centres far enough apart
        let talk = layout.talk.expect("an NPC in reach");
        let round = Layout {
            talk: None,
            ..layout
        };
        let zones: Vec<Rect> = round.zones().collect();
        // the Talk pill is not: its box clear of every other's
        for r in &zones {
            let apart = talk.x >= r.x + r.w + GAP
                || r.x >= talk.x + talk.w + GAP
                || talk.y >= r.y + r.h + GAP
                || r.y >= talk.y + talk.h + GAP;
            assert!(apart, "{talk:?} meets {r:?}");
        }
        let centre = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        for (i, a) in zones.iter().enumerate() {
            for b in &zones[i + 1..] {
                let ((ax, ay), (bx, by)) = (centre(a), centre(b));
                let apart = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
                assert!(apart >= (a.w + b.w) / 2.0, "{a:?} meets {b:?}");
            }
        }
    }

    #[test]
    fn the_slot_row_keeps_off_the_skill_rows() {
        let minimap = Rect::new(800.0, 14.0, 150.0, 150.0);
        let dock = Rect::new(280.0, 400.0, 534.0, 150.0);
        let l = Layout::new(1100.0, 600.0, minimap, dock, true);
        for r in &l.slots[4..] {
            assert!(r.y + r.h <= dock.y, "{r:?}");
        }
    }
}
