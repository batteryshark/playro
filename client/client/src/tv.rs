//! d22: TV mode. The host (ios/host/src/tv.rs) gets the external display's non-interactive scene and a
//! Metal-backed view on it; once a frame the client asks the host for it (`TvState`). While the TV is in use the
//! game draws into a second wgpu surface on that view (the phone's surface kept, unconfigured), at a UI scale of its
//! own (about 1280x720 logical: 1080p at 150%, 4K at 300%), with touch sizing and dialog magnification off; the phone
//! shows the host's black overlay. A controller connected: controller mode. Unplugged (or "Play on phone" tapped on
//! the overlay): back to the phone's surface, scale and touch sizing.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::App;

/// The TV as the host sees it
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct TvState {
    /// An external display's scene is connected
    pub connected: bool,
    /// ...and the game should draw on it (not after "Play on phone")
    pub use_tv: bool,
    /// Its Metal-backed `UIView`
    pub view: usize,
    /// Its size in pixels
    pub width: u32,
    pub height: u32,
    /// Bumped at each connect and disconnect
    pub generation: u64,
}

struct Hooks {
    state: fn() -> TvState,
    overlay: fn(bool, bool, u8),
    /// A tap on the phone's overlay (the script's `tv_tap`: synthetic touches never reach UIKit's overlay)
    tap: fn(),
}

