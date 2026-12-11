//! mH-4: "use best potion" on the landscape touch HUD: two small glass buttons right of the status card, level with
//! its HP and SP bars, each showing the item it would use now (nostalre_game::best_potion: the smallest heal that
//! covers what is missing, else the strongest) with how many are carried. A tap uses it. A button shows only while
//! something carried heals that pool. No red cross (pI-4): the potion's own icon on the card's glass.
//! A controller has View + A (HP) and View + B (SP) instead (client input/console.rs).
//! au: a button held `HOLD_SECS` turns auto-potion for its pool on or off (the client; Settings › Gameplay ›
//! Auto-potion holds the thresholds); a button whose pool auto-potion watches wears a small gold "A".
use super::mobile;
use crate::glass as g;
use nostalre_game::best_potion::{self, Pool};
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use std::sync::Mutex;

const HP_ID: WidgetId = WidgetId(15230);
const SP_ID: WidgetId = WidgetId(15231);
/// le: the portrait deck's two (hud/deck.rs; the sim scripts' tap_target)
pub const DECK_HP_ID: WidgetId = WidgetId(15232);
pub const DECK_SP_ID: WidgetId = WidgetId(15233);

/// The icons the buttons drew that the client has not loaded yet
static WANTED: Mutex<(Vec<String>, Vec<String>)> = Mutex::new((Vec::new(), Vec::new()));

/// The icons to load (the client asks each frame)
pub fn take_wanted_textures() -> Vec<String> {
    WANTED.lock().map(|mut w| std::mem::take(&mut w.0)).unwrap_or_default()
}

fn want(path: &str) {
    if let Ok(mut w) = WANTED.lock()
        && !w.1.iter().any(|p| p == path)
    {
        w.1.push(path.to_string());
        w.0.push(path.to_string());
    }
}

/// What a button shows: the item's icon, how many
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub pool: Pool,
    pub icon: Option<String>,
    pub count: i16,
    /// au: auto-potion watches this pool
    pub auto: bool,
}

/// The buttons' faces for this character (None where nothing carried heals that pool); `auto`: auto-potion is on
/// for HP, for SP
pub fn faces(c: &nostalre_game::character::Character, auto: [bool; 2]) -> [Option<Face>; 2] {
    [Pool::Hp, Pool::Sp].map(|pool| {
        let auto = auto[if pool == Pool::Hp { 0 } else { 1 }];
        best_potion::for_character(c, pool).map(|(item, _, _)| Face { pool, icon: item.icon_path(), count: item.count, auto })
    })
}

/// au: how long a potion button is held to turn auto-potion on or off, seconds
pub const HOLD_SECS: f32 = 0.6;

/// au: a potion button held: which and since when, and whether its long press fired (the release is then no tap)
#[derive(Debug, Default)]
pub struct PotionHold {
    at: Option<(Pool, f32)>,
    fired: bool,
    /// ux (from au): a finger still down this frame (slid off the button: no tap on its release)
    finger_down: bool,
    /// ux: a short press let go on its button: the drink (a tap drinks on release, so a hold never drinks)
    tap: Option<Pool>,
}

impl PotionHold {
    /// This frame: `held`, the pool whose button a finger is on (None: none). The pool when its long press fires
    pub fn frame(&mut self, held: Option<Pool>, now: f32) -> Option<Pool> {
        match (held, self.at) {
            (None, _) => {
                if let Some((q, _)) = self.at.take()
                    && !self.fired
                    && !self.finger_down
                {
                    self.tap = Some(q);
                }
                None
            }
            (Some(p), Some((q, t))) if p == q => {
                if !self.fired && now - t >= HOLD_SECS {
                    self.fired = true;
                    Some(p)
                } else {
                    None
                }
            }
            (Some(p), _) => {
                self.at = Some((p, now));
                self.fired = false;
                None
            }
        }
    }

    /// The press under way (or just released) was a long press: its release is no tap
    pub fn fired(&self) -> bool {
        self.fired
    }

    /// ux: whether a finger is down anywhere this frame (call before `frame`)
    pub fn finger(&mut self, down: bool) {
        self.finger_down = down;
    }

