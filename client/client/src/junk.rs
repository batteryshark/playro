//! sg (d57l): the character's junk marks, "never junk" list and automatic rules (config.json `junk_prefs`, keyed
//! by character id; a new key: d28's global `junk_items` only seeds a character that has none, and is left as it
//! was for older builds), the rules kept current from the bag, and the sell guard's confirm.
//!
//! Track pk's porter: `App::junk_set` (or `nostalre_game::junk::junk_set(&character)`) is the junk set now.
use crate::App;
use nostalre_game::event::GameEvent;
use nostalre_game::junk::{self, JunkLine, JunkPrefs};

impl App {
    fn junk_char_key(&self) -> Option<String> {
        self.game.session.selected_character.as_ref().map(|c| c.gid.to_string())
    }

    /// The character's marks and rules from config.json (on entering the map); d28's `junk_items` when it has none
    pub(crate) fn load_junk_prefs(&mut self) {
        let prefs = self
            .junk_char_key()
            .and_then(|k| self.config.junk_prefs.get(&k).cloned())
            .unwrap_or_else(|| JunkPrefs { marks: self.config.junk_items.clone(), ..Default::default() });
        prefs.apply(&mut self.game.character.bag);
        self.refresh_auto_junk();
    }

    /// The bag's marks and rules into config.json
    pub(crate) fn keep_junk_prefs(&mut self) {
        if let Some(k) = self.junk_char_key() {
            self.config.junk_prefs.insert(k, JunkPrefs::from_bag(&self.game.character.bag));
            self.save_config_soon();
        }
    }

    /// The item ids the rules make junk, from the bag as it is (each frame in game: a hundred stacks, a few
    /// lookups each)
    pub(crate) fn refresh_auto_junk(&mut self) {
        let c = &self.game.character;
        if c.bag.junk_rules == junk::JunkRules::default() {
            if !c.bag.auto_junk.is_empty() {
                self.game.character.bag.auto_junk.clear();
            }
            return;
        }
        let job = Some(self.game.world.entities.player_job()).filter(|_| self.game.world.entities.player().is_some());
        let keep = nostalre_game::stash::Keep::of(c);
        let recipe_needs = junk::character_recipe_materials(c);
        let auto = junk::auto_junk(c.inventory.all_items(), &c.bag, &keep, |id| junk::db_facts(id, job, &recipe_needs));
        self.game.character.bag.auto_junk = auto;
    }

    /// **The junk set** (track pk's porter): the bag's junk stacks now, whole, none the sell guard keeps
    #[allow(dead_code)]
    pub(crate) fn junk_set(&self) -> Vec<JunkLine> {
        junk::junk_set(&self.game.character)
    }

    pub(crate) fn handle_junk_event(&mut self, event: GameEvent) {
        match event {
            GameEvent::NeverJunkToggled { item_id } => {
                let bag = &mut self.game.character.bag;
                let on = if bag.never_junk.remove(&item_id) { false } else { bag.never_junk.insert(item_id) };
                if on {
                    bag.junk.remove(&item_id);
                }
                tracing::info!("bag: item {item_id} {}", if on { "marked never junk" } else { "no longer never junk" });
                self.refresh_auto_junk();
                self.keep_junk_prefs();
            }
            GameEvent::JunkRulesChanged { rules } => {
                self.game.character.bag.junk_rules = rules;
                self.refresh_auto_junk();
                tracing::info!("bag: junk rules {rules:?}: {} item(s) junk by rule", self.game.character.bag.auto_junk.len());
                self.keep_junk_prefs();
            }
            GameEvent::SellGuarded { names } => {
                let question = junk::guard_question(&names);
                tracing::info!("shop: sell guard asks: {question}");
                // fx2 (rv2 F36): titled with the action, the body the consequence, Keep / Sell
                let (title, body) = (junk::guard_title(&names), junk::guard_body(&names));
                self.game.arm_question(
                    &mut self.windows,
                    nostalre_ui_component::game::confirm_dialog::Question::new(title, body, "Sell", "Keep"),
                    |ok| ok.then_some(GameEvent::SellGuardConfirmed),
                );
            }
            GameEvent::SellGuardConfirmed => {
                tracing::info!("shop: sell guard: yes");
                self.windows.npc_shop.guard_ok_now = true;
            }
            _ => {}
        }
    }
}
