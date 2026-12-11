use crate::path::PathNode;

const DEFAULT_WALK_SPEED: u16 = 150;

const CORRECTION_BLEND: f32 = 0.15;

/// d14 smooth movement (the player's own, `set_smooth`): the drawn place follows the walk's replayed place with
/// a first-order lag of this many cells at walking speed (constant speed on a straight run, corners rounded)
const SMOOTH_LAG_CELLS: f32 = 0.25;
/// (d14: 0.35; d15 0.25, so the stick's release leaves less to walk)
/// ...and never more than this behind it
const SMOOTH_MAX_LAG: f32 = 0.6;
/// A jump of the replayed place farther than this (warp, knockback, a big server correction) is not followed: drawn
const SMOOTH_SNAP_CELLS: f32 = 2.0;
/// The facing changes only when the drawn heading is this far past the edge of the current direction's 45° sector
const FACING_HYSTERESIS_DEG: f32 = 12.0;
/// ...and the heading it is taken from is the drawn velocity averaged over this long (seconds): a grid path's
/// alternating straight and diagonal steps average to the line walked instead of flipping the sprite
const FACING_SMOOTH_SECS: f32 = 0.3;
/// A server walk is joined to the current one (no restart from its start cell) when the replayed place is within
/// this of the new path's first two segments
const SPLICE_CELLS: f32 = 0.75;
/// The joined walk's first segment is walked at most this much faster or slower than walking speed
const SPLICE_SPEED: (f32, f32) = (0.7, 1.4);
/// The stick let go this close to the cell being entered: the walk ends at the next one (`stop_at_next`)
const STOP_NEAR_CELLS: f32 = 0.15;
/// The drawn place's speed, in walking speeds, for the rest of the way once the walk has ended
const STOP_CATCH_UP: f32 = 1.5;

pub struct MovementState {
    current_x: f32,
    current_y: f32,
    source_x: f32,
    source_y: f32,
    source_time: f32,
    path: Vec<PathNode>,
    node_times: Vec<f32>,
    seg_index: usize,
    moving: bool,
    speed: u16,
    correction_offset: (f32, f32),
    correction_remaining: f32,
    /// Server stamp the walk started at, when it replays against the server
    /// clock rather than the local one.
    server_start_tick: Option<u32>,
    /// d14: smoothing on (the player's own movement, when the setting is on)
    smooth: bool,
    vis_x: f32,
    vis_y: f32,
    /// The facing the drawn motion gives (with hysteresis), smooth mode only
    smooth_facing: Option<u8>,
    /// The drawn velocity, averaged (`FACING_SMOOTH_SECS`): the facing's heading
    facing_vx: f32,
    facing_vy: f32,
    /// The time of the last frame's replay (`tick_visual`): where a joined walk starts
    last_t: f32,
    /// d36 (the move lab): the client draws this entity itself (prediction): its facing; None: the replay as usual
    predicted: Option<u8>,
}

impl MovementState {
    pub fn new(x: u16, y: u16) -> Self {
        Self {
            current_x: x as f32,
            current_y: y as f32,
            source_x: x as f32,
            source_y: y as f32,
            source_time: 0.0,
            path: Vec::new(),
            node_times: Vec::new(),
            seg_index: 0,
            moving: false,
            speed: DEFAULT_WALK_SPEED,
            correction_offset: (0.0, 0.0),
            correction_remaining: 0.0,
            server_start_tick: None,
            smooth: false,
            vis_x: x as f32,
            vis_y: y as f32,
            smooth_facing: None,
            facing_vx: 0.0,
            facing_vy: 0.0,
            last_t: 0.0,
            predicted: None,
        }
    }

    /// d14: the drawn place follows the replayed one smoothly (see `tick_visual`); off gives the old drawing
    pub fn set_smooth(&mut self, on: bool) {
        if on && !self.smooth {
            (self.vis_x, self.vis_y) = self.position();
            self.correction_remaining = 0.0;
            self.smooth_facing = None;
        }
        self.smooth = on;
    }

    pub fn is_smooth(&self) -> bool {
        self.smooth
    }

