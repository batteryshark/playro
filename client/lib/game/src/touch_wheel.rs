//! tw (d57o): the wheel by touch (playtest: "on touch how do I access the radial menu"). The same wheel as the
//! controller's View wheel (pad_wheel.rs: its pages, submenus and `WheelNav`); this is where it sits on screen and
//! what fingers do on it.
//!
//! - **Hold Chat** (the landscape HUD's chat medallion, the portrait deck's Chat button) for [`HOLD_MS`]: the wheel
//!   opens. Still holding, **slide** toward a slice (the way you slide picks, as a stick would) and **let go** to
//!   pick it; slide back to the middle and let go to cancel. Let go **without sliding** and the wheel stays up.
//! - **Up (sticky)**: tap a slice (a submenu opens, a leaf is done and the wheel closes); tap the middle to go back
//!   (at the root: close); tap outside the ring to close; swipe left / right across it, or tap the small arrows by
//!   the page count, to turn a paged submenu (the emotes, the items).
//!
//! A tap of Chat is still the chat (on its lift now, so a hold can be told from a tap).
//!
//! Each slice's touch target is its whole sector of the ring (from the middle's edge to past the discs), not
//! only its disc: 45° wide on an eight-slice page, 30° on a twelve-slice one (`WheelGeom::hit`).

/// How long a finger stays on Chat before the wheel opens (the controller's one hold time, pad_layout::HOLD)
pub const HOLD_MS: u64 = 400;
/// How far (UI units) the finger slides from where the wheel opened before it points at a slice
pub const DRAG_DEAD: f32 = 28.0;
/// A swipe across the wheel turns its page: this far sideways (UI units), mostly sideways
pub const SWIPE: f32 = 56.0;
/// The ring's reach past the discs that still counts as the slice (UI units)
const OUTER_SLACK: f32 = 40.0;
/// The middle's edge, inside the discs (UI units)
const INNER_GAP: f32 = 8.0;
/// The page arrows' tap targets (UI units, square), either side of the page count
pub const ARROW: f32 = 48.0;
const ARROW_DX: f32 = 64.0;
/// Under the ring: the hint pill (its top `HINT_GAP` under the discs, `HINT_H` tall)
pub const HINT_GAP: f32 = 16.0;
pub const HINT_H: f32 = 28.0;
/// ta: room kept between the ring's discs and the area's edge, for a slice's submenu mark beside its disc (opened at
/// the landscape chat medallion, 10 units cut the mark beside Actions at the screen's left edge)
pub const EDGE_ROOM: f32 = 24.0;

/// Where the wheel is drawn: its centre, the discs' ring radius and their size (pad.rs `wheel` draws with these)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelGeom {
    pub cx: f32,
    pub cy: f32,
    pub rad: f32,
    pub disc: f32,
    /// Slices on the page shown
    pub n: usize,
}

/// What a point on the wheel is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelHit {
    Slice(usize),
    /// The middle: Back (at the root: close)
    Centre,
    PagePrev,
    PageNext,
    Outside,
}

impl WheelGeom {
    /// The wheel of `n` slices in the area `(x, y, w, h)` (UI units). `at`: where a finger opened it (touch): the
    /// wheel goes there, pulled in so it and its hint fit; None: the area's middle (the controller's place)
    pub fn new(n: usize, area: (f32, f32, f32, f32), at: Option<(f32, f32)>) -> Self {
        let many = n > 8;
        let rad = if many { 150.0 } else { 124.0 };
        let disc = if many { 56.0 } else { 64.0 };
        let (x, y, w, h) = area;
        let (mut cx, mut cy) = (x + w / 2.0, y + h / 2.0 - 10.0);
        if let Some((fx, fy)) = at {
            let m = rad + disc / 2.0 + EDGE_ROOM;
            let below = m + HINT_GAP + HINT_H;
            if w >= 2.0 * m {
                cx = fx.clamp(x + m, x + w - m);
            }
            if h >= m + below {
                cy = fy.clamp(y + m, y + h - below);
            }
        }
        Self { cx: cx.floor(), cy: cy.floor(), rad, disc, n }
    }

