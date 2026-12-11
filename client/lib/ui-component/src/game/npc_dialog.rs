use super::input_dialog::{InputDialog, InputDialogConfig, InputDialogLayout, InputDialogResult};
use crate::helper::dialog_container::DialogContainer;
use crate::helper::scrollbar::{self, ScrollbarIds};
use crate::helper::window_chrome::draw_textured_quad;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::data_table::DataTable;
use nostalre_game::event::GameEvent;
use nostalre_game::npc_dialog::{NpcDialogData, NpcDialogState};
use nostalre_game::npc_text::{self, NpcLink, NpcTextPart};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;
use nostalre_ui::rich_text::{self, RichLayout, RichSpan, RunKind};
use nostalre_ui::text_input::TextInput;

const OVERLAY_ID: WidgetId = WidgetId(600);
pub const NPC_DIALOG_WINDOW_ID: WidgetId = WidgetId(610);
pub const NPC_MENU_WINDOW_ID: WidgetId = WidgetId(611);
pub const NPC_DEAL_WINDOW_ID: WidgetId = WidgetId(612);
const NEXT_BTN_ID: WidgetId = WidgetId(601);
const CLOSE_BTN_ID: WidgetId = WidgetId(602);
const INPUT_ID: WidgetId = WidgetId(603);
/// The number popup's window (an InputDialog's window is its base id + 3)
pub const NPC_NUMBER_WIN_ID: WidgetId = WidgetId(INPUT_ID.0 + 3);
const OK_BTN_ID: WidgetId = WidgetId(604);
const CANCEL_BTN_ID: WidgetId = WidgetId(605);
const MENU_OK_BTN_ID: WidgetId = WidgetId(606);
const BUY_BTN_ID: WidgetId = WidgetId(607);
const SELL_BTN_ID: WidgetId = WidgetId(608);
const DEAL_CANCEL_BTN_ID: WidgetId = WidgetId(609);
const MENU_BASE_ID: u32 = 620;
/// d47: rows from the 21st on: 620 + 20 is the scroll arrows' id (640, 641, the thumb 642), then the text links'
/// (650-699) and other windows' (700 on), so a long menu's rows shared ids with them (a tap on one row picked
/// another, the arrows picked rows). The first 20 keep 620 on (scripts tap them by id).
const MENU_LONG_BASE_ID: u32 = 7300;

fn menu_row_id(idx: usize) -> WidgetId {
    if idx < 20 {
        WidgetId(MENU_BASE_ID + idx as u32)
    } else {
        WidgetId(MENU_LONG_BASE_ID + idx as u32)
    }
}
/// mD: a long menu's tabs ("#tab#" rows: the warper's Towns, Fields, ...), its A-Z strip
const MENU_TAB_BASE: u32 = 7560;
/// fx3 (rv3 W7): a shown row's favourite star (7576 + its place on screen, at most 24 shown)
const MENU_STAR_BASE: u32 = 7576;
const MENU_LETTERS_ID: WidgetId = WidgetId(7575);
/// mD: the A-Z strip's width
const TOUCH_LETTERS_W: f32 = 30.0;
const SCROLL_UP_ID: WidgetId = WidgetId(640);
const SCROLL_DOWN_ID: WidgetId = WidgetId(641);
const SCROLL_THUMB_ID: WidgetId = WidgetId(642);
/// A link in the say window's text; links past the module's last id share it (`interact` keeps no state by id)
const LINK_BASE_ID: u32 = 650;
const LAST_LINK_ID: u32 = 699;
/// iOS: the round ✕ where the server lets the player leave: the closing page (as Close), the menu (as its
/// Cancel), the deal popup (as its Cancel)
const CLOSE_X_ID: WidgetId = WidgetId(613);
const MENU_CLOSE_X_ID: WidgetId = WidgetId(614);
const DEAL_CLOSE_X_ID: WidgetId = WidgetId(615);

// iOS (the glass look, `glass`): the dialog docked at the screen's bottom between the HUD's stick and its buttons
/// The narrowest the dock may be; narrower, the dialog is centred over the HUD
const TOUCH_MIN_W: f32 = 420.0;
const TOUCH_MAX_W: f32 = 760.0;
/// Room left under the dialog: the HUD's experience bars
const TOUCH_BOTTOM: f32 = 36.0;
const TOUCH_PAD: f32 = 18.0;
const TOUCH_GAP: f32 = 10.0;
const TOUCH_ROW_GAP: f32 = 6.0;
/// pB: a menu longer than this has compact rows and more of them
const TOUCH_LONG_MENU: usize = 6;
/// pB: a long menu's column is at least this wide (two side by side where they fit)
const TOUCH_COLUMN_MIN_W: f32 = 200.0;
/// pB: a long menu's panel width at most (fx2, rv2 F4: 660 -> 820: seven tabs at body size, two wide columns)
const TOUCH_LONG_W: f32 = 820.0;
/// wz: a long menu (the warper's places) at most this share of the screen's height (playtest: "massive"); fx2 (rv2 F4:
/// "the list is a one-row window"): 0.68 -> 0.8, room for six rows a column under the tabs
const TOUCH_LONG_H: f32 = 0.8;
/// fx2 (rv2 F3): the rows a menu shows before it scrolls (its text gives way first): landscape, upright
const TOUCH_MENU_ROWS: (usize, usize) = (7, 8);
/// fx2 (rv2 F3): the A-Z strip only for a menu this long or longer (a Kafra's six choices need none)
const LETTERS_MIN: usize = 12;
/// fx2 (rv2 F3): on touch a tap on a choice answers it (no OK) in a menu without tabs up to this long; a longer one
/// (a list to browse) keeps pick + OK
const ONE_TAP_MAX: usize = 12;
/// fx2 (rv2 F57): upright, a menu taller than the game's part may grow down over the deck to this share of the
/// whole screen (its card, quick row and first hotbar row; the stick and the attack button stay clear)
const UPRIGHT_FLOOR: f32 = 0.68;
/// An item icon in NPC text, at the reading text's size
const TOUCH_ICON: f32 = 30.0;
/// The share of the screen's height left above the on-screen keyboard (landscape)
const TOUCH_ABOVE_KEYBOARD: f32 = 0.45;

const DIALOG_W: f32 = 280.0;
const DIALOG_H: f32 = 180.0;
const DIALOG_DEFAULT_X: f32 = 200.0;
const DIALOG_DEFAULT_Y: f32 = 100.0;
const MENU_W: f32 = 280.0;
const MENU_H: f32 = 120.0;
const MENU_DEFAULT_X: f32 = 200.0;
const MENU_DEFAULT_Y: f32 = 300.0;
const PADDING: f32 = 8.0;
const TEXT_LINE_HEIGHT: f32 = 16.0;
const MENU_ITEM_HEIGHT: f32 = 20.0;
const MENU_VISIBLE_ROWS: usize = 4;
const FALLBACK_BTN_W: f32 = 42.0;
const FALLBACK_BTN_H: f32 = 20.0;
/// A link in NPC text as the 2025 rig draws it (2026-10-19): #4A94F7, underlined 3 pixels under the text
/// fx1 (rv1 H1): the glass palette's navy link (still blue and underlined), not raw hyperlink blue on the cream sheet
const LINK_COLOR: [f32; 4] = [38.0 / 255.0, 84.0 / 255.0, 170.0 / 255.0, 1.0];
const UNDERLINE_DROP: f32 = 3.0;
/// An item icon in NPC text (`^i[id]`) at its own size, its line as tall (the 2025 rig)
const TEXT_ICON: f32 = 24.0;

const NEXT_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_NEXT,
    hover: nostalre_resources::ui::BTN_NEXT_A,
    pressed: nostalre_resources::ui::BTN_NEXT_B,
};

const CLOSE_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CLOSE,
    hover: nostalre_resources::ui::BTN_CLOSE_A,
    pressed: nostalre_resources::ui::BTN_CLOSE_B,
};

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

const BUY_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_BUY,
    hover: nostalre_resources::ui::BTN_BUY_A,
    pressed: nostalre_resources::ui::BTN_BUY_B,
};

const SELL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_SELL,
    hover: nostalre_resources::ui::BTN_SELL_A,
    pressed: nostalre_resources::ui::BTN_SELL_B,
};

const WIN_TEXTURE: &str = nostalre_resources::ui::WIN_MSGBOX;
const BTN_BOTTOM: f32 = 4.0;
const BTN_FIRST_RIGHT: f32 = 5.0;
const BTN_SPACING: f32 = 3.0;

fn cancel_drag_on_press(ui: &mut UiFrame, window: WidgetId, rects: &[Rect]) {
    if !ui.ctx.mouse_clicked {
        return;
    }
    let (mx, my) = (ui.ctx.mouse_x, ui.ctx.mouse_y);
    if rects.iter().any(|r| r.contains(mx, my)) {
        ui.cancel_window_drag(window);
    }
}

pub struct NpcDialog {
    pub has_grf_textures: bool,
    pub dialog: NpcDialogData,
    pub string_input: TextInput,
    number_input_dialog: Option<InputDialog>,
    btn_size: (f32, f32),
    container: DialogContainer,
    win_size: (f32, f32),
    say_text: SayText,
    /// The deal popup's button the keys picked, as they stand: 0 Buy, 1 Sell, 2 Cancel
    deal_choice: usize,
    /// iOS: the screen's span (left, right) between the HUD's touch controls the dialog docks in
    pub dock: Option<(f32, f32)>,
    /// iOS: the screen's span (left, right) between the HUD's status card and its map, where a prompt rises
    /// above the on-screen keyboard
    pub dock_top: Option<(f32, f32)>,
    /// iOS: the NPC's name (its text's first line, "[Name]") for its name tab, kept while the same NPC talks
    touch_name: Option<(u32, String)>,
    /// pB: the menu rows the last frame showed (a page for LT / RT, PageUp / PageDown)
    menu_page_rows: usize,
    /// pB: the keys moved the menu's pick this frame: the list scrolls to keep it in sight
    menu_follow: bool,
    /// pB: the rows of a two-column menu (Left / Right move a column), 0 in one column
    menu_col_rows: usize,
    /// fx2 (rv2 F3): this frame's short menu is in two columns (landscape, too many rows for the height)
    short_two_cols: bool,
    /// fx2 (rv2 F57): upright, the whole screen's height (the windows' screen is the game's part above the deck);
    /// None in landscape
    pub upright_full_h: Option<f32>,
}

/// The say window's text laid out, kept while its text, width and font stay
#[derive(Default)]
struct SayText {
    text: String,
    width: f32,
    line_height: f32,
    layout: RichLayout,
    links: Vec<NpcLink>,
    /// An item icon's texture, by link
    icons: Vec<Option<String>>,
    /// The text's size: 1 the kRO dialog's font, otherwise the HUD-size glyphs scaled (iOS)
    scale: f32,
}

impl SayText {
    fn update(&mut self, text: &str, width: f32, color: [f32; 4], ui: &UiFrame, data: &DataTable, scale: f32) {
        let line_height = ui.atlas.line_height;
        if self.text == text && self.width == width && self.line_height == line_height && self.scale == scale {
            return;
        }
        self.links.clear();
        self.icons.clear();
        let parts = npc_text::parse(text);
        let spans: Vec<RichSpan> = parts
            .iter()
            .map(|part| match part {
                NpcTextPart::Text(text) => RichSpan::Text(text),
                NpcTextPart::Link { label, link } => {
                    self.links.push(link.clone());
                    self.icons.push(None);
                    RichSpan::Link {
                        label,
                        link: self.links.len() - 1,
                    }
                }
                NpcTextPart::ItemIcon(id) => {
                    self.links.push(NpcLink::Item(*id));
                    self.icons.push(data.item_icon_path(*id));
                    RichSpan::Image {
                        link: self.links.len() - 1,
                    }
                }
                NpcTextPart::Bold(bold) => RichSpan::Bold(*bold),
            })
            .collect();
        self.layout = if scale == 1.0 {
            rich_text::layout(&spans, width, |t| ui.atlas.measure_text(t), TEXT_ICON, color)
        } else {
            rich_text::layout(
                &spans,
                width,
                |t| ui.atlas.measure_text(&crate::glass::hud_glyphs(t)) * scale,
                TOUCH_ICON,
                color,
            )
        };
        self.text = text.to_string();
        self.width = width;
        self.line_height = line_height;
        self.scale = scale;
    }

