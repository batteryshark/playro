//! mJ: Settings › Comfort in the client: the text size (the font atlas re-rasterized), the colour-blind palette and
//! screen filter, the controller's button map, LT and L3 as toggles, and chill auto-attack.
use std::time::{Duration, Instant};

use crate::App;
use crate::input::gamepad::Button;
use nostalre_game::comfort::{ComfortSettings, HoldAction};
use nostalre_game::entity::{EntityState, EntityType};

/// Chill auto-attack: the next monster of the kind must be this near the player (cells)
const CHILL_REACH: i32 = 5;
/// ... and this near where the chain began: it never wanders across the map
const CHILL_LEASH: i32 = 8;
/// A beat after a kill before the next swing (the loot drops, the corpse fades)
const CHILL_PAUSE: Duration = Duration::from_millis(400);
/// LT let go within this is a tap (Toggle latches its set)
const LT_TAP: Duration = nostalre_game::pad_layout::HOLD;
/// The quest tracker's latched peek: shown until the next long press
const PEEK_LATCHED: Duration = Duration::from_secs(24 * 3600);
/// The controller buttons the map covers (bits 0..9 of the snapshot, `PAD_BUTTON_LABELS`' order)
const MAPPED: u32 = 0x3ff;

/// Chill auto-attack's chain: the kind (monster job) being fought, where it began, the monster now, and when it went
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChillChain {
    pub job: u16,
    pub anchor: (u16, u16),
    pub target: u32,
    pub gone_at: Option<Instant>,
}

fn cells(a: (u16, u16), b: (u16, u16)) -> i32 {
    (i32::from(a.0) - i32::from(b.0)).abs().max((i32::from(a.1) - i32::from(b.1)).abs())
}

/// The nearest of `candidates` (id, job, cell) of `job` within reach of the player and the leash of the anchor
pub(crate) fn chill_next(chain: &ChillChain, player: (u16, u16), candidates: impl Iterator<Item = (u32, u16, (u16, u16))>) -> Option<u32> {
    candidates
        .filter(|&(id, job, cell)| {
            id != chain.target && job == chain.job && cells(player, cell) <= CHILL_REACH && cells(chain.anchor, cell) <= CHILL_LEASH
        })
        .min_by_key(|&(id, _, cell)| (cells(player, cell), id))
        .map(|(id, _, _)| id)
}

impl App {
    /// Settings › Comfort changed: kept, and each part applied
    pub(crate) fn apply_comfort(&mut self, comfort: ComfortSettings) {
        let old = std::mem::replace(&mut self.config.comfort, comfort);
        if old.text_size != comfort.text_size {
            let px = self.config.font_px_height();
            if let Some(renderer) = &mut self.renderer {
                renderer.set_font_px_height(px);
            }
            tracing::info!("comfort: text size {} ({px} px)", nostalre_game::comfort::TEXT_SIZE_LABELS[comfort.text_size.min(3) as usize]);
        }
        if old.palette != comfort.palette {
            nostalre_ui_component::palette::set(comfort.palette);
            tracing::info!("comfort: palette {}", nostalre_game::comfort::PALETTE_LABELS[comfort.palette.min(3) as usize]);
        }
        if old.filter_mode() != comfort.filter_mode() {
            if let Some(renderer) = &mut self.renderer {
                renderer.screen_distortion.set_filter(comfort.filter_mode());
            }
            tracing::info!("comfort: screen filter {}", comfort.filter_mode());
        }
        if old.pad_map != comfort.pad_map {
            tracing::info!("comfort: controller map {:?}", comfort.pad_map());
        }
        if old.toggles != comfort.toggles {
            tracing::info!(
                "comfort: LT {}, L3 peek {}",
                if comfort.toggles(HoldAction::HotbarSet) { "toggle" } else { "hold" },
                if comfort.toggles(HoldAction::QuestPeek) { "toggle" } else { "hold" }
            );
            if !comfort.toggles(HoldAction::HotbarSet) {
                self.gamepad.console.lt_latched = false;
            }
        }
        if old.chill_attack != comfort.chill_attack {
            tracing::info!("comfort: chill auto-attack {}", if comfort.chill_attack { "on" } else { "off" });
            if !comfort.chill_attack {
                self.game.combat.chill = None;
            }
        }
        if old.reduce_motion != comfort.reduce_motion {
            tracing::info!("comfort: reduce motion {}", if comfort.reduce_motion { "on" } else { "off" });
        }
        if old.coordinates != comfort.coordinates {
            nostalre_game::comfort::set_show_coordinates(comfort.coordinates);
            tracing::info!("comfort: coordinates {}", if comfort.coordinates { "shown" } else { "hidden" });
        }
        if old.map_fog != comfort.map_fog {
            tracing::info!("comfort: map fog {}", if comfort.map_fog { "on" } else { "off" });
        }
        self.save_config_soon();
    }

