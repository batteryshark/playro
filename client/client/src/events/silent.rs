//! sx (d57m): the windows the server opened silently (docs/MISSING-WINDOWS-AUDIT.md track 3): the classic
//! achievements' rewards (the Journal's Claim, 0x0a25 / 0x0a26) and their titles, the memorial dungeon's strip
//! (0x02cb-0x02ce), pet evolution (0x09fb / 0x09fc), and ZC_UI_OPEN's quest window and the windows PlayRO lacks.

use crate::App;
use nostalre_game::instance::{InstanceNews, is_instance_map};
use nostalre_game::item_db::ItemDb;
use nostalre_game::journal::stock::{StockDb, script_label};
use nostalre_game::laphine::AegisIds;

/// ZC_UI_OPEN's types PlayRO has no window for, as a player would name them (rAthena's out_ui_type)
fn ui_label(ui_type: u8) -> &'static str {
    match ui_type {
        0 => "Bank",
        2 | 3 => "Captcha",
        5 => "Tips",
        7 => "Attendance",
        _ => "That window",
    }
}

impl App {
    /// The Journal's Claim
    pub(crate) fn claim_achievement(&mut self, id: u32) {
        let j = &mut self.windows.journal_window.journal;
        if !j.unclaimed(id) || !j.claiming.insert(id) {
            return;
        }
        tracing::info!("achievement {id}: claim sent");
        self.channel.send_packet(nostalre_network::silent::claim_request(id));
    }

    /// 0x0a26: paid (a toast with what it gave) or refused
    pub(crate) fn achievement_claim_answered(&mut self, id: u32, ok: bool) {
        self.windows.journal_window.journal.claim_answered(id, ok);
        let def = StockDb::get().and_then(|db| db.get_def(id)).cloned();
        let name = def.as_ref().map_or_else(|| format!("#{id}"), |d| d.name.clone());
        tracing::info!("achievement {id} ({name}): claim {}", if ok { "paid" } else { "refused" });
        if !ok {
            self.windows.hud.toasts.refused("Can't claim", &name, None);
            return;
        }
        let mailed = def.as_ref().is_some_and(|d| d.reward.item.is_some());
        let what = def.map(|d| self.reward_words(&d.reward)).unwrap_or_default();
        // rAthena's char server sends a reward's item by mail (int_achievement.cpp): say where it went
        let title = if mailed { "Reward sent to your mail" } else { "Reward claimed" };
        self.windows.hud.toasts.note(title, if what.is_empty() { &name } else { &what });
    }

    /// A reward in short words: "Shabby Purse", "Old Violet Box ×2 · Blessing buff", "Title: Poring is Love"
    pub(crate) fn reward_words(&self, r: &nostalre_game::journal::stock::Reward) -> String {
        let mut parts = Vec::new();
        if let Some((aegis, n)) = &r.item {
            let name = ItemDb::get()
                .and_then(|db| AegisIds::new(db).id(aegis))
                .map_or_else(|| aegis.replace('_', " "), |id| self.item_name(id));
            parts.push(if *n > 1 { format!("{name} ×{n}") } else { name });
        }
        if let Some(s) = &r.script {
            parts.push(script_label(s));
        }
        if r.title != 0 {
            let t = self.game.data_table.titles.name(r.title);
            parts.push(if t.is_empty() { "A title".to_string() } else { format!("Title: {t}") });
        }
        parts.join(" · ")
    }

    /// Once a frame: the server db's titles where the client's tables lack them (iOS: always), then the
    /// character's titles from the claimed achievements again
    pub(crate) fn stock_titles(&mut self) {
        if self.stock_titles_filled {
            return;
        }
        let Some(db) = StockDb::get() else { return };
        self.game.data_table.titles.fill_missing(db.list.iter().filter(|a| a.reward.title != 0).map(|a| (a.id, a.reward.title, a.name.clone())));
        self.stock_titles_filled = true;
        self.refresh_titles();
    }

    /// The character's titles from the Journal's claimed achievements
    pub(crate) fn refresh_titles(&mut self) {
        let ids = self.windows.journal_window.journal.rewarded_ids();
        self.game.character.titles.set_rewarded(&self.game.data_table.titles, &ids);
    }

    pub(crate) fn instance_news(&mut self, news: InstanceNews) {
        tracing::info!("instance: {news:?}");
        self.instance.apply(news);
    }

    /// Once a frame in game: the warnings due, the HUD's strip
    pub(crate) fn instance_frame(&mut self) {
        if !self.instance.is_active() {
            self.windows.hud.input.instance = None;
            // bw: the card and the menu's tile go with it
            self.feed_instance_card();
            self.windows.hud.instance_tap = false;
            for (title, detail) in self.instance.take_notices() {
                self.windows.hud.toasts.note(&title, &detail);
            }
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
        self.instance.tick(now);
        for (title, detail) in self.instance.take_notices() {
            tracing::info!("instance: {title}: {detail}");
            self.windows.hud.toasts.note(&title, &detail);
        }
        let inside = self.game.session.current_map.as_deref().is_some_and(is_instance_map);
        self.windows.hud.input.instance = self
            .instance
            .strip(now, inside)
            .map(|(title, step)| nostalre_ui_component::hud::quest::TravelBanner { title, step, arrow: None });
        // bw: its card (a tap on the strip, the menu's Dungeon)
        self.feed_instance_card();
        if std::mem::take(&mut self.windows.hud.instance_tap) {
            self.open_instance_card();
        }
    }

    pub(crate) fn request_pet_evolution(&mut self, egg_id: u32) {
        tracing::info!("pet evolution toward egg {egg_id} asked");
        self.channel.send_packet(nostalre_network::silent::pet_evolution_request(egg_id));
    }

    pub(crate) fn pet_evolution_result(&mut self, result: u32) {
        let (ok, words) = nostalre_game::pet_evolution::result_words(result);
        tracing::info!("pet evolution: {result} ({words})");
        if ok {
            let name = self.game.companions.pet.name.clone();
            self.windows.hud.toasts.note("Pet evolved", if name.is_empty() { words } else { &name });
        } else {
            self.windows.hud.toasts.refused("Can't evolve", words, None);
        }
    }

    /// ZC_UI_OPEN type 6: the quest window at the quest
    pub(crate) fn quest_ui_open(&mut self, quest_id: u32) {
        tracing::info!("quest window opened by the server at {quest_id}");
        if self.windows.menu.is_open() {
            self.windows.menu.close();
        }
        self.windows.quest_window.open_at(quest_id);
        // ta: on a handheld the quests are the menu's tab
        if self.windows.hud.is_modern() && nostalre_resources::platform::handheld() {
            self.windows.menu.open_embedded(nostalre_ui_component::menu::Embedded::Quests);
        }
    }

    /// ZC_UI_OPEN of a window PlayRO has none of: nl's words, as a toast and a chat line
    pub(crate) fn server_ui_missing(&mut self, ui_type: u8) {
        let label = ui_label(ui_type);
        self.windows.hud.toasts.note(&format!("{label} window"), "Not in PlayRO yet");
        self.windows.chat_window.add_system(format!("The server opened the {label} window, which PlayRO doesn't have yet."));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_windows_are_named() {
        assert_eq!(super::ui_label(0), "Bank");
        assert_eq!(super::ui_label(7), "Attendance");
        assert_eq!(super::ui_label(9), "That window");
    }
}