    /// iOS: the text in the HUD-size glyphs at its scale from `top`, lines `line_h` high, the part `skip` high
    /// above left out and no more than `room` high shown; colours, links and icons as [`SayText::draw`]
    fn draw_touch(
        &self,
        ui: &mut UiFrame,
        data: &DataTable,
        x: f32,
        top: f32,
        line_h: f32,
        (skip, room): (f32, f32),
    ) -> Option<GameEvent> {
        use crate::glass;
        let scale = self.scale;
        let mut opened = None;
        let mut icons = Vec::new();
        for run in &self.layout.runs {
            let at = self.layout.line_top(run.line, line_h, TOUCH_ICON) - skip;
            let image_line = self.layout.image_lines.contains(&run.line);
            let tall = if image_line { line_h.max(TOUCH_ICON) } else { line_h };
            if at < -0.5 || at + tall > room + 0.5 {
                continue;
            }
            let taller = (tall - line_h).max(0.0);
            let line_top = top + at + taller;
            let baseline = glass::baseline(ui, line_top, scale);
            let run_x = x + run.x;
            let link = match run.kind {
                RunKind::Text => {
                    let mut cx = run_x;
                    for span in draw::parse_color_codes(&run.text, run.color) {
                        let g = glass::hud_glyphs(span.text);
                        glass::glyphs(ui, cx, baseline, &g, span.color, scale);
                        cx += ui.atlas.measure_text(&g) * scale;
                    }
                    continue;
                }
                RunKind::Link(link) | RunKind::Image(link) => link,
            };
            let id = (LINK_BASE_ID as usize + link).min(LAST_LINK_ID as usize) as u32;
            let response = ui.interact(WidgetId(id), Rect::new(run_x, top + at, run.width, tall));
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            if let RunKind::Image(_) = run.kind {
                if let Some(path) = &self.icons[link] {
                    icons.push((run_x, top + at, path));
                }
            } else {
                glass::glyphs(ui, run_x, baseline, &glass::hud_glyphs(&run.text), LINK_COLOR, scale);
                glass::fill(ui, Rect::new(run_x, baseline + UNDERLINE_DROP, run.width, 1.5), LINK_COLOR);
            }
            if response.clicked() {
                opened = link_event(&self.links[link], data);
            }
        }
        for (x, y, path) in icons {
            draw_textured_quad(ui, x, y, TOUCH_ICON, TOUCH_ICON, path.clone());
        }
        opened
    }

    /// The text's height
    fn height(&self) -> f32 {
        self.layout.height(TEXT_LINE_HEIGHT, TEXT_ICON)
    }

    /// Draws the text from `top`, then the underlines, then the icons: the renderer merges neighbouring draws of
    /// one texture, so the text stays one draw however many links it has. A line holding an icon is the icon's
    /// height, its text at the bottom. A click on a link gives what it opens.
    fn draw(&self, ui: &mut UiFrame, data: &DataTable, x: f32, top: f32) -> Option<GameEvent> {
        let mut opened = None;
        let mut underlines = Vec::new();
        let mut icons = Vec::new();
        for run in &self.layout.runs {
            let run_x = x + run.x;
            let line_top = top + self.layout.line_top(run.line, TEXT_LINE_HEIGHT, TEXT_ICON);
            let taller = if self.layout.image_lines.contains(&run.line) {
                TEXT_ICON - TEXT_LINE_HEIGHT
            } else {
                0.0
            };
            let run_baseline = line_top + taller + ui.atlas.line_height;
            let top = line_top + taller;
            let link = match run.kind {
                RunKind::Text => {
                    ui.colored_text(run_x, run_baseline, &run.text, run.color);
                    continue;
                }
                RunKind::Link(link) | RunKind::Image(link) => link,
            };
            let id = (LINK_BASE_ID as usize + link).min(LAST_LINK_ID as usize) as u32;
            let rect = Rect::new(run_x, top, run.width, TEXT_LINE_HEIGHT);
            let response = ui.interact(WidgetId(id), rect);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            if let RunKind::Image(_) = run.kind {
                if let Some(path) = &self.icons[link] {
                    icons.push((run_x, line_top, path));
                }
            } else {
                ui.colored_text(run_x, run_baseline, &run.text, LINK_COLOR);
                let (v, i) = draw::quad_vertices(
                    run_x,
                    run_baseline + UNDERLINE_DROP,
                    run.width,
                    1.0,
                    LINK_COLOR,
                );
                underlines.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }
            if response.clicked() {
                opened = link_event(&self.links[link], data);
            }
        }
        ui.draw_calls.extend(underlines);
        for (x, y, path) in icons {
            draw_textured_quad(ui, x, y, TEXT_ICON, TEXT_ICON, path.clone());
        }
        opened
    }
}

/// What a click on a link opens: an item's description, navigation as the server's guide (0x08e2) gives it, or
/// nothing yet (a web page, a tip box, a quest)
fn link_event(link: &NpcLink, data: &DataTable) -> Option<GameEvent> {
    match link {
        NpcLink::Item(id) => Some(GameEvent::ShowItemInfoDirect {
            item: Box::new(npc_text::linked_item(*id, data)),
        }),
        NpcLink::Navigation(navigation) => Some(GameEvent::NavigationGuide {
            navigation: navigation.clone(),
        }),
        NpcLink::Inert => None,
    }
}

impl Default for NpcDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl NpcDialog {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            dialog: NpcDialogData::new(),
            string_input: TextInput::new(70, false),
            number_input_dialog: None,
            btn_size: (FALLBACK_BTN_W, FALLBACK_BTN_H),
            container: DialogContainer::new(),
            win_size: (280.0, 120.0),
            say_text: SayText::default(),
            deal_choice: 0,
            dock: None,
            dock_top: None,
            touch_name: None,
            menu_page_rows: MENU_VISIBLE_ROWS,
            menu_follow: false,
            menu_col_rows: 0,
            short_two_cols: false,
            upright_full_h: None,
        }
    }

    /// pW: a map change closes every NPC window, as kRO's client does when a map loads: the say window, its menu,
    /// Next / Close, the number and text inputs and the deal popup, with their state. Nothing is sent: the map
    /// server drops the script on the map-loaded ack (clif_parse_LoadEndAck: "abort currently running script").
    pub fn close_on_map_change(&mut self) {
        self.dialog.close();
        self.number_input_dialog = None;
        self.string_input.text.clear();
        self.string_input.cursor_pos = 0;
        self.touch_name = None;
        self.deal_choice = 0;
        self.menu_follow = false;
    }
}

impl Window for NpcDialog {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }

    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(NEXT_BTN.normal) {
            self.btn_size = (w as f32, h as f32);
        }
        self.container.set_texture_sizes(size_fn);
        if let Some((w, h)) = size_fn(WIN_TEXTURE) {
            self.win_size = (w as f32, h as f32);
        }
    }

    fn window_size(&self) -> (f32, f32) {
        (DIALOG_W, DIALOG_H)
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = DialogContainer::grf_texture_paths();
        paths.extend_from_slice(&[
            WIN_TEXTURE,
            NEXT_BTN.normal,
            NEXT_BTN.hover,
            NEXT_BTN.pressed,
            CLOSE_BTN.normal,
            CLOSE_BTN.hover,
            CLOSE_BTN.pressed,
            OK_BTN.normal,
            OK_BTN.hover,
            OK_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
            BUY_BTN.normal,
            BUY_BTN.hover,
            BUY_BTN.pressed,
            SELL_BTN.normal,
            SELL_BTN.hover,
            SELL_BTN.pressed,
        ]);
        paths.extend_from_slice(&scrollbar::grf_texture_paths());
        paths
    }
}

impl InGameWindow for NpcDialog {
    fn owns_keyboard(&self, _ctx: &BuildCtx) -> bool {
        self.dialog.is_open()
    }

