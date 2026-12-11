//! mv (playtest, d57g: "In Clock Tower ... my character briefly drops down onto that cell, and when I let go of the
//! stick I jump back up"): the drawn place of a walk the client draws itself (the stick's prediction, move_lab.rs)
//! kept to cells the server's walk could be on. gat cells are 2D: a walkway over a lower floor is a row of walkable
//! cells, a row of blocked ones (the rail, carrying the other terrace's height) and the lower floor's walkable cells.
//! A drawn place moved freely (the reconciliation's pulls toward the server's line and place) could round into the
//! rail cell or across it, and the sprite takes the height of the cell it rounds into: drawn down there while the
//! server's character stayed up, back up when the stick was let go and the server's place took over.
//!
//! The rule is rAthena's for one step of a path (path.cpp): the next cell must be passable, and a diagonal step
//! needs both straight cells beside it passable too (no corner cut).

/// One step of the server's walk from cell `from` to the 8-neighbour `to` (or the same cell): `to` walkable, and a
/// diagonal step with both straight neighbours walkable. More than one cell apart: false.
pub fn step_ok(walkable: &impl Fn(i32, i32) -> bool, from: (i32, i32), to: (i32, i32)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs() > 1 || dy.abs() > 1 {
        return false;
    }
    if (dx, dy) == (0, 0) {
        return true;
    }
    if !walkable(to.0, to.1) {
        return false;
    }
    dx == 0 || dy == 0 || (walkable(from.0 + dx, from.1) && walkable(from.0, from.1 + dy))
}

/// The cell a drawn place stands on (as the sprite and its height take it: the nearest cell centre)
pub fn cell_of(p: (f32, f32)) -> (i32, i32) {
    (p.0.round() as i32, p.1.round() as i32)
}

/// Sub-steps are at most this long (cells), so no cell is skipped
const SUB_STEP: f32 = 0.25;

/// The drawn place moved from `from` toward `to`, cell change by cell change, only by steps the server's walk could
/// take (`step_ok`). A step that can't is slid along the axis that can (a wall, a rail, a corner), else the move ends
/// there. A drawn place already on a cell the server could not be on (nothing should put it there) moves freely, so
/// it can get back.
pub fn constrain_move(walkable: &impl Fn(i32, i32) -> bool, from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    if !walkable(cell_of(from).0, cell_of(from).1) {
        return to;
    }
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return to;
    }
    let n = (len / SUB_STEP).ceil().max(1.0) as usize;
    let (sx, sy) = (dx / n as f32, dy / n as f32);
    let mut p = from;
    let mut free = true;
    for i in 0..n {
        let c = cell_of(p);
        let q = if free && i + 1 == n { to } else { (p.0 + sx, p.1 + sy) };
        if step_ok(walkable, c, cell_of(q)) {
            p = q;
            continue;
        }
        free = false;
        // slide: the part of the sub-step that keeps to a step the server could take
        let along_x = (q.0, p.1);
        let along_y = (p.0, q.1);
        if sx.abs() > 1e-6 && step_ok(walkable, c, cell_of(along_x)) {
            p = along_x;
        } else if sy.abs() > 1e-6 && step_ok(walkable, c, cell_of(along_y)) {
            p = along_y;
        } else {
            break;
        }
    }
    p
}

/// A stop cell counts as near when the server's character can walk there in at most this many steps more than the
/// straight count (a step around a corner)
pub const STOP_DETOUR: usize = 2;

