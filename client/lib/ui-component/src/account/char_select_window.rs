use crate::Window;
use crate::glass;
use crate::helper::window_chrome::{
    FOOTER_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer,
    draw_titlebar, text_color,
};
use nostalre_game::character::job_class_name;
use nostalre_game::event::{CharacterInfo, GameEvent};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

const WIN_W: f32 = 576.0;
const WIN_H: f32 = 342.0;
const TITLE_BAR_H: f32 = 22.0;

const SLOTS_PER_PAGE: usize = 3;
const DEFAULT_MAX_SLOTS: usize = 9;

const SLOT_W: f32 = 126.0;
const SLOT_H: f32 = 132.0;
const SLOT_TOP: f32 = 44.0;
const SLOT_LEFTS: [f32; 3] = [60.0, 224.0, 386.0];
const SPRITE_ANCHOR_X: f32 = 63.0;
const SPRITE_ANCHOR_Y: f32 = 110.0;

const BOX_W: f32 = 139.0;
const BOX_H: f32 = 144.0;
const BOX_TOP: f32 = 40.0;
const BOX_DX: f32 = -5.0;

const ARROW_W: f32 = 13.0;
const ARROW_H: f32 = 13.0;
const ARROW_TOP: f32 = 105.0;
const ARROW_MARGIN: f32 = 40.0;

const BTN_W: f32 = 42.0;
const BTN_H: f32 = 20.0;
const BTN_BOTTOM: f32 = 4.0;
const OK_RIGHT: f32 = 50.0;
const CANCEL_RIGHT: f32 = 4.0;
const DEL_LEFT: f32 = 4.0;

const PANEL_Y: f32 = 204.0;
const VAL_COL1_X: f32 = 68.0;
const VAL_COL2_X: f32 = 216.0;
const ROW_YS: [f32; 6] = [2.0, 18.0, 34.0, 50.0, 66.0, 82.0];

pub const CHAR_SELECT_WINDOW_ID: WidgetId = WidgetId(210);
const OK_ID: WidgetId = WidgetId(200);
const CANCEL_ID: WidgetId = WidgetId(201);
const MAKE_ID: WidgetId = WidgetId(202);
const DEL_ID: WidgetId = WidgetId(203);
const ARROW_L_ID: WidgetId = WidgetId(204);
const ARROW_R_ID: WidgetId = WidgetId(205);
const DEL_CONFIRM_ID: WidgetId = WidgetId(206);
const DEL_CANCEL_ID: WidgetId = WidgetId(207);
const DEL_INPUT_ID: WidgetId = WidgetId(208);
/// rs: Play online (on this device's game) / Single player (on a remote server)
pub const ONLINE_ID: WidgetId = WidgetId(230);

const DIALOG_W: f32 = 300.0;
const DIALOG_H: f32 = 140.0;
const DIALOG_TITLE_H: f32 = 17.0;
const DIALOG_FOOTER_H: f32 = 30.0;
const BIRTHDATE_MAX_LEN: usize = 8;
const DELETE_NAME_MAX_LEN: usize = 23;
/// fx3 (S1): the "Quit game?" question's buttons
const QUIT_CANCEL_ID: WidgetId = WidgetId(231);
const QUIT_OK_ID: WidgetId = WidgetId(232);

const WIN_TEXTURE: &str = nostalre_resources::ui::login::WIN_SELECT;
const BOX_TEXTURE: &str = nostalre_resources::ui::login::BOX_SELECT;
const ARROW_L_TEXTURE: &str = nostalre_resources::ui::SCROLL1LEFT;
const ARROW_R_TEXTURE: &str = nostalre_resources::ui::SCROLL1RIGHT;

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
const MAKE_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_MAKE,
    hover: nostalre_resources::ui::BTN_MAKE_A,
    pressed: nostalre_resources::ui::BTN_MAKE_B,
};
const DEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_DEL,
    hover: nostalre_resources::ui::BTN_DEL_A,
    pressed: nostalre_resources::ui::BTN_DEL_B,
};
const ARROW_L_BTN: ButtonTextures = ButtonTextures {
    normal: ARROW_L_TEXTURE,
    hover: ARROW_L_TEXTURE,
    pressed: ARROW_L_TEXTURE,
};
const ARROW_R_BTN: ButtonTextures = ButtonTextures {
    normal: ARROW_R_TEXTURE,
    hover: ARROW_R_TEXTURE,
    pressed: ARROW_R_TEXTURE,
};

const TEXT_COLOR: [f32; 4] = [0.15, 0.16, 0.32, 1.0];
const SLOT_BORDER_COLOR: [f32; 4] = [0.78, 0.80, 0.86, 1.0];

/// One occupied, on-screen slot the client uses to place the animated sprite.
pub struct CharSlotView {
    pub char_index: usize,
    pub anchor: [f32; 2],
    pub selected: bool,
    /// How much larger than the game's own size the sprite is drawn (iOS: the glass cards' large preview)
    pub scale: f32,
}

/// Open only while a character is queued for deletion and awaiting the
/// confirmation (the reserved-deletion flow). fx3 (S2): in single player the player confirms by typing the
/// character's name (or holding Delete for two seconds); only a remote server asks for its birthdate
struct DeleteDialog {
    gid: u32,
    birthdate: TextInput,
    /// fx3: the character's name typed to confirm (single player)
    name: TextInput,
    /// fx3: when the hold on Delete began (UI seconds)
    hold_from: Option<f32>,
    /// fx3: a controller's focus in the question; Cancel first
    focus: DeleteFocus,
    error: Option<String>,
}

/// fx3 (S2): a controller's stops in the delete question
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeleteFocus {
    Field,
    Cancel,
    Delete,
}

/// fx3 (S2): how long Delete is held to confirm without typing the name
pub const DELETE_HOLD_SECS: f32 = 2.0;

/// fx3 (S2): the local account's birthdate as rAthena compares it (`login.birthdate` 0000-00-00, its century cut):
/// what single player sends, the player never asked for it
pub const LOCAL_BIRTHDATE: &str = "000000";

/// fx3 (S2): the typed name confirms the delete (case and outer spaces aside)
pub fn delete_name_matches(typed: &str, name: &str) -> bool {
    let typed = typed.trim();
    !typed.is_empty() && typed.eq_ignore_ascii_case(name.trim())
}

/// fx3 (S1): the "Quit game?" question's buttons; Cancel first
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuitFocus {
    Cancel,
    Quit,
}

/// fx3 (S4): a map's name as a new player should read it where the table's is a developer's ("Intro")
fn friendly_place(map: &str) -> Option<&'static str> {
    let bare = map.trim_end_matches(".gat").trim_end_matches(".rsw");
    bare.starts_with("iz_int").then_some("Ship cabin")
}

pub struct CharSelectWindow {
    pub characters: Vec<CharacterInfo>,
    pub max_slots: usize,
    page: usize,
    selected_col: usize,
    pub has_grf_textures: bool,
    win_origin: (f32, f32),
    delete_dialog: Option<DeleteDialog>,
    delete_status: Option<String>,
    sprite_insert_index: Option<usize>,
    /// iOS: drawn as a glass sheet at the HUD's scale (cards, a details face, big buttons) instead of kRO's window
    pub glass: bool,
    /// Where each column's sprite stands this frame and its scale
    anchors: [([f32; 2], f32); SLOTS_PER_PAGE],
    /// The glass sheet as drawn this frame (the delete question goes over it)
    glass_sheet: Rect,
    /// A map's name as the game shows it ("prontera" → "Prontera, Capital of Rune-Midgarts")
    place_names: std::collections::HashMap<String, String>,
    /// rs: on a remote server, its name (the title says it; the button is Single player); None: this device's game
    /// (the button is Play online)
    pub online: Option<String>,
    /// rs: the Play online / Single player button is shown (the client has the Connect screen)
    pub online_entry: bool,
    /// rs: the button (or Tab, a controller's Y) was pressed this frame: [`Self::take_online`]
    online_pressed: bool,
    /// fx3 (S1): the platform can end the app (the iOS / Android host's exit hook, or a desktop): in single player
    /// the ✕ asks "Quit game?"; without it there is no ✕ (nothing is behind character select)
    pub can_quit: bool,
    /// fx3 (S1): the "Quit game?" question is up, its focus
    quit_question: Option<QuitFocus>,
    /// fx3: the delete question's red Delete as drawn last (tests)
    delete_rect: Rect,
}

