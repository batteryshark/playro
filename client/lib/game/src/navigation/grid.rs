//! PlayRO mD: one map's walkable cells for the route finder: its walk areas (cells joined 4-way, as the server walks
//! them: a diagonal step needs both of its sides free) and a full-map A* (the client's own `path_search` gives up
//! after a hundred nodes, the server after 32 cells: a route walks long paths in short moves along this one).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use nostalre_formats::gat::GatFile;

/// A map's walkable cells and their walk areas
#[derive(Debug, Clone)]
pub struct WalkGrid {
    pub width: u16,
    pub height: u16,
    walk: Vec<bool>,
    /// Each cell's walk area (u32::MAX: not walkable)
    area: Vec<u32>,
}

const NONE: u32 = u32::MAX;
/// A straight step's cost and a diagonal's (10 and 14: octile)
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;

impl WalkGrid {
    /// From rows of walkable flags (`walk[y * width + x]`)
    pub fn new(width: u16, height: u16, walk: Vec<bool>) -> Self {
        assert_eq!(walk.len(), width as usize * height as usize);
        let mut grid = Self { width, height, area: vec![NONE; walk.len()], walk };
        grid.label();
        grid
    }

    pub fn from_gat(gat: &GatFile) -> Self {
        let (w, h) = (gat.width.max(0) as u16, gat.height.max(0) as u16);
        let walk = (0..h as i32)
            .flat_map(|y| (0..w as i32).map(move |x| (x, y)))
            .map(|(x, y)| gat.is_walkable(x, y))
            .collect();
        Self::new(w, h, walk)
    }

