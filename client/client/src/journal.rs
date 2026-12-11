//! mF (Goals): the Journal's side of the client: the news the server sends (achievements, journal.txt's `PRJ|`
//! lines) into the window's [`Journal`](nostalre_game::journal::Journal), an achievement's toast, and once a frame
//! what only the client sees told to journal.txt with a whisper to `NPC:PRS_Journal` (the sync at login, maps entered,
//! monsters seen, cells walked, cards owned, card sets complete). sr: only on a server whose handshake says it has the
//! journal; before d57h this was an `@journal` chat line, which a stock server sends to public chat. Also the Bestiary's sprite: the picked monster
//! loaded under a key of its own and fitted into the pane (a silhouette until met).
use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_game::entity::EntityType;
use nostalre_game::item::ItemType;
use nostalre_game::journal::JournalEvent;
use nostalre_game::journal::achievements::AchievementDb;
use nostalre_game::world_atlas::{Explored, MapKind};
use std::collections::HashSet;
use nostalre_renderer::UiDrawCall;

/// Reserved sprite key for the Bestiary's monster
pub(crate) const JOURNAL_PREVIEW_GID: u32 = u32::MAX - 2;
/// Cells walked before they are told (and at each map change)
const WALK_REPORT: u64 = 50;
/// Frames between looks at the monsters around and the cards owned
const LOOK_EVERY: u32 = 30;

impl App {
    pub(crate) fn journal_event(&mut self, event: JournalEvent) {
        let was = self.windows.journal_window.journal.synced;
        let titles = matches!(event, JournalEvent::AchievementList { .. });
        self.windows.journal_window.journal.apply(event);
        // sx: a title's claim comes back as the whole list
        if titles && self.stock_titles_filled {
            self.refresh_titles();
        }
        let j = &self.windows.journal_window.journal;
        if !was && j.synced {
            tracing::info!("journal: synced ({} kills, {} kinds met, {} maps, {} cards, save point {:?})", j.stats.kills, j.bestiary.len(), j.maps.len(), j.cards.len(), j.save_point);
        }
    }

    /// The toasts of the achievements done, once their names are read (the database loads on a thread)
    fn journal_toasts(&mut self) {
        if self.windows.journal_window.journal.newly_done.is_empty() {
            return;
        }
        let Some(db) = AchievementDb::get() else { return };
        // sx: the classic ones too, those with a reward to claim (the rest are quiet, as before)
        let Some(stock) = nostalre_game::journal::stock::StockDb::get() else { return };
        for id in self.windows.journal_window.journal.take_newly_done() {
            // fm: the treasure chest just tapped (it vanished for you): say what it was, a little longer
            if id < nostalre_game::journal::FIRST_PLAYRO_ACHIEVEMENT && self.treasure_just_tapped() {
                let def = stock.get_def(id);
                let name = def.map(|a| a.name.clone()).unwrap_or_else(|| format!("#{id}"));
                let ((title, detail), reward) =
                    nostalre_game::field_object::treasure_toast(&name, def.is_some_and(|a| a.has_reward()));
                tracing::info!("journal: treasure chest: classic achievement {id} done: {name}");
                self.windows.hud.toasts.treasure(&title, &detail);
                if let Some((title, detail)) = reward {
                    self.windows.hud.toasts.treasure(&title, &detail);
                }
                continue;
            }
            if id >= nostalre_game::journal::FIRST_PLAYRO_ACHIEVEMENT {
                let name = db.get_def(id).map(|a| a.name.clone()).unwrap_or_else(|| format!("#{id}"));
                tracing::info!("journal: achievement {id} done: {name}");
                self.windows.hud.toasts.achievement(&name);
            } else if let Some(a) = stock.get_def(id).filter(|a| a.has_reward()) {
                tracing::info!("journal: classic achievement {id} done: {} (reward to claim)", a.name);
                self.windows.hud.toasts.achievement(&format!("{} · claim in the Journal", a.name));
            }
        }
    }

    /// sr: `<args>` whispered to journal.txt (`NPC:PRS_Journal`, its OnWhisperGlobal: the words its `@journal`
    /// command takes). Never on a server without the journal: nothing to send, and nothing in anyone's chat
    pub(crate) fn journal_send(&mut self, args: &str) {
        if !self.server_caps.has("journal") {
            tracing::debug!("journal: {args} not sent (the server has no journal: {})", self.server_caps.summary());
            return;
        }
        if args == "sync" || args == "save" {
            tracing::info!("journal: {args} whispered to {}", nostalre_game::server_caps::JOURNAL_NPC);
        } else {
            tracing::debug!("journal: {} {args}", nostalre_game::server_caps::JOURNAL_NPC);
        }
        self.whisper_quietly(nostalre_game::server_caps::JOURNAL_NPC, args);
    }

