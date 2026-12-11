//! sv: the storage's batch moves (nostalre_game::stash plans them): the Stash, Take all and Restock send rAthena's
//! ordinary storage packets one at a time. The next goes once the server has answered the last (the storage's
//! "added" for a deposit, "removed" for a take) or, failing that, after `ANSWER_WAIT`; never sooner than `GAP` after
//! it. Each move is checked again just before it goes (the stack still there, still that item, the count as it now
//! stands; a take still under the weight line), so a batch cannot desync the client: what changed is skipped. The
//! storage closing ends the batch. One toast at the end ("Stashed 37 items") instead of one a move.
//!
//! The rules and marks are the character's, kept in config.json `stash_prefs` by character id.
use crate::App;
use nostalre_game::event::{GameEvent, StashMove};
use nostalre_game::stash::{self, Mark, StashPrefs};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The least time between two moves
const GAP: Duration = Duration::from_millis(90);
/// How long a move waits for the server's answer before the next goes anyway
const ANSWER_WAIT: Duration = Duration::from_millis(700);
/// A guild's storage opens within this long of being asked for
const GUILD_ASK: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(crate) struct StashQueue {
    moves: VecDeque<StashMove>,
    label: &'static str,
    /// The move sent and when; `answered` once the server's answer came
    sent: Option<(StashMove, Instant)>,
    answered: bool,
    last_sent: Option<Instant>,
    /// The batch so far: moves sent, items moved, moves skipped or unanswered
    done: u32,
    items: i64,
    skipped: u32,
    /// When the guild's storage was asked for
    pub(crate) guild_asked: Option<Instant>,
}

impl StashQueue {
    pub(crate) fn busy(&self) -> bool {
        !self.moves.is_empty() || self.sent.is_some()
    }

    fn start(&mut self, moves: Vec<StashMove>, label: &'static str) {
        self.moves.extend(moves);
        self.label = label;
    }

    /// The server's answer to a move: a deposit's "added", a take's "removed"
    fn answer(&mut self, withdraw: bool) {
        if self.sent.is_some_and(|(m, _)| m.withdraw == withdraw) {
            self.answered = true;
        }
    }
}

impl App {
    fn stash_char_key(&self) -> Option<String> {
        // rs: the server too on a remote one (character ids repeat from server to server)
        self.game.session.selected_character.as_ref().map(|c| self.char_key(c.gid))
    }

    /// The character's rules and marks from config.json (on entering the map)
    pub(crate) fn load_stash_prefs(&mut self) {
        let prefs = self.stash_char_key().and_then(|k| self.config.stash_prefs.get(&k).cloned()).unwrap_or_default();
        self.game.character.stash = prefs;
    }

    /// nm: the character's New marks from config.json (on entering the map)
    pub(crate) fn load_new_items(&mut self) {
        let keys = self.stash_char_key().and_then(|k| self.config.new_items.get(&k).cloned()).unwrap_or_default();
        self.game.character.bag.new_items = nostalre_game::new_items::NewItems::from_keys(keys);
    }

    /// nm: the character's New marks into config.json
    pub(crate) fn keep_new_items(&mut self) {
        if let Some(k) = self.stash_char_key() {
            let keys = self.game.character.bag.new_items.keys();
            if keys.is_empty() {
                if self.config.new_items.remove(&k).is_none() {
                    return;
                }
            } else {
                if self.config.new_items.get(&k) == Some(&keys) {
                    return;
                }
                self.config.new_items.insert(k, keys);
            }
            self.save_config_soon();
        }
    }

    /// nm: Items was left: the new items it showed are seen
    pub(crate) fn new_items_seen(&mut self, keys: Vec<String>) {
        let bag = &mut self.game.character.bag.new_items;
        let changed = bag.clear_keys(&keys) | bag.prune(self.game.character.inventory.all_items());
        if changed {
            tracing::info!("new items: {} seen, {} left", keys.len(), self.game.character.bag.new_items.keys().len());
        }
        self.keep_new_items();
    }