    /// A grid from text rows ('.' walkable, anything else not), the first row y = 0 (tests)
    pub fn from_rows(rows: &[&str]) -> Self {
        let h = rows.len() as u16;
        let w = rows.first().map_or(0, |r| r.len()) as u16;
        let walk = rows.iter().flat_map(|r| r.chars().map(|c| c == '.')).collect();
        Self::new(w, h, walk)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32)
            .then(|| y as usize * self.width as usize + x as usize)
    }

    pub fn walkable(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|i| self.walk[i])
    }

    /// The cell's walk area, None where it is not walkable
    pub fn area(&self, x: u16, y: u16) -> Option<u32> {
        self.index(x as i32, y as i32).map(|i| self.area[i]).filter(|&a| a != NONE)
    }

    /// Whether `b` can be walked to from `a`
    pub fn connected(&self, a: (u16, u16), b: (u16, u16)) -> bool {
        matches!((self.area(a.0, a.1), self.area(b.0, b.1)), (Some(p), Some(q)) if p == q)
    }

    /// The walkable cell nearest `(x, y)` within `radius` rings (the cell itself first)
    pub fn nearest_walkable(&self, x: u16, y: u16, radius: u16) -> Option<(u16, u16)> {
        let (x, y) = (x as i32, y as i32);
        for r in 0..=radius as i32 {
            let mut best: Option<(i32, (u16, u16))> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r || !self.walkable(x + dx, y + dy) {
                        continue;
                    }
                    let d = dx * dx + dy * dy;
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, ((x + dx) as u16, (y + dy) as u16)));
                    }
                }
            }
            if let Some((_, c)) = best {
                return Some(c);
            }
        }
        None
    }

    /// rt: the same map with the cells `off` names taken out (a route's walk keeps off warps not its own)
    pub fn without(&self, off: impl Fn(u16, u16) -> bool) -> WalkGrid {
        let w = self.width as usize;
        let walk = self.walk.iter().enumerate().map(|(i, &c)| c && !off((i % w) as u16, (i / w) as u16)).collect();
        WalkGrid::new(self.width, self.height, walk)
    }

    /// Walk areas: a flood from each unlabelled walkable cell (4-way)
    fn label(&mut self) {
        let (w, h) = (self.width as i32, self.height as i32);
        let mut next = 0u32;
        let mut stack = Vec::new();
        for start in 0..self.walk.len() {
            if !self.walk[start] || self.area[start] != NONE {
                continue;
            }
            self.area[start] = next;
            stack.push(start);
            while let Some(i) = stack.pop() {
                let (x, y) = ((i % w as usize) as i32, (i / w as usize) as i32);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let j = ny as usize * w as usize + nx as usize;
                    if self.walk[j] && self.area[j] == NONE {
                        self.area[j] = next;
                        stack.push(j);
                    }
                }
            }
            next += 1;
        }
    }

    /// The shortest walk from `from` to `to` (both ends included), 8-way, a diagonal only past two free sides (as
    /// the server walks); None when `to` cannot be reached
    pub fn path(&self, from: (u16, u16), to: (u16, u16)) -> Option<Vec<(u16, u16)>> {
        if !self.connected(from, to) {
            return None;
        }
        if from == to {
            return Some(vec![from]);
        }
        let w = self.width as usize;
        let start = from.1 as usize * w + from.0 as usize;
        let goal = to.1 as usize * w + to.0 as usize;
        let h = |i: usize| octile((i % w) as i32 - to.0 as i32, (i / w) as i32 - to.1 as i32);
        let mut cost = vec![u32::MAX; self.walk.len()];
        let mut came = vec![usize::MAX; self.walk.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        open.push(Reverse((h(start), start)));
        while let Some(Reverse((_, i))) = open.pop() {
            if i == goal {
                break;
            }
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !self.walkable(nx, ny) {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                if diagonal && !(self.walkable(x + dx, y) && self.walkable(x, y + dy)) {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                let c = cost[i] + if diagonal { DIAGONAL } else { STRAIGHT };
                if c < cost[j] {
                    cost[j] = c;
                    came[j] = i;
                    open.push(Reverse((c + h(j), j)));
                }
            }
        }
        if cost[goal] == u32::MAX {
            return None;
        }
        let mut cells = vec![to];
        let mut i = goal;
        while i != start {
            i = came[i];
            cells.push(((i % w) as u16, (i / w) as u16));
        }
        cells.reverse();
        Some(cells)
    }
}

/// Octile distance in tenths of a cell (a straight step 10, a diagonal 14)
pub fn octile(dx: i32, dy: i32) -> u32 {
    let (a, b) = (dx.unsigned_abs(), dy.unsigned_abs());
    let (lo, hi) = (a.min(b), a.max(b));
    DIAGONAL * lo + STRAIGHT * (hi - lo)
}

/// How far along `path` to send the next move: the farthest cell at most `max_step` steps past the one nearest
/// `at` that a straight move reaches (the server's own path then follows ours; it gives up past 32 cells, and the
/// client's past a hundred nodes). The index into `path`.
pub fn next_waypoint(path: &[(u16, u16)], at: (u16, u16), max_step: usize) -> usize {
    if path.is_empty() {
        return 0;
    }
    let here = path
        .iter()
        .enumerate()
        .min_by_key(|(_, c)| octile(c.0 as i32 - at.0 as i32, c.1 as i32 - at.1 as i32))
        .map_or(0, |(i, _)| i);
    (here + max_step).min(path.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_split_where_a_wall_cuts_the_map() {
        let g = WalkGrid::from_rows(&["..#..", "..#..", "..#.."]);
        assert!(g.connected((0, 0), (1, 2)));
        assert!(!g.connected((0, 0), (4, 0)));
        assert_eq!(g.area(2, 0), None);
    }

    #[test]
    fn a_diagonal_gap_does_not_join_two_areas() {
        // the server walks no diagonal between two walls: these are two areas
        let g = WalkGrid::from_rows(&[".#", "#."]);
        assert!(!g.connected((0, 0), (1, 1)));
        assert!(g.path((0, 0), (1, 1)).is_none());
    }

    #[test]
    fn a_long_path_goes_round_the_wall() {
        // a corridor longer than the client's hundred-node search
        let mut rows = vec![String::from(".").repeat(200); 3];
        rows[1] = format!("{}.", "#".repeat(199));
        let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
        let g = WalkGrid::from_rows(&refs);
        let p = g.path((0, 2), (0, 0)).expect("a way round");
        assert_eq!(p.first(), Some(&(0, 2)));
        assert_eq!(p.last(), Some(&(0, 0)));
        assert!(p.iter().any(|c| c.0 == 199), "goes round the far end");
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1);
            assert!(g.walkable(b.0 as i32, b.1 as i32));
        }
    }

    #[test]
    fn waypoints_step_along_the_path() {
        let path: Vec<(u16, u16)> = (0..30).map(|x| (x, 0)).collect();
        assert_eq!(next_waypoint(&path, (0, 0), 12), 12);
        assert_eq!(next_waypoint(&path, (11, 1), 12), 23);
        assert_eq!(next_waypoint(&path, (25, 0), 12), 29);
    }

    #[test]
    fn nearest_walkable_prefers_the_cell_itself() {
        let g = WalkGrid::from_rows(&["#.#", "###", "..."]);
        assert_eq!(g.nearest_walkable(1, 0, 2), Some((1, 0)));
        assert_eq!(g.nearest_walkable(1, 1, 2), Some((1, 0)));
        assert_eq!(g.nearest_walkable(0, 0, 0), None);
    }
}