static HOOKS: OnceLock<Hooks> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Sets the host's TV (once, before `run`): its state each frame, and the phone's overlay (shown, a controller
/// connected, Settings' Phone screen on TV: 0 Off (dark), 1 Status, 2 the touch controller)
pub fn set_tv(state: fn() -> TvState, overlay: fn(bool, bool, u8), tap: fn()) {
    let _ = HOOKS.set(Hooks { state, overlay, tap });
}

static CAST: OnceLock<fn()> = OnceLock::new();

/// pF: Settings' Cast to TV (the host's AirPlay route picker); without one the row does nothing
pub fn set_tv_cast(cast: fn()) {
    let _ = CAST.set(cast);
}

/// pF: Settings' Cast to TV pressed
pub(crate) fn cast() {
    match CAST.get() {
        Some(f) => {
            tracing::info!("tv: cast to TV: the host's route picker");
            f()
        }
        None => tracing::info!("tv: cast to TV: no host picker here"),
    }
}

/// The script's `tv_tap`: a tap on the phone's overlay, as a finger's
pub(crate) fn script_tap() {
    if let Some(h) = HOOKS.get() {
        (h.tap)();
    }
}

/// The game draws on the TV now (dialog magnification and touch sizing are off then)
pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// The TV's UI scale: its height over 720 (720p 100%, 1080p 150%, 4K 300%), never under 100%
pub(crate) fn tv_dpi(height: u32) -> f32 {
    (height as f32 / 720.0).max(1.0)
}

/// The client's side of TV mode between frames
#[derive(Default)]
pub(crate) struct TvMode {
    /// The generation drawn on (while the TV is in use)
    on: Option<u64>,
    /// The phone's surface while the TV's is in use, and its size then
    phone_surface: Option<nostalre_renderer::wgpu::Surface<'static>>,
    pub(crate) phone_size: (u32, u32),
    /// d24: frames presented when the TV took over (its first one is logged), and when
    presented_at_enter: Option<u64>,
    entered: Option<std::time::Instant>,
}

impl App {
    /// Once a frame, before the UI is built: onto the TV, back to the phone, or nothing
    pub(crate) fn tv_frame(&mut self) {
        let Some(hooks) = HOOKS.get() else {
            return;
        };
        let st = (hooks.state)();
        let want = st.use_tv && st.view != 0 && st.width > 0 && st.height > 0;
        match (self.tv.on, want) {
            (Some(g), true) if g == st.generation => {}
            (Some(_), true) => {
                // plugged in again (another display, another mode): onto the new view
                self.tv_leave();
                self.tv_enter(st);
            }
            (None, true) => self.tv_enter(st),
            (Some(_), false) => self.tv_leave(),
            (None, false) => {}
        }
        // d24: the first frame the TV's surface took, said once per connection (a TV that shows nothing logs none)
        if let Some(at) = self.tv.presented_at_enter {
            let now = nostalre_renderer::PRESENTED.load(Ordering::Relaxed);
            if now > at {
                tracing::info!(
                    "tv: first frame presented ({} surface failures so far)",
                    nostalre_renderer::SURFACE_FAILURES.load(Ordering::Relaxed)
                );
                self.tv.presented_at_enter = None;
            } else if self.tv.entered.is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
                tracing::warn!("tv: no frame presented 3 s after switching to the TV");
                self.tv.entered = None;
            }
        }
        let on = self.tv.on.is_some();
        let pad = self.gamepad.console.connected;
        if on && pad {
            // TV mode: the controller plays
            if let Some(ui) = &mut self.ui_context {
                ui.pad_labels = true;
            }
        }
        (hooks.overlay)(on, pad, self.config.tv_phone_mode());
    }

    fn tv_enter(&mut self, st: TvState) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let Some(surface) = (unsafe { renderer.device.surface_for_uiview(st.view as *mut std::ffi::c_void) }) else {
            return;
        };
        let phone = (renderer.device.surface_config.width, renderer.device.surface_config.height);
        self.tv.phone_surface = Some(std::mem::replace(&mut renderer.device.surface, surface));
        self.tv.phone_size = phone;
        renderer.resize(st.width, st.height);
        let dpi = tv_dpi(st.height);
        self.tv_apply_scale(dpi, 0.0);
        self.tv.on = Some(st.generation);
        self.cadence_surface_changed();
        self.tv.presented_at_enter = Some(nostalre_renderer::PRESENTED.load(Ordering::Relaxed));
        self.tv.entered = Some(std::time::Instant::now());
        ACTIVE.store(true, Ordering::Relaxed);
        if let Some(r) = &self.renderer {
            tracing::info!("tv: surface configured {}x{} {:?} {:?}", r.device.surface_config.width, r.device.surface_config.height, r.device.surface_config.format, r.device.surface_config.present_mode);
        }
        tracing::info!(
            "tv: drawing on the TV {}x{} px at UI scale {:.0}% ({:.0}x{:.0} units); phone {}x{} kept",
            st.width,
            st.height,
            dpi * 100.0,
            st.width as f32 / dpi,
            st.height as f32 / dpi,
            phone.0,
            phone.1
        );
    }

    fn tv_leave(&mut self) {
        self.tv.on = None;
        ACTIVE.store(false, Ordering::Relaxed);
        let Some(surface) = self.tv.phone_surface.take() else {
            return;
        };
        let (w, h) = self.tv.phone_size;
        if let Some(renderer) = &mut self.renderer {
            renderer.device.surface = surface;
            renderer.resize(w, h);
        }
        let dpi = if self.config.dpi_scale > 0.0 { self.config.dpi_scale / 100.0 } else { 1.0 };
        let os = self.window.as_ref().map_or(1.0, |w| w.scale_factor() as f32);
        let ppu = if crate::script::flag("NOSTALRE_NO_TOUCH_SIZING") { 0.0 } else { dpi / os };
        self.tv_apply_scale(dpi, ppu);
        self.cadence_surface_changed();
        tracing::info!("tv: back on the phone {w}x{h} px at UI scale {:.0}%", dpi * 100.0);
    }

    /// The UI scale and the UI's size for the surface drawn on now (as Settings' scale change does); `ppu` 0: no
    /// touch sizing
    fn tv_apply_scale(&mut self, dpi: f32, ppu: f32) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        renderer.set_dpi_scale(dpi);
        let (w, h) = (renderer.device.surface_config.width as f32, renderer.device.surface_config.height as f32);
        if let Some(ui) = &mut self.ui_context {
            ui.dpi_scale = dpi;
            ui.points_per_unit = ppu;
            // fy3 (rv4 C3): the TV has no insets (the phone's come back with the next frame's sync_safe_area)
            ui.safe_px = [0.0; 4];
            ui.set_surface_px(w, h);
        }
    }

    /// A phone resize while the TV draws: kept for the way back, the TV's surface left alone
    pub(crate) fn tv_absorbs_resize(&mut self, w: u32, h: u32) -> bool {
        if self.tv.on.is_some() {
            self.tv.phone_size = (w, h);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tv_scale_aims_at_720_lines() {
        assert_eq!(tv_dpi(720), 1.0);
        assert_eq!(tv_dpi(1080), 1.5);
        assert_eq!(tv_dpi(2160), 3.0);
        assert_eq!(tv_dpi(480), 1.0);
    }
}