    /// An open dialog always claims Escape, even in the states that do nothing
    /// with it: the server holds the character until it gets a reply, so the key
    /// must not reach a window behind it.
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.dialog.is_open()
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let npc_id = self.dialog.npc_id;
        if self.dialog.close_button {
            self.dialog.close();
            return vec![GameEvent::RequestNpcClose { npc_id }];
        }
        match self.dialog.state {
            NpcDialogState::WaitingForMenu => {
                // wg: a submenu's Back row (the warper's dungeon floors): B / Escape go up a level
                if let Some(choice) = self.dialog.back_choice() {
                    self.dialog.close_menu();
                    return vec![GameEvent::RequestNpcMenuSelect { npc_id, choice }];
                }
                let choice = self.dialog.cancel_choice();
                self.dialog.close();
                vec![GameEvent::RequestNpcMenuSelect { npc_id, choice }]
            }
            NpcDialogState::WaitingForDealType => {
                self.dialog.close();
                Vec::new()
            }
            // d57: a page with only Next (the Mercenary Recruiter's first): its Next, then the menu after it is
            // cancelled as it comes (npc_dialog::leave)
            _ => {
                if self.dialog.leave() {
                    vec![GameEvent::RequestNpcNext { npc_id }]
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let _character = &mut *ctx.character;
        let _data = ctx.data;
        if !self.dialog.is_open() {
            return Vec::new();
        }

        self.dialog.restore_unanswered_next(std::time::Instant::now());
        // d57: a dialog being left answers the server's next step itself, and shows nothing meanwhile
        let leaving_npc = self.dialog.npc_id;
        match self.dialog.leave_reply() {
            Some(nostalre_game::npc_dialog::LeaveReply::CancelMenu) => {
                return vec![GameEvent::RequestNpcMenuSelect { npc_id: leaving_npc, choice: 255 }];
            }
            Some(nostalre_game::npc_dialog::LeaveReply::Close) => {
                return vec![GameEvent::RequestNpcClose { npc_id: leaving_npc }];
            }
            None if self.dialog.is_leaving() => return Vec::new(),
            None => {}
        }
        let mut events = Vec::new();
        let state = self.dialog.state;

        let menu_up = state == NpcDialogState::WaitingForMenu;

        if ui.ctx.key_enter && !menu_up && self.dialog.next_button {
            events.push(GameEvent::RequestNpcNext {
                npc_id: self.dialog.npc_id,
            });
            self.dialog.advance_next();
            return events;
        }
        if ui.ctx.key_enter && !menu_up && self.dialog.close_button {
            events.push(GameEvent::RequestNpcClose {
                npc_id: self.dialog.npc_id,
            });
            self.dialog.close();
            return events;
        }

        match state {
            NpcDialogState::WaitingForMenu => {
                let total_items = self.dialog.menu_items.len();
                if ui.ctx.key_up && self.dialog.selected_menu_index > 0 {
                    self.dialog.selected_menu_index -= 1;
                }
                if ui.ctx.key_down && self.dialog.selected_menu_index + 1 < total_items {
                    self.dialog.selected_menu_index += 1;
                }
                // mD: a tab to the left or right ([ / ], a controller's LB / RB; Tab the next)
                if let Some(reply) = self.tab_step(ui) {
                    events.push(GameEvent::RequestNpcMenuSelect { npc_id: self.dialog.npc_id, choice: reply });
                    self.dialog.close_menu();
                    return events;
                }
                // pB: a page at a time (a controller's LT / RT, PageUp / PageDown), a letter to the next choice
                // starting with it (a keyboard, while no field takes the keys)
                let jumped = self.menu_jump(ui);
                self.menu_follow = ui.ctx.key_up || ui.ctx.key_down || jumped;
                if ui.ctx.key_up || ui.ctx.key_down || jumped {
                    let offset = &mut self.dialog.menu_scroll_offset;
                    if *offset > self.dialog.selected_menu_index {
                        *offset = self.dialog.selected_menu_index;
                    } else if self.dialog.selected_menu_index >= *offset + MENU_VISIBLE_ROWS
                        && total_items > MENU_VISIBLE_ROWS
                    {
                        *offset = self.dialog.selected_menu_index + 1 - MENU_VISIBLE_ROWS;
                    }
                    let max_offset = total_items.saturating_sub(MENU_VISIBLE_ROWS);
                    *offset = (*offset).min(max_offset);
                }
                if ui.ctx.key_enter {
                    let choice = self.dialog.menu_choice(self.dialog.selected_menu_index);
                    events.push(GameEvent::RequestNpcMenuSelect {
                        npc_id: self.dialog.npc_id,
                        choice,
                    });
                    self.dialog.close_menu();
                    return events;
                }
            }
            NpcDialogState::WaitingForNumberInput => {}
            NpcDialogState::WaitingForStringInput => {
                if ui.ctx.key_enter {
                    let text = self.string_input.text.clone();
                    events.push(GameEvent::RequestNpcInputString {
                        npc_id: self.dialog.npc_id,
                        text,
                    });
                    self.string_input.text.clear();
                    self.string_input.cursor_pos = 0;
                    self.dialog.close();
                    return events;
                }
            }
            _ => {}
        }

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        self.container.has_grf_textures = self.has_grf_textures;

        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        ui.interact(OVERLAY_ID, screen);

        if state != NpcDialogState::WaitingForDealType {
            self.deal_choice = 0;
        }
        // iOS: the glass look, at the HUD's scale (no magnification), large enough to read and tap
        if nostalre_resources::platform::handheld() {
            let result = self.build_touch(ui, ctx);
            ui.has_grf_textures = prev_grf;
            return result;
        }
        if state == NpcDialogState::WaitingForDealType {
            let result = self.build_deal_type_popup(ui);
            ui.has_grf_textures = prev_grf;
            return result;
        }

        let say_visible = self.dialog.say_visible || state == NpcDialogState::WaitingForStringInput;

        let padding = PADDING;
        let dialog_w = DIALOG_W;

        if say_visible {
            let text_area_w = dialog_w - padding * 2.0;
            let text_color = self.container.text_color();
            self.say_text
                .update(&self.dialog.text, text_area_w, text_color, ui, ctx.data, 1.0);
            let text_h = self.say_text.height();

            let input_h = if state == NpcDialogState::WaitingForStringInput {
                30.0
            } else {
                0.0
            };

            // iOS: at least 44 points (touch_size); elsewhere the texture's size
        let (btn_w, btn_h) = ui.touch_size(self.btn_size);
            let has_button = self.dialog.next_button
                || self.dialog.close_button
                || state == NpcDialogState::WaitingForStringInput;
            let btn_area_h = if has_button { btn_h + padding } else { 0.0 };

            let dialog_h = (padding + text_h + input_h + btn_area_h + padding).max(DIALOG_H);

            ui.ensure_in_z_order_with(NPC_DIALOG_WINDOW_ID, WindowOrder::Foreground);
            let win = ui.window_at(
                NPC_DIALOG_WINDOW_ID,
                dialog_w,
                dialog_h,
                dialog_h,
                DIALOG_DEFAULT_X,
                DIALOG_DEFAULT_Y,
            );
            ui.interact(NPC_DIALOG_WINDOW_ID, win);
            let (dx, dy) = (win.x, win.y);

            self.container.draw(
                &mut ui.draw_calls,
                dx,
                dy,
                dialog_w,
                dialog_h,
                [1.0, 1.0, 1.0, 0.95],
            );

            let first_baseline = dy + padding + ui.atlas.line_height;
            events.extend(
                self.say_text
                    .draw(ui, ctx.data, dx + padding, dy + padding),
            );
            let text_y = first_baseline + text_h;

            if state == NpcDialogState::WaitingForStringInput {
                let input_y = text_y + padding;
                let input_rect =
                    Rect::new(dx + padding, input_y, text_area_w - btn_w - padding, 22.0);
                if ui.focused() != Some(INPUT_ID) {
                    ui.set_focus(INPUT_ID);
                }
                ui.text_input(
                    INPUT_ID,
                    input_rect,
                    &mut self.string_input,
                    TextInputBg::Default,
                );

                let ok_rect = Rect::new(dx + dialog_w - padding - btn_w, input_y, btn_w, btn_h);
                cancel_drag_on_press(ui, NPC_DIALOG_WINDOW_ID, &[input_rect, ok_rect]);
                let ok = ui.button(OK_BTN_ID, ok_rect, &OK_BTN, "OK");
                if ok.clicked() {
                    let text = self.string_input.text.clone();
                    events.push(GameEvent::RequestNpcInputString {
                        npc_id: self.dialog.npc_id,
                        text,
                    });
                    self.string_input.text.clear();
                    self.string_input.cursor_pos = 0;
                    self.dialog.close();
                    ui.has_grf_textures = prev_grf;
                    return events;
                }
            }

            let dialog_rect = Rect::new(dx, dy, dialog_w, dialog_h);
            let btns = dialog_rect.buttons_bottom_right(
                2,
                btn_w,
                btn_h,
                BTN_BOTTOM,
                BTN_FIRST_RIGHT,
                BTN_SPACING,
            );

            let shown =
                usize::from(self.dialog.next_button) + usize::from(self.dialog.close_button);
            if shown > 0 {
                cancel_drag_on_press(ui, NPC_DIALOG_WINDOW_ID, &btns[..shown]);
            }

            if self.dialog.next_button {
                let response = ui.button(NEXT_BTN_ID, btns[0], &NEXT_BTN, "Next");
                if response.clicked() {
                    events.push(GameEvent::RequestNpcNext {
                        npc_id: self.dialog.npc_id,
                    });
                    self.dialog.advance_next();
                }
            }
            if self.dialog.close_button {
                let slot = if self.dialog.next_button {
                    btns[1]
                } else {
                    btns[0]
                };
                let response = ui.button(CLOSE_BTN_ID, slot, &CLOSE_BTN, "Close");
                if response.clicked() {
                    events.push(GameEvent::RequestNpcClose {
                        npc_id: self.dialog.npc_id,
                    });
                    self.dialog.close();
                }
            }
        } // say_visible

        if state == NpcDialogState::WaitingForMenu {
            let menu_events = self.build_menu_window(ui);
            events.extend(menu_events);
        }

        if state == NpcDialogState::WaitingForNumberInput {
            if self.number_input_dialog.is_none() {
                let mut dialog = InputDialog::new(
                    InputDialogConfig {
                        layout: InputDialogLayout::Text {
                            label: Some("Input number".to_string()),
                            show_cancel: false,
                        },
                        escape_cancels: false,
                        default_value: String::new(),
                        max_len: 10,
                        numeric_only: true,
                        max_value: None,
                    },
                    WidgetId(INPUT_ID.0),
                );
                dialog.init_container(&self.container);
                self.number_input_dialog = Some(dialog);
            }
            let dialog = self.number_input_dialog.as_mut().unwrap();
            dialog.init_container(&self.container);
            if let InputDialogResult::Submitted = dialog.build(ui) {
                let value: i32 = dialog.value_i32().unwrap_or(0);
                events.push(GameEvent::RequestNpcInputNumber {
                    npc_id: self.dialog.npc_id,
                    value,
                });
                self.number_input_dialog = None;
                self.dialog.close();
            }
        } else {
            self.number_input_dialog = None;
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl NpcDialog {
    fn build_menu_window(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mut submit = false;
        // iOS: at least 44 points (touch_size); elsewhere the texture's size
        let (btn_w, btn_h) = ui.touch_size(self.btn_size);
        let menu_w = MENU_W;
        let padding = PADDING;
        // iOS: rows of at least 44 points, the window grown to hold them and its buttons
        let menu_item_h = MENU_ITEM_HEIGHT.max(ui.touch_min());
        let menu_h = MENU_H.max(
            padding + MENU_VISIBLE_ROWS as f32 * menu_item_h + padding + btn_h + BTN_BOTTOM,
        );
        let text_area_w = menu_w - padding * 2.0;

        let total_items = self.dialog.menu_items.len();
        let needs_scroll = total_items > MENU_VISIBLE_ROWS;
        let content_h = MENU_VISIBLE_ROWS as f32 * menu_item_h;

        ui.ensure_in_z_order_with(NPC_MENU_WINDOW_ID, WindowOrder::Foreground);
        let win = ui.window_at(
            NPC_MENU_WINDOW_ID,
            menu_w,
            menu_h,
            menu_h,
            MENU_DEFAULT_X,
            MENU_DEFAULT_Y,
        );
        ui.interact(NPC_MENU_WINDOW_ID, win);
        let (dx, menu_y) = (win.x, win.y);

        self.container.draw(
            &mut ui.draw_calls,
            dx,
            menu_y,
            menu_w,
            menu_h,
            [1.0, 1.0, 1.0, 0.95],
        );

        let content_rect = Rect::new(dx + padding, menu_y + padding, text_area_w, content_h);
        cancel_drag_on_press(ui, NPC_MENU_WINDOW_ID, &[content_rect]);

        let text_color = self.container.text_color();
        let offset = self.dialog.menu_scroll_offset;
        let end_idx = (offset + MENU_VISIBLE_ROWS).min(total_items);
        let item_text_w = if needs_scroll {
            text_area_w - scrollbar::SCROLLBAR_W
        } else {
            text_area_w
        };

        for idx in offset..end_idx {
            let row = idx - offset;
            let item_y = menu_y + padding + row as f32 * menu_item_h;
            let item_rect = Rect::new(dx + padding, item_y, item_text_w, menu_item_h);
            let widget_id = menu_row_id(idx);
            let response = ui.interact(widget_id, item_rect);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }

            let is_selected = idx == self.dialog.selected_menu_index;

            if is_selected {
                let highlight = [0.3, 0.3, 0.5, 0.5];
                let (v, i) = draw::quad_vertices(
                    item_rect.x,
                    item_rect.y,
                    item_rect.w,
                    item_rect.h,
                    highlight,
                );
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }

            let label = format!("{}. {}", idx + 1, &self.dialog.menu_items[idx]);
            ui.colored_text(
                dx + padding + (4.0),
                item_y + ((menu_item_h - MENU_ITEM_HEIGHT) / 2.0).floor() + ui.atlas.line_height - (4.0),
                &label,
                text_color,
            );

            if response.clicked() || response.double_clicked() {
                self.dialog.selected_menu_index = idx;
            }
            if response.double_clicked() {
                submit = true;
            }
        }

        if needs_scroll {
            let max_scroll = total_items - MENU_VISIBLE_ROWS;
            let scroll_ids = ScrollbarIds {
                up: SCROLL_UP_ID,
                down: SCROLL_DOWN_ID,
                thumb: SCROLL_THUMB_ID,
            };
            let scroll_x = dx + menu_w - scrollbar::SCROLLBAR_W - padding;
            self.dialog.menu_scroll_offset = scrollbar::scrollbar(
                ui,
                scroll_ids,
                offset,
                MENU_VISIBLE_ROWS,
                max_scroll,
                content_rect,
                scroll_x,
                menu_y + padding,
                content_h,
            );
        }

        let menu_rect = Rect::new(dx, menu_y, menu_w, menu_h);
        let menu_btns = menu_rect.buttons_bottom_right(
            2,
            btn_w,
            btn_h,
            BTN_BOTTOM,
            BTN_FIRST_RIGHT,
            BTN_SPACING,
        );

        cancel_drag_on_press(ui, NPC_MENU_WINDOW_ID, &menu_btns);

        let cancel = ui.button(CANCEL_BTN_ID, menu_btns[0], &CANCEL_BTN, "Cancel");
        let ok = ui.button(MENU_OK_BTN_ID, menu_btns[1], &OK_BTN, "OK");

        if ok.clicked() || submit {
            let choice = self.dialog.menu_choice(self.dialog.selected_menu_index);
            events.push(GameEvent::RequestNpcMenuSelect {
                npc_id: self.dialog.npc_id,
                choice,
            });
            self.dialog.close_menu();
        }
        if cancel.clicked() {
            events.push(GameEvent::RequestNpcMenuSelect {
                npc_id: self.dialog.npc_id,
                choice: self.dialog.cancel_choice(),
            });
            self.dialog.close();
        }

        events
    }

    fn build_deal_type_popup(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // iOS: at least 44 points (touch_size); elsewhere the texture's size
        let (btn_w, btn_h) = ui.touch_size(self.btn_size);
        let (dialog_w, dialog_h) = self.win_size;

        let dx = ((ui.ctx.screen_width - dialog_w) / 2.0).floor();
        let dy = (ui.ctx.screen_height / 1.5).floor();

        ui.ensure_in_z_order_with(NPC_DEAL_WINDOW_ID, WindowOrder::Foreground);
        let win = ui.window_fixed(NPC_DEAL_WINDOW_ID, dialog_w, dialog_h, dx, dy);
        ui.interact(NPC_DEAL_WINDOW_ID, win);

        if self.has_grf_textures {
            let (v, i) = draw::quad_vertices(dx, dy, dialog_w, dialog_h, [1.0, 1.0, 1.0, 1.0]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(WIN_TEXTURE.into()),
            });
        } else {
            let (v, i) = draw::quad_vertices(dx, dy, dialog_w, dialog_h, [0.2, 0.2, 0.28, 1.0]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::White,
            });
            let border_color = [0.5, 0.5, 0.6, 1.0];
            for (bx, by, bw, bh) in [
                (dx, dy, dialog_w, 1.0),
                (dx, dy + dialog_h - 1.0, dialog_w, 1.0),
                (dx, dy, 1.0, dialog_h),
                (dx + dialog_w - 1.0, dy, 1.0, dialog_h),
            ] {
                let (v, i) = draw::quad_vertices(bx, by, bw, bh, border_color);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }
        }

        let container = Rect::new(dx, dy, dialog_w, dialog_h);
        let btns = container.buttons_bottom_right(
            3,
            btn_w,
            btn_h,
            BTN_BOTTOM,
            BTN_FIRST_RIGHT,
            BTN_SPACING,
        );

        let message = "Please select a Deal type";
        let (text_y, text_x) =
            container.text_dialog_alignment(PADDING, btns[0].y, ui.atlas.line_height);
        let text_color = if self.has_grf_textures {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };
        ui.text(text_x, text_y, message, text_color);

        let cancel = ui.button(DEAL_CANCEL_BTN_ID, btns[0], &CANCEL_BTN, "Cancel");
        let sell = ui.button(SELL_BTN_ID, btns[1], &SELL_BTN, "Sell");
        let buy = ui.button(BUY_BTN_ID, btns[2], &BUY_BTN, "Buy");

        // the arrow keys (a controller's D-pad) walk the buttons as they stand, Enter (A) takes the picked one
        if ui.ctx.key_left {
            self.deal_choice = self.deal_choice.saturating_sub(1);
        }
        if ui.ctx.key_right {
            self.deal_choice = (self.deal_choice + 1).min(2);
        }
        if ui.ctx.pad_labels {
            crate::helper::focus_ring(ui, btns[2 - self.deal_choice]);
        }
        let chosen = if buy.clicked() {
            Some(0)
        } else if sell.clicked() {
            Some(1)
        } else if cancel.clicked() {
            Some(2)
        } else {
            ui.ctx.key_enter.then_some(self.deal_choice)
        };
        if let Some(choice) = chosen {
            if choice < 2 {
                events.push(GameEvent::RequestNpcDealType {
                    npc_id: self.dialog.npc_id,
                    deal_type: choice as u8,
                });
            }
            self.dialog.close();
        }

        events
    }
}

/// fx2 (rv2 F3b): the server's hard line breaks joined within a paragraph, so the glass box wraps the text to its own
/// width ("Welcome to the / Kafra Corporation. / The Kafra services / are always on your side." is one paragraph).
/// A break stays before an empty line, a list's line ("- ", "• ", "* ", "1. ", "[") or an icon / link tag ("<"), and
/// after a line that ends in ':' or holds a "label: value" (a price, a place)
pub(crate) fn join_lines(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = String::with_capacity(text.len());
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            let prev = draw::strip_color_codes(lines[i - 1]);
            let next = draw::strip_color_codes(line);
            let (p, n) = (prev.trim(), next.trim());
            let list = n.starts_with(['-', '•', '*', '[', '<', '('])
                || n.split_once(['.', ')']).is_some_and(|(k, _)| !k.is_empty() && k.len() <= 2 && k.chars().all(|c| c.is_ascii_digit()));
            let keep = p.is_empty() || n.is_empty() || list || p.contains(':') || n.contains(':');
            out.push(if keep { '\n' } else { ' ' });
        }
        out.push_str(if i > 0 && !out.ends_with('\n') { line.trim_start() } else { line });
    }
    out
}

