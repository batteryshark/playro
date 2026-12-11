//! mH-4: "use best potion" (nostalre_game::best_potion): the touch HUD's potion buttons (hud/potion.rs) and a
//! controller's View + A (HP) / View + B (SP) use the healing item that fits what is missing. The use is the
//! inventory's ordinary RequestUseItem; a toast says why when nothing is used.
use crate::App;
use nostalre_game::best_potion::{self, Pool};
use nostalre_game::event::GameEvent;

impl App {
    pub(crate) fn use_best_potion(&mut self, pool: Pool, how: &str) {
        let what = if pool == Pool::Hp { "HP" } else { "SP" };
        let c = &self.game.character;
        if c.hp == 0 {
            return;
        }
        let Some((item, heal, missing)) = best_potion::for_character(c, pool) else {
            tracing::info!("best potion ({how}): nothing restores {what}");
            let note = if pool == Pool::Hp { "No healing items" } else { "Nothing restores SP" };
            self.windows.hud.toasts.note(note, "");
            return;
        };
        if missing == 0 {
            tracing::info!("best potion ({how}): {what} full");
            self.windows.hud.toasts.note(&format!("{what} is full"), "");
            return;
        }
        tracing::info!("best potion ({how}): {} (about {heal:.0} {what}, {missing} missing)", item.name);
        let index = item.index;
        self.pending_events.push(GameEvent::RequestUseItem { index });
    }
}
