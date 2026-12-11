use crate::Window;
use crate::glass;
use crate::helper::window_chrome;
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

// login_interface/win_make2.bmp, compact 150x286
const WIN_W: f32 = 150.0;
const HEADER_H: f32 = 17.0;
const CONTENT_H: f32 = 240.0;
const FOOTER_H: f32 = 29.0;
const WIN_H: f32 = HEADER_H + CONTENT_H + FOOTER_H;
const NAME_X: f32 = 40.0;
const NAME_Y: f32 = 142.0;
const NAME_W: f32 = 96.0;
const NAME_H: f32 = 18.0;
const PREVIEW_X: f32 = 40.0;
const PREVIEW_Y: f32 = -10.0;
const PREVIEW_ANCHOR_X: f32 = 32.0;
const PREVIEW_ANCHOR_Y: f32 = 115.0;
const STYLE_Y: f32 = 185.0;
const COLOR_Y: f32 = 225.0;
const ARROW_L_X: f32 = 15.0;
const ARROW_R_X: f32 = 125.0;

const ARROW_W: f32 = 13.0;
const ARROW_H: f32 = 13.0;

const BTN_W: f32 = 42.0;
const BTN_H: f32 = 20.0;
const BTN_BOTTOM: f32 = 4.0;
const MAKE_RIGHT: f32 = 50.0;
const CANCEL_RIGHT: f32 = 4.0;

const NAME_MAX_LEN: usize = 23;
const HEAD_MIN: u16 = 1;
const HEAD_MAX: u16 = 25;
/// A Doram's hair styles: its own files 1 to 10 (`도람족/머리통`, sprite_path.rs `DORAM_HEADS`)
const DORAM_HEAD_MAX: u16 = 10;
const HAIR_COLOR_COUNT: u16 = 9;

pub const CHAR_CREATE_WINDOW_ID: WidgetId = WidgetId(4500);
const NAME_ID: WidgetId = WidgetId(4501);
const STYLE_L_ID: WidgetId = WidgetId(4502);
const STYLE_R_ID: WidgetId = WidgetId(4503);
const COLOR_L_ID: WidgetId = WidgetId(4504);
const MAKE_ID: WidgetId = WidgetId(4505);
const CANCEL_ID: WidgetId = WidgetId(4506);
const COLOR_R_ID: WidgetId = WidgetId(4507);
const JOB_ID: WidgetId = WidgetId(4509);
const SEX_ID: WidgetId = WidgetId(4510);
/// iOS: the race and sex as two-way choices; 4509 and 4510 are Human and Male, these Doram and Female
const DORAM_ID: WidgetId = WidgetId(4511);
const FEMALE_ID: WidgetId = WidgetId(4512);
/// fx3 (N4): Random (hair style and colour), and the colour dots `COLOUR_DOT_ID + i`
const RANDOM_ID: WidgetId = WidgetId(4513);
const COLOUR_DOT_ID: WidgetId = WidgetId(4520);

/// fx3 (N4): the nine hair colours as dots, kRO's palette order (the default, blonde, purple, brown, green, blue,
/// white, black, red); the default is each style's own colour, drawn as a dark brown
const HAIR_DOTS: [[f32; 4]; 9] = [
    crate::glass::rgba(92, 62, 44, 1.0),
    crate::glass::rgba(236, 200, 96, 1.0),
    crate::glass::rgba(150, 96, 196, 1.0),
    crate::glass::rgba(196, 116, 56, 1.0),
    crate::glass::rgba(92, 172, 84, 1.0),
    crate::glass::rgba(76, 128, 220, 1.0),
    crate::glass::rgba(236, 236, 240, 1.0),
    crate::glass::rgba(40, 40, 48, 1.0),
    crate::glass::rgba(212, 60, 52, 1.0),
];

pub const JOB_NOVICE: u16 = 0;
pub const JOB_SUMMONER: u16 = 4218;
const CHOICE_W: f32 = 56.0;
const CHOICE_H: f32 = 16.0;

const WIN2_TEXTURE: &str = nostalre_resources::ui::login::WIN_MAKE2;
const NAME_EDIT_TEXTURE: &str = nostalre_resources::ui::login::NAME_EDIT;
const ARROW_L_TEXTURE: &str = nostalre_resources::ui::SCROLL1LEFT;
const ARROW_R_TEXTURE: &str = nostalre_resources::ui::SCROLL1RIGHT;

const MAKE_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_MAKE,
    hover: nostalre_resources::ui::BTN_MAKE_A,
    pressed: nostalre_resources::ui::BTN_MAKE_B,
};
const CANCEL_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_CANCEL,
    hover: nostalre_resources::ui::BTN_CANCEL_A,
    pressed: nostalre_resources::ui::BTN_CANCEL_B,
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

const ERROR_COLOR: [f32; 4] = [0.8, 0.2, 0.2, 1.0];

pub struct CharCreateWindow {
    pub name: TextInput,
    pub slot: u8,
    pub hair_style: u16,
    pub hair_color: u16,
    pub error_message: Option<String>,
    pub has_grf_textures: bool,
    /// Starting job, chosen per character: Novice (Human) or Summoner (Doram).
    pub job: u16,
    /// 0 female, 1 male.
    pub sex: u8,
    win_origin: (f32, f32),
    /// iOS: drawn as a glass sheet at the HUD's scale (a large preview, big choices, arrows and buttons)
    pub glass: bool,
    /// Where the preview sprite stands this frame and its scale
    preview: ([f32; 2], f32),
    /// fe: a controller's focus (the D-pad moves it, A takes it): the stop it is on
    pad: PadStop,
    /// fx3 (N6): the first launch (no character yet): titled "Create your character", no Cancel
    pub first: bool,
    /// fx3 (N1): the glass sheet's parts as laid out last (tests, sims)
    pub rects: CreateRects,
}

/// fe: where a controller's focus can be on the glass New Character, top to bottom. Left / Right change the row's
/// value (Human or Doram, Male or Female, the hair's style and colour) or, on the buttons, pick Cancel or Create
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadStop {
    Race,
    Sex,
    Name,
    Hair,
    Colour,
    Cancel,
    Create,
}

