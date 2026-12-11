//! fm (d57o): the things standing in the fields that are not people: quest marks (heaps of earth, traces, footprints),
//! the achievement treasure chests. playtest: "random scratch marks or NPCs in the fields, I click on them and they just
//! disappear, I have no idea what they're for".
//!
//! Two cases, both answered here on the client (no server change):
//! - **The treasure chest** (achievements.txt `ach_treasure#click`, sprite 4_TREASURE_BOX, unit name `#tr<id>`, so no
//!   name plate): cloaked for everyone; a 5x5 HIDDEN_WARP_NPC `#wp<id>` around it uncloaks it for you as you walk by;
//!   a tap completes the exploration achievement `<id>` and cloaks it for you again (`cloakonnpcself`), so it vanishes.
//!   Now it has a name plate ("Treasure Chest") and the tap's achievement toast says "Treasure found!" and stays longer.
//! - **A silent tap**: quest objects whose script ends at once when you are not on their quest (`if (!isbegin_quest(..))
//!   end;`, e.g. the Suspicious Heap of Earth on ein_fild09). The server answers nothing at all, so the tap looked
//!   broken. [`TalkWatch`] notices a talk that nothing answered and the client says so in a short note.
use crate::event::GameEvent;

/// 4_TREASURE_BOX: the achievement treasure chests (rAthena npc.hpp JT_4_TREASURE_BOX)
pub const JT_TREASURE_BOX: u16 = 10005;

/// What the chest's plate reads (its unit name is `#tr<id>`: nothing before the '#')
pub const TREASURE_CHEST_NAME: &str = "Treasure Chest";

/// How long a talk may go unanswered before the client says nothing happened. The servers run in the app: a
/// script's first answer comes within a frame or two.
pub const SILENT_AFTER_SECS: f32 = 1.2;

/// rAthena's npc_click answers only within AREA_SIZE + 1 cells (npc_checknear); farther, its silence means "too far",
/// not "nothing here"
pub const TALK_RANGE_CELLS: i32 = 14;

/// The plate name of a unit the server sent without one, when the client knows what it is
pub fn fallback_name(job: u16, name: Option<&str>) -> Option<&'static str> {
    let unnamed = name.is_none_or(|n| n.trim().is_empty());
    (unnamed && job == JT_TREASURE_BOX).then_some(TREASURE_CHEST_NAME)
}

/// The name a note uses for a unit: its plate name, the fallback, else "It"
pub fn spoken_name(job: u16, name: Option<&str>) -> String {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => fallback_name(job, name).unwrap_or("It").to_string(),
    }
}

/// The note for a tap nothing answered: (title, detail)
pub fn silent_tap_note(job: u16, name: Option<&str>) -> (String, String) {
    (spoken_name(job, name), "Nothing happens · not on its quest".to_string())
}

/// qh (d57o): the server's quest objects NPC (quest_objects.txt, mod `quest-objects-hidden`): a whisper
/// `what#<gid>` answers `PRS|q|<gid>|<quest id>,...` (empty: not one of its objects, or one held by a variable)
pub const QUEST_OBJECTS_NPC: &str = "NPC:PRS_QuestObj";

/// qh: how long a silent tap's note waits for the server to name the quest before it goes out as fm's
pub const QUEST_ASK_SECS: f32 = 1.0;

/// qh: the whisper asking which quests the unit `gid` belongs to
pub fn quest_ask_text(gid: u32) -> String {
    format!("what#{gid}")
}

/// qh: `PRS|q|<gid>|<id>,<id>`: the unit and its quest ids (none: the server has no quest for it)
pub fn parse_quest_line(line: &str) -> Option<(u32, Vec<u32>)> {
    let rest = line.strip_prefix("PRS|q|")?;
    let (gid, ids) = rest.split_once('|').unwrap_or((rest, ""));
    let gid = gid.trim().parse().ok()?;
    let ids = ids.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    Some((gid, ids))
}

/// qh: the note for a silent tap on a quest object the server named: (name, "part of <quest>"); fm's note without
/// a title (a stock server, an object held by a variable, a quest the client has no title for)
pub fn quest_tap_note(job: u16, name: Option<&str>, quest: Option<&str>) -> (String, String) {
    match quest.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => (spoken_name(job, name), format!("part of {q}")),
        None => silent_tap_note(job, name),
    }
}