    /// Once a frame, after `update`: the time of this frame's replay, and in smooth mode the drawn place moved
    /// toward the replayed one (a first-order lag, `SMOOTH_LAG_CELLS` at walking speed, at most
    /// `SMOOTH_MAX_LAG` behind; farther jumps are drawn at once) and the facing it gives
    pub fn tick_visual(&mut self, delta: f32, elapsed: f32) {
        self.last_t = elapsed;
        // d36: the move lab draws it (predict_to)
        if !self.smooth || self.predicted.is_some() {
            return;
        }
        let (lx, ly) = (self.current_x, self.current_y);
        let (dx, dy) = (lx - self.vis_x, ly - self.vis_y);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > SMOOTH_SNAP_CELLS || delta <= 0.0 {
            self.vis_x = lx;
            self.vis_y = ly;
            return;
        }
        let cells_per_sec = 1000.0 / self.speed.max(20) as f32;
        // d15: the walk has ended: the drawn place goes the rest of the way at `STOP_CATCH_UP` times walking speed
        // and stops there (no easing tail, which read as sliding after the stick was let go)
        if !self.moving {
            let step = STOP_CATCH_UP * cells_per_sec * delta;
            if dist <= step {
                self.vis_x = lx;
                self.vis_y = ly;
            } else {
                self.vis_x += dx / dist * step;
                self.vis_y += dy / dist * step;
            }
            self.smooth_facing = None;
            return;
        }
        let tau = (SMOOTH_LAG_CELLS / cells_per_sec).clamp(0.015, 0.1);
        let a = 1.0 - (-delta / tau).exp();
        let (mut nx, mut ny) = (self.vis_x + dx * a, self.vis_y + dy * a);
        let (rx, ry) = (lx - nx, ly - ny);
        let rest = (rx * rx + ry * ry).sqrt();
        if rest > SMOOTH_MAX_LAG {
            nx = lx - rx / rest * SMOOTH_MAX_LAG;
            ny = ly - ry / rest * SMOOTH_MAX_LAG;
        }
        let (vx, vy) = ((nx - self.vis_x) / delta, (ny - self.vis_y) / delta);
        if self.moving {
            let k = 1.0 - (-delta / FACING_SMOOTH_SECS).exp();
            if self.smooth_facing.is_none() {
                (self.facing_vx, self.facing_vy) = (vx, vy);
            } else {
                self.facing_vx += (vx - self.facing_vx) * k;
                self.facing_vy += (vy - self.facing_vy) * k;
            }
            let (fx, fy) = (self.facing_vx, self.facing_vy);
            if (fx * fx + fy * fy).sqrt() > 0.5 {
                self.smooth_facing = Some(facing_with_hysteresis(self.smooth_facing, fx, fy));
            }
        } else {
            self.smooth_facing = None;
        }
        self.vis_x = nx;
        self.vis_y = ny;
    }

