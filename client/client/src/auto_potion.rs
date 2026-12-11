//! au (d57l): auto-potion (nostalre_game::auto_potion decides; this sends and says). Each frame in play, with HP
//! (or SP) under the threshold set in Settings › Gameplay › Auto-potion, the potion auto-potion picks (best
//! potion's choice, no Yggdrasil) is used with the ordinary RequestUseItem; a line "Auto · Red Potion" in the
//! pickup feed is the cue. The server's answer (the use's ack) frees the pool or, refused, rests it. Not while dead,
//! sitting, vending, or in an NPC's dialog, a shop, the storage or a trade. wz: and only in a fight: a live monster
//! within FIGHT_CELLS, or HP lost in the last HURT_SECS (poison after the fight); a town or the walk to the healer
//! drinks nothing (playtest: "auto potion still heals in town, so I just waste them").
//!
//! Quick toggle in play: hold a potion button (touch, landscape or the portrait deck) for its pool; a controller's
//! View + D-pad Down turns auto-potion off, or back on as it was (HP alone the first time).
use crate::App;
use nostalre_game::auto_potion::{self, AutoPotion, AutoPotionSettings, Step, Vitals};
use nostalre_game::best_potion::Pool;
use nostalre_game::entity::EntityState;
use nostalre_game::event::GameEvent;
use std::time::Instant;

/// The client's part: the decision's memory, the drink waiting for its ack, the clock
#[derive(Debug)]
pub(crate) struct AutoPotionState {
    decide: AutoPotion,
    /// The bag index used and its pool, until the server's ack
    sent: Option<(u16, Pool)>,
    epoch: Instant,
    /// The controller's toggle: what was on when it turned auto-potion off
    resume: Option<(bool, bool)>,
    /// wz: the HP last frame and when it last went down
    last_hp: u32,
    hurt_at: Option<Instant>,
}

/// wz: a live monster this near (cells) is a fight
const FIGHT_CELLS: i32 = 14;
/// wz: HP lost this recently (s) is a fight too
const HURT_SECS: f32 = 5.0;

/// wz: in a fight: a monster within FIGHT_CELLS, or HP lost within HURT_SECS
pub(crate) fn in_fight(monster_near: bool, hurt_ago: Option<f32>) -> bool {
    monster_near || hurt_ago.is_some_and(|s| s <= HURT_SECS)
}

impl Default for AutoPotionState {
    fn default() -> Self {
        Self { decide: AutoPotion::default(), sent: None, epoch: Instant::now(), resume: None, last_hp: 0, hurt_at: None }
    }
}

fn what(pool: Pool) -> &'static str {
    if pool == Pool::Hp { "HP" } else { "SP" }
}

impl App {
    /// Each frame in play (game_updates)
    pub(crate) fn auto_potion_frame(&mut self) {
        let settings = self.config.auto_potion;
        self.windows.hud.input.auto_potion = [settings.hp, settings.sp];
        if !settings.any() {
            return;
        }
        let c = &self.game.character;
        let player = self.game.world.entities.player();
        let (sitting, dead, vending) = player.map_or((false, true, false), |p| {
            (p.state() == EntityState::Sitting, p.state() == EntityState::Dead, p.vending_board.is_some())
        });
        let in_window = self.windows.npc_dialog.dialog.is_open()
            || self.windows.npc_shop.shop.mode.is_some()
            || c.storage.is_open()
            || c.trade.is_active();
        // wz: only in a fight
        if c.hp < self.auto_potion.last_hp {
            self.auto_potion.hurt_at = Some(Instant::now());
        }
        self.auto_potion.last_hp = c.hp;
        let me = player.map(|p| p.movement.cell_position());
        let monster_near = me.is_some_and(|(px, py)| {
            self.game.world.entities.iter().any(|e| {
                use nostalre_game::entity::EntityType;
                let (x, y) = e.movement.cell_position();
                e.entity_type == EntityType::Monster
                    && !e.is_pet
                    && !e.server_npc
                    && e.is_alive()
                    && !e.is_fading()
                    && (x as i32 - px as i32).abs().max((y as i32 - py as i32).abs()) <= FIGHT_CELLS
            })
        });
        let fight = in_fight(monster_near, self.auto_potion.hurt_at.map(|t| t.elapsed().as_secs_f32()));
        let blocked = dead || sitting || vending || in_window || !fight;
        let v = Vitals { hp: c.hp, max_hp: c.max_hp, sp: c.sp, max_sp: c.max_sp };
        let now = self.auto_potion.epoch.elapsed().as_secs_f64();
        let step = self.auto_potion.decide.decide(&settings, v, now, blocked, |pool| auto_potion::for_character(c, pool).is_some());
        match step {
            None => {}
            Some(Step::Drink(pool)) => {
                let Some((item, heal, missing)) = auto_potion::for_character(c, pool) else {
                    self.auto_potion.decide.cancelled(pool);
                    return;
                };
                let (cur, max) = if pool == Pool::Hp { (c.hp, c.max_hp) } else { (c.sp, c.max_sp) };
                tracing::info!(
                    "auto-potion: {} for {} {cur}/{max} (below {}%): about {heal:.0}, {missing} missing",
                    item.name,
                    what(pool),
                    settings.below(pool)
                );
                let (index, name, icon) = (item.index, item.name.clone(), item.icon_path());
                self.auto_potion.sent = Some((index, pool));
                self.pending_events.push(GameEvent::RequestUseItem { index });
                // the cue: a line in the pickup feed (repeats count up: "Auto · Red Potion × 3")
                self.windows.hud.loot_feed.push(format!("Auto · {name}"), 1, icon, nostalre_ui_component::hud::loot::Rarity::Common);
            }
            Some(Step::OutOf(pool)) => {
                tracing::info!("auto-potion: out of potions for {} ({}/{})", what(pool), if pool == Pool::Hp { c.hp } else { c.sp }, if pool == Pool::Hp { c.max_hp } else { c.max_sp });
                let detail = if pool == Pool::Hp { "Auto-potion: nothing left for HP" } else { "Auto-potion: nothing left for SP" };
                self.windows.hud.toasts.note("Out of potions", detail);
            }
        }
    }

