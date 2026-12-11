//! d28 (TODO 15e), d29 (TODO 17c): the quest tracker, Genshin's way: at the left edge about mid-height, between the
//! chat's lines and the stick (touch) or the card and the chat (controller). The tracked quest's name and its next
//! step (a hunt's count, else the first line of its summary) with an arrow and how far, wrapped over up to three
//! lines, never cut mid-word. It shows for a few seconds when the quest, its progress or the zone changes (and from
//! the View wheel's Quest slice), then folds to a small round icon; a tap on the icon opens it again, a tap on the
//! open card walks there, holding a finger on either untracks it (hidden until a quest is tracked again).
use crate::glass as g;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

/// The tracker takes taps (touch)
pub const TRACKER_ID: WidgetId = WidgetId(7100);

const S: f32 = 0.82;

/// What the client tracks this frame
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuestTracker {
    pub title: String,
    /// "Poring 3 / 10", else the summary's first line
    pub step: String,
    /// The way on screen to the target (radians, 0 = screen right, clockwise as y grows down) and cells to go
    pub arrow: Option<(f32, u32)>,
    /// The target is on another map: its name ("Prontera")
    pub elsewhere: Option<String>,
    /// mD: who the next step is with: the NPC to talk to ("Bartender"), a monster not named in the step
    pub who: Option<String>,
    /// d29: open (the card) or folded (the icon)
    pub expanded: bool,
    /// d29: the most lines the card may take (3; fewer where the band is short)
    pub max_lines: usize,
    /// d35: how far faded out (0 drawn fully, 1 gone): controller mode's peek fading
    pub fade: f32,
}

/// What a finger did to the tracker this frame
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrackerTaps {
    pub tap: bool,
    /// a finger held on it: untrack
    pub hold: bool,
}

fn way(t: &QuestTracker) -> Option<String> {
    // fx3 (rv3 W5): steps, not the engine's "cells"
    let cells = |n: u32| if n == 1 { "1 step".to_string() } else { format!("{n} steps") };
    // fx3 (rv3 F7): no "Visit the Criatura Academy · Criatura Academy": a name the step already says is left out
    let who = t.who.as_ref().filter(|w| !t.step.contains(w.as_str()));
    match (&who, &t.arrow, &t.elsewhere) {
        // d29: standing on it: "here"
        (None, Some((_, 0)), _) => Some("here".to_string()),
        (None, Some((_, n)), _) => Some(cells(*n)),
        // fx1 (rv1 G1): "Go to" (a bare "To" read as part of the step)
        (None, None, Some(map)) => Some(format!("Go to {map}")),
        // mD: who the step is with: "Bartender, here", "Bartender · 12 cells", "Bartender in Prontera"
        (Some(who), Some((_, 0)), _) => Some(format!("{who}, here")),
        (Some(who), Some((_, n)), _) => Some(format!("{who} · {}", cells(*n))),
        (Some(who), None, Some(map)) => Some(format!("{who} in {map}")),
        (Some(who), None, None) => Some((*who).clone()),
        _ => None,
    }
}

/// An arrowhead at (`x`, `cy`), `size` across, turned to `angle`
fn arrowhead(ui: &mut UiFrame, x: f32, cy: f32, size: f32, angle: f32, alpha: f32) {
    let cx = x + size / 2.0;
    let (dx, dy) = (angle.cos(), angle.sin());
    let (px, py) = (-dy, dx);
    let tip = [cx + dx * size * 0.55, cy + dy * size * 0.55];
    let a = [cx - dx * size * 0.45 + px * size * 0.4, cy - dy * size * 0.45 + py * size * 0.4];
    let b = [cx - dx * size * 0.45 - px * size * 0.4, cy - dy * size * 0.45 - py * size * 0.4];
    g::push(ui, g::triangle(tip, a, b, g::rgba(255, 214, 92, alpha)));
}