impl PadStop {
    /// The stop a D-pad press goes to from here (`dx` Left -1 / Right 1, `dy` Up -1 / Down 1); None when the press
    /// changes the row's value instead (Left / Right on a choice row) or there is nowhere to go
    pub fn moved(self, dx: i32, dy: i32) -> Option<PadStop> {
        use PadStop::*;
        const ROWS: [PadStop; 6] = [Race, Sex, Name, Hair, Colour, Create];
        if dy != 0 {
            let row = ROWS.iter().position(|s| *s == if self == Cancel { Create } else { self })? as i32;
            let to = (row + dy).clamp(0, ROWS.len() as i32 - 1) as usize;
            return (to as i32 != row).then_some(ROWS[to]);
        }
        match (self, dx) {
            (Cancel, 1) => Some(Create),
            (Create, -1) => Some(Cancel),
            _ => None,
        }
    }
}

impl CharCreateWindow {
    /// The window for `slot`, its sex starting from the account's.
    pub fn new(slot: u8, account_sex: u8) -> Self {
        Self {
            name: TextInput::new(NAME_MAX_LEN, false),
            slot,
            hair_style: HEAD_MIN,
            hair_color: 0,
            error_message: None,
            has_grf_textures: false,
            job: JOB_NOVICE,
            sex: account_sex,
            win_origin: (0.0, 0.0),
            glass: nostalre_resources::platform::handheld(),
            preview: ([0.0, 0.0], 1.0),
            pad: PadStop::Name,
            first: false,
            rects: CreateRects::default(),
        }
    }

    /// fe: the controller's focus (tests, sims)
    pub fn pad_stop(&self) -> PadStop {
        self.pad
    }

    /// How much larger than the game's own size the preview sprite is drawn
    pub fn preview_scale(&self) -> f32 {
        if self.glass { self.preview.1 } else { 1.0 }
    }

    /// Screen-space feet anchor for the rotating preview sprite.
    pub fn preview_anchor(&self) -> [f32; 2] {
        if self.glass {
            return self.preview.0;
        }
        [
            self.win_origin.0 + PREVIEW_X + PREVIEW_ANCHOR_X,
            self.win_origin.1 + HEADER_H + PREVIEW_Y + PREVIEW_ANCHOR_Y,
        ]
    }

    /// The last hair style the chosen race has
    fn head_max(&self) -> u16 {
        if self.job == JOB_SUMMONER { DORAM_HEAD_MAX } else { HEAD_MAX }
    }

    /// Picks the race (Novice: Human, Summoner: Doram); the hair style is kept within the race's styles
    fn set_job(&mut self, job: u16) {
        self.job = job;
        self.hair_style = self.hair_style.min(self.head_max());
    }

    fn cycle_head(&mut self, delta: i32) {
        let span = (self.head_max() - HEAD_MIN + 1) as i32;
        let cur = (self.hair_style - HEAD_MIN) as i32;
        self.hair_style = HEAD_MIN + (cur + delta).rem_euclid(span) as u16;
    }

    /// fx3 (N4): Random: a hair style and colour from `seed` (any number: the frame's time), never the same pair
    pub fn randomize(&mut self, seed: u32) {
        // a small integer hash (the frame time's bits spread)
        let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        let styles = (self.head_max() - HEAD_MIN + 1) as u32;
        let before = (self.hair_style, self.hair_color);
        self.hair_style = HEAD_MIN + (x % styles) as u16;
        self.hair_color = ((x / styles) % HAIR_COLOR_COUNT as u32) as u16;
        if (self.hair_style, self.hair_color) == before {
            self.cycle_color(1);
        }
    }

    fn cycle_color(&mut self, delta: i32) {
        let n = HAIR_COLOR_COUNT as i32;
        self.hair_color = (self.hair_color as i32 + delta).rem_euclid(n) as u16;
    }

