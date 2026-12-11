//! d28 (TODO 15e): what the quest tracker shows and where it points. The tracked quest is the first active one (one
//! with a hunt left first). Its target, in this order: an NPC's navigation guide on this map (or the map it names),
//! the nearest monster in sight that its hunt wants, the nearest NPC with a quest mark (kRO marks quest NPCs).
//! A tap on the tracker (touch) or Quest on the View wheel walks to it.

use std::time::{Duration, Instant};

use crate::App;
use nostalre_game::entity::EntityCategory;
use nostalre_ui_component::hud::quest::QuestTracker;

/// d29: how long the tracker stays open after something changed (then it folds to its icon; qk: by touch it hides)
const SHOW_FOR: Duration = Duration::from_secs(6);
/// qk: by touch the card fades out over this when its time is up (no folded icon any more)
const TOUCH_FADE: Duration = Duration::from_millis(700);

/// d29 (TODO 17c): which quest the tracker follows and whether it is open
#[derive(Debug, Default)]
pub(crate) struct TrackerState {
    /// Picked in the quest list (else the first active quest with a hunt left)
    pub tracked: Option<u32>,
    /// Untracked: no tracker until a quest is tracked again
    pub hidden: bool,
    open_until: Option<Instant>,
    /// What it showed last (quest, step, map): a change opens it
    last: Option<(u32, String, String)>,
    /// d30: View + Y's choice over the setting (Always: Some(false) hides it; Off: Some(true) shows it); a change
    /// of the setting clears it
    toggled: Option<bool>,
    /// d30: the setting it was made for
    mode_seen: u8,
    /// d30: a tap on the open card walks once the long press (untrack) can no longer come
    walk_after: Option<Instant>,
    /// d35: controller mode's peek (L3 held, the Quest slice): shown until then, then faded out
    pub(crate) peek_until: Option<Instant>,
    /// mD: the hunt's map picked for (monster, the map the player is on): the nearest of its spawn maps by route
    hunt_maps: std::cell::RefCell<std::collections::HashMap<(u32, String), Option<String>>>,
    /// fx3 (rv3 Q2): a word on the card itself in place of its step ("No route from here · see Quests"), until then
    note: Option<(String, Instant)>,
    /// fx3 (rv3 Q3): Go's answer for (quest, map): why it cannot walk there (None: it can)
    go_block: Option<(u32, String, Option<String>)>,
}

/// fx3: how long the card's note stays
const NOTE_FOR: Duration = Duration::from_secs(6);

/// d35: controller mode's tracker (config `quest_tracker_pad`): 0 Peek (hidden; L3 held shows it a while), 1 Always,
/// 2 Auto-hide, 3 Off
pub(crate) const PAD_PEEK: u8 = 0;
const PEEK_FOR: Duration = Duration::from_secs(4);
const PEEK_FADE: Duration = Duration::from_millis(1000);

/// d30: a touch's tap comes at once, its long press after this: the tap's walk waits for it
const HOLD_WAIT: Duration = Duration::from_millis(450);

/// d30: Settings › Display › Quest tracker (config `quest_tracker`)
pub(crate) const TRACKER_ALWAYS: u8 = 0;
pub(crate) const TRACKER_AUTO: u8 = 1;
pub(crate) const TRACKER_OFF: u8 = 2;
/// d35: controller mode's Peek, as a tracker mode
const PEEK_MODE: u8 = 10;

impl TrackerState {
    pub(crate) fn show(&mut self) {
        self.open_until = Some(Instant::now() + SHOW_FOR);
        self.peek_until = Some(Instant::now() + PEEK_FOR);
        // d30: the Quest slice or a tap brings back a tracker View + Y hid (Always)
        if self.toggled == Some(false) {
            self.toggled = None;
        }
    }

    fn open(&self) -> bool {
        self.open_until.is_some_and(|t| Instant::now() < t)
    }

    /// qk (playtest: the folded "!" sat "kind of right in the middle of the screen"): by touch there is no folded icon.
    /// Whether the card shows at `now` in `mode`, and how far faded out (0 fully drawn); None: not drawn at all.
    /// Always: the card for good (unless View + Y hid it). Auto-hide: SHOW_FOR after a change, a tap or the wheel's
    /// Quest slice, then it fades away. Off: only when asked (the wheel's Quest slice, PEEK_FOR), then it fades away
    fn touch_shown(&self, mode: u8, now: Instant) -> Option<f32> {
        let until = match mode {
            TRACKER_AUTO => self.open_until,
            TRACKER_OFF => self.peek_until,
            _ => return (self.toggled != Some(false)).then_some(0.0),
        }?;
        if now < until {
            Some(0.0)
        } else if now < until + TOUCH_FADE {
            Some(now.duration_since(until).as_secs_f32() / TOUCH_FADE.as_secs_f32())
        } else {
            None
        }
    }