    /// ux: the pool whose button was tapped (a short press let go on it), once
    pub fn take_tap(&mut self) -> Option<Pool> {
        self.tap.take()
    }
}

/// The column right of the status card `card`, from `x`: returns its width (0 without buttons), the pool tapped and
/// (au) the pool whose button a finger holds
pub(super) fn column(ui: &mut UiFrame, card: Rect, x: f32, faces: &[Option<Face>; 2]) -> (f32, Option<Pool>, Option<Pool>) {
    if faces.iter().all(Option::is_none) {
        return (0.0, None, None);
    }
    let mut held = None;
    let gap = 6.0;
    let s = ((card.h - gap) / 2.0).min(46.0).floor();
    let top = card.y + ((card.h - (2.0 * s + gap)) / 2.0).floor();
    let mut tapped = None;
    for (i, face) in faces.iter().enumerate() {
        let Some(face) = face else { continue };
        let r = Rect::new(x, top + i as f32 * (s + gap), s, s);
        let id = if face.pool == Pool::Hp { HP_ID } else { SP_ID };
        // the finger's room (at least 44 points), split at the gap so the two never overlap
        let mut hit = ui.touch_hit(r);
        if i == 0 {
            hit.h = hit.h.min(r.y + r.h + gap / 2.0 - hit.y);
        } else {
            let top = r.y - gap / 2.0;
            hit.h -= (top - hit.y).max(0.0);
            hit.y = hit.y.max(top);
        }
        let resp = ui.interact(id, hit);
        let down = resp.hovered() && ui.ctx.mouse_down;
        if down && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            held = Some(face.pool);
        }
        button(ui, r, face, down, 1.0);
        // d56: not through a window over the button
        if resp.clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            tapped = Some(face.pool);
        }
    }
    (s + 10.0, tapped, held)
}

/// fx1 (rv1 A6, A8): the two buttons in the right thumb's cluster (where Talk was, and left of it): `rects` HP's then
/// SP's; `low`: HP is low (the HP button pulses a red ring). Returns the pool tapped and the pool held
pub(super) fn pair(ui: &mut UiFrame, rects: [Rect; 2], faces: &[Option<Face>; 2], low: f32, dim: f32, flash: Option<(Pool, f32)>) -> (Option<Pool>, Option<Pool>) {
    let mut held = None;
    let mut tapped = None;
    for (i, face) in faces.iter().enumerate() {
        let Some(face) = face else { continue };
        let r = rects[i];
        let id = if face.pool == Pool::Hp { HP_ID } else { SP_ID };
        // the finger's room, split between the two at the gap
        let mut hit = ui.touch_hit(r);
        let mid = (rects[0].x + rects[1].x + rects[1].w) / 2.0;
        if rects[1].x < rects[0].x {
            if i == 0 {
                hit.w -= (mid - hit.x).max(0.0);
                hit.x = hit.x.max(mid);
            } else {
                hit.w = hit.w.min(mid - hit.x);
            }
        }
        let resp = ui.interact(id, hit);
        let down = resp.hovered() && ui.ctx.mouse_down;
        if down && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            held = Some(face.pool);
        }
        if face.pool == Pool::Hp && low > 0.0 {
            let ring = g::inset(r, -4.0);
            g::push(ui, g::rounded_ring(ring, ring.w / 2.0, 3.5, g::rgba(255, 60, 60, low * dim)));
        }
        button(ui, r, face, down, dim);
        // fx1 (rv1 D7): a green flash on the button that was just used
        if let Some((pool, k)) = flash
            && pool == face.pool
        {
            let ring = g::inset(r, -3.0);
            g::push(ui, g::rounded_ring(ring, ring.w / 2.0, 3.0, g::rgba(90, 230, 120, k * dim)));
        }
        if resp.clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
            tapped = Some(face.pool);
        }
    }
    (tapped, held)
}