    /// The server's answer to a use (InventoryUseItemResult): auto-potion's drink freed, or, refused, its pool rests
    pub(crate) fn auto_potion_ack(&mut self, index: u16, success: bool) {
        let Some((sent, pool)) = self.auto_potion.sent else { return };
        if sent != index {
            return;
        }
        self.auto_potion.sent = None;
        if !success {
            let now = self.auto_potion.epoch.elapsed().as_secs_f64();
            tracing::info!("auto-potion: the server refused the {} drink; resting {}s", what(pool), auto_potion::BACKOFF);
            self.auto_potion.decide.refused(pool, now);
        }
    }

    /// Settings' change (`quick` None), or a quick toggle (`quick`: the toast's title, what changed; its detail says
    /// what is on now)
    pub(crate) fn set_auto_potion(&mut self, settings: AutoPotionSettings, quick: Option<&str>) {
        tracing::info!("auto-potion: {}{}", settings.summary(), if quick.is_some() { " (quick toggle)" } else { "" });
        self.config.auto_potion = settings;
        self.auto_potion.decide.reset();
        self.windows.hud.input.auto_potion = [settings.hp, settings.sp];
        self.save_config_soon();
        if let Some(title) = quick {
            let detail = if settings.any() { format!("Now: {}", settings.summary()) } else { "Now: off".into() };
            self.windows.hud.toasts.note(title, &detail);
        }
    }

    /// Touch: a potion button held: auto-potion for its pool on or off
    pub(crate) fn toggle_auto_potion_pool(&mut self, pool: Pool) {
        let mut s = self.config.auto_potion;
        let on = !s.on(pool);
        s.set_on(pool, on);
        let title = format!("Auto-potion {} {}", what(pool), if on { "on" } else { "off" });
        self.set_auto_potion(s, Some(&title));
    }

    /// Controller (View + D-pad Down): auto-potion off (remembering what was on), or back on as it was (HP alone the first
    /// time)
    pub(crate) fn toggle_auto_potion_all(&mut self) {
        let mut s = self.config.auto_potion;
        if s.any() {
            self.auto_potion.resume = Some((s.hp, s.sp));
            (s.hp, s.sp) = (false, false);
        } else {
            (s.hp, s.sp) = self.auto_potion.resume.unwrap_or((true, false));
        }
        self.set_auto_potion(s, Some(if s.any() { "Auto-potion on" } else { "Auto-potion off" }));
    }
}

#[cfg(test)]
mod tests {
    use super::in_fight;

    #[test]
    fn only_in_a_fight() {
        assert!(!in_fight(false, None), "town, no monster, not hurt: no drink");
        assert!(in_fight(true, None), "a monster near");
        assert!(in_fight(false, Some(2.0)), "hurt just now (poison after the fight)");
        assert!(!in_fight(false, Some(30.0)), "hurt long ago, walking to the healer");
    }
}