impl CharSelectWindow {
    pub fn new(characters: Vec<CharacterInfo>) -> Self {
        let first_slot = characters.iter().map(|c| c.slot.max(0) as usize).min();
        let (page, selected_col) = match first_slot {
            Some(slot) => (slot / SLOTS_PER_PAGE, slot % SLOTS_PER_PAGE),
            None => (0, 0),
        };
        Self {
            characters,
            max_slots: DEFAULT_MAX_SLOTS,
            page,
            selected_col,
            has_grf_textures: false,
            win_origin: (0.0, 0.0),
            delete_dialog: None,
            delete_status: None,
            sprite_insert_index: None,
            glass: nostalre_resources::platform::handheld(),
            anchors: [([0.0, 0.0], 1.0); SLOTS_PER_PAGE],
            glass_sheet: Rect::new(0.0, 0.0, 0.0, 0.0),
            place_names: std::collections::HashMap::new(),
            online: None,
            online_entry: false,
            online_pressed: false,
            can_quit: true,
            quit_question: None,
            delete_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        }
    }

    /// fx3 (S1): this device's game (not a remote server's): nothing is behind character select but quitting
    fn single_player(&self) -> bool {
        self.online.is_none()
    }

    /// fx3 (S1): the ✕ / Cancel / Escape: "Quit game?" in single player (never kRO's Service Select or login), the
    /// Connect screen on a remote server (rs)
    fn go_back(&mut self, events: &mut Vec<GameEvent>) {
        if !self.single_player() {
            events.push(GameEvent::BackToServerSelect);
        } else if self.can_quit {
            self.quit_question = Some(QuitFocus::Cancel);
        }
    }

    /// fx3 (S1): the ✕ is drawn (single player without a way to quit has none)
    fn has_close(&self) -> bool {
        !self.single_player() || self.can_quit
    }

    /// fx3 (S1): the "Quit game?" question is up (tests, sims)
    pub fn quit_question_open(&self) -> bool {
        self.quit_question.is_some()
    }

    /// rs: Play online (or Single player) was asked for since the last call
    pub fn take_online(&mut self) -> bool {
        std::mem::take(&mut self.online_pressed)
    }

