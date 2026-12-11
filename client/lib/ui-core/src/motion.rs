//! fy3 (rv4 M1): the interface's motion. Immediate-mode windows have no opening or closing state of their own, so a
//! surface marks where its drawing starts ([`UiFrame::motion`], with a key that stays the same while it is up) and
//! the frame, when it finishes, eases the marked draw calls in: the veil fades up, a sheet scales from 96% and
//! fades in, a small question scales from 92%, a docked dialog rises 12 units, a tab's body cross-fades. A key
//! that was drawn last frame and is not drawn now closes: its last drawing is replayed fading (and shrinking) out.
//! Settings › Comfort › Reduce motion makes every one a plain fade.
//!
//! A mark's drawing runs to the next mark (a [`Motion::Fade`] body is nested: it does not end the sheet around
//! it) or to a cut ([`UiFrame::motion_cut`]: what is drawn over every window, the toasts, stays still).
//!
//! The opening and closing of a sheet, a question and a docked dialog are also the interface's sound cues
//! ([`crate::cue`]).
use std::collections::HashMap;

use crate::draw::{DrawCall, TextureRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// The world dimmed behind a sheet: fades up over 120 ms
    Veil,
    /// A sheet: from 96% and clear to full over 140 ms; out over 100 ms
    Sheet,
    /// A small question over a sheet: from 92%
    Question,
    /// A dialog docked at the screen's foot (NPC talk): rises 12 units over 120 ms
    Rise,
    /// A tab's body: cross-fades over 80 ms (nested in its sheet)
    Fade,
}

impl Motion {
    pub fn in_ms(self) -> u64 {
        match self {
            Self::Veil | Self::Rise => 120,
            Self::Sheet | Self::Question => 140,
            Self::Fade => 80,
        }
    }

    pub fn out_ms(self) -> u64 {
        match self {
            Self::Fade => 80,
            _ => 100,
        }
    }

    fn from_scale(self) -> f32 {
        match self {
            Self::Sheet => 0.96,
            Self::Question => 0.92,
            _ => 1.0,
        }
    }

    fn rise(self) -> f32 {
        if self == Self::Rise { 12.0 } else { 0.0 }
    }

    /// The surfaces whose opening and closing are heard
    fn cued(self) -> bool {
        matches!(self, Self::Sheet | Self::Question | Self::Rise)
    }
}

/// Ease-out (cubic): quick at first, settling
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// (scale, rise in units, alpha) of `motion` `shown` of the way in (0 hidden, 1 fully shown); `reduce`: a plain fade
pub fn pose(motion: Motion, shown: f32, reduce: bool) -> (f32, f32, f32) {
    let e = shown.clamp(0.0, 1.0);
    if reduce {
        return (1.0, 0.0, e);
    }
    let s0 = motion.from_scale();
    (s0 + (1.0 - s0) * e, motion.rise() * (1.0 - e), e)
}

/// How far in `motion` is `ms` after it opened (eased)
pub fn shown_in(motion: Motion, ms: u64) -> f32 {
    ease_out(ms as f32 / motion.in_ms() as f32)
}

/// How far in `motion` still is `ms` after it closed (eased out: it leaves quickly)
pub fn shown_out(motion: Motion, ms: u64) -> f32 {
    1.0 - ease_out(ms as f32 / motion.out_ms() as f32)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub key: u64,
    /// None: a cut (what follows stays still)
    pub motion: Option<Motion>,
    pub from: usize,
}

struct Live {
    motion: Motion,
    opened_ms: u64,
    /// The key of the sheet a [`Motion::Fade`] body is in
    parent: Option<u64>,
    centre: (f32, f32),
    calls: Vec<DrawCall>,
}

struct Closing {
    key: u64,
    motion: Motion,
    closed_ms: u64,
    centre: (f32, f32),
    calls: Vec<DrawCall>,
}

/// What the motion remembers between frames (kept in the frame's state cache)
#[derive(Default)]
pub(crate) struct Memory {
    live: HashMap<u64, Live>,
    closing: Vec<Closing>,
}

/// Each mark's draw-call range: up to the next mark (a nested fade does not end a sheet) or cut
fn ranges(marks: &[Mark], len: usize) -> Vec<(usize, usize)> {
    marks
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let end = marks[i + 1..]
                .iter()
                .find(|n| m.motion == Some(Motion::Fade) || n.motion != Some(Motion::Fade))
                .map_or(len, |n| n.from);
            (m.from, end.max(m.from).min(len))
        })
        .collect()
}

fn vertices(call: &mut DrawCall) -> &mut [nostalre_renderer::ui_renderer::UiVertex] {
    match &mut call.vertices {
        nostalre_renderer::Vertices::Quad(q) => q,
        nostalre_renderer::Vertices::Mesh(m) => m,
    }
}

