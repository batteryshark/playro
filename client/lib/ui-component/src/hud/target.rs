//! Top centre: the target frame (d27b, Diablo 3's elite bar), the same for touch and the controller, out of the
//! action. Line 1: the name, its level and a slim HP bar; line 2: what it is (element and level, race, size) in muted
//! tags and one verdict chip, how the attack meets it (element × size, green above 100%, red below). Its breakdown
//! (a tap on the frame, the controller's R3 held) drops down right under it and closes when the target changes or
//! dies. It fades in and out (about 150 ms), gives way to the area banner, keeps off the status card and the map.
use super::TargetInfo;
use super::style::{self, Trail};
use crate::glass as g;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const TOP: f32 = 10.0;
const MAX_W: f32 = 460.0;
// fx1 (rv1 A1, A2): never narrower than this (it was cut to 160 by the level-up pills)
const MIN_W: f32 = 260.0;
const PAD: f32 = 8.0;
const HP_H: f32 = 5.0;
const CAST_H: f32 = 3.0;
const FADE_SECS: f32 = 0.15;
// fx1 (rv1 A2): one spec for touch and the controller: the name at body size, the figures and tags larger
const TAG: f32 = 0.9;
const NAME: f32 = g::BODY;
/// The frame takes taps on touch: its breakdown
pub const FRAME_ID: WidgetId = WidgetId(7095);
/// The minimap's corner (the desktop HUD's)
const RIGHT_RESERVE: f32 = 220.0;
const EDGE_GAP: f32 = 24.0;

/// What the frame keeps between frames: its fade, the target it last showed (drawn while it fades out), the
/// target its breakdown is open for, the HP trail
#[derive(Debug, Default)]
pub struct Frame {
    alpha: f32,
    last: Option<TargetInfo>,
    open_for: Option<u32>,
    /// fx1 (rv1 D5): when the breakdown opened (it closes by itself after BREAKDOWN_SECS)
    opened_at: f32,
    clock: Option<f32>,
    pub trail: Trail,
    /// d38c: where the panel was drawn this frame and its fade (the renderer frosts the world behind it)
    pub backdrop: Option<(Rect, f32)>,
    /// d38d: when the target was lost (the panel holds `HOLD_SECS` before it fades), and since when a new target
    /// waits for its numbers (the old panel stays up to `READY_SECS` meanwhile)
    lost_at: Option<f32>,
    waiting: Option<(u32, f32)>,
}

/// d38d: a lost target's panel stays this long before it fades: the next target, picked as the last one dies, takes
/// it over without a fade out and in (playtest: the translucent back flickered while he fought, 1-3 times a second)
const HOLD_SECS: f32 = 0.35;
/// fx1 (rv1 D5): how long the matchup breakdown stays open
const BREAKDOWN_SECS: f32 = 6.0;
/// d38d: a new target is shown once its HP or matchup is in, or after this long (no pop of half a panel)
const READY_SECS: f32 = 0.2;
/// d38d: what the panel did on screen: swaps of the target it shows, and dips of its fade from full (for the
/// client's per-second frame line: panel=N)
/// d38d: the panel's events with their reasons (NOSTALRE_TRACE), taken and logged by the client
pub static PANEL_LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
fn panel_log(line: String) {
    if let Ok(mut log) = PANEL_LOG.lock()
        && log.len() < 64
    {
        log.push(line);
    }
}
fn panel_trace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NOSTALRE_TRACE").is_ok_and(|v| v == "1"))
}
pub static PANEL_EVENTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl Frame {
    /// Whether the breakdown is open (for whom)
    pub fn open_for(&self) -> Option<u32> {
        self.open_for
    }
}

/// The desktop HUD: from the party list's edge, the minimap's corner kept clear
pub fn build(ui: &mut UiFrame, target: Option<&TargetInfo>, frame: &mut Frame) -> Option<f32> {
    let right = ui.ctx.screen_width - RIGHT_RESERVE;
    build_from(ui, target, frame, super::party::RIGHT_EDGE + EDGE_GAP, right, false, false)
}

fn a(c: [f32; 4], alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * alpha]
}