    /// rs: the button's label
    fn online_label(&self) -> &'static str {
        if self.online.is_some() { "Single player" } else { "Play online" }
    }

    /// The characters' maps by the names the game shows (`lookup`: the client's map name table)
    pub fn name_places(&mut self, lookup: impl Fn(&str) -> Option<String>) {
        for ch in &self.characters {
            if let Some(name) = lookup(&ch.map) {
                self.place_names.insert(ch.map.clone(), name);
            }
        }
    }

    fn place(&self, map: &str) -> String {
        if let Some(name) = friendly_place(map) {
            return name.to_string();
        }
        self.place_names.get(map).cloned().unwrap_or_else(|| {
            let bare = map.trim_end_matches(".gat").trim_end_matches(".rsw");
            let mut c = bare.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
    }

    pub fn sprite_insert_index(&self) -> Option<usize> {
        self.sprite_insert_index
    }

    /// Restore the previously selected slot (from persisted config), placing the
    /// cursor on its page. Ignored if the slot is out of range.
    pub fn preselect_slot(&mut self, slot: Option<u8>) {
        if let Some(slot) = slot {
            let slot = slot as usize;
            if slot < self.max_slots {
                self.page = slot / SLOTS_PER_PAGE;
                self.selected_col = slot % SLOTS_PER_PAGE;
            }
        }
    }

    pub fn open_delete_dialog(&mut self, gid: u32, _delete_reserved_date: i32) {
        // Idempotent: a server reserve-ack arriving after the user opened the dialog
        // and started typing must not reset the birthdate field.
        if self.delete_dialog.as_ref().map(|d| d.gid) == Some(gid) {
            return;
        }
        self.delete_status = None;
        self.delete_dialog = Some(DeleteDialog {
            gid,
            birthdate: TextInput::new(BIRTHDATE_MAX_LEN, false).with_numeric_only(true),
            name: TextInput::new(DELETE_NAME_MAX_LEN, false),
            hold_from: None,
            focus: DeleteFocus::Cancel,
            error: None,
        });
    }

    pub fn close_delete_dialog(&mut self) {
        self.delete_dialog = None;
    }

    pub fn set_delete_dialog_error(&mut self, msg: String) {
        if let Some(dialog) = &mut self.delete_dialog {
            dialog.error = Some(msg);
        }
    }

    pub fn set_delete_status(&mut self, msg: String) {
        self.delete_status = Some(msg);
    }

    pub fn remove_character(&mut self, gid: u32) {
        self.characters.retain(|c| c.gid != gid);
    }

    fn pages(&self) -> usize {
        self.max_slots.div_ceil(SLOTS_PER_PAGE).max(1)
    }

    fn selected_slot(&self) -> usize {
        self.page * SLOTS_PER_PAGE + self.selected_col
    }

    fn character_at(&self, slot: usize) -> Option<&CharacterInfo> {
        self.characters
            .iter()
            .find(|c| c.slot.max(0) as usize == slot)
    }

    fn move_selection(&mut self, delta: i32) {
        let count = self.max_slots as i32;
        if count == 0 {
            return;
        }
        let cur = self.selected_slot() as i32;
        let next = (cur + delta).rem_euclid(count) as usize;
        self.page = next / SLOTS_PER_PAGE;
        self.selected_col = next % SLOTS_PER_PAGE;
    }

    /// Occupied slots on the current page, in screen space, for the sprite pass.
    pub fn visible_slot_views(&self) -> Vec<CharSlotView> {
        let mut out = Vec::new();
        for col in 0..SLOTS_PER_PAGE {
            let slot = self.page * SLOTS_PER_PAGE + col;
            if let Some(idx) = self
                .characters
                .iter()
                .position(|c| c.slot.max(0) as usize == slot)
            {
                let (anchor, scale) = self.anchors[col];
                out.push(CharSlotView {
                    char_index: idx,
                    anchor,
                    selected: col == self.selected_col,
                    scale,
                });
            }
        }
        out
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.sprite_insert_index = None;
        let modal = self.delete_dialog.is_some() || self.quit_question.is_some();

        if !modal {
            if ui.ctx.key_left {
                self.move_selection(-1);
            }
            if ui.ctx.key_right {
                self.move_selection(1);
            }
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        if self.glass {
            self.build_glass(ui, &mut events);
        } else {
            if self.has_grf_textures {
                self.build_grf(ui, &mut events);
            } else {
                self.build_fallback(ui, &mut events);
            }
            for col in 0..SLOTS_PER_PAGE {
                self.anchors[col] = (
                    [
                        self.win_origin.0 + SLOT_LEFTS[col] + SPRITE_ANCHOR_X,
                        self.win_origin.1 + SLOT_TOP + SPRITE_ANCHOR_Y,
                    ],
                    1.0,
                );
            }
        }
        ui.has_grf_textures = prev_grf;

        self.sprite_insert_index = Some(ui.draw_calls.len());

        if self.quit_question.is_some() {
            self.build_quit_question(ui, &mut events);
            return events;
        }
        if modal {
            if self.glass || self.single_player() {
                self.build_delete_glass(ui, &mut events);
            } else {
                self.build_delete_dialog(ui, &mut events);
            }
            return events;
        }

        let slot = self.selected_slot();
        let occupied = self.character_at(slot).is_some();
        if ui.ctx.key_enter {
            events.push(if occupied {
                GameEvent::RequestSelectCharacter { slot: slot as u8 }
            } else {
                GameEvent::RequestCreateCharacter { slot: slot as u8 }
            });
        }
        // ca: with a controller in hand B does not log out of the character select (the glass sheet or kRO's window,
        // the Mac's and the Deck's with NOSTALRE_HANDHELD=0): it led to kRO's Service Select and LogOn windows, which
        // a controller cannot use (an ID and a password to type). fx3 (S1): in single player Escape and B ask
        // "Quit game?" (Cancel first); on a remote server Escape is the Connect screen (rs), B stays
        if ui.ctx.key_escape && (!ui.ctx.pad_labels || self.single_player()) {
            self.go_back(&mut events);
        }
        // fx3 (S5): Delete (a controller's X) on a character asks to delete it
        if ui.ctx.key_delete && let Some(gid) = self.character_at(slot).map(|c| c.gid) {
            self.open_delete_dialog(gid, 0);
            events.push(GameEvent::RequestDeleteCharacterReserve { gid });
        }
        // rs: Tab (a controller's Y) is Play online / Single player
        if ui.ctx.key_tab && self.online_entry {
            self.online_pressed = true;
        }

        events
    }

    fn build_grf(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let win = ui.window_account(CHAR_SELECT_WINDOW_ID, WIN_W, WIN_H, TITLE_BAR_H);
        self.win_origin = (win.x, win.y);
        self.glass_sheet = Rect::new(win.x, win.y, WIN_W, WIN_H);

        push_quad(
            ui,
            win.x,
            win.y,
            WIN_W,
            WIN_H,
            TextureRef::Named(WIN_TEXTURE.into()),
        );

        self.build_slots(ui, win.x, win.y, true, events);
        self.build_arrows(ui, win.x, win.y);
        self.build_info_panel(ui, win.x, win.y);
        self.build_buttons(ui, win.x, win.y, events);
    }

    fn build_fallback(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let win = ui.window_account(CHAR_SELECT_WINDOW_ID, WIN_W, WIN_H, TITLE_BAR_H);
        self.win_origin = (win.x, win.y);
        self.glass_sheet = Rect::new(win.x, win.y, WIN_W, WIN_H);

        push_color_quad(ui, win.x, win.y, WIN_W, WIN_H, [0.08, 0.08, 0.12, 0.95]);
        let title = "Character select";
        let tw = ui.atlas.measure_text(title);
        ui.text(
            win.x + (WIN_W - tw) / 2.0,
            win.y + ui.atlas.line_height,
            title,
            [1.0, 1.0, 1.0, 1.0],
        );

        self.build_slots(ui, win.x, win.y, false, events);
        self.build_arrows(ui, win.x, win.y);
        self.build_info_panel(ui, win.x, win.y);
        self.build_buttons(ui, win.x, win.y, events);
    }

    fn build_slots(
        &mut self,
        ui: &mut UiFrame,
        ox: f32,
        oy: f32,
        grf: bool,
        events: &mut Vec<GameEvent>,
    ) {
        for col in 0..SLOTS_PER_PAGE {
            let slot_rect = Rect::new(ox + SLOT_LEFTS[col], oy + SLOT_TOP, SLOT_W, SLOT_H);

            if !grf {
                push_border(ui, slot_rect, SLOT_BORDER_COLOR);
            }

            let resp = ui.interact(
                WidgetId(CHAR_SELECT_WINDOW_ID.0 + 10 + col as u32),
                slot_rect,
            );
            if resp.hovered() {
                ui.any_interactive_hovered = true;
            }
            if resp.clicked() && self.delete_dialog.is_none() {
                self.selected_col = col;
            }
            if resp.double_clicked() && self.delete_dialog.is_none() {
                self.selected_col = col;
                let slot = self.page * SLOTS_PER_PAGE + col;
                events.push(if self.character_at(slot).is_some() {
                    GameEvent::RequestSelectCharacter { slot: slot as u8 }
                } else {
                    GameEvent::RequestCreateCharacter { slot: slot as u8 }
                });
            }

            if col == self.selected_col {
                if grf {
                    push_quad(
                        ui,
                        ox + SLOT_LEFTS[col] + BOX_DX,
                        oy + BOX_TOP,
                        BOX_W,
                        BOX_H,
                        TextureRef::Named(BOX_TEXTURE.into()),
                    );
                } else {
                    push_border(ui, slot_rect, [0.5, 0.62, 0.9, 1.0]);
                }
            }
        }
    }

    fn build_arrows(&mut self, ui: &mut UiFrame, ox: f32, oy: f32) {
        if self.pages() <= 1 || self.delete_dialog.is_some() {
            return;
        }
        let left = Rect::new(ox + ARROW_MARGIN, oy + ARROW_TOP, ARROW_W, ARROW_H);
        let right = Rect::new(
            ox + WIN_W - ARROW_MARGIN - ARROW_W,
            oy + ARROW_TOP,
            ARROW_W,
            ARROW_H,
        );
        if ui.button(ARROW_L_ID, left, &ARROW_L_BTN, "<").clicked() {
            self.move_selection(-(SLOTS_PER_PAGE as i32));
        }
        if ui.button(ARROW_R_ID, right, &ARROW_R_BTN, ">").clicked() {
            self.move_selection(SLOTS_PER_PAGE as i32);
        }
    }

    fn build_info_panel(&mut self, ui: &mut UiFrame, ox: f32, oy: f32) {
        let Some(ch) = self.character_at(self.selected_slot()) else {
            return;
        };
        let left = [
            ch.name.clone(),
            job_class_name(ch.class).to_string(),
            ch.base_level.to_string(),
            ch.base_exp.to_string(),
            format!("{} / {}", ch.hp, ch.max_hp),
            format!("{} / {}", ch.sp, ch.max_sp),
        ];
        let right = [
            ch.str.to_string(),
            ch.agi.to_string(),
            ch.vit.to_string(),
            ch.int.to_string(),
            ch.dex.to_string(),
            ch.luk.to_string(),
        ];
        for (i, y) in ROW_YS.iter().enumerate() {
            let ty = oy + PANEL_Y + y + ui.atlas.line_height / 1.5;
            ui.text(ox + VAL_COL1_X, ty, &left[i], TEXT_COLOR);
            ui.text(ox + VAL_COL2_X, ty, &right[i], TEXT_COLOR);
        }
    }

    fn build_buttons(&mut self, ui: &mut UiFrame, ox: f32, oy: f32, events: &mut Vec<GameEvent>) {
        let btn_y = oy + WIN_H - BTN_BOTTOM - BTN_H;
        let modal = self.delete_dialog.is_some() || self.quit_question.is_some();
        let slot = self.selected_slot();
        let selected = self.character_at(slot);
        let occupied = selected.is_some();
        let selected_gid = selected.map(|c| c.gid);

        let cancel = Rect::new(ox + WIN_W - CANCEL_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);
        if self.has_close()
            && ui
                .button(CANCEL_ID, cancel, &CANCEL_BTN, "Cancel")
                .clicked()
            && !modal
        {
            self.go_back(events);
        }

        let action = Rect::new(ox + WIN_W - OK_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);
        if occupied {
            if ui.button(OK_ID, action, &OK_BTN, "OK").clicked() && !modal {
                events.push(GameEvent::RequestSelectCharacter { slot: slot as u8 });
            }
            let del = Rect::new(ox + DEL_LEFT, btn_y, BTN_W, BTN_H);
            if ui.button(DEL_ID, del, &DEL_BTN, "del").clicked() && !modal {
                if let Some(gid) = selected_gid {
                    self.open_delete_dialog(gid, 0);
                    events.push(GameEvent::RequestDeleteCharacterReserve { gid });
                }
            }
        } else if ui.button(MAKE_ID, action, &MAKE_BTN, "Make").clicked() && !modal {
            events.push(GameEvent::RequestCreateCharacter { slot: slot as u8 });
        }

        // rs: Play online / Single player, at the top left of the window
        if self.online_entry {
            let label = self.online_label();
            let w = ui.atlas.measure_text(label) + 16.0;
            let r = Rect::new(ox + 6.0, oy + 4.0, w, TITLE_BAR_H - 6.0);
            if ui.text_button(ONLINE_ID, r, label).clicked() && !modal {
                self.online_pressed = true;
            }
        }

        if let Some(msg) = &self.delete_status {
            ui.text(
                ox + DEL_LEFT,
                btn_y - ui.atlas.line_height,
                msg,
                [0.85, 0.3, 0.3, 1.0],
            );
        }
    }

    fn build_delete_dialog(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let (ox, oy) = self.win_origin;
        let dx = ox + (WIN_W - DIALOG_W) / 2.0;
        let dy = oy + (WIN_H - DIALOG_H) / 2.0;
        let grf = self.has_grf_textures;
        let fg = text_color(grf);

        push_color_quad(ui, ox, oy, WIN_W, WIN_H, [0.0, 0.0, 0.0, 0.55]);

        draw_titlebar(ui, dx, dy, DIALOG_W, DIALOG_TITLE_H, grf);
        let body_y = dy + DIALOG_TITLE_H;
        let body_h = DIALOG_H - DIALOG_TITLE_H - DIALOG_FOOTER_H;
        draw_container(ui, dx, body_y, DIALOG_W, body_h, grf);
        let footer_y = dy + DIALOG_H - DIALOG_FOOTER_H;
        draw_footer(ui, dx, footer_y, DIALOG_W, DIALOG_FOOTER_H, grf);

        let lh = ui.atlas.line_height;
        let name = self
            .delete_dialog
            .as_ref()
            .and_then(|d| self.characters.iter().find(|c| c.gid == d.gid))
            .map(|c| c.name.clone())
            .unwrap_or_default();
        ui.text(
            dx + 20.0,
            dy + DIALOG_TITLE_H - 4.0,
            &format!("Delete {name}?"),
            fg,
        );
        ui.text(
            dx + 12.0,
            body_y + lh,
            "Enter birthdate (YYMMDD) to confirm:",
            fg,
        );

        let dialog = self.delete_dialog.as_mut().unwrap();
        let input_rect = Rect::new(dx + 12.0, body_y + lh * 1.6, DIALOG_W - 24.0, 18.0);
        ui.text_input(
            DEL_INPUT_ID,
            input_rect,
            &mut dialog.birthdate,
            TextInputBg::Default,
        );

        if let Some(err) = &dialog.error {
            ui.text(dx + 12.0, body_y + lh * 3.0, err, [0.85, 0.3, 0.3, 1.0]);
        }

        let gid = dialog.gid;
        let birthdate = dialog.birthdate.text.clone();
        let btn_y = footer_y + (DIALOG_FOOTER_H - BTN_H) / 2.0;
        let confirm = Rect::new(dx + DIALOG_W - OK_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);
        let cancel = Rect::new(dx + DIALOG_W - CANCEL_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);

        let submit =
            ui.button(DEL_CONFIRM_ID, confirm, &OK_BTN, "OK").clicked() || ui.ctx.key_enter;
        if submit {
            events.push(GameEvent::RequestDeleteCharacterConfirm { gid, birthdate });
        }
        if ui
            .button(DEL_CANCEL_ID, cancel, &CANCEL_BTN, "Cancel")
            .clicked()
            || ui.ctx.key_escape
        {
            events.push(GameEvent::RequestDeleteCharacterCancel { gid });
            self.close_delete_dialog();
        }
    }

    // --- iOS: the glass sheet (design/concepts-v1)

    /// Character select as one glass sheet: the page's three slots as large cards (the character's sprite standing
    /// on each, its name, job and level, where it is), round arrows for the other pages, the picked character's
    /// details on a warm face at the right with big Start and Delete buttons (New Character on an empty slot),
    /// the round ✕ back to the server list
    fn build_glass(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let modal = self.delete_dialog.is_some() || self.quit_question.is_some();
        super::glass_backdrop(ui);
        let mut l = super::glass_layout(ui, 1180.0);
        // ul: upright (an upright phone) the sheet takes the screen's height, the cards over the details (side by
        // side the details' 300 wide left the cards a sliver)
        let upright = crate::menu::narrow_screen(ui.ctx.screen_width, ui.ctx.screen_height);
        if upright {
            let overhang = (l.touch * 0.25).ceil();
            let h = (ui.ctx.screen_height - 16.0 - 2.0 * overhang).min(1100.0).floor();
            // ul: as wide as the menu upright (only the ✕'s overhang and a little air at the sides)
            let w = (ui.ctx.screen_width - 2.0 * crate::menu::sheet_side(l.touch, true)).floor();
            l.sheet = glass::centred(ui.ctx.screen_width / 2.0, ui.ctx.screen_height / 2.0, w, h);
            l.close = glass::close_rect(l.sheet, l.touch);
        }
        let win = glass::union(l.sheet, l.close);
        ui.window_fixed(CHAR_SELECT_WINDOW_ID, win.w, win.h, win.x, win.y);
        self.win_origin = (win.x, win.y);
        self.glass_sheet = l.sheet;
        let title = match &self.online {
            Some(name) => glass::fit_bold(ui, &format!("Character select · {name}"), l.sheet.w * 0.5, glass::TITLE),
            None => "Character select".to_string(),
        };
        let body = glass::sheet(ui, l.sheet, &title);
        let t = l.touch;
        // rs: Play online / Single player in the header, at the left (the ✕ is at the right)
        if self.online_entry {
            let hh = glass::header_height(ui);
            let label = self.online_label();
            let h = (hh - 10.0).min(t).floor();
            let w = (glass::measure_bold(ui, label, 1.0) + 34.0).ceil();
            let r = Rect::new(l.sheet.x + 14.0, l.sheet.y + ((hh - h) / 2.0).floor() + 1.0, w, h);
            if glass::button_scaled(ui, ONLINE_ID, r, label, glass::Kind::Secondary, !modal, 1.0) {
                self.online_pressed = true;
            }
        }
        let pad = 16.0;
        let gap = 14.0;
        let mut inner = Rect::new(body.x + pad, body.y + pad, body.w - 2.0 * pad, body.h - 2.0 * pad);
        // ca: a controller's hint row along the foot (it had none: nothing said A starts or the D-pad picks)
        if ui.ctx.pad_labels && !modal {
            use crate::pad_glyph::PadGlyph;
            let occupied = self.character_at(self.selected_slot()).is_some();
            // fx3 (S5): the hidden buttons said: Y Play online (Single player), X Delete, B Quit game
            let mut hints: Vec<(&[PadGlyph], &str)> = vec![
                (&[PadGlyph::Left, PadGlyph::Right], "Choose"),
                (&[PadGlyph::A], if occupied { "Start" } else { "New character" }),
            ];
            if occupied {
                hints.push((&[PadGlyph::X], "Delete"));
            }
            if self.online_entry {
                hints.push((&[PadGlyph::Y], self.online_label()));
            }
            if self.single_player() && self.can_quit {
                hints.push((&[PadGlyph::B], "Quit game"));
            }
            let h = crate::glass_sheet::hint_bar_h(ui, inner.w, &hints, 2);
            crate::glass_sheet::hint_bar(ui, Rect::new(inner.x, inner.y + inner.h - h + 6.0, inner.w, h), &hints, 2);
            inner.h -= h;
        }
        let (detail, area) = if upright {
            // ul: the details as tall as they need (no empty block); the cards (and the characters) take the rest
            let detail_h = Self::details_height(ui, t).min((inner.h * 0.55).floor());
            let detail = Rect::new(inner.x, inner.y + inner.h - detail_h, inner.w, detail_h);
            (detail, Rect::new(inner.x, inner.y, inner.w, inner.h - detail_h - gap))
        } else {
            let detail_w = (inner.w * 0.34).clamp(300.0, 420.0).floor();
            (Rect::new(inner.x + inner.w - detail_w, inner.y, detail_w, inner.h), Rect::new(inner.x, inner.y, inner.w - detail_w - gap, inner.h))
        };

        let pages = self.pages();
        // ul: upright the page arrows go under the cards beside the dots, so the three cards keep the width
        let dots_h = if pages > 1 { if upright { t + 6.0 } else { 22.0 } } else { 0.0 };
        let row = Rect::new(area.x, area.y, area.w, area.h - dots_h);
        let gutter = if pages > 1 && !upright { t + 8.0 } else { 0.0 };
        let cards = Rect::new(row.x + gutter, row.y, row.w - 2.0 * gutter, row.h);
        let cgap = 10.0;
        let cw = ((cards.w - cgap * (SLOTS_PER_PAGE as f32 - 1.0)) / SLOTS_PER_PAGE as f32).floor();
        for col in 0..SLOTS_PER_PAGE {
            let r = Rect::new(cards.x + col as f32 * (cw + cgap), cards.y, cw, cards.h);
            self.glass_card(ui, r, col, modal, events);
        }
        if pages > 1 {
            let cy = if upright { row.y + row.h + 6.0 + t / 2.0 } else { row.y + row.h / 2.0 };
            if glass::arrow(ui, ARROW_L_ID, Rect::new(row.x, (cy - t / 2.0).floor(), t, t), -1.0, 0.0) && !modal {
                self.move_selection(-(SLOTS_PER_PAGE as i32));
            }
            let right = Rect::new(row.x + row.w - t, (cy - t / 2.0).floor(), t, t);
            if glass::arrow(ui, ARROW_R_ID, right, 1.0, 0.0) && !modal {
                self.move_selection(SLOTS_PER_PAGE as i32);
            }
            // the pages as dots under the cards, this one gold
            let d = 9.0;
            let dgap = 10.0;
            let total = pages as f32 * d + (pages as f32 - 1.0) * dgap;
            let x0 = (row.x + (row.w - total) / 2.0).floor();
            let y = if upright { (cy - d / 2.0).floor() } else { row.y + row.h + ((dots_h - d) / 2.0).floor() + 2.0 };
            for p in 0..pages {
                let r = Rect::new(x0 + p as f32 * (d + dgap), y, d, d);
                let c = if p == self.page { glass::GOLD } else { glass::rgba(70, 92, 128, 0.3) };
                glass::push(ui, glass::rounded(r, d / 2.0, c));
            }
        }
        self.glass_details(ui, detail, t, modal, events);
        if self.has_close() && glass::close(ui, CANCEL_ID, l.close) && !modal {
            self.go_back(events);
        }
    }

    /// One slot's card: the character standing on a soft floor, its name, job and level, its map; an empty slot
    /// a faint plus. A tap picks it, a double tap enters (or makes a character)
    fn glass_card(&mut self, ui: &mut UiFrame, r: Rect, col: usize, modal: bool, events: &mut Vec<GameEvent>) {
        let slot = self.page * SLOTS_PER_PAGE + col;
        let picked = col == self.selected_col;
        // under the delete question the cards take no tap
        let resp = (!modal).then(|| ui.interact(WidgetId(CHAR_SELECT_WINDOW_ID.0 + 10 + col as u32), r));
        let hovered = resp.as_ref().is_some_and(|r| r.hovered());
        if hovered {
            ui.any_interactive_hovered = true;
        }
        let held = hovered && ui.ctx.mouse_down;
        glass::row(ui, r, picked || held);
        if resp.as_ref().is_some_and(|r| r.clicked()) {
            self.selected_col = col;
        }
        if resp.as_ref().is_some_and(|r| r.double_clicked()) {
            self.selected_col = col;
            events.push(if self.character_at(slot).is_some() {
                GameEvent::RequestSelectCharacter { slot: slot as u8 }
            } else {
                GameEvent::RequestCreateCharacter { slot: slot as u8 }
            });
        }
        let lb = glass::line(ui, glass::BODY);
        let l1 = glass::line(ui, 1.0);
        let text_h = lb + 2.0 * l1 + 4.0;
        let stage = Rect::new(r.x + 8.0, r.y + 10.0, r.w - 16.0, (r.h - text_h - 26.0).max(40.0));
        let cx = r.x + r.w / 2.0;
        let floor = (stage.y + stage.h * 0.9).floor();
        // a kRO body sprite is about 105 units from the feet to the top of the head
        let scale = (stage.h * 0.78 / 105.0).clamp(1.0, 2.4);
        self.anchors[col] = ([cx.floor(), floor], scale);
        let w = r.w - 20.0;
        let mut y = stage.y + stage.h + 12.0;
        match self.character_at(slot) {
            Some(ch) => {
                super::floor_shadow(ui, cx, floor, (44.0 * scale).min(stage.w * 0.8));
                // ul: a step or two smaller before the name or the job is cut (upright's narrow cards)
                let ns = glass::fit_scale(ui, &ch.name, w, glass::BODY);
                let name = glass::fit_bold(ui, &ch.name, w, ns);
                let nw = glass::measure_bold(ui, &name, ns);
                glass::text_bold(ui, (cx - nw / 2.0).floor(), glass::baseline(ui, y, glass::BODY), &name, glass::INK, ns);
                y += lb;
                let job = format!("{} · Lv {}", job_class_name(ch.class), ch.base_level);
                let js = glass::fit_scale(ui, &job, w, 1.0);
                let job = if glass::measure(ui, &job, js) <= w { job } else { format!("Lv {}", ch.base_level) };
                let job = glass::fit(ui, &job, w, js);
                glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &job, glass::INK_SOFT, js);
                y += l1 + 4.0;
                // the town or field's short name: "Prontera" of "Prontera, Capital of ..."
                let place = self.place(&ch.map);
                let short = place.split(',').next().unwrap_or("").trim().to_string();
                let short = glass::fit(ui, &short, w, 1.0);
                glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &short, glass::INK_FAINT, 1.0);
            }
            None => {
                let d = (stage.w.min(stage.h) * 0.42).clamp(40.0, 96.0).floor();
                let m = glass::centred(cx, stage.y + stage.h * 0.55, d, d);
                glass::push(ui, glass::rounded(m, d / 2.0, glass::rgba(255, 255, 255, 0.55)));
                glass::push(ui, glass::rounded(glass::inset(m, 1.5), d / 2.0 - 1.5, glass::rgba(232, 239, 248, 0.9)));
                let arm = (d * 0.22).floor();
                let th = (d * 0.07).max(3.0).floor();
                let ink = if picked { glass::GOLD } else { glass::INK_FAINT };
                glass::push(ui, glass::rounded(glass::centred(cx, m.y + d / 2.0, 2.0 * arm, th), th / 2.0, ink));
                glass::push(ui, glass::rounded(glass::centred(cx, m.y + d / 2.0, th, 2.0 * arm), th / 2.0, ink));
                glass::text_centered(ui, cx, glass::baseline(ui, y, glass::BODY), "Empty", glass::INK_SOFT, glass::BODY);
                y += lb;
                glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &format!("Slot {}", slot + 1), glass::INK_FAINT, 1.0);
            }
        }
    }

    /// ul: how tall the details face needs to be (as glass_details lays it out: name, job, place, zeny, HP and SP,
    /// the stats, the buttons)
    fn details_height(ui: &UiFrame, t: f32) -> f32 {
        let lh = glass::line(ui, 1.0);
        let vitals = 6.0 + 10.0 + 2.0 * (lh + 6.0) + 2.0 + 10.0 + 2.0 * (lh + 4.0);
        (14.0 + glass::line(ui, glass::TITLE) + lh + 2.0 + 2.0 * lh + lh + vitals + 10.0 + t + 14.0 + 4.0).ceil()
    }

    /// The picked slot's details on a warm face: name, job and levels, where the character is, HP and SP, the
    /// stats; Delete and Start at the bottom (New Character on an empty slot)
    fn glass_details(&mut self, ui: &mut UiFrame, r: Rect, t: f32, modal: bool, events: &mut Vec<GameEvent>) {
        glass::face(ui, r, 16.0);
        let pad = 18.0;
        let (x, w) = (r.x + pad, r.w - 2.0 * pad);
        let by = r.y + r.h - 14.0 - t;
        let mut y = r.y + 14.0;
        let lh = glass::line(ui, 1.0);
        let slot = self.selected_slot();
        let selected = self.character_at(slot).cloned();
        let status = self.delete_status.as_ref().map(|m| glass::wrap(ui, m, w, 1.0)).unwrap_or_default();
        let bottom = by - 10.0 - status.len() as f32 * lh;
        // fx3 (S3): Delete is a small quiet button at the face's top right, away from the thumb's Start
        let del_w = (glass::measure_bold(ui, "Delete", 1.0) + 28.0).ceil();
        let del_h = (t * 0.8).floor();
        match &selected {
            Some(ch) => {
                let name = glass::fit_bold(ui, &ch.name, w - del_w - 8.0, glass::TITLE);
                glass::text_bold(ui, x, glass::baseline(ui, y, glass::TITLE), &name, glass::INK, glass::TITLE);
                y += glass::line(ui, glass::TITLE);
                let job = format!("{} · Base Lv {} · Job Lv {}", job_class_name(ch.class), ch.base_level, ch.job_level);
                let job = glass::fit(ui, &job, w, 1.0);
                glass::text(ui, x, glass::baseline(ui, y, 1.0), &job, glass::INK_SOFT, 1.0);
                y += lh + 2.0;
                let place = self.place(&ch.map);
                for line in glass::wrap(ui, &place, w, 1.0).into_iter().take(2) {
                    glass::text(ui, x, glass::baseline(ui, y, 1.0), &line, glass::INK, 1.0);
                    y += lh;
                }
                // ul (audit ap-a-09: an empty block above Delete / Start): the zeny with who and where, the HP, SP
                // and stats down on the buttons
                let zeny = format!("{} z", crate::helper::format::format_thousands(i64::from(ch.zeny)));
                glass::text(ui, x, glass::baseline(ui, y, 1.0), &zeny, glass::INK_SOFT, 1.0);
                y += lh;
                // fx3 (S6): the HP, SP and stats follow the place and zeny (they sat on the buttons with an empty
                // middle above them)
                y += 6.0;
                glass::rule(ui, x, y, w);
                y += 10.0;
                let label_w = glass::measure(ui, "SP", 1.0).max(glass::measure(ui, "HP", 1.0)) + 14.0;
                for (label, cur, max, top, bottom_c) in [
                    ("HP", ch.hp, ch.max_hp, glass::rgba(120, 214, 110, 1.0), glass::rgba(40, 160, 60, 1.0)),
                    ("SP", ch.sp, ch.max_sp, glass::rgba(110, 168, 246, 1.0), glass::rgba(46, 102, 212, 1.0)),
                ] {
                    if y + lh > bottom {
                        break;
                    }
                    let baseline = glass::baseline(ui, y, 1.0);
                    glass::text(ui, x, baseline, label, glass::INK_SOFT, 1.0);
                    // ta: grouped as the HUD and menu show them ("1,682", not "1682")
                    let numbers = format!("{} / {}", crate::helper::format::format_thousands(cur as i64), crate::helper::format::format_thousands(max as i64));
                    let nw = glass::measure(ui, &numbers, 1.0);
                    glass::text_right(ui, x + w, baseline, &numbers, glass::INK, 1.0);
                    let bar = Rect::new(x + label_w, (y + (lh - 9.0) / 2.0).floor(), (w - label_w - nw - 12.0).max(30.0), 9.0);
                    let ratio = if max > 0 { cur as f32 / max as f32 } else { 0.0 };
                    glass::bar(ui, bar, ratio, top, bottom_c);
                    y += lh + 6.0;
                }
                if y + 12.0 + 2.0 * (lh + 4.0) <= bottom {
                    y += 2.0;
                    glass::rule(ui, x, y, w);
                    y += 10.0;
                    let stats = [
                        ("STR", ch.str),
                        ("AGI", ch.agi),
                        ("VIT", ch.vit),
                        ("INT", ch.int),
                        ("DEX", ch.dex),
                        ("LUK", ch.luk),
                    ];
                    let cw = (w / 3.0).floor();
                    let vx = glass::measure(ui, "STR", 1.0).max(glass::measure(ui, "AGI", 1.0)) + 10.0;
                    for (i, (label, value)) in stats.iter().enumerate() {
                        let (row, col) = (i / 3, i % 3);
                        let sx = x + col as f32 * cw;
                        let baseline = glass::baseline(ui, y + row as f32 * (lh + 4.0), 1.0);
                        glass::text(ui, sx, baseline, label, glass::INK_SOFT, 1.0);
                        glass::text_bold(ui, sx + vx, baseline, &value.to_string(), glass::INK, 1.0);
                    }
                }
            }
            None => {
                glass::text_bold(ui, x, glass::baseline(ui, y, glass::TITLE), "Empty slot", glass::INK, glass::TITLE);
                // ul: the title says it once (it was repeated under it)
                y += glass::line(ui, glass::TITLE) + 2.0;
                // a large plus medallion in the room left
                let room = bottom - y - 12.0;
                let d = room.min(w * 0.5).min(150.0).floor();
                if d >= 60.0 {
                    let m = glass::centred(r.x + r.w / 2.0, y + 6.0 + room / 2.0, d, d);
                    glass::medallion(ui, m);
                    let (cx, cy) = (m.x + d / 2.0, m.y + d / 2.0);
                    let arm = (d * 0.2).floor();
                    let th = (d * 0.06).max(3.0).floor();
                    glass::push(ui, glass::rounded(glass::centred(cx, cy, 2.0 * arm, th), th / 2.0, glass::GOLD));
                    glass::push(ui, glass::rounded(glass::centred(cx, cy, th, 2.0 * arm), th / 2.0, glass::GOLD));
                }
            }
        }
        {
            let mut my = bottom + 4.0;
            for line in status {
                glass::text(ui, x, glass::baseline(ui, my, 1.0), &line, glass::WARN, 1.0);
                my += lh;
            }
        }
        match selected.map(|c| c.gid) {
            Some(gid) => {
                let delete = Rect::new(x + w - del_w, r.y + 12.0, del_w, del_h);
                if glass::button_scaled(ui, DEL_ID, delete, "Delete", glass::Kind::Secondary, !modal, 1.0) && !modal {
                    self.open_delete_dialog(gid, 0);
                    events.push(GameEvent::RequestDeleteCharacterReserve { gid });
                }
                let start = Rect::new(x, by, w, t);
                if glass::button(ui, OK_ID, start, "Start", glass::Kind::Primary) && !modal {
                    events.push(GameEvent::RequestSelectCharacter { slot: slot as u8 });
                }
            }
            None => {
                if glass::button(ui, MAKE_ID, Rect::new(x, by, w, t), "New character", glass::Kind::Primary) && !modal {
                    events.push(GameEvent::RequestCreateCharacter { slot: slot as u8 });
                }
            }
        }
    }

    /// The delete question as a small glass sheet over character select. fx3 (S2): single player: "Delete X?",
    /// what it is and that it cannot be undone, the name typed to confirm (or Delete held two seconds), a red
    /// Delete, Cancel first for a controller. A remote server: its birthdate (YYMMDD), as rAthena asks
    fn build_delete_glass(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let s = self.glass_sheet;
        let t = ui.touch_min().max(44.0).ceil();
        let local = self.single_player();
        let pad_mode = ui.ctx.pad_labels;
        let pad = 18.0;
        let lb = glass::line(ui, glass::BODY);
        let l1 = glass::line(ui, 1.0);
        let hint_h = if pad_mode { crate::glass_sheet::hint_row_h(ui) + 6.0 } else { 0.0 };
        let h = glass::header_height(ui) + pad + lb + 4.0 + 2.0 * l1 + 12.0 + t + 8.0 + l1 + 18.0 + t + hint_h + pad;
        let (r, body) = super::question_sheet(ui, s, 600.0, h, "Delete character");
        let (name, about) = self
            .delete_dialog
            .as_ref()
            .and_then(|d| self.characters.iter().find(|c| c.gid == d.gid))
            .map(|c| (c.name.clone(), format!("{}, Base Lv {}. This cannot be undone.", job_class_name(c.class), c.base_level)))
            .unwrap_or_default();
        let cx = r.x + r.w / 2.0;
        let (x, iw) = (r.x + pad, r.w - 2.0 * pad);
        let mut y = body.y + pad;
        let question = glass::fit_bold(ui, &format!("Delete {name}?"), iw, glass::BODY);
        let qw = glass::measure_bold(ui, &question, glass::BODY);
        glass::text_bold(ui, (cx - qw / 2.0).floor(), glass::baseline(ui, y, glass::BODY), &question, glass::INK, glass::BODY);
        y += lb + 4.0;
        let about = glass::fit(ui, &about, iw, 1.0);
        glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &about, glass::INK_SOFT, 1.0);
        y += l1;
        let ask = match (local, pad_mode) {
            (true, false) => "Type the name to confirm, or hold Delete.",
            (true, true) => "Type the name to confirm.",
            (false, _) => "This server asks for the account's birthdate (YYMMDD).",
        };
        let ask = glass::fit(ui, ask, iw, 1.0);
        glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &ask, glass::INK_SOFT, 1.0);
        y += l1 + 12.0;
        let now = ui.elapsed_secs;
        let (c, d) = (ui.ctx.key_enter, ui.ctx.key_escape);
        let (dx, dy) = (ui.ctx.key_right as i32 - ui.ctx.key_left as i32, ui.ctx.key_down as i32 - ui.ctx.key_up as i32);
        let dialog = self.delete_dialog.as_mut().unwrap();
        let fw = (iw * 0.7).max(240.0).min(iw).floor();
        let field = Rect::new((cx - fw / 2.0).floor(), y, fw, t);
        let input = if local { &mut dialog.name } else { &mut dialog.birthdate };
        glass::field(ui, DEL_INPUT_ID, field, input);
        let typing = ui.focused() == Some(DEL_INPUT_ID);
        if local && dialog.name.text.is_empty() && !typing {
            glass::text(ui, field.x + 14.0, glass::baseline_in(ui, field, glass::BODY), &name, glass::INK_FAINT, glass::BODY);
        }
        y += t + 8.0;
        if let Some(err) = &dialog.error {
            let err = glass::fit(ui, err, iw, 1.0);
            glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &err, glass::WARN, 1.0);
        }
        let gid = dialog.gid;
        let typed_ok = delete_name_matches(&dialog.name.text, &name);
        let by = r.y + r.h - pad - t - hint_h;
        let bw = ((iw - 14.0) / 2.0).floor();
        let cancel_r = Rect::new(x, by, bw, t);
        let delete_r = Rect::new(x + iw - bw, by, bw, t);
        let progress = dialog.hold_from.map_or(0.0, |from| ((now - from) / DELETE_HOLD_SECS).clamp(0.0, 1.0));
        let cancel = glass::button(ui, DEL_CANCEL_ID, cancel_r, "Cancel", glass::Kind::Secondary);
        let resp = super::danger_button(ui, DEL_CONFIRM_ID, delete_r, "Delete", progress);
        self.delete_rect = delete_r;
        let dialog = self.delete_dialog.as_mut().unwrap();
        // a controller: Up to the field, Down to the buttons, Left / Right between them; A takes the focus
        let mut pad_confirm = false;
        let mut pad_cancel = false;
        if pad_mode {
            if typing {
                if c {
                    ui.set_focus(CHAR_SELECT_WINDOW_ID);
                    dialog.focus = DeleteFocus::Delete;
                } else if d || dy != 0 {
                    ui.set_focus(CHAR_SELECT_WINDOW_ID);
                }
            } else {
                dialog.focus = match (dialog.focus, dx, dy) {
                    (_, _, -1) => DeleteFocus::Field,
                    (DeleteFocus::Field, _, 1) => DeleteFocus::Cancel,
                    (DeleteFocus::Cancel, 1, _) => DeleteFocus::Delete,
                    (DeleteFocus::Delete, -1, _) => DeleteFocus::Cancel,
                    (f, ..) => f,
                };
                if c {
                    match dialog.focus {
                        DeleteFocus::Field => ui.set_focus(DEL_INPUT_ID),
                        DeleteFocus::Cancel => pad_cancel = true,
                        DeleteFocus::Delete => pad_confirm = true,
                    }
                }
                pad_cancel |= d;
            }
            let ring = match dialog.focus {
                DeleteFocus::Field => field,
                DeleteFocus::Cancel => cancel_r,
                DeleteFocus::Delete => delete_r,
            };
            if !typing {
                glass::focus_outline(ui, ring);
            }
            use crate::pad_glyph::PadGlyph;
            let hints: [(&[PadGlyph], &str); 3] =
                [(&[PadGlyph::Dpad], "Choose"), (&[PadGlyph::A], "Select"), (&[PadGlyph::B], "Cancel")];
            let hr = Rect::new(x, by + t + 6.0, iw, crate::glass_sheet::hint_row_h(ui));
            crate::glass_sheet::hint_bar(ui, hr, &hints, 1);
        }
        // the hold: Delete pressed and kept down for two seconds deletes without the name typed
        let pressing = resp.hovered() && ui.ctx.mouse_down;
        let mut confirm = false;
        if local {
            if pressing {
                let from = *dialog.hold_from.get_or_insert(now);
                if now - from >= DELETE_HOLD_SECS {
                    confirm = true;
                }
            } else {
                dialog.hold_from = None;
            }
            let asked = resp.clicked() || pad_confirm || (!pad_mode && c);
            if asked && typed_ok {
                confirm = true;
            } else if asked && !confirm {
                dialog.error = Some(if pad_mode {
                    "Type the character's name to delete it.".to_string()
                } else {
                    "Type the character's name, or hold Delete.".to_string()
                });
            }
        } else {
            confirm = resp.clicked() || pad_confirm || (!pad_mode && c);
        }
        if confirm {
            dialog.hold_from = None;
            let birthdate = if local { LOCAL_BIRTHDATE.to_string() } else { dialog.birthdate.text.clone() };
            events.push(GameEvent::RequestDeleteCharacterConfirm { gid, birthdate });
        }
        if cancel || pad_cancel || (!pad_mode && d) {
            events.push(GameEvent::RequestDeleteCharacterCancel { gid });
            self.close_delete_dialog();
        }
    }

    /// fx3 (S1): "Quit game?" over character select in single player: Cancel (first) and Quit. Nothing else is
    /// behind this screen: kRO's Service Select and login are never shown
    fn build_quit_question(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        let t = ui.touch_min().max(44.0).ceil();
        let pad_mode = ui.ctx.pad_labels;
        let pad = 18.0;
        let lb = glass::line(ui, glass::BODY);
        let hint_h = if pad_mode { crate::glass_sheet::hint_row_h(ui) + 6.0 } else { 0.0 };
        let h = glass::header_height(ui) + pad + lb + 18.0 + t + hint_h + pad;
        let over = if self.glass_sheet.w > 0.0 {
            self.glass_sheet
        } else {
            Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height)
        };
        let (r, body) = super::question_sheet(ui, over, 520.0, h, "Quit game?");
        let cx = r.x + r.w / 2.0;
        let (x, iw) = (r.x + pad, r.w - 2.0 * pad);
        let line = glass::fit(ui, "Your characters are saved on this device.", iw, glass::BODY);
        glass::text_centered(ui, cx, glass::baseline(ui, body.y + pad, glass::BODY), &line, glass::INK_SOFT, glass::BODY);
        let by = r.y + r.h - pad - t - hint_h;
        let bw = ((iw - 14.0) / 2.0).floor();
        let cancel_r = Rect::new(x, by, bw, t);
        let quit_r = Rect::new(x + iw - bw, by, bw, t);
        let cancel = glass::button(ui, QUIT_CANCEL_ID, cancel_r, "Cancel", glass::Kind::Secondary);
        let quit = glass::button(ui, QUIT_OK_ID, quit_r, "Quit", glass::Kind::Primary);
        let mut focus = self.quit_question.unwrap_or(QuitFocus::Cancel);
        if ui.ctx.key_left {
            focus = QuitFocus::Cancel;
        }
        if ui.ctx.key_right {
            focus = QuitFocus::Quit;
        }
        if pad_mode {
            glass::focus_outline(ui, if focus == QuitFocus::Quit { quit_r } else { cancel_r });
            use crate::pad_glyph::PadGlyph;
            let hints: [(&[PadGlyph], &str); 3] =
                [(&[PadGlyph::Left, PadGlyph::Right], "Choose"), (&[PadGlyph::A], "Select"), (&[PadGlyph::B], "Cancel")];
            let hr = Rect::new(x, by + t + 6.0, iw, crate::glass_sheet::hint_row_h(ui));
            crate::glass_sheet::hint_bar(ui, hr, &hints, 1);
        }
        self.quit_question = Some(focus);
        let enter = ui.ctx.key_enter;
        if quit || (enter && focus == QuitFocus::Quit) {
            self.quit_question = None;
            events.push(GameEvent::QuitGame);
        } else if cancel || ui.ctx.key_escape || (enter && focus == QuitFocus::Cancel) {
            self.quit_question = None;
        }
    }
}

