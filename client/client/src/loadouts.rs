//! mH-3: gear loadouts (nostalre_game::loadout): Equipment › Sets saves what is worn into one of five sets, puts a
//! set on again (each piece from the bag, a line in the chat for what is missing), renames and clears them.
//!
//! Kept with the character: the host's hooks store each character's sets in the save's database (PlayRO hosts:
//! ios/host/src/loadouts.rs, a `playro_loadouts` table in ragnarok.db, which Export and cloud save carry); without
//! hooks (desktop) a file loadouts-<char id>.json beside config.json.
use crate::App;
use nostalre_game::event::GameEvent;
use nostalre_game::loadout::Loadouts;

/// The host's store: a character's sets as JSON
#[derive(Clone, Copy)]
pub struct LoadoutHooks {
    pub load: fn(char_id: u32) -> Option<String>,
    pub save: fn(char_id: u32, json: &str) -> bool,
}

static HOOKS: std::sync::OnceLock<LoadoutHooks> = std::sync::OnceLock::new();

/// Sets the host's loadout store (once, before `run`)
pub fn set_loadout_hooks(hooks: LoadoutHooks) {
    let _ = HOOKS.set(hooks);
}

/// `key`: the character's id, and on a remote server its address too (`App::char_key`)
fn file(key: &str) -> String {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    format!("loadouts-{safe}.json")
}

/// rs: the host's store is this device's save: not a remote server's characters (a file beside config.json then)
fn hooks() -> Option<&'static LoadoutHooks> {
    HOOKS.get().filter(|_| !crate::remote_active())
}

fn load(char_id: u32, key: &str) -> Option<String> {
    match hooks() {
        Some(h) => (h.load)(char_id),
        None => std::fs::read_to_string(file(key)).ok(),
    }
}

fn store(char_id: u32, key: &str, json: &str) -> bool {
    match hooks() {
        Some(h) => (h.save)(char_id, json),
        None => std::fs::write(file(key), json).is_ok(),
    }
}

impl App {
    fn loadout_char(&self) -> Option<u32> {
        self.game.session.selected_character.as_ref().map(|c| c.gid)
    }

    /// The character's sets, read once it is in the game (again after a character change)
    pub(crate) fn load_loadouts(&mut self) {
        let Some(char_id) = self.loadout_char() else {
            return;
        };
        if self.game.character.loadouts.char_id == char_id {
            return;
        }
        let json = load(char_id, &self.char_key(char_id));
        self.game.character.loadouts = Loadouts::from_json(json.as_deref().unwrap_or("{}"), char_id);
        let n = self.game.character.loadouts.sets.iter().flatten().count();
        tracing::info!("loadouts: {n} set(s) for character {char_id}");
    }

    fn keep_loadouts(&mut self) {
        let sets = &self.game.character.loadouts;
        if sets.char_id == 0 {
            return;
        }
        if !store(sets.char_id, &self.char_key(sets.char_id), &sets.to_json()) {
            tracing::warn!("loadouts: not saved for character {}", sets.char_id);
        }
    }

    fn loadout_note(&mut self, line: String) {
        tracing::info!("loadouts: {line}");
        self.windows.chat_window.add_system(line);
    }

    /// The Sets page's requests
    pub(crate) fn handle_loadout(&mut self, event: GameEvent) {
        self.load_loadouts();
        let slot = |s: u8| usize::from(s).min(nostalre_game::loadout::SETS - 1);
        match event {
            GameEvent::LoadoutSave { slot: s } => {
                // le: the hotbar page shown now goes with the set
                let page = Some(self.gamepad.set);
                let c = &mut self.game.character;
                if c.loadouts.save(slot(s), &c.inventory, page) {
                    let set = c.loadouts.get(slot(s)).cloned().unwrap_or_default();
                    self.keep_loadouts();
                    self.loadout_note(format!("Saved {} ({}).", set.name, set.summary()));
                } else {
                    self.loadout_note("Nothing worn to save.".into());
                }
            }
            GameEvent::LoadoutEquip { slot: s } => {
                let c = &self.game.character;
                let Some(set) = c.loadouts.get(slot(s)).cloned() else {
                    return;
                };
                let plan = set.plan(&c.inventory);
                for &(index, location) in &plan.equips {
                    self.pending_events.push(GameEvent::RequestEquipItem { index, location });
                }
                let mut line = if plan.equips.is_empty() && plan.missing.is_empty() {
                    format!("{}: already worn.", set.name)
                } else {
                    format!("{}: {} put on.", set.name, plan.equips.len())
                };
                // le: the set's hotbar page (a set saved before d57 has none: the page stays)
                if let Some(page) = set.hotbar_page.filter(|&p| p < nostalre_game::hotkey::PAD_SETS) {
                    if self.gamepad.set != page {
                        self.gamepad.set = page;
                        self.windows.hud.input.touch_slots.set = page;
                    }
                    line.push_str(&format!(" Hotbar {}.", page + 1));
                }
                if !plan.missing.is_empty() {
                    let names: Vec<String> = plan.missing.iter().map(|p| if p.name.is_empty() { format!("item {}", p.item_id) } else { p.name.clone() }).collect();
                    line.push_str(&format!(" Missing: {}.", names.join(", ")));
                }
                self.loadout_note(line);
            }
            GameEvent::LoadoutRename { slot: s, name } => {
                if self.game.character.loadouts.rename(slot(s), &name) {
                    self.keep_loadouts();
                }
            }
            GameEvent::LoadoutClear { slot: s } => {
                if self.game.character.loadouts.clear(slot(s)) {
                    self.keep_loadouts();
                    self.loadout_note(format!("Set {} cleared.", slot(s) + 1));
                }
            }
            _ => {}
        }
    }
}
