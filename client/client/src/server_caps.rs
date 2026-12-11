//! sr: the capability handshake's side of the client (docs/SERVER-RULES-DESIGN.md, PlayRO repo). Once a map-server
//! session, as soon as the character stands in its map, a whisper `caps` to `NPC:PRS_Rules`; server_rules.txt answers
//! with `PRS|` lines ([`nostalre_game::server_caps::ServerCaps`]), a stock server with "target not found" (or nothing:
//! 10 s). Every feature that needs a PlayRO mod asks `self.server_caps.has(id)`: the Journal (its whisper, the save
//! point, the fog, the achievements), the warper routes and pins, the Taekwon Mission's count, the GM commands.
use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_game::server_caps::{RULES_NPC, WhisperFrom};
use std::collections::HashSet;
use std::time::Instant;

impl App {
    /// The host's own hooks, as `host.<name>` caps
    fn host_caps() -> HashSet<String> {
        let mut h = HashSet::new();
        if crate::query_hooks().is_some() {
            h.insert("autoloot".to_string());
            h.insert("stat-preview".to_string());
        }
        if crate::compare_hook().is_some() {
            h.insert("compare".to_string());
        }
        if crate::save_hooks().is_some() {
            h.insert("save".to_string());
        }
        if crate::cloud_hooks().is_some() {
            h.insert("cloud".to_string());
        }
        if crate::input::gamepad::move_lab::walk_hook_set() {
            h.insert("walk".to_string());
        }
        h
    }

    /// A whisper the player does not see (no chat line, no "same line" count): the handshake, the Journal
    pub(crate) fn whisper_quietly(&mut self, target: &str, text: &str) {
        tracing::debug!("whisper (quiet) to {target}: {text}");
        self.channel.send_packet(nostalre_network::build_whisper_packet(target, text, self.active_packetver));
    }

    /// A new map-server session (handle_map_entered): ask again once in the map
    pub(crate) fn server_caps_reset(&mut self) {
        if self.server_caps.is_known() {
            tracing::info!("server caps: new map-server session, asking again");
        }
        self.server_caps.reset();
        self.porter_asked = false;
    }

    /// Once a frame: the handshake's whisper when due, the 10 s give-up, the gates the windows read
    pub(crate) fn server_caps_frame(&mut self) {
        if self.game.session.app_state != AppState::InGame
            || self.game.session.current_map.is_none()
            || self.game.world.entities.player().is_none()
        {
            return;
        }
        let now = Instant::now();
        if self.server_caps.probe_due() {
            self.server_caps.host = Self::host_caps();
            // "#page": this client has the Server Rules page (the warper's More tab leaves its Server Settings row out);
            // fx3 (rv3 W7) "#star": it draws a menu row's favourite star ("#fav#" / "#star#" rows, the warper's)
            self.whisper_quietly(RULES_NPC, "caps#page#star");
            self.server_caps.probe_sent(now);
            tracing::info!("server caps: asked ({RULES_NPC} caps#page#star); host hooks {:?}", {
                let mut h: Vec<&String> = self.server_caps.host.iter().collect();
                h.sort();
                h
            });
        } else if self.server_caps.check_timeout(now) {
            tracing::info!("server caps: no answer in {} s: {}", nostalre_game::server_caps::PROBE_TIMEOUT.as_secs(), self.server_caps.summary());
        }
        // the windows' gates
        let known = self.server_caps.is_known();
        let journal = self.server_caps.has("journal");
        let w = &mut self.windows.journal_window;
        if w.server_journal != known.then_some(journal) && known {
            tracing::info!(
                "journal: {}; achievements tab {}",
                if journal { "the server keeps it (whispers to NPC:PRS_Journal)" } else { "the server keeps none: nothing is ever sent" },
                if self.server_caps.has("achievements") { "shown" } else { "hidden" }
            );
        }
        w.server_journal = known.then_some(journal);
        w.achievements_off = known && !self.server_caps.has("achievements");
        // sr (step 7): the Server Rules page's rows, while it is open; the menu's entry hidden on a stock server
        self.windows.menu.server_rules_shown = !self.server_caps.is_vanilla();
        if self.windows.server_rules_window.is_open() {
            use nostalre_ui_component::game::server_rules_window::RulesState;
            self.windows.server_rules_window.state = match &self.server_caps.state {
                nostalre_game::server_caps::CapsState::Unknown => RulesState::Checking,
                nostalre_game::server_caps::CapsState::Vanilla => RulesState::None,
                nostalre_game::server_caps::CapsState::PlayRo(p) => {
                    RulesState::Rules { gm: p.gm, rules: p.rules.clone(), values: p.values.clone() }
                }
            };
        }
        // the world map's PlayRO NPCs (atlas.txt's `@mod` tags): all until the server answers, then only its mods'
        // sr (step 6): the mods on now (a switched-off one, e.g. an era or the closed fields, counts as absent)
        let mods = self.server_caps.active_mods();
        if mods != self.windows.world_map_window.server_mods {
            nostalre_game::server_caps::set_active_mods(mods.clone());
            tracing::info!("world map: PlayRO pins {}", match &mods {
                None => "all (not known yet)".to_string(),
                Some(m) if m.is_empty() => "none (a stock server)".to_string(),
                Some(m) => format!("of {} mods", m.len()),
            });
            self.windows.world_map_window.server_mods = mods;
        }
        let values = self.server_caps.playro().map(|p| p.values.clone());
        if values.as_ref().map(|v| v.len()) != self.rules_mirrored.as_ref().map(|v| v.len()) || values != self.rules_mirrored {
            nostalre_game::server_caps::set_rule_values(values.clone());
            self.rules_mirrored = values;
        }
        let unlocked = self.server_caps.unlocked();
        if unlocked != self.windows.world_map_window.server_unlocked.as_ref() {
            self.windows.world_map_window.server_unlocked = unlocked.cloned();
        }
    }

