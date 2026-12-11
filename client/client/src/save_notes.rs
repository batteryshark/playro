//! nc: a forced save or a cloud sync done (the host tells `save_status`): one system line in the chat ("Saved ·
//! synced to cloud (hh:mm)"), in place of mA-3's "Saved" / "Synced" pill. A failed sync also a small toast.
use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_game::save_status;

impl App {
    /// Once a frame, in game
    pub(crate) fn save_notes(&mut self) {
        if self.game.session.app_state != AppState::InGame {
            return;
        }
        let Some(line) = self.save_watch.look(&save_status::counts()) else { return };
        tracing::info!("save notes: {}", line.text);
        if line.failed {
            self.windows.chat_window.add_error(line.text);
            self.windows.hud.toasts.note("Cloud sync failed", "");
        } else {
            self.windows.chat_window.add_system(line.text);
        }
    }
}