    /// d30: whether the card is drawn open in `mode` (Always: unless View + Y hid it; Off: only once View + Y showed
    /// it; Auto-hide: a few seconds after a change), and whether it is drawn at all
    fn visible(&self, mode: u8) -> (bool, bool) {
        match mode {
            TRACKER_AUTO => (true, self.open()),
            TRACKER_OFF => (self.toggled == Some(true), true),
            _ => (self.toggled != Some(false), true),
        }
    }
}

impl App {
    /// PlayRO TODO 29: an old-style item quest's objectives are its items to bring, counted from the bag (the server
    /// sends none): set each frame before the tracker and the quest windows read the log
    pub(crate) fn sync_item_quests(&mut self) {
        use nostalre_game::data_table::item_quest_table::item_quest;
        let inventory = &self.game.character.inventory;
        let data = &self.game.data_table;
        for quest in self.game.quest_log.quests.iter_mut() {
            // fx3 (rv3 Q3): the island's first battle counts its 2 Wood too
            const FIRST_BATTLE_ITEMS: &[(u32, u32)] = &[(nostalre_game::quest_steps::WOOD, 2)];
            let items: &[(u32, u32)] = match item_quest(quest.id) {
                Some(q) => &q.items,
                None if quest.id == nostalre_game::quest_steps::FIRST_BATTLE => FIRST_BATTLE_ITEMS,
                None => continue,
            };
            let objectives: Vec<_> = items
                .iter()
                .map(|&(item, count)| nostalre_game::quest::QuestObjective {
                    hunt_id: 0,
                    mob_id: 0,
                    name: data.item_name_for(item, true),
                    current: inventory.count_of(item).clamp(0, i16::MAX as i32) as i16,
                    required: count.min(i16::MAX as u32) as i16,
                })
                .collect();
            if quest.objectives != objectives {
                quest.objectives = objectives;
            }
        }
    }

    /// d29: the tracker's view this frame (None when untracked or no quest): opened when its quest, step or map
    /// changed
    pub(crate) fn quest_tracker_view(&mut self) -> Option<QuestTracker> {
        if self.quest_track.hidden {
            return None;
        }
        // d35: controller mode has its own setting (default Peek); touch keeps quest_tracker
        let pad = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        let mode = self.tracker_mode(pad);
        if self.quest_track.mode_seen != mode {
            self.quest_track.mode_seen = mode;
            self.quest_track.toggled = None;
        }
        let mut fade = 0.0;
        // qk: by touch the card shows or is gone (no folded icon); a quest change is noticed below before it is drawn
        let touch_fade = if pad { None } else { self.quest_track.touch_shown(mode, Instant::now()) };
        let (drawn, open) = if !pad {
            fade = touch_fade.unwrap_or(0.0);
            (true, true)
        } else if mode == PEEK_MODE {
            let now = Instant::now();
            match self.quest_track.peek_until {
                _ if self.quest_track.toggled == Some(true) => (true, true),
                Some(t) if now < t => (true, true),
                Some(t) if now < t + PEEK_FADE => {
                    fade = now.duration_since(t).as_secs_f32() / PEEK_FADE.as_secs_f32();
                    (true, true)
                }
                _ => (false, false),
            }
        } else {
            self.quest_track.visible(mode)
        };
        if !drawn {
            return None;
        }
        // qk: by touch the card is not drawn under the zone's banner: its time starts once the banner is gone (a zone
        // change's card came and went behind it)
        if !pad && self.transition.banner_up() {
            let now = Instant::now();
            for until in [&mut self.quest_track.open_until, &mut self.quest_track.peek_until] {
                if until.is_some_and(|t| t > now) {
                    *until = Some(now + SHOW_FOR);
                }
            }
        }
        let stamp_open = self.quest_track.open_until;
        // wz: the quest picked for you stays tracked until it ends (playtest: the Lighthalzen subjugation's 80 kills done,
        // the tracker jumped to another quest instead of saying to go back): the first pick holds, not the first
        // quest with kills to go each frame
        if self.quest_track.tracked.is_none() {
            self.quest_track.tracked = self.tracked_quest_id();
        }
        let (view, _) = self.quest_tracker();
        let mut view = view?;
        let id = self.tracked_quest_id().unwrap_or(0);
        let key = (id, view.step.clone(), self.game.session.current_map.clone().unwrap_or_default());
        if self.quest_track.last.as_ref() != Some(&key) {
            self.quest_track.last = Some(key);
            // a change opens it (Auto-hide) but never undoes View + Y
            self.quest_track.open_until = Some(Instant::now() + SHOW_FOR);
        }
        // fx3 (rv3 Q5): a quest walk under way: the card says the route's next leg and points along it
        if self.quest_card_routes()
            && let Some(b) = self.travel_banner()
        {
            if !b.step.is_empty() {
                view.step = format!("{} · {}", view.step, b.step);
            }
            view.elsewhere = None;
            if b.arrow.is_some() {
                view.arrow = b.arrow;
            }
            // the walk keeps it open (Auto-hide), as the strip stayed
            self.quest_track.open_until = Some(Instant::now() + SHOW_FOR);
        }
        if !pad {
            // qk: drawn only while shown (a change just now opens it: open_until moved)
            let changed = self.quest_track.open_until != stamp_open;
            let shown = if changed { self.quest_track.touch_shown(mode, Instant::now()) } else { touch_fade };
            let fade = shown?;
            view.expanded = true;
            view.fade = fade;
            return Some(view);
        }
        view.expanded = open || (mode != PEEK_MODE && self.quest_track.open());
        view.fade = fade;
        Some(view)
    }

