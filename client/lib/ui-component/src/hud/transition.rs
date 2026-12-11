//! d27 (TODO 15a): a map change as modern games show it: the screen fades to black and back (client/src/transition.rs
//! times it), then the area's name comes up in the upper middle, Diablo 3 / Zelda style: the name large and spaced,
//! its subtitle smaller under it between two gold rules, faded in, held, faded out.
use crate::glass;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// The banner's whole life, seconds
pub const BANNER_SECS: f32 = 2.5;
const BANNER_IN: f32 = 0.45;
const BANNER_OUT: f32 = 0.6;
const MAIN_SCALE: f32 = 2.6;
const SUB_SCALE: f32 = 1.15;
/// fy1 (rv4 H2): the ribbon's room above and under the text
const RIBBON_PAD: f32 = 6.0;

/// The black over everything at `alpha` (0 clear, 1 black)
pub fn fade(ui: &mut UiFrame, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    // fy3 (rv4 C3): to the screen's edges (the world is drawn there too)
    let screen = ui.ctx.full_rect();
    glass::fill(ui, screen, [0.0, 0.0, 0.0, alpha.min(1.0)]);
}

/// The banner's opacity `t` seconds into it
pub fn banner_alpha(t: f32) -> f32 {
    if t < 0.0 || t >= BANNER_SECS {
        0.0
    } else if t < BANNER_IN {
        t / BANNER_IN
    } else if t > BANNER_SECS - BANNER_OUT {
        (BANNER_SECS - t) / BANNER_OUT
    } else {
        1.0
    }
}

/// `text` with its letters spaced (the name's tracking)
fn spaced(text: &str) -> String {
    text.chars().map(|c| if c == ' ' { "   ".to_string() } else { format!("{c} ") }).collect::<String>().trim_end().to_string()
}

/// Text with a soft dark edge so it reads on any ground
fn shadowed(ui: &mut UiFrame, x: f32, baseline: f32, text: &str, color: [f32; 4], scale: f32, bold: bool) {
    let a = color[3];
    let shade = [0.02, 0.03, 0.08, 0.55 * a];
    let d = (scale * 1.2).max(1.0);
    for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (d, d)] {
        if bold {
            glass::text_bold(ui, x + dx, baseline + dy, text, shade, scale);
        } else {
            glass::text(ui, x + dx, baseline + dy, text, shade, scale);
        }
    }
    if bold {
        glass::text_bold(ui, x, baseline, text, color, scale);
    } else {
        glass::text(ui, x, baseline, text, color, scale);
    }
}

/// fx1 (rv1 F1, F2): where the banner goes: its top, its centre and the width it may take
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BannerPlace {
    pub top: f32,
    pub cx: f32,
    pub max_w: f32,
    /// fy1 (rv4 H2): the height it may take (it ends above the character's head)
    pub max_h: f32,
}

/// fy1 (rv4 H2, C1): the soft dark ribbon behind a banner (the transient information's navy glass), its ends
/// feathered so it reads on grass without a box's edge
pub fn ribbon(ui: &mut UiFrame, cx: f32, top: f32, h: f32, w: f32, alpha: f32) {
    let steps = 64;
    let seg = w / steps as f32;
    // three bands: the core, and a softer one above and under it (a hard top and bottom edge read as a box)
    let soft = (h * 0.18).floor().max(3.0);
    let bands = [(top - soft, soft, 0.45), (top, h, 1.0), (top + h, soft, 0.45)];
    for k in 0..steps {
        let f = (k as f32 + 0.5) / steps as f32;
        // flat in the middle half, feathered to nothing at the ends
        let edge = (1.0 - (2.0 * f - 1.0).abs()) / 0.5;
        let a = edge.clamp(0.0, 1.0);
        let a = a * a * (3.0 - 2.0 * a);
        // edge to edge, no overlap (an overlap doubled the alpha in stripes)
        let x0 = (cx - w / 2.0 + k as f32 * seg).round();
        let x1 = (cx - w / 2.0 + (k + 1) as f32 * seg).round();
        for (y, bh, k2) in bands {
            glass::fill(ui, Rect::new(x0, y.floor(), x1 - x0, bh.ceil()), [0.03, 0.05, 0.12, 0.6 * a * k2 * alpha]);
        }
    }
}

/// The area's name `t` seconds into its banner
pub fn banner(ui: &mut UiFrame, main: &str, sub: Option<&str>, t: f32) {
    banner_at(ui, main, sub, t, None);
}