/// The frame between `left` and `right` (the status card's and the map's edges); `banner`: the area banner is up
/// (the frame waits); `toggle`: the controller asked for the breakdown. Returns the bottom of what it drew.
pub(super) fn build_from(
    ui: &mut UiFrame,
    target: Option<&TargetInfo>,
    frame: &mut Frame,
    left: f32,
    right: f32,
    banner: bool,
    toggle: bool,
) -> Option<f32> {
    frame.backdrop = None;
    // the fade
    let now = ui.elapsed_secs;
    let dt = frame.clock.map_or(0.0, |c| (now - c).clamp(0.0, 0.1));
    frame.clock = Some(now);
    let shown = target.filter(|_| !banner);
    // d38d: the panel holds through a target's loss (HOLD_SECS) and swaps to the next one in place, once it has its
    // numbers; it fades only when there is no target for longer
    match shown {
        Some(t) => {
            frame.lost_at = None;
            let same = frame.last.as_ref().is_some_and(|l| l.id == t.id);
            let ready = t.hp_numbers.is_some() || t.matchup.is_some() || t.unit.hp.is_some();
            let waited = match frame.waiting {
                Some((id, since)) if id == t.id => now - since >= READY_SECS,
                _ => {
                    frame.waiting = Some((t.id, now));
                    false
                }
            };
            if same || ready || waited || frame.last.is_none() || frame.alpha <= 0.0 {
                if !same && frame.alpha > 0.0 {
                    PANEL_EVENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if panel_trace() {
                        panel_log(format!("swap {:?}->{} ready={ready} waited={waited}", frame.last.as_ref().map(|l| l.id % 10000), t.id % 10000));
                    }
                }
                frame.last = Some(t.clone());
                frame.waiting = None;
            }
        }
        None => {
            frame.waiting = None;
            frame.lost_at.get_or_insert(now);
        }
    }
    let holding = frame.lost_at.is_some_and(|at| now - at < HOLD_SECS) && frame.last.is_some();
    let shown_before = frame.last.as_ref().map(|l| l.id);
    let goal = if shown.is_some() || holding { 1.0 } else { 0.0 };
    let step = dt / FADE_SECS;
    let was_full = frame.alpha >= 1.0;
    // d38d: toward the goal, never past it. It was `goal > alpha ? up : down`: at full (goal 1, alpha 1) that went
    // down a step, the next frame up again, so a shown panel's backing beat between 100% and 89% every other frame
    // (playtest: "the transparency ... is actually flickering"), since d27b
    frame.alpha = if goal > frame.alpha { (frame.alpha + step).min(goal) } else { (frame.alpha - step).max(goal) };
    if was_full && frame.alpha < 1.0 {
        PANEL_EVENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if panel_trace() {
            panel_log(format!("dip a={:.2} shown={:?} last={:?} lost={:?} dt={dt:.3}", frame.alpha, shown.map(|t| t.id % 10000), frame.last.as_ref().map(|l| l.id % 10000), frame.lost_at.map(|l| now - l)));
        }
    }
    let _ = shown_before;
    // the breakdown closes when the target changes or is gone
    // fx1 (rv1 D5): nor does it stay up over the play area: closed after BREAKDOWN_SECS
    if frame.open_for.is_some() && (frame.open_for != shown.map(|t| t.id) || now - frame.opened_at >= BREAKDOWN_SECS) {
        frame.open_for = None;
    }
    if frame.alpha <= 0.0 {
        frame.last = None;
        return None;
    }
    let t = frame.last.clone()?;
    let alpha = frame.alpha;

    let sw = ui.ctx.screen_width;
    let room = (right - left).max(MIN_W);
    // fx1 (rv1 D1): a boss's frame is wider (60% of the screen where there is room)
    let share = if t.boss { 0.6 } else { 0.4 };
    let max_w = if t.boss { sw * 0.6 } else { MAX_W };
    let w = (sw * share).min(max_w).max(MIN_W).min(room).floor();
    let x = ((sw - w) / 2.0).floor().clamp(left, (right - w).max(left));
    let line = g::line(ui, NAME);
    let tag_line = g::line(ui, TAG);
    let casting = t.cast.as_ref();
    // fy1 (rv4 H6): the second row (the kind, a cast's name, the verdict) only once there is something to put in it
    // (by touch it was a blank dark band until the matchup came)
    let row2 = casting.is_some() || t.matchup.is_some();
    let h = (PAD + line + 2.0 + HP_H + if casting.is_some() { CAST_H + 2.0 } else { 0.0 } + if row2 { 5.0 + tag_line } else { 0.0 } + PAD).ceil();
    let r = Rect::new(x, TOP, w, h);
    frame.backdrop = Some((r, alpha));
    g::push(ui, g::rounded(Rect::new(r.x, r.y + 1.5, r.w, r.h), 10.0, [0.0, 0.0, 0.0, 0.25 * alpha]));
    g::push(ui, g::rounded(r, 10.0, [0.02, 0.04, 0.1, 0.62 * alpha]));
    let edge = if t.boss { g::rgba(255, 176, 96, 0.8) } else { g::rgba(240, 214, 150, 0.45) };
    g::push(ui, g::rounded(Rect::new(r.x + 10.0, r.y + r.h - 1.5, r.w - 20.0, 1.5), 0.75, a(edge, alpha)));
    // fx1 (rv1 D1): a boss's frame trimmed in gold all round
    if t.boss {
        g::push(ui, g::rounded_ring(r, 10.0, 2.0, a(g::rgba(232, 184, 80, 1.0), alpha)));
    }

    // touch: a tap on the frame opens / closes the breakdown
    let mut open = toggle;
    if !ui.ctx.pad_labels && t.matchup.is_some() && ui.interact(FRAME_ID, r).clicked() {
        open = true;
    }
    if open && shown.is_some() {
        frame.open_for = if frame.open_for == Some(t.id) { None } else { Some(t.id) };
        frame.opened_at = now;
    }

    // line 1: the name, its level, the HP's percent; the slim bar under it
    let (ix, iw) = (r.x + PAD + 2.0, r.w - 2.0 * PAD - 4.0);
    let mut y = r.y + PAD;
    let name_color = if t.boss { g::rgba(255, 196, 140, 1.0) } else { g::WHITE };
    // d27c: the HP as the server's numbers ("1,234 / 2,000") when it gave them, else the percent
    let pct = match t.hp_numbers {
        Some((hp, max)) => format!(
            "{} / {}",
            crate::helper::format::format_thousands(i64::from(hp)),
            crate::helper::format::format_thousands(i64::from(max))
        ),
        None => t.unit.hp.map(|hp| format!("{:.0}%", (hp * 100.0).clamp(0.0, 100.0))).unwrap_or_default(),
    };
    let pct_w = g::measure(ui, &pct, TAG);
    // fx1 (rv1 D1): a boss's HP as a share too (947,500 is hard to read as progress)
    let pct = match (t.boss, t.unit.hp) {
        (true, Some(hp)) if !pct.ends_with('%') => format!("{:.0}% · {pct}", (hp * 100.0).clamp(0.0, 100.0)),
        _ => pct,
    };
    let pct_w = g::measure(ui, &pct, TAG);
    let lv = t.level.map(|l| format!("Lv {l}")).unwrap_or_default();
    let lv = if t.boss { format!("BOSS · {lv}") } else { lv };
    let lv_w = if lv.is_empty() { 0.0 } else { g::measure(ui, &lv, TAG) + 8.0 };
    // kg: a name too long slides (marquee) instead of being cut
    let room = iw - lv_w - pct_w - 12.0;
    crate::marquee::glass_text(ui, crate::marquee::TARGET_NAME_ID, ix, g::baseline(ui, y, NAME), &t.unit.name, room, a(name_color, alpha), NAME, true);
    let nw = g::measure_bold(ui, &t.unit.name, NAME).min(room);
    let small_base = g::baseline(ui, y + (line - tag_line) * 0.6, TAG);
    if !lv.is_empty() {
        g::text(ui, ix + nw + 8.0, small_base, &lv, a(g::rgba(200, 210, 230, 1.0), alpha), TAG);
    }
    g::text(ui, ix + iw - pct_w, small_base, &pct, a(g::rgba(200, 210, 230, 1.0), alpha), TAG);
    y += line + 2.0;
    let hp = t.unit.hp.unwrap_or(1.0).clamp(0.0, 1.0);
    let trail = frame.trail.update(t.id, hp, now).clamp(0.0, 1.0);
    let bar = Rect::new(ix, y, iw, HP_H);
    g::push(ui, g::rounded(bar, HP_H / 2.0, [1.0, 1.0, 1.0, 0.14 * alpha]));
    if trail > hp {
        g::push(ui, g::rounded(Rect::new(bar.x, bar.y, (bar.w * trail).max(HP_H), HP_H), HP_H / 2.0, a(g::rgba(255, 220, 200, 0.75), alpha)));
    }
    if hp > 0.0 {
        g::push(ui, g::rounded_grad(Rect::new(bar.x, bar.y, (bar.w * hp).max(HP_H), HP_H), HP_H / 2.0, a(g::rgba(255, 120, 120, 1.0), alpha), a(g::rgba(196, 34, 44, 1.0), alpha)));
    }
    y += HP_H;
    if let Some(c) = casting {
        y += 2.0;
        let cb = Rect::new(ix, y, iw, CAST_H);
        g::push(ui, g::rounded(cb, 1.5, [1.0, 1.0, 1.0, 0.12 * alpha]));
        g::push(ui, g::rounded(Rect::new(cb.x, cb.y, (cb.w * c.progress().clamp(0.0, 1.0)).max(CAST_H), CAST_H), 1.5, a(g::rgba(255, 226, 140, 1.0), alpha)));
        y += CAST_H;
    }
    y += 5.0;

    // line 2: the tags (or the cast's name) muted, the verdict chip on the right
    let muted = a(g::rgba(178, 190, 214, 1.0), alpha);
    let chip_w = t.matchup.as_ref().filter(|m| verdict_label(m.total).is_some()).map_or(0.0, |m| chip_width(ui, m));
    let tags = match (casting, &t.matchup) {
        (Some(c), _) => format!("Casting {}", c.name),
        (None, Some(m)) => m.kind.clone(),
        (None, None) => String::new(),
    };
    if !tags.is_empty() {
        let tags = g::fit(ui, &tags, iw - chip_w - 10.0, TAG);
        g::text(ui, ix, g::baseline(ui, y, TAG), &tags, muted, TAG);
    }
    // fx1 (rv1 D2): no chip at a plain hit (100% was noise)
    if let Some(m) = t.matchup.as_ref().filter(|m| verdict_label(m.total).is_some()) {
        chip(ui, ix + iw - chip_w, y, m, alpha);
    }
    let mut bottom = r.y + r.h;

    // the breakdown, dropped down under the frame
    if frame.open_for == Some(t.id)
        && let Some(m) = &t.matchup
    {
        let lines: Vec<&String> = m.lines.iter().collect();
        let ph = (PAD + lines.len() as f32 * tag_line + PAD).ceil();
        // as wide as its text, under the frame's left: clear of what sits under the frame's right (the touch HUD's
        // level-up pills)
        let text_w = lines.iter().map(|l| g::measure(ui, l, TAG)).fold(0.0, f32::max);
        let p = Rect::new(r.x + 12.0, bottom + 4.0, (text_w + 2.0 * PAD + 4.0).ceil().min(r.w - 24.0), ph);
        g::push(ui, g::rounded(p, 8.0, [0.02, 0.04, 0.1, 0.58 * alpha]));
        let mut yy = p.y + PAD;
        for l in lines {
            g::text(ui, p.x + PAD + 2.0, g::baseline(ui, yy, TAG), l, a(g::rgba(226, 232, 244, 1.0), alpha), TAG);
            yy += tag_line;
        }
        bottom = p.y + p.h;
    }
    Some(bottom)
}

