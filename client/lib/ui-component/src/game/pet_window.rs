use crate::helper::colors;
use crate::helper::dropdown::{self, Dropdown};
use crate::helper::window_chrome::{
    TITLEBAR_TEX, draw_container, draw_sys_button, draw_titlebar, label_color, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_game::pet::PetState;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, TextInputBg, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const PET_WINDOW_ID: WidgetId = WidgetId(4000);
const CLOSE_BTN_ID: WidgetId = WidgetId(4001);
const NAME_INPUT_ID: WidgetId = WidgetId(4002);
const RENAME_BTN_ID: WidgetId = WidgetId(4003);
const COMMAND_DROPDOWN_ID: WidgetId = WidgetId(4004);
const COMMAND_OPTION_BASE: u32 = 4010;
// pE (handheld): the glass pet's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8420);
const G_NAME_FIELD_ID: WidgetId = WidgetId(8421);
const G_NAME_BUTTON_ID: WidgetId = WidgetId(8422);
const G_ACTION_BASE: u32 = 8423; // 8423..8426
/// sx: Evolve and, for a pet with more than one evolution, Other form
const G_EVOLVE_ID: WidgetId = WidgetId(8427);
const G_NEXT_FORM_ID: WidgetId = WidgetId(8428);

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;

const RENAME_BTN: ButtonTextures = ButtonTextures {
    normal: nostalre_resources::ui::BTN_REWRITE,
    hover: nostalre_resources::ui::BTN_REWRITE_A,
    pressed: nostalre_resources::ui::BTN_REWRITE_B,
};

const WIN_W: f32 = 280.0;
const WIN_H: f32 = 160.0;
const TITLE_H: f32 = 17.0;
const PANEL_H: f32 = WIN_H - TITLE_H;
const PAD: f32 = 6.0;
const ILLUST_W: f32 = 100.0;
const ILLUST_H: f32 = 110.0;
const ROW_H: f32 = 18.0;
const BASELINE: f32 = 12.0;

/// Command dropdown → CZ_COMMAND_PET cSub. Feed routes through a confirm dialog.
const COMMANDS: [(&str, i8); 4] = [
    ("Feed Pet", 1),
    ("Performance", 2),
    ("Return to Egg Shell", 3),
    ("Unequip Accessory", 4),
];

pub struct PetWindow {
    pub has_grf_textures: bool,
    visible: bool,
    name_input: TextInput,
    command: Dropdown,
    rename_size: (f32, f32),
    /// sx: the pet's evolutions (for which pet: its monster id), once the server's databases are read
    evolutions: Option<(i16, Vec<EvolutionChoice>)>,
    /// sx: the evolution shown (Other form steps through them)
    form: usize,
}

/// sx: one evolution the pet window offers: what it becomes, its egg (the request's id), the items it takes
#[derive(Debug, Clone, PartialEq)]
pub struct EvolutionChoice {
    pub target: String,
    pub egg_id: u32,
    /// (item id, AegisName, amount)
    pub items: Vec<(u32, String, u32)>,
}

/// sx: the evolutions of the pet that is monster `mob_id`, from the server's pet_db, mob_db and item_db (None until
/// those are read; empty for a pet that does not evolve)
pub fn evolution_choices(mob_id: u32) -> Option<Vec<EvolutionChoice>> {
    use nostalre_game::journal::mobs::MobDb;
    use nostalre_game::pet_evolution::PetDb;
    let mobs = MobDb::get()?;
    let items = nostalre_game::item_db::ItemDb::get()?;
    let Some(aegis) = mobs.mob(mob_id).map(|m| m.aegis.clone()) else { return Some(Vec::new()) };
    let pets = PetDb::get();
    let Some(pet) = pets.pet(&aegis) else { return Some(Vec::new()) };
    let ids = nostalre_game::laphine::AegisIds::new(items);
    let by_aegis = |a: &str| mobs.by_aegis(a).map(|m| m.name.clone());
    Some(
        pet.evolutions
            .iter()
            .filter_map(|e| {
                let egg = pets.pet(&e.target)?.egg.clone();
                let egg_id = ids.id(&egg)?;
                let target = by_aegis(&e.target).unwrap_or_else(|| title_case(&e.target));
                let items = e.items.iter().filter_map(|(a, n)| Some((ids.id(a)?, a.clone(), *n))).collect();
                Some(EvolutionChoice { target, egg_id, items })
            })
            .collect(),
    )
}

/// sx: an item's name as the companion sheet's `&'static` label: each name kept once (the evolutions name a few
/// dozen items in all)
fn interned(name: String) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.iter().find(|n| **n == name) {
        return n;
    }
    let n: &'static str = Box::leak(name.into_boxed_str());
    names.push(n);
    n
}