    /// d35: the tracker's way in this mode: touch quest_tracker (0 Always, 1 Auto-hide, 2 Off); controller
    /// quest_tracker_pad (0 Peek, 1 Always, 2 Auto-hide, 3 Off) mapped onto the same, Peek as PEEK_MODE
    fn tracker_mode(&self, pad: bool) -> u8 {
        if !pad {
            return self.config.quest_tracker;
        }
        match self.config.quest_tracker_pad {
            PAD_PEEK => PEEK_MODE,
            1 => TRACKER_ALWAYS,
            2 => TRACKER_AUTO,
            _ => TRACKER_OFF,
        }
    }

    /// d35: L3 held (controller mode): the tracker shows for PEEK_FOR, then fades; an untracked quest is tracked again
    pub(crate) fn peek_quest_tracker(&mut self) {
        // ca: no quest under way: L3 held showed nothing at all, as if the button were dead; say so
        if self.tracked_quest_id().is_none() && self.curated_goal(None).is_none() {
            // fx3 (rv3 Q7): a sentence, and where quests come from
            self.windows.hud.toasts.note("No active quest", "Look for NPCs with a yellow !");
            tracing::info!("quest: tracker peek (L3 held): no quest under way");
            return;
        }
        if self.quest_track.hidden {
            if let Some(id) = self.tracked_quest_id() {
                self.track_quest(id);
            }
        }
        self.quest_track.peek_until = Some(Instant::now() + PEEK_FOR);
        tracing::info!("quest: tracker peek (L3 held)");
    }

    /// qk: the touch wheel's Quest slice (hold Chat): the card shows (Auto-hide SHOW_FOR, Off PEEK_FOR), as L3 held
    /// does with a controller; an untracked quest is tracked again. A tap on the card still walks there
    pub(crate) fn wheel_quest_peek(&mut self) {
        if self.tracked_quest_id().is_none() && self.curated_goal(None).is_none() {
            // fx3 (rv3 Q7): a sentence, and where quests come from
            self.windows.hud.toasts.note("No active quest", "Look for NPCs with a yellow !");
            tracing::info!("quest: tracker peek (wheel Quest): no quest under way");
            return;
        }
        if self.quest_track.hidden {
            if let Some(id) = self.tracked_quest_id() {
                self.track_quest(id);
            }
        }
        self.quest_track.show();
        tracing::info!("quest: tracker peek (wheel Quest)");
    }

    /// d30: View + Y (controller mode, where the tracker cannot be tapped): shows or hides it as the setting
    /// allows; an untracked quest is tracked again
    pub(crate) fn toggle_quest_tracker(&mut self) {
        if self.quest_track.hidden {
            if let Some(id) = self.tracked_quest_id() {
                self.track_quest(id);
            }
            return;
        }
        let pad = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        let mode = self.tracker_mode(pad);
        let t = &mut self.quest_track;
        let shown = match mode {
            PEEK_MODE => {
                t.toggled = if t.toggled == Some(true) { None } else { Some(true) };
                if t.toggled.is_none() {
                    t.peek_until = None;
                }
                t.toggled == Some(true)
            }
            TRACKER_AUTO => {
                if t.open() {
                    t.open_until = None;
                    false
                } else {
                    t.show();
                    true
                }
            }
            TRACKER_OFF => {
                t.toggled = if t.toggled == Some(true) { None } else { Some(true) };
                t.toggled == Some(true)
            }
            _ => {
                t.toggled = if t.toggled == Some(false) { None } else { Some(false) };
                t.toggled != Some(false)
            }
        };
        tracing::info!("quest: tracker {} (View + Y, setting {mode})", if shown { "shown" } else { "hidden" });
    }

    /// d29: a finger on the tracker: a tap opens it (or, open, walks there); held, it untracks
    pub(crate) fn quest_tracker_taps(&mut self, taps: nostalre_ui_component::hud::quest::TrackerTaps) {
        if taps.hold {
            self.quest_track.walk_after = None;
            self.untrack_quest();
        } else if taps.tap && self.quest_card_routes() {
            // fx3 (rv3 Q5): the card is the walk's display: a tap on it stops the walk (the strip's ✕ did)
            self.quest_track.walk_after = None;
            self.stop_travel(None);
            self.windows.hud.toasts.note("Walk stopped", "Tap the quest card to go again");
        } else if taps.tap {
            let (_, open) = self.quest_track.visible(self.tracker_mode(false));
            if open || self.quest_track.open() {
                self.quest_track.walk_after = Some(Instant::now() + HOLD_WAIT);
            }
            self.quest_track.show();
        } else if self.quest_track.walk_after.is_some_and(|t| Instant::now() >= t) {
            self.quest_track.walk_after = None;
            if !self.quest_track.hidden {
                self.walk_to_quest();
            }
        }
    }