    fn keep_stash_prefs(&mut self) {
        if let Some(k) = self.stash_char_key() {
            if self.game.character.stash == StashPrefs::default() {
                self.config.stash_prefs.remove(&k);
            } else {
                self.config.stash_prefs.insert(k, self.game.character.stash.clone());
            }
            self.save_config_soon();
        }
    }

    pub(crate) fn handle_stash_event(&mut self, event: GameEvent) {
        match event {
            GameEvent::StashMoves { moves, label } => {
                if !self.game.character.storage.is_open() || moves.is_empty() {
                    return;
                }
                tracing::info!("stash: {label}: {} move(s) queued", moves.len());
                self.stash_queue.start(moves, label);
            }
            GameEvent::StashRequest => self.stash_confirm(),
            GameEvent::StashMarkCycled { item_id } => {
                let c = &mut self.game.character;
                let restockable = c
                    .inventory
                    .all_items()
                    .iter()
                    .chain(c.storage.all_items())
                    .find(|i| i.item_id == item_id)
                    .is_some_and(restockable);
                let in_bag: i32 = c.inventory.all_items().iter().filter(|i| i.item_id == item_id && !i.is_equipped()).map(|i| i32::from(i.count)).sum();
                let mark = c.stash.cycle(item_id, restockable, in_bag);
                tracing::info!("stash: item {item_id} {}", mark.label());
                self.keep_stash_prefs();
            }
            GameEvent::StashRulesChanged { rules } => {
                self.game.character.stash.rules = rules;
                tracing::info!("stash: rules {rules:?}");
                self.keep_stash_prefs();
            }
            _ => {}
        }
    }

    /// The Stash's plan for the bag as it is
    fn stash_plan(&self) -> stash::Plan {
        let c = &self.game.character;
        let guild = c.storage.guild;
        stash::plan(
            c.inventory.all_items(),
            c.storage.all_items(),
            c.storage.free(),
            &c.stash,
            &stash::Keep::of(c),
            |i| stash::db_facts(i, guild),
        )
    }

    /// kRO's storage window and `/stash`: the plan as a confirm that lists it
    fn stash_confirm(&mut self) {
        if !self.game.character.storage.is_open() {
            self.windows.chat_window.add_system("Open your storage first (a Kafra).".to_string());
            return;
        }
        let plan = self.stash_plan();
        if plan.lines.is_empty() {
            let note = if plan.no_room > 0 { "The storage is full." } else { "Nothing in your bag matches the stash rules." };
            self.windows.chat_window.add_system(note.to_string());
            return;
        }
        let names: Vec<String> = plan
            .lines
            .iter()
            .take(6)
            .map(|l| {
                let name = self.item_name_for(l.item_id, true);
                if l.count > 1 { format!("{name} × {}", l.count) } else { name }
            })
            .collect();
        let more = plan.lines.len().saturating_sub(6);
        let question = format!(
            "Stash {} item{}?\n{}{}",
            plan.items(),
            if plan.items() == 1 { "" } else { "s" },
            names.join(", "),
            if more > 0 { format!(" and {more} more") } else { String::new() }
        );
        let moves = deposits(&plan.lines);
        self.game.arm_confirm(&mut self.windows, &question, move |ok| ok.then_some(GameEvent::StashMoves { moves, label: "Stashed" }));
    }

    /// The storage opened: the items marked "restock" topped up in the bag
    pub(crate) fn stash_storage_opened(&mut self) {
        let asked = self.stash_queue.guild_asked.take();
        self.game.character.storage.guild = asked.is_some_and(|t| t.elapsed() < GUILD_ASK);
        let c = &self.game.character;
        if c.stash.restock.is_empty() {
            return;
        }
        let line = i64::from(if c.inventory.overweight_percent > 0 { c.inventory.overweight_percent } else { 50 });
        let room = stash::Room::of_bag(&c.inventory, line);
        let plan = stash::restock(&c.stash, c.inventory.all_items(), c.storage.all_items(), room, stash::unit_weight);
        tracing::info!("stash: restock {} line(s), {} left", plan.lines.len(), plan.left);
        if !plan.lines.is_empty() {
            let moves = plan.lines.iter().map(|l| StashMove { withdraw: true, cart: false, index: l.index, item_id: l.item_id, count: l.count }).collect();
            self.stash_queue.start(moves, "Restocked");
        }
    }