/// fx2 (rv2 F3c): the menu rows shown: every choice up to `cap` (the text gives way to them, clipped from its top),
/// at most `most` (what the box holds with one line of text), at least what fits under the whole text (`fit`)
/// fx2 (rv2 F3): a short menu (no tabs, not long) in landscape whose `items` would not all show in `rows` goes in two
/// columns when the list's width `w` holds two of [`TOUCH_COLUMN_MIN_W`]
pub(crate) fn two_short_columns(landscape: bool, long_or_tabs: bool, items: usize, rows: usize, w: f32) -> bool {
    landscape && !long_or_tabs && items > rows && items <= 2 * rows.max(items.div_ceil(2)) && w >= 2.0 * TOUCH_COLUMN_MIN_W + TOUCH_GAP
}

pub(crate) fn menu_rows(want: usize, fit: usize, cap: usize, most: usize, tab_row: usize) -> usize {
    want.min(fit.max(want.min(cap).min(most))).max(1 + tab_row)
}

/// fx3 (rv3 F4): the plate the client gives a page that opened with kRO's "!- Information -!"
pub const TIP_PLATE: &str = "Tip";

/// The name a page of NPC text opens with ("[Name]" alone on its first line, kRO's habit) and the rest
fn split_name(text: &str) -> (Option<String>, &str) {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let plain = draw::strip_color_codes(first);
    let t = plain.trim();
    match t.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        Some(name) if !name.trim().is_empty() && !name.contains(['[', ']']) => (Some(name.trim().to_string()), rest),
        _ => (None, text),
    }
}

/// The part of a text `full` high cut from its top so the rest fits `room`, whole lines at a time: (cut, shown)
fn clip_text(layout: &RichLayout, full: f32, room: f32, line_h: f32) -> (f32, f32) {
    if full <= room {
        return (0.0, full);
    }
    for line in 0..layout.lines {
        let cut = layout.line_top(line, line_h, TOUCH_ICON);
        if full - cut <= room {
            return (cut, full - cut);
        }
    }
    let cut = layout.line_top(layout.lines.saturating_sub(1), line_h, TOUCH_ICON);
    (cut, full - cut)
}

/// fx3 (rv3 W7): a five-pointed star in `r`: gold when on, a pale outline-like fill when off
fn draw_star(ui: &mut UiFrame, r: Rect, on: bool) {
    use crate::glass;
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let outer = (r.w.min(r.h) * 0.3).floor();
    let inner = outer * 0.45;
    let pt = |k: usize, rad: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        [cx + rad * a.cos(), cy + rad * a.sin()]
    };
    let (rim, fill) = if on {
        (glass::rgba(150, 104, 30, 1.0), glass::rgba(255, 200, 60, 1.0))
    } else {
        (glass::rgba(120, 130, 150, 0.9), glass::rgba(255, 255, 255, 0.9))
    };
    for (rad_o, rad_i, colour) in [(outer + 1.5, inner + 1.0, rim), (outer, inner, fill)] {
        for k in 0..10 {
            let rad_a = if k % 2 == 0 { rad_o } else { rad_i };
            let rad_b = if k % 2 == 0 { rad_i } else { rad_o };
            glass::push(ui, glass::triangle([cx, cy], pt(k, rad_a), pt(k + 1, rad_b), colour));
        }
    }
}

/// A round glass button with a chevron (a list's scroll), `dy` -1 up, 1 down
fn touch_arrow(ui: &mut UiFrame, id: WidgetId, r: Rect, dy: f32) -> bool {
    use crate::glass;
    let clicked = glass::button(ui, id, r, "", glass::Kind::Secondary);
    glass::chevron(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, 0.0, dy, (r.w * 0.36).floor(), glass::INK);
    clicked
}

impl NpcDialog {
    /// mD: [ / ] (a controller's LB / RB) or Tab: the answer that opens the tab left or right of the open one
    fn tab_step(&self, ui: &UiFrame) -> Option<u8> {
        use nostalre_ui::context::PhysicalKeyCode as KeyCode;
        let tabs = &self.dialog.menu_tabs;
        // d56: only a text field that has the keyboard keeps [ / ] (a tapped HUD button, the quest tracker, keeps
        // the focus but takes no keys: LB / RB stopped turning the warper's tabs after a "take me there")
        if tabs.len() < 2 || ui.keyboard_owner().is_some() {
            return None;
        }
        let codes = &ui.ctx.pressed_codes;
        let step: i32 = if codes.contains(&KeyCode::BracketLeft) {
            -1
        } else if codes.contains(&KeyCode::BracketRight) || ui.ctx.key_tab {
            1
        } else {
            return None;
        };
        let at = tabs.iter().position(|t| t.open).unwrap_or(0) as i32;
        let n = tabs.len() as i32;
        Some(tabs[((at + step) % n + n) as usize % n as usize].reply)
    }

    /// mD: the A-Z strip's letters: each first letter (or '#') of the menu's rows with the first row having it
    fn menu_letters(&self) -> Vec<(char, usize)> {
        let mut out: Vec<(char, usize)> = Vec::new();
        for (i, item) in self.dialog.menu_items.iter().enumerate() {
            if Some(i) == self.dialog.menu_back {
                continue;
            }
            let Some(c) = draw::strip_color_codes(item).trim().chars().find(|c| c.is_alphanumeric()) else { continue };
            let c = if c.is_ascii_alphabetic() { c.to_ascii_uppercase() } else { '#' };
            if !out.iter().any(|(l, _)| *l == c) {
                out.push((c, i));
            }
        }
        out
    }

    /// pB: LT / RT (PageUp / PageDown) move the menu's pick a page; a typed letter or digit moves it to the next
    /// choice starting with it (wrapping). True when the pick moved.
    fn menu_jump(&mut self, ui: &UiFrame) -> bool {
        use nostalre_ui::context::PhysicalKeyCode as KeyCode;
        let total = self.dialog.menu_items.len();
        if total == 0 {
            return false;
        }
        let at = self.dialog.selected_menu_index.min(total - 1);
        let page = self.menu_page_rows.max(1);
        let codes = &ui.ctx.pressed_codes;
        let mut to = at;
        let col = self.menu_col_rows;
        if col > 0 && ui.ctx.key_right {
            to = (at + col).min(total - 1);
        }
        if col > 0 && ui.ctx.key_left {
            to = at.saturating_sub(col);
        }
        if codes.contains(&KeyCode::PageDown) {
            to = (at + page).min(total - 1);
        }
        if codes.contains(&KeyCode::PageUp) {
            to = at.saturating_sub(page);
        }
        if ui.keyboard_owner().is_none() {
            if let Some(c) = ui.ctx.typed_chars.iter().rev().find(|c| c.is_ascii_alphanumeric()) {
                let c = c.to_ascii_lowercase();
                let starts = |i: usize| {
                    draw::strip_color_codes(&self.dialog.menu_items[i])
                        .trim()
                        .chars()
                        .find(|ch| ch.is_alphanumeric())
                        .is_some_and(|ch| ch.to_ascii_lowercase() == c)
                };
                if let Some(i) = (1..=total).map(|k| (at + k) % total).find(|&i| starts(i)) {
                    to = i;
                }
            }
        }
        self.dialog.selected_menu_index = to;
        to != at
    }

    /// iOS: where the dialog docks, (left, right): between the HUD's stick and its buttons (`dock`), at most
    /// `TOUCH_MAX_W` wide; a narrower gap than `TOUCH_MIN_W` and it is centred over the HUD
    fn touch_lane(&self, ui: &UiFrame) -> (f32, f32) {
        let sw = ui.ctx.screen_width;
        let (l, r) = self.dock.unwrap_or((8.0, sw - 8.0));
        if r - l < TOUCH_MIN_W {
            let w = TOUCH_MIN_W.min(sw - 16.0);
            return (((sw - w) / 2.0).floor(), ((sw + w) / 2.0).floor());
        }
        let w = (r - l).min(TOUCH_MAX_W);
        let l = (l + (r - l - w) / 2.0).floor();
        (l, l + w)
    }