    /// A `PRS|` line (handler.rs took it out of the chat)
    pub(crate) fn server_caps_line(&mut self, line: String) {
        // pk: the porter's and the storage bell's lines (they leave the chat like every PRS| line)
        if line.starts_with("PRS|p|") || line.starts_with("PRS|k|") {
            self.porter_line(&line);
            return;
        }
        // qh: the quest objects NPC names a silent tap's quest
        if line.starts_with("PRS|q|") {
            self.quest_object_line(&line);
            return;
        }
        let was = self.server_caps.is_known();
        self.server_caps.apply_line(&line);
        if !was && self.server_caps.is_known() {
            tracing::info!("server caps: {}", self.server_caps.summary());
            // auto-loot by command needs the GM flag the answer carries (no host hook: a remote server)
            if crate::query_hooks().is_none() {
                self.apply_autoloot();
            }
        } else if was && line.starts_with("PRS|r|") {
            tracing::info!("server rules: changed: {}", &line["PRS|r|".len()..]);
        } else if was && line.starts_with("PRS|u|") {
            tracing::info!("server caps: warper unlocked {} ({} places now)", &line["PRS|u|".len()..], self.server_caps.unlocked().map_or(0, |u| u.len()));
        }
        if line.starts_with("PRS|x|")
            && let Some((key, why)) = self.server_caps.refused.take()
        {
            tracing::info!("server rules: {key} refused: {why}");
            self.windows.chat_window.add_system(format!("Server rules: {key}: {why}."));
        }
    }

    /// A whisper's acknowledgement: true when it was the handshake's (not the player's: no chat line)
    pub(crate) fn server_caps_ack(&mut self, result: u8) -> bool {
        let was = self.server_caps.is_known();
        let from = self.server_caps.ack(result);
        if from != WhisperFrom::Probe {
            return false;
        }
        if !was && self.server_caps.is_known() {
            tracing::info!("server caps: {RULES_NPC} not found (result {result}): {}", self.server_caps.summary());
        } else {
            tracing::info!("server caps: the handshake's whisper answered {result} (state {})", self.server_caps.summary());
        }
        true
    }

    /// sr: a rule change for the server (GM only; the Server Rules page's, and the sims')
    pub(crate) fn server_rule_set(&mut self, key: &str, value: i32) {
        if !self.server_caps.gm() {
            tracing::info!("server rules: {key}={value} not sent ({})", self.server_caps.summary());
            return;
        }
        tracing::info!("server rules: asking {key}={value}");
        self.whisper_quietly(RULES_NPC, &nostalre_game::server_caps::set_request(key, value));
    }
}
