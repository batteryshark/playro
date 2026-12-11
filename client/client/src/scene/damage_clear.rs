//! pH: the floating damage and heal numbers keep off the HUD (the status card, the hotbar or the controller's bar,
//! the map, the target frame) and off the HP bars under the characters: a number whose box would cover one is moved
//! the least way that clears them all, staying on the screen.
use nostalre_ui::rect::Rect;

/// NOSTALRE_TRACE: a moved number is logged at most this often (ms)
const TRACE_EVERY_MS: u128 = 300;

/// NOSTALRE_TRACE: true at most once every TRACE_EVERY_MS
pub(crate) fn trace_due() -> bool {
    use std::sync::Mutex;
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return false };
    let due = last.is_none_or(|t| t.elapsed().as_millis() >= TRACE_EVERY_MS);
    if due {
        *last = Some(std::time::Instant::now());
    }
    due
}

/// Room kept between a number and what it keeps off
const MARGIN: f32 = 4.0;

/// The box round a number's quads (x, y, w, h each)
pub(crate) fn bounds(quads: impl Iterator<Item = (f32, f32, f32, f32)>) -> Option<Rect> {
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for (x, y, w, h) in quads {
        let (l, t, r, bt) = (x, y, x + w, y + h);
        b = Some(match b {
            None => (l, t, r, bt),
            Some((bl, bt0, br, bb)) => (bl.min(l), bt0.min(t), br.max(r), bb.max(bt)),
        });
    }
    b.map(|(l, t, r, bt)| Rect::new(l, t, r - l, bt - t))
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn moved(r: Rect, (dx, dy): (f32, f32)) -> Rect {
    Rect::new(r.x + dx, r.y + dy, r.w, r.h)
}

/// The least move of `number` (screen units) that leaves it clear of every rect of `keep_off` (each grown by a small
/// margin) and inside `screen` (w, h); (0, 0) when it is clear already or nothing clears it
pub(crate) fn clear_offset(number: Rect, keep_off: &[Rect], screen: (f32, f32)) -> (f32, f32) {
    let grown: Vec<Rect> = keep_off
        .iter()
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .map(|r| Rect::new(r.x - MARGIN, r.y - MARGIN, r.w + 2.0 * MARGIN, r.h + 2.0 * MARGIN))
        .collect();
    if !grown.iter().any(|r| overlaps(number, *r)) {
        return (0.0, 0.0);
    }
    // the moves that put an edge of the number against an edge of a rect, alone and paired (out of one corner)
    let mut xs = vec![0.0];
    let mut ys = vec![0.0];
    for r in &grown {
        xs.push(r.x - (number.x + number.w));
        xs.push(r.x + r.w - number.x);
        ys.push(r.y - (number.y + number.h));
        ys.push(r.y + r.h - number.y);
    }
    let on_screen = |r: Rect| r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= screen.0 && r.y + r.h <= screen.1;
    let mut best: Option<((f32, f32), f32)> = None;
    for &dx in &xs {
        for &dy in &ys {
            let cost = dx * dx + dy * dy;
            if best.is_some_and(|(_, c)| cost >= c) {
                continue;
            }
            let at = moved(number, (dx, dy));
            if on_screen(at) && !grown.iter().any(|r| overlaps(at, *r)) {
                best = Some(((dx, dy), cost));
            }
        }
    }
    best.map_or((0.0, 0.0), |(d, _)| d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f32, f32) = (800.0, 400.0);

    #[test]
    fn a_number_in_the_open_stays() {
        let n = Rect::new(300.0, 200.0, 40.0, 20.0);
        assert_eq!(clear_offset(n, &[Rect::new(0.0, 0.0, 100.0, 100.0)], SCREEN), (0.0, 0.0));
    }

    #[test]
    fn a_number_under_the_status_card_goes_the_short_way_out() {
        // the card in the top left; the number's top edge 10 inside its bottom
        let card = Rect::new(0.0, 0.0, 260.0, 100.0);
        let n = Rect::new(120.0, 90.0, 40.0, 20.0);
        let (dx, dy) = clear_offset(n, &[card], SCREEN);
        assert_eq!(dx, 0.0);
        assert_eq!(dy, 100.0 + MARGIN - 90.0);
    }

    #[test]
    fn a_number_on_the_hotbar_clears_it_and_the_bar_beside() {
        // the Attack cluster in the bottom right and an HP bar just above where it would go
        let cluster = Rect::new(600.0, 250.0, 200.0, 150.0);
        let bar = Rect::new(640.0, 222.0, 60.0, 10.0);
        let n = Rect::new(650.0, 260.0, 40.0, 20.0);
        let d = clear_offset(n, &[cluster, bar], SCREEN);
        let at = moved(n, d);
        for r in [cluster, bar] {
            assert!(!overlaps(at, r), "{at:?} still on {r:?}");
        }
        assert!(at.x >= 0.0 && at.y >= 0.0 && at.x + at.w <= SCREEN.0 && at.y + at.h <= SCREEN.1);
    }

    #[test]
    fn it_stays_on_the_screen() {
        // the map in the top right corner: up and right are off the screen, so left or down
        let map = Rect::new(640.0, 0.0, 160.0, 160.0);
        let n = Rect::new(700.0, 2.0, 40.0, 20.0);
        let at = moved(n, clear_offset(n, &[map], SCREEN));
        assert!(!overlaps(at, map));
        assert!(at.y >= 0.0 && at.x + at.w <= SCREEN.0);
    }

    #[test]
    fn bounds_cover_every_quad() {
        let b = bounds([(10.0, 5.0, 4.0, 6.0), (12.0, 2.0, 10.0, 4.0)].into_iter()).unwrap();
        assert_eq!((b.x, b.y, b.w, b.h), (10.0, 2.0, 12.0, 9.0));
        assert!(bounds(std::iter::empty()).is_none());
    }
}