/// sx: why the pet cannot evolve into `c` now (None: it can)
fn evolution_blocked(c: &EvolutionChoice, pet: &PetState, have: &dyn Fn(u32) -> u32) -> Option<nostalre_game::pet_evolution::Blocked> {
    use nostalre_game::pet_evolution::{Evolution, check};
    let e = Evolution { target: String::new(), items: c.items.iter().map(|(id, _, n)| (id.to_string(), *n)).collect() };
    check(&e, pet.intimacy, pet.accessory != 0, &|key: &str| key.parse().map_or(0, have))
}

/// "VAMPIRE_BAT" as "Vampire Bat" (a monster the world does not spawn: no name from its spawns)
fn title_case(aegis: &str) -> String {
    aegis
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Default for PetWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl PetWindow {
    pub fn new() -> Self {
        Self {
            has_grf_textures: false,
            visible: false,
            name_input: TextInput::new(23, false),
            command: Dropdown::default(),
            rename_size: (42.0, 20.0),
            evolutions: None,
            form: 0,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }
    pub fn set_visible(&mut self, value: bool) {
        self.visible = value;
    }
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    fn build_body(&mut self, ui: &mut UiFrame, ctx: &BuildCtx) -> Vec<GameEvent> {
        if !self.visible {
            return Vec::new();
        }
        let pet = ctx.pet;
        if crate::glass_sheet::glass_look() {
            let name = |id: u32| ctx.data.item_name_for(id, true);
            return self.build_glass(ui, pet, ctx.character.inventory.all_items(), &name);
        }
        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let mut events = Vec::new();
        let tc = text_color(grf);
        let lc = label_color(grf);
        self.command.begin_frame();

        let win = ui.window_at(PET_WINDOW_ID, WIN_W, WIN_H, TITLE_H, 250.0, 140.0);
        let x = win.x;
        let y = win.y;
        ui.interact(PET_WINDOW_ID, Rect::new(x, y, WIN_W, WIN_H));
        let bounds = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);

        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        ui.text(x + 16.0, y + 13.0, "Pet Information", tc);

        let sys_w = 11.0;
        let close_rect = Rect::new(x + WIN_W - 3.0 - sys_w, y + 3.0, sys_w, sys_w);
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if close_resp.clicked() {
            self.visible = false;
        }
        draw_sys_button(
            ui,
            close_rect,
            (sys_w, sys_w),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );

        draw_container(ui, x, y + TITLE_H, WIN_W, PANEL_H, grf);

        // Illustration (left column).
        let ill_x = x + PAD;
        let ill_y = y + TITLE_H + PAD;
        if grf {
            let (v, i) =
                draw::quad_vertices(ill_x, ill_y, ILLUST_W, ILLUST_H, [1.0, 1.0, 1.0, 1.0]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(pet.illust_path().into()),
            });
        }

        // Right column.
        let rx = x + ILLUST_W + PAD * 2.0;
        let right_edge = x + WIN_W - PAD;
        let mut ry = y + TITLE_H + PAD;

        // Name + rename (once only).
        if pet.renamed {
            let (color, shadow) = colors::GREEN_WITH_SHADOW;
            ui.text_with_shadow(rx, ry + BASELINE, &pet.name, color, shadow);
            ry += ROW_H;
        } else {
            let (bw, bh) = self.rename_size;
            let input_w = (right_edge - rx - bw - 4.0).max(40.0);
            let input_rect = Rect::new(rx, ry, input_w, 14.0);
            let bg = if grf {
                TextInputBg::Gray
            } else {
                TextInputBg::Default
            };
            ui.text_input(NAME_INPUT_ID, input_rect, &mut self.name_input, bg);
            let btn_rect = Rect::new(rx + input_w + 4.0, ry, bw, bh.min(16.0));
            if ui
                .button(RENAME_BTN_ID, btn_rect, &RENAME_BTN, "Name")
                .clicked()
            {
                let name = self.name_input.text.trim().to_string();
                if !name.is_empty() {
                    events.push(GameEvent::RequestRenamePet { name });
                    self.name_input.text.clear();
                }
            }
            ry += ROW_H + 2.0;
        }

        ui.text_bold(rx, ry + BASELINE, "Level", lc);
        ui.text_right(right_edge, ry + BASELINE, &pet.level.to_string(), tc);
        ry += ROW_H;

        ui.text_bold(rx, ry + BASELINE, "Hunger", lc);
        ui.text_right(right_edge, ry + BASELINE, pet.hunger_state().label(), tc);
        ry += ROW_H;

        ui.text_bold(rx, ry + BASELINE, "Intimacy", lc);
        ui.text_right(right_edge, ry + BASELINE, pet.intimacy_state().label(), tc);
        ry += ROW_H;

        ui.text_bold(rx, ry + BASELINE, "Accessory", lc);
        let acc = if pet.accessory != 0 {
            "Equipped"
        } else {
            "Not equipped"
        };
        ui.text_right(right_edge, ry + BASELINE, acc, tc);
        ry += ROW_H + 2.0;

        // Command dropdown.
        let dd_rect = Rect::new(rx, ry, right_edge - rx, 16.0);
        let labels: Vec<&str> = COMMANDS.iter().map(|(l, _)| *l).collect();
        let dd = self.command.show(
            ui,
            COMMAND_DROPDOWN_ID,
            dd_rect,
            "Command",
            labels.len(),
            bounds,
            false,
        );
        if let Some(rect) = dd.overlay_rect
            && let Some(idx) = self
                .command
                .show_overlay(ui, rect, COMMAND_OPTION_BASE, &labels)
        {
            let csub = COMMANDS[idx].1;
            if csub == 1 {
                events.push(GameEvent::RequestPetFeed);
            } else {
                events.push(GameEvent::RequestPetCommand { csub });
            }
        }

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl PetWindow {
    /// pE (handheld): the pet as a companion glass sheet (companion_glass.rs): its picture, name (named once),
    /// level, hunger and intimacy as bars; Feed, Perform, Take off the accessory, Return to egg (CZ_COMMAND_PET,
    /// Feed through its confirmation, as kRO's command list)
    fn build_glass(&mut self, ui: &mut UiFrame, pet: &PetState, bag: &[nostalre_game::item::Item], item_name: &dyn Fn(u32) -> String) -> Vec<GameEvent> {
        use super::companion_glass::{Card, Gauge, Ids, sheet};
        let mut events = Vec::new();
        // sx: the pet's evolutions, worked out once per pet
        if self.evolutions.as_ref().is_none_or(|(job, _)| *job != pet.job)
            && let Some(choices) = evolution_choices(pet.job.max(0) as u32)
        {
            self.evolutions = Some((pet.job, choices));
            self.form = 0;
        }
        let choices = self.evolutions.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
        let choice = choices.get(self.form.min(choices.len().saturating_sub(1))).cloned();
        let have = |id: u32| bag.iter().filter(|i| i.item_id == id).map(|i| i.count.max(0) as u32).sum::<u32>();
        let card = Card {
            window: PET_WINDOW_ID,
            title: "Pet",
            name: pet.name.clone(),
            level: format!("Lv {}", pet.level),
            picture: Some(pet.illust_path().to_string()),
            live_face: false,
            gauges: vec![
                Gauge { label: "Hunger", value: format!("{} ({} / 100)", pet.hunger_state().label(), pet.hunger), ratio: pet.hunger as f32 / 100.0, alarm: true },
                Gauge { label: "Intimacy", value: format!("{} ({} / 1000)", pet.intimacy_state().label(), pet.intimacy), ratio: pet.intimacy as f32 / 1000.0, alarm: true },
            ],
            stats: {
                let mut stats = vec![("Accessory", if pet.accessory != 0 { "Worn".to_string() } else { "None".to_string() })];
                if let Some(c) = &choice {
                    stats.push(("Evolves into", c.target.clone()));
                    // each item a row of its own: its name, have / need (the grid's label is the name)
                    for (id, _, n) in &c.items {
                        stats.push((interned(item_name(*id)), format!("{} / {n}", have(*id).min(*n))));
                    }
                }
                stats
            },
        };
        let ids = Ids { close: G_CLOSE_ID, name_field: G_NAME_FIELD_ID, name_button: G_NAME_BUTTON_ID };
        let mut actions = vec![
            (WidgetId(G_ACTION_BASE), "Return to egg", false, true),
            (WidgetId(G_ACTION_BASE + 1), "Take off", false, pet.accessory != 0),
            (WidgetId(G_ACTION_BASE + 2), "Perform", false, true),
            (WidgetId(G_ACTION_BASE + 3), "Feed", true, true),
        ];
        // sx: Evolve, live only when the server would take it (rAthena's pet_evolution: Loyal, no accessory, the items)
        let blocked = choice.as_ref().map(|c| evolution_blocked(c, pet, &have));
        let mut hint = "Feed when hungry: intimacy grows.".to_string();
        if let Some(b) = blocked {
            actions.push((G_EVOLVE_ID, "Evolve", false, b.is_none()));
            if choices.len() > 1 {
                actions.push((G_NEXT_FORM_ID, "Other form", false, true));
            }
            hint = match b {
                Some(why) => format!("Evolve: {}", why.words().to_lowercase()),
                None => "Ready to evolve.".to_string(),
            };
        }
        let rename = (!pet.renamed).then_some(&mut self.name_input);
        let taps = sheet(ui, &card, &ids, rename, &actions, &hint);
        match taps.action.and_then(|k| actions.get(k)).map(|a| a.0) {
            Some(id) if id == WidgetId(G_ACTION_BASE) => events.push(GameEvent::RequestPetCommand { csub: 3 }),
            Some(id) if id == WidgetId(G_ACTION_BASE + 1) => events.push(GameEvent::RequestPetCommand { csub: 4 }),
            Some(id) if id == WidgetId(G_ACTION_BASE + 2) => events.push(GameEvent::RequestPetCommand { csub: 2 }),
            Some(id) if id == WidgetId(G_ACTION_BASE + 3) => events.push(GameEvent::RequestPetFeed),
            Some(G_EVOLVE_ID) => {
                if let Some(c) = &choice {
                    events.push(GameEvent::RequestPetEvolution { egg_id: c.egg_id });
                }
            }
            Some(G_NEXT_FORM_ID) => self.form = (self.form + 1) % choices.len().max(1),
            _ => {}
        }
        if let Some(name) = taps.name {
            events.push(GameEvent::RequestRenamePet { name });
        }
        if taps.closed {
            self.visible = false;
        }
        events
    }
}

impl InGameWindow for PetWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.visible
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.visible = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.build_body(ui, ctx)
    }
}

