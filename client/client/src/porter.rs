//! pk (d57l): the Kafra Porter Office's bells (nostalre_game::porter; the server's kafra_porter.txt). The menu's
//! Storage tile uses the Kafra Storage Bell (the server opens the storage, or says why: a monster after you, a PvP
//! map); the Porter tile, and the Tool Dealer Bell rung from the bag, ask to send the bag's junk (the sell guard
//! leaves favourites, worn, refined and carded items) and whisper it to `NPC:PRS_Porter`; the server's lines come
//! back as toasts. Both tiles show only on a server with the mod and its rule on, and with the bell in the bag.
use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_game::event::GameEvent;
use nostalre_game::porter::{self, BANK_NPC, KAFRA_BANK, Line, PORTABLE_STORAGE, PORTER, PORTER_BELL, PORTER_NPC, STORAGE_BELL};
use nostalre_game::skill::SkillEnum;
use std::time::Instant;

impl App {
    fn has_item(&self, item_id: u32) -> Option<u16> {
        self.game.character.inventory.find_by_item_id(item_id).map(|i| i.index)
    }

    /// What the porter would take now (the sell guard applied)
    fn porter_load(&self) -> Vec<porter::Load> {
        let c = &self.game.character;
        let take = porter::junk_stacks(c);
        if take.is_empty() {
            return Vec::new();
        }
        let Some(db) = nostalre_game::item_db::ItemDb::get() else { return Vec::new() };
        let overcharge = c.skills.get_skill(SkillEnum::McOvercharge).map_or(0, |s| s.level.clamp(0, 10) as u8);
        porter::porter_load(c.inventory.all_items(), &take, |id| db.item(id).map(|e| (e.sell_price(), e.no_sell)), overcharge)
    }

    /// The Storage tile
    pub(crate) fn use_storage_bell(&mut self) {
        if !self.server_caps.on(PORTABLE_STORAGE) {
            self.windows.hud.toasts.refused("Storage", "not on this server", None);
            return;
        }
        let Some(index) = self.has_item(STORAGE_BELL) else {
            self.windows.hud.toasts.refused("Storage", "You need the Kafra Storage Bell", Some("Kafra Porter Office, Prontera"));
            return;
        };
        tracing::info!("pk: Kafra Storage Bell used (index {index})");
        self.pending_events.push(GameEvent::RequestUseItem { index });
    }

    /// kb: the Bank tile: the bank by the Kafra Storage Bell (the server opens it, or says why: PRS|k|b|)
    pub(crate) fn open_bank_by_bell(&mut self) {
        if !self.server_caps.on(KAFRA_BANK) {
            self.windows.hud.toasts.refused("Bank", "not on this server", None);
            return;
        }
        if self.has_item(STORAGE_BELL).is_none() {
            self.windows.hud.toasts.refused("Bank", "You need the Kafra Storage Bell", Some("Kafra Porter Office, Prontera"));
            return;
        }
        tracing::info!("kb: bank asked by the Kafra Storage Bell");
        self.whisper_quietly(BANK_NPC, "open");
    }

    /// The Porter tile, or the Tool Dealer Bell rung from the bag: the load, then a question
    pub(crate) fn ask_send_porter(&mut self) {
        if !self.server_caps.on(PORTER) {
            self.windows.hud.toasts.refused("Porter", "not on this server", None);
            return;
        }
        if self.has_item(PORTER_BELL).is_none() {
            self.windows.hud.toasts.refused("Porter", "You need the Tool Dealer Bell", Some("Kafra Porter Office, Prontera"));
            return;
        }
        if let Some(left) = self.porter.left(Instant::now()) {
            self.windows.hud.toasts.note("The porter is away", &format!("back in {left} s"));
            return;
        }
        let load = self.porter_load();
        if load.is_empty() {
            tracing::info!("pk: porter: nothing to send ({} junk marks)", self.game.character.bag.junk.len());
            self.windows.hud.toasts.note("Nothing for the porter", "Mark junk in Items first");
            return;
        }
        let items: i64 = load.iter().map(|l| i64::from(l.count)).sum();
        let zeny: u64 = load.iter().map(|l| l.zeny).sum();
        let names: Vec<String> = load
            .iter()
            .take(6)
            .map(|l| {
                let name = self.item_name_for(l.item_id, true);
                if l.count > 1 { format!("{name} × {}", l.count) } else { name }
            })
            .collect();
        let more = load.len().saturating_sub(6);
        // the rule's value now (a change on the Server Rules page comes as PRS|r|), else the porter's last state
        let trip = self.server_caps.rule("porter_trip").filter(|&v| v > 0).map_or(self.porter.trip, |v| v as u32);
        let trip = if trip > 0 { format!(", back in {trip} s") } else { String::new() };
        let question = format!(
            "Send the porter to sell {items} item{}?\n{}{}\nAbout {} z{trip}.",
            if items == 1 { "" } else { "s" },
            names.join(", "),
            if more > 0 { format!(" and {more} more") } else { String::new() },
            nostalre_ui_component::helper::format::format_thousands(zeny as i64),
        );
        tracing::info!("pk: porter asked: {} stacks, {items} items, about {zeny} z", load.len());
        let whispers = porter::requests(&load);
        if self.windows.menu.is_open() {
            self.windows.menu.close();
        }
        self.game.arm_confirm(&mut self.windows, &question, move |ok| ok.then_some(GameEvent::PorterWhispers { whispers }));
    }

