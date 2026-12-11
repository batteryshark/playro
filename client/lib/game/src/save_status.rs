//! pA2: when the game was last saved to the database by a forced save (leaving the screen, focus lost, sleep, exit),
//! for a "last saved hh:mm" line. The host records it (it knows the local time: `note_saved`); the UI reads it.
//! The map server's own autosave (every 60 s) is not seen here.
//! mA-3: also when the cloud save took a copy (`note_synced`).
//! nc: and when a cloud upload failed (`note_sync_failed`). The HUD's "Saved" / "Synced" pill is gone: the client
//! posts one chat line a save or sync ([`SaveWatch`]), a failure also a small toast.

use std::sync::Mutex;

#[derive(Default, Clone)]
struct Status {
    saved: Option<(u8, u8)>,
    synced: Option<(u8, u8)>,
    /// the last failed upload: its time and why
    failed: Option<((u8, u8), String)>,
    /// how many of each so far
    saves: u64,
    syncs: u64,
    fails: u64,
}

static STATUS: Mutex<Status> =
    Mutex::new(Status { saved: None, synced: None, failed: None, saves: 0, syncs: 0, fails: 0 });

/// The host: a forced save reached the database at local time `hour`:`minute`
pub fn note_saved(hour: u8, minute: u8) {
    if let Ok(mut s) = STATUS.lock() {
        s.saved = Some((hour, minute));
        s.saves += 1;
    }
    tracing::info!("save status: last saved {hour:02}:{minute:02}");
}

/// mA-3, the host: the cloud save uploaded this device's save at local time `hour`:`minute`
pub fn note_synced(hour: u8, minute: u8) {
    if let Ok(mut s) = STATUS.lock() {
        s.synced = Some((hour, minute));
        s.syncs += 1;
    }
    tracing::info!("save status: synced {hour:02}:{minute:02}");
}

/// nc, the host: an upload to the cloud save failed at `hour`:`minute`, `why` in a few words
pub fn note_sync_failed(hour: u8, minute: u8, why: &str) {
    if let Ok(mut s) = STATUS.lock() {
        s.failed = Some(((hour, minute), why.to_string()));
        s.fails += 1;
    }
    tracing::info!("save status: sync failed {hour:02}:{minute:02}: {why}");
}

fn clock(t: Option<(u8, u8)>) -> Option<String> {
    t.map(|(h, m)| format!("{h:02}:{m:02}"))
}

/// "hh:mm" (local, 24 h) of the last forced save this session, None before one
pub fn last_saved() -> Option<String> {
    clock(STATUS.lock().ok()?.saved)
}

/// "hh:mm" of the last cloud upload this session, None before one
pub fn last_synced() -> Option<String> {
    clock(STATUS.lock().ok()?.synced)
}

/// What the save status is now (counts and times), for [`SaveWatch::look`]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveCounts {
    pub saves: u64,
    pub syncs: u64,
    pub fails: u64,
    pub saved_at: Option<String>,
    pub synced_at: Option<String>,
    /// the last failure: "hh:mm" and why
    pub failed: Option<(String, String)>,
}

/// The status now
pub fn counts() -> SaveCounts {
    let s = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
    SaveCounts {
        saves: s.saves,
        syncs: s.syncs,
        fails: s.fails,
        saved_at: clock(s.saved),
        synced_at: clock(s.synced),
        failed: s.failed.map(|(t, why)| (clock(Some(t)).unwrap_or_default(), why)),
    }
}

/// One chat line for what happened since the last look
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveLine {
    pub text: String,
    /// a failed sync (the client also shows a small toast)
    pub failed: bool,
}

/// nc: turns the save status into at most one chat line a look: "Saved · synced to cloud (hh:mm)" when both
/// happened since (the background save and its upload), "Saved (hh:mm)", "Synced to cloud (hh:mm)", or "Cloud sync
/// failed (hh:mm): why". A failure that repeats (offline, every upload) is told once, until a sync works again.
/// The first look only remembers.
#[derive(Debug, Default)]
pub struct SaveWatch {
    seen: Option<(u64, u64, u64)>,
    /// a failure was told and no sync has worked since
    failing: bool,
}