    /// The `i`th slice's disc centre (slice 0 at the top, clockwise)
    pub fn slice_centre(&self, i: usize) -> (f32, f32) {
        let a = i as f32 / self.n.max(1) as f32 * std::f32::consts::TAU;
        (self.cx + self.rad * a.sin(), self.cy - self.rad * a.cos())
    }

    /// The middle's radius: inside it is Back
    pub fn inner(&self) -> f32 {
        self.rad - self.disc / 2.0 - INNER_GAP
    }

    /// The ring's outer edge: past it is outside
    pub fn outer(&self) -> f32 {
        self.rad + self.disc / 2.0 + OUTER_SLACK
    }

    /// The page arrows' squares (x, y, w, h): previous, next, either side of the page count
    pub fn arrows(&self) -> [(f32, f32, f32, f32); 2] {
        let y = self.cy + 16.0 - ARROW / 2.0;
        [
            ((self.cx - ARROW_DX - ARROW / 2.0).floor(), y.floor(), ARROW, ARROW),
            ((self.cx + ARROW_DX - ARROW / 2.0).floor(), y.floor(), ARROW, ARROW),
        ]
    }

    /// The point (x, y) on the wheel; `paged`: the page has pages (the arrows are there)
    pub fn hit(&self, x: f32, y: f32, paged: bool) -> WheelHit {
        let (dx, dy) = (x - self.cx, y - self.cy);
        let r = (dx * dx + dy * dy).sqrt();
        if r < self.inner() {
            if paged {
                let [prev, next] = self.arrows();
                let inside = |(ax, ay, aw, ah): (f32, f32, f32, f32)| x >= ax && x < ax + aw && y >= ay && y < ay + ah;
                if inside(prev) {
                    return WheelHit::PagePrev;
                }
                if inside(next) {
                    return WheelHit::PageNext;
                }
            }
            return WheelHit::Centre;
        }
        if r > self.outer() || self.n == 0 {
            return WheelHit::Outside;
        }
        WheelHit::Slice(sector(dx, dy, self.n))
    }
}

/// The slice the way (dx, dy) points (y down; slice 0 at the top, clockwise): as `WheelNav::point`
pub fn sector(dx: f32, dy: f32, n: usize) -> usize {
    let a = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
    ((a / std::f32::consts::TAU * n as f32).round() as usize) % n.max(1)
}

/// A slide from where the wheel opened: the slice it points at, None inside [`DRAG_DEAD`]
pub fn direction(dx: f32, dy: f32, n: usize) -> Option<usize> {
    (n > 0 && (dx * dx + dy * dy).sqrt() > DRAG_DEAD).then(|| sector(dx, dy, n))
}

/// A finger as the wheel sees it (UI units)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPoint {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    /// Landed since the last frame
    pub landed: bool,
    /// Lifted since the last frame (still seen this frame)
    pub lifted: bool,
}

/// kbm: the mouse's own id as a finger on the wheel
pub const MOUSE_POINT: u64 = u64::MAX;

impl TouchPoint {
    /// kbm (playtest: "clicks on the wheel act as taps"): the mouse's left button as a finger: `was_down` last frame,
    /// `down` now, `pressed` this frame (a press and its release in one frame is a tap that landed and lifted); None
    /// while the button is up
    pub fn from_mouse(was_down: bool, down: bool, pressed: bool, x: f32, y: f32) -> Option<Self> {
        let lifted = (was_down || pressed) && !down;
        (down || lifted).then_some(Self { id: MOUSE_POINT, x, y, landed: pressed, lifted })
    }
}

