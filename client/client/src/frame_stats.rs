//! hf: the frame-rate overlay (Settings › Graphics › Frame-rate overlay, or /show_fps): each second's frames, their
//! spacing and their cost, and the size the screen and the world draw at, so two screens (the phone, the glasses) and
//! two settings can be compared on the spot. The same summary goes to the log once a second while it is shown.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// hf: the last frame's HUD: draw calls and vertices (the touch HUD against the controller's)
static UI_CALLS: AtomicUsize = AtomicUsize::new(0);
static UI_VERTS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn note_ui(calls: usize, verts: usize) {
    UI_CALLS.store(calls, Ordering::Relaxed);
    UI_VERTS.store(verts, Ordering::Relaxed);
}

/// The last frame's HUD: (draw calls, vertices)
pub(crate) fn ui_cost() -> (usize, usize) {
    (UI_CALLS.load(Ordering::Relaxed), UI_VERTS.load(Ordering::Relaxed))
}

/// One second's frames, summed as they come
#[derive(Default)]
pub(crate) struct FrameStats {
    /// intervals (ms), the frame's own work (CPU, ms), the wait for the screen's next image (ms)
    intervals: Vec<f32>,
    work: Vec<f32>,
    wait: Vec<f32>,
    elapsed: Duration,
    /// the last whole second's summary
    pub(crate) last: Option<Summary>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Summary {
    pub fps: f32,
    pub interval_mean: f32,
    pub interval_worst: f32,
    /// frames over 1.5 of the paced slot apart (shown at least one refresh late)
    pub late_pct: f32,
    pub work_mean: f32,
    pub work_p95: f32,
    pub wait_mean: f32,
}

fn p95(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() as f32 * 0.95) as usize).min(v.len() - 1)]
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
}

impl FrameStats {
    /// One frame: `interval` since the last, `work_us` its own time, `wait_us` its wait for the screen's image;
    /// `slot` the paced frame time (refresh x divisor). True when a second's summary was just made
    pub(crate) fn frame(&mut self, interval: Duration, work_us: u64, wait_us: u64, slot: Option<Duration>) -> bool {
        // a stall of over a second (a load, the app in the background) starts the count over
        if interval > Duration::from_secs(1) {
            *self = Self { last: self.last, ..Self::default() };
            return false;
        }
        self.intervals.push(interval.as_secs_f32() * 1000.0);
        self.work.push(work_us as f32 / 1000.0);
        self.wait.push(wait_us as f32 / 1000.0);
        self.elapsed += interval;
        if self.elapsed < Duration::from_secs(1) {
            return false;
        }
        let n = self.intervals.len() as f32;
        let slot_ms = slot.map(|s| s.as_secs_f32() * 1000.0);
        let late = slot_ms.map_or(0, |s| self.intervals.iter().filter(|&&i| i > s * 1.5).count());
        self.last = Some(Summary {
            fps: n / self.elapsed.as_secs_f32(),
            interval_mean: mean(&self.intervals),
            interval_worst: self.intervals.iter().copied().fold(0.0, f32::max),
            late_pct: late as f32 * 100.0 / n,
            work_mean: mean(&self.work),
            work_p95: p95(&mut self.work),
            wait_mean: mean(&self.wait),
        });
        self.intervals.clear();
        self.work.clear();
        self.wait.clear();
        self.elapsed = Duration::ZERO;
        true
    }
}

impl Summary {
    /// The overlay's lines: the rate and its evenness, the cost, the sizes. `target` the paced rate (fps),
    /// `screen` and `world` the drawn sizes in pixels
    pub(crate) fn lines(&self, target: Option<u32>, screen: (u32, u32), world: (u32, u32)) -> [String; 4] {
        let target = target.map_or(String::new(), |t| format!(" of {t}"));
        let pct = if screen.1 > 0 { world.1 as f32 * 100.0 / screen.1 as f32 } else { 100.0 };
        let (calls, verts) = ui_cost();
        [
            format!(
                "{:.0} fps{target} · {:.1} ms, worst {:.0} · {:.0}% late",
                self.fps, self.interval_mean, self.interval_worst, self.late_pct
            ),
            format!("CPU {:.1} ms (p95 {:.1}) · wait {:.1} ms", self.work_mean, self.work_p95, self.wait_mean),
            format!("HUD {calls} draws, {}k vertices", (verts + 500) / 1000),
            format!("{}x{} · world {}x{} ({pct:.0}%)", screen.0, screen.1, world.0, world.1),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut FrameStats, iv_ms: &[u64], slot: Duration) {
        for &ms in iv_ms {
            s.frame(Duration::from_millis(ms), 4000, 9000, Some(slot));
        }
    }

    /// hf: a steady 60 reads 60 fps, 0% late; 120 with one frame in five shown a refresh late reads ~20% late
    #[test]
    fn a_second_of_frames_reads_its_rate_and_evenness() {
        let mut s = FrameStats::default();
        run(&mut s, &[17; 60], Duration::from_micros(16_667));
        let a = s.last.expect("a second");
        assert!((a.fps - 58.8).abs() < 1.0, "{a:?}");
        assert_eq!(a.late_pct, 0.0);
        assert_eq!((a.work_mean, a.wait_mean), (4.0, 9.0));

        let mut s = FrameStats::default();
        let pattern: Vec<u64> = (0..120).map(|i| if i % 5 == 0 { 17 } else { 8 }).collect();
        run(&mut s, &pattern, Duration::from_micros(8_333));
        let b = s.last.expect("a second");
        assert!((b.late_pct - 20.0).abs() < 2.0, "{b:?}");
        assert_eq!(b.interval_worst, 17.0);
        let lines = b.lines(Some(120), (2622, 1320), (2145, 1080));
        assert!(lines[0].starts_with("10") && lines[0].contains("fps of 120") && lines[0].contains("% late"), "{}", lines[0]);
        assert_eq!(lines[3], "2622x1320 · world 2145x1080 (82%)");
    }

    #[test]
    fn a_long_stall_starts_the_second_over() {
        let mut s = FrameStats::default();
        run(&mut s, &[17; 30], Duration::from_micros(16_667));
        assert!(!s.frame(Duration::from_secs(2), 0, 0, None));
        run(&mut s, &[17; 30], Duration::from_micros(16_667));
        assert!(s.last.is_none(), "half a second, a stall, half a second: no summary yet");
    }
}
