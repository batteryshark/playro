//! fx3 (rv3 F1): the tutorial's tips ("[Tip] Tap the ground to walk there...") as a tip card, not kRO's red notice
//! line doubled into the chat. One tip at a time (the next waits its turn), each shown for a few seconds of time it
//! was actually visible: its clock stops while a sheet, a dialog or the map is over the game (the card is not drawn
//! there), and a map change clears them (the cabin's last tip lay over the island).

use std::collections::VecDeque;

/// The least time a tip shows, seconds (longer tips get a little more: `life`)
pub const TIP_SECS: f32 = 6.0;
const FADE_IN: f32 = 0.25;
const FADE_OUT: f32 = 0.5;
/// At most this many waiting (the oldest waiting one gives way)
const QUEUE: usize = 3;

/// A line is a tip when the server starts it so ("[Tip] ...", academy.txt's cabin)
pub fn is_tip(line: &str) -> bool {
    line.trim_start().starts_with("[Tip]")
}

/// The tip's own words, without the "[Tip]" tag (the card has its own)
pub fn tip_text(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix("[Tip]").map(str::trim).unwrap_or(line)
}

/// How long a tip of `text` shows: TIP_SECS, plus a second for each 15 characters over 60 (reading time)
pub fn life(text: &str) -> f32 {
    let extra = text.chars().count().saturating_sub(60) as f32 / 15.0;
    TIP_SECS + extra.min(6.0)
}

#[derive(Debug, Default, Clone)]
pub struct TipCard {
    queue: VecDeque<String>,
    /// Seconds the first in the queue has been visible
    shown: f32,
}

impl TipCard {
    /// A tip arrived (`line` with or without its "[Tip]" tag); the same tip again while it shows or waits is dropped
    pub fn show(&mut self, line: &str) {
        let text = tip_text(line);
        if text.is_empty() || self.queue.iter().any(|t| t == text) {
            return;
        }
        if self.queue.len() > QUEUE {
            // keep the one showing; drop the oldest waiting
            self.queue.remove(1);
        }
        self.queue.push_back(text.to_string());
    }

    /// `dt` seconds passed; `held` while something covers the game (the clock stops, the card is not drawn)
    pub fn tick(&mut self, dt: f32, held: bool) {
        if held {
            return;
        }
        let Some(current) = self.queue.front() else {
            return;
        };
        self.shown += dt.max(0.0);
        if self.shown >= life(current) {
            self.queue.pop_front();
            self.shown = 0.0;
        }
    }

    /// The tip to draw and its opacity
    pub fn current(&self) -> Option<(&str, f32)> {
        let text = self.queue.front()?;
        let life = life(text);
        let t = self.shown;
        let alpha = if t < FADE_IN {
            (t / FADE_IN).max(0.05)
        } else if t > life - FADE_OUT {
            ((life - t) / FADE_OUT).clamp(0.0, 1.0)
        } else {
            1.0
        };
        Some((text.as_str(), alpha))
    }

    /// The player tapped it away: the next one (if any) starts
    pub fn dismiss(&mut self) {
        self.queue.pop_front();
        self.shown = 0.0;
    }

    /// A map change: the tips were about the map left
    pub fn clear(&mut self) {
        self.queue.clear();
        self.shown = 0.0;
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_line_loses_its_tag() {
        assert!(is_tip("[Tip] Walk with the left stick."));
        assert!(!is_tip("Tip: nothing"));
        assert_eq!(tip_text("[Tip] Walk with the left stick. "), "Walk with the left stick.");
        assert_eq!(tip_text("plain"), "plain");
    }

    #[test]
    fn one_tip_at_a_time_each_for_its_visible_seconds() {
        let mut c = TipCard::default();
        c.show("[Tip] One.");
        c.show("[Tip] Two.");
        c.show("[Tip] One."); // again while it shows: dropped
        assert_eq!(c.current().map(|t| t.0), Some("One."));
        // held (a dialog is up): the clock stops
        for _ in 0..100 {
            c.tick(0.1, true);
        }
        assert_eq!(c.current().map(|t| t.0), Some("One."));
        c.tick(TIP_SECS - 0.1, false);
        assert_eq!(c.current().map(|t| t.0), Some("One."));
        c.tick(0.2, false);
        assert_eq!(c.current().map(|t| t.0), Some("Two."));
        c.dismiss();
        assert!(c.is_empty());
    }

    #[test]
    fn a_map_change_clears_them_and_the_card_fades() {
        let mut c = TipCard::default();
        c.show("[Tip] One.");
        assert!(c.current().unwrap().1 < 0.5, "fades in");
        c.tick(1.0, false);
        assert_eq!(c.current().unwrap().1, 1.0);
        c.tick(TIP_SECS - 1.0 - 0.1, false);
        assert!(c.current().unwrap().1 < 0.5, "fades out");
        c.clear();
        assert!(c.current().is_none());
    }

    #[test]
    fn longer_tips_stay_longer_and_the_queue_is_short() {
        assert_eq!(life("short"), TIP_SECS);
        assert!(life(&"x".repeat(120)) > TIP_SECS + 3.0);
        let mut c = TipCard::default();
        for i in 0..10 {
            c.show(&format!("[Tip] {i}"));
        }
        assert_eq!(c.current().map(|t| t.0), Some("0"), "the one showing stays");
        assert!(c.queue.len() <= QUEUE + 1);
    }
}
