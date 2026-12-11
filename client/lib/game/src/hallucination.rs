//! al: Hallucination's fake damage numbers. While the local player is
//! hallucinating (EFST_ILLUSION), the original client pops bogus damage numbers
//! over the units on screen. This picks when, on whom and how much; the caller
//! hands the result to the damage-number layer. Client-side only.
//!
//! The values follow rAthena's own hallucination scramble
//! (clif_hallucination_damage: 1 to 5 digits, the 5-digit case below 32767), so a
//! fake number reads like the scrambled real ones the server sends.

/// Seconds between two fake numbers, at least and at most.
pub const MIN_GAP: f32 = 0.25;
pub const MAX_GAP: f32 = 0.75;
/// A unit further than this many cells from the player is off screen.
pub const RANGE_CELLS: u16 = 14;

/// One unit the numbers may land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub id: u32,
    pub cell: (u16, u16),
    /// Players (red numbers, as a hit taken) or not (white, as a hit dealt).
    pub is_player: bool,
}

/// One fake number to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeNumber {
    pub id: u32,
    pub value: i32,
    pub is_player: bool,
}

#[derive(Debug, Clone)]
pub struct HallucinationNumbers {
    rng: u64,
    until_next: f32,
}

impl Default for HallucinationNumbers {
    fn default() -> Self {
        Self::new(0x9e37_79b9_7f4a_7c15)
    }
}

impl HallucinationNumbers {
    pub fn new(seed: u64) -> Self {
        let mut s = Self { rng: seed | 1, until_next: 0.0 };
        s.until_next = s.gap();
        s
    }

    fn next_u32(&mut self) -> u32 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }

    fn gap(&mut self) -> f32 {
        let t = self.next_u32() as f32 / u32::MAX as f32;
        MIN_GAP + (MAX_GAP - MIN_GAP) * t
    }

    /// rAthena's scramble: a digit count 1-5, then a value below 10^n (32767 for 5).
    /// Never 0, which would read as a miss.
    pub fn value(&mut self) -> i32 {
        let digits = self.next_u32() % 5 + 1;
        let m = match digits {
            1 => 10,
            2 => 100,
            3 => 1000,
            4 => 10000,
            _ => 32767,
        };
        (self.next_u32() % m).max(1) as i32
    }

    /// Off: start the wait over, so the first number of the next spell comes after a gap.
    pub fn reset(&mut self) {
        self.until_next = self.gap();
    }

    /// Advance by `delta` seconds; the fake numbers due now, on units within
    /// `RANGE_CELLS` of `center`.
    pub fn tick(&mut self, delta: f32, center: (u16, u16), units: &[Candidate]) -> Vec<FakeNumber> {
        let mut out = Vec::new();
        self.until_next -= delta.max(0.0);
        // A long frame (a hitch) gives one number, not a burst.
        if self.until_next > 0.0 {
            return out;
        }
        self.until_next = self.gap();
        let near: Vec<&Candidate> = units
            .iter()
            .filter(|c| {
                c.cell.0.abs_diff(center.0) <= RANGE_CELLS && c.cell.1.abs_diff(center.1) <= RANGE_CELLS
            })
            .collect();
        if near.is_empty() {
            return out;
        }
        let pick = near[self.next_u32() as usize % near.len()];
        let value = self.value();
        out.push(FakeNumber { id: pick.id, value, is_player: pick.is_player });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: u32, x: u16, y: u16) -> Candidate {
        Candidate { id, cell: (x, y), is_player: id == 1 }
    }

    #[test]
    fn values_follow_the_server_scramble() {
        let mut h = HallucinationNumbers::new(7);
        let mut digits = [0usize; 6];
        for _ in 0..5000 {
            let v = h.value();
            assert!((1..32767).contains(&v), "{v}");
            digits[v.to_string().len()] += 1;
        }
        // every length shows up; big numbers are common (4 and 5 digits ~ 2/5)
        for (n, &count) in digits.iter().enumerate().skip(1) {
            assert!(count > 300, "{n} digits: {count}");
        }
    }

    #[test]
    fn paced_between_the_gaps() {
        let mut h = HallucinationNumbers::new(3);
        let units = [c(1, 100, 100), c(2, 103, 101)];
        let mut times = Vec::new();
        let mut t = 0.0;
        for _ in 0..(60 * 30) {
            t += 1.0 / 60.0;
            if !h.tick(1.0 / 60.0, (100, 100), &units).is_empty() {
                times.push(t);
            }
        }
        assert!(times.len() >= 30 && times.len() <= 130, "{}", times.len());
        for w in times.windows(2) {
            let gap = w[1] - w[0];
            assert!(gap >= MIN_GAP - 0.02 && gap <= MAX_GAP + 0.02, "{gap}");
        }
    }

    #[test]
    fn only_units_on_screen_and_all_of_them() {
        let mut h = HallucinationNumbers::new(11);
        let units = [c(1, 100, 100), c(2, 110, 90), c(3, 130, 100), c(4, 100, 115)];
        let mut seen = std::collections::HashSet::new();
        for _ in 0..2000 {
            for f in h.tick(0.5, (100, 100), &units) {
                assert!(f.id == 1 || f.id == 2, "{}", f.id);
                assert_eq!(f.is_player, f.id == 1);
                seen.insert(f.id);
            }
        }
        assert_eq!(seen.len(), 2);
    }

    #[test]
    fn nobody_near_no_number_and_a_hitch_is_one() {
        let mut h = HallucinationNumbers::new(5);
        assert!(h.tick(5.0, (0, 0), &[c(9, 50, 50)]).is_empty());
        assert_eq!(h.tick(5.0, (0, 0), &[c(9, 1, 1)]).len(), 1);
    }
}