    pub(crate) fn untrack_quest(&mut self) {
        self.quest_track.hidden = true;
        tracing::info!("quest: tracker hidden (untracked)");
        self.windows
            .chat_window
            .add_system("Quest tracker hidden. Track a quest in Quests to show it again.".to_string());
    }

    pub(crate) fn track_quest(&mut self, id: u32) {
        self.quest_track.tracked = Some(id);
        self.quest_track.hidden = false;
        self.quest_track.show();
        tracing::info!("quest: tracking quest {id}");
    }

    /// The quest the tracker follows: the picked one while it is still active, else the first active one with a
    /// hunt left, else the first active one
    pub(crate) fn tracked_quest_id(&self) -> Option<u32> {
        let log = &self.game.quest_log;
        if let Some(id) = self.quest_track.tracked
            && log.quests.iter().any(|q| q.id == id && q.active)
        {
            return Some(id);
        }
        let active: Vec<_> = log.quests.iter().filter(|q| q.active).collect();
        active
            .iter()
            .find(|q| q.objectives.iter().any(|o| o.current < o.required))
            .or(active.first())
            .map(|q| q.id)
    }

    /// The tracker's view and its target cell on this map
    pub(crate) fn quest_tracker(&self) -> (Option<QuestTracker>, Option<(u16, u16)>) {
        let (view, goal) = self.quest_tracker_goal();
        let here = self.game.session.current_map.as_deref().unwrap_or_default();
        let on_map = goal.filter(|g| nostalre_game::same_map(&g.place.map, here)).map(|g| (g.place.x, g.place.y));
        (view, on_map)
    }

    /// mD: the tracker's view and where its next step is (any map): the NPC's or monster's place and who it is
    pub(crate) fn quest_tracker_goal(&self) -> (Option<QuestTracker>, Option<QuestGoal>) {
        self.quest_goal_of(self.tracked_quest_id())
    }

