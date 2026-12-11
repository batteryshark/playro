//! pI: the DS-style portrait layout (iPhone held upright): the game on top, the control deck below
//! (ui-component `hud/deck.rs`). Each frame: whether it applies (Settings › Display › Portrait layout: DS split, an
//! upright screen tall enough, in the game, no TV, no photo mode), and the world's projection kept to the top part
//! (`Camera::region`). Off locks the app in landscape (the view controller's orientations).
use crate::App;
use nostalre_game::app_state::AppState;
use nostalre_ui_component::hud::deck;
use std::sync::atomic::{AtomicU8, Ordering};

/// The orientations last applied: 0 none yet, 1 landscape only, 2 upright too
static ALLOWED: AtomicU8 = AtomicU8::new(0);
/// The script turned the interface: its orientation alone is allowed until the game is left
static FORCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl App {
    pub(crate) fn portrait_frame(&mut self) {
        // the view laid out again if the interface turned without its layout pass (seen in the simulator: turned
        // to landscape, the view kept its upright frame); a third of a second at most
        #[cfg(target_os = "ios")]
        {
            static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if FRAMES.fetch_add(1, Ordering::Relaxed) % 20 == 0
                && let Some(window) = &self.window
            {
                use winit::platform::ios::WindowExtIOS;
                window.check_layout();
            }
        }
        let Some(ctx) = &self.ui_context else { return };
        let (w, h) = (ctx.screen_width, ctx.screen_height);
        let on = nostalre_resources::platform::handheld()
            && !self.config.ios_portrait_off
            && self.windows.hud.mobile
            && self.windows.hud.is_modern()
            && !crate::tv::active()
            && self.photo.is_none()
            && self.game.session.app_state == AppState::InGame
            && deck::fits(w, h);
        if on != self.windows.hud.portrait {
            if on {
                tracing::info!("portrait: DS split on ({w:.0}x{h:.0} units: game {:.0}, deck {:.0})", deck::game_height(w, h), h - deck::game_height(w, h));
            } else {
                tracing::info!("portrait: DS split off ({w:.0}x{h:.0} units)");
            }
        }
        self.windows.hud.portrait = on;
        // upright allowed only in the game (the login and character screens are landscape's) and while the setting is on
        let allow = !self.config.ios_portrait_off && (self.game.session.app_state == AppState::InGame || crate::script::flag("NOSTALRE_PORTRAIT_ALWAYS")) && !crate::tv::active();
        if !FORCED.load(Ordering::Relaxed) && ALLOWED.swap(allow as u8 + 1, Ordering::Relaxed) != allow as u8 + 1 {
            self.apply_orientation_lock();
        }
        // fy3 (rv4 C3): the world drawn from the screen's top edge (behind the island) to the deck's top, which is
        // the interface's, inside the safe area
        let full = ctx.full_rect();
        let region = if on { ((ctx.origin().1 + deck::game_height(w, h)) / full.h).min(1.0) } else { 1.0 };
        if let Some(r) = &mut self.renderer
            && (r.camera.region - region).abs() > 1e-4
        {
            r.camera.region = region;
            let (pw, ph) = (r.device.surface_config.width as f32, r.device.surface_config.height as f32);
            if pw > 0.0 && ph > 0.0 {
                r.camera.aspect = pw / (ph * region);
            }
        }
    }

    /// Settings › Display › Portrait layout: Off keeps the game in landscape; DS split lets it turn upright (in the
    /// game; landscape elsewhere). Upright when it may not be: turned back to landscape
    pub(crate) fn apply_orientation_lock(&self) {
        let allow = !self.config.ios_portrait_off && (self.game.session.app_state == AppState::InGame || crate::script::flag("NOSTALRE_PORTRAIT_ALWAYS")) && !crate::tv::active();
        ALLOWED.store(allow as u8 + 1, Ordering::Relaxed);
        #[cfg(target_os = "ios")]
        if let Some(window) = &self.window {
            use winit::platform::ios::{ValidOrientations, WindowExtIOS};
            let valid = if allow { ValidOrientations::LandscapeAndPortrait } else { ValidOrientations::Landscape };
            tracing::info!("portrait: orientations {valid:?}");
            window.set_valid_orientations(valid);
            if !allow && self.ui_context.as_ref().is_some_and(|c| c.screen_height > c.screen_width) {
                window.request_orientation(false);
            }
        }
    }

    /// The script's `orient portrait|landscape`: the interface turned as if the phone were (the simulator's
    /// rotation, from inside the app)
    pub(crate) fn request_orientation(&self, portrait: bool) {
        #[cfg(target_os = "ios")]
        if let Some(window) = &self.window {
            use winit::platform::ios::WindowExtIOS;
            tracing::info!("portrait: orientation {} asked", if portrait { "portrait" } else { "landscape" });
            // the simulator has no hand to turn it: that orientation alone is allowed (UIKit turns the interface
            // to it, as it does for the landscape lock), then asked for
            use winit::platform::ios::ValidOrientations;
            FORCED.store(true, Ordering::Relaxed);
            window.set_valid_orientations(if portrait { ValidOrientations::Portrait } else { ValidOrientations::Landscape });
            window.request_orientation(portrait);
        }
        #[cfg(not(target_os = "ios"))]
        let _ = portrait;
    }
}