impl SaveWatch {
    pub fn look(&mut self, now: &SaveCounts) -> Option<SaveLine> {
        let counts = (now.saves, now.syncs, now.fails);
        let Some((saves, syncs, fails)) = self.seen.replace(counts) else { return None };
        let saved = now.saves != saves;
        let synced = now.syncs != syncs;
        let failed = now.fails != fails;
        if synced {
            self.failing = false;
        }
        let at = |t: &Option<String>| t.clone().unwrap_or_default();
        if failed && !synced && !self.failing {
            self.failing = true;
            let (when, why) = now.failed.clone().unwrap_or_default();
            let text = if saved {
                format!("Saved · cloud sync failed ({when}): {why}")
            } else {
                format!("Cloud sync failed ({when}): {why}")
            };
            return Some(SaveLine { text, failed: true });
        }
        let text = match (saved, synced) {
            (true, true) => format!("Saved · synced to cloud ({})", at(&now.synced_at)),
            (true, false) => format!("Saved ({})", at(&now.saved_at)),
            (false, true) => format!("Synced to cloud ({})", at(&now.synced_at)),
            (false, false) => return None,
        };
        Some(SaveLine { text, failed: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_the_last_save_and_counts_every_save_and_sync() {
        let before = counts();
        note_saved(9, 5);
        assert_eq!(last_saved().as_deref(), Some("09:05"));
        note_saved(9, 5);
        note_synced(9, 6);
        let now = counts();
        assert_eq!(now.saves, before.saves + 2, "the same minute twice still counts");
        assert_eq!(now.syncs, before.syncs + 1);
        assert_eq!(last_synced().as_deref(), Some("09:06"));
    }

    fn at(saves: u64, syncs: u64, fails: u64) -> SaveCounts {
        SaveCounts {
            saves,
            syncs,
            fails,
            saved_at: Some("12:34".into()),
            synced_at: Some("12:35".into()),
            failed: Some(("12:36".into(), "Offline: it syncs later".into())),
        }
    }

    fn text(l: Option<SaveLine>) -> Option<String> {
        l.map(|l| l.text)
    }

    #[test]
    fn one_line_a_save_or_sync_and_the_first_look_only_remembers() {
        let mut w = SaveWatch::default();
        assert_eq!(w.look(&at(3, 1, 0)), None, "what happened before the game: not told");
        assert_eq!(w.look(&at(3, 1, 0)), None, "nothing new: nothing");
        assert_eq!(text(w.look(&at(4, 1, 0))).as_deref(), Some("Saved (12:34)"));
        assert_eq!(w.look(&at(4, 1, 0)), None, "told once");
        assert_eq!(text(w.look(&at(5, 2, 0))).as_deref(), Some("Saved · synced to cloud (12:35)"), "both: one line");
        assert_eq!(text(w.look(&at(5, 3, 0))).as_deref(), Some("Synced to cloud (12:35)"));
        // two saves since the last look (the app was away): still one line
        assert_eq!(text(w.look(&at(7, 3, 0))).as_deref(), Some("Saved (12:34)"));
    }

    #[test]
    fn a_failure_is_told_once_until_a_sync_works() {
        let mut w = SaveWatch::default();
        w.look(&at(0, 0, 0));
        let l = w.look(&at(0, 0, 1)).unwrap();
        assert!(l.failed);
        assert_eq!(l.text, "Cloud sync failed (12:36): Offline: it syncs later");
        assert_eq!(w.look(&at(0, 0, 2)), None, "the same trouble again: quiet");
        assert_eq!(text(w.look(&at(1, 0, 3))).as_deref(), Some("Saved (12:34)"), "a save still told");
        assert_eq!(text(w.look(&at(1, 1, 3))).as_deref(), Some("Synced to cloud (12:35)"));
        let l = w.look(&at(2, 1, 4)).unwrap();
        assert_eq!((l.text.as_str(), l.failed), ("Saved · cloud sync failed (12:36): Offline: it syncs later", true));
    }
}