/// The middle of a range's first call (a sheet's shadow or panel): what it scales about
fn centre_of(calls: &[DrawCall], fallback: (f32, f32)) -> (f32, f32) {
    let Some(first) = calls.first() else { return fallback };
    let vs: &[nostalre_renderer::ui_renderer::UiVertex] = match &first.vertices {
        nostalre_renderer::Vertices::Quad(q) => q,
        nostalre_renderer::Vertices::Mesh(m) => m,
    };
    if vs.is_empty() {
        return fallback;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in vs {
        x0 = x0.min(v.position[0]);
        y0 = y0.min(v.position[1]);
        x1 = x1.max(v.position[0]);
        y1 = y1.max(v.position[1]);
    }
    ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
}

fn transform(calls: &mut [DrawCall], centre: (f32, f32), (scale, rise, alpha): (f32, f32, f32)) {
    if scale == 1.0 && rise == 0.0 && alpha >= 1.0 {
        return;
    }
    for call in calls {
        for v in vertices(call) {
            v.position = [
                centre.0 + (v.position[0] - centre.0) * scale,
                centre.1 + (v.position[1] - centre.1) * scale + rise,
            ];
            v.color[3] *= alpha;
        }
    }
}

/// Eases this frame's marked drawing in and replays what closed fading out. `now` the frame's clock (ms), `screen`
/// its size; returns the cues heard (sheets opened and closed)
pub(crate) fn apply(
    calls: &mut Vec<DrawCall>,
    marks: &[Mark],
    mem: &mut Memory,
    now: u64,
    reduce: bool,
    screen: (f32, f32),
) -> Vec<crate::cue::Cue> {
    let mut cues = Vec::new();
    let middle = (screen.0 / 2.0, screen.1 / 2.0);
    let spans = ranges(marks, calls.len());
    let mut seen: Vec<u64> = Vec::new();
    let mut opened: Vec<u64> = Vec::new();
    // the sheet around each fade (the last non-fade mark before it)
    let mut parent = None;
    let mut poses: Vec<(usize, usize, (f32, f32), (f32, f32, f32))> = Vec::new();
    for (m, &(from, end)) in marks.iter().zip(&spans) {
        let Some(motion) = m.motion else {
            parent = None;
            continue;
        };
        if motion != Motion::Fade {
            parent = Some(m.key);
        }
        if seen.contains(&m.key) {
            continue;
        }
        seen.push(m.key);
        mem.closing.retain(|c| c.key != m.key);
        let centre = if motion == Motion::Veil { middle } else { centre_of(&calls[from..end], middle) };
        let fresh = !mem.live.contains_key(&m.key);
        if fresh {
            opened.push(m.key);
            if motion.cued() {
                cues.push(crate::cue::Cue::Open);
            }
            // another tab's body in a sheet that was up already: the tab is heard (by touch, a pad's LB / RB, a script)
            if motion == Motion::Fade && parent.is_some_and(|p| !opened.contains(&p)) {
                cues.push(crate::cue::Cue::Tab);
            }
        }
        let live = mem.live.entry(m.key).or_insert_with(|| Live { motion, opened_ms: now, parent: None, centre, calls: Vec::new() });
        live.motion = motion;
        live.centre = centre;
        live.parent = if motion == Motion::Fade { parent } else { None };
        // what to replay should it close: the drawing as it is fully shown (a built texture's slot is this frame's)
        live.calls.clear();
        live.calls.extend(calls[from..end].iter().filter(|c| !matches!(c.texture, TextureRef::Inline(_))).cloned());
        let shown = shown_in(motion, now.saturating_sub(live.opened_ms));
        if shown < 1.0 {
            poses.push((from, end, centre, pose(motion, shown, reduce)));
        }
    }
    for (from, end, centre, p) in poses {
        transform(&mut calls[from..end], centre, p);
    }
    // what was up last frame and is not now closes
    let gone: Vec<u64> = mem.live.keys().copied().filter(|k| !seen.contains(k)).collect();
    for key in &gone {
        let live = mem.live.remove(key).expect("listed");
        // a tab's body leaving with its sheet: the sheet's replay has it already
        if live.motion == Motion::Fade && live.parent.is_some_and(|p| gone.contains(&p)) {
            continue;
        }
        if live.motion.cued() {
            cues.push(crate::cue::Cue::Close);
        }
        mem.closing.push(Closing { key: *key, motion: live.motion, closed_ms: now, centre: live.centre, calls: live.calls });
    }
    mem.closing.retain(|c| now.saturating_sub(c.closed_ms) < c.motion.out_ms());
    if !mem.closing.is_empty() {
        // replayed where the still drawing (the toasts) begins, else on top
        let at = marks.iter().find(|m| m.motion.is_none()).map_or(calls.len(), |m| m.from.min(calls.len()));
        let mut ghosts = Vec::new();
        for c in &mem.closing {
            let mut replay = c.calls.clone();
            transform(&mut replay, c.centre, pose(c.motion, shown_out(c.motion, now.saturating_sub(c.closed_ms)), reduce));
            ghosts.extend(replay);
        }
        calls.splice(at..at, ghosts);
    }
    cues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::quad_vertices;

    fn quad(x: f32) -> DrawCall {
        let (v, i) = quad_vertices(x, 0.0, 10.0, 10.0, [1.0, 1.0, 1.0, 1.0]);
        DrawCall { vertices: v.into(), indices: i.into(), texture: TextureRef::White }
    }

    fn alpha(c: &DrawCall) -> f32 {
        match &c.vertices {
            nostalre_renderer::Vertices::Quad(q) => q[0].color[3],
            nostalre_renderer::Vertices::Mesh(m) => m[0].color[3],
        }
    }

    #[test]
    fn a_sheet_eases_in_then_holds() {
        let mut mem = Memory::default();
        let marks = [Mark { key: 1, motion: Some(Motion::Sheet), from: 0 }];
        let mut calls = vec![quad(0.0)];
        let cues = apply(&mut calls, &marks, &mut mem, 1000, false, (100.0, 100.0));
        assert_eq!(cues, vec![crate::cue::Cue::Open]);
        assert_eq!(alpha(&calls[0]), 0.0);
        let mut calls = vec![quad(0.0)];
        apply(&mut calls, &marks, &mut mem, 1070, false, (100.0, 100.0));
        let a = alpha(&calls[0]);
        assert!(a > 0.5 && a < 1.0, "{a}");
        let mut calls = vec![quad(0.0)];
        let cues = apply(&mut calls, &marks, &mut mem, 1200, false, (100.0, 100.0));
        assert!(cues.is_empty());
        assert_eq!(alpha(&calls[0]), 1.0);
    }

    #[test]
    fn a_closed_sheet_fades_out_then_goes() {
        let mut mem = Memory::default();
        let marks = [Mark { key: 1, motion: Some(Motion::Sheet), from: 0 }];
        apply(&mut vec![quad(0.0)], &marks, &mut mem, 1000, false, (100.0, 100.0));
        apply(&mut vec![quad(0.0)], &marks, &mut mem, 1500, false, (100.0, 100.0));
        let mut calls = Vec::new();
        let cues = apply(&mut calls, &[], &mut mem, 1516, false, (100.0, 100.0));
        assert_eq!(cues, vec![crate::cue::Cue::Close]);
        assert_eq!(calls.len(), 1);
        let mut calls = Vec::new();
        apply(&mut calls, &[], &mut mem, 1566, false, (100.0, 100.0));
        let a = alpha(&calls[0]);
        assert!(a > 0.0 && a < 1.0, "{a}");
        let mut calls = Vec::new();
        apply(&mut calls, &[], &mut mem, 1640, false, (100.0, 100.0));
        assert!(calls.is_empty());
    }

    #[test]
    fn a_fade_is_nested_in_its_sheet_and_a_cut_ends_both() {
        let marks = [
            Mark { key: 1, motion: Some(Motion::Sheet), from: 0 },
            Mark { key: 2, motion: Some(Motion::Fade), from: 2 },
            Mark { key: 0, motion: None, from: 4 },
        ];
        assert_eq!(ranges(&marks, 6), vec![(0, 4), (2, 4), (4, 6)]);
        let marks = [
            Mark { key: 1, motion: Some(Motion::Sheet), from: 0 },
            Mark { key: 2, motion: Some(Motion::Question), from: 3 },
        ];
        assert_eq!(ranges(&marks, 5), vec![(0, 3), (3, 5)]);
    }

    #[test]
    fn reduce_motion_only_fades() {
        assert_eq!(pose(Motion::Sheet, 0.5, true), (1.0, 0.0, 0.5));
        let (s, r, a) = pose(Motion::Rise, 0.0, false);
        assert_eq!((s, r, a), (1.0, 12.0, 0.0));
        assert_eq!(pose(Motion::Question, 0.0, false).0, 0.92);
    }

    #[test]
    fn a_tab_changed_cross_fades_and_its_sheet_closing_replays_once() {
        let mut mem = Memory::default();
        let tab = |k| [Mark { key: 1, motion: Some(Motion::Sheet), from: 0 }, Mark { key: k, motion: Some(Motion::Fade), from: 1 }];
        let cues = apply(&mut vec![quad(0.0), quad(1.0)], &tab(10), &mut mem, 1000, false, (100.0, 100.0));
        assert_eq!(cues, vec![crate::cue::Cue::Open], "a sheet opening with its first tab: one cue");
        apply(&mut vec![quad(0.0), quad(1.0)], &tab(10), &mut mem, 1500, false, (100.0, 100.0));
        let mut calls = vec![quad(0.0), quad(1.0)];
        let cues = apply(&mut calls, &tab(11), &mut mem, 1516, false, (100.0, 100.0));
        assert_eq!(cues, vec![crate::cue::Cue::Tab], "a tab, not a sheet");
        // the new body fading in, the old one replayed fading out
        assert_eq!(calls.len(), 3);
        // the sheet closes: one replay (its body in it), not the body again
        apply(&mut vec![quad(0.0), quad(1.0)], &tab(11), &mut mem, 1700, false, (100.0, 100.0));
        let mut calls = Vec::new();
        apply(&mut calls, &[], &mut mem, 1716, false, (100.0, 100.0));
        assert_eq!(calls.len(), 2);
    }
}
