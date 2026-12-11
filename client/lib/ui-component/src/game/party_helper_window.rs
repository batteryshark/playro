use crate::helper::window_chrome::{
    FOOTER_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer,
    draw_sys_button, draw_titlebar, label_color, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const PARTY_HELPER_WINDOW_ID: WidgetId = WidgetId(3300);
const CLOSE_BTN_ID: WidgetId = WidgetId(3301);
const NAME_INPUT_ID: WidgetId = WidgetId(3302);
const OK_BTN_ID: WidgetId = WidgetId(3310);
const CANCEL_BTN_ID: WidgetId = WidgetId(3311);
const RADIO_BASE_ID: u32 = 3320;
// mB (handheld): the glass helper's widgets
const G_CLOSE_ID: WidgetId = WidgetId(3340);
const G_NAME_ID: WidgetId = WidgetId(3341);
const G_ACTION_BASE: u32 = 3342; // 3342..3343: Cancel, OK
const G_CHOICE_BASE: u32 = 3344; // 3344..3349: three choices of two

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;
const RADIO_ON_TEX: &str = nostalre_resources::ui::RADIOBTN_ON;
const RADIO_OFF_TEX: &str = nostalre_resources::ui::RADIOBTN_OFF;
const BTN_OK_TEX: &str = nostalre_resources::ui::BTN_OK;
const BTN_CANCEL_TEX: &str = nostalre_resources::ui::BTN_CANCEL;

const OK_TEX: ButtonTextures = ButtonTextures {
    normal: BTN_OK_TEX,
    hover: BTN_OK_TEX,
    pressed: BTN_OK_TEX,
};
const CANCEL_TEX: ButtonTextures = ButtonTextures {
    normal: BTN_CANCEL_TEX,
    hover: BTN_CANCEL_TEX,
    pressed: BTN_CANCEL_TEX,
};

const WIN_W: f32 = 150.0;
const TITLE_H: f32 = 17.0;
const FOOTER_H: f32 = 27.0;
const CLOSE_BTN_SIZE: f32 = 11.0;
const ROW_H: f32 = 16.0;

pub const MODE_CREATE: u8 = 0;
pub const MODE_INVITE: u8 = 1;
pub const MODE_SETUP: u8 = 2;
pub const MODE_ADD_FRIEND: u8 = 3;

pub struct PartyHelperWindow {
    pub open: bool,
    pub has_grf_textures: bool,
    mode: u8,
    name_input: TextInput,
    exp_share: bool,
    item_pickup: u8,
    item_division: u8,
    editable: bool,
    /// mB: just opened: the sheet comes to the front, over the Party sheet that opened it
    raise: bool,
}

impl Default for PartyHelperWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl PartyHelperWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            has_grf_textures: false,
            mode: MODE_CREATE,
            name_input: TextInput::new(24, false),
            exp_share: false,
            item_pickup: 0,
            item_division: 0,
            editable: true,
            raise: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(
        &mut self,
        mode: u8,
        exp_share: bool,
        item_pickup: u8,
        item_division: u8,
        editable: bool,
    ) {
        if self.open && self.mode == mode {
            self.open = false;
            return;
        }
        self.open = true;
        self.raise = true;
        self.mode = mode;
        self.exp_share = exp_share;
        self.item_pickup = item_pickup;
        self.item_division = item_division;
        self.editable = editable;
        self.name_input.text.clear();
        self.name_input.cursor_pos = 0;
    }

    /// mB (handheld): the party's helpers as a glass sheet over the Party sheet: Create (the name, how items are
    /// picked up and shared), Invite / Add friend (a name), Setup (how EXP is shared; the leader's to change; the
    /// item rules shown as set at the party's making). The same requests as kRO's OK
    fn build_glass(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet;
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let has_name = matches!(self.mode, MODE_CREATE | MODE_INVITE | MODE_ADD_FRIEND);
        let rows: f32 = match self.mode {
            MODE_CREATE => 3.0,
            MODE_SETUP => 3.0,
            _ => 1.0,
        };
        let max_h = if rows > 1.0 { 520.0 } else { 340.0 };
        let s = glass_sheet::open(ui, PARTY_HELPER_WINDOW_ID, self.title(), (760.0, max_h));
        // after the sheet is in the foreground windows: to their front (bring_to_front alone would add it as a
        // middle window, under the sheet that opened it)
        if std::mem::take(&mut self.raise) {
            ui.bring_to_front(PARTY_HELPER_WINDOW_ID);
        }
        let c = s.content;
        let touch = s.touch;
        glass::face(ui, c, 14.0);
        let inner = glass::inset(c, 14.0);
        let label = |m: u8| match m {
            MODE_CREATE => ["Name", "Pick up", "Share"],
            MODE_SETUP => ["EXP", "Pick up", "Share"],
            _ => ["Name", "", ""],
        };
        let labels = label(self.mode);
        let label_w = (labels.iter().map(|l| glass::measure_bold(ui, l, 1.0)).fold(0.0_f32, f32::max) + 24.0).ceil();
        let fx = inner.x + label_w;
        let fw = inner.w - label_w;
        let step = (touch + 12.0).min((inner.h - touch) / (rows - 1.0).max(1.0)).floor();
        let row = |k: f32| Rect::new(inner.x, inner.y + k * step, label_w, touch);
        let mut k = 0.0;
        if has_name {
            let what = if self.mode == MODE_CREATE { "Name" } else { "Player" };
            glass::text_bold(ui, inner.x, glass::baseline_in(ui, row(0.0), 1.0), what, glass::INK_SOFT, 1.0);
            glass::field(ui, G_NAME_ID, Rect::new(fx, inner.y, fw, touch), &mut self.name_input);
            k = 1.0;
        }
        let tw = ((fw - 8.0) / 2.0).min(220.0).floor();
        let choice = |ui: &mut UiFrame, k: f32, n: u32, label: &str, options: [&str; 2], value: &mut u8, editable: bool| {
            glass::text_bold(ui, inner.x, glass::baseline_in(ui, row(k), 1.0), label, glass::INK_SOFT, 1.0);
            for (i, o) in options.iter().enumerate() {
                let r = Rect::new(fx + i as f32 * (tw + 8.0), inner.y + k * step, tw, touch);
                if editable {
                    if glass::tab(ui, WidgetId(G_CHOICE_BASE + 2 * n + i as u32), r, o, *value == i as u8) {
                        *value = i as u8;
                    }
                } else if *value == i as u8 {
                    // shown, not a choice: at the first choice's place
                    glass::text(ui, fx + 4.0, glass::baseline_in(ui, r, glass::BODY), o, glass::INK, glass::BODY);
                }
            }
        };
        let editable = self.editable;
        if self.mode == MODE_SETUP {
            let mut v = u8::from(self.exp_share);
            choice(ui, 0.0, 0, "EXP", ["Each take", "Even share"], &mut v, editable);
            self.exp_share = v == 1;
            k = 1.0;
        }
        if matches!(self.mode, MODE_CREATE | MODE_SETUP) {
            // the item rules are set when the party is made (Setup shows them)
            let make = self.mode == MODE_CREATE;
            let mut pickup = self.item_pickup;
            let mut division = self.item_division;
            choice(ui, k, 1, "Pick up", ["Each take", "Party share"], &mut pickup, make);
            choice(ui, k + 1.0, 2, "Share", ["Individual", "Shared"], &mut division, make);
            self.item_pickup = pickup;
            self.item_division = division;
        }
        let name = self.name_input.text.trim().to_string();
        let (ok_label, ready) = match self.mode {
            MODE_CREATE => ("Create", !name.is_empty()),
            MODE_INVITE => ("Invite", !name.is_empty()),
            MODE_ADD_FRIEND => ("Add", !name.is_empty()),
            _ => ("Save", editable),
        };
        let acts = [(WidgetId(G_ACTION_BASE), "Cancel", false, true), (WidgetId(G_ACTION_BASE + 1), ok_label, true, ready)];
        let (tapped, start) = s.actions(ui, &acts);
        match tapped {
            Some(0) => self.open = false,
            Some(1) => {
                events.extend(self.ok_event(name));
                self.open = false;
            }
            _ => {}
        }
        let hint = match self.mode {
            MODE_CREATE if !ready => "A party needs a name.",
            MODE_INVITE | MODE_ADD_FRIEND if !ready => "Type the character's name.",
            MODE_SETUP if !editable => "Only the leader changes these.",
            _ => "",
        };
        s.hints(ui, start, &[(&[G::A], "Pick")], hint);
        if self.open && s.close(ui, G_CLOSE_ID) {
            self.open = false;
        }
        events
    }

    /// The request OK sends for the mode (none while the name is empty)
    fn ok_event(&self, name: String) -> Option<GameEvent> {
        match self.mode {
            MODE_CREATE if !name.is_empty() => Some(GameEvent::RequestPartyCreate {
                name,
                item_pickup_rule: self.item_pickup,
                item_division_rule: self.item_division,
            }),
            MODE_INVITE if !name.is_empty() => Some(GameEvent::RequestPartyInviteByName { name }),
            MODE_ADD_FRIEND if !name.is_empty() => Some(GameEvent::RequestAddFriend { name }),
            MODE_SETUP => Some(GameEvent::RequestPartyExpOption { exp_share: self.exp_share }),
            _ => None,
        }
    }

    fn title(&self) -> &'static str {
        match self.mode {
            MODE_CREATE => "Create Party",
            MODE_INVITE => "Party Invitation",
            MODE_ADD_FRIEND => "Add Friend",
            _ => "Party Setup",
        }
    }

    fn radio_row(
        ui: &mut UiFrame,
        id_off: u32,
        x: f32,
        y: f32,
        label: &str,
        value: u8,
        current: &mut u8,
        editable: bool,
        grf: bool,
        tc: [f32; 4],
    ) {
        let on = *current == value;
        Self::draw_radio(ui, x, y, on, grf);
        let color = if editable {
            tc
        } else {
            [0.53, 0.53, 0.53, 1.0]
        };
        ui.text(x + 16.0, y + 11.0, label, color);
        let rect = Rect::new(x, y, 110.0, ROW_H);
        let resp = ui.interact(WidgetId(id_off), rect);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if editable && resp.clicked() {
            *current = value;
        }
    }

    fn draw_radio(ui: &mut UiFrame, x: f32, y: f32, on: bool, grf: bool) {
        if grf {
            let tex = if on { RADIO_ON_TEX } else { RADIO_OFF_TEX };
            let (v, i) = draw::quad_vertices(x, y, 12.0, 12.0, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(tex.into()),
            });
        } else {
            let c = if on {
                [0.3, 0.6, 0.9, 1.0]
            } else {
                [0.3, 0.3, 0.35, 1.0]
            };
            let (v, i) = draw::quad_vertices(x, y + 2.0, 10.0, 10.0, c);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
        }
    }
}

