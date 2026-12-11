//! fm (d57o): the field objects' feedback: the treasure chest's toast and the note for a tap nothing answered
//! (nostalre_game::field_object says what and why).
use crate::App;
use nostalre_game::data_table::quest_display_table::has_hangul;
use nostalre_game::field_object::{self, PendingTalk, QUEST_OBJECTS_NPC, TalkWatch};
use nostalre_game::server_caps::QUEST_OBJECTS_HIDDEN;

/// The treasure toast counts an achievement done this long after the chest's tap
const TREASURE_TAP_SECS: f32 = 3.0;

impl App {
    pub(crate) fn ui_secs(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32()
    }

    /// A talk (CZ_CONTACTNPC) went to `id`: watch for its answer
    pub(crate) fn talk_sent(&mut self, id: u32) {
        let entities = &self.game.world.entities;
        let Some(npc) = entities.get(id) else { return };
        let (job, name) = (npc.job, npc.name.clone());
        let at = npc.movement.cell_position();
        let cells = entities.player().map_or(0, |p| {
            let (px, py) = p.movement.cell_position();
            (px as i32 - at.0 as i32).abs().max((py as i32 - at.1 as i32).abs())
        });
        let now = self.ui_secs();
        // fx3 (rv3 F3): a twin that takes its place on the cell gets the talk (events/entity.rs)
        self.twin_talk = Some((id, at, now));
        self.last_talk = Some((id, now));
        self.talk_watch.arm(id, job, name.as_deref(), cells, now);
    }

    /// Each frame: a talk nothing answered gets a note. qh: while the server hides quest objects
    /// (`quest-objects-hidden`), the note first asks it which quest the object is part of (`PRS|q|`, up to
    /// [`field_object::QUEST_ASK_SECS`]); without an answer it goes out as before
    pub(crate) fn talk_silence_check(&mut self) {
        let now = self.ui_secs();
        if let Some(talk) = self.talk_watch.ask_expired(now) {
            tracing::info!("talk: {} (job {}): no quest named in time", talk.gid, talk.job);
            self.silent_tap_note(&talk, None);
        }
        let Some(talk) = self.talk_watch.poll(now) else { return };
        if self.server_caps.on(QUEST_OBJECTS_HIDDEN) {
            tracing::info!("talk: {} (job {}) answered nothing: asking {QUEST_OBJECTS_NPC} for its quest", talk.gid, talk.job);
            self.whisper_quietly(QUEST_OBJECTS_NPC, &field_object::quest_ask_text(talk.gid));
            self.talk_watch.ask(talk, now);
            return;
        }
        self.silent_tap_note(&talk, None);
    }

    /// qh: the server's `PRS|q|<gid>|<quest ids>`: the waiting note, naming the first quest the client has a title for
    pub(crate) fn quest_object_line(&mut self, line: &str) {
        let Some((gid, ids)) = field_object::parse_quest_line(line) else { return };
        let Some(talk) = self.talk_watch.answered(gid) else { return };
        let table = self.game.data_table.quest_display.as_ref();
        let title = ids.iter().find_map(|id| {
            table.and_then(|t| t.get(*id)).map(|q| q.title.trim().to_string()).filter(|t| !t.is_empty() && !has_hangul(t))
        });
        tracing::info!("talk: {gid} (job {}): quests {ids:?}, title {title:?}", talk.job);
        self.silent_tap_note(&talk, title.as_deref());
    }

    fn silent_tap_note(&mut self, talk: &PendingTalk, quest: Option<&str>) {
        let (title, detail) = field_object::quest_tap_note(talk.job, talk.name.as_deref(), quest);
        tracing::info!("talk: {} (job {}) answered nothing: note '{title} · {detail}'", talk.gid, talk.job);
        self.windows.hud.toasts.note(&title, &detail);
    }

    /// Whether the tap just before was on a treasure chest (its achievement's toast says so)
    pub(crate) fn treasure_just_tapped(&self) -> bool {
        self.talk_watch.tapped_treasure(self.ui_secs(), TREASURE_TAP_SECS)
    }
}

pub(crate) type Watch = TalkWatch;