    /// fx3: the view and next step's place of quest `id` (the tracked one, or the one picked in Quests)
    fn quest_goal_of(&self, id: Option<u32>) -> (Option<QuestTracker>, Option<QuestGoal>) {
        use nostalre_game::data_table::quest_target_table::QuestTargets;
        use nostalre_game::navigation::route::Place;
        let log = &self.game.quest_log;
        let quest = id.and_then(|id| log.get(id));
        // fx3 (rv3 Q1, F2): the first quests' curated step (and the cabin's before any quest)
        if let Some(curated) = self.curated_goal(quest.map(|q| q.id)) {
            return self.with_note(curated);
        }
        let Some(quest) = quest else {
            return (None, None);
        };
        let table = self.game.data_table.quest_display.as_ref();
        let title = table.map_or_else(|| format!("Quest {}", quest.id), |t| t.title(quest.id));
        let hunt = quest.objectives.iter().find(|o| o.current < o.required);
        // fx3 (rv3 Q1): the objective, short and imperative: a curated one, the quest db's step ("Talk to Sailor in
        // Remote Island"), else the summary's first sentence (kRO's summaries are story paragraphs, cut mid-sentence)
        let made_step = nostalre_game::quest_steps::short_step(quest.id).or_else(|| table.and_then(|t| t.step(quest.id)));
        let summary_step = made_step
            .map(str::to_string)
            .or_else(|| table.map(|t| nostalre_game::quest_steps::first_sentence(&nostalre_ui::draw::strip_color_codes(&t.summary(quest.id)))))
            .filter(|s| !s.trim().is_empty());
        // d56c: no English summary (the data's was Korean): the step names the NPC once the goal is known. wl: the
        // summary may be the step made from the quest db ("Talk to Emily in Prontera Field", "Collect Jellopy from
        // Poring"): one that only names an NPC gives way to the live target's name too
        let generated_npc_step = made_step.is_some()
            && summary_step.as_deref().is_some_and(|s| ["Talk to ", "Go to the marked spot", "Check the "].iter().any(|p| s.starts_with(p)));
        let no_summary = hunt.is_none() && (summary_step.is_none() || generated_npc_step);
        let step = match hunt {
            Some(o) => format!("{} {} / {}", o.name, o.current.max(0), o.required),
            // wz: every count done: back to whoever gave it (the NPC's name and way follow as `who`)
            None if !quest.objectives.is_empty() => "All done · report back".to_string(),
            None => summary_step.unwrap_or_else(|| "Talk to the quest's NPC".to_string()),
        };
        let Some(player) = self.game.world.entities.player() else {
            return (Some(QuestTracker { title, step, ..Default::default() }), None);
        };
        let (px, py) = player.movement.cell_position();
        let here = self.game.session.current_map.clone().unwrap_or_default();
        let name = |m: &str| nostalre_ui_component::hud::place_name(&self.game.data_table, m).to_string();
        let near = |cells: &mut dyn Iterator<Item = (u16, u16)>| {
            cells.min_by_key(|&(x, y)| {
                let (dx, dy) = (x as i32 - px as i32, y as i32 - py as i32);
                dx * dx + dy * dy
            })
        };
        let at = |map: &str, x: u16, y: u16, who: Option<String>| QuestGoal { place: Place::new(map, x, y), who };
        let mut goal: Option<QuestGoal> = None;
        // an NPC's navigation guide
        if let Some(nav) = &self.game.navigation {
            use nostalre_game::navigation::NavTarget;
            goal = match nav.target {
                NavTarget::Cell { x, y } => Some(at(&nav.map, x.max(0) as u16, y.max(0) as u16, None)),
                _ if nostalre_game::same_map(&nav.map, &here) => None,
                _ => nostalre_game::navigation::world::World::shipped()
                    .default_cell(&nav.map)
                    .map(|(x, y)| at(&nav.map, x, y, None)),
            };
        }
        // PlayRO TODO 29: an item quest points at its NPC
        if goal.is_none()
            && let Some(q) = nostalre_game::data_table::item_quest_table::item_quest(quest.id)
        {
            goal = Some(at(&q.map, q.x, q.y, None));
        }
        // a hunt: the nearest such monster in sight, else (mD) the map where most of them live
        if goal.is_none()
            && let Some(o) = hunt.filter(|o| o.mob_id != 0)
        {
            let seen = near(&mut self.game.world.entities.iter().filter(|e| {
                e.category() == EntityCategory::Monster && u32::from(e.job) == o.mob_id && e.hp != Some(0)
            }).map(|e| e.movement.cell_position()));
            let spawns = QuestTargets::shipped().spawn_maps(o.mob_id);
            goal = match seen {
                Some((x, y)) => Some(at(&here, x, y, Some(o.name.clone()))),
                None if spawns.iter().any(|(m, _)| nostalre_game::same_map(m, &here)) => None,
                None => self.hunt_map(o.mob_id, &here, (px, py)).and_then(|m| {
                    nostalre_game::navigation::world::World::shipped()
                        .default_cell(&m)
                        .map(|(x, y)| at(&m, x, y, Some(o.name.clone())))
                }),
            };
        }
        // mD: the NPC that moves the quest on (from the server's scripts)
        if goal.is_none() && hunt.is_none()
            && let Some(n) = QuestTargets::shipped().next_npc(quest.id, &here)
        {
            goal = Some(at(&n.map, n.x, n.y, Some(n.name.clone())));
        }
        // a quest mark on this map
        if goal.is_none()
            && let Some((x, y)) = near(&mut self.game.quest_markers.values().map(|m| (m.x, m.y)))
        {
            goal = Some(at(&here, x, y, None));
        }
        let mut elsewhere = None;
        let mut target = None;
        if let Some(g) = &goal {
            if nostalre_game::same_map(&g.place.map, &here) {
                target = Some((g.place.x, g.place.y));
            } else {
                elsewhere = Some(name(&g.place.map));
            }
        }
        let arrow = target.and_then(|t| self.arrow_to((px, py), t));
        // a monster's name is in the step already
        let mut who = goal.as_ref().and_then(|g| g.who.clone()).filter(|w| hunt.is_none_or(|o| &o.name != w));
        let mut step = step;
        if no_summary && let Some(npc) = who.take() {
            // "Talk to Emily · To Prontera Field 05" rather than "Talk to the quest's NPC · Emily in ..."
            step = talk_step(&npc);
        }
        let view = QuestTracker { title, step, arrow, elsewhere, who, expanded: true, max_lines: 3, fade: 0.0 };
        self.with_note((Some(view), goal))
    }

    /// The way on screen from cell `from` to `to` (radians, as the tracker draws it) and cells to go
    fn arrow_to(&self, (px, py): (u16, u16), (tx, ty): (u16, u16)) -> Option<(f32, u32)> {
        let (dx, dy) = (tx as f32 - px as f32, ty as f32 - py as f32);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.5 {
            return Some((0.0, 0));
        }
        // the way on screen: the player's feet and a point two cells toward the target, projected
        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
        let a = self.ground_on_screen(fx, fy)?;
        let b = self.ground_on_screen(fx + dx / len * 2.0, fy + dy / len * 2.0)?;
        Some(((b.1 - a.1).atan2(b.0 - a.0), len.round() as u32))
    }