    /// d14: a server walk joined to the one under way: when the replayed place is within `SPLICE_CELLS` of the
    /// new path (`start` and its nodes, first two segments), the walk goes on from where it is, from this frame's
    /// time, to the next node of the new path: no restart from the start cell (and no frame without progress).
    /// It reaches that node when the server's unit does (it left `start` now): the first segment is walked up to
    /// `SPLICE_SPEED` faster or slower, so the replay keeps to the server's pace instead of drifting ahead.
    /// False (nothing changed) otherwise: the caller corrects to the start cell as before.
    pub fn splice_move(&mut self, path: Vec<PathNode>, start: (u16, u16)) -> bool {
        if path.is_empty() {
            return false;
        }
        let c = (self.current_x, self.current_y);
        let mut poly = vec![(start.0 as f32, start.1 as f32)];
        poly.extend(path.iter().map(|n| (n.x as f32, n.y as f32)));
        let mut best: Option<(f32, usize, f32)> = None;
        for i in 0..(poly.len() - 1).min(2) {
            let (a, b) = (poly[i], poly[i + 1]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let len2 = ex * ex + ey * ey;
            let u = if len2 > 0.0 {
                (((c.0 - a.0) * ex + (c.1 - a.1) * ey) / len2).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let (px, py) = (a.0 + ex * u, a.1 + ey * u);
            let d = ((c.0 - px).powi(2) + (c.1 - py).powi(2)).sqrt();
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, i, u));
            }
        }
        let Some((d, seg, _)) = best else {
            return false;
        };
        if d > SPLICE_CELLS {
            return false;
        }
        // the nodes still ahead: path[seg..] (poly[seg + 1] is path[seg]); one reached already is skipped
        let mut rest: Vec<PathNode> = path[seg..].to_vec();
        while rest.len() > 1 {
            let n = &rest[0];
            let gap = ((n.x as f32 - c.0).powi(2) + (n.y as f32 - c.1).powi(2)).sqrt();
            if gap >= 0.05 {
                break;
            }
            rest.remove(0);
        }
        if rest.len() == 1 {
            let n = &rest[0];
            if ((n.x as f32 - c.0).powi(2) + (n.y as f32 - c.1).powi(2)).sqrt() < 0.05 {
                self.stop();
                return true;
            }
        }
        // when the server's unit reaches rest[0] (= path[seg] when none was skipped): the full steps up to it
        let mut due = 0.0;
        let mut prev = poly[0];
        for n in path.iter().take(seg + 1 + (path.len() - seg - rest.len())) {
            due += step_duration(self.speed, prev.0, prev.1, n);
            prev = (n.x as f32, n.y as f32);
        }
        self.source_x = c.0;
        self.source_y = c.1;
        self.source_time = self.last_t;
        self.path = rest;
        self.seg_index = 0;
        self.moving = true;
        self.server_start_tick = None;
        self.correction_remaining = 0.0;
        self.build_times();
        let walked = self.node_times[0] - self.source_time;
        if walked > 1e-4 {
            let first = due.clamp(walked / SPLICE_SPEED.1, walked / SPLICE_SPEED.0);
            let shift = first - walked;
            for t in &mut self.node_times {
                *t += shift;
            }
        }
        true
    }

    /// d15, the stick let go: the walk ends at the cell it is entering (RO cannot stop between cells), or at the one
    /// after when it has all but reached it (`STOP_NEAR_CELLS`: the server's unit may be past it already, and a
    /// request back to it would walk it back). The rest of the path is dropped here; returns the cell it ends on,
    /// for the walk request that ends the server's walk there too. None when not walking.
    pub fn stop_at_next(&mut self) -> Option<(u16, u16)> {
        if !self.moving || self.seg_index >= self.path.len() {
            return None;
        }
        let n = &self.path[self.seg_index];
        let left = ((n.x as f32 - self.current_x).powi(2) + (n.y as f32 - self.current_y).powi(2)).sqrt();
        let keep = if left < STOP_NEAR_CELLS && self.seg_index + 1 < self.path.len() {
            self.seg_index + 1
        } else {
            self.seg_index
        };
        self.path.truncate(keep + 1);
        self.node_times.truncate(keep + 1);
        let end = &self.path[keep];
        Some((end.x, end.y))
    }

    /// The node the walk is heading to (the cell it stands on when it is not walking)
    pub fn next_node(&self) -> (u16, u16) {
        if self.moving
            && let Some(n) = self.path.get(self.seg_index)
        {
            return (n.x, n.y);
        }
        self.cell_position()
    }

    /// The path's nodes after the one it is heading to (empty when not walking)
    pub fn nodes_after_next(&self) -> &[PathNode] {
        if self.moving && self.seg_index < self.path.len() {
            &self.path[self.seg_index + 1..]
        } else {
            &[]
        }
    }

    pub fn start_move(&mut self, path: Vec<PathNode>, start_time: f32) {
        if path.is_empty() {
            return;
        }
        self.source_x = self.current_x;
        self.source_y = self.current_y;
        self.source_time = start_time;
        self.path = path;
        self.seg_index = 0;
        self.moving = true;
        self.server_start_tick = None;
        self.build_times();
    }

    pub fn track_server_tick(&mut self, tick: u32) {
        self.server_start_tick = Some(tick);
    }

    pub fn server_start_tick(&self) -> Option<u32> {
        self.server_start_tick
    }

    /// Moves the walk's start to `start_time`, keeping its origin and path.
    pub fn rebase_source_time(&mut self, start_time: f32) {
        self.source_time = start_time;
        self.build_times();
    }

    fn build_times(&mut self) {
        self.node_times.clear();
        let mut t = self.source_time;
        let mut px = self.source_x;
        let mut py = self.source_y;
        for node in &self.path {
            t += step_duration(self.speed, px, py, node);
            self.node_times.push(t);
            px = node.x as f32;
            py = node.y as f32;
        }
    }

    fn replay(&self, t: f32) -> (f32, f32, bool, usize) {
        if self.path.is_empty() {
            return (self.current_x, self.current_y, true, 0);
        }
        if t <= self.source_time {
            return (self.source_x, self.source_y, false, 0);
        }
        let mut px = self.source_x;
        let mut py = self.source_y;
        let mut pt = self.source_time;
        for (i, node) in self.path.iter().enumerate() {
            let nt = self.node_times[i];
            if t < nt {
                let seg = nt - pt;
                let frac = if seg > 1e-6 { (t - pt) / seg } else { 1.0 };
                let x = px + (node.x as f32 - px) * frac;
                let y = py + (node.y as f32 - py) * frac;
                return (x, y, false, i);
            }
            px = node.x as f32;
            py = node.y as f32;
            pt = nt;
        }
        let last = self.path.last().unwrap();
        (last.x as f32, last.y as f32, true, self.path.len() - 1)
    }

    pub fn update(&mut self, elapsed: f32) -> (f32, f32) {
        if !self.moving || self.path.is_empty() {
            return (self.current_x, self.current_y);
        }
        let (x, y, done, seg) = self.replay(elapsed);
        self.current_x = x;
        self.current_y = y;
        self.seg_index = seg;
        if done {
            self.moving = false;
        }
        (self.current_x, self.current_y)
    }

    pub fn is_moving(&self) -> bool {
        self.moving
    }

    /// The walk's replayed place (server cells), without the visual correction blend
    pub fn logical_position(&self) -> (f32, f32) {
        (self.current_x, self.current_y)
    }

    pub fn cell_position(&self) -> (u16, u16) {
        (self.current_x.round() as u16, self.current_y.round() as u16)
    }

    pub fn stop(&mut self) {
        self.moving = false;
        self.path.clear();
        self.node_times.clear();
        self.seg_index = 0;
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.moving = false;
        self.path.clear();
        self.node_times.clear();
        self.seg_index = 0;
        self.current_x = x;
        self.current_y = y;
        self.source_x = x;
        self.source_y = y;
        self.correction_offset = (0.0, 0.0);
        self.correction_remaining = 0.0;
        self.vis_x = x;
        self.vis_y = y;
        self.smooth_facing = None;
        self.predicted = None;
    }

    pub fn correct_to_cell(&mut self, x: f32, y: f32) {
        let (rendered_x, rendered_y) = self.position();
        self.moving = false;
        self.path.clear();
        self.node_times.clear();
        self.seg_index = 0;
        self.current_x = x;
        self.current_y = y;
        self.source_x = x;
        self.source_y = y;
        let (dx, dy) = (rendered_x - x, rendered_y - y);
        if !self.smooth && (dx.abs() > 0.001 || dy.abs() > 0.001) {
            self.correction_offset = (dx, dy);
            self.correction_remaining = CORRECTION_BLEND;
        }
    }

    pub fn decay_correction(&mut self, delta: f32) {
        if self.correction_remaining > 0.0 {
            self.correction_remaining = (self.correction_remaining - delta).max(0.0);
        }
    }

    pub fn position(&self) -> (f32, f32) {
        if self.smooth {
            return (self.vis_x, self.vis_y);
        }
        let frac = (self.correction_remaining / CORRECTION_BLEND).clamp(0.0, 1.0);
        (
            self.current_x + self.correction_offset.0 * frac,
            self.current_y + self.correction_offset.1 * frac,
        )
    }

    pub fn set_speed(&mut self, speed: u16) {
        self.speed = speed;
    }

    pub fn destination(&self) -> Option<(u16, u16)> {
        self.path.last().map(|node| (node.x, node.y))
    }

    /// d36 (the move lab): the client draws this entity itself, facing `facing` (instant); None hands the drawing
    /// back to the replay (smooth mode's catch-up from where it is)
    pub fn set_predicted(&mut self, facing: Option<u8>) {
        self.predicted = facing;
        if facing.is_none() {
            self.smooth_facing = None;
        }
    }

    pub fn is_predicted(&self) -> bool {
        self.predicted.is_some()
    }

    /// d36: the drawn place while predicted
    pub fn predict_to(&mut self, x: f32, y: f32) {
        self.vis_x = x;
        self.vis_y = y;
    }

    /// d36: the drawn place (smooth mode), whatever drives it
    pub fn visual_position(&self) -> (f32, f32) {
        (self.vis_x, self.vis_y)
    }

    /// d36: walking as drawn: the replay walks, or the move lab draws a walk
    pub fn is_moving_drawn(&self) -> bool {
        self.moving || self.predicted.is_some()
    }

    pub fn movement_direction(&self) -> Option<u8> {
        if let Some(f) = self.predicted {
            return Some(f);
        }
        if !self.moving || self.seg_index >= self.path.len() {
            return None;
        }
        if self.smooth && self.smooth_facing.is_some() {
            return self.smooth_facing;
        }
        let target = &self.path[self.seg_index];
        let dx = target.x as f32 - self.current_x;
        let dy = target.y as f32 - self.current_y;
        direction_from_delta(dx, dy)
    }
}