    /// iOS: the dialog in the glass look. One panel docked at the bottom between the HUD's controls: the NPC's
    /// name on a navy tab over its top left edge, its text large, then what the page asks for: Next / Close at
    /// the bottom right, the menu's choices as large rows with Cancel and OK, or the number / text prompt's
    /// field and OK (raised above the on-screen keyboard while it is up). The round ✕ only where the server lets
    /// the player leave (the closing page, the menu). Same ids, keys and answers as the kRO dialog.
    fn build_touch(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        // hb: the talk is over the windows: their panes leave the right stick alone
        crate::glass_sheet::stick_cover(ui, NPC_DIALOG_WINDOW_ID);
        let state = self.dialog.state;
        if state == NpcDialogState::WaitingForDealType {
            return self.build_touch_deal(ui);
        }
        let mut events = Vec::new();
        let npc_id = self.dialog.npc_id;
        let say_visible = self.dialog.say_visible || state == NpcDialogState::WaitingForStringInput;
        let (name, body) = split_name(&self.dialog.text);
        let body = if say_visible { join_lines(body) } else { String::new() };
        if let Some(name) = name {
            self.touch_name = Some((npc_id, name));
        }
        let name = self
            .touch_name
            .as_ref()
            .filter(|(id, _)| *id == npc_id)
            .map(|(_, name)| name.clone());

        let menu = state == NpcDialogState::WaitingForMenu;
        let input = matches!(
            state,
            NpcDialogState::WaitingForNumberInput | NpcDialogState::WaitingForStringInput
        );
        let raised = input && ui.ctx.keyboard_up;
        // raised above the keyboard: between the status card and the map when they leave room for it
        let (left, right) = match self.dock_top {
            Some((l, r)) if raised && r - l >= TOUCH_MIN_W - 40.0 => {
                let w = (r - l).min(TOUCH_MAX_W);
                let l = (l + (r - l - w) / 2.0).floor();
                (l, l + w)
            }
            _ => self.touch_lane(ui),
        };
        // pB: a long menu takes the screen's middle, wider than the lane, for two columns of choices (the HUD's
        // controls under it are faint and take no taps while an NPC talks)
        // mD: a menu with tabs is a long one too (its tabs take the first row)
        let tab_row = usize::from(!self.dialog.menu_tabs.is_empty());
        // fx2 (rv2 F3): in landscape a menu of five or more choices takes that width too, so it can be two columns
        // with every choice in sight (the lane between the stick and the buttons held four or five)
        let wide_short = menu && self.upright_full_h.is_none() && self.dialog.menu_items.len() > 4;
        let (left, right) = if menu && (self.dialog.menu_items.len() > TOUCH_LONG_MENU || tab_row == 1 || wide_short) {
            let sw = ui.ctx.screen_width;
            let w = (sw - 16.0).min(TOUCH_LONG_W);
            let l = ((sw - w) / 2.0).floor();
            (l, l + w)
        } else {
            (left, right)
        };
        let pad = TOUCH_PAD;
        let line_h = glass::line(ui, glass::BODY);
        self.say_text
            .update(&body, right - left - 2.0 * pad, glass::INK, ui, ctx.data, glass::BODY);
        // ux: a long page (over six lines in the lane) takes the screen's middle as a long menu does
        let (left, right) = if !menu && !raised && self.say_text.layout.height(line_h, TOUCH_ICON) > 6.5 * line_h {
            let sw = ui.ctx.screen_width;
            let w = (sw - 16.0).min(TOUCH_LONG_W).max(right - left);
            let l = ((sw - w) / 2.0).floor();
            self.say_text.update(&body, w - 2.0 * pad, glass::INK, ui, ctx.data, glass::BODY);
            (l, l + w)
        } else {
            (left, right)
        };
        let w = right - left;
        let bh = ui.touch_min().max(52.0).ceil();
        let tab_h = (glass::line(ui, 1.0) + 12.0).floor();
        let full_h = if body.trim().is_empty() {
            0.0
        } else {
            self.say_text.layout.height(line_h, TOUCH_ICON)
        };

        let sh = ui.ctx.screen_height;
        let top_limit = 8.0 + if name.is_some() { tab_h / 2.0 } else { 0.0 };
        let bottom = match self.upright_full_h {
            _ if raised => (sh * TOUCH_ABOVE_KEYBOARD).floor(),
            // fx2 (rv2 F57): upright, a page sits just above the deck, and a menu reaches down over its top (the HUD
            // is held while an NPC talks) so its choices are near the thumbs and more of them show
            // fy1 (rv4 U6): on a deck boundary: just above the slots (it cut through their first row), over the vitals
            // and the buttons, which wait (ghosted) while the NPC talks
            Some(full) if menu => {
                let deck = crate::hud::deck::DeckLayout::new(ui.ctx.screen_width, full, ui.touch_min());
                (deck.slots[0].y - 8.0).min((full * UPRIGHT_FLOOR).floor()).floor().max(sh - 8.0)
            }
            Some(_) => sh - 8.0,
            None => sh - TOUCH_BOTTOM,
        };
        let items = self.dialog.menu_items.len();
        let long = menu && (items > TOUCH_LONG_MENU || tab_row == 1);
        // wz: a long menu no taller than TOUCH_LONG_H of the screen: its text gives way, then its rows (4 at least)
        let top_limit = if long && !raised { top_limit.max((bottom - sh * TOUCH_LONG_H).floor()) } else { top_limit };
        let room = bottom - top_limit;
        let head = if name.is_some() { tab_h / 2.0 + 10.0 } else { pad };
        let text_gap = if full_h > 0.0 { TOUCH_GAP } else { 0.0 };

        // under the text: the menu's rows (as many as fit, three at least while the text can give way) and its
        // buttons, or one row of buttons or the prompt's field
        // pB: a long menu (a warper's places) has compact rows (44 pt), the text giving way
        // fx2 (rv2 F3c): a menu of five or more choices has the compact rows too (a Kafra's six all show)
        let row_h = if long || items > 4 { ui.touch_min().max(44.0).ceil() } else { bh };
        let row_pitch = row_h + TOUCH_ROW_GAP;
        let rows = if menu {
            let fixed = head + text_gap + TOUCH_GAP + bh + pad;
            let fit = ((room - fixed - full_h + TOUCH_ROW_GAP) / row_pitch).floor().max(0.0) as usize;
            let cap = if self.upright_full_h.is_some() { TOUCH_MENU_ROWS.1 } else { TOUCH_MENU_ROWS.0 } + tab_row;
            let most = ((room - fixed - line_h + TOUCH_ROW_GAP) / row_pitch).floor().max(1.0) as usize;
            let rows = menu_rows(items + tab_row, fit, cap, most, tab_row);
            // fx2 (rv2 F3, round 2): a short menu that would scroll in landscape (a Kafra's six on a phone on its side)
            // takes two columns instead, every choice in sight
            self.short_two_cols = two_short_columns(self.upright_full_h.is_none(), long || tab_row > 0, items, rows, w - 2.0 * pad);
            if self.short_two_cols { items.div_ceil(2) } else { rows }
        } else {
            self.short_two_cols = false;
            0
        };
        let list_h = if menu { rows as f32 * row_pitch - TOUCH_ROW_GAP + TOUCH_GAP } else { 0.0 };
        let tail_h = list_h + bh;
        let text_room = (room - head - text_gap - tail_h - pad).max(line_h);
        let (skip, text_h) = clip_text(&self.say_text.layout, full_h, text_room, line_h);
        let h = (head + text_h + text_gap + tail_h + pad).ceil();
        let y = if raised { top_limit } else { (bottom - h).max(top_limit) };
        let panel = Rect::new(left, y, w, h);

        // its window: the menu's (611) while it asks, the text's (610) otherwise; over the ✕ too where it shows
        let tail_y = y + head + text_h + text_gap;
        let x_size = ui.touch_min().max(44.0);
        let x_rect = glass::close_rect(panel, x_size);
        let window = if !menu && self.dialog.next_button && !self.dialog.close_button {
            let top = x_rect.y.min(panel.y);
            Rect::new(left, top, x_rect.x + x_rect.w - left, panel.y + h - top)
        } else {
            panel
        };
        let id = if menu { NPC_MENU_WINDOW_ID } else { NPC_DIALOG_WINDOW_ID };
        ui.ensure_in_z_order_with(id, WindowOrder::Foreground);
        ui.window_fixed(id, window.w, window.h, window.x, window.y);
        ui.interact(id, window);

        // fy3 (rv4 M1): the talk rises in from the foot (one key across its pages and its menus)
        ui.motion(glass::key_of("npc talk", 0), nostalre_ui::motion::Motion::Rise);
        glass::panel(ui, panel, 20.0, 1.0);
        glass::face(ui, glass::inset(panel, 5.0), 16.0);
        // fx3 (rv3 F4): a page of tips ("!- Information -!", plate "Tip"): a gold plate, the box warmed with gold
        let tip = name.as_deref() == Some(TIP_PLATE);
        if tip {
            glass::push(ui, glass::rounded(glass::inset(panel, 5.0), 16.0, glass::rgba(240, 214, 150, 0.22)));
        }
        if let Some(name) = &name {
            // kg: a name longer than the tab slides (marquee)
            glass::name_tab_in(ui, crate::marquee::NPC_TAB_ID, left + 24.0, y - tab_h / 2.0, name, w - 120.0 + 36.0, tip);
        }
        if text_h > 0.0 {
            events.extend(self.say_text.draw_touch(
                ui,
                ctx.data,
                left + pad,
                y + head,
                line_h,
                (skip, text_h),
            ));
        }

        let inner_w = w - 2.0 * pad;
        let btn_w = super::input_dialog::touch_button_w(ui, bh) + 16.0;
        if menu {
            events.extend(self.build_touch_menu(ui, Rect::new(left + pad, tail_y, inner_w, list_h - TOUCH_GAP), rows, row_h));
            let row_y = tail_y + list_h;
            let ok = Rect::new(left + w - pad - btn_w, row_y, btn_w, bh);
            // fx2 (rv2 F3a): a tap on a choice answers it: no OK, Cancel where OK was
            let one_tap = self.one_tap(ui);
            let cancel = if one_tap { ok } else { Rect::new(ok.x - TOUCH_GAP - btn_w, row_y, btn_w, bh) };
            if items + tab_row > rows {
                // pB: where the pick is in a longer menu ("12 of 430"), and LT / RT's pages for a controller
                let sel = self.dialog.selected_menu_index.min(items - 1);
                // mD: and which page of how many (the arrows, LT / RT turn them)
                let page = self.menu_page_rows.max(1);
                let _ = page;
                let at = format!("{} / {}", sel + 1, items);
                let cy = row_y + bh / 2.0;
                let base = glass::baseline_in(ui, Rect::new(left + pad, row_y, 10.0, bh), glass::BODY);
                let x = left + pad + 4.0;
                let at_w = glass::measure(ui, &at, glass::BODY);
                if x + at_w < cancel.x - TOUCH_GAP {
                    glass::text(ui, x, base, &at, glass::INK_SOFT, glass::BODY);
                }
                let gx = x + at_w + 14.0;
                let glyphs_w = 2.0 * crate::pad_glyph::width(crate::pad_glyph::PadGlyph::LT, 24.0) + 6.0;
                if ui.ctx.pad_labels && gx + glyphs_w < cancel.x - TOUCH_GAP {
                    use crate::pad_glyph::{hint, PadGlyph, PadStyle};
                    hint(ui, PadStyle::Xbox, &[PadGlyph::LT, PadGlyph::RT], gx, cy, 24.0, "", glass::INK_SOFT, glass::BODY, 1.0);
                }
            }
            // d18: a controller's buttons on them (A picks, B cancels)
            let pad = ui.ctx.pad_labels;
            // wg: in a submenu (a Back row) the Cancel button is Back
            let back = if self.dialog.state == NpcDialogState::WaitingForMenu { self.dialog.back_choice() } else { None };
            let cancel_label = if back.is_some() { "Back" } else { "Cancel" };
            let cancelled = glass::button(ui, CANCEL_BTN_ID, cancel, if pad { "" } else { cancel_label }, glass::Kind::Secondary);
            let chosen = !one_tap && glass::button(ui, MENU_OK_BTN_ID, ok, if pad { "" } else { "OK" }, glass::Kind::Primary);
            if pad {
                use crate::pad_glyph::{button_label, PadGlyph, PadStyle};
                button_label(ui, PadStyle::Xbox, PadGlyph::B, cancel, cancel_label, glass::INK, glass::TITLE);
                // F13: A names its verb
                button_label(ui, PadStyle::Xbox, PadGlyph::A, ok, "Choose", glass::WHITE, glass::TITLE);
            }
            // ux: no ✕ beside the menu's Cancel (one way out)
            if self.dialog.state == NpcDialogState::WaitingForMenu {
                if chosen {
                    events.push(GameEvent::RequestNpcMenuSelect {
                        npc_id,
                        choice: self.dialog.menu_choice(self.dialog.selected_menu_index),
                    });
                    self.dialog.close_menu();
                } else if let (true, Some(choice)) = (cancelled, back) {
                    events.push(GameEvent::RequestNpcMenuSelect { npc_id, choice });
                    self.dialog.close_menu();
                } else if cancelled {
                    let choice = self.dialog.cancel_choice();
                    events.push(GameEvent::RequestNpcMenuSelect { npc_id, choice });
                    self.dialog.close();
                }
            }
            return events;
        }

        let row = Rect::new(left + pad, tail_y, inner_w, bh);
        match state {
            NpcDialogState::WaitingForNumberInput => {
                if self.number_input_dialog.is_none() {
                    let dialog = InputDialog::new(
                        InputDialogConfig {
                            layout: InputDialogLayout::Text {
                                label: Some("Input number".to_string()),
                                show_cancel: false,
                            },
                            escape_cancels: false,
                            default_value: String::new(),
                            max_len: 10,
                            numeric_only: true,
                            max_value: None,
                        },
                        WidgetId(INPUT_ID.0),
                    );
                    self.number_input_dialog = Some(dialog);
                }
                let dialog = self.number_input_dialog.as_mut().unwrap();
                let window = Rect::new(row.x - 4.0, row.y - 4.0, row.w + 8.0, row.h + 8.0);
                let answer = dialog.build_touch(ui, window, row);
                if answer == InputDialogResult::Submitted {
                    let value: i32 = dialog.value_i32().unwrap_or(0);
                    events.push(GameEvent::RequestNpcInputNumber { npc_id, value });
                    self.number_input_dialog = None;
                    self.dialog.close();
                }
                return events;
            }
            NpcDialogState::WaitingForStringInput => {
                self.number_input_dialog = None;
                let ok = Rect::new(row.x + row.w - btn_w, row.y, btn_w, bh);
                let field = Rect::new(row.x, row.y, ok.x - TOUCH_GAP - row.x, bh);
                if ui.focused() != Some(INPUT_ID) {
                    ui.set_focus(INPUT_ID);
                }
                glass::field(ui, INPUT_ID, field, &mut self.string_input);
                if glass::button(ui, OK_BTN_ID, ok, "OK", glass::Kind::Primary) {
                    let text = self.string_input.text.clone();
                    events.push(GameEvent::RequestNpcInputString { npc_id, text });
                    self.string_input.text.clear();
                    self.string_input.cursor_pos = 0;
                    self.dialog.close();
                }
                return events;
            }
            _ => self.number_input_dialog = None,
        }

        // a page: Next, or Close on the last (both: Close left of Next)
        let next_rect = Rect::new(left + w - pad - btn_w, row.y, btn_w, bh);
        if self.dialog.next_button {
            if glass::button(ui, NEXT_BTN_ID, next_rect, "", glass::Kind::Primary) {
                events.push(GameEvent::RequestNpcNext { npc_id });
                self.dialog.advance_next();
            }
            if ui.ctx.pad_labels {
                // d18: "Ⓐ Next" for a controller
                use crate::pad_glyph::{button_label, PadGlyph, PadStyle};
                button_label(ui, PadStyle::Xbox, PadGlyph::A, next_rect, "Next", glass::WHITE, glass::TITLE);
            } else {
            // "Next ›": the label and a chevron after it, centred together
            let label_w = glass::measure_bold(ui, "Next", glass::TITLE);
            let chev = 12.0;
            let lx = (next_rect.x + (next_rect.w - label_w - 12.0 - chev) / 2.0).floor();
            let baseline = glass::baseline_in(ui, next_rect, glass::TITLE);
            glass::text_bold(ui, lx, baseline, "Next", glass::WHITE, glass::TITLE);
            glass::chevron(ui, lx + label_w + 12.0 + chev / 2.0, next_rect.y + bh / 2.0, 1.0, 0.0, chev, glass::WHITE);
            }
        }
        if self.dialog.close_button {
            let (r, kind) = if self.dialog.next_button {
                (Rect::new(next_rect.x - TOUCH_GAP - btn_w, row.y, btn_w, bh), glass::Kind::Secondary)
            } else {
                (next_rect, glass::Kind::Primary)
            };
            let pad = ui.ctx.pad_labels;
            let closed = glass::button(ui, CLOSE_BTN_ID, r, if pad { "" } else { "Close" }, kind);
            if pad {
                // d18: B closes (Escape); the last page's only button is also A's
                use crate::pad_glyph::{button_label, PadGlyph, PadStyle};
                let (glyph, ink) = if self.dialog.next_button { (PadGlyph::B, glass::INK) } else { (PadGlyph::A, glass::WHITE) };
                button_label(ui, PadStyle::Xbox, glyph, r, "Close", ink, glass::TITLE);
            }
            // ux: no ✕ beside the Close button
            if closed && self.dialog.is_open() {
                events.push(GameEvent::RequestNpcClose { npc_id });
                self.dialog.close();
            }
        } else if self.dialog.next_button && glass::close(ui, CLOSE_X_ID, x_rect) && self.dialog.leave() {
            // d57: ✕ on a page with only Next leaves it as B does (its Next, the menu after it cancelled)
            events.push(GameEvent::RequestNpcNext { npc_id });
        }
        events
    }