    fn try_submit(&mut self, submit: bool, events: &mut Vec<GameEvent>) {
        if !submit {
            return;
        }
        if self.name.text.trim().is_empty() {
            self.error_message = Some("Please enter a name.".into());
        } else if let Some(why) = name_problem(&self.name.text) {
            self.error_message = Some(why.into());
        } else {
            events.push(GameEvent::RequestMakeCharacter {
                name: self.name.text.clone(),
                slot: self.slot,
                hair_style: self.hair_style,
                hair_color: self.hair_color,
                job: self.job,
                sex: self.sex,
            });
        }
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.glass {
            self.build_glass(ui, &mut events);
            return events;
        }
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let win = ui.window_account(CHAR_CREATE_WINDOW_ID, WIN_W, WIN_H, HEADER_H);
        self.win_origin = (win.x, win.y);
        let (ox, oy) = (win.x, win.y);
        let has_grf = self.has_grf_textures;
        let content_y = oy + HEADER_H;
        let footer_y = content_y + CONTENT_H;

        window_chrome::draw_titlebar(ui, ox, oy, WIN_W, HEADER_H, has_grf);
        ui.text(
            ox + 18.0,
            oy + 2.0 + ui.atlas.ascent,
            "New character",
            window_chrome::text_color(has_grf),
        );

        if has_grf {
            window_chrome::draw_textured_quad(ui, ox, content_y, WIN_W, CONTENT_H, WIN2_TEXTURE);
        } else {
            window_chrome::draw_container(ui, ox, content_y, WIN_W, CONTENT_H, has_grf);
        }
        window_chrome::draw_footer(ui, ox, footer_y, WIN_W, FOOTER_H, has_grf);

        let name_bg = if has_grf {
            TextInputBg::Texture(NAME_EDIT_TEXTURE)
        } else {
            TextInputBg::Default
        };
        let name_rect = Rect::new(ox + NAME_X, content_y + NAME_Y - NAME_H, NAME_W, NAME_H);
        ui.text_input(NAME_ID, name_rect, &mut self.name, name_bg);

        let style_l = Rect::new(
            ox + ARROW_L_X,
            content_y + STYLE_Y - ARROW_H,
            ARROW_W,
            ARROW_H,
        );
        let style_r = Rect::new(
            ox + ARROW_R_X,
            content_y + STYLE_Y - ARROW_H,
            ARROW_W,
            ARROW_H,
        );
        if ui.button(STYLE_L_ID, style_l, &ARROW_L_BTN, "<").clicked() {
            self.cycle_head(-1);
        }
        if ui.button(STYLE_R_ID, style_r, &ARROW_R_BTN, ">").clicked() {
            self.cycle_head(1);
        }
        let color_l = Rect::new(
            ox + ARROW_L_X,
            content_y + COLOR_Y - ARROW_H,
            ARROW_W,
            ARROW_H,
        );
        let color_r = Rect::new(
            ox + ARROW_R_X,
            content_y + COLOR_Y - ARROW_H,
            ARROW_W,
            ARROW_H,
        );
        if ui.button(COLOR_L_ID, color_l, &ARROW_L_BTN, "<").clicked() {
            self.cycle_color(-1);
        }
        if ui.button(COLOR_R_ID, color_r, &ARROW_R_BTN, ">").clicked() {
            self.cycle_color(1);
        }

        let race = if self.job == JOB_SUMMONER {
            "Doram"
        } else {
            "Human"
        };
        let job_rect = Rect::new(ox + 8.0, content_y + 4.0, CHOICE_W, CHOICE_H);
        if ui.text_button(JOB_ID, job_rect, race).clicked() {
            self.set_job(if self.job == JOB_SUMMONER {
                JOB_NOVICE
            } else {
                JOB_SUMMONER
            });
        }
        let sex = if self.sex == 1 { "Male" } else { "Female" };
        let sex_rect = Rect::new(
            ox + WIN_W - 8.0 - CHOICE_W,
            content_y + 4.0,
            CHOICE_W,
            CHOICE_H,
        );
        if ui.text_button(SEX_ID, sex_rect, sex).clicked() {
            self.sex = 1 - self.sex.min(1);
        }

        if let Some(msg) = &self.error_message {
            ui.text(
                ox + 8.0,
                content_y + NAME_Y + NAME_H + ui.atlas.line_height,
                msg,
                ERROR_COLOR,
            );
        }

        let btn_y = footer_y + FOOTER_H - BTN_BOTTOM - BTN_H;
        let make = Rect::new(ox + WIN_W - MAKE_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);
        let cancel = Rect::new(ox + WIN_W - CANCEL_RIGHT - BTN_W, btn_y, BTN_W, BTN_H);
        let submit = ui.button(MAKE_ID, make, &MAKE_BTN, "Make").clicked() || ui.ctx.key_enter;
        self.try_submit(submit, &mut events);
        if ui
            .button(CANCEL_ID, cancel, &CANCEL_BTN, "Cancel")
            .clicked()
            || ui.ctx.key_escape
        {
            events.push(GameEvent::CancelCreateCharacter);
        }
        ui.has_grf_textures = prev_grf;
        events
    }
}

/// fx3 (N1): where New character's parts go on the glass sheet, landscape (the character at the left, the choices at
/// the right) or upright (the character on top, full-width rows under it, the buttons pinned at the foot)
#[derive(Debug, Clone, Copy)]
pub struct CreateRects {
    pub stage: Rect,
    pub race: (Rect, Rect),
    /// The race's one line ("Human: every classic job...")
    pub race_note: Rect,
    pub sex: (Rect, Rect),
    /// The name's label (landscape; upright the placeholder says it)
    pub name_label: Option<Rect>,
    pub name: Rect,
    /// The refusal's reason, right under the name field
    pub message: Rect,
    pub hair_label: Rect,
    pub hair: Rect,
    pub colour_label: Rect,
    pub colour: Rect,
    pub cancel: Option<Rect>,
    pub create: Rect,
    /// fx3 (N4): Random, at the stage's top right
    pub random: Rect,
}

impl Default for CreateRects {
    fn default() -> Self {
        let z = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            stage: z,
            race: (z, z),
            race_note: z,
            sex: (z, z),
            name_label: None,
            name: z,
            message: z,
            hair_label: z,
            hair: z,
            colour_label: z,
            colour: z,
            cancel: None,
            create: z,
            random: z,
        }
    }
}

/// fx3 (N3): what the race choice means, one line under it
pub fn race_note(job: u16) -> &'static str {
    if job == JOB_SUMMONER {
        "Doram: cat folk, Summoner only. Starts in Lasagna."
    } else {
        "Human: every classic job. Starts at sea, bound for Izlude."
    }
}