/// What the fingers asked of the wheel this frame (the client does it to `WheelNav`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchWheelEvent {
    /// The pointer on this slice (None: on none)
    Point(Option<usize>),
    /// This slice picked: a submenu opens (the wheel stays), a leaf is done (it closes)
    Pick(usize),
    /// The same, picked by the hold's slide let go (the client ticks: a light haptic)
    Slid(usize),
    /// The middle: back a page, at the root close
    Back,
    Close,
    /// Turn a paged submenu's page by this
    Page(i32),
    /// The hold was let go without a slide: the wheel stays up for taps
    Stay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Gesture {
    /// The finger that held Chat, still down: it points by sliding
    Drag { id: u64, from: (f32, f32), moved: bool, last: (f32, f32), pointed: Option<usize> },
    /// Up for taps; a finger on it now: where it landed and what was there
    Sticky { press: Option<(u64, (f32, f32), WheelHit, (f32, f32))> },
}

/// The fingers on the touch wheel between frames
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchWheel {
    gesture: Gesture,
    /// Where it opened (the wheel is drawn there, `WheelGeom::new`'s `at`)
    pub at: Option<(f32, f32)>,
}

impl TouchWheel {
    /// Opened by a hold of the finger `id` at (x, y): it slides to point
    pub fn held(id: u64, x: f32, y: f32) -> Self {
        Self { gesture: Gesture::Drag { id, from: (x, y), moved: false, last: (x, y), pointed: None }, at: Some((x, y)) }
    }

    /// Up for taps (opened another way, or the hold let go)
    pub fn sticky(at: Option<(f32, f32)>) -> Self {
        Self { gesture: Gesture::Sticky { press: None }, at }
    }

    /// The finger that opened it is still sliding
    pub fn dragging(&self) -> bool {
        matches!(self.gesture, Gesture::Drag { .. })
    }

    /// The slide from where it opened, as a fraction of `reach` (for the thumb drawn in the middle)
    pub fn thumb(&self, reach: f32) -> Option<(f32, f32)> {
        match self.gesture {
            Gesture::Drag { from, last, .. } => {
                let (dx, dy) = (last.0 - from.0, last.1 - from.1);
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                let k = (len / reach).min(1.0) / len;
                Some((dx * k, dy * k))
            }
            Gesture::Sticky { .. } => None,
        }
    }