fn verdict_colour(total: i32) -> [f32; 4] {
    crate::palette::verdict(total, verdict_standard(total))
}

fn verdict_standard(total: i32) -> [f32; 4] {
    if total > 100 {
        g::rgba(52, 150, 72, 1.0)
    } else if total < 100 {
        g::rgba(184, 52, 52, 1.0)
    } else {
        g::rgba(96, 104, 124, 1.0)
    }
}

/// fx1 (rv1 D2): the verdict in words: "Weak ×1.5" (it takes more), "Resists ×0.5", "Immune"; none at a plain hit
pub fn verdict_label(total: i32) -> Option<String> {
    let k = format!("{:.2}", f64::from(total) / 100.0);
    let k = k.trim_end_matches('0').trim_end_matches('.');
    match total {
        100 => None,
        t if t <= 0 => Some("Immune".to_string()),
        t if t > 100 => Some(format!("Weak ×{k}")),
        _ => Some(format!("Resists ×{k}")),
    }
}

fn chip_width(ui: &UiFrame, m: &super::MatchupView) -> f32 {
    let lh = g::line(ui, TAG);
    let arrow = if m.total != 100 { (lh * 0.5).floor() + 4.0 } else { 0.0 };
    (12.0 + arrow + g::measure_bold(ui, &verdict_label(m.total).unwrap_or_default(), TAG) + 12.0).ceil()
}