impl Window for PetWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn set_texture_sizes(&mut self, size_fn: &dyn Fn(&str) -> Option<(u32, u32)>) {
        if let Some((w, h)) = size_fn(RENAME_BTN.normal) {
            self.rename_size = (w as f32, h as f32);
        }
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, WIN_H)
    }
    fn grf_texture_paths() -> Vec<&'static str> {
        let mut paths = vec![
            TITLEBAR_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            RENAME_BTN.normal,
            RENAME_BTN.hover,
            RENAME_BTN.pressed,
        ];
        paths.extend(dropdown::grf_texture_paths());
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::pet_evolution::Blocked;

    #[test]
    fn evolve_is_gated_as_the_server_gates_it() {
        let c = EvolutionChoice { target: "Mastering".into(), egg_id: 9086, items: vec![(7_018, "Leaf_Of_Yggdrasil".into(), 10), (619, "Unripe_Apple".into(), 3)] };
        let mut pet = PetState { job: 1002, intimacy: 500, ..Default::default() };
        let bag = |id: u32| if id == 7_018 { 10 } else { 3 };
        assert_eq!(evolution_blocked(&c, &pet, &bag), Some(Blocked::NotLoyal));
        pet.intimacy = 950;
        pet.accessory = 10_013;
        assert_eq!(evolution_blocked(&c, &pet, &bag), Some(Blocked::Accessory));
        pet.accessory = 0;
        assert_eq!(evolution_blocked(&c, &pet, &|id| if id == 619 { 2 } else { 10 }), Some(Blocked::Items));
        assert_eq!(evolution_blocked(&c, &pet, &bag), None);
        assert_eq!(title_case("VAMPIRE_BAT"), "Vampire Bat");
    }

    #[test]
    fn the_glass_sheet_offers_evolve() {
        use nostalre_ui::state::StateCache;
        let mut state = StateCache::new();
        let mut ui_ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
        let mut ui = nostalre_ui::test_support::test_frame(&mut ui_ctx, &mut state);
        let mut w = PetWindow::new();
        w.visible = true;
        w.evolutions = Some((1002, vec![EvolutionChoice { target: "Mastering".into(), egg_id: 9086, items: vec![(7_018, "Leaf_Of_Yggdrasil".into(), 10)] }]));
        let pet = PetState { job: 1002, intimacy: 950, name: "Poring".into(), renamed: true, ..Default::default() };
        let data = nostalre_game::data_table::DataTable::default();
        let mut leaf = nostalre_game::item::Item::from_tables(7_018, nostalre_game::item::ItemType::Etc, &data);
        leaf.count = 10;
        let bag = vec![leaf];
        let events = w.build_glass(&mut ui, &pet, &bag, &|_| "Yggdrasil Leaf".to_string());
        assert!(events.is_empty());
        assert!(ui.draw_calls.len() > 10);
    }
}