fn step_duration(speed: u16, prev_x: f32, prev_y: f32, node: &PathNode) -> f32 {
    let full = if node.is_diagonal {
        // diagonal traversal costs 1.4x a straight step on the server (14/10),
        // not √2 — must match exactly or the body drifts and snaps on diagonals
        speed as f32 * 1.4 / 1000.0
    } else {
        speed as f32 / 1000.0
    };
    let dx = node.x as f32 - prev_x;
    let dy = node.y as f32 - prev_y;
    let actual = (dx * dx + dy * dy).sqrt();
    let nominal = if node.is_diagonal {
        std::f32::consts::SQRT_2
    } else {
        1.0
    };
    if actual > 0.01 {
        full * (actual / nominal)
    } else {
        full
    }
}

/// The eight-way direction (0 = +y, counter-clockwise, as `direction_from_delta`) of the heading (dx, dy), kept at
/// `current` until the heading leaves its 45° sector by more than `FACING_HYSTERESIS_DEG`
fn facing_with_hysteresis(current: Option<u8>, dx: f32, dy: f32) -> u8 {
    let heading = dy.atan2(dx).to_degrees();
    // direction d faces 90 + 45 d degrees
    let nearest = ((((heading - 90.0) / 45.0).round() as i32).rem_euclid(8)) as u8;
    let Some(cur) = current else {
        return nearest;
    };
    let centre = 90.0 + 45.0 * cur as f32;
    let off = ((heading - centre + 540.0).rem_euclid(360.0) - 180.0).abs();
    if off > 22.5 + FACING_HYSTERESIS_DEG { nearest } else { cur }
}