/// The toasts for an achievement done right after tapping a treasure chest: (title, detail), and the reward's line
/// (a toast's pill holds about 60 characters, so the two do not share one)
pub fn treasure_toast(achievement: &str, has_reward: bool) -> ((String, String), Option<(String, String)>) {
    let found = ("Treasure found!".to_string(), achievement.to_string());
    let reward = has_reward.then(|| ("Reward".to_string(), "claim it in the Journal".to_string()));
    (found, reward)
}

/// Whether `event` is the server answering a talk to unit `target`: a dialog, a shop or window, a warp, a line of
/// chat, an effect, an emotion, the unit vanishing, an item, a quest, an achievement... Anything a script does when
/// clicked. A routine event (a monster walking, an HP tick) is not one.
pub fn answers_talk(event: &GameEvent, target: u32, player: u32) -> bool {
    use GameEvent as E;
    match event {
        E::EntityVanished { gid, .. } | E::EntityEmotion { gid, .. } => *gid == target,
        // a field's monsters cast, glow and fall ill all the time: only the NPC's or your own count
        E::PlayEffectOnEntity { gid, .. }
        | E::PlayMiscEffectOnEntity { gid, .. }
        | E::StatusEffectChanged { gid, .. } => *gid == target || *gid == player,
        // a script that ends at once still sends the dialog's close (rAthena clif_scriptclose) with nothing before
        // it: a close or clear alone is silence
        E::NpcDialogText { .. }
        | E::NpcDialogNext { .. }
        | E::NpcDialogMenu { .. }
        | E::NpcInputNumber { .. }
        | E::NpcInputString { .. }
        | E::NpcDealTypeSelect { .. }
        | E::NpcShopBuyList { .. }
        | E::NpcShopSellList { .. }
        | E::NpcMarketList { .. }
        | E::NpcBarterList { .. }
        | E::NpcCutin { .. }
        | E::NpcMusic { .. }
        | E::WarpList { .. }
        | E::StorageOpened { .. }
        | E::ServerWindowOpened { .. }
        | E::StylistOpened
        | E::QuestUiOpen { .. }
        | E::ServerUiMissing { .. }
        | E::BankUiOpen
        | E::Bank(_)
        | E::MapChanged { .. }
        | E::ChatMessage { .. }
        | E::BroadcastMessage { .. }
        | E::TalkboxContents { .. }
        | E::ShowSystemMessage { .. }
        | E::ServerMsg { .. }
        | E::ServerColoredMessage { .. }
        | E::ShowCardIllustration { .. }
        | E::SpecialPopup { .. }
        | E::SpecialItemObtained { .. }
        | E::NavigationGuide { .. }
        | E::ProgressBarStarted { .. }
        | E::SoundEffect { .. }
        | E::InventoryItemPickup { .. }
        | E::ExpGained { .. }
        | E::QuestAdded { .. }
        | E::QuestRemoved { .. }
        | E::QuestNpcMarker { .. }
        | E::Journal(_) => true,
        _ => false,
    }
}

/// The talk waiting for its answer
#[derive(Debug, Clone, PartialEq)]
pub struct PendingTalk {
    pub gid: u32,
    pub job: u16,
    pub name: Option<String>,
    /// The clock (seconds) it was sent at
    pub at: f32,
}

/// The last talk sent and whether the server answered it
#[derive(Debug, Default)]
pub struct TalkWatch {
    pending: Option<PendingTalk>,
    /// The last talk, answered or not, for "what did I just tap" (the treasure toast)
    last: Option<PendingTalk>,
    /// qh: a silent talk whose note waits for the server to name its quest, and when it was asked
    asked: Option<(PendingTalk, f32)>,
}

impl TalkWatch {
    /// A talk was sent to `gid` at `now`; `cells` away from the player
    pub fn arm(&mut self, gid: u32, job: u16, name: Option<&str>, cells: i32, now: f32) {
        let talk = PendingTalk { gid, job, name: name.map(str::to_string), at: now };
        self.last = Some(talk.clone());
        // too far: the server's silence means "come closer", which the walk there already says
        self.pending = (cells <= TALK_RANGE_CELLS).then_some(talk);
    }