    /// fx3 (rv3 Q1, F2): the curated step of the first quests (`quest_steps`), with its target on this map
    fn curated_goal(&self, quest: Option<u32>) -> Option<(Option<QuestTracker>, Option<QuestGoal>)> {
        use nostalre_game::navigation::route::Place;
        let player = self.game.world.entities.player()?;
        let here = self.game.session.current_map.clone()?;
        let me = player.movement.cell_position();
        let inventory = &self.game.character.inventory;
        let s = nostalre_game::quest_steps::curated(quest, &here, me, &|item| inventory.count_of(item))?;
        let title = match quest {
            Some(id) => self.game.data_table.quest_display.as_ref().map_or_else(|| format!("Quest {id}"), |t| t.title(id)),
            None => nostalre_game::quest_steps::NO_QUEST_TITLE.to_string(),
        };
        // a hunt: the nearest such monster in sight
        let target = s.target.or_else(|| {
            let mob = s.hunt?;
            self.game
                .world
                .entities
                .iter()
                .filter(|e| e.category() == EntityCategory::Monster && u32::from(e.job) == mob && e.hp != Some(0))
                .map(|e| e.movement.cell_position())
                .min_by_key(|&(x, y)| {
                    let (dx, dy) = (x as i32 - me.0 as i32, y as i32 - me.1 as i32);
                    dx * dx + dy * dy
                })
        });
        let who = s.who.map(str::to_string);
        let goal = target.map(|(x, y)| QuestGoal { place: Place::new(&here, x, y), who: who.clone() });
        let arrow = target.and_then(|t| self.arrow_to(me, t));
        let view = QuestTracker { title, step: s.step, arrow, elsewhere: None, who, expanded: true, max_lines: 3, fade: 0.0 };
        Some((Some(view), goal))
    }

    /// fx3 (rv3 Q2): the card's note, while it is up, in place of the step and its way
    fn with_note(&self, (view, goal): (Option<QuestTracker>, Option<QuestGoal>)) -> (Option<QuestTracker>, Option<QuestGoal>) {
        let view = view.map(|mut v| {
            if let Some((note, until)) = &self.quest_track.note
                && Instant::now() < *until
            {
                v.step = note.clone();
                v.arrow = None;
                v.who = None;
                v.elsewhere = None;
            }
            v
        });
        (view, goal)
    }

    /// fx3: quest `id`'s curated step here (the card's line), if it has one
    pub(crate) fn curated_step(&self, id: u32) -> Option<String> {
        let here = self.game.session.current_map.as_deref()?;
        let me = self.game.world.entities.player()?.movement.cell_position();
        let inventory = &self.game.character.inventory;
        nostalre_game::quest_steps::curated(Some(id), here, me, &|item| inventory.count_of(item)).map(|s| s.step)
    }

    /// fx3 (rv3 Q5): by touch a walk the quest card asked for is shown on the card, not on the strip
    pub(crate) fn quest_card_routes(&self) -> bool {
        let pad = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        !pad && !self.quest_track.hidden && self.travel.active.as_ref().is_some_and(|t| t.for_quest)
    }

    /// fx3 (rv3 Q3): why Quests' Go cannot walk to quest `id`'s next step from here (None: it can). Kept per quest
    /// and map, worked out again when either changes
    pub(crate) fn quest_go_block(&mut self, id: u32) -> Option<String> {
        use nostalre_game::navigation::route::{no_grids, route, Place, RouteOptions};
        use nostalre_game::navigation::world::World;
        let here = self.game.session.current_map.clone().unwrap_or_default();
        let (_, goal) = self.quest_goal_of(Some(id));
        let key = format!("{here}|{}", goal.as_ref().map_or(String::new(), |g| format!("{} {} {}", g.place.map, g.place.x, g.place.y)));
        if let Some((qid, k, why)) = &self.quest_track.go_block
            && *qid == id
            && *k == key
        {
            return why.clone();
        }
        let me = self.game.world.entities.player().map(|p| p.movement.cell_position()).unwrap_or((0, 0));
        // a curated step's hunt on this map (the island's Porings, none in sight yet) still has somewhere to go
        let curated_here = nostalre_game::quest_steps::curated(Some(id), &here, me, &|_| 0).is_some();
        let why = match goal {
            None if curated_here => None,
            None => Some("No place known for this step".to_string()),
            Some(g) if nostalre_game::same_map(&g.place.map, &here) => None,
            Some(g) => {
                let mut options = RouteOptions::all();
                options.mods = self.server_caps.active_mods();
                options.unlocked = self.server_caps.unlocked().cloned();
                options.warper = !self.server_caps.is_known() || self.server_caps.on("warper");
                let from = Place::new(&nostalre_game::navigation::route::bare_map(&here), me.0, me.1);
                route(World::shipped(), &from, &g.place, &options, &no_grids).is_none().then(|| "No way there from here".to_string())
            }
        };
        tracing::info!("quest: Go for {id} on {here}: {}", why.as_deref().unwrap_or("a way found"));
        self.quest_track.go_block = Some((id, key, why.clone()));
        why
    }