pub fn direction_from_positions(src_x: u16, src_y: u16, dst_x: u16, dst_y: u16) -> Option<u8> {
    let dx = dst_x as f32 - src_x as f32;
    let dy = dst_y as f32 - src_y as f32;
    direction_from_delta(dx, dy)
}

pub fn direction_from_delta(dx: f32, dy: f32) -> Option<u8> {
    if dx.abs() < 0.01 && dy.abs() < 0.01 {
        return None;
    }
    let dir = match (dx.partial_cmp(&0.0), dy.partial_cmp(&0.0)) {
        (Some(std::cmp::Ordering::Equal), Some(std::cmp::Ordering::Greater)) => 0,
        (Some(std::cmp::Ordering::Less), Some(std::cmp::Ordering::Greater)) => 1,
        (Some(std::cmp::Ordering::Less), Some(std::cmp::Ordering::Equal)) => 2,
        (Some(std::cmp::Ordering::Less), Some(std::cmp::Ordering::Less)) => 3,
        (Some(std::cmp::Ordering::Equal), Some(std::cmp::Ordering::Less)) => 4,
        (Some(std::cmp::Ordering::Greater), Some(std::cmp::Ordering::Less)) => 5,
        (Some(std::cmp::Ordering::Greater), Some(std::cmp::Ordering::Equal)) => 6,
        (Some(std::cmp::Ordering::Greater), Some(std::cmp::Ordering::Greater)) => 7,
        _ => return None,
    };
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_path_node(x: u16, y: u16, is_diagonal: bool) -> PathNode {
        PathNode {
            id: 0,
            parent_id: 0,
            x,
            y,
            g_cost: 0,
            f_cost: 0,
            is_open: false,
            is_diagonal,
        }
    }

    #[test]
    fn movement_interpolates_along_straight_path() {
        let mut movement = MovementState::new(0, 0);
        let path = vec![
            make_path_node(1, 0, false),
            make_path_node(2, 0, false),
            make_path_node(3, 0, false),
        ];
        movement.start_move(path, 0.0);
        assert!(movement.is_moving());

        let (x, y) = movement.update(0.075);
        assert!((x - 0.5).abs() < 0.01, "x={x}");
        assert!(y.abs() < 0.01, "y={y}");

        let (x, _) = movement.update(0.15);
        assert!((x - 1.0).abs() < 0.01, "x={x}");

        let (x, _) = movement.update(0.46);
        assert!((x - 3.0).abs() < 0.01, "x={x}");
        assert!(!movement.is_moving());
    }

    #[test]
    fn movement_diagonal_step_takes_longer() {
        let mut movement = MovementState::new(0, 0);
        let path = vec![make_path_node(1, 1, true)];
        movement.start_move(path, 0.0);

        let (x, y) = movement.update(0.1);
        assert!(movement.is_moving());
        assert!(x > 0.4 && x < 0.5, "x={x}");
        assert!(y > 0.4 && y < 0.5, "y={y}");

        let (x, y) = movement.update(0.25);
        assert!(!movement.is_moving());
        assert!((x - 1.0).abs() < 0.01);
        assert!((y - 1.0).abs() < 0.01);
    }

    #[test]
    fn movement_not_moving_returns_current_position() {
        let movement = MovementState::new(5, 10);
        assert!(!movement.is_moving());
        assert_eq!(movement.cell_position(), (5, 10));
    }

    #[test]
    fn stop_cancels_movement_mid_path() {
        let mut movement = MovementState::new(0, 0);
        let path = vec![
            make_path_node(1, 0, false),
            make_path_node(2, 0, false),
            make_path_node(3, 0, false),
        ];
        movement.start_move(path, 0.0);
        assert!(movement.is_moving());

        movement.update(0.075);
        movement.stop();
        assert!(!movement.is_moving());

        let (x, y) = movement.update(1.0);
        assert!(
            (x - 0.5).abs() < 0.01,
            "should stay at stopped position, got x={x}"
        );
        assert!(y.abs() < 0.01);
        assert!(!movement.is_moving());
    }

    #[test]
    fn set_position_clears_movement_state() {
        let mut movement = MovementState::new(0, 0);
        let path = vec![make_path_node(1, 0, false), make_path_node(2, 0, false)];
        movement.start_move(path, 0.0);
        assert!(movement.is_moving());

        movement.set_position(50.0, 50.0);
        assert!(!movement.is_moving());

        let (x, y) = movement.update(1.0);
        assert!(
            (x - 50.0).abs() < 0.01,
            "should stay at new position, got x={x}"
        );
        assert!(
            (y - 50.0).abs() < 0.01,
            "should stay at new position, got y={y}"
        );
    }

    #[test]
    fn position_returns_interpolated_value_during_movement() {
        let mut movement = MovementState::new(0, 0);
        let path = vec![make_path_node(1, 0, false)];
        movement.start_move(path, 0.0);

        movement.update(0.075);
        let (x, _) = movement.position();
        assert!(
            (x - 0.5).abs() < 0.01,
            "position() should return smooth value, got x={x}"
        );
        assert_eq!(movement.cell_position(), (1, 0));
    }

    #[test]
    fn correct_to_cell_blends_visual_offset_without_moving_logical() {
        let mut movement = MovementState::new(0, 0);
        movement.start_move(vec![make_path_node(1, 0, false)], 0.0);
        movement.update(0.075);
        assert!((movement.position().0 - 0.5).abs() < 0.01);

        movement.correct_to_cell(0.0, 0.0);
        assert_eq!(movement.cell_position(), (0, 0));
        assert!(
            (movement.position().0 - 0.5).abs() < 0.01,
            "rendered should still be at the pre-correction position"
        );

        movement.decay_correction(CORRECTION_BLEND / 2.0);
        let mid = movement.position().0;
        assert!(mid > 0.0 && mid < 0.5, "should be easing in, got {mid}");
        movement.decay_correction(CORRECTION_BLEND);
        assert!(
            movement.position().0.abs() < 0.001,
            "offset should be fully decayed, got {}",
            movement.position().0
        );
    }

    #[test]
    fn server_confirm_reconciles_drift_then_walks_from_authoritative_cell() {
        let mut movement = MovementState::new(100, 100);
        movement.start_move(vec![make_path_node(105, 100, false)], 0.0);
        movement.update(0.3);
        let drifted = movement.position().0;
        assert!(drifted > 100.0 && drifted < 105.0);

        // server confirms a move that actually starts at cell 102
        movement.correct_to_cell(102.0, 100.0);
        movement.start_move(vec![make_path_node(103, 100, false)], 0.0);

        assert_eq!(movement.cell_position(), (102, 100));
        assert!(
            (movement.position().0 - drifted).abs() < 0.01,
            "rendered eases from the drifted spot, got {}",
            movement.position().0
        );

        movement.decay_correction(CORRECTION_BLEND);
        movement.update(0.075);
        assert!(
            (movement.position().0 - 102.5).abs() < 0.05,
            "should walk from the authoritative cell, got {}",
            movement.position().0
        );
    }

    #[test]
    fn direction_from_positions_all_eight_directions() {
        assert_eq!(direction_from_positions(5, 5, 5, 8), Some(0));
        assert_eq!(direction_from_positions(5, 5, 3, 8), Some(1));
        assert_eq!(direction_from_positions(5, 5, 2, 5), Some(2));
        assert_eq!(direction_from_positions(5, 5, 3, 3), Some(3));
        assert_eq!(direction_from_positions(5, 5, 5, 2), Some(4));
        assert_eq!(direction_from_positions(5, 5, 8, 3), Some(5));
        assert_eq!(direction_from_positions(5, 5, 8, 5), Some(6));
        assert_eq!(direction_from_positions(5, 5, 8, 8), Some(7));
    }

    #[test]
    fn direction_from_positions_same_position_returns_none() {
        assert_eq!(direction_from_positions(5, 5, 5, 5), None);
    }

    #[test]
    fn repath_mid_movement_with_set_position_aligns_step_start() {
        let mut movement = MovementState::new(100, 100);
        let path = vec![
            make_path_node(101, 100, false),
            make_path_node(102, 100, false),
        ];
        movement.start_move(path, 0.0);

        movement.update(0.075);
        let (x, _) = movement.position();
        assert!((x - 100.5).abs() < 0.01);

        let (cx, cy) = movement.cell_position();
        assert_eq!((cx, cy), (101, 100));

        movement.set_position(cx as f32, cy as f32);
        let new_path = vec![make_path_node(102, 100, false)];
        movement.start_move(new_path, 0.075);

        let (x, _) = movement.update(0.075 + 0.075);
        assert!((x - 101.5).abs() < 0.01, "expected 101.5, got {x}");
    }

    #[test]
    fn repath_mid_movement_uses_proportional_first_step() {
        let mut movement = MovementState::new(100, 100);
        let path = vec![
            make_path_node(101, 100, false),
            make_path_node(102, 100, false),
        ];
        movement.start_move(path, 0.0);

        movement.update(0.105);
        let (x, _) = movement.position();
        assert!((x - 100.7).abs() < 0.01, "setup: expected 100.7, got {x}");

        let new_path = vec![
            make_path_node(101, 100, false),
            make_path_node(102, 100, false),
            make_path_node(103, 100, false),
        ];
        movement.start_move(new_path, 0.105);

        let (x, _) = movement.update(0.105 + 0.0225);
        assert!((x - 100.85).abs() < 0.02, "expected ~100.85, got {x}");

        let (x, _) = movement.update(0.105 + 0.045 + 0.075);
        assert!((x - 101.5).abs() < 0.02, "expected ~101.5, got {x}");
    }

    // --- d14 smooth movement

    fn straight(from: u16, to: u16, y: u16) -> Vec<PathNode> {
        (from + 1..=to).map(|x| make_path_node(x, y, false)).collect()
    }

    #[test]
    fn a_joined_server_walk_goes_on_without_a_frame_standing_still() {
        let mut m = MovementState::new(100, 100);
        m.set_smooth(true);
        m.start_move(straight(100, 103, 100), 0.0);
        m.update(0.13);
        m.tick_visual(0.016, 0.13);
        let before = m.logical_position().0;
        // the server's next walk starts at 101 (the replay is 0.13 cells short of it)
        assert!(m.splice_move(straight(101, 104, 100), (101, 100)));
        m.update(0.146);
        let after = m.logical_position().0;
        assert!(after - before > 0.09, "progress in the next frame, got {before} -> {after}");
        assert_eq!(m.destination(), Some((104, 100)));
    }

    #[test]
    fn a_joined_walk_keeps_to_the_servers_pace() {
        // the replay is 0.3 cells past the server's start cell: it reaches the next node when the server does
        let mut m = MovementState::new(100, 100);
        m.set_smooth(true);
        m.start_move(straight(100, 103, 100), 0.0);
        m.update(0.195);
        m.tick_visual(0.016, 0.195);
        assert!((m.logical_position().0 - 101.3).abs() < 0.01);
        assert!(m.splice_move(straight(101, 104, 100), (101, 100)));
        m.update(0.195 + 0.15 - 0.001);
        assert!((m.logical_position().0 - 102.0).abs() < 0.02, "at {}", m.logical_position().0);
        m.update(0.195 + 0.30);
        assert!((m.logical_position().0 - 103.0).abs() < 0.02, "at {}", m.logical_position().0);
    }

    #[test]
    fn letting_go_stops_at_the_cell_being_entered_and_the_drawing_with_it() {
        let mut m = MovementState::new(0, 0);
        m.set_smooth(true);
        m.start_move(straight(0, 5, 0), 0.0);
        let mut t = 0.0;
        for _ in 0..15 {
            t += 1.0 / 60.0;
            m.update(t);
            m.tick_visual(1.0 / 60.0, t);
        }
        // 0.25 s in: the replay is 1.67 cells along, heading into cell 2
        assert_eq!(m.stop_at_next(), Some((2, 0)));
        let released = t;
        let mut stopped = None;
        for _ in 0..60 {
            t += 1.0 / 60.0;
            if m.is_moving() {
                m.update(t);
            }
            m.tick_visual(1.0 / 60.0, t);
            if stopped.is_none() && m.position() == (2.0, 0.0) {
                stopped = Some(t - released);
            }
        }
        assert_eq!(m.logical_position(), (2.0, 0.0));
        let took = stopped.expect("the drawn place reaches the cell");
        // the rest of the cell (0.33 cell, 50 ms), then the drawing's lag (0.25 cell) at 1.5x walking speed
        assert!(took < 0.11, "{took}");
    }

    #[test]
    fn letting_go_on_the_edge_of_a_cell_stops_at_the_next_one() {
        let mut m = MovementState::new(0, 0);
        m.start_move(straight(0, 5, 0), 0.0);
        m.update(0.14);
        assert_eq!(m.stop_at_next(), Some((2, 0)));
        assert_eq!(m.destination(), Some((2, 0)));
    }

    #[test]
    fn a_server_walk_far_from_the_replay_is_not_joined() {
        let mut m = MovementState::new(100, 100);
        m.set_smooth(true);
        assert!(!m.splice_move(straight(110, 112, 100), (110, 100)));
        assert_eq!(m.cell_position(), (100, 100));
    }

    #[test]
    fn the_drawn_place_follows_at_walking_speed_and_close_behind() {
        let mut m = MovementState::new(0, 0);
        m.set_smooth(true);
        m.start_move(straight(0, 30, 0), 0.0);
        let mut t = 0.0;
        let mut last = 0.0;
        for i in 0..200 {
            t += 1.0 / 60.0;
            m.update(t);
            m.tick_visual(1.0 / 60.0, t);
            let x = m.position().0;
            let lag = m.logical_position().0 - x;
            assert!(lag <= SMOOTH_MAX_LAG + 1e-3, "lag {lag}");
            if i > 30 {
                let v = (x - last) * 60.0;
                assert!((v - 1000.0 / 150.0).abs() < 0.2, "speed {v} at frame {i}");
            }
            last = x;
        }
    }

    #[test]
    fn a_warp_is_drawn_at_once() {
        let mut m = MovementState::new(0, 0);
        m.set_smooth(true);
        m.set_position(50.0, 60.0);
        m.tick_visual(0.016, 1.0);
        assert_eq!(m.position(), (50.0, 60.0));
    }

    #[test]
    fn a_shallow_zigzag_keeps_one_facing() {
        // two straight steps then a diagonal, over and over: about 18° off +x
        let mut path = Vec::new();
        let (mut x, mut y) = (0u16, 0u16);
        for i in 0..30 {
            if i % 3 == 2 {
                x += 1;
                y += 1;
                path.push(make_path_node(x, y, true));
            } else {
                x += 1;
                path.push(make_path_node(x, y, false));
            }
        }
        let mut m = MovementState::new(0, 0);
        m.set_smooth(true);
        m.start_move(path, 0.0);
        let mut t = 0.0;
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..300 {
            t += 1.0 / 60.0;
            m.update(t);
            m.tick_visual(1.0 / 60.0, t);
            if i > 20 && m.is_moving() {
                seen.extend(m.movement_direction());
            }
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![6], "east only");
    }

    #[test]
    fn hysteresis_keeps_the_facing_near_a_sector_edge() {
        // 30° is past the east sector's edge (22.5°) but within the hysteresis
        let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
        assert_eq!(facing_with_hysteresis(Some(6), c, s), 6);
        assert_eq!(facing_with_hysteresis(None, c, s), 7, "with no facing yet: the nearest");
        let (c, s) = (40f32.to_radians().cos(), 40f32.to_radians().sin());
        assert_eq!(facing_with_hysteresis(Some(6), c, s), 7);
        assert_eq!(facing_with_hysteresis(None, 0.0, 1.0), 0);
        assert_eq!(facing_with_hysteresis(None, -1.0, 0.0), 2);
    }
}