impl Window for PartyHelperWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        vec![
            TITLEBAR_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            RADIO_ON_TEX,
            RADIO_OFF_TEX,
            BTN_OK_TEX,
            BTN_CANCEL_TEX,
        ]
    }
}

impl InGameWindow for PartyHelperWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.open {
            return Vec::new();
        }
        if crate::glass_sheet::glass_look() {
            return self.build_glass(ui);
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);
        let lc = label_color(grf);
        let mut events = Vec::new();

        let has_name = matches!(self.mode, MODE_CREATE | MODE_INVITE | MODE_ADD_FRIEND);
        let has_items = self.mode == MODE_CREATE || self.mode == MODE_SETUP;
        let has_exp = self.mode == MODE_SETUP;

        let mut body_h = 8.0;
        if has_name {
            body_h += 16.0 + 24.0;
        }
        if has_exp {
            body_h += 16.0 + ROW_H * 2.0 + 6.0;
        }
        if has_items {
            body_h += (16.0 + ROW_H * 2.0 + 6.0) * 2.0;
        }
        let win_h = TITLE_H + body_h + FOOTER_H;

        let win = ui.window_at(PARTY_HELPER_WINDOW_ID, WIN_W, win_h, TITLE_H, 320.0, 60.0);
        let x = win.x;
        let y = win.y;
        ui.interact(PARTY_HELPER_WINDOW_ID, Rect::new(x, y, WIN_W, win_h));

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        ui.text(x + 17.0, y + TITLE_H - 3.0, self.title(), tc);

        let close_rect = Rect::new(
            x + WIN_W - CLOSE_BTN_SIZE - 3.0,
            y + (TITLE_H - CLOSE_BTN_SIZE) / 2.0,
            CLOSE_BTN_SIZE,
            CLOSE_BTN_SIZE,
        );
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        draw_sys_button(
            ui,
            close_rect,
            (CLOSE_BTN_SIZE, CLOSE_BTN_SIZE),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );
        if close_resp.clicked() {
            self.open = false;
            ui.has_grf_textures = prev_grf;
            return events;
        }

        let content_y = y + TITLE_H;
        draw_container(ui, x, content_y, WIN_W, body_h, grf);

        let mut cy = content_y + 6.0;
        if has_name {
            let label = if self.mode == MODE_CREATE {
                "Party Name:"
            } else {
                "Player Name:"
            };
            ui.text(x + 10.0, cy + 11.0, label, lc);
            cy += 16.0;
            let input_rect = Rect::new(x + 10.0, cy, 120.0, 20.0);
            ui.text_input(
                NAME_INPUT_ID,
                input_rect,
                &mut self.name_input,
                TextInputBg::Gray,
            );
            cy += 24.0;
        }
        if has_exp {
            ui.text(x + 10.0, cy + 11.0, "How to share EXP", lc);
            cy += 16.0;
            let mut v = if self.exp_share { 1 } else { 0 };
            Self::radio_row(
                ui,
                RADIO_BASE_ID,
                x + 10.0,
                cy,
                "Each Take",
                0,
                &mut v,
                self.editable,
                grf,
                tc,
            );
            cy += ROW_H;
            Self::radio_row(
                ui,
                RADIO_BASE_ID + 1,
                x + 10.0,
                cy,
                "Even Share",
                1,
                &mut v,
                self.editable,
                grf,
                tc,
            );
            cy += ROW_H + 6.0;
            self.exp_share = v == 1;
        }
        if has_items {
            ui.text(x + 10.0, cy + 11.0, "How to share Items", lc);
            cy += 16.0;
            Self::radio_row(
                ui,
                RADIO_BASE_ID + 2,
                x + 10.0,
                cy,
                "Each Take",
                0,
                &mut self.item_pickup,
                self.editable,
                grf,
                tc,
            );
            cy += ROW_H;
            Self::radio_row(
                ui,
                RADIO_BASE_ID + 3,
                x + 10.0,
                cy,
                "Party Share",
                1,
                &mut self.item_pickup,
                self.editable,
                grf,
                tc,
            );
            cy += ROW_H + 6.0;

            ui.text(x + 10.0, cy + 11.0, "Item Sharing type", lc);
            cy += 16.0;
            Self::radio_row(
                ui,
                RADIO_BASE_ID + 4,
                x + 10.0,
                cy,
                "Individual",
                0,
                &mut self.item_division,
                self.editable,
                grf,
                tc,
            );
            cy += ROW_H;
            Self::radio_row(
                ui,
                RADIO_BASE_ID + 5,
                x + 10.0,
                cy,
                "Shared",
                1,
                &mut self.item_division,
                self.editable,
                grf,
                tc,
            );
        }

        // Footer: OK / Cancel
        let footer_y = content_y + body_h;
        draw_footer(ui, x, footer_y, WIN_W, FOOTER_H, grf);
        let ok_rect = Rect::new(x + WIN_W - 46.0 - 42.0, footer_y + 4.0, 42.0, 20.0);
        let cancel_rect = Rect::new(x + WIN_W - 2.0 - 42.0, footer_y + 4.0, 42.0, 20.0);
        let ok = ui.button(OK_BTN_ID, ok_rect, &OK_TEX, "OK");
        if ok.hovered() {
            ui.any_interactive_hovered = true;
        }
        let cancel = ui.button(CANCEL_BTN_ID, cancel_rect, &CANCEL_TEX, "Cancel");
        if cancel.hovered() {
            ui.any_interactive_hovered = true;
        }

        if ok.clicked() {
            let name = self.name_input.text.trim().to_string();
            events.extend(self.ok_event(name));
            self.open = false;
        }
        if cancel.clicked() {
            self.open = false;
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_ui::state::StateCache;

    fn tframe<R>(state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>, build: impl FnOnce(&mut nostalre_ui::frame::UiFrame) -> R) -> R {
        let mut ctx = nostalre_ui::context::UiContext::new(size.0, size.1);
        ctx.pad_targets = true;
        ctx.points_per_unit = 1.0;
        if let Some((x, y)) = tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
        }
        let out = {
            let mut ui = nostalre_ui::test_support::test_frame(&mut ctx, state);
            build(&mut ui)
        };
        nostalre_ui::frame::finish_pad_targets(state);
        out
    }

    fn centre_of(state: &StateCache, id: u32) -> (f32, f32) {
        let t = nostalre_ui::frame::pad_targets_of(state).into_iter().find(|t| t.id == id).unwrap_or_else(|| panic!("no target {id}"));
        (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0)
    }

    fn ids(state: &StateCache) -> Vec<u32> {
        nostalre_ui::frame::pad_targets_of(state).into_iter().map(|t| t.id).collect()
    }

    fn all_touch_sized(state: &StateCache, size: (f32, f32)) {
        for t in nostalre_ui::frame::pad_targets_of(state) {
            assert!(t.rect.w >= 44.0 && t.rect.h >= 44.0, "{size:?}: target {} is {:?}", t.id, t.rect);
            assert!(t.rect.x >= 0.0 && t.rect.y >= 0.0 && t.rect.x + t.rect.w <= size.0 && t.rect.y + t.rect.h <= size.1, "{size:?}: {} off screen {:?}", t.id, t.rect);
        }
    }

    const SIZES: [(f32, f32); 2] = [(1311.0, 603.0), (603.0, 655.0)];

    #[test]
    fn create_needs_a_name_and_sends_the_item_rules() {
        for size in SIZES {
            let mut w = PartyHelperWindow::new();
            w.open(MODE_CREATE, false, 0, 0, true);
            let mut state = StateCache::new();
            tframe(&mut state, size, None, |ui| w.build_glass(ui));
            all_touch_sized(&state, size);
            let ok = centre_of(&state, G_ACTION_BASE + 1);
            assert!(tframe(&mut state, size, Some(ok), |ui| w.build_glass(ui)).is_empty(), "no name, no party");
            assert!(w.open);
            // Party share, Shared
            let at = centre_of(&state, G_CHOICE_BASE + 3);
            tframe(&mut state, size, Some(at), |ui| w.build_glass(ui));
            let at = centre_of(&state, G_CHOICE_BASE + 5);
            tframe(&mut state, size, Some(at), |ui| w.build_glass(ui));
            w.name_input.text = "Heroes".into();
            let events = tframe(&mut state, size, Some(ok), |ui| w.build_glass(ui));
            assert!(
                matches!(events.as_slice(), [GameEvent::RequestPartyCreate { name, item_pickup_rule: 1, item_division_rule: 1 }] if name == "Heroes"),
                "{events:?}"
            );
            assert!(!w.open);
        }
    }

    #[test]
    fn invite_add_friend_and_setup_send_their_requests() {
        let size = SIZES[0];
        let mut state = StateCache::new();
        for (mode, name) in [(MODE_INVITE, "Bob"), (MODE_ADD_FRIEND, "Ann")] {
            let mut w = PartyHelperWindow::new();
            w.open(mode, false, 0, 0, true);
            w.name_input.text = name.into();
            tframe(&mut state, size, None, |ui| w.build_glass(ui));
            let ok = centre_of(&state, G_ACTION_BASE + 1);
            let events = tframe(&mut state, size, Some(ok), |ui| w.build_glass(ui));
            match (mode, events.as_slice()) {
                (MODE_INVITE, [GameEvent::RequestPartyInviteByName { name: n }]) => assert_eq!(n, name),
                (MODE_ADD_FRIEND, [GameEvent::RequestAddFriend { name: n }]) => assert_eq!(n, name),
                _ => panic!("{mode}: {events:?}"),
            }
        }
        // setup: the leader turns Even share on; the item rules are shown, not choices
        let mut w = PartyHelperWindow::new();
        w.open(MODE_SETUP, false, 1, 0, true);
        tframe(&mut state, size, None, |ui| w.build_glass(ui));
        assert!(!ids(&state).contains(&(G_CHOICE_BASE + 2)));
        let at = centre_of(&state, G_CHOICE_BASE + 1);
        tframe(&mut state, size, Some(at), |ui| w.build_glass(ui));
        let ok = centre_of(&state, G_ACTION_BASE + 1);
        let events = tframe(&mut state, size, Some(ok), |ui| w.build_glass(ui));
        assert!(matches!(events.as_slice(), [GameEvent::RequestPartyExpOption { exp_share: true }]), "{events:?}");
        // a member sees them, Save waits for the leader
        let mut w = PartyHelperWindow::new();
        w.open(MODE_SETUP, true, 0, 0, false);
        tframe(&mut state, size, None, |ui| w.build_glass(ui));
        assert!(!ids(&state).contains(&G_CHOICE_BASE));
        let events = tframe(&mut state, size, Some(ok), |ui| w.build_glass(ui));
        assert!(events.is_empty() && w.open);
    }

    /// mB: opened from the Party sheet (a foreground window already), the helper comes out in front of it, also when
    /// it was open before (its place in the order kept)
    #[test]
    fn the_helper_opens_in_front_of_the_party_sheet() {
        use crate::game::party_friends_window::PARTY_FRIENDS_WINDOW_ID;
        let mut state = StateCache::new();
        let mut w = PartyHelperWindow::new();
        for mode in [MODE_CREATE, MODE_SETUP] {
            w.open = false;
            w.open(mode, false, 0, 0, true);
            let order = tframe(&mut state, SIZES[0], None, |ui| {
                ui.ensure_in_z_order_with(PARTY_FRIENDS_WINDOW_ID, nostalre_ui::frame::WindowOrder::Foreground);
                ui.bring_to_front(PARTY_FRIENDS_WINDOW_ID);
                let _ = ui.get_z_order();
                w.build_glass(ui);
                ui.get_z_order()
            });
            let at = |id: WidgetId| order.iter().position(|&o| o == id).unwrap();
            assert!(at(PARTY_HELPER_WINDOW_ID) > at(PARTY_FRIENDS_WINDOW_ID), "{mode}: {order:?}");
        }
    }

}