/// The card's lines in `w`: the title (bold) and the step with its way, wrapped, MAX_LINES in all, the last one
/// shortened at a word boundary when the text runs longer
fn lines(ui: &UiFrame, t: &QuestTracker, w: f32) -> Vec<(String, bool)> {
    let max_lines = t.max_lines.clamp(1, 3);
    let mut title: Vec<String> = g::wrap(ui, &t.title, w, S);
    title.truncate(if max_lines >= 3 { 2 } else { 1 });
    if title.len() == 1 && g::measure_bold(ui, &t.title, S) > w {
        title = vec![fit_words(ui, &t.title, w, S, true)];
    }
    let rest = match way(t) {
        Some(wy) => format!("{} · {wy}", t.step),
        None => t.step.clone(),
    };
    let room = max_lines.saturating_sub(title.len()).max(1);
    let mut step: Vec<String> = g::wrap(ui, &rest, w, S);
    if step.len() > room {
        let kept = step[..room - 1].to_vec();
        let tail = step[room - 1..].join(" ");
        step = kept;
        step.push(fit_words(ui, &tail, w, S, false));
    }
    if title.len() + step.len() > max_lines {
        title.truncate(max_lines.saturating_sub(step.len()));
    }
    title.into_iter().map(|l| (l, true)).chain(step.into_iter().map(|l| (l, false))).collect()
}

/// The open card's size in `w` columns
pub fn card_height(ui: &UiFrame, t: &QuestTracker, w: f32) -> f32 {
    let n = lines(ui, t, w - 34.0).len().max(1);
    (10.0 + n as f32 * g::line(ui, S)).ceil()
}

/// The folded icon's size
pub fn icon_size(ui: &UiFrame) -> f32 {
    // a controller does not tap it: smaller
    if ui.ctx.pad_labels { (g::line(ui, S) * 1.7).ceil() } else { ui.touch_min().max(44.0).ceil() }
}

/// Draws the tracker in `r`: the card when `t.expanded`, else the round icon
pub fn tracker(ui: &mut UiFrame, t: &QuestTracker, r: Rect) -> TrackerTaps {
    // d35: the peek's fade
    let a = (1.0 - t.fade).clamp(0.0, 1.0);
    let fa = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * a];
    // ta: the open card is two short lines (29 points tall on a phone): its tap area a finger tall, centred on it
    let resp = if ui.ctx.pad_labels { None } else { Some(ui.interact(TRACKER_ID, ui.touch_hit(r))) };
    // d56: a tap on a window over the tracker (the mail's fields) is the window's, not "take me there"
    let covered = ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y);
    let taps = TrackerTaps {
        tap: !covered && resp.as_ref().is_some_and(|r| r.clicked()),
        hold: !covered && resp.as_ref().is_some_and(|r| r.right_clicked()),
    };
    if !t.expanded {
        g::push(ui, g::rounded(r, r.w / 2.0, fa([0.02, 0.04, 0.1, 0.55])));
        g::push(ui, g::rounded(g::inset(r, 2.0), r.w / 2.0 - 2.0, fa(g::rgba(240, 214, 150, 0.35))));
        let mark = "!";
        let s = 1.3;
        let mw = g::measure_bold(ui, mark, s);
        g::text_bold(ui, (r.x + (r.w - mw) / 2.0).floor(), g::baseline_in(ui, r, s), mark, fa(g::rgba(255, 214, 92, 1.0)), s);
        return taps;
    }
    g::push(ui, g::rounded(r, 9.0, fa([0.02, 0.04, 0.1, 0.55])));
    g::push(ui, g::rounded(Rect::new(r.x + 3.0, r.y + 6.0, 2.5, r.h - 12.0), 1.25, fa(g::rgba(240, 214, 150, 0.9))));
    let lh = g::line(ui, S);
    let size = (lh * 0.7).floor();
    let x = r.x + 12.0;
    let tx = x + size + 6.0;
    let mut y = r.y + 5.0;
    let shown = lines(ui, t, r.x + r.w - 10.0 - tx);
    let first_step = shown.iter().position(|(_, bold)| !bold);
    for (i, (line, bold)) in shown.iter().enumerate() {
        if Some(i) == first_step {
            match t.arrow {
                Some((angle, cells)) if cells > 0 => arrowhead(ui, x, y + lh / 2.0, size, angle, a),
                _ => g::push(ui, g::rounded(Rect::new(x + size * 0.3, y + lh / 2.0 - size * 0.3, size * 0.6, size * 0.6), size * 0.3, fa(g::rgba(255, 214, 92, 1.0)))),
            }
        }
        if *bold {
            g::text_bold(ui, tx, g::baseline(ui, y, S), line, fa(g::rgba(255, 228, 160, 1.0)), S);
        } else {
            g::text(ui, tx, g::baseline(ui, y, S), line, fa(g::rgba(220, 228, 242, 1.0)), S);
        }
        y += lh;
    }
    taps
}