    pub(crate) fn stash_storage_answer(&mut self, withdraw: bool) {
        self.stash_queue.answer(withdraw);
    }

    /// While a batch runs, the per-move toasts wait for its own
    pub(crate) fn stash_batch_running(&self) -> bool {
        self.stash_queue.busy()
    }

    /// Each frame: the next move, once the last was answered (or waited for long enough)
    pub(crate) fn pump_stash_queue(&mut self) {
        let q = &mut self.stash_queue;
        if !q.busy() && q.done == 0 && q.skipped == 0 {
            return;
        }
        let now = Instant::now();
        if !self.game.character.storage.is_open() {
            if q.busy() {
                tracing::info!("stash: {}: the storage closed, {} move(s) dropped", q.label, q.moves.len() + usize::from(q.sent.is_some()));
            }
            q.moves.clear();
            q.sent = None;
        }
        if let Some((m, at)) = q.sent {
            if q.answered {
                q.sent = None;
            } else if now.duration_since(at) >= ANSWER_WAIT {
                tracing::info!("stash: no answer to {m:?}");
                q.skipped += 1;
                q.sent = None;
            } else {
                return;
            }
        }
        if q.last_sent.is_some_and(|t| now.duration_since(t) < GAP) {
            return;
        }
        while let Some(m) = self.stash_queue.moves.pop_front() {
            match self.stash_checked(m) {
                Some(m) => {
                    let event = match (m.withdraw, m.cart) {
                        (false, false) => GameEvent::RequestMoveItemBodyToStore { index: m.index, count: m.count },
                        (false, true) => GameEvent::RequestMoveItemCartToStore { index: m.index, count: m.count },
                        (true, false) => GameEvent::RequestMoveItemStoreToBody { index: m.index, count: m.count },
                        (true, true) => GameEvent::RequestMoveItemStoreToCart { index: m.index, count: m.count },
                    };
                    tracing::info!("stash: {} move {} item {} x{} (index {})", self.stash_queue.label, if m.withdraw { "out" } else { "in" }, m.item_id, m.count, m.index);
                    self.pending_events.push(event);
                    let q = &mut self.stash_queue;
                    q.sent = Some((m, now));
                    q.answered = false;
                    q.last_sent = Some(now);
                    q.done += 1;
                    q.items += i64::from(m.count);
                    return;
                }
                None => self.stash_queue.skipped += 1,
            }
        }
        // the batch is over
        let q = std::mem::take(&mut self.stash_queue.done);
        let items = std::mem::take(&mut self.stash_queue.items);
        let skipped = std::mem::take(&mut self.stash_queue.skipped);
        let label = self.stash_queue.label;
        tracing::info!("stash: {label}: done, {q} move(s), {items} item(s), {skipped} skipped");
        if q > 0 {
            let detail = format!("{items} item{} ({q} stack{}){}", if items == 1 { "" } else { "s" }, if q == 1 { "" } else { "s" }, if skipped > 0 { format!(", {skipped} skipped") } else { String::new() });
            self.windows.hud.toasts.note(label, &detail);
        }
    }

    /// `m` as it can go now: its stack still there and still that item, no more than it holds, a take still under
    /// the weight line and within the bag's kinds
    fn stash_checked(&self, mut m: StashMove) -> Option<StashMove> {
        let c = &self.game.character;
        let source = match (m.withdraw, m.cart) {
            (false, false) => c.inventory.get_item(m.index),
            (false, true) => c.cart.get_item(m.index),
            (true, _) => c.storage.get_item(m.index),
        }?;
        if source.item_id != m.item_id || source.count <= 0 || (!m.withdraw && source.is_equipped()) {
            return None;
        }
        m.count = m.count.min(source.count);
        if m.withdraw && !m.cart {
            let room = stash::Room::of_bag(&c.inventory, stash::MAJOR_OVERWEIGHT_PERCENT);
            let plan = stash::take(&[(source, i64::from(m.count))], c.inventory.all_items(), room, stash::unit_weight);
            m.count = plan.lines.first()?.count;
        }
        (m.count > 0).then_some(m)
    }