/// fx3 (N1): New character's rects in `inner` (the sheet's body less its padding and hint row): `t` a control's
/// height, `l1` a small line's, `label_w` the widest row label's room, `button_w` Cancel's and Create's least width,
/// `cancel` whether there is a Cancel (not on a first launch)
pub fn create_rects(inner: Rect, upright: bool, t: f32, l1: f32, label_w: f32, button_w: f32, cancel: bool) -> CreateRects {
    let gap = 16.0;
    let mut r = CreateRects::default();
    let pair = |x: f32, y: f32, w: f32| {
        let tw = ((w - 6.0) / 2.0).floor();
        (Rect::new(x, y, tw, t), Rect::new(x + w - tw, y, tw, t))
    };
    if upright {
        // the buttons at the foot, each half the width
        let by = inner.y + inner.h - t;
        if cancel {
            let bw = ((inner.w - 12.0) / 2.0).floor();
            r.cancel = Some(Rect::new(inner.x, by, bw, t));
            r.create = Rect::new(inner.x + inner.w - bw, by, bw, t);
        } else {
            r.create = Rect::new(inner.x, by, inner.w, t);
        }
        // rows: race, its note (two lines), sex, name, the message, hair, colour
        let rows_h = 5.0 * t + 3.0 * l1;
        let stage_h = (inner.h * 0.34).floor().min(by - inner.y - rows_h - 6.0 * 8.0 - gap).max(t * 2.0);
        r.stage = Rect::new(inner.x, inner.y, inner.w, stage_h);
        let room = by - gap - (inner.y + stage_h + gap);
        let g = ((room - rows_h) / 6.0).clamp(4.0, 22.0).floor();
        let (x, w) = (inner.x, inner.w);
        let mut y = inner.y + stage_h + gap;
        r.race = pair(x, y, w);
        y += t + 4.0;
        r.race_note = Rect::new(x, y, w, 2.0 * l1);
        y += 2.0 * l1 + g;
        r.sex = pair(x, y, w);
        y += t + g;
        r.name = Rect::new(x, y, w, t);
        y += t;
        r.message = Rect::new(x, y, w, l1);
        y += l1 + g;
        r.hair_label = Rect::new(x, y, label_w, t);
        r.hair = Rect::new(x + label_w, y, w - label_w, t);
        y += t + g;
        r.colour_label = Rect::new(x, y, label_w, t);
        r.colour = Rect::new(x + label_w, y, w - label_w, t);
    } else {
        let stage_w = (inner.w * 0.36).clamp(220.0, 360.0).floor();
        r.stage = Rect::new(inner.x, inner.y, stage_w, inner.h);
        let x = inner.x + stage_w + gap;
        let w = inner.x + inner.w - x;
        let by = inner.y + inner.h - t;
        let bw = button_w.min(((w - 12.0) / 2.0).floor());
        r.create = Rect::new(x + w - bw, by, bw, t);
        r.cancel = cancel.then(|| Rect::new(x + w - 2.0 * bw - 12.0, by, bw, t));
        // race and sex side by side, the race's note, the name and its message, hair style and colour
        let rows_h = 4.0 * t + 2.0 * l1;
        let g = ((by - inner.y - rows_h - 8.0) / 5.0).clamp(6.0, 24.0).floor();
        let half = ((w - gap) / 2.0).floor();
        let mut y = inner.y;
        r.race = pair(x, y, half);
        r.sex = pair(x + w - half, y, half);
        y += t + 4.0;
        r.race_note = Rect::new(x, y, w, l1);
        y += l1 + g;
        r.name_label = Some(Rect::new(x, y, label_w, t));
        r.name = Rect::new(x + label_w, y, w - label_w, t);
        y += t;
        r.message = Rect::new(x + label_w, y, w - label_w, l1);
        y += l1 + g;
        r.hair_label = Rect::new(x, y, label_w, t);
        r.hair = Rect::new(x + label_w, y, w - label_w, t);
        y += t + g;
        r.colour_label = Rect::new(x, y, label_w, t);
        r.colour = Rect::new(x + label_w, y, w - label_w, t);
    }
    r
}