fn push_quad(ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32, texture: TextureRef) {
    let (v, i) = draw::quad_vertices(x, y, w, h, [1.0, 1.0, 1.0, 1.0]);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture,
    });
}

fn push_color_quad(ui: &mut UiFrame, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
    let (v, i) = draw::quad_vertices(x, y, w, h, color);
    ui.draw_calls.push(DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: TextureRef::White,
    });
}

fn push_border(ui: &mut UiFrame, rect: Rect, color: [f32; 4]) {
    let b = 1.0;
    for (bx, by, bw, bh) in [
        (rect.x, rect.y, rect.w, b),
        (rect.x, rect.y + rect.h - b, rect.w, b),
        (rect.x, rect.y, b, rect.h),
        (rect.x + rect.w - b, rect.y, b, rect.h),
    ] {
        push_color_quad(ui, bx, by, bw, bh, color);
    }
}

impl Window for CharSelectWindow {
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
        vec![
            WIN_TEXTURE,
            BOX_TEXTURE,
            ARROW_L_TEXTURE,
            ARROW_R_TEXTURE,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
            MAKE_BTN.normal,
            MAKE_BTN.hover,
            MAKE_BTN.pressed,
            DEL_BTN.normal,
            DEL_BTN.hover,
            DEL_BTN.pressed,
            TITLEBAR_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn character(slot: i8, name: &str) -> CharacterInfo {
        CharacterInfo {
            gid: slot as u32 + 1,
            name: name.into(),
            class: 7,
            base_level: 50,
            base_exp: 12345,
            job_level: 42,
            map: "prontera".into(),
            slot,
            head: 1,
            hair_color: 0,
            cloth_color: 0,
            weapon: 2,
            head_top: 0,
            head_mid: 0,
            head_bottom: 0,
            shield: 0,
            robe: 0,
            sex: 1,
            hp: 3000,
            max_hp: 3500,
            sp: 100,
            max_sp: 150,
            str: 50,
            agi: 30,
            vit: 40,
            int: 10,
            dex: 20,
            luk: 10,
            effect_state: 0,
            zeny: 0,
        }
    }

    /// rs: Tab (a controller's Y) and the header's button ask for Play online; the title names a remote server
    #[test]
    fn tab_asks_for_play_online_only_where_it_is_offered() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_tab = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui);
        assert!(!win.take_online(), "no entry: Tab does nothing");
        win.online_entry = true;
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_tab = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.is_empty(), "{events:?}");
        assert!(win.take_online());
        assert!(!win.take_online(), "taken once");
        assert_eq!(win.online_label(), "Play online");
        win.online = Some("Home".into());
        assert_eq!(win.online_label(), "Single player");
    }

    #[test]
    fn glass_sheet_places_sprites_in_cards_and_keeps_keys() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight"), character(2, "Hunter")]);
        win.glass = true;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestSelectCharacter { slot: 0 })));
        let views = win.visible_slot_views();
        assert_eq!(views.len(), 2);
        assert!(views.iter().all(|v| v.scale >= 1.0 && v.anchor[0] > 0.0 && v.anchor[1] < 603.0));
        assert!(views[0].anchor[0] < views[1].anchor[0]);
    }

    #[test]
    fn glass_delete_question_escape_cancels() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestDeleteCharacterCancel { gid: g } if *g == gid)));
        assert!(win.delete_dialog.is_none());
    }

    #[test]
    fn arrow_keys_move_selection_across_slots() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight"), character(2, "Hunter")]);
        let mut state = StateCache::new();
        assert_eq!(win.selected_slot(), 0);

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_right = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui);
        assert_eq!(win.selected_slot(), 1);
    }

    #[test]
    fn enter_on_occupied_slot_selects_that_slot() {
        let mut win = CharSelectWindow::new(vec![character(2, "Hunter")]);
        let mut state = StateCache::new();
        assert_eq!(win.selected_slot(), 2);

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestSelectCharacter { slot: 2 }))
        );
    }

    #[test]
    fn enter_on_empty_slot_requests_create() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        let mut state = StateCache::new();
        win.move_selection(1); // slot 1 is empty
        assert_eq!(win.selected_slot(), 1);

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestCreateCharacter { slot: 1 }))
        );
    }

    #[test]
    fn double_click_on_occupied_slot_selects_it() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight"), character(1, "Wizard")]);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui);
        }
        let (ox, oy) = win.win_origin;
        ctx.mouse_x = ox + SLOT_LEFTS[1] + SLOT_W / 2.0;
        ctx.mouse_y = oy + SLOT_TOP + SLOT_H / 2.0;
        ctx.mouse_double_clicked = true;

        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestSelectCharacter { slot: 1 }))
        );
    }

    /// ca: the glass character select with a controller in hand: B (Escape) does not log out to the server list
    #[test]
    fn a_controllers_b_stays_on_the_glass_character_select() {
        // the glass sheet (iOS, the Mac's and the Deck's default) and kRO's window (NOSTALRE_HANDHELD=0)
        for glass in [true, false] {
            let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
            win.glass = glass;
            let mut state = StateCache::new();
            let mut ctx = UiContext::new(1280.0, 720.0);
            ctx.key_escape = true;
            ctx.pad_labels = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            let events = win.build(&mut ui);
            assert!(!events.iter().any(|e| matches!(e, GameEvent::BackToServerSelect)), "glass {glass}: {events:?}");
        }
    }

    /// fx3 (S1): on a remote server Escape (the ✕) goes back to the Connect screen (rs)
    #[test]
    fn escape_on_a_remote_server_returns_to_connect() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.online = Some("Home".into());
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::BackToServerSelect))
        );
    }

    /// fx3 (S1): in single player the ✕ (Escape, B) never leads to kRO's Service Select: it asks "Quit game?",
    /// Cancel first; Cancel closes the question, Quit sends QuitGame
    #[test]
    fn single_players_close_asks_quit_game() {
        for (glass, pad) in [(true, false), (true, true), (false, false)] {
            let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
            win.glass = glass;
            let mut state = StateCache::new();
            let mut frame = |win: &mut CharSelectWindow, keys: &dyn Fn(&mut UiContext)| {
                let mut ctx = UiContext::new(1311.0, 603.0);
                ctx.pad_labels = pad;
                keys(&mut ctx);
                let mut ui = test_frame(&mut ctx, &mut state);
                win.build(&mut ui)
            };
            let events = frame(&mut win, &|c| c.key_escape = true);
            assert!(events.is_empty(), "{events:?}");
            assert!(win.quit_question_open());
            // Enter on the first focus (Cancel) keeps playing; Enter does not start the character meanwhile
            let events = frame(&mut win, &|c| c.key_enter = true);
            assert!(events.is_empty(), "{events:?}");
            assert!(!win.quit_question_open());
            frame(&mut win, &|c| c.key_escape = true);
            frame(&mut win, &|c| c.key_right = true);
            let events = frame(&mut win, &|c| c.key_enter = true);
            assert!(events.iter().any(|e| matches!(e, GameEvent::QuitGame)), "glass {glass} pad {pad}: {events:?}");
            assert!(!events.iter().any(|e| matches!(e, GameEvent::BackToServerSelect)));
        }
    }

    /// fx3 (S1): where the app cannot be ended there is no ✕ and Escape does nothing (no stranding screen)
    #[test]
    fn no_way_to_quit_no_close() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        win.can_quit = false;
        assert!(!win.has_close());
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.is_empty() && !win.quit_question_open());
        win.online = Some("Home".into());
        assert!(win.has_close(), "a remote server's ✕ is the Connect screen");
    }

    /// fx3 (S2): the typed name confirms (case and spaces aside); an empty or other name does not
    #[test]
    fn the_typed_name_confirms_a_delete() {
        assert!(delete_name_matches("Uprighty", "Uprighty"));
        assert!(delete_name_matches(" uprighty ", "Uprighty"));
        assert!(!delete_name_matches("", "Uprighty"));
        assert!(!delete_name_matches("Uprigh", "Uprighty"));
    }

    /// fx3 (S2): single player: Enter without the name deletes nothing (a hint says why); with the name it sends
    /// the local account's birthdate the server compares, never asked of the player
    #[test]
    fn single_player_delete_needs_the_name() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.is_empty(), "{events:?}");
        assert!(win.delete_dialog.as_ref().unwrap().error.is_some());
        win.delete_dialog.as_mut().unwrap().name.text = "knight".into();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestDeleteCharacterConfirm { gid: g, birthdate } if *g == gid && birthdate == LOCAL_BIRTHDATE
        )), "{events:?}");
    }

    /// fx3 (S2): Delete held two seconds deletes without the name; let go early, nothing
    #[test]
    fn holding_delete_two_seconds_deletes() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();
        // a first frame to lay the question out and find Delete
        let mut ctx = UiContext::new(1311.0, 603.0);
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            win.build(&mut ui);
        }
        let r = win.delete_rect;
        let hit = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
        let (mx, my) = hit.expect("the Delete button");
        let mut held = |win: &mut CharSelectWindow, t: f32, down: bool| {
            let mut ctx = UiContext::new(1311.0, 603.0);
            ctx.mouse_x = mx;
            ctx.mouse_y = my;
            ctx.mouse_down = down;
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.elapsed_secs = t;
            win.build(&mut ui)
        };
        assert!(held(&mut win, 10.0, true).is_empty());
        assert!(held(&mut win, 11.0, true).is_empty());
        assert!(held(&mut win, 11.5, false).is_empty(), "let go early");
        assert!(held(&mut win, 12.0, true).is_empty());
        let events = held(&mut win, 14.1, true);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestDeleteCharacterConfirm { .. })), "{events:?}");
    }

    /// fx3 (S5): a controller's X (Delete) on a character asks to delete it
    #[test]
    fn delete_key_opens_the_question() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        win.glass = true;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.pad_labels = true;
        ctx.key_delete = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestDeleteCharacterReserve { .. })));
        assert!(win.delete_dialog.is_some());
        assert_eq!(win.delete_dialog.as_ref().unwrap().focus, DeleteFocus::Cancel, "Cancel first");
    }

    /// fx3 (S4): the cabin is "Ship cabin", not the table's "Intro"
    #[test]
    fn the_cabin_has_a_players_name() {
        let mut win = CharSelectWindow::new(vec![]);
        win.place_names.insert("iz_int".into(), "Intro".into());
        assert_eq!(win.place("iz_int"), "Ship cabin");
        assert_eq!(win.place("prontera"), "Prontera");
    }

    #[test]
    fn preselect_slot_restores_page_and_column() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        assert_eq!(win.selected_slot(), 0);

        win.preselect_slot(Some(7)); // page 2, column 1
        assert_eq!(win.page, 2);
        assert_eq!(win.selected_col, 1);
        assert_eq!(win.selected_slot(), 7);

        win.preselect_slot(Some(99)); // out of range: ignored
        assert_eq!(win.selected_slot(), 7);
    }

    #[test]
    fn open_delete_dialog_confirms_and_blocks_selection() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();

        win.delete_dialog.as_mut().unwrap().name.text = "Knight".into();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestDeleteCharacterConfirm { gid: g, .. } if *g == gid
        )));
        // While the dialog is open, Enter must not also fire a character selection.
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestSelectCharacter { .. }))
        );
    }

    #[test]
    fn delete_dialog_sprites_insert_before_dialog_draw_calls() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui);

        let insert = win.sprite_insert_index().expect("index recorded");
        assert!(insert < ui.draw_calls.len());
    }

    #[test]
    fn delete_dialog_escape_cancels_without_leaving_screen() {
        let mut win = CharSelectWindow::new(vec![character(0, "Knight")]);
        let gid = win.characters[0].gid;
        win.open_delete_dialog(gid, 0);
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestDeleteCharacterCancel { gid: g } if *g == gid
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, GameEvent::BackToServerSelect))
        );
    }
}
