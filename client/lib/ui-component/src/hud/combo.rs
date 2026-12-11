//! d43: a combo skill's slot (Taekwon kicks, Monk combos; `nostalre_game::combo_window`): faint while its window is
//! shut (pressing it then does nothing: the server drops it without a word), and while the window is open a warm
//! pulsing halo behind the slot, a pop as it opens, and a bar under it running down with the time left (bk: a faint
//! still ring and a grey bar while the last blow's act delay holds the next one back). Shared by
//! the touch arc (mobile.rs, touch.rs) and the controller bar (pad_bar.rs).
use super::style;
use nostalre_game::combo_window::ComboMark;
use nostalre_ui::draw;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// The icon's alpha while its window is shut
const WAITING_ALPHA: f32 = 0.42;
const HALO: [f32; 3] = [1.0, 0.62, 0.12];
const BAR: [f32; 3] = [1.0, 0.86, 0.32];

/// What the slot's icon is drawn at
pub(super) fn icon_alpha(mark: ComboMark) -> f32 {
    match mark {
        ComboMark::Waiting => WAITING_ALPHA,
        _ => 1.0,
    }
}

/// 0 to 1, three beats a second
fn pulse(age: f32) -> f32 {
    0.5 + 0.5 * (age * std::f32::consts::TAU * 3.0).sin()
}

/// Behind the slot `r` (corner `radius`; half its width for a round one): the open window's halo.
/// bk: while the last blow's act delay runs (`wait`: a press now waits in line and goes when it ends) a faint still
/// ring growing toward the halo; then the pop and the pulse: it lands now
pub(super) fn halo(ui: &mut UiFrame, r: Rect, radius: f32, mark: ComboMark, alpha: f32) {
    let ComboMark::Ready { wait, ready_age, .. } = mark else {
        return;
    };
    if wait > 0.0 {
        let g = 3.0 + 2.0 * (1.0 - (wait / 0.5).min(1.0));
        let rr = Rect::new(r.x - g, r.y - g, r.w + 2.0 * g, r.h + 2.0 * g);
        let c = [HALO[0], HALO[1], HALO[2], 0.3 * alpha];
        style::push_white(ui, draw::rounded_rect(rr.x, rr.y, rr.w, rr.h, radius + g, c));
        return;
    }
    // a pop as it can land (0.18 s), then the pulse
    let pop = (1.0 - ready_age / 0.18).clamp(0.0, 1.0);
    let p = pulse(ready_age);
    for (grow, a) in [(15.0, 0.22), (10.0, 0.38), (5.0, 0.7)] {
        let g = grow * (1.0 + 0.25 * p + 0.6 * pop);
        let rr = Rect::new(r.x - g, r.y - g, r.w + 2.0 * g, r.h + 2.0 * g);
        let c = [HALO[0], HALO[1], HALO[2], a * (0.55 + 0.45 * p) * alpha];
        style::push_white(ui, draw::rounded_rect(rr.x, rr.y, rr.w, rr.h, radius + g, c));
    }
}

/// Over the slot `r`: the time left as a bar along its bottom (bk: grey while the act delay runs, gold once a press
/// lands)
pub(super) fn timer(ui: &mut UiFrame, r: Rect, mark: ComboMark, alpha: f32) {
    let ComboMark::Ready { left, wait, .. } = mark else {
        return;
    };
    let h = (r.h * 0.09).max(4.0).floor();
    let w = (r.w * 0.78).floor();
    let x = (r.x + (r.w - w) / 2.0).floor();
    let y = (r.y + r.h + 3.0).floor();
    style::push_white(ui, draw::rounded_rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, h / 2.0 + 1.0, [0.02, 0.04, 0.1, 0.7 * alpha]));
    let fw = (w * left).max(h);
    let c = if wait > 0.0 { [0.62, 0.62, 0.66, alpha] } else { [BAR[0], BAR[1], BAR[2], alpha] };
    style::push_white(ui, draw::rounded_rect(x, y, fw, h, h / 2.0, c));
}

/// d44: over the slot `r` (round when `round`): its skill's delay as a dark sweep running out clockwise from the
/// top, with the seconds left; a press held back for it (`refused`, its age in seconds) flashes red with "Not ready" for REFUSED_SECS.
/// The touch arc, the bottom bar and the controller bar share it (the desktop bar has its own).
pub(super) fn delay(ui: &mut UiFrame, r: Rect, round: bool, cooldown: Option<(f32, f32)>, refused: Option<f32>, alpha: f32) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    if let Some((left, share)) = cooldown {
        let rad = r.w / 2.0;
        let sweep = share * std::f32::consts::TAU;
        let start = -std::f32::consts::FRAC_PI_2;
        let color = [0.02, 0.04, 0.1, 0.6 * alpha];
        if round {
            style::push_white(ui, pie(cx, cy, rad, start, sweep, color));
        } else {
            style::push_white(ui, draw::square_wedge_vertices(cx, cy, rad, start, sweep, color));
        }
        if left >= 0.35 {
            let text = if left >= 10.0 { format!("{left:.0}") } else { format!("{left:.1}") };
            let baseline = style::baseline(ui, cy - style::line(ui) / 2.0);
            style::text_outlined(
                ui,
                cx - style::measure_bold(ui, &text) / 2.0,
                baseline,
                &text,
                [1.0, 1.0, 1.0, alpha],
                [0.0, 0.0, 0.0, 0.8 * alpha],
            );
        }
    }
    if let Some(age) = refused {
        let t = (age / REFUSED_SECS).clamp(0.0, 1.0);
        let a = (1.0 - t) * alpha;
        let g = 3.0 + 4.0 * t.min(0.5) * 2.0;
        let rr = Rect::new(r.x - g, r.y - g, r.w + 2.0 * g, r.h + 2.0 * g);
        let radius = if round { rr.w / 2.0 } else { 6.0 + g };
        style::push_white(ui, draw::rounded_rect(rr.x, rr.y, rr.w, rr.h, radius, [1.0, 0.25, 0.2, 0.55 * a]));
        style::push_white(ui, draw::rounded_rect(r.x, r.y, r.w, r.h, if round { r.w / 2.0 } else { 6.0 }, [1.0, 0.2, 0.15, 0.35 * a]));
        // "Not ready" rising over the slot
        let text = "Not ready";
        let baseline = r.y - 6.0 - 10.0 * t;
        style::text_outlined(
            ui,
            cx - style::measure_bold(ui, text) / 2.0,
            baseline,
            text,
            [1.0, 0.85, 0.8, a],
            [0.25, 0.0, 0.0, 0.85 * a],
        );
    }
}

/// d44: how long a held-back press's flash lasts
pub const REFUSED_SECS: f32 = 1.2;

/// A filled circle's slice from `start` through `sweep` (radians, clockwise on screen)
fn pie(cx: f32, cy: f32, rad: f32, start: f32, sweep: f32, color: [f32; 4]) -> style::Mesh {
    use nostalre_renderer::ui_renderer::UiVertex;
    let n = ((sweep / std::f32::consts::TAU) * 48.0).ceil().max(2.0) as u32;
    let v = |x: f32, y: f32| UiVertex { position: [x, y], tex_coord: [0.5, 0.5], color };
    let mut verts = vec![v(cx, cy)];
    for k in 0..=n {
        let a = start + sweep * k as f32 / n as f32;
        verts.push(v(cx + rad * a.cos(), cy + rad * a.sin()));
    }
    let mut idx = Vec::with_capacity(3 * n as usize);
    for k in 1..=n {
        idx.extend_from_slice(&[0, k, k + 1]);
    }
    (verts, idx)
}