    /// jx: "Where it drops" from an item (Items, the item sheet, the storage, an NPC's item link): the Journal's
    /// Items page on it; the item sheet and the menu step aside so it shows
    pub(crate) fn drop_lookup(&mut self, item_id: u32) {
        tracing::info!("journal: where does {item_id} drop ({})", self.item_name(item_id));
        // sb: never under the NPC shop (a modal window): the Journal opened dead beneath it, each blocking the other
        // (the playtest soft-lock). The item sheet no longer offers Drops there; this is the guard for any other way in
        if self.windows.npc_shop.shop.is_open() {
            tracing::info!("journal: drop lookup refused: the shop is open");
            return;
        }
        self.windows.item_info_window.close();
        self.windows.item_info_window.close_card();
        if self.windows.menu.is_open() {
            self.windows.menu.close();
        }
        // an NPC's dialog (the Wing Smith's item link) is left as its ✕ leaves it: it draws over every window
        let d = &mut self.windows.npc_dialog.dialog;
        if d.is_open() {
            let npc_id = d.npc_id;
            if d.close_button {
                d.close();
                self.pending_events.push(nostalre_game::event::GameEvent::RequestNpcClose { npc_id });
            } else if d.leave() {
                self.pending_events.push(nostalre_game::event::GameEvent::RequestNpcNext { npc_id });
            }
            tracing::info!("journal: the NPC's dialog left for the lookup");
        }
        self.windows.journal_window.look_up(item_id);
    }

    /// jx: the Journal's Route here on a spawn map: a walk to the map (its usual cell), as the world map's
    pub(crate) fn journal_route(&mut self, map: &str) {
        let map = nostalre_game::map_key(map);
        let Some((x, y)) = nostalre_game::navigation::world::World::shipped().default_cell(&map) else {
            tracing::info!("journal: route here to {map}: no cell known");
            self.windows.chat_window.add_system(format!("No way known to {map}."));
            return;
        };
        let label = nostalre_ui_component::hud::place_name(&self.game.data_table, &map).to_string();
        tracing::info!("journal: route here to {map} {x},{y} ({label})");
        self.travel_to(nostalre_game::navigation::route::Place::new(&map, x, y), label);
        self.windows.journal_window.close();
    }