    /// fx3 (rv3 Q3): Quests' Go: the quest tracked, the menu closed, the walk to its next step
    pub(crate) fn quest_go(&mut self, id: u32) {
        self.track_quest(id);
        self.close_quests();
        tracing::info!("quest: Go ({id})");
        self.walk_to_quest();
    }

    /// fx3 (rv3 Q3): Quests' Show on map: the quest tracked, the map open on its next step (Route here on its card)
    pub(crate) fn quest_show_on_map(&mut self, id: u32) {
        self.track_quest(id);
        let (view, goal) = self.quest_tracker_goal();
        let Some(goal) = goal else {
            tracing::info!("quest: Show on map ({id}): no place known");
            self.quest_no_route();
            return;
        };
        self.close_quests();
        let label = goal.who.clone().or(view.map(|v| v.title)).unwrap_or_else(|| "Quest".to_string());
        tracing::info!("quest: Show on map ({id}): {} {},{} ({label})", goal.place.map, goal.place.x, goal.place.y);
        self.windows.world_map_window.open_at(&goal.place.map, (goal.place.x, goal.place.y), label);
    }

    /// The quests out of the way (the menu's Quests tab, or their own sheet)
    fn close_quests(&mut self) {
        if self.windows.menu.is_open() {
            self.windows.menu.close();
        }
        self.windows.quest_window.close();
    }

    /// fx3 (rv3 Q2): no way to the quest's next step: the card says so (not a chat line) and Quests opens on it
    pub(crate) fn quest_no_route(&mut self) {
        self.quest_track.note = Some(("No route from here · see Quests".to_string(), Instant::now() + NOTE_FOR));
        self.quest_track.show();
        let id = self.tracked_quest_id();
        tracing::info!("quest: no route to the quest's next step ({id:?}): the card says so, Quests opened");
        if let Some(id) = id {
            self.quest_ui_open(id);
        }
    }

    /// mD: of the maps a hunted monster lives on (the busier ones), the nearest by route from here (kept per map)
    fn hunt_map(&self, mob: u32, here: &str, me: (u16, u16)) -> Option<String> {
        use nostalre_game::data_table::quest_target_table::QuestTargets;
        use nostalre_game::navigation::route::{no_grids, route, Place, RouteOptions};
        use nostalre_game::navigation::world::World;
        let key = (mob, here.to_string());
        if let Some(m) = self.quest_track.hunt_maps.borrow().get(&key) {
            return m.clone();
        }
        let spawns = QuestTargets::shipped().spawn_maps(mob);
        let most = spawns.first().map_or(0, |s| s.1);
        let world = World::shipped();
        let from = Place::new(here, me.0, me.1);
        let pick = spawns
            .iter()
            .filter(|(_, n)| *n * 4 >= most)
            .take(12)
            .filter_map(|(m, _)| {
                let (x, y) = world.default_cell(m)?;
                let r = route(world, &from, &Place::new(m, x, y), &RouteOptions::walking(), &no_grids)?;
                Some((r.cost, m.clone()))
            })
            .min()
            .map(|(_, m)| m)
            .or_else(|| spawns.first().map(|s| s.0.clone()));
        tracing::info!("quest: monster {mob} hunted from {here}: {pick:?}");
        self.quest_track.hunt_maps.borrow_mut().insert(key, pick.clone());
        pick
    }

    /// The tracker's target walked to (a tap on it, Quest on the wheel): mD: on any map ("take me there")
    pub(crate) fn walk_to_quest(&mut self) {
        let (view, goal) = self.quest_tracker_goal();
        match goal {
            Some(g) => {
                let label = g.who.clone().or_else(|| view.map(|v| v.title)).unwrap_or_else(|| "the quest".to_string());
                tracing::info!("quest: take me there: {} {},{} ({label})", g.place.map, g.place.x, g.place.y);
                self.travel_to(g.place, label);
                if let Some(t) = self.travel.active.as_mut() {
                    t.for_quest = true;
                }
            }
            None => {
                tracing::info!("quest: no target to walk to");
                self.quest_no_route();
            }
        }
    }
}

/// wl: the tracker's step for an NPC with no English summary: "Talk to Emily"; nav-data.py names a hidden-name NPC
/// ("???", "#...") by its sprite or role, "Marked Spot" an invisible one (a spot walked onto or clicked); a name
/// still unreadable never shows ("Talk to ???")
pub(crate) fn talk_step(npc: &str) -> String {
    // nav-data.py's names for hidden-name NPCs that are things (quest-titles.py's THINGS)
    const THINGS: [&str; 11] = ["Treasure Chest", "Rope Pile", "Crack in the Wall", "Glowing Light", "Robot", "Guild Flag",
        "Broken Beta", "Soil", "Notice Board", "Traces", "Box"];
    let readable = npc.chars().filter(|c| c.is_alphabetic()).count() >= 2;
    match npc {
        "Marked Spot" => "Go to the marked spot".to_string(),
        _ if THINGS.contains(&npc) => format!("Check the {npc}"),
        _ if !readable => "Talk to the quest's NPC".to_string(),
        _ => format!("Talk to {npc}"),
    }
}