impl CharCreateWindow {
    /// iOS: New character as one glass sheet: the character large on a stage, Human or Doram (and what that means)
    /// and Male or Female as two-way choices, the name field, hair style and colour between big round arrows,
    /// Cancel and Create at the bottom. fx3 (N1): upright the character is on top and every row is full width
    fn build_glass(&mut self, ui: &mut UiFrame, events: &mut Vec<GameEvent>) {
        super::glass_backdrop(ui);
        let mut l = super::glass_layout(ui, 1000.0);
        let upright = crate::menu::narrow_screen(ui.ctx.screen_width, ui.ctx.screen_height);
        if upright {
            let overhang = (l.touch * 0.25).ceil();
            let h = (ui.ctx.screen_height - 16.0 - 2.0 * overhang).min(1100.0).floor();
            let w = (ui.ctx.screen_width - 2.0 * crate::menu::sheet_side(l.touch, true)).floor();
            l.sheet = glass::centred(ui.ctx.screen_width / 2.0, ui.ctx.screen_height / 2.0, w, h);
        }
        ui.window_fixed(CHAR_CREATE_WINDOW_ID, l.sheet.w, l.sheet.h, l.sheet.x, l.sheet.y);
        self.win_origin = (l.sheet.x, l.sheet.y);
        // fx3 (N6): the first launch is a welcome, with nothing to cancel back to
        let body = glass::sheet(ui, l.sheet, if self.first { "Create your character" } else { "New character" });
        let t = l.touch;
        let pad = 16.0;
        let mut inner = Rect::new(body.x + pad, body.y + pad, body.w - 2.0 * pad, body.h - 2.0 * pad);
        // fe: a controller: the D-pad moves a focus ring, A takes it, B goes back; a hint row along the foot says so
        let pad_mode = ui.ctx.pad_labels;
        let (pad_submit, pad_cancel) = if pad_mode { self.pad_keys(ui) } else { (false, false) };
        if pad_mode {
            use crate::pad_glyph::PadGlyph;
            let mut hints: Vec<(&[PadGlyph], &str)> = vec![
                (&[PadGlyph::Up, PadGlyph::Down], "Choose"),
                (&[PadGlyph::Left, PadGlyph::Right], "Change"),
                (&[PadGlyph::A], if self.pad == PadStop::Name { "Type a name" } else { "Select" }),
            ];
            if !self.first {
                hints.push((&[PadGlyph::B], "Back"));
            }
            let h = crate::glass_sheet::hint_bar_h(ui, inner.w, &hints, 2);
            crate::glass_sheet::hint_bar(ui, Rect::new(inner.x, inner.y + inner.h - h + 6.0, inner.w, h), &hints, 2);
            inner.h -= h;
        }
        let l1 = glass::line(ui, 1.0);
        let label_w = (glass::measure(ui, "Hair colour", glass::BODY) + 20.0).ceil();
        let button_w = (glass::measure_bold(ui, "Cancel", glass::TITLE) + 64.0).max(t * 2.6).ceil();
        let r = create_rects(inner, upright, t, l1, label_w, button_w, !self.first);
        self.rects = r;
        let mut rings: Vec<(PadStop, Rect)> = Vec::new();

        // the stage: the character large, turning, on a soft floor; under it what it is (N5: not the controls again)
        let stage = r.stage;
        glass::row(ui, stage, false);
        let summary_h = l1 + 14.0;
        let cx = (stage.x + stage.w / 2.0).floor();
        let floor = (stage.y + (stage.h - summary_h) * 0.84).floor();
        let scale = ((stage.h - summary_h) * 0.72 / 105.0).clamp(1.0, 2.8);
        self.preview = ([cx, floor], scale);
        super::floor_shadow(ui, cx, floor, (44.0 * scale).min(stage.w * 0.8));
        // fx3 (N4): Random, a small button at the stage's top right
        let rw = (glass::measure_bold(ui, "Random", 1.0) + 28.0).ceil();
        let random_r = Rect::new(stage.x + stage.w - rw - 8.0, stage.y + 8.0, rw, (t * 0.8).floor());
        self.rects.random = random_r;
        if glass::button_scaled(ui, RANDOM_ID, random_r, "Random", glass::Kind::Secondary, true, 1.0) {
            self.randomize((ui.elapsed_secs * 1000.0) as u32);
        }
        let summary = if self.job == JOB_SUMMONER { "Summoner · Lv 1" } else { "Novice · Lv 1" };
        glass::text_centered(
            ui,
            cx,
            glass::baseline(ui, stage.y + stage.h - summary_h + 2.0, 1.0),
            summary,
            glass::INK_SOFT,
            1.0,
        );

        // race and sex: two pairs of tabs
        let summoner = self.job == JOB_SUMMONER;
        if glass::tab(ui, JOB_ID, r.race.0, "Human", !summoner) {
            self.set_job(JOB_NOVICE);
        }
        if glass::tab(ui, DORAM_ID, r.race.1, "Doram", summoner) {
            self.set_job(JOB_SUMMONER);
        }
        rings.push((PadStop::Race, glass::union(r.race.0, r.race.1)));
        rings.push((PadStop::Sex, glass::union(r.sex.0, r.sex.1)));
        if glass::tab(ui, SEX_ID, r.sex.0, "Male", self.sex == 1) {
            self.sex = 1;
        }
        if glass::tab(ui, FEMALE_ID, r.sex.1, "Female", self.sex != 1) {
            self.sex = 0;
        }
        // fx3 (N3): what the race means, under the choice
        let mut ny = r.race_note.y;
        for line in glass::wrap(ui, race_note(self.job), r.race_note.w, 1.0).into_iter().take((r.race_note.h / l1).round().max(1.0) as usize) {
            glass::text(ui, r.race_note.x + 2.0, glass::baseline(ui, ny, 1.0), &line, glass::INK_SOFT, 1.0);
            ny += l1;
        }

        let label = |ui: &mut UiFrame, r: Rect, text: &str| {
            glass::text(ui, r.x + 2.0, glass::baseline_in(ui, r, glass::BODY), text, glass::INK_SOFT, glass::BODY);
        };

        // the name; fx3 (N2): a refusal tints the field and is said right under it
        if let Some(lr) = r.name_label {
            label(ui, lr, "Name");
        }
        let field = r.name;
        rings.push((PadStop::Name, field));
        if self.error_message.is_some() {
            glass::push(ui, glass::rounded(glass::inset(field, -2.5), (field.h * 0.3).min(12.0).floor() + 2.5, glass::WARN));
        }
        glass::field(ui, NAME_ID, field, &mut self.name);
        if self.name.text.is_empty() && ui.focused() != Some(NAME_ID) {
            let hint = match (pad_mode, upright) {
                (true, _) => "Press A to type a name",
                (false, true) => "Name: 4 to 23 letters or numbers",
                (false, false) => "4 to 23 letters or numbers",
            };
            let hint = glass::fit(ui, hint, field.w - 28.0, glass::BODY);
            glass::text(ui, field.x + 14.0, glass::baseline_in(ui, field, glass::BODY), &hint, glass::INK_FAINT, glass::BODY);
        }
        if let Some(msg) = &self.error_message {
            let msg = glass::fit(ui, msg, r.message.w - 4.0, 1.0);
            glass::text(ui, r.message.x + 4.0, glass::baseline(ui, r.message.y + 2.0, 1.0), &msg, glass::WARN, 1.0);
        }

        // hair style and colour: the value between round arrows
        let picker = |ui: &mut UiFrame, row: Rect, ids: (WidgetId, WidgetId), value: &str| -> i32 {
            let left = Rect::new(row.x, row.y, t, t);
            let right = Rect::new(row.x + row.w - t, row.y, t, t);
            let mut delta = 0;
            if glass::arrow(ui, ids.0, left, -1.0, 0.0) {
                delta = -1;
            }
            if glass::arrow(ui, ids.1, right, 1.0, 0.0) {
                delta = 1;
            }
            let mid = Rect::new(left.x + t + 8.0, row.y, right.x - left.x - t - 16.0, t);
            glass::face(ui, mid, (t * 0.3).min(12.0).floor());
            let vw = glass::measure_bold(ui, value, glass::BODY);
            glass::text_bold(
                ui,
                (mid.x + (mid.w - vw) / 2.0).floor(),
                glass::baseline_in(ui, mid, glass::BODY),
                value,
                glass::INK,
                glass::BODY,
            );
            delta
        };
        rings.push((PadStop::Hair, r.hair));
        label(ui, r.hair_label, "Hair style");
        let value = format!("{} / {}", self.hair_style - HEAD_MIN + 1, self.head_max() - HEAD_MIN + 1);
        let d = picker(ui, r.hair, (STYLE_L_ID, STYLE_R_ID), &value);
        if d != 0 {
            self.cycle_head(d);
        }
        rings.push((PadStop::Colour, r.colour));
        label(ui, r.colour_label, "Hair colour");
        // fx3 (N4): the nine colours as dots, the picked one ringed in gold (was "1 / 9")
        let cell = (r.colour.w / HAIR_COLOR_COUNT as f32).floor();
        let d = (cell - 8.0).min(t - 8.0).clamp(16.0, 40.0).floor();
        for (i, colour) in HAIR_DOTS.iter().enumerate() {
            let c = Rect::new(r.colour.x + i as f32 * cell, r.colour.y, cell, t);
            let resp = ui.interact(WidgetId(COLOUR_DOT_ID.0 + i as u32), c);
            let dot = glass::centred(c.x + c.w / 2.0, c.y + c.h / 2.0, d, d);
            if i as u16 == self.hair_color {
                let ring = glass::inset(dot, -4.0);
                glass::push(ui, glass::rounded(ring, ring.w / 2.0, glass::GOLD));
            }
            glass::push(ui, glass::rounded(glass::inset(dot, -1.5), dot.w / 2.0 + 1.5, glass::rgba(255, 255, 255, 0.95)));
            glass::push(ui, glass::rounded(dot, dot.w / 2.0, *colour));
            if resp.clicked() {
                self.hair_color = i as u16;
            }
        }

        // Cancel and Create at the bottom
        if let Some(cancel) = r.cancel {
            rings.push((PadStop::Cancel, cancel));
        }
        rings.push((PadStop::Create, r.create));
        let submit = glass::button(ui, MAKE_ID, r.create, "Create", glass::Kind::Primary)
            || (!pad_mode && ui.ctx.key_enter)
            || pad_submit;
        self.try_submit(submit, events);
        let cancelled = r.cancel.is_some_and(|c| glass::button(ui, CANCEL_ID, c, "Cancel", glass::Kind::Secondary))
            || (!pad_mode && ui.ctx.key_escape)
            || pad_cancel;
        if cancelled && !self.first {
            events.push(GameEvent::CancelCreateCharacter);
        }
        if pad_mode
            && ui.focused() != Some(NAME_ID)
            && let Some((_, r)) = rings.iter().find(|(stop, _)| *stop == self.pad)
        {
            glass::focus_outline(ui, *r);
        }
    }