    /// Once a frame: the Journal's textures, its sprite, and the reports
    pub(crate) fn journal_frame(&mut self) {
        let art = self.windows.journal_window.take_wanted_textures();
        if !art.is_empty() {
            self.preload_item_icons(art);
        }
        if self.game.session.app_state != AppState::InGame {
            return;
        }
        // jx: what the server does for the Items page and the drop lookup; its drop rules changed: ask again
        let w = &mut self.windows.journal_window;
        w.spoilers = self.config.journal_spoilers;
        w.drops_server = self.server_caps.on("drop-lookup");
        w.items_server = self.server_caps.on("journal-items");
        let rates: Vec<Option<i32>> =
            ["common", "heal", "use", "equip", "card", "mvp", "treasure", "drop_lookup"].iter().map(|k| self.server_caps.rule(k)).collect();
        if self.journal_rates.as_ref() != Some(&rates) {
            if self.journal_rates.as_ref().is_some_and(|r| r.iter().any(Option::is_some)) {
                tracing::info!("journal: the server's drop rates changed: asked again");
                self.windows.journal_window.forget_rates();
            }
            self.journal_rates = Some(rates);
        }
        let wanted = self.windows.journal_window.take_rate_requests();
        if !wanted.is_empty() && self.windows.journal_window.drops_server {
            for chunk in wanted.chunks(12) {
                let ids: Vec<String> = chunk.iter().map(u32::to_string).collect();
                self.journal_send(&format!("drops {}", ids.join(",")));
            }
        }
        self.journal_sprite();
        self.journal_toasts();
        self.talk_silence_check();
        self.stock_titles();
        let Some(owner) = self.game.session.selected_character.as_ref().map(|c| c.name.clone()) else {
            return;
        };
        let Some(map) = self.game.session.current_map.clone() else { return };
        let map = map.trim_end_matches(".gat").trim_end_matches(".rsw").to_string();
        let Some(cell) = self.game.world.entities.player().map(|p| p.movement.cell_position()) else {
            return;
        };
        let w = &mut self.windows.journal_window;
        // another character: its own counters
        if w.reports.owner.as_deref() != Some(owner.as_str()) {
            w.journal.reset_counters();
            w.reports.reset();
            w.reports.owner = Some(owner);
        }
        // sr: nothing until the server says what it has; a server without the journal gets nothing ever
        if !self.server_caps.has("journal") {
            return;
        }
        let w = &mut self.windows.journal_window;
        // the sync: once in the map, again after 15 s without an answer (three times at most)
        if !w.journal.synced {
            let due = match w.reports.sync_sent {
                None => true,
                Some((at, n)) => n < 3 && at.elapsed().as_secs() >= 15,
            };
            if due {
                let n = w.reports.sync_sent.map_or(1, |(_, n)| n + 1);
                w.reports.sync_sent = Some((std::time::Instant::now(), n));
                self.journal_send("sync");
            }
            return;
        }
        let mut out: Vec<String> = Vec::new();
        let atlas = nostalre_game::world_atlas::atlas();
        // fw: an old character's known maps, once (the sync said it was not seeded: journal.txt has added its save point
        // and the warper's unlocks; the client adds where the monsters it defeated live)
        if w.journal.fog_seeded == Some(false) && !w.reports.seed_sent {
            let defeated: HashSet<u32> = w.journal.bestiary.iter().filter(|(_, n)| **n > 0).map(|(id, _)| *id).collect();
            let known: HashSet<String> = w.journal.explored_maps().map(nostalre_game::map_key).collect();
            let maps = nostalre_game::world_atlas::fog::seed_maps(atlas, &defeated, &known);
            tracing::info!(
                "journal: fog seed: {} maps from {} kinds defeated ({} known): {}",
                maps.len(),
                defeated.len(),
                known.len(),
                maps.join(",")
            );
            out.extend(w.reports.seed(&maps, &w.journal));
        }
        // a map entered: the walk so far first, then the map
        let mut discovered = None;
        if w.reports.map.as_deref() != Some(map.as_str()) {
            out.extend(w.reports.walk(WALK_REPORT, true));
            if let Some(cmd) = w.reports.map(&map, &w.journal) {
                // fw: a place new to the world map (not a house): the toast
                // wm: an instance (1@tower, 2@nyd) is a run, not a place on the world map or the warper
                let place = matches!(atlas.kind(&map), MapKind::Town | MapKind::Field | MapKind::Dungeon) && !map.contains('@');
                if place && !Explored::new(atlas, w.journal.explored_maps()).has(atlas, &map) {
                    discovered = Some(map.clone());
                }
                out.push(cmd);
            }
            w.reports.map = Some(map.clone());
        }
        w.reports.step(&map, cell);
        out.extend(w.reports.walk(WALK_REPORT, false));
        w.reports.ticks += 1;
        if w.reports.ticks >= LOOK_EVERY {
            w.reports.ticks = 0;
            let mobs: Vec<u32> = self
                .game
                .world
                .entities
                .iter()
                .filter(|e| e.entity_type == EntityType::Monster && !e.server_npc && e.job > 1000)
                .map(|e| e.job as u32)
                .collect();
            let c = &self.game.character;
            let mut cards: Vec<u32> = Vec::new();
            for item in c.inventory.all_items().iter().chain(c.cart.all_items()) {
                if item.item_type == ItemType::Card && item.count > 0 {
                    cards.push(item.item_id);
                }
                cards.extend(item.slot.iter().copied().filter(|&s| is_card(s)));
            }
            // jx: every item held (the bag, the cart, the storage while open) for the Items page
            let mut items: Vec<u32> = c.inventory.all_items().iter().chain(c.cart.all_items()).filter(|i| i.count > 0).map(|i| i.item_id).collect();
            if c.storage.is_open() {
                let mut seen = std::collections::BTreeMap::new();
                let mut all = std::collections::BTreeMap::new();
                for item in c.storage.all_items() {
                    if item.count > 0 {
                        *all.entry(item.item_id).or_insert(0) += item.count as u32;
                        items.push(item.item_id);
                    }
                    if item.item_type == ItemType::Card && item.count > 0 {
                        *seen.entry(item.item_id).or_insert(0) += item.count as u32;
                        cards.push(item.item_id);
                    }
                }
                w.journal.storage_cards = seen;
                w.journal.storage_items = all;
            }
            out.extend(w.reports.seen(mobs, &w.journal));
            out.extend(w.reports.cards(cards, &w.journal));
            if w.items_server {
                out.extend(w.reports.items(items, &w.journal));
            }
            if let Some(sets) = w.complete_sets() {
                out.extend(w.reports.sets(sets as u64, &w.journal));
            }
        }
        for args in out {
            self.journal_send(&args);
        }
        if let Some(map) = discovered {
            tracing::info!("journal: new area discovered: {map}");
            if self.config.comfort.map_fog {
                // wm (d57l): the warper's name too where kRO's is shared ("Hugel Field" is Hugel Field 2 and 6), so the
                // place can be found on the warper, which unlocks it with this visit (warper.txt, journal.txt)
                let display = self.game.data_table.map_name.as_ref().and_then(|t| t.display_name(&map));
                let warper = nostalre_game::navigation::world::World::shipped().warper_name(&map);
                let name = nostalre_game::navigation::world::place_title(display, warper.as_deref(), &map);
                // fx1 (rv1 F3): "New area · Prontera Culvert F1"
                self.windows.hud.toasts.area(&name);
            }
        }
    }