/// The stick let go: the cell the walk ends on. The cell half a cell ahead of the drawn place along the way (`unit`)
/// when the drawn cell steps onto it (`step_ok`), else the drawn cell. Either only when the server's character, at (or
/// heading into) `server`, gets there by a short walk: `path_len` (its path's steps, None: no path) at most the
/// straight count plus `STOP_DETOUR`. Neither: `server` (it ends where it is; the drawn character goes back there
/// instead of being drawn somewhere the server will not walk).
pub fn stop_cell(
    walkable: &impl Fn(i32, i32) -> bool,
    drawn: (f32, f32),
    unit: (f32, f32),
    server: (i32, i32),
    path_len: impl Fn((i32, i32)) -> Option<usize>,
) -> (i32, i32) {
    let here = cell_of(drawn);
    let ahead = cell_of((drawn.0 + unit.0 * 0.5, drawn.1 + unit.1 * 0.5));
    let near = |c: (i32, i32)| {
        if c == server {
            return true;
        }
        if !walkable(c.0, c.1) {
            return false;
        }
        let straight = (c.0 - server.0).abs().max((c.1 - server.1).abs()) as usize;
        path_len(c).is_some_and(|n| n <= straight + STOP_DETOUR)
    };
    if ahead != here && step_ok(walkable, here, ahead) && near(ahead) {
        ahead
    } else if near(here) {
        here
    } else {
        server
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c_tower2 (137, 98)'s shape: an upper walkway on row 10, a rail (blocked) on row 11, the lower floor from row 12;
    /// the walkway ends at x 14 (15 blocked) with the lower floor at x 16
    fn ledge(x: i32, y: i32) -> bool {
        if !(0..30).contains(&x) || !(0..30).contains(&y) {
            return false;
        }
        match y {
            10 => x <= 14 || x >= 16,
            11 => x >= 16,
            y if y >= 12 => true,
            _ => x >= 16,
        }
    }

    #[test]
    fn a_step_is_the_servers_step() {
        assert!(step_ok(&ledge, (5, 10), (6, 10)));
        assert!(!step_ok(&ledge, (5, 10), (5, 11)), "into the rail");
        assert!(!step_ok(&ledge, (5, 10), (5, 12)), "over the rail: two cells");
        assert!(!step_ok(&ledge, (14, 10), (15, 11)), "diagonal into a blocked cell");
        // (15, 12) to (16, 11): both ends walkable, but (15, 11) beside it is blocked: a corner cut
        assert!(!step_ok(&ledge, (15, 12), (16, 11)));
        assert!(step_ok(&ledge, (16, 12), (17, 11)));
    }

    #[test]
    fn a_pull_across_the_rail_stops_at_the_walkway() {
        // drawn on the walkway, pulled half a cell south-ish (+y) into the rail and on toward the lower floor
        let to = constrain_move(&ledge, (5.0, 10.3), (5.0, 12.2));
        assert_eq!(cell_of(to), (5, 10));
        assert!(to.1 < 10.5);
    }

    #[test]
    fn a_diagonal_slides_along_the_rail() {
        let to = constrain_move(&ledge, (5.0, 10.3), (6.0, 11.3));
        assert_eq!(cell_of(to), (6, 10));
        assert!((to.0 - 6.0).abs() < 1e-4, "x kept: {to:?}");
    }

    #[test]
    fn the_walkways_end_holds() {
        let to = constrain_move(&ledge, (14.2, 10.0), (16.0, 10.0));
        assert_eq!(cell_of(to), (14, 10));
    }

    #[test]
    fn a_free_move_is_unchanged() {
        assert_eq!(constrain_move(&ledge, (3.0, 10.0), (4.3, 10.2)), (4.3, 10.2));
    }

    #[test]
    fn a_place_off_the_walkable_cells_may_move_back() {
        assert_eq!(constrain_move(&ledge, (5.0, 11.0), (5.0, 10.0)), (5.0, 10.0));
    }

    /// Chebyshev steps when the straight line is free, else a long way round (the lower floor from the walkway)
    fn path_len_ledge(from: (i32, i32)) -> impl Fn((i32, i32)) -> Option<usize> {
        move |to: (i32, i32)| {
            let straight = (to.0 - from.0).abs().max((to.1 - from.1).abs()) as usize;
            if (from.1 <= 10) == (to.1 <= 10) { Some(straight) } else { Some(straight + 20) }
        }
    }

    #[test]
    fn the_stop_is_the_cell_ahead_when_the_server_walks_there() {
        let c = stop_cell(&ledge, (5.3, 10.0), (1.0, 0.0), (5, 10), path_len_ledge((5, 10)));
        assert_eq!(c, (6, 10));
    }

    #[test]
    fn the_stop_is_never_over_the_rail() {
        // pushing south into the rail: ahead is blocked, the drawn cell it is
        let c = stop_cell(&ledge, (5.0, 10.4), (0.0, 1.0), (5, 10), path_len_ledge((5, 10)));
        assert_eq!(c, (5, 10));
    }

    #[test]
    fn a_drawn_place_on_the_other_terrace_stops_at_the_servers_cell() {
        // the old prediction's bug: drawn on the lower floor (5, 12) while the server stayed on the walkway
        let c = stop_cell(&ledge, (5.0, 12.2), (0.0, 1.0), (5, 10), path_len_ledge((5, 10)));
        assert_eq!(c, (5, 10));
    }

    /// c_tower3 (183, 221) (the sim's mv-b-before): the walkable cell north-east of it, (184, 222), is the next
    /// terrace (12 units up); (184, 221) and (183, 222) beside the diagonal are blocked
    fn corner(x: i32, y: i32) -> bool {
        if !(170..200).contains(&x) || !(210..235).contains(&y) {
            return false;
        }
        if y >= 222 { x >= 184 } else if y == 221 { x <= 183 || x >= 186 } else { true }
    }

    #[test]
    fn a_stick_held_into_a_corner_never_draws_past_it() {
        // the prediction's walk, frame by frame: north-east at walking speed (150 ms a cell, a diagonal 1.4 of it)
        let v = (1000.0 / 150.0) / 1.4;
        let dt = 1.0 / 60.0;
        let mut p = (183.0f32, 221.0f32);
        for frame in 0..120 {
            p = constrain_move(&corner, p, (p.0 + v * dt, p.1 + v * dt));
            assert_eq!(cell_of(p), (183, 221), "frame {frame}: drawn {p:?} on a cell the server can't step to");
        }
    }

    #[test]
    fn a_free_diagonal_still_walks_at_speed() {
        let v = (1000.0 / 150.0) / 1.4;
        let dt = 1.0 / 60.0;
        let mut p = (175.0f32, 215.0f32);
        for _ in 0..60 {
            p = constrain_move(&corner, p, (p.0 + v * dt, p.1 + v * dt));
        }
        assert!((p.0 - (175.0 + v)).abs() < 1e-3 && (p.1 - (215.0 + v)).abs() < 1e-3, "{p:?}");
    }
}