/// "▲ 125%" on a green, red or grey pill (the combined element × size figure)
fn chip(ui: &mut UiFrame, x: f32, top: f32, m: &super::MatchupView, alpha: f32) {
    let lh = g::line(ui, TAG);
    let w = chip_width(ui, m);
    let r = Rect::new(x, top - 1.0, w, lh + 2.0);
    g::push(ui, g::rounded(r, r.h / 2.0, a(verdict_colour(m.total), 0.92 * alpha)));
    let mut cx = r.x + 12.0;
    let white = [1.0, 1.0, 1.0, alpha];
    if m.total != 100 {
        let s = (lh * 0.5).floor();
        let cy = top + lh * 0.52;
        let (p, q, o) = if m.total > 100 {
            ([cx + s / 2.0, cy - s * 0.45], [cx + s, cy + s * 0.4], [cx, cy + s * 0.4])
        } else {
            ([cx, cy - s * 0.4], [cx + s, cy - s * 0.4], [cx + s / 2.0, cy + s * 0.45])
        };
        g::push(ui, g::triangle(p, q, o, white));
        cx += s + 4.0;
    }
    g::text_bold(ui, cx, g::baseline(ui, top, TAG), &verdict_label(m.total).unwrap_or_default(), white, TAG);
}

#[cfg(test)]
mod tests {
    /// fx1 (rv1 D1): a boss's frame is wider than a Poring's (60% of the screen where there is room)
    #[test]
    fn a_boss_gets_a_wider_frame() {
        use nostalre_ui::state::StateCache;
        let t = |boss: bool| super::super::TargetInfo {
            id: if boss { 2 } else { 1 },
            unit: super::super::Unit { name: "Eddga".into(), hp: Some(1.0) },
            level: Some(65),
            boss,
            cast: None,
            target: None,
            matchup: None,
            hp_numbers: Some((947_500, 947_500)),
        };
        let width = |boss: bool| {
            let mut state = StateCache::new();
            let mut ctx = nostalre_ui::context::UiContext::new(1109.0, 587.0);
            let mut ui = nostalre_ui::test_support::test_frame(&mut ctx, &mut state);
            let mut frame = super::Frame::default();
            // it fades in over a few frames
            for k in 0..30 {
                ui.elapsed_secs = k as f32 * 0.05;
                super::build_from(&mut ui, Some(&t(boss)), &mut frame, 0.0, 1109.0, false, false);
            }
            frame.backdrop.map_or(0.0, |b| b.0.w)
        };
        let (plain, boss) = (width(false), width(true));
        assert!(boss > plain + 100.0, "boss {boss} vs plain {plain}");
        assert!(boss >= 1109.0 * 0.6 - 1.0);
    }

    #[test]
    fn verdict_colours_follow_the_figure() {
        assert_ne!(super::verdict_colour(125), super::verdict_colour(75));
        assert_eq!(super::verdict_colour(100), super::verdict_colour(100));
    }

    #[test]
    fn the_verdict_says_weak_or_resists_and_nothing_at_a_plain_hit() {
        assert_eq!(super::verdict_label(100), None);
        assert_eq!(super::verdict_label(150).as_deref(), Some("Weak ×1.5"));
        assert_eq!(super::verdict_label(125).as_deref(), Some("Weak ×1.25"));
        assert_eq!(super::verdict_label(200).as_deref(), Some("Weak ×2"));
        assert_eq!(super::verdict_label(50).as_deref(), Some("Resists ×0.5"));
        assert_eq!(super::verdict_label(0).as_deref(), Some("Immune"));
    }
}