    /// One frame: the fingers now; `paged`: the page shown has pages
    pub fn frame(&mut self, g: &WheelGeom, paged: bool, fingers: &[TouchPoint]) -> Vec<TouchWheelEvent> {
        use TouchWheelEvent as E;
        let mut out = Vec::new();
        // a tap's id landing again while it was pressing: its lift was lost in the same frame; lift it where it was
        if let Gesture::Sticky { press: Some((pid, _, _, last)) } = self.gesture
            && fingers.iter().any(|f| f.id == pid && f.landed)
        {
            out.extend(self.frame(g, paged, &[TouchPoint { id: pid, x: last.0, y: last.1, landed: false, lifted: true }]));
            out.extend(self.frame(g, paged, fingers));
            return out;
        }
        match &mut self.gesture {
            Gesture::Drag { id, from, moved, last, pointed } => {
                // its id landing again is a new finger: the slide's lift was lost in the same frame (iOS reuses
                // ids): let go where it was last, then the new finger taps the wheel up
                let again = fingers.iter().any(|f| f.id == *id && f.landed);
                let f = fingers.iter().find(|f| f.id == *id && !f.landed);
                if let Some(f) = f {
                    *last = (f.x, f.y);
                }
                let now = direction(last.0 - from.0, last.1 - from.1, g.n);
                *moved |= now.is_some();
                if now != *pointed {
                    *pointed = now;
                    out.push(E::Point(now));
                }
                // let go (or the finger gone without its lift seen)
                if f.is_none_or(|f| f.lifted) {
                    out.push(match (now, *moved) {
                        (Some(i), _) => E::Slid(i),
                        (None, true) => E::Close,
                        (None, false) => E::Stay,
                    });
                    self.gesture = Gesture::Sticky { press: None };
                    if again {
                        out.extend(self.frame(g, paged, fingers));
                    }
                }
            }
            Gesture::Sticky { press } => {
                // the finger pressing, if it is still down; else a new one that landed
                if press.is_some_and(|(id, ..)| !fingers.iter().any(|f| f.id == id)) {
                    *press = None;
                }
                if press.is_none()
                    && let Some(f) = fingers.iter().find(|f| f.landed)
                {
                    let hit = g.hit(f.x, f.y, paged);
                    *press = Some((f.id, (f.x, f.y), hit, (f.x, f.y)));
                    if let WheelHit::Slice(i) = hit {
                        out.push(E::Point(Some(i)));
                    }
                }
                if let Some((id, start, first, last)) = press.as_mut()
                    && let Some(f) = fingers.iter().find(|f| f.id == *id)
                {
                    let before = g.hit(last.0, last.1, paged);
                    *last = (f.x, f.y);
                    let hit = g.hit(f.x, f.y, paged);
                    // the pointer follows the finger over the slices
                    if hit != before
                        && let WheelHit::Slice(i) = hit
                    {
                        out.push(E::Point(Some(i)));
                    }
                    if f.lifted {
                        let (dx, dy) = (f.x - start.0, f.y - start.1);
                        let swipe = paged && dx.abs() >= SWIPE && dx.abs() > 1.5 * dy.abs();
                        let ev = if swipe {
                            // a swipe left brings the next page in, as a book's
                            Some(E::Page(if dx < 0.0 { 1 } else { -1 }))
                        } else {
                            match (hit, *first) {
                                (WheelHit::Slice(i), _) => Some(E::Pick(i)),
                                (WheelHit::Centre, WheelHit::Centre) => Some(E::Back),
                                (WheelHit::PagePrev, WheelHit::PagePrev) => Some(E::Page(-1)),
                                (WheelHit::PageNext, WheelHit::PageNext) => Some(E::Page(1)),
                                (WheelHit::Outside, WheelHit::Outside) => Some(E::Close),
                                // pressed one thing and let go on another: nothing
                                _ => None,
                            }
                        };
                        out.extend(ev);
                        *press = None;
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchWheelEvent as E;

    /// A landscape iPhone in UI units (the sims log 1167 x 603)
    const SCREEN: (f32, f32, f32, f32) = (0.0, 0.0, 1167.0, 603.0);

    fn at(id: u64, x: f32, y: f32) -> TouchPoint {
        TouchPoint { id, x, y, landed: false, lifted: false }
    }
    fn down(id: u64, x: f32, y: f32) -> TouchPoint {
        TouchPoint { landed: true, ..at(id, x, y) }
    }
    fn up(id: u64, x: f32, y: f32) -> TouchPoint {
        TouchPoint { lifted: true, ..at(id, x, y) }
    }

    /// A tap: lands, then lifts, on the frame after
    fn tap(w: &mut TouchWheel, g: &WheelGeom, paged: bool, x: f32, y: f32) -> Vec<TouchWheelEvent> {
        let mut out = w.frame(g, paged, &[down(9, x, y)]);
        out.extend(w.frame(g, paged, &[up(9, x, y)]));
        out
    }

    #[test]
    fn a_mouse_click_is_a_tap() {
        let g = WheelGeom::new(8, SCREEN, None);
        let (x, y) = g.slice_centre(3);
        let mut w = TouchWheel::sticky(None);
        // the button up: no finger
        assert_eq!(TouchPoint::from_mouse(false, false, false, x, y), None);
        // pressed, then let go the next frame
        let press = TouchPoint::from_mouse(false, true, true, x, y).unwrap();
        assert!(press.landed && !press.lifted);
        let mut out = w.frame(&g, false, &[press]);
        let lift = TouchPoint::from_mouse(true, false, false, x, y).unwrap();
        assert!(lift.lifted && !lift.landed);
        out.extend(w.frame(&g, false, &[lift]));
        assert!(out.contains(&TouchWheelEvent::Pick(3)), "{out:?}");
        // pressed and let go within one frame
        let mut w = TouchWheel::sticky(None);
        let quick = TouchPoint::from_mouse(false, false, true, x, y).unwrap();
        assert!(quick.landed && quick.lifted);
        assert!(w.frame(&g, false, &[quick]).contains(&TouchWheelEvent::Pick(3)));
        // a click outside the wheel closes it
        let mut w = TouchWheel::sticky(None);
        let out = w.frame(&g, false, &[TouchPoint::from_mouse(false, false, true, 2.0, 2.0).unwrap()]);
        assert!(out.contains(&TouchWheelEvent::Close), "{out:?}");
    }

    #[test]
    fn every_slice_is_hit_on_its_disc_and_around_it() {
        for n in [4, 5, 7, 8, 12] {
            let g = WheelGeom::new(n, SCREEN, None);
            for i in 0..n {
                let (x, y) = g.slice_centre(i);
                assert_eq!(g.hit(x, y, false), WheelHit::Slice(i), "{n} slices: disc {i}");
                // past the disc's edge, outward and to either side, still the slice: the sector is the target
                let (ux, uy) = ((x - g.cx) / g.rad, (y - g.cy) / g.rad);
                let o = g.disc / 2.0 + 20.0;
                assert_eq!(g.hit(x + ux * o, y + uy * o, false), WheelHit::Slice(i), "{n}: beyond {i}");
                let (px, py) = (-uy, ux);
                let side = (g.disc / 2.0 + 4.0).min(g.rad * (std::f32::consts::PI / n as f32).tan() * 0.9);
                assert_eq!(g.hit(x + px * side, y + py * side, false), WheelHit::Slice(i), "{n}: beside {i}");
                assert_eq!(g.hit(x - px * side, y - py * side, false), WheelHit::Slice(i), "{n}: beside {i}");
            }
        }
    }

    /// Touch-sized: each slice's target is at least 44 points across at the discs' ring, on a phone's UI unit
    /// (1206 pixels over 603 units: 0.67 pt a unit, so 66 units)
    #[test]
    fn the_slices_targets_are_touch_sized() {
        for n in [8, 12] {
            let g = WheelGeom::new(n, SCREEN, None);
            let arc = std::f32::consts::TAU * g.rad / n as f32;
            assert!(arc >= 66.0, "{n} slices: {arc} wide");
            assert!(g.outer() - g.inner() >= 66.0, "{n} slices: {} deep", g.outer() - g.inner());
        }
    }

    #[test]
    fn the_middle_is_back_and_far_is_outside_and_the_arrows_only_when_paged() {
        let g = WheelGeom::new(12, SCREEN, None);
        assert_eq!(g.hit(g.cx, g.cy, true), WheelHit::Centre);
        assert_eq!(g.hit(g.cx + g.outer() + 2.0, g.cy, true), WheelHit::Outside);
        assert_eq!(g.hit(5.0, 5.0, true), WheelHit::Outside);
        let [prev, next] = g.arrows();
        let mid = |r: (f32, f32, f32, f32)| (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
        assert_eq!(g.hit(mid(prev).0, mid(prev).1, true), WheelHit::PagePrev);
        assert_eq!(g.hit(mid(next).0, mid(next).1, true), WheelHit::PageNext);
        assert_eq!(g.hit(mid(next).0, mid(next).1, false), WheelHit::Centre, "no arrows on a page without pages");
        // the arrows lie inside the middle, clear of the discs
        for r in [prev, next] {
            for (x, y) in [(r.0, r.1), (r.0 + r.2, r.1), (r.0, r.1 + r.3), (r.0 + r.2, r.1 + r.3)] {
                assert!(((x - g.cx).powi(2) + (y - g.cy).powi(2)).sqrt() < g.inner(), "arrow corner {x},{y}");
            }
        }
    }

    #[test]
    fn opened_at_a_corner_it_is_pulled_on_screen_landscape_and_portrait() {
        // landscape: the chat medallion bottom left
        let g = WheelGeom::new(8, SCREEN, Some((40.0, 600.0)));
        assert!(g.cx - g.rad - g.disc / 2.0 >= 0.0 && g.cy - g.rad - g.disc / 2.0 >= 0.0);
        assert!(g.cy + g.rad + g.disc / 2.0 + HINT_GAP + HINT_H <= 603.0);
        // the twelve-slice page too
        let g = WheelGeom::new(12, SCREEN, Some((40.0, 600.0)));
        assert!(g.cy + g.rad + g.disc / 2.0 + HINT_GAP + HINT_H <= 603.0 && g.cx - g.rad - g.disc / 2.0 >= 0.0);
        // portrait: the game's part above the deck (603 x 583, as the sims log); the deck's Chat below it: the wheel stays in the
        // game's part
        let game = (0.0, 0.0, 603.0, 583.0);
        for n in [8, 12] {
            let g = WheelGeom::new(n, game, Some((420.0, 700.0)));
            assert!(g.cy + g.rad + g.disc / 2.0 + HINT_GAP + HINT_H <= 583.0, "{n}: in the game's part");
            assert!(g.cx - g.rad - g.disc / 2.0 >= 0.0 && g.cx + g.rad + g.disc / 2.0 <= 603.0, "{n}: across");
        }
        // ta: the discs keep EDGE_ROOM from the left edge (a submenu's mark sits beside its disc)
        for n in [8, 12] {
            let g = WheelGeom::new(n, SCREEN, Some((40.0, 600.0)));
            assert!(g.cx - g.rad - g.disc / 2.0 >= EDGE_ROOM - 1.0, "{n}: room left of the ring");
        }
        // in the middle of a big screen it stays where the finger is
        let g = WheelGeom::new(8, SCREEN, Some((700.0, 330.0)));
        assert_eq!((g.cx, g.cy), (700.0, 330.0));
    }

    #[test]
    fn hold_slide_up_and_let_go_picks_the_top_slice() {
        let g = WheelGeom::new(8, SCREEN, Some((60.0, 600.0)));
        let mut w = TouchWheel::held(1, 60.0, 600.0);
        assert!(w.frame(&g, false, &[at(1, 61.0, 598.0)]).is_empty(), "a wobble points at nothing");
        assert_eq!(w.frame(&g, false, &[at(1, 60.0, 560.0)]), [E::Point(Some(0))]);
        // on to the right: slice 2
        assert_eq!(w.frame(&g, false, &[at(1, 110.0, 600.0)]), [E::Point(Some(2))]);
        assert_eq!(w.frame(&g, false, &[up(1, 110.0, 600.0)]), [E::Slid(2)]);
        assert!(!w.dragging(), "after the pick it waits for taps (a submenu stays up)");
    }

    #[test]
    fn a_hold_let_go_without_a_slide_stays_and_a_slide_back_cancels() {
        let g = WheelGeom::new(8, SCREEN, Some((60.0, 600.0)));
        let mut w = TouchWheel::held(1, 60.0, 600.0);
        assert_eq!(w.frame(&g, false, &[up(1, 62.0, 601.0)]), [E::Stay]);
        let mut w = TouchWheel::held(1, 60.0, 600.0);
        w.frame(&g, false, &[at(1, 60.0, 540.0)]);
        assert_eq!(w.frame(&g, false, &[up(1, 60.0, 595.0)]), [E::Point(None), E::Close]);
        // the finger gone without its lift seen counts as let go where it was last
        let mut w = TouchWheel::held(1, 60.0, 600.0);
        w.frame(&g, false, &[at(1, 120.0, 600.0)]);
        assert_eq!(w.frame(&g, false, &[]), [E::Slid(2)]);
    }

    /// The sims' synthetic touches (and iOS) reuse a finger's id: the slide's lift and the next tap's landing can
    /// come in one frame. The slide is let go where it was, and the tap is a tap
    #[test]
    fn the_holds_id_landing_again_is_a_lift_then_a_tap() {
        let g = WheelGeom::new(8, SCREEN, None);
        let mut w = TouchWheel::held(1, 60.0, 600.0);
        w.frame(&g, false, &[at(1, 61.0, 600.0)]);
        let (x, y) = g.slice_centre(5);
        assert_eq!(w.frame(&g, false, &[down(1, x, y)]), [E::Stay, E::Point(Some(5))]);
        assert_eq!(w.frame(&g, false, &[up(1, x, y)]), [E::Pick(5)]);
        // and a tap's lift lost under the next tap's landing: the first is picked, the second pressed
        let mut w = TouchWheel::sticky(None);
        let (a, b) = (g.slice_centre(2), g.slice_centre(6));
        w.frame(&g, false, &[down(1, a.0, a.1)]);
        assert_eq!(w.frame(&g, false, &[down(1, b.0, b.1)]), [E::Pick(2), E::Point(Some(6))]);
    }

    #[test]
    fn sticky_taps_pick_go_back_close_and_turn_pages() {
        let g = WheelGeom::new(12, SCREEN, None);
        let mut w = TouchWheel::sticky(None);
        let (x, y) = g.slice_centre(3);
        assert_eq!(tap(&mut w, &g, true, x, y), [E::Point(Some(3)), E::Pick(3)]);
        assert_eq!(tap(&mut w, &g, true, g.cx, g.cy - 20.0), [E::Back]);
        assert_eq!(tap(&mut w, &g, true, 3.0, 3.0), [E::Close]);
        let [prev, next] = g.arrows();
        assert_eq!(tap(&mut w, &g, true, next.0 + 10.0, next.1 + 10.0), [E::Page(1)]);
        assert_eq!(tap(&mut w, &g, true, prev.0 + 10.0, prev.1 + 10.0), [E::Page(-1)]);
        // a swipe left over the ring: the next page; right: the previous; not on a page without pages
        let swipe = |w: &mut TouchWheel, paged: bool, dx: f32| {
            let mut out = w.frame(&g, paged, &[down(4, g.cx + 40.0, g.cy - 30.0)]);
            out.extend(w.frame(&g, paged, &[at(4, g.cx + 40.0 + dx / 2.0, g.cy - 30.0)]));
            out.extend(w.frame(&g, paged, &[up(4, g.cx + 40.0 + dx, g.cy - 28.0)]));
            out
        };
        assert_eq!(swipe(&mut w, true, -90.0), [E::Page(1)]);
        // (a swipe may pass over a slice: it points there, and picks nothing)
        let right = swipe(&mut w, true, 90.0);
        assert_eq!(right.last(), Some(&E::Page(-1)));
        assert!(!right.iter().any(|e| matches!(e, E::Pick(_))));
        assert!(!swipe(&mut w, false, -90.0).contains(&E::Page(1)));
    }

    #[test]
    fn a_press_slid_from_the_middle_out_does_nothing_and_a_slide_over_slices_follows() {
        let g = WheelGeom::new(8, SCREEN, None);
        let mut w = TouchWheel::sticky(None);
        // landed in the middle, let go outside: neither Back nor Close
        w.frame(&g, false, &[down(2, g.cx, g.cy)]);
        assert!(w.frame(&g, false, &[up(2, 4.0, 4.0)]).is_empty());
        // landed on slice 0, slid to slice 1, let go: slice 1
        let (a, b) = (g.slice_centre(0), g.slice_centre(1));
        assert_eq!(w.frame(&g, false, &[down(3, a.0, a.1)]), [E::Point(Some(0))]);
        assert_eq!(w.frame(&g, false, &[at(3, b.0, b.1)]), [E::Point(Some(1))]);
        assert_eq!(w.frame(&g, false, &[up(3, b.0, b.1)]), [E::Pick(1)]);
    }
}
