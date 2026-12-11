//! d56b (mG-6's banner, moved to the HUD): a boss starting a long or dangerous cast. A large dark-red card in the
//! upper middle, drawn with the toasts after every window and the HUD's controls, so nothing covers it: the skill's
//! name large, "<boss> is casting" under it, a bar draining until the cast lands. Never takes a tap.
use crate::glass as g;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// What the client tells the HUD of the newest warned cast
#[derive(Debug, Clone, PartialEq)]
pub struct BossBanner {
    pub caster: String,
    pub skill: String,
    /// The cast's part done, 0..1
    pub progress: f32,
    /// 1 while the cast runs, fading to 0 after it
    pub alpha: f32,
    /// Seconds since the cast began (the rim's pulse)
    pub elapsed: f32,
}

/// The skill's name's scale (the toasts' body is 1.15)
const TITLE: f32 = 2.0;
const SUB: f32 = 1.2;

/// The card's size for `b`, its lines no wider than `max_w` (the name steps down, then is cut)
pub fn size(ui: &UiFrame, b: &BossBanner, max_w: f32) -> (f32, f32, f32) {
    let pad = 22.0;
    let room = (max_w - 2.0 * pad - mark_w(ui)).max(60.0);
    let scale = fit_scale(ui, &b.skill, room, TITLE);
    let title_w = g::measure_bold(ui, &b.skill, scale).min(room);
    let sub_w = g::measure(ui, &subtitle(b), sub_scale(ui, b, room)).min(room);
    let w = (2.0 * pad + mark_w(ui) + title_w.max(sub_w)).max(240.0_f32.min(max_w)).ceil();
    let h = (g::line(ui, scale) + g::line(ui, sub_scale(ui, b, room)) + 26.0).ceil();
    (w, h, scale)
}

/// "<boss> is casting"'s scale: SUB, smaller (to 0.75 of it) in a narrow card
fn sub_scale(ui: &UiFrame, b: &BossBanner, room: f32) -> f32 {
    for k in [1.0, 0.9, 0.82, 0.75] {
        if g::measure(ui, &subtitle(b), SUB * k) <= room {
            return SUB * k;
        }
    }
    SUB * 0.75
}

fn subtitle(b: &BossBanner) -> String {
    format!("{} is casting", b.caster)
}

/// The "!" medallion's room on the left
fn mark_w(ui: &UiFrame) -> f32 {
    (g::line(ui, TITLE) * 0.9).ceil() + 14.0
}

/// `scale`, or a smaller step (down to 0.6 of it) at which `text` fits `max` in bold
fn fit_scale(ui: &UiFrame, text: &str, max: f32, scale: f32) -> f32 {
    for k in [1.0, 0.9, 0.8, 0.7, 0.6] {
        if g::measure_bold(ui, text, scale * k) <= max {
            return scale * k;
        }
    }
    scale * 0.6
}

/// Draws the card at `top` centred on `cx`, no wider than `max_w`; returns its height
pub fn draw(ui: &mut UiFrame, b: &BossBanner, top: f32, cx: f32, max_w: f32) -> f32 {
    let a = b.alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return 0.0;
    }
    let (w, h, scale) = size(ui, b, max_w);
    let r = Rect::new((cx - w / 2.0).floor(), top.floor(), w, h);
    let red = g::rgba(236, 64, 48, 1.0);
    let pulse = 0.7 + 0.3 * (b.elapsed * 8.0).sin().abs();
    let radius = 14.0;
    // shadow, the pulsing red rim, the dark face
    g::push(ui, g::rounded(Rect::new(r.x, r.y + 4.0, r.w, r.h), radius, [0.0, 0.0, 0.0, 0.35 * a]));
    g::push(ui, g::rounded(g::inset(r, -3.0), radius + 3.0, [red[0], red[1], red[2], 0.95 * a * pulse]));
    g::push(ui, g::rounded_grad(r, radius, g::rgba(74, 14, 12, 0.94 * a), g::rgba(38, 6, 6, 0.94 * a)));
    // the "!" medallion
    let pad = 22.0;
    let m = (g::line(ui, TITLE) * 0.9).ceil();
    let mr = Rect::new(r.x + pad, r.y + ((r.h - m) / 2.0).floor(), m, m);
    g::push(ui, g::rounded(mr, m / 2.0, [red[0], red[1], red[2], a]));
    let bang_scale = TITLE * 0.85;
    let bw = g::measure_bold(ui, "!", bang_scale);
    g::text_bold(ui, (mr.x + (m - bw) / 2.0).floor(), g::baseline_in(ui, mr, bang_scale), "!", [1.0, 1.0, 1.0, a], bang_scale);
    // the skill large, who casts it under it
    let x = mr.x + m + 14.0;
    let room = r.x + r.w - pad - x;
    let title = g::fit_bold(ui, &b.skill, room, scale);
    let y = r.y + 9.0;
    g::text_bold(ui, x, g::baseline(ui, y, scale), &title, [1.0, 0.86, 0.36, a], scale);
    let ss = sub_scale(ui, b, room);
    let sub = g::fit(ui, &subtitle(b), room, ss);
    g::text(ui, x, g::baseline(ui, y + g::line(ui, scale) + 2.0, ss), &sub, [1.0, 0.9, 0.86, a], ss);
    // the time left until it lands, draining
    let left = (1.0 - b.progress).clamp(0.0, 1.0);
    let bar = Rect::new(r.x + radius, r.y + r.h - 7.0, (r.w - 2.0 * radius) * left, 4.0);
    if bar.w > 0.5 {
        g::push(ui, g::rounded(bar, 2.0, [red[0], red[1], red[2], a]));
    }
    h
}