    /// Every server event goes by here while a talk waits; true when it was the answer
    pub fn saw(&mut self, event: &GameEvent, player: u32) -> bool {
        if let Some(p) = &self.pending
            && answers_talk(event, p.gid, player)
        {
            self.pending = None;
            return true;
        }
        false
    }

    /// The talk nothing answered, once, [`SILENT_AFTER_SECS`] after it was sent
    pub fn poll(&mut self, now: f32) -> Option<PendingTalk> {
        let due = self.pending.as_ref().is_some_and(|p| now - p.at >= SILENT_AFTER_SECS);
        if due { self.pending.take() } else { None }
    }

    /// qh: the silent `talk`'s note waits (from `now`) for the server's `PRS|q|` (a later ask replaces it)
    pub fn ask(&mut self, talk: PendingTalk, now: f32) {
        self.asked = Some((talk, now));
    }

    /// qh: the waiting talk the server's answer for `gid` is about (taken), if any
    pub fn answered(&mut self, gid: u32) -> Option<PendingTalk> {
        if self.asked.as_ref().is_some_and(|(t, _)| t.gid == gid) { self.asked.take().map(|(t, _)| t) } else { None }
    }

    /// qh: the waiting talk, once no answer came in [`QUEST_ASK_SECS`]: its note goes out without a quest
    pub fn ask_expired(&mut self, now: f32) -> Option<PendingTalk> {
        if self.asked.as_ref().is_some_and(|(_, at)| now - at >= QUEST_ASK_SECS) { self.asked.take().map(|(t, _)| t) } else { None }
    }

    /// The unit tapped last, if within `secs` of `now`
    pub fn recent(&self, now: f32, secs: f32) -> Option<&PendingTalk> {
        self.last.as_ref().filter(|p| now - p.at <= secs)
    }