    /// `/stash`: the plan (at a storage); `/stash always|never|restock|rules <item>` marks; `/stash rules` lists
    /// them, `/stash <rule> on|off` sets one
    pub(crate) fn stash_command(&mut self, arg: &str) {
        let arg = arg.trim();
        let (word, rest) = arg.split_once(' ').map_or((arg, ""), |(a, b)| (a, b.trim()));
        let say = |app: &mut App, l: String| {
            tracing::info!("stash: {l}");
            app.windows.chat_window.add_system(l);
        };
        match word {
            "" => self.stash_confirm(),
            "rules" if rest.is_empty() => {
                let r = self.game.character.stash.rules;
                let list: Vec<String> = stash::REASONS.iter().map(|x| format!("{} {}", x.label(), if x.on(&r) { "on" } else { "off" })).collect();
                say(self, format!("Stash rules: {}.", list.join(", ")));
            }
            "cards" | "gems" | "rare" | "stored" | "gear" | "marked" => {
                let reason = match word {
                    "cards" => stash::Reason::Card,
                    "gems" => stash::Reason::Gem,
                    "rare" => stash::Reason::Rare,
                    "stored" => stash::Reason::KeptHere,
                    "gear" => stash::Reason::SpareGear,
                    _ => stash::Reason::Always,
                };
                let mut rules = self.game.character.stash.rules;
                let want = match rest {
                    "on" => true,
                    "off" => false,
                    _ => !reason.on(&rules),
                };
                if reason.on(&rules) != want {
                    reason.toggle(&mut rules);
                }
                self.pending_events.push(GameEvent::StashRulesChanged { rules });
                say(self, format!("Stash rule \"{}\" {}.", reason.label(), if want { "on" } else { "off" }));
            }
            "always" | "never" | "restock" | "rules" => {
                let db = nostalre_game::item_db::ItemDb::get();
                let (name, count) = match rest.rsplit_once(' ') {
                    Some((n, c)) if word == "restock" && c.parse::<u16>().is_ok() => (n, c.parse::<u16>().ok()),
                    _ => (rest, None),
                };
                let id = name.parse::<u32>().ok().or_else(|| db.and_then(|d| d.find_name(name)).map(|e| e.id));
                let Some(id) = id else {
                    say(self, format!("No item called \"{name}\"."));
                    return;
                };
                let mark = match word {
                    "always" => Mark::Always,
                    "never" => Mark::Never,
                    "restock" => Mark::Restock(count.unwrap_or(10)),
                    _ => Mark::Rules,
                };
                self.game.character.stash.set_mark(id, mark);
                self.keep_stash_prefs();
                let item = self.item_name_for(id, true);
                say(self, format!("{item}: {}.", mark.label()));
            }
            _ => say(self, "/stash, /stash rules, /stash cards|gems|rare|stored|gear|marked on|off, /stash always|never|restock [n]|rules <item>".to_string()),
        }
    }
}

/// What the bag's stacks of a plan become: deposits from the bag
pub(crate) fn deposits(lines: &[stash::Line]) -> Vec<StashMove> {
    lines.iter().map(|l| StashMove { withdraw: false, cart: false, index: l.index, item_id: l.item_id, count: l.count }).collect()
}

/// What a restock may keep topped up: what the bag uses up (usables and ammunition)
pub(crate) fn restockable(item: &nostalre_game::item::Item) -> bool {
    item.tab() == nostalre_game::item::InventoryTab::Usable || item.is_ammunition()
}