    pub(crate) fn porter_whisper(&mut self, whispers: Vec<String>) {
        tracing::info!("pk: porter sent ({} whispers to {PORTER_NPC}: {})", whispers.len(), whispers.join(" | "));
        for w in &whispers {
            self.whisper_quietly(PORTER_NPC, w);
        }
        self.porter.sending = true;
    }

    /// A `PRS|p|` or `PRS|k|` line (server_caps_line passes them on)
    pub(crate) fn porter_line(&mut self, line: &str) {
        let Some(l) = porter::parse(line) else { return };
        let now = Instant::now();
        let was_sending = self.porter.sending;
        self.porter.apply(&l, now);
        match l {
            Line::State { away, left, items, .. } => {
                tracing::info!("pk: porter {} ({items} items, {left} s left)", if away { "away" } else { "at hand" });
                if was_sending && away {
                    self.windows.hud.toasts.note("The porter left for town", &format!("{items} items · back in {left} s"));
                }
            }
            Line::Back { zeny, items } => {
                tracing::info!("pk: porter back: {items} items sold for {zeny} z");
                let z = nostalre_ui_component::helper::format::format_thousands(zeny as i64);
                self.windows.hud.toasts.note("The porter is back", &format!("+{z} z for {items} items"));
            }
            Line::Refused(why) => {
                tracing::info!("pk: porter refused: {why}");
                let (what, rule) = split_rule(&why);
                self.windows.hud.toasts.refused("Porter", what, rule);
            }
            Line::Rung => {
                tracing::info!("pk: Tool Dealer Bell rung from the bag");
                self.ask_send_porter();
            }
            Line::BankRefused(why) => {
                tracing::info!("kb: bank refused: {why}");
                let (what, rule) = split_rule(&why);
                self.windows.hud.toasts.refused("Can't open the bank", what, rule);
            }
            Line::StorageRefused(why) => {
                tracing::info!("pk: storage bell refused: {why}");
                let (what, rule) = split_rule(&why);
                self.windows.hud.toasts.refused("Can't open storage", what, rule);
            }
        }
    }

    /// Once a frame: the porter's state asked once per session, the menu's tiles
    pub(crate) fn porter_frame(&mut self) {
        if self.game.session.app_state != AppState::InGame || !self.server_caps.is_known() {
            self.windows.menu.storage_tile = None;
            self.windows.menu.porter_tile = None;
            self.windows.menu.bank_tile = None;
            return;
        }
        if self.server_caps.has(PORTER) && !self.porter_asked {
            self.porter_asked = true;
            self.whisper_quietly(PORTER_NPC, "state");
        }
        let storage = self.server_caps.on(PORTABLE_STORAGE) && self.has_item(STORAGE_BELL).is_some();
        self.windows.menu.storage_tile = storage.then(|| "Kafra Storage Bell".to_string());
        // kb: the bank by the same bell, while the server has kafra_bank on
        let bank = self.server_caps.on(KAFRA_BANK) && self.has_item(STORAGE_BELL).is_some();
        self.windows.menu.bank_tile = bank.then(|| "Kafra Storage Bell".to_string());
        let porter = self.server_caps.on(PORTER) && self.has_item(PORTER_BELL).is_some();
        self.windows.menu.porter_tile = if !porter {
            None
        } else if let Some(left) = self.porter.left(Instant::now()) {
            Some(format!("Away · back in {left} s"))
        } else if self.windows.menu.is_open() {
            let load = self.porter_load();
            let items: i64 = load.iter().map(|l| i64::from(l.count)).sum();
            Some(if load.is_empty() {
                "No junk marked".to_string()
            } else {
                let z: u64 = load.iter().map(|l| l.zeny).sum();
                format!("{items} junk · about {} z", nostalre_ui_component::helper::format::format_thousands(z as i64))
            })
        } else {
            Some("Sells your junk".to_string())
        };
    }
}

/// "<what>: Server Rules > <row> is off" → ("<what>", Some("<row> is off")); otherwise the whole line
fn split_rule(why: &str) -> (&str, Option<&str>) {
    match why.split_once(": Server Rules > ") {
        Some((what, rule)) => (what, Some(rule)),
        None => (why, None),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_rule_refusal_splits_into_two_toasts() {
        assert_eq!(
            super::split_rule("The bell is silent: Server Rules > Quality of life > Porter is off"),
            ("The bell is silent", Some("Quality of life > Porter is off"))
        );
        assert_eq!(super::split_rule("In combat: Poring is after you"), ("In combat: Poring is after you", None));
    }
}
