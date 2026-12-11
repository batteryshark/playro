//! d29 (TODO 15h): photo mode. The HUD, the windows and the names over the world go; the camera stays free (the
//! right stick turns and zooms, LT + right stick tilts; a finger's drag turns, a pinch zooms) and the character
//! holds still. A (or RT), or the round shutter on touch, takes the photo: the next frame is drawn without the photo
//! controls into a texture that is read back (renderer `capture_next`), encoded as PNG and handed to the host
//! (`set_photo_hook`: iOS saves it to Photos, the Deck to ~/Pictures/nostalRE; elsewhere ./screenshots). B, Start
//! or the ✕ leaves it. Entered from the View wheel's Photo slice or Settings › Display › Photo mode.

use std::sync::Mutex;
use std::time::Instant;

use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui_component::glass;

use crate::App;

const SHUTTER_ID: WidgetId = WidgetId(7110);
const EXIT_ID: WidgetId = WidgetId(7111);

/// The host's way to keep a photo: PNG bytes in, where it went (or why not) out; called on a thread of its own
static PHOTO_HOOK: std::sync::OnceLock<fn(Vec<u8>) -> Result<String, String>> = std::sync::OnceLock::new();
/// What the last photo's save said, for the toast
static SAVED: Mutex<Option<Result<String, String>>> = Mutex::new(None);

/// Sets the host's photo saver (once, before `run`)
pub fn set_photo_hook(hook: fn(Vec<u8>) -> Result<String, String>) {
    let _ = PHOTO_HOOK.set(hook);
}

#[derive(Debug, Default)]
pub(crate) struct PhotoMode {
    /// The shutter was pressed: the next frame is the photo (no controls drawn)
    pub capturing: bool,
    toast: Option<(String, Instant)>,
}

impl App {
    pub(crate) fn photo_active(&self) -> bool {
        self.photo.is_some()
    }

    pub(crate) fn enter_photo_mode(&mut self) {
        if self.photo.is_some() || self.game.session.app_state != nostalre_game::app_state::AppState::InGame {
            return;
        }
        self.windows.menu.close();
        self.game.combat.attack_target_id = None;
        self.game.combat.queued_move = None;
        self.photo = Some(PhotoMode::default());
        tracing::info!("photo: photo mode on");
    }

    pub(crate) fn leave_photo_mode(&mut self) {
        if self.photo.take().is_some() {
            tracing::info!("photo: photo mode off");
        }
    }

    /// The shutter: the next frame is read back
    pub(crate) fn take_photo(&mut self) {
        let Some(p) = &mut self.photo else { return };
        if p.capturing {
            return;
        }
        p.capturing = true;
        if let Some(r) = &mut self.renderer {
            r.capture_next = true;
        }
        self.pad_rumble(crate::input::pad::PadHaptic::Pickup);
    }

    /// After a frame was drawn: a captured frame goes to the host, on a thread
    pub(crate) fn photo_after_frame(&mut self) {
        if let Some(p) = &mut self.photo
            && let Some(r) = &mut self.renderer
            && let Some((w, h, rgba)) = r.captured.take()
        {
            p.capturing = false;
            std::thread::Builder::new()
                .name("photo".into())
                .spawn(move || {
                    let result = encode(w, h, rgba).and_then(|png| match PHOTO_HOOK.get() {
                        Some(hook) => hook(png),
                        None => save_here(&png),
                    });
                    match &result {
                        Ok(at) => tracing::info!("photo: saved {w}x{h} ({at})"),
                        Err(e) => tracing::warn!("photo: not saved: {e}"),
                    }
                    if let Ok(mut s) = SAVED.lock() {
                        *s = Some(result);
                    }
                })
                .ok();
        } else if let Some(p) = &mut self.photo
            && p.capturing
            && self.renderer.as_ref().is_some_and(|r| !r.capture_next && r.captured.is_none())
        {
            // the read back gave nothing (a format it cannot read)
            p.capturing = false;
            p.toast = Some(("This screen cannot be captured".into(), Instant::now()));
        }
        if let Some(p) = &mut self.photo
            && let Some(result) = SAVED.lock().ok().and_then(|mut s| s.take())
        {
            let text = match result {
                Ok(at) => format!("Photo saved: {at}"),
                Err(e) => format!("Photo not saved: {e}"),
            };
            p.toast = Some((text, Instant::now()));
        }
    }