/// The area's name `t` seconds into its banner, at `place` (the HUD's free middle) or high in the screen's middle
pub fn banner_at(ui: &mut UiFrame, main: &str, sub: Option<&str>, t: f32, place: Option<BannerPlace>) {
    let alpha = banner_alpha(t);
    if alpha <= 0.0 {
        return;
    }
    let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let place = place.unwrap_or(BannerPlace { top: sh * 0.11, cx: sw / 2.0, max_w: sw * 0.8, max_h: f32::MAX });
    let cx = place.cx;
    // a slow rise as it comes in
    let rise = (1.0 - (t / BANNER_IN).min(1.0)) * 10.0;
    let mut scale = MAIN_SCALE;
    let mut title = spaced(main);
    // fx1: a narrow place takes it down further, then without the wide spacing
    let least = if place.max_w < sw * 0.8 { 0.9 } else { 1.2 };
    let has_sub = sub.is_some_and(|s| !s.is_empty());
    let mut sub_scale = SUB_SCALE;
    let height = |ui: &UiFrame, scale: f32, sub_scale: f32| {
        glass::line(ui, scale) + 4.0 + if has_sub { glass::line(ui, sub_scale) } else { 6.0 } + 2.0 * RIBBON_PAD
    };
    while scale > least && (glass::measure_bold(ui, &title, scale) > place.max_w || height(ui, scale, sub_scale) > place.max_h) {
        scale -= 0.1;
    }
    // fy1 (rv4 H2): a short place takes the subtitle down a little too (never under the body's size)
    while sub_scale > glass::BODY && height(ui, scale, sub_scale) > place.max_h {
        sub_scale -= 0.05;
    }
    if glass::measure_bold(ui, &title, scale) > place.max_w {
        title = main.to_string();
    }
    let top = (place.top + RIBBON_PAD + rise).floor();
    let w = glass::measure_bold(ui, &title, scale);
    // fy1 (rv4 H2): the ribbon behind the name and its line, wider than both, inside the place
    let sub_w = sub.filter(|s| !s.is_empty()).map_or(0.0, |s| glass::measure_bold(ui, s, sub_scale) + 2.0 * 14.0 + 120.0);
    let rw = (w.max(sub_w) + 160.0).min(place.max_w.max(w + 40.0)).min(sw);
    ribbon(ui, cx, top - RIBBON_PAD, height(ui, scale, sub_scale), rw, alpha);
    let white = [1.0, 0.98, 0.92, alpha];
    shadowed(ui, (cx - w / 2.0).floor(), glass::baseline(ui, top, scale), &title, white, scale, true);
    let mut y = top + glass::line(ui, scale) + 4.0;
    let gold = glass::rgba(240, 214, 150, alpha);
    match sub {
        Some(sub) if !sub.is_empty() => {
            // fy1 (rv4 H2): the subtitle at body weight (the thin one was lost on grass)
            let sw_ = glass::measure_bold(ui, sub, sub_scale);
            let lh = glass::line(ui, sub_scale);
            shadowed(ui, (cx - sw_ / 2.0).floor(), glass::baseline(ui, y, sub_scale), sub, gold, sub_scale, true);
            // gold rules either side of the subtitle, fading outwards
            let ry = (y + lh / 2.0).floor();
            let len = (w * 0.35).max(60.0);
            for side in [-1.0f32, 1.0] {
                let inner = cx + side * (sw_ / 2.0 + 14.0);
                let steps = 12;
                for k in 0..steps {
                    let f = k as f32 / steps as f32;
                    let x0 = inner + side * f * len;
                    let seg = Rect::new(x0.min(x0 + side * len / steps as f32), ry, len / steps as f32, 1.5);
                    glass::fill(ui, seg, glass::rgba(240, 214, 150, alpha * (1.0 - f)));
                }
            }
            y += lh;
        }
        _ => {
            // a single gold rule under the name
            let len = (w * 0.6).max(80.0);
            let steps = 16;
            for k in 0..steps {
                let f = (k as f32 + 0.5) / steps as f32;
                let fall = 1.0 - (2.0 * f - 1.0).abs();
                let seg = Rect::new(cx - len / 2.0 + k as f32 * len / steps as f32, y + 2.0, len / steps as f32, 1.5);
                glass::fill(ui, seg, glass::rgba(240, 214, 150, alpha * fall));
            }
        }
    }
    let _ = (y, gold);
}

/// A map's banner texts: the main title and the subtitle. kRO's own sign (mapInfo's `signName`) when the map has
/// one, else the display name split at its first comma ("Prontera, Capital of Rune Midgard")
pub fn titles(display: &str) -> (String, Option<String>) {
    match display.split_once(", ") {
        Some((main, sub)) => {
            let sub = sub.trim();
            let sub = sub.strip_prefix("the ").map_or(sub.to_string(), |s| format!("The {s}"));
            (main.trim().to_string(), Some(sub))
        }
        None => (display.trim().to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_name_splits_into_title_and_subtitle() {
        assert_eq!(titles("Prontera, Capital of Rune Midgard"), ("Prontera".into(), Some("Capital of Rune Midgard".into())));
        assert_eq!(titles("Izlude, the Satellite City"), ("Izlude".into(), Some("The Satellite City".into())));
        assert_eq!(titles("Prontera Field"), ("Prontera Field".into(), None));
        assert_eq!(banner_alpha(0.0), 0.0);
        assert_eq!(banner_alpha(1.2), 1.0);
        assert_eq!(banner_alpha(BANNER_SECS), 0.0);
    }
}