    /// fe: a controller's keys this frame (the console scheme sends the D-pad as the arrows, A as Enter, B as Escape):
    /// the focus moved, a value changed, the name field given the keyboard, or (Create, Cancel) what to do
    fn pad_keys(&mut self, ui: &mut UiFrame) -> (bool, bool) {
        let c = &ui.ctx;
        let (enter, escape) = (c.key_enter, c.key_escape);
        let dx = c.key_right as i32 - c.key_left as i32;
        let dy = c.key_down as i32 - c.key_up as i32;
        if ui.focused() == Some(NAME_ID) {
            // the glass keyboard's Done (Enter): the name typed, on to Create; a move or B leaves the field
            if enter {
                ui.set_focus(CHAR_CREATE_WINDOW_ID);
                self.pad = PadStop::Create;
                return (false, false);
            }
            if dy == 0 && !escape {
                return (false, false);
            }
            ui.set_focus(CHAR_CREATE_WINDOW_ID);
            if escape {
                return (false, false);
            }
        }
        if dx != 0 || dy != 0 {
            match self.pad.moved(dx, dy) {
                Some(to) => self.pad = to,
                None if dx != 0 => self.pad_change(dx),
                None => {}
            }
        }
        // fx3 (N6): a first launch has no Cancel
        if self.first && self.pad == PadStop::Cancel {
            self.pad = PadStop::Create;
        }
        if enter {
            match self.pad {
                PadStop::Race => self.set_job(if self.job == JOB_SUMMONER { JOB_NOVICE } else { JOB_SUMMONER }),
                PadStop::Sex => self.sex = 1 - self.sex.min(1),
                PadStop::Name => ui.set_focus(NAME_ID),
                PadStop::Hair => self.cycle_head(1),
                PadStop::Colour => self.cycle_color(1),
                PadStop::Cancel => return (false, true),
                PadStop::Create => return (true, false),
            }
        }
        (false, escape)
    }

    /// fe: Left / Right on a choice row: Human / Doram and Male / Female as drawn (left, right), the hair a step
    fn pad_change(&mut self, dx: i32) {
        match self.pad {
            PadStop::Race => self.set_job(if dx > 0 { JOB_SUMMONER } else { JOB_NOVICE }),
            PadStop::Sex => self.sex = if dx > 0 { 0 } else { 1 },
            PadStop::Hair => self.cycle_head(dx),
            PadStop::Colour => self.cycle_color(dx),
            _ => {}
        }
    }
}

impl Window for CharCreateWindow {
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
            WIN2_TEXTURE,
            NAME_EDIT_TEXTURE,
            ARROW_L_TEXTURE,
            ARROW_R_TEXTURE,
            window_chrome::TITLEBAR_TEX,
            window_chrome::FOOTER_TEX,
            window_chrome::SYS_BASE_OFF_TEX,
            window_chrome::SYS_BASE_ON_TEX,
            MAKE_BTN.normal,
            MAKE_BTN.hover,
            MAKE_BTN.pressed,
            CANCEL_BTN.normal,
            CANCEL_BTN.hover,
            CANCEL_BTN.pressed,
        ]
    }
}

/// The bundled char server's name rules (server conf/char_athena.conf: char_name_min_length 4, char_name_option 1,
/// char_name_letters a-z A-Z 0-9 and space): what a name breaks, said before it is sent
pub fn name_problem(name: &str) -> Option<&'static str> {
    if name.len() < 4 {
        Some("Name too short: at least 4 characters.")
    } else if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
        Some("Use only letters, numbers and spaces in the name.")
    } else {
        None
    }
}