/// wl: the world map's quest pin for the tracker's step: (map, x, y, label): "Contract with Emily: Talk to Emily"
pub(crate) fn quest_pin(view: &QuestTracker, goal: &QuestGoal) -> (String, u16, u16, String) {
    let mut label = view.title.clone();
    let step = match &view.who {
        Some(who) if !view.step.contains(who.as_str()) => format!("{} · {who}", view.step),
        _ => view.step.clone(),
    };
    if !step.is_empty() {
        label = format!("{label}: {step}");
    }
    (nostalre_game::map_key(&goal.place.map), goal.place.x, goal.place.y, label)
}

#[cfg(test)]
mod pin_tests {
    use super::*;
    use nostalre_game::navigation::route::Place;

    #[test]
    fn a_hidden_name_npc_never_reads_talk_to_question_marks() {
        assert_eq!(talk_step("Emily"), "Talk to Emily");
        assert_eq!(talk_step("???"), "Talk to the quest's NPC");
        assert_eq!(talk_step(""), "Talk to the quest's NPC");
        assert_eq!(talk_step("Marked Spot"), "Go to the marked spot");
        assert_eq!(talk_step("Glowing Light"), "Check the Glowing Light");
        // the shipped table names them all (nav-data.py, wl): no "???" and no empty name left
        use nostalre_game::data_table::quest_target_table::QuestTargets;
        let t = QuestTargets::shipped();
        let bad = t.npc_names().filter(|n| !n.chars().any(char::is_alphabetic)).count();
        assert_eq!(bad, 0, "quest NPCs with no readable name");
        // Sewer Pipe Straggler (11615: "???????????????", a blue light) and 11729 ("???", a figure) read as such
        assert_eq!(t.next_npc(11615, "prontera").map(|n| n.name.as_str()), Some("Glowing Light"));
        assert_eq!(t.next_npc(11729, "prontera").map(|n| n.name.as_str()), Some("Stranger"));
        // an invisible one (Mora's, sprite 844) is a spot
        assert!(t.npcs(5019).iter().any(|n| n.map == "mora" && n.x == 107 && n.name == "Marked Spot"));
    }

    /// qk: by touch the card shows or is gone, never folded: Auto-hide after a change then faded away, Off only when
    /// asked (the wheel's Quest slice), Always for good
    #[test]
    fn the_touch_tracker_shows_then_is_gone() {
        let now = Instant::now();
        let mut t = TrackerState::default();
        assert_eq!(t.touch_shown(TRACKER_AUTO, now), None, "nothing changed: no card, no icon");
        assert_eq!(t.touch_shown(TRACKER_OFF, now), None);
        assert_eq!(t.touch_shown(TRACKER_ALWAYS, now), Some(0.0));
        t.open_until = Some(now + SHOW_FOR);
        assert_eq!(t.touch_shown(TRACKER_AUTO, now), Some(0.0));
        assert_eq!(t.touch_shown(TRACKER_OFF, now), None, "Off: a quest change does not show it");
        let fading = t.touch_shown(TRACKER_AUTO, now + SHOW_FOR + TOUCH_FADE / 2).expect("fading");
        assert!(fading > 0.3 && fading < 0.7);
        assert_eq!(t.touch_shown(TRACKER_AUTO, now + SHOW_FOR + TOUCH_FADE), None, "gone");
        // the wheel's Quest slice
        t.show();
        let now = Instant::now();
        assert_eq!(t.touch_shown(TRACKER_AUTO, now), Some(0.0));
        assert_eq!(t.touch_shown(TRACKER_OFF, now), Some(0.0));
        assert_eq!(t.touch_shown(TRACKER_OFF, now + PEEK_FOR + TOUCH_FADE), None);
    }

    #[test]
    fn the_tracked_step_makes_the_world_maps_quest_pin() {
        let view = QuestTracker { title: "Contract with Emily".into(), step: "Talk to Emily".into(), who: None, ..Default::default() };
        let goal = QuestGoal { place: Place::new("PRT_FILD05.gat", 290, 224), who: Some("Emily".into()) };
        assert_eq!(quest_pin(&view, &goal), ("prt_fild05".to_string(), 290, 224, "Contract with Emily: Talk to Emily".to_string()));
        // a summary step with the NPC apart: both
        let view = QuestTracker { title: "Dien's High Class Tea".into(), step: "Bring the tea leaves".into(), who: Some("Dien".into()), ..Default::default() };
        let goal = QuestGoal { place: Place::new("payon", 100, 120), who: Some("Dien".into()) };
        assert_eq!(quest_pin(&view, &goal).3, "Dien's High Class Tea: Bring the tea leaves · Dien");
    }
}

/// mD: where the tracked quest's next step is
#[derive(Debug, Clone)]
pub(crate) struct QuestGoal {
    pub place: nostalre_game::navigation::route::Place,
    /// The NPC or monster there
    pub who: Option<String>,
}