    // --- the controller

    /// The snapshot's buttons through the map; a press while the map waits for a button is the map's
    pub(crate) fn remap_pad_buttons(&mut self, buttons: u32) -> u32 {
        let raw = buttons & MAPPED;
        let fresh = raw & !self.gamepad.console.raw_buttons;
        self.gamepad.console.raw_buttons = raw;
        self.gamepad.console.pad_swallow &= raw;
        if self.windows.menu.is_capturing_pad() {
            if fresh != 0 {
                let physical = fresh.trailing_zeros() as u8;
                tracing::info!("comfort: pad button {} pressed for the map", nostalre_game::comfort::PAD_BUTTON_LABELS[physical as usize]);
                if let Some(nostalre_game::event::GameEvent::ComfortChanged(c)) = self.windows.menu.capture_pad(physical) {
                    self.apply_comfort(c);
                }
            }
            self.gamepad.console.pad_swallow |= raw;
        }
        let kept = raw & !self.gamepad.console.pad_swallow;
        (buttons & !MAPPED) | u32::from(self.config.comfort.remap_bits(kept as u16))
    }

    /// Each frame: LT let go soon after it went down, with nothing done while it was held, latches or frees set 2
    pub(crate) fn lt_toggle_frame(&mut self) {
        let held = self.gamepad.held(Button::L2);
        let c = &mut self.gamepad.console;
        match (held, c.lt_down) {
            (true, None) => {
                c.lt_down = Some(Instant::now());
                c.lt_used = false;
            }
            (true, Some(_)) => {
                let (x, y) = self.gamepad.right_stick();
                if x * x + y * y > 0.09 {
                    self.gamepad.console.lt_used = true;
                }
            }
            (false, Some(since)) => {
                c.lt_down = None;
                let tap = !c.lt_used && since.elapsed() < LT_TAP;
                if tap && self.config.comfort.toggles(HoldAction::HotbarSet) && !self.windows.menu.is_open() {
                    let c = &mut self.gamepad.console;
                    c.lt_latched = !c.lt_latched;
                    tracing::info!("pad: LT tap: hotbar set 2 {}", if c.lt_latched { "latched" } else { "let go" });
                }
            }
            (false, None) => {}
        }
    }

    /// L3's long press: the quest tracker peeks; as a toggle it stays until the next long press
    pub(crate) fn quest_peek_press(&mut self) {
        if !self.config.comfort.toggles(HoldAction::QuestPeek) {
            self.peek_quest_tracker();
            return;
        }
        let latched = self.quest_track.peek_until.is_some_and(|t| t > Instant::now() + Duration::from_secs(3600));
        if latched {
            self.quest_track.peek_until = None;
            tracing::info!("quest: tracker peek let go (L3, toggle)");
        } else {
            self.peek_quest_tracker();
            self.quest_track.peek_until = Some(Instant::now() + PEEK_LATCHED);
            tracing::info!("quest: tracker peek latched (L3, toggle)");
        }
    }

    // --- chill auto-attack

