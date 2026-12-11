//! sx (d57m): a memorial dungeon's (rAthena instance's) state, from the four packets the server sends about it and
//! that kRO's client shows in its small "Memorial Dungeon" window (rAthena clif.cpp at 20250716):
//! - ZC_MEMORIALDUNGEON_SUBSCRIPTION_INFO 0x02cb `name.61B place.W`: being made, the place in the queue;
//! - ZC_MEMORIALDUNGEON_SUBSCRIPTION_NOTIFY 0x02cc `place.W`: the queue moved (0xffff: out of it);
//! - ZC_MEMORIALDUNGEON_INFO 0x02cd `name.61B destroy.L enter_timeout.L`: made; when it closes (unix seconds) and,
//!   while nobody is inside, when it closes for that (0: someone is inside);
//! - ZC_MEMORIALDUNGEON_NOTIFY 0x02ce `type.L limit.L`: 0 the idle limit changed (to `limit`; 0 someone entered),
//!   1 it timed out, 2 nobody entered in time, 3 it was destroyed on request, 4 it could not be made.
//!
//! [`Instance`] keeps that, tells the HUD's strip what to say, and warns (a toast) 5 and 1 minutes before it closes.

/// What the network tells the client
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceNews {
    Queued { name: String, place: u16 },
    QueueMoved { place: u16 },
    Info { name: String, destroy_at: u32, idle_until: u32 },
    Notify { kind: u32, limit: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Being made (`place` in the queue, 0 when the server did not say)
    Queued(u16),
    /// Made: ready to enter, or entered
    Open,
}

/// A notice for a toast: (title, detail)
pub type Notice = (String, String);

/// Warn this many seconds before a close
const WARN_AT: [u32; 2] = [300, 60];

#[derive(Debug, Clone, Default)]
pub struct Instance {
    pub name: String,
    pub phase: Option<Phase>,
    /// Unix seconds it closes at (0: no limit)
    pub destroy_at: u32,
    /// Unix seconds it closes at while nobody is inside (0: someone is)
    pub idle_until: u32,
    /// Warnings given: (which limit, seconds before)
    warned: Vec<(u32, u32)>,
    notices: Vec<Notice>,
}

impl Instance {
    pub fn apply(&mut self, news: InstanceNews) {
        match news {
            InstanceNews::Queued { name, place } => {
                let fresh = self.phase.is_none() || self.name != name;
                self.name = name;
                self.phase = Some(Phase::Queued(place));
                if fresh {
                    self.destroy_at = 0;
                    self.idle_until = 0;
                    self.warned.clear();
                    self.notices.push((self.name.clone(), "Being made".into()));
                }
            }
            InstanceNews::QueueMoved { place } => {
                if let Some(Phase::Queued(_)) = self.phase {
                    // 0xffff: out of the queue (made, or given up); the info or a notify follows
                    if place != 0xffff {
                        self.phase = Some(Phase::Queued(place));
                    }
                }
            }
            InstanceNews::Info { name, destroy_at, idle_until } => {
                let was_open = self.phase == Some(Phase::Open) && self.name == name;
                if self.name != name {
                    self.warned.clear();
                }
                self.name = name;
                self.phase = Some(Phase::Open);
                self.destroy_at = destroy_at;
                self.idle_until = idle_until;
                if !was_open {
                    self.notices.push((self.name.clone(), "Ready: you can enter".into()));
                }
            }
            InstanceNews::Notify { kind: 0, limit } => {
                if self.phase.is_some() {
                    self.idle_until = limit;
                    self.warned.retain(|(at, _)| *at != 1);
                }
            }
            InstanceNews::Notify { kind, .. } => {
                let why = match kind {
                    1 => "Time ran out; closed",
                    2 => "Nobody entered in time; closed",
                    3 => "Destroyed",
                    4 => "Could not be made",
                    _ => "Closed",
                };
                let name = if self.name.is_empty() { "Memorial dungeon".to_string() } else { self.name.clone() };
                self.notices.push((name, why.into()));
                *self = Instance { notices: std::mem::take(&mut self.notices), ..Default::default() };
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.phase.is_some()
    }

    /// The warnings due at `now` (unix seconds) become notices
    pub fn tick(&mut self, now: u32) {
        if self.phase != Some(Phase::Open) {
            return;
        }
        for (which, at) in [(0, self.destroy_at), (1, self.idle_until)] {
            if at == 0 || now >= at {
                continue;
            }
            let left = at - now;
            // the nearest step not given yet that is due (a late start does not toast 5 min at 30 s)
            if let Some(&step) = WARN_AT.iter().rev().find(|&&s| left <= s)
                && !self.warned.contains(&(which, step))
            {
                for s in WARN_AT.iter().filter(|&&s| s >= step) {
                    if !self.warned.contains(&(which, *s)) {
                        self.warned.push((which, *s));
                    }
                }
                let detail = if which == 0 {
                    format!("Closes in {}", minutes(step))
                } else {
                    format!("Closes in {} unless you enter", minutes(step))
                };
                self.notices.push((self.name.clone(), detail));
            }
        }
    }

    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// The HUD strip's two lines at `now`; `inside` the player is on one of its maps
    pub fn strip(&self, now: u32, inside: bool) -> Option<(String, String)> {
        let phase = self.phase?;
        let title = self.name.clone();
        let step = match phase {
            Phase::Queued(place) if place > 0 && place != 0xffff => format!("Being made · {place} in line"),
            Phase::Queued(_) => "Being made".to_string(),
            Phase::Open => {
                let left = (self.destroy_at > 0).then(|| clock(self.destroy_at.saturating_sub(now)));
                let idle = (self.idle_until > 0 && !inside).then(|| clock(self.idle_until.saturating_sub(now)));
                match (inside, left, idle) {
                    (true, Some(l), _) => format!("{l} left"),
                    (true, None, _) => "Inside".to_string(),
                    (false, Some(l), Some(i)) => format!("Ready · enter within {i} · {l} left"),
                    (false, None, Some(i)) => format!("Ready · enter within {i}"),
                    (false, Some(l), None) => format!("Ready · {l} left"),
                    (false, None, None) => "Ready".to_string(),
                }
            }
        };
        Some((title, step))
    }
}

/// An instance's map: rAthena names them "1@tower", "2@orcs" (the source map's name after an '@')
pub fn is_instance_map(map: &str) -> bool {
    map.contains('@')
}

/// Seconds as "3:59:12" or "4:05"
pub fn clock(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

fn minutes(secs: u32) -> String {
    let m = secs / 60;
    if m == 1 { "1 min".into() } else { format!("{m} min") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_entered_and_warned() {
        let mut i = Instance::default();
        i.apply(InstanceNews::Queued { name: "Endless Tower".into(), place: 1 });
        assert_eq!(i.strip(0, false), Some(("Endless Tower".into(), "Being made · 1 in line".into())));
        i.apply(InstanceNews::QueueMoved { place: 0xffff });
        i.apply(InstanceNews::Info { name: "Endless Tower".into(), destroy_at: 1000 + 14_400, idle_until: 1000 + 300 });
        assert_eq!(
            i.take_notices(),
            vec![("Endless Tower".to_string(), "Being made".to_string()), ("Endless Tower".to_string(), "Ready: you can enter".to_string())]
        );
        assert_eq!(i.strip(1000, false).unwrap().1, "Ready · enter within 5:00 · 4:00:00 left");
        // the idle limit is 5 min: its warning at once, once
        i.tick(1000);
        assert_eq!(i.take_notices(), vec![("Endless Tower".to_string(), "Closes in 5 min unless you enter".to_string())]);
        i.tick(1001);
        assert!(i.take_notices().is_empty());
        // entered: the idle limit goes
        i.apply(InstanceNews::Notify { kind: 0, limit: 0 });
        assert_eq!(i.strip(1010, true).unwrap().1, "3:59:50 left");
        // late in the run: 5 min, then 1 min
        i.tick(1000 + 14_400 - 299);
        i.tick(1000 + 14_400 - 200);
        i.tick(1000 + 14_400 - 59);
        let n: Vec<String> = i.take_notices().into_iter().map(|n| n.1).collect();
        assert_eq!(n, vec!["Closes in 5 min", "Closes in 1 min"]);
        // left it: the idle clock again, its warnings anew
        i.apply(InstanceNews::Notify { kind: 0, limit: 1000 + 14_400 - 10 });
        assert!(i.strip(1000 + 14_400 - 50, false).unwrap().1.starts_with("Ready · enter within 0:40"));
        // closed
        i.apply(InstanceNews::Notify { kind: 1, limit: 0 });
        assert!(!i.is_active());
        assert_eq!(i.strip(0, false), None);
        assert_eq!(i.take_notices().last().unwrap(), &("Endless Tower".to_string(), "Time ran out; closed".to_string()));
    }

    #[test]
    fn a_late_start_warns_once_and_a_failure_says_so() {
        let mut i = Instance::default();
        i.apply(InstanceNews::Info { name: "Orc's Memory".into(), destroy_at: 100, idle_until: 0 });
        i.take_notices();
        i.tick(70);
        i.tick(80);
        assert_eq!(i.take_notices(), vec![("Orc's Memory".to_string(), "Closes in 1 min".to_string())]);
        let mut f = Instance::default();
        f.apply(InstanceNews::Notify { kind: 4, limit: 0 });
        assert_eq!(f.take_notices(), vec![("Memorial dungeon".to_string(), "Could not be made".to_string())]);
        assert!(is_instance_map("1@tower") && !is_instance_map("e_tower"));
        assert_eq!(clock(3725), "1:02:05");
        assert_eq!(clock(65), "1:05");
    }
}
