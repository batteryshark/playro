use crate::App;
use nostalre_game::quest::{MARKER_NONE, Quest, QuestHuntEntry, QuestMarker, marker_sprite_action};
use nostalre_ui_component::game::chat_window::ChatChannel;

impl App {
    pub(super) fn handle_quest_list_received(&mut self, quests: Vec<Quest>) {
        self.game.quest_log.replace(quests);
    }

    pub(super) fn handle_quest_added(&mut self, quest: Quest) {
        let title = self
            .game
            .data_table
            .quest_display
            .as_ref()
            .map(|t| t.title(quest.id))
            .unwrap_or_else(|| "Unknown Quest".to_string());
        self.game.quest_log.add(quest);
        // fx3 (rv3 F9): the first session's best news as a toast, and the chat line without kRO's " : "
        self.windows.hud.toasts.quest_news("New quest", &title);
        // fy3 (rv4 M2): and heard
        nostalre_ui::cue::cue(nostalre_ui::cue::Cue::QuestNew);
        self.windows.chat_window.add_message(
            format!("New quest: {title}"),
            [1.0, 1.0, 1.0, 1.0],
            ChatChannel::Public,
        );
    }

    pub(super) fn handle_quest_removed(&mut self, quest_id: u32) {
        // PlayRO TODO 29: the server completes an item quest when its reward is given (and removes it from the log)
        if self.game.quest_log.remove(quest_id)
            && let Some(q) = nostalre_game::data_table::item_quest_table::item_quest(quest_id)
        {
            tracing::info!("quest: item quest {quest_id} ({}) complete", q.title);
            self.windows.chat_window.add_message(
                format!("Quest complete: {}", q.title),
                [1.0, 1.0, 1.0, 1.0],
                ChatChannel::Public,
            );
        }
    }

    pub(super) fn handle_quest_hunt_updated(&mut self, entries: Vec<QuestHuntEntry>) {
        for entry in entries {
            let before = self
                .game
                .quest_log
                .objective(entry.hunt_id)
                .map(|(quest_id, o)| (quest_id, o.current, o.name.clone()));
            self.game.quest_log.update_hunt(entry);
            if let Some((quest_id, old_current, name)) = before
                && entry.current > old_current
            {
                let title = self
                    .game
                    .data_table
                    .quest_display
                    .as_ref()
                    .map(|t| t.title(quest_id))
                    .unwrap_or_default();
                self.windows.chat_window.add_message(
                    format!(
                        "Mission [{title}], you killed {name}. ({}/{})",
                        entry.current, entry.required
                    ),
                    [1.0, 1.0, 1.0, 1.0],
                    ChatChannel::Public,
                );
            }
        }
    }

    pub(super) fn handle_quest_active_changed(&mut self, quest_id: u32, active: bool) {
        self.game.quest_log.set_active(quest_id, active);
    }

    pub(super) fn handle_quest_npc_marker(
        &mut self,
        npc_id: u32,
        x: u16,
        y: u16,
        effect: i16,
        color: u8,
    ) {
        if effect == MARKER_NONE {
            self.game.quest_markers.remove(&npc_id);
        } else {
            if marker_sprite_action(effect).is_none() {
                tracing::debug!(
                    npc_id,
                    effect,
                    "quest marker icon kRO draws with another effect, not drawn"
                );
            }
            self.game.quest_markers.insert(
                npc_id,
                QuestMarker {
                    x,
                    y,
                    effect,
                    color,
                },
            );
        }
    }
}
