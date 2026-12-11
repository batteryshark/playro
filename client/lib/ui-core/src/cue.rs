//! fy3 (rv4 M2, M3): the interface's sound and touch cues. Widgets (and the motion of sheets, motion.rs) say what
//! happened; the client takes them each frame (`take`) and plays kRO's own sounds through its UI sound queue (the
//! effects volume) and, in touch play, a light haptic tick (Gameplay › Haptics).
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A button or a row tapped
    Tap,
    /// Another tab picked
    Tab,
    /// A sheet, a question or a docked dialog came up
    Open,
    /// ... and went
    Close,
    /// A primary button (Confirm, Buy, Sell, OK)
    Confirm,
    /// A greyed button pressed, or an action with nothing to do ("No target in reach")
    Refuse,
    /// Zeny changed hands (a buy or a sale)
    Coin,
    /// A quest given
    QuestNew,
    /// A quest completed
    QuestDone,
}

static CUES: Mutex<Vec<Cue>> = Mutex::new(Vec::new());

/// Says `cue` happened (heard after the frame)
pub fn cue(cue: Cue) {
    if let Ok(mut q) = CUES.lock()
        && q.len() < 32
    {
        q.push(cue);
    }
}

/// The cues since the last take, at most one of each kind (a frame's two taps are one sound)
pub fn take() -> Vec<Cue> {
    let mut out: Vec<Cue> = Vec::new();
    if let Ok(mut q) = CUES.lock() {
        for c in q.drain(..) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_are_taken_once_each() {
        let _ = take();
        cue(Cue::Tap);
        cue(Cue::Tap);
        cue(Cue::Coin);
        assert_eq!(take(), vec![Cue::Tap, Cue::Coin]);
        assert!(take().is_empty());
    }
}