    /// Whether the last tap (within `secs`) was a treasure chest
    pub fn tapped_treasure(&self, now: f32, secs: f32) -> bool {
        self.recent(now, secs).is_some_and(|p| p.job == JT_TREASURE_BOX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quest_line_reads_the_unit_and_its_quests() {
        assert_eq!(parse_quest_line("PRS|q|110042|14610,14611"), Some((110042, vec![14610, 14611])));
        assert_eq!(parse_quest_line("PRS|q|110042|"), Some((110042, vec![])));
        assert_eq!(parse_quest_line("PRS|q|110042"), Some((110042, vec![])));
        assert_eq!(parse_quest_line("PRS|k|b|no"), None);
        assert_eq!(parse_quest_line("PRS|q|x|1"), None);
        assert_eq!(quest_ask_text(110042), "what#110042");
    }

    #[test]
    fn the_note_names_the_quest_when_the_server_does() {
        assert_eq!(
            quest_tap_note(557, Some("Suspicious Heap of Eart"), Some("Gun Recycling")),
            ("Suspicious Heap of Eart".to_string(), "part of Gun Recycling".to_string())
        );
        assert_eq!(quest_tap_note(557, Some("Heap"), None), silent_tap_note(557, Some("Heap")));
        assert_eq!(quest_tap_note(557, Some("Heap"), Some("  ")), silent_tap_note(557, Some("Heap")));
    }

    #[test]
    fn an_asked_note_waits_for_its_own_answer_or_the_time_limit() {
        let mut w = TalkWatch::default();
        let talk = PendingTalk { gid: 7, job: 557, name: Some("Heap".into()), at: 0.0 };
        w.ask(talk.clone(), 2.0);
        assert_eq!(w.answered(8), None, "another unit's answer is not this one's");
        assert_eq!(w.ask_expired(2.5), None);
        assert_eq!(w.answered(7), Some(talk.clone()));
        assert_eq!(w.answered(7), None, "taken once");
        w.ask(talk.clone(), 3.0);
        assert_eq!(w.ask_expired(3.0 + QUEST_ASK_SECS), Some(talk));
        assert_eq!(w.ask_expired(10.0), None);
    }
    use models::enums::vanish::VanishType;

    #[test]
    fn the_treasure_chest_gets_a_name_and_named_units_keep_theirs() {
        assert_eq!(fallback_name(JT_TREASURE_BOX, Some("")), Some(TREASURE_CHEST_NAME));
        assert_eq!(fallback_name(JT_TREASURE_BOX, None), Some(TREASURE_CHEST_NAME));
        assert_eq!(fallback_name(JT_TREASURE_BOX, Some("Box")), None);
        assert_eq!(fallback_name(557, Some("")), None);
        assert_eq!(spoken_name(557, Some("Suspicious Heap of Earth")), "Suspicious Heap of Earth");
        assert_eq!(spoken_name(557, Some(" ")), "It");
        assert_eq!(spoken_name(JT_TREASURE_BOX, None), TREASURE_CHEST_NAME);
    }

    #[test]
    fn a_talk_nothing_answers_is_reported_once_after_the_wait() {
        let mut w = TalkWatch::default();
        w.arm(7, 557, Some("Suspicious Heap of Earth"), 3, 10.0);
        assert_eq!(w.poll(10.5), None);
        w.saw(&GameEvent::EntityVanished { gid: 8, vanish_type: VanishType::OutOfSight }, 1);
        w.saw(&GameEvent::PlayMiscEffectOnEntity { gid: 9, code: 0 }, 1);
        let p = w.poll(11.3).expect("silent");
        assert_eq!((p.gid, p.job), (7, 557));
        assert_eq!(w.poll(12.0), None);
        let (title, detail) = silent_tap_note(p.job, p.name.as_deref());
        assert_eq!(title, "Suspicious Heap of Earth");
        assert!(detail.starts_with("Nothing happens"));
    }

    #[test]
    fn any_answer_clears_the_wait() {
        for event in [
            GameEvent::NpcDialogText { npc_id: 7, text: "There are signs...".into() },
            GameEvent::ChatMessage { gid: 7, message: "It's the Heap of Earth...".into() },
            GameEvent::EntityVanished { gid: 7, vanish_type: VanishType::OutOfSight },
            GameEvent::EntityEmotion { gid: 7, emotion_type: 1 },
            GameEvent::StorageOpened { cur: 0, max: 600 },
        ] {
            let mut w = TalkWatch::default();
            w.arm(7, 844, Some("Trace of Battle"), 2, 0.0);
            w.saw(&event, 1);
            assert_eq!(w.poll(5.0), None, "{event:?}");
        }
    }

    #[test]
    fn a_dialog_closed_with_nothing_in_it_is_silence() {
        let mut w = TalkWatch::default();
        w.arm(7, 557, Some("Suspicious Heap of Earth"), 3, 0.0);
        assert!(!w.saw(&GameEvent::NpcDialogClose { npc_id: 7 }, 1));
        assert!(w.poll(2.0).is_some());
    }

    #[test]
    fn another_units_emotion_or_vanish_is_no_answer() {
        assert!(!answers_talk(&GameEvent::EntityEmotion { gid: 9, emotion_type: 1 }, 7, 1));
        assert!(!answers_talk(&GameEvent::EntityVanished { gid: 9, vanish_type: VanishType::Die }, 7, 1));
        assert!(!answers_talk(&GameEvent::PlayEffectOnEntity { gid: 9, effect_id: 3, value: None }, 7, 1));
        assert!(answers_talk(&GameEvent::PlayEffectOnEntity { gid: 1, effect_id: 3, value: None }, 7, 1));
    }

    #[test]
    fn a_talk_from_too_far_is_not_watched() {
        let mut w = TalkWatch::default();
        w.arm(7, 557, Some("Heap"), TALK_RANGE_CELLS + 1, 0.0);
        assert_eq!(w.poll(5.0), None);
        assert_eq!(w.recent(1.0, 3.0).map(|p| p.gid), Some(7));
    }

    #[test]
    fn the_treasure_tap_is_remembered_for_its_toast() {
        let mut w = TalkWatch::default();
        w.arm(5, JT_TREASURE_BOX, Some(""), 2, 1.0);
        assert!(w.tapped_treasure(2.0, 3.0));
        assert!(!w.tapped_treasure(5.0, 3.0));
        let ((t, d), reward) = treasure_toast("South Prontera Field Exploration(2)", true);
        assert_eq!((t.as_str(), d.as_str()), ("Treasure found!", "South Prontera Field Exploration(2)"));
        assert!(reward.is_some_and(|(_, r)| r.contains("Journal")));
        assert!(treasure_toast("x", false).1.is_none());
    }
}