/// Why the char server refused `name` (HC_REFUSE_MAKECHAR's code): 0x00 the name is taken; its generic denial (0xFF)
/// covers a name rule broken, which `name_problem` can tell
pub fn failure_reason(error_code: u8, name: &str) -> String {
    match error_code {
        0x00 => "That name is taken. Try another.".into(),
        0x01 => "You are not eligible to create a character.".into(),
        0x03 => "This character slot is not available.".into(),
        _ => name_problem(name).unwrap_or("Character creation failed.").into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn failure_reasons_say_why() {
        use super::failure_reason;
        assert_eq!(failure_reason(0xFF, "rfx"), "Name too short: at least 4 characters.");
        assert_eq!(failure_reason(0xFF, "Ma-rio"), "Use only letters, numbers and spaces in the name.");
        assert_eq!(failure_reason(0x00, "shark"), "That name is taken. Try another.");
        assert_eq!(failure_reason(0xFF, "shark"), "Character creation failed.");
        assert_eq!(super::name_problem("Hero 2"), None);
    }

    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn glass_sheet_submits_and_places_preview() {
        let mut win = CharCreateWindow::new(1, 0);
        win.glass = true;
        win.name.text = "Novice".into();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.iter().any(|e| matches!(e, GameEvent::RequestMakeCharacter { slot: 1, .. })));
        let [x, y] = win.preview_anchor();
        assert!(x > 0.0 && x < 1311.0 / 2.0 && y > 0.0 && y < 603.0);
        assert!(win.preview_scale() >= 1.0);
    }

    /// fx3 (N1): upright (iPhone 603x1240 units, the review's e-01 / g-17) New character is a column: the name
    /// field and the rows full width, the race and sex buttons wide enough for their words, nothing overlapping,
    /// Cancel and Create at the foot; landscape keeps the stage at the left
    #[test]
    fn upright_new_character_is_a_full_width_column() {
        for (w, h, upright) in [(603.0, 1240.0, true), (430.0, 932.0, true), (1125.0, 603.0, false), (1280.0, 800.0, false)] {
            for pad in [false, true] {
                let mut win = CharCreateWindow::new(0, 1);
                win.glass = true;
                let mut state = StateCache::new();
                let mut ctx = UiContext::new(w, h);
                ctx.pad_labels = pad;
                let mut ui = test_frame(&mut ctx, &mut state);
                win.build(&mut ui);
                let r = win.rects;
                let label_room = |rect: Rect, word: &str| rect.w - 16.0 >= glass::measure_bold(&ui, word, glass::TITLE) * 0.78;
                for (rect, word) in [(r.race.0, "Human"), (r.race.1, "Doram"), (r.sex.0, "Male"), (r.sex.1, "Female")] {
                    assert!(label_room(rect, word), "{w}x{h} pad {pad}: {word} in {rect:?}");
                }
                assert!(label_room(r.create, "Create") && label_room(r.cancel.unwrap(), "Cancel"), "{w}x{h}");
                // the field holds its placeholder, and upright it is the column's width
                assert!(r.name.w >= glass::measure(&ui, "4 to 23 letters or numbers", glass::BODY) + 28.0, "{w}x{h}: {:?}", r.name);
                if upright {
                    assert_eq!(r.name.w, r.race.1.x + r.race.1.w - r.race.0.x, "{w}x{h}: name full width");
                    assert!(r.stage.y + r.stage.h <= r.race.0.y && r.stage.w >= r.name.w, "the character on top");
                }
                // top to bottom without overlaps, all inside the screen
                let column: Vec<Rect> = if upright {
                    vec![r.race.0, r.race_note, r.sex.0, r.name, r.message, r.hair, r.colour, r.create]
                } else {
                    vec![r.race.0, r.race_note, r.name, r.message, r.hair, r.colour, r.create]
                };
                for pair in column.windows(2) {
                    assert!(pair[0].y + pair[0].h <= pair[1].y + 0.5, "{w}x{h} pad {pad}: {:?} over {:?}", pair[0], pair[1]);
                }
                assert!(r.create.y + r.create.h <= h && r.create.x + r.create.w <= w);
            }
        }
    }

    /// fx3 (N4): a tap on a colour dot picks it; Random stays in the race's styles and changes the look
    #[test]
    fn colour_dots_and_random() {
        for (w, h) in [(603.0, 1240.0), (1125.0, 603.0)] {
            let mut win = CharCreateWindow::new(0, 1);
            win.glass = true;
            let mut state = StateCache::new();
            let mut ctx = UiContext::new(w, h);
            {
                let mut ui = test_frame(&mut ctx, &mut state);
                win.build(&mut ui);
            }
            let row = win.rects.colour;
            let cell = (row.w / HAIR_COLOR_COUNT as f32).floor();
            ctx.mouse_x = row.x + 7.5 * cell;
            ctx.mouse_y = row.y + row.h / 2.0;
            ctx.mouse_clicked = true;
            ctx.mouse_pressed = true;
            {
                let mut ui = test_frame(&mut ctx, &mut state);
                win.build(&mut ui);
            }
            assert_eq!(win.hair_color, 7, "{w}x{h}");
            assert!(win.rects.random.w > 0.0 && win.rects.random.y >= win.rects.stage.y);
        }
        let mut win = CharCreateWindow::new(0, 1);
        win.set_job(JOB_SUMMONER);
        for seed in 0..200u32 {
            let before = (win.hair_style, win.hair_color);
            win.randomize(seed * 7919);
            assert!((HEAD_MIN..=DORAM_HEAD_MAX).contains(&win.hair_style) && win.hair_color < HAIR_COLOR_COUNT);
            assert_ne!((win.hair_style, win.hair_color), before);
        }
    }

    /// fx3 (N6): the first launch has no Cancel: B and Escape stay, the title welcomes
    #[test]
    fn the_first_launch_has_nothing_to_cancel() {
        let mut win = CharCreateWindow::new(0, 1);
        win.glass = true;
        win.first = true;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1125.0, 603.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);
        assert!(events.is_empty() && win.rects.cancel.is_none());
    }

    /// fx3 (N2): a refused name is said right under the field
    #[test]
    fn the_names_problem_is_under_the_field() {
        let mut win = CharCreateWindow::new(0, 1);
        win.glass = true;
        win.name.text = "Ab".into();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(603.0, 1240.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        win.build(&mut ui);
        assert_eq!(win.error_message.as_deref(), Some("Name too short: at least 4 characters."));
        assert_eq!(win.rects.message.y, win.rects.name.y + win.rects.name.h);
        assert!(race_note(JOB_SUMMONER).contains("Doram") && race_note(JOB_NOVICE).contains("Human"));
    }

    #[test]
    fn head_cycle_wraps() {
        let mut win = CharCreateWindow::new(0, 0);
        assert_eq!(win.hair_style, HEAD_MIN);
        win.cycle_head(-1);
        assert_eq!(win.hair_style, HEAD_MAX);
        win.cycle_head(1);
        assert_eq!(win.hair_style, HEAD_MIN);
    }

    #[test]
    fn a_doram_has_its_ten_hair_styles() {
        let mut win = CharCreateWindow::new(0, 1);
        win.cycle_head(-1);
        assert_eq!(win.hair_style, HEAD_MAX);
        win.set_job(JOB_SUMMONER);
        assert_eq!(win.hair_style, DORAM_HEAD_MAX, "kept within the Doram's styles");
        win.cycle_head(1);
        assert_eq!(win.hair_style, HEAD_MIN);
        win.set_job(JOB_NOVICE);
        assert_eq!((win.job, win.hair_style), (JOB_NOVICE, HEAD_MIN));
    }

    #[test]
    fn color_cycle_wraps_both_ways() {
        let mut win = CharCreateWindow::new(0, 0);
        win.cycle_color(-1);
        assert_eq!(win.hair_color, HAIR_COLOR_COUNT - 1);
        win.cycle_color(1);
        assert_eq!(win.hair_color, 0);
    }

    #[test]
    fn make_emits_request() {
        let mut win = CharCreateWindow::new(1, 0);
        win.name.text = "Novice".into();
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestMakeCharacter { slot: 1, name, .. } if name == "Novice"
        )));
    }

    #[test]
    fn make_with_empty_name_sets_error_and_no_event() {
        let mut win = CharCreateWindow::new(0, 0);
        let mut state = StateCache::new();

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = win.build(&mut ui);

        assert!(win.error_message.is_some());
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, GameEvent::RequestMakeCharacter { .. }))
        );
    }

    /// fe: a controller makes a character on the glass sheet: the D-pad's focus, Left / Right the values, A on the
    /// name field gives it the keyboard, Done moves on to Create, A there sends it; B goes back
    #[test]
    fn a_controller_makes_a_character_on_the_glass_sheet() {
        use super::PadStop;
        let mut win = CharCreateWindow::new(0, 1);
        win.glass = true;
        let mut state = StateCache::new();
        let frame = |win: &mut CharCreateWindow, state: &mut StateCache, keys: &dyn Fn(&mut UiContext)| {
            let mut ctx = UiContext::new(1125.0, 603.0);
            ctx.pad_labels = true;
            keys(&mut ctx);
            let mut ui = test_frame(&mut ctx, state);
            let events = win.build(&mut ui);
            let focused = ui.focused();
            (events, focused)
        };
        assert_eq!(win.pad_stop(), PadStop::Name);
        // up to the race: Right picks Doram, Left Human again; down to the sex: Right Female
        frame(&mut win, &mut state, &|c| c.key_up = true);
        frame(&mut win, &mut state, &|c| c.key_up = true);
        assert_eq!(win.pad_stop(), PadStop::Race);
        frame(&mut win, &mut state, &|c| c.key_right = true);
        assert_eq!(win.job, JOB_SUMMONER);
        frame(&mut win, &mut state, &|c| c.key_left = true);
        assert_eq!(win.job, JOB_NOVICE);
        frame(&mut win, &mut state, &|c| c.key_down = true);
        frame(&mut win, &mut state, &|c| c.key_right = true);
        assert_eq!((win.pad_stop(), win.sex), (PadStop::Sex, 0));
        // the name: A gives the field the keyboard; typing is the glass keyboard's; its Done moves on to Create
        frame(&mut win, &mut state, &|c| c.key_down = true);
        let (_, focused) = frame(&mut win, &mut state, &|c| c.key_enter = true);
        assert_eq!(focused, Some(NAME_ID));
        win.name.text = "Friendly".to_string();
        let (events, focused) = frame(&mut win, &mut state, &|c| c.key_enter = true);
        assert!(events.is_empty(), "Done in the field does not create yet");
        assert_ne!(focused, Some(NAME_ID));
        assert_eq!(win.pad_stop(), PadStop::Create);
        // up to the colour: Right a step; back down, Left is Cancel, Right Create; A creates
        frame(&mut win, &mut state, &|c| c.key_up = true);
        frame(&mut win, &mut state, &|c| c.key_right = true);
        assert_eq!(win.hair_color, 1);
        frame(&mut win, &mut state, &|c| c.key_down = true);
        frame(&mut win, &mut state, &|c| c.key_left = true);
        assert_eq!(win.pad_stop(), PadStop::Cancel);
        frame(&mut win, &mut state, &|c| c.key_right = true);
        let (events, _) = frame(&mut win, &mut state, &|c| c.key_enter = true);
        assert!(events.iter().any(|e| matches!(
            e,
            GameEvent::RequestMakeCharacter { name, .. } if name == "Friendly"
        )));
        // B goes back to character select
        let (events, _) = frame(&mut win, &mut state, &|c| c.key_escape = true);
        assert!(events.iter().any(|e| matches!(e, GameEvent::CancelCreateCharacter)));
    }

    #[test]
    fn the_pad_focus_moves_by_rows_and_across_the_buttons() {
        use super::PadStop::*;
        assert_eq!(Name.moved(0, -1), Some(Sex));
        assert_eq!(Race.moved(0, -1), None);
        assert_eq!(Colour.moved(0, 1), Some(Create));
        assert_eq!(Cancel.moved(0, -1), Some(Colour));
        assert_eq!(Create.moved(0, 1), None);
        assert_eq!(Create.moved(-1, 0), Some(Cancel));
        assert_eq!(Cancel.moved(1, 0), Some(Create));
        // Left / Right on a choice row changes its value instead
        assert_eq!(Hair.moved(1, 0), None);
    }
}