/// One button: the glass disc, the item's icon, the pool's colour under it (red HP, blue SP), the count on the
/// corner. Shared by the landscape column and the portrait deck (le)
pub(super) fn button(ui: &mut UiFrame, r: Rect, face: &Face, held: bool, dim: f32) {
    let s = r.w.min(r.h);
    mobile::glass(ui, r, s / 2.0, if held { 0.7 } else { 0.92 } * dim);
    if let Some(path) = &face.icon {
        want(path);
        // fx1 (rv1 L5): the potion's art larger (28 of a 44 button), the count readable
        let icon = (s * 0.76).floor();
        g::image(ui, g::centred_in(r, icon, icon), TextureRef::Named(path.clone().into()), [1.0, 1.0, 1.0, dim]);
    }
    let tint = if face.pool == Pool::Hp { g::rgba(214, 72, 72, 0.9 * dim) } else { g::rgba(70, 120, 220, 0.9 * dim) };
    g::push(ui, g::rounded(Rect::new(r.x + s * 0.3, r.y + s - 6.0, s * 0.4, 3.0), 1.5, tint));
    if face.count > 0 {
        let n = if face.count > 999 { "999+".to_string() } else { face.count.to_string() };
        let scale = 0.8;
        let w = (g::measure_bold(ui, &n, scale) + 8.0).ceil().max(16.0);
        let h = (g::line(ui, scale) + 1.0).ceil();
        let b = Rect::new(r.x + r.w - w + 4.0, r.y - 3.0, w, h);
        g::push(ui, g::rounded(b, h / 2.0, g::rgba(24, 34, 60, 0.85 * dim)));
        g::text_centered(ui, b.x + b.w / 2.0, g::baseline_in(ui, b, scale), &n, g::WHITE, scale);
    }
    // au: auto-potion watches this pool: a small gold "A" on the top-left corner
    if face.auto {
        let scale = 0.58;
        let h = (g::line(ui, scale) + 1.0).ceil();
        let w = h.max(g::measure_bold(ui, "A", scale) + 6.0).ceil();
        let b = Rect::new(r.x - 3.0, r.y - 3.0, w, h);
        g::push(ui, g::rounded(b, h / 2.0, g::rgba(232, 182, 60, 0.95 * dim)));
        g::text_centered(ui, b.x + b.w / 2.0, g::baseline_in(ui, b, scale), "A", g::rgba(40, 28, 6, dim), scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// au: a hold past HOLD_SECS fires once, and its release is no tap; a short press is a tap
    #[test]
    fn a_long_press_fires_once_and_eats_the_tap() {
        let mut h = PotionHold::default();
        assert_eq!(h.frame(Some(Pool::Hp), 0.0), None);
        assert_eq!(h.frame(Some(Pool::Hp), 0.5), None);
        assert_eq!(h.frame(Some(Pool::Hp), 0.61), Some(Pool::Hp));
        assert_eq!(h.frame(Some(Pool::Hp), 2.0), None, "once per press");
        assert_eq!(h.frame(None, 2.1), None);
        assert!(h.fired(), "the release frame: no tap");
        assert_eq!(h.take_tap(), None, "ux: a hold never drinks");
        // a short press: no long press, the release is a tap
        assert_eq!(h.frame(Some(Pool::Sp), 3.0), None);
        assert!(!h.fired());
        assert_eq!(h.frame(None, 3.2), None);
        assert!(!h.fired());
        assert_eq!(h.take_tap(), Some(Pool::Sp), "ux: the drink on the release");
        assert_eq!(h.take_tap(), None);
        // the finger slides to the other button: its own clock
        assert_eq!(h.frame(Some(Pool::Hp), 4.0), None);
        assert_eq!(h.frame(Some(Pool::Sp), 4.5), None);
        assert_eq!(h.frame(Some(Pool::Sp), 5.0), None);
        assert_eq!(h.frame(Some(Pool::Sp), 5.2), Some(Pool::Sp));
        // ux: slid off the button, the finger still down: no drink when it goes
        h.finger(true);
        assert_eq!(h.frame(Some(Pool::Hp), 6.0), None);
        assert_eq!(h.frame(None, 6.1), None);
        assert_eq!(h.take_tap(), None);
    }
}