/// `text` cut to whole words that fit in `max` ("Soloing the Sphinx…"), "" when not one word fits
fn fit_words(ui: &UiFrame, text: &str, max: f32, s: f32, bold: bool) -> String {
    let width = |t: &str| if bold { g::measure_bold(ui, t, s) } else { g::measure(ui, t, s) };
    if width(text) <= max {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    for n in (1..words.len()).rev() {
        let cut = format!("{}…", words[..n].join(" ").trim_end_matches([',', '!', ':', '·']));
        if width(&cut) <= max {
            return cut;
        }
    }
    String::new()
}

/// mD: the "take me there" strip's id (a tap stops the walk)
pub const TRAVEL_ID: WidgetId = WidgetId(7101);

/// mD: a walk to somewhere under way ("take me there"), drawn as a strip in the upper middle
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TravelBanner {
    /// "To Payon"
    pub title: String,
    /// The next step: "via Prontera Field 08 · 4 maps away", "Talk to the Warper - Payon"
    pub step: String,
    /// The way on screen to the leg's end (radians, 0 = screen right, clockwise as y grows down) and cells to go
    pub arrow: Option<(f32, u32)>,
}

const TRAVEL_S: f32 = 0.86;

/// The strip's size for `b` at most `max_w` wide
pub fn travel_size(ui: &UiFrame, b: &TravelBanner, max_w: f32) -> (f32, f32) {
    let lh = g::line(ui, TRAVEL_S);
    let arrow = (lh * 1.6).floor();
    let close = if ui.ctx.pad_labels { 0.0 } else { ui.touch_min().max(44.0) };
    let text_w = g::measure_bold(ui, &b.title, TRAVEL_S).max(g::measure(ui, &travel_step(b), TRAVEL_S));
    let w = (12.0 + arrow + 10.0 + text_w + 10.0 + close).min(max_w).ceil();
    (w, (2.0 * lh + 12.0).max(close).ceil())
}

fn travel_step(b: &TravelBanner) -> String {
    match b.arrow {
        // fx3 (rv3 W5): steps, not cells
        Some((_, cells)) if cells > 0 && b.step.is_empty() => format!("{cells} steps"),
        Some((_, cells)) if cells > 0 => format!("{} · {cells} steps", b.step),
        _ => b.step.clone(),
    }
}

/// Draws the strip in `r`: the arrow (round dot when there), "To <place>" and the next step, and an ✕ (touch).
/// True when it was tapped (stop); rt: a tap on a window over it (the Journal's tabs, jx-a2) is the window's
pub fn travel_banner(ui: &mut UiFrame, b: &TravelBanner, r: Rect) -> bool {
    let tapped = !ui.ctx.pad_labels
        && ui.interact(TRAVEL_ID, r).clicked()
        && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y);
    g::push(ui, g::rounded(r, 12.0, [0.02, 0.04, 0.1, 0.62]));
    g::push(ui, g::rounded(g::inset(r, 1.5), 10.5, g::rgba(120, 190, 255, 0.18)));
    let lh = g::line(ui, TRAVEL_S);
    let size = (lh * 1.6).floor();
    let x = r.x + 12.0;
    let cy = r.y + r.h / 2.0;
    match b.arrow {
        Some((angle, cells)) if cells > 0 => arrowhead(ui, x, cy, size, angle, 1.0),
        _ => g::push(ui, g::rounded(Rect::new(x + size * 0.3, cy - size * 0.2, size * 0.4, size * 0.4), size * 0.2, g::rgba(255, 214, 92, 1.0))),
    }
    let close = if ui.ctx.pad_labels { 0.0 } else { ui.touch_min().max(44.0) };
    let tx = x + size + 10.0;
    let tw = (r.x + r.w - close - 6.0 - tx).max(20.0);
    let top = r.y + (r.h - 2.0 * lh) / 2.0;
    let title = fit_words(ui, &b.title, tw, TRAVEL_S, true);
    g::text_bold(ui, tx, g::baseline(ui, top, TRAVEL_S), &title, g::rgba(255, 228, 160, 1.0), TRAVEL_S);
    let step = fit_words(ui, &travel_step(b), tw, TRAVEL_S, false);
    g::text(ui, tx, g::baseline(ui, top + lh, TRAVEL_S), &step, g::rgba(220, 228, 242, 1.0), TRAVEL_S);
    if close > 0.0 {
        let c = Rect::new(r.x + r.w - close, r.y + (r.h - close) / 2.0, close, close);
        let (cx, cy, arm) = (c.x + c.w / 2.0, c.y + c.h / 2.0, (c.w * 0.16).floor());
        let ink = g::rgba(220, 228, 242, 0.9);
        g::push(ui, g::line_mesh([cx - arm, cy - arm], [cx + arm, cy + arm], 2.5, ink));
        g::push(ui, g::line_mesh([cx - arm, cy + arm], [cx + arm, cy - arm], 2.5, ink));
    }
    tapped
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    /// fx3 (rv3 F7): the card does not say the place twice
    #[test]
    fn a_name_the_step_says_is_not_repeated() {
        let mut t = QuestTracker { step: "Visit the Criatura Academy".into(), who: Some("Criatura Academy".into()), arrow: Some((0.0, 83)), ..Default::default() };
        assert_eq!(way(&t).as_deref(), Some("83 steps"));
        t.step = "Talk to the captain".into();
        t.who = Some("Captain Carocc".into());
        assert_eq!(way(&t).as_deref(), Some("Captain Carocc · 83 steps"));
    }

    fn tap_tracker(window_over: bool) -> TrackerTaps {
        const SHEET: WidgetId = WidgetId(3900);
        let sheet = Rect::new(0.0, 0.0, 600.0, 400.0);
        let r = Rect::new(8.0, 68.0, 200.0, 41.0);
        let t = QuestTracker { title: "Contract with Emily".into(), step: "Talk to Emily".into(), expanded: true, max_lines: 3, ..Default::default() };
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 100.0;
        ctx.mouse_y = 88.0;
        let z = if window_over { vec![SHEET] } else { Vec::new() };
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.compute_hovered_window(&z);
            tracker(&mut ui, &t, r);
            if window_over {
                ui.enter_window(SHEET, sheet);
            }
        }
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.compute_hovered_window(&z);
        tracker(&mut ui, &t, r)
    }

    fn tap_strip(window_over: bool) -> bool {
        const SHEET: WidgetId = WidgetId(3900);
        let sheet = Rect::new(0.0, 0.0, 600.0, 400.0);
        let r = Rect::new(150.0, 100.0, 300.0, 48.0);
        let b = TravelBanner { title: "To Prontera Field 6".into(), step: "On Prontera".into(), arrow: None };
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 300.0;
        ctx.mouse_y = 120.0;
        let z = if window_over { vec![SHEET] } else { Vec::new() };
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.compute_hovered_window(&z);
            travel_banner(&mut ui, &b, r);
            if window_over {
                ui.enter_window(SHEET, sheet);
            }
        }
        ctx.mouse_clicked = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.compute_hovered_window(&z);
        travel_banner(&mut ui, &b, r)
    }

    #[test]
    fn a_tap_on_the_travel_strip_stops_the_walk_but_not_through_a_sheet_over_it() {
        // rt (jx-a2): a tap on the Journal's Bestiary tab over the strip also hit its ✕ and stopped the walk
        assert!(tap_strip(false));
        assert!(!tap_strip(true));
    }

    #[test]
    fn a_tap_on_the_tracker_walks_there_but_not_through_a_window_over_it() {
        assert!(tap_tracker(false).tap);
        assert!(!tap_tracker(true).tap);
    }
}