    /// The Bestiary's monster loaded under its own key while the pane shows it
    fn journal_sprite(&mut self) {
        let want = self.windows.journal_window.sprite().map(|s| s.mob);
        if want == self.windows.journal_window.sprite_loaded {
            return;
        }
        self.game.sprite_caches.sprites.remove(&JOURNAL_PREVIEW_GID);
        if let Some(job) = want {
            self.load_entity_sprite(JOURNAL_PREVIEW_GID, EntityType::Monster, job);
        }
        self.windows.journal_window.sprite_loaded = want;
    }
}

fn is_card(id: u32) -> bool {
    id > 0 && nostalre_game::item_db::ItemDb::get().and_then(|d| d.item(id)).is_some_and(|e| e.kind == "Card")
}

/// Scales and moves `calls` into the rect (x, y, w, h), feet at its bottom middle, at most twice the sprite's own
/// size; dark when `silhouette`
pub(crate) fn fit_into(calls: &mut [UiDrawCall], room: (f32, f32, f32, f32), silhouette: bool) {
    fit_into_max(calls, room, silhouette, 2.0);
}

/// fy2 (rv4 W5): [`fit_into`] up to `max` times the sprite's size (the paper doll's character fills its tall stage)
pub(crate) fn fit_into_max(calls: &mut [UiDrawCall], (x, y, w, h): (f32, f32, f32, f32), silhouette: bool, max: f32) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for c in calls.iter() {
        for v in c.vertices.iter() {
            x0 = x0.min(v.position[0]);
            y0 = y0.min(v.position[1]);
            x1 = x1.max(v.position[0]);
            y1 = y1.max(v.position[1]);
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let fit = (w / (x1 - x0)).min(h / (y1 - y0));
    // past twice, whole halves (the pixel art stays even)
    let s = if fit > 2.0 { ((fit * 2.0).floor() / 2.0).min(max) } else { fit.min(max) };
    let (cx, bottom) = ((x0 + x1) / 2.0, y1);
    let (tx, ty) = (x + w / 2.0, y + h - (h - (y1 - y0) * s) / 2.0);
    for c in calls.iter_mut() {
        for v in c.vertices.iter_mut() {
            v.position = [tx + (v.position[0] - cx) * s, ty + (v.position[1] - bottom) * s];
            if silhouette {
                v.color = [0.10, 0.12, 0.20, v.color[3] * 0.85];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_renderer::{UiTextureRef, UiVertex};

    fn quad(x0: f32, y0: f32, x1: f32, y1: f32) -> UiDrawCall {
        let v = |x, y| UiVertex { position: [x, y], tex_coord: [0.0, 0.0], color: [1.0, 1.0, 1.0, 1.0] };
        UiDrawCall {
            vertices: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)].into(),
            indices: vec![0, 1, 2].into(),
            texture: UiTextureRef::Inline(0),
        }
    }

    #[test]
    fn a_sprite_fits_its_slot_feet_down() {
        // a 40 × 80 sprite about the origin into a 100 × 100 slot: scaled 1.25, centred, feet at the middle bottom
        let mut calls = vec![quad(-20.0, -80.0, 20.0, 0.0)];
        fit_into(&mut calls, (10.0, 10.0, 100.0, 100.0), false);
        let p: Vec<[f32; 2]> = calls[0].vertices.iter().map(|v| v.position).collect();
        assert_eq!(p[0], [35.0, 10.0]);
        assert_eq!(p[2], [85.0, 110.0]);
        // a small one is at most doubled, and a silhouette goes dark
        let mut calls = vec![quad(-5.0, -10.0, 5.0, 0.0)];
        fit_into(&mut calls, (0.0, 0.0, 100.0, 100.0), true);
        let p: Vec<[f32; 2]> = calls[0].vertices.iter().map(|v| v.position).collect();
        assert_eq!((p[0], p[2]), ([40.0, 40.0], [60.0, 60.0]));
        assert!(calls[0].vertices[0].color[0] < 0.2);
    }
}