    /// fx2 (rv2 F3a): whether a tap on a choice answers it at once: touch (a controller keeps A / OK), no tabs and
    /// no more than [`ONE_TAP_MAX`] choices (a longer list is browsed: pick, then OK)
    fn one_tap(&self, ui: &UiFrame) -> bool {
        !ui.ctx.pad_labels && self.dialog.menu_tabs.is_empty() && self.dialog.menu_items.len() <= ONE_TAP_MAX
    }

    /// iOS: the menu's choices in `area` as large rows, `rows` of them shown, `row_h` high; a tap picks one (OK
    /// sends it), a double tap sends it; round arrows scroll a longer menu
    fn build_touch_menu(&mut self, ui: &mut UiFrame, area: Rect, rows: usize, row_h: f32) -> Vec<GameEvent> {
        use crate::glass;
        let mut events = Vec::new();
        let (mut area, mut rows) = (area, rows);
        // mD: the tabs ("#tab#" rows) as a bar over the list; a tap on another opens it (the server's menu again)
        if !self.dialog.menu_tabs.is_empty() {
            let tabs = self.dialog.menu_tabs.clone();
            let n = tabs.len() as f32;
            let tw = ((area.w - TOUCH_GAP * (n - 1.0)) / n).floor();
            // the count goes when the name does not fit with it ("Dungeons (214)" -> "Dungeons")
            // fx2 (rv2 F4): counts on every tab or on none ("Fields (1)" beside a bare "Dungeons" read as a glitch)
            let all_fit = tabs.iter().all(|t| glass::measure_bold(ui, &t.label, 1.0) <= tw - 12.0);
            let labels: Vec<String> = tabs
                .iter()
                .map(|t| if all_fit { t.label.clone() } else { t.label.split(" (").next().unwrap_or(&t.label).to_string() })
                .collect();
            // ta: one text size for the row (each shrank on its own: "Favourites", "Dungeons" smaller than "Towns")
            let cap = glass::tabs_scale(ui, &labels.iter().map(String::as_str).collect::<Vec<_>>(), tw);
            for (k, t) in tabs.iter().enumerate() {
                let r = Rect::new(area.x + k as f32 * (tw + TOUCH_GAP), area.y, tw, row_h);
                if glass::tab_capped(ui, WidgetId(MENU_TAB_BASE + k as u32), r, &labels[k], t.open, cap) && !t.open {
                    events.push(GameEvent::RequestNpcMenuSelect { npc_id: self.dialog.npc_id, choice: t.reply });
                    self.dialog.close_menu();
                    return events;
                }
            }
            let used = row_h + TOUCH_ROW_GAP;
            area = Rect::new(area.x, area.y + used, area.w, (area.h - used).max(row_h));
            rows = rows.saturating_sub(1).max(1);
        }
        let total = self.dialog.menu_items.len();
        let one_tap = self.one_tap(ui);
        // pB: a long menu in two columns where the panel is wide enough (down the first, then the second)
        // fx2 (rv2 F3e): on touch the finger drags the list: a thin bar, no arrows
        let finger = glass::finger_lists(ui);
        let arrow_w = if finger { glass::PANE_BAR + 4.0 } else { row_h + TOUCH_GAP };
        let cols = if self.short_two_cols || (total > TOUCH_LONG_MENU && total > rows && area.w - arrow_w >= 2.0 * TOUCH_COLUMN_MIN_W + TOUCH_GAP) {
            2
        } else {
            1
        };
        let shown = rows * cols;
        self.menu_col_rows = if cols > 1 { rows } else { 0 };
        let scrolls = total > shown;
        let max_offset = total.saturating_sub(shown);
        let mut offset = self.dialog.menu_scroll_offset.min(max_offset);
        self.menu_page_rows = if cols > 1 { shown } else { rows.saturating_sub(1).max(1) };
        if std::mem::take(&mut self.menu_follow) {
            let at = self.dialog.selected_menu_index;
            if at < offset {
                offset = at;
            } else if at >= offset + shown {
                offset = at + 1 - shown;
            }
        }
        // mD: an A-Z strip left of the arrows when the list scrolls and has several first letters
        // fx2 (rv2 F3d): only a long menu ([`LETTERS_MIN`] choices) has the strip
        let letters = if scrolls && total >= LETTERS_MIN { self.menu_letters() } else { Vec::new() };
        let strip_w = if letters.len() >= 3 { TOUCH_LETTERS_W + TOUCH_GAP } else { 0.0 };
        let list_w = if scrolls { area.w - arrow_w - strip_w } else { area.w };
        let list = Rect::new(area.x, area.y, list_w, area.h);
        if strip_w > 0.0 {
            let strip = Rect::new(area.x + list_w + TOUCH_GAP / 2.0, area.y, TOUCH_LETTERS_W, area.h);
            // as many letters as fit (every k-th when they do not all)
            let fit = ((strip.h / glass::line(ui, 0.72)).floor() as usize).max(1);
            let k = letters.len().div_ceil(fit);
            let shown: Vec<(char, usize)> = letters.iter().copied().step_by(k.max(1)).collect();
            let cell = strip.h / shown.len() as f32;
            let resp = ui.interact(MENU_LETTERS_ID, strip);
            if resp.clicked() || (resp.hovered() && ui.ctx.mouse_down) {
                let at = (((ui.ctx.mouse_y - strip.y) / cell).floor().max(0.0) as usize).min(shown.len() - 1);
                let first = shown[at].1;
                self.dialog.selected_menu_index = first;
                offset = first.min(max_offset);
            }
            glass::push(ui, glass::rounded(strip, TOUCH_LETTERS_W / 2.0, glass::rgba(70, 92, 128, 0.10)));
            let here = letters.iter().rev().find(|(_, i)| *i <= self.dialog.selected_menu_index).map(|l| l.0);
            for (j, (c, _)) in shown.iter().enumerate() {
                let r = Rect::new(strip.x, strip.y + j as f32 * cell, strip.w, cell);
                let t = c.to_string();
                let w = glass::measure_bold(ui, &t, 0.72);
                let ink = if Some(*c) == here { glass::INK } else { glass::INK_SOFT };
                glass::text_bold(ui, (r.x + (r.w - w) / 2.0).floor(), glass::baseline_in(ui, r, 0.72), &t, ink, 0.72);
            }
        }
        let col_w = if cols > 1 { ((list_w - TOUCH_GAP) / 2.0).floor() } else { list_w };
        let wheel = ui.take_scroll(list);
        if wheel > 0.0 {
            offset = offset.saturating_sub(1);
        } else if wheel < 0.0 {
            offset = (offset + 1).min(max_offset);
        }
        if scrolls && finger {
            let track = Rect::new(area.x + area.w - 5.0, area.y + 2.0, 4.0, (area.h - 4.0).max(0.0));
            glass::push(ui, glass::rounded(track, 2.0, glass::rgba(70, 92, 128, 0.18)));
            let thumb_h = (track.h * shown as f32 / total as f32).max(14.0).min(track.h);
            let thumb_y = track.y + (track.h - thumb_h) * offset as f32 / max_offset.max(1) as f32;
            glass::push(ui, glass::rounded(Rect::new(track.x, thumb_y, track.w, thumb_h), 2.0, glass::INK_FAINT));
        } else if scrolls {
            let up = Rect::new(area.x + area.w - row_h, area.y, row_h, row_h);
            let down = Rect::new(up.x, area.y + area.h - row_h, row_h, row_h);
            if touch_arrow(ui, SCROLL_UP_ID, up, -1.0) {
                offset = offset.saturating_sub(self.menu_page_rows);
            }
            if touch_arrow(ui, SCROLL_DOWN_ID, down, 1.0) {
                offset = (offset + self.menu_page_rows).min(max_offset);
            }
            let track = Rect::new(up.x + row_h / 2.0 - 2.0, up.y + row_h + 6.0, 4.0, (down.y - up.y - row_h - 12.0).max(0.0));
            // pB: a tap or drag on the track's column jumps there (a long menu in one move)
            let column = Rect::new(up.x, track.y, row_h, track.h);
            let grab = if track.h > 8.0 { Some(ui.interact(SCROLL_THUMB_ID, column)) } else { None };
            if grab.is_some_and(|g| g.clicked() || (g.hovered() && ui.ctx.mouse_down)) {
                let t = ((ui.ctx.mouse_y - track.y) / track.h).clamp(0.0, 1.0);
                offset = ((t * max_offset as f32).round() as usize).min(max_offset);
                let sel = self.dialog.selected_menu_index;
                if sel < offset || sel >= offset + shown {
                    self.dialog.selected_menu_index = offset;
                }
            }
            if track.h > 8.0 {
                glass::push(ui, glass::rounded(track, 2.0, glass::rgba(70, 92, 128, 0.22)));
                let thumb_h = (track.h * shown as f32 / total as f32).max(12.0);
                let thumb_y = track.y + (track.h - thumb_h) * offset as f32 / max_offset.max(1) as f32;
                glass::push(ui, glass::rounded(Rect::new(track.x, thumb_y, track.w, thumb_h), 2.0, glass::INK_FAINT));
            }
        }
        self.dialog.menu_scroll_offset = offset;
        let mut submit = false;
        let mut star_tapped: Option<u8> = None;
        for idx in offset..(offset + shown).min(total) {
            let (col, line) = ((idx - offset) / rows, (idx - offset) % rows);
            let r = Rect::new(list.x + col as f32 * (col_w + TOUCH_GAP), list.y + line as f32 * (row_h + TOUCH_ROW_GAP), col_w, row_h);
            // fx3 (rv3 W7): a favourite's star at the row's right end: a tap on it toggles the favourite (its own
            // answer), not the row
            let star = self.dialog.menu_stars.get(idx).copied().flatten();
            let star_r = star.map(|_| Rect::new(r.x + r.w - row_h, r.y, row_h, row_h));
            let on_star = star_r.is_some_and(|sr| {
                let (mx, my) = (ui.ctx.mouse_x, ui.ctx.mouse_y);
                mx >= sr.x && mx < sr.x + sr.w && my >= sr.y && my < sr.y + sr.h
            });
            let response = ui.interact(menu_row_id(idx), r);
            if response.hovered() {
                ui.any_interactive_hovered = true;
            }
            let picked = idx == self.dialog.selected_menu_index;
            glass::row(ui, r, picked);
            let label = draw::strip_color_codes(&self.dialog.menu_items[idx]);
            let star_w = star_r.map_or(0.0, |sr| sr.w);
            let label = glass::fit(ui, label.trim(), r.w - 36.0 - star_w, glass::BODY);
            let ink = if picked { glass::INK } else { glass::INK_SOFT };
            glass::text(ui, r.x + 18.0, glass::baseline_in(ui, r, glass::BODY), &label, ink, glass::BODY);
            if let (Some(st), Some(sr)) = (star, star_r) {
                let hit = ui.interact(WidgetId(MENU_STAR_BASE + ((idx - offset) as u32).min(23)), sr);
                draw_star(ui, sr, st.on);
                if hit.clicked() {
                    star_tapped = Some(st.reply);
                }
            }
            if on_star {
                continue;
            }
            if response.clicked() || response.double_clicked() {
                self.dialog.selected_menu_index = idx;
            }
            submit |= response.double_clicked() || (response.clicked() && one_tap);
        }
        if let Some(choice) = star_tapped {
            events.push(GameEvent::RequestNpcMenuSelect { npc_id: self.dialog.npc_id, choice });
            self.dialog.close_menu();
            return events;
        }
        if submit {
            events.push(GameEvent::RequestNpcMenuSelect {
                npc_id: self.dialog.npc_id,
                choice: self.dialog.menu_choice(self.dialog.selected_menu_index),
            });
            self.dialog.close_menu();
        }
        events
    }