    /// What the photo controls asked this frame (the shutter, the ✕): done once the UI's borrows end
    pub(crate) fn apply_photo_ui(&mut self, (shoot, leave): (bool, bool)) {
        if shoot {
            self.take_photo();
        }
        if leave {
            self.leave_photo_mode();
        }
    }
}

/// The photo mode's own controls (none on the photo's frame): the shutter, the ✕, a hint, the last save's toast;
/// returns (shutter pressed, leave)
pub(crate) fn build_photo_ui(ui: &mut UiFrame, p: &mut PhotoMode) -> (bool, bool) {
    {
        if p.capturing {
            return (false, false);
        }
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let pad = ui.ctx.pad_labels;
        let mut shoot = false;
        let mut leave = false;
        if pad {
            let text = "A  take the photo   ·   B  leave   ·   right stick: turn, zoom   ·   LT + right stick: tilt";
            let w = glass::measure_bold(ui, text, 0.85) + 32.0;
            let r = Rect::new(((sw - w) / 2.0).floor(), sh - 52.0, w, 34.0);
            glass::push(ui, glass::rounded(r, 17.0, [0.02, 0.04, 0.1, 0.5]));
            glass::text_bold(ui, r.x + 16.0, glass::baseline_in(ui, r, 0.85), text, glass::WHITE, 0.85);
        } else {
            let t = ui.touch_min().max(44.0).ceil();
            let d = (t * 1.6).floor();
            let r = Rect::new(((sw - d) / 2.0).floor(), sh - d - 18.0, d, d);
            let resp = ui.interact(SHUTTER_ID, r);
            glass::push(ui, glass::rounded(r, d / 2.0, [1.0, 1.0, 1.0, 0.9]));
            glass::push(ui, glass::rounded(glass::inset(r, 5.0), d / 2.0 - 5.0, [0.1, 0.12, 0.18, 0.85]));
            glass::push(ui, glass::rounded(glass::inset(r, 9.0), d / 2.0 - 9.0, [1.0, 1.0, 1.0, 0.95]));
            shoot = resp.clicked();
            let x = glass::close_rect(Rect::new(sw - 24.0 - t, 24.0, t, t), t);
            leave = glass::close(ui, EXIT_ID, x);
            let hint = "Drag to turn, pinch to zoom";
            let w = glass::measure(ui, hint, 0.85) + 28.0;
            let hr = Rect::new(((sw - w) / 2.0).floor(), 16.0, w, 30.0);
            glass::push(ui, glass::rounded(hr, 15.0, [0.02, 0.04, 0.1, 0.45]));
            glass::text(ui, hr.x + 14.0, glass::baseline_in(ui, hr, 0.85), hint, glass::WHITE, 0.85);
        }
        if let Some((text, at)) = &p.toast {
            let age = at.elapsed().as_secs_f32();
            if age > 4.5 {
                p.toast = None;
            } else {
                let a = (4.5 - age).clamp(0.0, 1.0);
                let w = glass::measure_bold(ui, text, 0.9).min(sw - 40.0) + 28.0;
                let r = Rect::new(((sw - w) / 2.0).floor(), sh * 0.42, w, 34.0);
                glass::push(ui, glass::rounded(r, 17.0, [0.02, 0.04, 0.1, 0.65 * a]));
                let shown = glass::fit_bold(ui, text, w - 28.0, 0.9);
                glass::text_bold(ui, r.x + 14.0, glass::baseline_in(ui, r, 0.9), &shown, [1.0, 1.0, 1.0, a], 0.9);
            }
        }
        if ui.ctx.key_escape {
            ui.ctx.key_escape = false;
            leave = true;
        }
        (shoot, leave)
    }
}

fn encode(w: u32, h: u32, rgba: Vec<u8>) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(w, h, rgba).ok_or("bad frame size")?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png)
}

/// Without a host saver (desktop): ./screenshots/nostalRE-<unix time>.png
fn save_here(png: &[u8]) -> Result<String, String> {
    let dir = std::path::Path::new("screenshots");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = dir.join(format!("nostalRE-{secs}.png"));
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}