    /// An attack was started on `target`: with chill auto-attack on, a monster starts (or moves) the chain
    pub(crate) fn chill_attack_started(&mut self, target: u32) {
        if !self.config.comfort.chill_attack {
            return;
        }
        let Some(e) = self.game.world.entities.get(target).filter(|e| e.entity_type == EntityType::Monster && !e.is_pet && !e.server_npc) else {
            self.game.combat.chill = None;
            return;
        };
        let job = e.job;
        if let Some(chain) = &mut self.game.combat.chill
            && chain.job == job
            && chain.target == target
        {
            return;
        }
        let Some(anchor) = self.game.world.entities.player().map(|p| p.movement.cell_position()) else {
            return;
        };
        self.game.combat.chill = Some(ChillChain { job, anchor, target, gone_at: None });
        tracing::info!("chill: attacking {target} (job {job}): the nearest of its kind next");
    }

    /// Any movement input ends the chain
    pub(crate) fn chill_stop(&mut self, why: &str) {
        if self.game.combat.chill.take().is_some() {
            tracing::info!("chill: stopped ({why})");
        }
    }

    /// Each frame: the target down (and a beat gone), the nearest monster of its kind close by is attacked with an
    /// ordinary attack request; none near, the chain ends
    pub(crate) fn chill_frame(&mut self) {
        let Some(mut chain) = self.game.combat.chill else {
            return;
        };
        if !self.config.comfort.chill_attack {
            self.game.combat.chill = None;
            return;
        }
        if self.game.combat.attack_target_id.is_some() {
            return;
        }
        let Some(player) = self.game.world.entities.player() else {
            return;
        };
        if matches!(player.state(), EntityState::Dead | EntityState::Sitting) {
            self.chill_stop("the player sat or fell");
            return;
        }
        let player_cell = player.movement.cell_position();
        let target_alive = self
            .game
            .world
            .entities
            .get(chain.target)
            .is_some_and(|e| e.state() != EntityState::Dead && !e.is_fading());
        if target_alive {
            // the attack stopped on a living target (a skill, a give-up): the chain is the player's to restart
            self.chill_stop("the attack stopped");
            return;
        }
        let Some(gone) = chain.gone_at else {
            chain.gone_at = Some(Instant::now());
            self.game.combat.chill = Some(chain);
            return;
        };
        if gone.elapsed() < CHILL_PAUSE || self.game.casting_blocks_action() {
            return;
        }
        let candidates = self
            .game
            .world
            .entities
            .iter()
            .filter(|e| e.entity_type == EntityType::Monster && !e.is_pet && !e.server_npc && e.is_alive() && !e.is_fading())
            .map(|e| (e.id, e.job, e.movement.cell_position()));
        match chill_next(&chain, player_cell, candidates) {
            Some(next) => {
                tracing::info!("chill: next {next} (job {})", chain.job);
                chain.target = next;
                chain.gone_at = None;
                self.game.combat.chill = Some(chain);
                self.initiate_attack(next);
            }
            None => {
                let nearest = self
                    .game
                    .world
                    .entities
                    .iter()
                    .filter(|e| e.entity_type == EntityType::Monster && !e.server_npc && e.job == chain.job && e.is_alive() && e.id != chain.target)
                    .map(|e| cells(player_cell, e.movement.cell_position()))
                    .min();
                tracing::info!("chill: the nearest other of its kind is {nearest:?} cells away (reach {CHILL_REACH})");
                self.chill_stop("none of its kind near")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain() -> ChillChain {
        ChillChain { job: 1002, anchor: (100, 100), target: 1, gone_at: None }
    }

    #[test]
    fn the_nearest_of_the_same_kind_in_reach_is_next() {
        let near = [(2, 1002, (103, 100)), (3, 1002, (101, 101)), (4, 1113, (100, 101))];
        assert_eq!(chill_next(&chain(), (100, 100), near.into_iter()), Some(3), "the Poring next door, not the Drops");
    }

    #[test]
    fn it_never_chases_out_of_reach_or_off_its_leash() {
        // six cells away: out of reach
        assert_eq!(chill_next(&chain(), (100, 100), [(2, 1002, (106, 100))].into_iter()), None);
        // the player has drifted 5 east: a Poring 4 further is in reach but 9 from where the chain began
        assert_eq!(chill_next(&chain(), (105, 100), [(2, 1002, (109, 100))].into_iter()), None);
        // the dead target itself is never picked again
        assert_eq!(chill_next(&chain(), (100, 100), [(1, 1002, (100, 101))].into_iter()), None);
    }
}