    /// iOS: the deal popup in the glass look: a sheet over the dock with Buy and Sell, and the ✕ (sb: no Cancel too)
    fn build_touch_deal(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        use crate::glass;
        let mut events = Vec::new();
        let (left, right) = self.touch_lane(ui);
        let w = (right - left).min(560.0);
        let x = (left + (right - left - w) / 2.0).floor();
        let pad = TOUCH_PAD;
        let bh = ui.touch_min().max(52.0).ceil();
        let h = (glass::header_height(ui) + 1.5 + pad + glass::line(ui, glass::BODY) + 2.0 * TOUCH_GAP + bh + pad).ceil();
        let y = ui.ctx.screen_height - TOUCH_BOTTOM - h;
        let rect = Rect::new(x, y, w, h);
        let x_rect = glass::close_rect(rect, ui.touch_min().max(44.0));
        // the window over the ✕ too, where it reaches past the sheet
        let window = Rect::new(x, x_rect.y, x_rect.x + x_rect.w - x, y + h - x_rect.y);
        ui.ensure_in_z_order_with(NPC_DEAL_WINDOW_ID, WindowOrder::Foreground);
        ui.window_fixed(NPC_DEAL_WINDOW_ID, window.w, window.h, window.x, window.y);
        ui.interact(NPC_DEAL_WINDOW_ID, window);
        let npc_id = self.dialog.npc_id;
        let title = self
            .touch_name
            .as_ref()
            .filter(|(id, _)| *id == npc_id)
            .map_or("Shop".to_string(), |(_, name)| name.clone());
        let title = glass::fit_bold(ui, &title, w - 140.0, glass::TITLE);
        let body = glass::sheet_moving(ui, rect, &title, glass::key_of("npc talk", 0), nostalre_ui::motion::Motion::Rise);
        let message = "Would you like to buy or sell?";
        glass::text(
            ui,
            x + pad,
            glass::baseline(ui, body.y + pad, glass::BODY),
            message,
            glass::INK,
            glass::BODY,
        );
        let btn_y = body.y + pad + glass::line(ui, glass::BODY) + 2.0 * TOUCH_GAP;
        // sb (ta's finding 22): two answers, one of them the main one, and one way out (the ✕; B on a controller):
        // before, Buy and Sell were both blue and a Cancel stood beside the ✕
        let btn_w = ((w - 2.0 * pad - TOUCH_GAP) / 2.0).floor();
        let slot = |i: f32| Rect::new(x + pad + i * (btn_w + TOUCH_GAP), btn_y, btn_w, bh);
        let buy = glass::button(ui, BUY_BTN_ID, slot(0.0), "Buy", glass::Kind::Primary);
        let sell = glass::button(ui, SELL_BTN_ID, slot(1.0), "Sell", glass::Kind::Secondary);
        let x_tapped = glass::close(ui, DEAL_CLOSE_X_ID, x_rect);

        self.deal_choice = self.deal_choice.min(1);
        if ui.ctx.key_left {
            self.deal_choice = self.deal_choice.saturating_sub(1);
        }
        if ui.ctx.key_right {
            self.deal_choice = (self.deal_choice + 1).min(1);
        }
        if ui.ctx.pad_labels {
            crate::helper::focus_ring(ui, slot(self.deal_choice as f32));
        }
        let chosen = if buy {
            Some(0)
        } else if sell {
            Some(1)
        } else if x_tapped {
            Some(2)
        } else {
            ui.ctx.key_enter.then_some(self.deal_choice)
        };
        if let Some(choice) = chosen {
            if choice < 2 {
                events.push(GameEvent::RequestNpcDealType {
                    npc_id,
                    deal_type: choice as u8,
                });
            }
            self.dialog.close();
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_line_breaks_join_within_a_paragraph() {
        let kafra = "Welcome to the\nKafra Corporation.\nThe Kafra services\nare always on your side.\nHow may I assist you?";
        assert_eq!(join_lines(kafra), "Welcome to the Kafra Corporation. The Kafra services are always on your side. How may I assist you?");
        // an empty line, a list, a "label: value" line and a tag keep their breaks
        assert_eq!(join_lines("One\n\nTwo"), "One\n\nTwo");
        assert_eq!(join_lines("Pick one:\n- Red\n- Blue"), "Pick one:\n- Red\n- Blue");
        assert_eq!(join_lines("Save point\nCost: 50 z\nok"), "Save point\nCost: 50 z\nok");
        assert_eq!(join_lines("Steps\n1. Go\n2. Come back"), "Steps\n1. Go\n2. Come back");
        assert_eq!(join_lines("Bring me\n<ITEM>Jellopy<INFO>909</INFO></ITEM>"), "Bring me\n<ITEM>Jellopy<INFO>909</INFO></ITEM>");
        assert_eq!(join_lines("^0000FFBlue^000000 words\nand more"), "^0000FFBlue^000000 words and more");
        assert_eq!(join_lines(""), "");
    }

    #[test]
    fn a_menu_shows_up_to_seven_choices_landscape_and_eight_upright_before_it_scrolls() {
        // a Kafra's six under five lines of text: all six show (the text gives way), not four
        // fx2 (rv2 F3): a Kafra's six with room for five rows, landscape: two columns of three
        assert!(two_short_columns(true, false, 6, 5, 480.0));
        assert!(!two_short_columns(false, false, 6, 5, 480.0));
        assert!(!two_short_columns(true, false, 5, 5, 480.0));
        assert!(!two_short_columns(true, true, 9, 5, 480.0));
        assert!(!two_short_columns(true, false, 6, 5, 300.0));
        assert_eq!(menu_rows(6, 4, TOUCH_MENU_ROWS.0, 9, 0), 6);
        assert_eq!(menu_rows(10, 2, TOUCH_MENU_ROWS.0, 9, 0), 7);
        assert_eq!(menu_rows(10, 2, TOUCH_MENU_ROWS.1, 9, 0), 8);
        // never more than the box holds, and more where the whole text leaves the room
        assert_eq!(menu_rows(10, 2, TOUCH_MENU_ROWS.1, 5, 0), 5);
        assert_eq!(menu_rows(10, 9, TOUCH_MENU_ROWS.0, 9, 0), 9);
        assert_eq!(menu_rows(2, 0, TOUCH_MENU_ROWS.0, 1, 0), 1);
    }

    /// fx3 (rv3 W7): a tap on a row's star answers the star's row (the script toggles the favourite), not the row
    #[test]
    fn a_tap_on_a_star_toggles_the_favourite() {
        let mut npc = NpcDialog::new();
        let items = ["#tab*#Towns (2)", "#fav#Alberta", "#star#", "#fav*#Geffen", "#star#", "Cancel"];
        npc.dialog.show_menu(9, items.iter().map(|s| s.to_string()).collect());
        let area = Rect::new(100.0, 100.0, 400.0, 300.0);
        let row_h = 50.0;
        // the list starts a tab row lower; Geffen is the second row; its star at the right end
        let y = area.y + row_h + TOUCH_ROW_GAP + row_h + TOUCH_ROW_GAP + row_h / 2.0;
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut state = StateCache::new();
        ctx.mouse_x = area.x + area.w - row_h / 2.0;
        ctx.mouse_y = y;
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            npc.build_touch_menu(&mut ui, area, 4, row_h);
        }
        ctx.mouse_clicked = true;
        let events = {
            let mut ui = test_frame(&mut ctx, &mut state);
            npc.build_touch_menu(&mut ui, area, 4, row_h)
        };
        assert!(
            events.iter().any(|e| matches!(e, GameEvent::RequestNpcMenuSelect { npc_id: 9, choice: 5 })),
            "the star's answer (row 5), not Geffen's (4): {events:?}"
        );
    }

    #[test]
    fn short_menus_answer_on_one_tap_and_have_no_letter_strip() {
        let mut npc = NpcDialog::new();
        npc.dialog.menu_items = (0..6).map(|i| format!("Choice {i}")).collect();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut state = StateCache::new();
        {
            let ui = test_frame(&mut ctx, &mut state);
            assert!(npc.one_tap(&ui));
        }
        ctx.pad_labels = true;
        {
            let ui = test_frame(&mut ctx, &mut state);
            assert!(!npc.one_tap(&ui), "a controller keeps A / OK");
        }
        ctx.pad_labels = false;
        npc.dialog.menu_items = (0..13).map(|i| format!("Choice {i}")).collect();
        {
            let ui = test_frame(&mut ctx, &mut state);
            assert!(!npc.one_tap(&ui), "a long list is browsed: pick, then OK");
        }
        assert!(LETTERS_MIN >= 12 && ONE_TAP_MAX <= LETTERS_MIN);
    }
    use crate::InGameWindow;
    use crate::game::chat_window::CHAT_WINDOW_ID;
    use crate::game::inventory_window::INV_WINDOW_ID;
    use crate::game::minimap_window::MINIMAP_WINDOW_ID;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn tab_keys_turn_tabs_while_a_hud_button_keeps_the_focus() {
        use nostalre_ui::context::PhysicalKeyCode as KeyCode;
        let mut npc = NpcDialog::new();
        let items = ["#tab#Recent (1)", "#tab*#Towns (2)", "#tab#Fields (9)", "Alberta", "Geffen", "Cancel"];
        npc.dialog.show_menu(100, items.iter().map(|s| s.to_string()).collect());
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pressed_codes.push(KeyCode::BracketRight);
        let mut ui = test_frame(&mut ctx, &mut state);
        // the quest tracker was tapped earlier ("take me there"): it holds the focus, not the keyboard
        ui.set_focus(crate::hud::quest::TRACKER_ID);
        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { npc_id: 100, choice: 3 }]), "{events:?}");
    }

    #[test]
    fn tab_keys_answer_the_next_tab_and_rows_keep_their_answers() {
        use nostalre_ui::context::PhysicalKeyCode as KeyCode;
        let mut npc = NpcDialog::new();
        let items = ["#tab#Recent (1)", "#tab*#Towns (2)", "#tab#Fields (9)", "Alberta", "Geffen", "Cancel"];
        npc.dialog.show_menu(100, items.iter().map(|s| s.to_string()).collect());
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pressed_codes.push(KeyCode::BracketRight);
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { npc_id: 100, choice: 3 }]), "{events:?}");

        npc.dialog.show_menu(100, items.iter().map(|s| s.to_string()).collect());
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pressed_codes.push(KeyCode::BracketLeft);
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { choice: 1, .. }]), "{events:?}");

        // Down then Enter: Geffen, the server's 5th row
        npc.dialog.show_menu(100, items.iter().map(|s| s.to_string()).collect());
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { choice: 5, .. }]), "{events:?}");
    }

    #[test]
    fn the_letter_strip_has_each_first_letter_once_with_its_first_row() {
        let mut npc = NpcDialog::new();
        let items = ["Alberta", "Al De Baran", "^0000ffBeta^000000", "4th Floor", "Comodo"];
        npc.dialog.show_menu(1, items.iter().map(|s| s.to_string()).collect());
        assert_eq!(npc.menu_letters(), vec![('A', 0), ('B', 2), ('#', 3), ('C', 4)]);
    }

    #[test]
    fn page_keys_and_letters_jump_through_a_long_menu() {
        use nostalre_ui::context::PhysicalKeyCode as KeyCode;
        let mut npc = NpcDialog::new();
        let mut items: Vec<String> = (1..=40).map(|i| format!("Alpha {i}")).collect();
        items.push("^0000ffBeta^000000 town".to_string());
        items.push("Gamma".to_string());
        npc.dialog.show_menu(100, items);
        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pressed_codes.push(KeyCode::PageDown);
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.selected_menu_index, MENU_VISIBLE_ROWS);
        assert!(npc.dialog.menu_scroll_offset > 0, "the list follows the pick");

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.typed_chars.push('b');
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.selected_menu_index, 40);

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.typed_chars.push('A');
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.selected_menu_index, 0, "wraps to the first A");

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pressed_codes.push(KeyCode::PageUp);
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.selected_menu_index, 0);
    }

    #[test]
    fn enter_triggers_next() {
        let mut npc = NpcDialog::new();
        npc.dialog.open_text(100, "Hello");
        npc.dialog.wait_for_next(100);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);

        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            GameEvent::RequestNpcNext { npc_id: 100 }
        ));
        assert_eq!(npc.dialog.state, NpcDialogState::DisplayingText);
    }

    #[test]
    fn clicking_a_link_opens_what_it_points_at() {
        let mut npc = NpcDialog::new();
        npc.dialog.open_text(
            100,
            "Bring <ITEM>[Knife]<INFO>1201</INFO></ITEM> to the <NAVI>[Tool Shop]<INFO>alberta,98,154,0,000,0</INFO></NAVI>.",
        );
        let mut state = StateCache::new();
        let frame =
            |state: &mut StateCache, npc: &mut NpcDialog, ctx: &mut UiContext| -> Vec<GameEvent> {
                let mut character = Character::new();
                let data = DataTable::new();
                let mut ui = test_frame(ctx, state);
                let z = ui.get_z_order();
                ui.compute_hovered_window(&z);
                npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
            };
        let mut idle = UiContext::new(800.0, 600.0);
        assert!(frame(&mut state, &mut npc, &mut idle).is_empty());

        let click_link = |state: &mut StateCache, npc: &mut NpcDialog, link: usize| {
            let run = npc
                .say_text
                .layout
                .runs
                .iter()
                .find(|r| r.kind == RunKind::Link(link))
                .unwrap()
                .clone();
            let mut click = UiContext::new(800.0, 600.0);
            click.mouse_x = DIALOG_DEFAULT_X + PADDING + run.x + run.width / 2.0;
            click.mouse_y = DIALOG_DEFAULT_Y
                + PADDING
                + run.line as f32 * TEXT_LINE_HEIGHT
                + TEXT_LINE_HEIGHT / 2.0;
            click.mouse_clicked = true;
            frame(state, npc, &mut click)
        };
        assert!(matches!(
            click_link(&mut state, &mut npc, 0).as_slice(),
            [GameEvent::ShowItemInfoDirect { item }] if item.item_id == 1201
        ));
        assert!(matches!(
            click_link(&mut state, &mut npc, 1).as_slice(),
            [GameEvent::NavigationGuide { navigation }] if navigation.map == "alberta"
        ));
        assert!(npc.dialog.is_open());
    }

    #[test]
    fn escape_cancels_menu() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_menu(100, vec!["Buy".into(), "Sell".into()]);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);

        assert!(npc.wants_escape(&ctx));
        let events = npc.on_escape(&mut ctx);
        assert_eq!(events.len(), 1);
        match &events[0] {
            GameEvent::RequestNpcMenuSelect { npc_id, choice } => {
                assert_eq!(*npc_id, 100);
                assert_eq!(*choice, 255);
            }
            other => panic!("expected RequestNpcMenuSelect, got {other:?}"),
        }
        assert!(!npc.dialog.is_open());
    }

    #[test]
    fn escape_in_a_submenu_answers_its_back_row_and_the_letters_skip_it() {
        // wg: the warper's Glast Heim floors: B / Escape go back to the dungeons, not out of the dialog
        let mut npc = NpcDialog::new();
        let items = ["#tab*#Dungeons (2)", "#back#Back to Dungeons", "Castle 1", "Churchyard", "Cancel"];
        npc.dialog.show_menu(100, items.iter().map(|s| s.to_string()).collect());
        assert_eq!(npc.menu_letters(), vec![('C', 1)]);
        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);
        let events = npc.on_escape(&mut ctx);
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { npc_id: 100, choice: 2 }]), "{events:?}");
        // the group list (no Back row): Escape answers the script's own Cancel row (ux: the row is the dialog's
        // Cancel; 3rd of the server's rows)
        npc.dialog.show_menu(100, vec!["#tab*#Dungeons (2)".into(), "Glast Heim".into(), "Cancel".into()]);
        let events = npc.on_escape(&mut ctx);
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { npc_id: 100, choice: 3 }]), "{events:?}");
        assert!(!npc.dialog.is_open());
    }

    #[test]
    fn escape_on_a_next_only_page_leaves_through_the_menu_after_it() {
        // d57: the Mercenary Recruiter's first page (only Next) did not close with B / Escape
        let mut npc = NpcDialog::new();
        npc.dialog.open_text(100, "[Mercenary Recruiter]\nAdventuring alone?");
        npc.dialog.wait_for_next(100);
        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);
        assert!(npc.wants_escape(&ctx));
        let events = npc.on_escape(&mut ctx);
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcNext { npc_id: 100 }]), "{events:?}");
        // the server's menu arrives: cancelled by the next frame, the dialog gone
        npc.dialog.show_menu(100, vec!["Hire a mercenary".into(), "Cancel".into()]);
        let mut state = StateCache::new();
        let mut uctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut uctx, &mut state);
        let events = npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert!(matches!(events.as_slice(), [GameEvent::RequestNpcMenuSelect { npc_id: 100, choice: 255 }]), "{events:?}");
        assert!(!npc.dialog.is_open());
    }

    #[test]
    fn a_map_change_closes_every_npc_window() {
        let mut npc = NpcDialog::new();
        // a Close showing
        npc.dialog.open_text(100, "[Warper]\nOff you go.");
        npc.dialog.wait_for_close();
        npc.close_on_map_change();
        assert!(!npc.dialog.is_open() && !npc.dialog.has_text() && !npc.dialog.close_button);
        // a menu up
        npc.dialog.open_text(101, "Where to?");
        npc.dialog.show_menu(101, vec!["Prontera".into(), "Izlude".into()]);
        npc.close_on_map_change();
        assert!(!npc.dialog.is_open() && npc.dialog.menu_items.is_empty());
        // text with Next
        npc.dialog.open_text(102, "Page one.");
        npc.dialog.wait_for_next(102);
        npc.close_on_map_change();
        assert!(!npc.dialog.is_open() && !npc.dialog.next_button);
        // an input, its typed text gone
        npc.dialog.wait_for_string_input(103);
        npc.string_input.text = "half typed".into();
        npc.close_on_map_change();
        assert!(!npc.dialog.is_open() && npc.string_input.text.is_empty());
        // the server's Close for the warping script arriving after the map change brings nothing back
        npc.dialog.open_text(100, "Off you go.");
        npc.close_on_map_change();
        if npc.dialog.is_open() {
            npc.dialog.wait_for_close();
        }
        assert!(!npc.dialog.is_open());
        // the same NPC talking again afterwards starts a fresh dialog
        npc.dialog.open_text(100, "Welcome back.");
        assert_eq!(npc.dialog.text, "Welcome back.");
    }

    #[test]
    fn escape_cancels_deal_type() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_deal_type(100);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut ctx = crate::BuildCtx::test(&mut character, &data);

        assert!(npc.wants_escape(&ctx));
        let events = npc.on_escape(&mut ctx);
        assert!(events.is_empty());
        assert!(!npc.dialog.is_open());
    }

    #[test]
    fn menu_with_many_items_keeps_scroll_offset_bounded() {
        let mut npc = NpcDialog::new();
        let items: Vec<String> = (1..=10).map(|i| format!("Item {i}")).collect();
        npc.dialog.show_menu(100, items);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);

        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.menu_scroll_offset, 0);
        assert_eq!(npc.dialog.selected_menu_index, 0);

        let mut ctx2 = UiContext::new(800.0, 600.0);
        ctx2.key_down = true;
        let mut ui2 = test_frame(&mut ctx2, &mut state);

        for _ in 0..6 {
            npc.build(&mut ui2, &mut crate::BuildCtx::test(&mut character, &data));
        }
        assert_eq!(npc.dialog.selected_menu_index, 6);
        assert_eq!(npc.dialog.menu_scroll_offset, 3);
    }

    #[test]
    fn menu_defaults_to_fixed_rect_and_drags_by_body_only() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_menu(100, vec!["Buy".into(), "Sell".into()]);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            state.extract_window_positions().get(&NPC_MENU_WINDOW_ID.0),
            Some(&[MENU_DEFAULT_X, MENU_DEFAULT_Y])
        );

        let mut press_body = UiContext::new(800.0, 600.0);
        press_body.mouse_x = 210.0;
        press_body.mouse_y = 400.0;
        press_body.mouse_clicked = true;
        press_body.mouse_down = true;
        let mut ui = test_frame(&mut press_body, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut drag = UiContext::new(800.0, 600.0);
        drag.mouse_x = 250.0;
        drag.mouse_y = 440.0;
        drag.mouse_down = true;
        let mut ui = test_frame(&mut drag, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            state.extract_window_positions().get(&NPC_MENU_WINDOW_ID.0),
            Some(&[MENU_DEFAULT_X + 40.0, MENU_DEFAULT_Y + 40.0])
        );

        let mut release = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut release, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut press_row = UiContext::new(800.0, 600.0);
        press_row.mouse_x = 340.0;
        press_row.mouse_y = 355.0;
        press_row.mouse_clicked = true;
        press_row.mouse_down = true;
        let mut ui = test_frame(&mut press_row, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));

        let mut drag_row = UiContext::new(800.0, 600.0);
        drag_row.mouse_x = 400.0;
        drag_row.mouse_y = 415.0;
        drag_row.mouse_down = true;
        let mut ui = test_frame(&mut drag_row, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            state.extract_window_positions().get(&NPC_MENU_WINDOW_ID.0),
            Some(&[MENU_DEFAULT_X + 40.0, MENU_DEFAULT_Y + 40.0]),
            "pressing a menu row must not drag the window"
        );
    }

    #[test]
    fn menu_row_stays_clickable_after_another_window_is_raised() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_menu(100, vec!["Buy".into(), "Sell".into()]);
        let mut state = StateCache::new();

        let frame = |state: &mut StateCache, npc: &mut NpcDialog, ctx: &mut UiContext| -> bool {
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ui = test_frame(ctx, state);
            let z = ui.get_z_order();
            ui.compute_hovered_window(&z);
            ui.window_at(INV_WINDOW_ID, 280.0, 240.0, 15.0, 190.0, 290.0);
            npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
            ui.any_hovered
        };

        let mut raise_inventory = UiContext::new(800.0, 600.0);
        raise_inventory.mouse_x = 300.0;
        raise_inventory.mouse_y = 500.0;
        raise_inventory.mouse_clicked = true;
        frame(&mut state, &mut npc, &mut raise_inventory);

        let mut click_row = UiContext::new(800.0, 600.0);
        click_row.mouse_x = 300.0;
        click_row.mouse_y = 330.0;
        click_row.mouse_clicked = true;
        let claimed = frame(&mut state, &mut npc, &mut click_row);
        assert_eq!(npc.dialog.selected_menu_index, 1);
        assert!(claimed, "the menu body must claim the pointer");
    }

    #[test]
    fn deal_type_keys_walk_the_buttons_and_enter_takes_one() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_deal_type(100);
        let mut state = StateCache::new();
        let mut frame = |keys: fn(&mut UiContext)| {
            let mut ctx = UiContext::new(800.0, 600.0);
            keys(&mut ctx);
            let mut character = Character::new();
            let data = DataTable::new();
            let mut ui = test_frame(&mut ctx, &mut state);
            npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
        };

        assert!(frame(|c| c.key_right = true).is_empty());
        let events = frame(|c| c.key_enter = true);
        assert!(
            matches!(
                events.as_slice(),
                [GameEvent::RequestNpcDealType {
                    npc_id: 100,
                    deal_type: 1
                }]
            ),
            "Right then Enter sells, got {events:?}"
        );
    }

    #[test]
    fn deal_type_buttons_work_under_a_raised_window() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_deal_type(100);
        let mut state = StateCache::new();

        let frame =
            |state: &mut StateCache, npc: &mut NpcDialog, ctx: &mut UiContext| -> Vec<GameEvent> {
                let mut character = Character::new();
                let data = DataTable::new();
                let mut ui = test_frame(ctx, state);
                let z = ui.get_z_order();
                ui.compute_hovered_window(&z);
                ui.window_at(CHAT_WINDOW_ID, 560.0, 200.0, 15.0, 0.0, 400.0);
                ui.window_at(MINIMAP_WINDOW_ID, 200.0, 200.0, 15.0, 600.0, 0.0);
                npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
            };

        let mut raise_chat = UiContext::new(800.0, 600.0);
        raise_chat.mouse_x = 50.0;
        raise_chat.mouse_y = 550.0;
        raise_chat.mouse_clicked = true;
        frame(&mut state, &mut npc, &mut raise_chat);

        let mut click_buy = UiContext::new(800.0, 600.0);
        click_buy.mouse_x = 410.0;
        click_buy.mouse_y = 500.0;
        click_buy.mouse_clicked = true;
        let events = frame(&mut state, &mut npc, &mut click_buy);
        assert!(
            matches!(
                events.as_slice(),
                [GameEvent::RequestNpcDealType {
                    npc_id: 100,
                    deal_type: 0
                }]
            ),
            "expected a buy deal type, got {events:?}"
        );
    }

    #[test]
    fn double_clicking_a_menu_row_selects_it_and_replies() {
        let mut npc = NpcDialog::new();
        npc.dialog.show_menu(100, vec!["Buy".into(), "Sell".into()]);

        let mut state = StateCache::new();

        let frame =
            |state: &mut StateCache, npc: &mut NpcDialog, ctx: &mut UiContext| -> Vec<GameEvent> {
                let mut character = Character::new();
                let data = DataTable::new();
                let mut ui = test_frame(ctx, state);
                let z = ui.get_z_order();
                ui.compute_hovered_window(&z);
                npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data))
            };

        let mut idle = UiContext::new(800.0, 600.0);
        frame(&mut state, &mut npc, &mut idle);

        let mut double_click = UiContext::new(800.0, 600.0);
        double_click.mouse_x = 300.0;
        double_click.mouse_y = 330.0;
        double_click.mouse_clicked = true;
        double_click.mouse_double_clicked = true;
        let events = frame(&mut state, &mut npc, &mut double_click);

        assert!(
            matches!(
                events.as_slice(),
                [GameEvent::RequestNpcMenuSelect {
                    npc_id: 100,
                    choice: 2
                }]
            ),
            "expected the second entry to be picked, got {events:?}"
        );
        assert!(!npc.dialog.is_open());
    }

    #[test]
    fn menu_mouse_wheel_scrolls_and_persists() {
        let mut npc = NpcDialog::new();
        let items: Vec<String> = (1..=10).map(|i| format!("Item {i}")).collect();
        npc.dialog.show_menu(100, items);

        let mut character = Character::new();
        let data = DataTable::new();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        npc.build(&mut ui, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(npc.dialog.menu_scroll_offset, 0);

        let mut ctx2 = UiContext::new(800.0, 600.0);
        ctx2.mouse_x = 300.0;
        ctx2.mouse_y = 340.0;
        ctx2.scroll_delta = -1.0; // scroll down
        let mut ui2 = test_frame(&mut ctx2, &mut state);
        npc.build(&mut ui2, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            npc.dialog.menu_scroll_offset, 1,
            "mouse wheel should scroll down"
        );

        let mut ctx3 = UiContext::new(800.0, 600.0);
        let mut ui3 = test_frame(&mut ctx3, &mut state);
        npc.build(&mut ui3, &mut crate::BuildCtx::test(&mut character, &data));
        assert_eq!(
            npc.dialog.menu_scroll_offset, 1,
            "scroll offset must persist across frames"
        );
    }
}
