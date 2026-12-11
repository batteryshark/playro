//! d43: the player's combo window, as the client can tell it (rAthena's SC_COMBO has no status icon).
//!
//! Two kinds, both opened by the server and both only usable while open:
//! - Taekwon kicks: a stance (Tornado/Heel Drop/Roundhouse/Counter Kick Stance) gives each normal hit a chance
//!   (15%, Counter 20%) to open its kick for `2000 - 4 AGI - 2 DEX` ms (+300, combo_delay_rate 100). The server
//!   says so only by showing the stance skill on the player again (`clif_skill_nodamage` of TK_READY*, which is
//!   also the stance's own answer when it is switched on or off: `stance_requested` tells the two apart). A kick
//!   pressed outside its window is dropped by the server with no answer at all (skill_check_condition_castbegin).
//! - Combo chains (Monk, Champion, Sura, Hunter's Beast Strafing, Star Gladiator): `0x01d2` (combo delay) comes
//!   right before the blow that opened it; the next skills are the blow's followers below.
use models::enums::skill_enums::SkillEnum;

/// How long a stance's own answer may take after the press, in seconds: a TK_READY* shown on the player after this
/// is the kick's window
const STANCE_ANSWER_SECS: f32 = 1.0;
/// How long `0x01d2` waits for its blow's damage, in seconds
const DELAY_ANSWER_SECS: f32 = 0.5;
/// A stance's icon changed this recently (seconds): the TK_READY* shown with it is the switch's answer (the server
/// sends the icon first: `clif_skill_nodamage(.., sc_start(..))` / `status_change_end(..)` as its argument)
const ICON_ANSWER_SECS: f32 = 0.35;
/// How often a press inside the window is sent again until it lands: every normal hit holds skills back for its
/// attack motion (rAthena's canact_tick = hit + amotion), and the hit that opens a kick's window is one, so a
/// press in its first ~0.5 s is dropped (USESKILL_FAIL_SKILLINTERVAL, which the server does not even show).
/// bk: 0.06 (was 0.12): a chained kick lands nearer the end of the last one's act delay (bk-k0m: kicks 0.43 s
/// apart for a 0.32 s act delay, the rest the resend's step)
const RESEND_SECS: f32 = 0.06;
/// A stance pressed and not answered after this long (seconds) is sent again, at most STANCE_TRIES times: a
/// press inside a normal hit's attack motion is dropped the same silent way
const STANCE_RETRY_SECS: f32 = 0.25;
const STANCE_TRIES: u8 = 4;
/// What SC_COMBO adds to a combo's window (300 ms x combo_delay_rate 100, conf/battle/skill.conf)
const COMBO_EXTRA_SECS: f32 = 0.3;
/// bk: how many presses wait behind the one on its way (more than this replace the last: mashing never builds a
/// backlog that kicks on long after the thumb stopped)
const QUEUE_MAX: usize = 3;

#[derive(Debug, Default, Clone)]
pub struct ComboWindow {
    /// The skills usable now, from `opened` until `until` (local seconds, the cooldowns' clock)
    open: Vec<SkillEnum>,
    opened: f32,
    until: f32,
    /// Stances pressed, and when: their answers are no window (one per stance: a press switching one off and the
    /// next on are two answers)
    stance_requested: Vec<(SkillEnum, f32)>,
    /// `0x01d2`'s window in seconds, and when it came, until its blow's damage names the skill
    delay: Option<(f32, f32)>,
    /// Each stance's icon (EFST_*KICK_ON) last switched on or off, and when
    icons: Vec<(SkillEnum, f32)>,
    /// A press inside the window (skill, level, when to send it again), until it lands or the window shuts
    press: Option<(SkillEnum, i16, f32)>,
    /// A stance pressed (stance, level, when to send it again, tries left), until its icon or answer comes
    stance_retry: Option<(SkillEnum, i16, f32, u8)>,
    /// d44: the player is a Taekwon Ranker (set each frame): a stance's window takes any kick, and each kick
    /// restarts the window for the other kicks (rAthena skill.cpp: castbegin's `!pc_is_taekwon_ranker`, skill_combo's
    /// "Extend combo time")
    pub ranker: bool,
    /// tk: the player is in the Taekwon top 10 at any base level (set each frame): a landed kick restarts the window
    /// for the other kicks. rAthena's skill_combo asks pc_famerank alone, so a ranked Taekwon under Lv 90 chains too
    /// (only the stance's own kick opens the chain there); the client closed the window after the first kick, so the
    /// next press went out once, inside the kick's act delay, and was dropped without a word (tk-low0)
    pub chains: bool,
    /// tk: presses made while another is still on its way: sent once that one lands and opens them, so a quick
    /// X-Y-B-RT lands every kick in turn (a later press used to replace the earlier one: tk-a0's Roundhouse).
    /// bk: in the order pressed, up to QUEUE_MAX (a later press replaced the one queued: of X-Y-B-RT mashed, Y and B
    /// were lost); a press of the kick already last in line is the same press (a double-tap), not a second one
    next: std::collections::VecDeque<(SkillEnum, i16)>,
    /// d44: the last kick window's length (a ranker's chain restarts it)
    kick_secs: f32,
    /// d44: a ranker's chained kick and when: the same blow reported again (its no-damage then damage lines) is
    /// not a second use
    chained: Option<(SkillEnum, f32)>,
    /// bk: the last kick of a chain that landed, and when
    last_kick: Option<(SkillEnum, f32)>,
    /// bk: when a kick of the open window can land: the act delay (`act_secs`) after the blow that opened it
    ready_at: f32,
    /// bk: the player's act delay after a blow in seconds (the skill damage's attack motion, rAthena's
    /// unit_set_attackdelay: amotion + a fixed part), learnt from the kicks' answers
    pub act_secs: f32,
}

/// d44: the four kicks a stance can open
pub const KICKS: [SkillEnum; 4] = [SkillEnum::TkStormkick, SkillEnum::TkDownkick, SkillEnum::TkTurnkick, SkillEnum::TkCounter];

/// What a hotbar slot shows for a combo skill
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ComboMark {
    /// Not a combo-only skill (or no window logic for it): drawn as always
    #[default]
    None,
    /// A combo-only skill with no window open: pressing it does nothing (drawn faint)
    Waiting,
    /// Its window is open: `left` of it (1 to 0), `age` seconds since it opened. bk: `wait` seconds until a press can
    /// land (the last blow's act delay: pressed now it is queued and goes then), `ready_age` seconds since it could
    Ready { left: f32, age: f32, wait: f32, ready_age: f32 },
}

/// The kick a stance opens
pub fn stance_kick(stance: SkillEnum) -> Option<SkillEnum> {
    match stance {
        SkillEnum::TkReadystorm => Some(SkillEnum::TkStormkick),
        SkillEnum::TkReadydown => Some(SkillEnum::TkDownkick),
        SkillEnum::TkReadyturn => Some(SkillEnum::TkTurnkick),
        SkillEnum::TkReadycounter => Some(SkillEnum::TkCounter),
        _ => None,
    }
}

/// The stance whose icon (EFST_STORMKICK_ON 135, DOWNKICK_ON 137, TURNKICK_ON 139, COUNTER_ON 141) this is
pub fn stance_of_icon(efst: i16) -> Option<SkillEnum> {
    match efst {
        135 => Some(SkillEnum::TkReadystorm),
        137 => Some(SkillEnum::TkReadydown),
        139 => Some(SkillEnum::TkReadyturn),
        141 => Some(SkillEnum::TkReadycounter),
        _ => None,
    }
}

/// The skills a combo blow opens (rAthena's skill_combo, Renewal)
pub fn followers(blow: SkillEnum) -> &'static [SkillEnum] {
    match blow {
        SkillEnum::MoTripleattack => &[SkillEnum::MoChaincombo, SkillEnum::SrDragoncombo],
        SkillEnum::MoChaincombo => &[SkillEnum::MoCombofinish],
        SkillEnum::MoCombofinish => &[SkillEnum::ChTigerfist, SkillEnum::ChChaincrush, SkillEnum::MoExtremityfist],
        SkillEnum::ChTigerfist => &[SkillEnum::ChChaincrush],
        SkillEnum::ChChaincrush => &[SkillEnum::MoExtremityfist],
        SkillEnum::SrDragoncombo => &[SkillEnum::SrFallenempire],
        SkillEnum::SrFallenempire => &[SkillEnum::SrTigercannon, SkillEnum::SrGateofhell],
        SkillEnum::AcDouble => &[SkillEnum::HtPower],
        SkillEnum::SjProminencekick => &[SkillEnum::SjSolarburst],
        _ => &[],
    }
}

/// Skills the server takes only inside a window (Asura Strike, Gate of Hell, Tiger Cannon and Solar Burst also
/// stand alone, so they are not here: they only light up)
pub fn combo_only(skill: SkillEnum) -> bool {
    matches!(
        skill,
        SkillEnum::TkStormkick
            | SkillEnum::TkDownkick
            | SkillEnum::TkTurnkick
            | SkillEnum::TkCounter
            | SkillEnum::MoChaincombo
            | SkillEnum::MoCombofinish
            | SkillEnum::ChTigerfist
            | SkillEnum::ChChaincrush
            | SkillEnum::SrDragoncombo
            | SkillEnum::SrFallenempire
            | SkillEnum::HtPower
            | SkillEnum::SlSma
    )
}

/// d46: Esma's ready status (EFST_SMA_READY): SL_SMA is taken only while it is up (rAthena skill.cpp: castbegin's
/// `!sc->getSCE(SC_SMA)`, no answer), opened by a Spirit link, Eske, or Estin / Estun Lv 7+
pub const EFST_SMA_READY: i16 = 159;

/// bk: the player's act delay after a blow in seconds, from the attack motion the server sends as SP_ASPD (ms):
/// rAthena's unit_set_attackdelay gives a player amotion + pc_maxaspd / 2 (100 ms at max_aspd 190). A kick pressed
/// sooner is dropped (USESKILL_FAIL_SKILLINTERVAL, not shown) and sent again by the client
pub fn act_delay_secs(amotion_ms: i32) -> f32 {
    if amotion_ms <= 0 {
        return 0.4;
    }
    (amotion_ms + 100) as f32 / 1000.0
}

/// A kick's window in seconds for these stats (AGI and DEX with their bonuses)
pub fn kick_window_secs(agi: i32, dex: i32) -> f32 {
    let ms = (2000 - 4 * agi - 2 * dex).max(0) + 300;
    ms as f32 / 1000.0
}

impl ComboWindow {
    /// The player pressed a skill: a stance's answer will not be a window
    pub fn note_request(&mut self, skill: SkillEnum, now: f32) {
        if stance_kick(skill).is_some() {
            self.stance_requested.retain(|&(s, at)| s != skill && now - at <= STANCE_ANSWER_SECS);
            self.stance_requested.push((skill, now));
        }
    }

    /// A stance's icon switched on or off
    pub fn stance_icon(&mut self, stance: SkillEnum, now: f32) {
        if self.stance_retry.is_some_and(|(s, ..)| s == stance) {
            self.stance_retry = None;
        }
        self.icons.retain(|&(s, _)| s != stance);
        self.icons.push((stance, now));
    }

    /// The server showed `stance` on the player: its own answer, or the kick's window (`window` seconds). Returns
    /// the kick when a window opened.
    pub fn stance_shown(&mut self, stance: SkillEnum, window: f32, now: f32) -> Option<SkillEnum> {
        let kick = stance_kick(stance)?;
        self.stance_requested.retain(|&(_, at)| now - at <= STANCE_ANSWER_SECS);
        let retrying = self.stance_retry.is_some_and(|(s, ..)| s == stance);
        // the icon tells: switched just now, the answer; unchanged, the window (a press the server dropped
        // stays unanswered, so a request alone is no proof once the icons are known)
        if let Some(&(_, at)) = self.icons.iter().find(|&&(s, _)| s == stance) {
            self.stance_requested.retain(|&(s, _)| s != stance);
            if now - at <= ICON_ANSWER_SECS {
                return None;
            }
            self.open_kicks(kick, window, now);
            return Some(kick);
        }
        if let Some(i) = self
            .stance_requested
            .iter()
            .position(|&(asked, at)| asked == stance && now - at <= STANCE_ANSWER_SECS)
        {
            self.stance_requested.remove(i);
            if retrying {
                self.stance_retry = None;
            }
            return None;
        }
        self.open_kicks(kick, window, now);
        Some(kick)
    }

    /// A stance's window: its own kick, or every kick for a ranker
    fn open_kicks(&mut self, kick: SkillEnum, window: f32, now: f32) {
        self.kick_secs = window;
        if self.ranker {
            self.set_open(&KICKS, window, now);
        } else {
            self.set_open(&[kick], window, now);
        }
        // the hit that opened it holds skills back for its act delay too
        self.ready_at = now + self.act_secs;
    }

    /// `0x01d2` for the player: the next blow's damage says which skills it opens. Its delay is the blow's own act
    /// delay (skill_combo's "auto calc duration": canact_tick - tick), during which the follower is dropped without
    /// a word; SC_COMBO lasts COMBO_EXTRA_SECS longer (status_change_start: + 300 ms x combo_delay_rate), and only
    /// that last part takes the follower. A press in the delay is sent again until it lands (`pressed`).
    pub fn combo_delay(&mut self, secs: f32, now: f32) {
        self.delay = Some((secs + COMBO_EXTRA_SECS, now));
    }

    /// The player's skill hit (or was used): a window it was in ends; a combo blow opens its followers. Returns
    /// the skills opened.
    pub fn skill_used(&mut self, skill: SkillEnum, now: f32) -> &[SkillEnum] {
        // d44: a ranker's kick, landed inside a window, starts the window again for the other three (the same kick
        // twice ends the chain on the server). tk: any Taekwon in the top 10 (`chains`), not only Lv 90+
        if self.chains && self.chained.is_some_and(|(k, at)| k == skill && now - at < 0.5) {
            return &[];
        }
        let next = std::mem::take(&mut self.next);
        if self.chains && KICKS.contains(&skill) && self.is_open(skill, now) {
            self.chained = Some((skill, now));
            self.last_kick = Some((skill, now));
            let others: Vec<SkillEnum> = KICKS.iter().copied().filter(|k| *k != skill).collect();
            let secs = if self.kick_secs > 0.0 { self.kick_secs } else { self.until - self.opened };
            self.press = None;
            self.set_open(&others, secs, now);
            self.ready_at = now + self.act_secs;
            self.promote(next, now);
            return &self.open;
        }
        if self.open.contains(&skill) || combo_only(skill) {
            self.close();
        }
        if self.press.is_some_and(|(s, _, _)| s == skill) {
            self.press = None;
        } else if self.press.is_some() {
            // another skill landed while a press waits: the press and what is queued behind it stay
            self.next = next.clone();
        }
        // a kick's own blow never opens one (a ranker's chain aside)
        if let Some((secs, at)) = self.delay.take()
            && now - at <= DELAY_ANSWER_SECS
            && !followers(skill).is_empty()
        {
            self.set_open(followers(skill), secs, now);
            self.promote(next, now);
            return &self.open;
        }
        &[]
    }

    fn set_open(&mut self, skills: &[SkillEnum], secs: f32, now: f32) {
        self.open.clear();
        self.open.extend_from_slice(skills);
        self.opened = now;
        self.until = now + secs;
        self.ready_at = now;
    }

    pub fn close(&mut self) {
        self.open.clear();
        self.press = None;
        self.next.clear();
    }

    /// tk: the first press queued behind the one that just landed becomes the press (sent on the next frame) when the
    /// landing opened it; the rest stay in line behind it. bk: one the landing did not open is dropped
    fn promote(&mut self, mut next: std::collections::VecDeque<(SkillEnum, i16)>, now: f32) {
        while let Some((skill, level)) = next.pop_front() {
            if self.is_open(skill, now) {
                self.press = Some((skill, level, now));
                self.next = next;
                return;
            }
        }
    }

    /// tk: `skill` pressed while another press is still on its way: queued behind it when it is open now or the one
    /// before it in line opens it (a combo's follower; another kick in a top-10 Taekwon's chain). Returns whether it
    /// was taken: it is then not sent now. bk: in the order pressed (up to QUEUE_MAX, the last replaced past that);
    /// the kick already last in line pressed again (a double-tap) is taken as that same press, never queued twice:
    /// the same kick twice in a row ends a chain on the server
    pub fn queue_after_press(&mut self, skill: SkillEnum, level: i16, now: f32) -> bool {
        let Some((pending, ..)) = self.press else {
            return false;
        };
        if !self.is_open(pending, now) {
            return false;
        }
        let tail = self.next.back().map(|&(s, _)| s).unwrap_or(pending);
        if tail == skill {
            return true;
        }
        let follows = self.is_open(skill, now)
            || followers(tail).contains(&skill)
            || (self.chains && KICKS.contains(&tail) && KICKS.contains(&skill));
        if follows {
            if self.next.len() >= QUEUE_MAX {
                self.next.pop_back();
            }
            self.next.push_back((skill, level));
        }
        follows
    }

    /// tk: what is queued first behind the press on its way
    pub fn queued(&self) -> Option<SkillEnum> {
        self.next.front().map(|&(s, _)| s)
    }

    /// bk: everything queued behind the press on its way, in order
    pub fn queued_all(&self) -> Vec<SkillEnum> {
        self.next.iter().map(|&(s, _)| s).collect()
    }

    /// The player pressed `skill` (a self-targeted one, sent just now): inside its window it is sent again every
    /// RESEND_SECS until it lands or the window shuts
    pub fn pressed(&mut self, skill: SkillEnum, level: i16, now: f32) {
        if self.is_open(skill, now) {
            self.press = Some((skill, level, now + RESEND_SECS));
        }
    }

    /// A stance was pressed (and sent): sent again while no answer comes (`resend_due`)
    pub fn stance_pressed(&mut self, stance: SkillEnum, level: i16, now: f32) {
        if stance_kick(stance).is_some() {
            self.stance_retry = Some((stance, level, now + STANCE_RETRY_SECS, STANCE_TRIES));
        }
    }

    /// The server answered `skill` with a failure: no more tries
    pub fn failed(&mut self, skill: SkillEnum) {
        if self.stance_retry.is_some_and(|(s, ..)| s == skill) {
            self.stance_retry = None;
        }
        if self.press.is_some_and(|(s, ..)| s == skill) {
            self.press = None;
            self.next.clear();
        }
    }

    /// The press to send again now, if one is due (a kick or combo inside its window, else a stance not answered)
    pub fn resend_due(&mut self, now: f32) -> Option<(SkillEnum, i16)> {
        if self.press.is_none() {
            let (stance, level, next, left) = self.stance_retry?;
            if now < next {
                return None;
            }
            self.stance_retry = (left > 1).then_some((stance, level, now + STANCE_RETRY_SECS, left - 1));
            self.note_request(stance, now);
            return Some((stance, level));
        }
        let (skill, level, next) = self.press?;
        if !self.is_open(skill, now) {
            self.press = None;
            self.next.clear();
            return None;
        }
        if now < next {
            return None;
        }
        self.press = Some((skill, level, now + RESEND_SECS));
        Some((skill, level))
    }

    /// d46: Esma's ready status switched on (for `remain` seconds) or off: its window
    pub fn sma_ready(&mut self, on: bool, remain: f32, now: f32) {
        if on {
            self.set_open(&[SkillEnum::SlSma], remain.max(0.5), now);
        } else if self.open.contains(&SkillEnum::SlSma) {
            self.close();
        }
    }

    /// Everything forgotten (a map change, a new character)
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether `skill` is usable through a window now
    pub fn is_open(&self, skill: SkillEnum, now: f32) -> bool {
        now < self.until && self.open.contains(&skill)
    }

    /// tkw: `skill` is a kick pressed while a different kick's window is open. rAthena drops it and ends the open
    /// window too (skill_check_condition_castbegin: `val1 != skill_id && !pc_is_taekwon_ranker` -> unit_cancel_combo;
    /// a ranker's repeated kick: `val3 == skill_id` -> status_change_end), without a word, so the lit kick would fail
    /// until the next proc: the press stays here ("not ready" on its slot) and the lit kick keeps its window
    /// tk: not while a top-10 Taekwon's kick is on its way: its landing opens this one (queue_after_press)
    pub fn wrong_kick(&self, skill: SkillEnum, now: f32) -> bool {
        let chaining = self.chains && self.press.is_some_and(|(p, ..)| KICKS.contains(&p) && p != skill && self.is_open(p, now));
        KICKS.contains(&skill)
            && !chaining
            && !self.is_open(skill, now)
            && self.open_skills(now).iter().any(|k| KICKS.contains(k))
    }

    /// Whether a window is open now that opened after `since`
    pub fn opened_after(&self, since: f32, now: f32) -> bool {
        now < self.until && !self.open.is_empty() && self.opened > since
    }

    /// The skills of the window open now
    pub fn open_skills(&self, now: f32) -> &[SkillEnum] {
        if now < self.until { &self.open } else { &[] }
    }

    /// How a hotbar slot with `skill` shows it now
    pub fn mark(&self, skill: SkillEnum, now: f32) -> ComboMark {
        if self.is_open(skill, now) {
            let span = (self.until - self.opened).max(0.001);
            let ready_at = self.ready_at.clamp(self.opened, self.until);
            ComboMark::Ready {
                left: ((self.until - now) / span).clamp(0.0, 1.0),
                age: now - self.opened,
                wait: (ready_at - now).max(0.0),
                ready_age: (now - ready_at).max(0.0),
            }
        } else if combo_only(skill) {
            ComboMark::Waiting
        } else {
            ComboMark::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressed_stance_answer_is_no_window() {
        let mut w = ComboWindow::default();
        w.note_request(SkillEnum::TkReadystorm, 10.0);
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 2.0, 10.1), None);
        assert_eq!(w.mark(SkillEnum::TkStormkick, 10.2), ComboMark::Waiting);
        // the next one, unasked, is the kick's window
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 2.0, 12.0), Some(SkillEnum::TkStormkick));
        assert!(w.is_open(SkillEnum::TkStormkick, 13.9));
        assert!(!w.is_open(SkillEnum::TkDownkick, 13.0));
        assert!(!w.is_open(SkillEnum::TkStormkick, 14.1));
    }

    #[test]
    fn two_stances_pressed_together_are_two_answers() {
        let mut w = ComboWindow::default();
        w.note_request(SkillEnum::TkReadyturn, 10.0);
        w.note_request(SkillEnum::TkReadycounter, 10.05);
        assert_eq!(w.stance_shown(SkillEnum::TkReadyturn, 2.0, 10.1), None);
        assert_eq!(w.stance_shown(SkillEnum::TkReadycounter, 2.0, 10.15), None);
        assert_eq!(w.mark(SkillEnum::TkTurnkick, 10.2), ComboMark::Waiting);
    }

    #[test]
    fn the_icon_tells_a_switch_from_a_window() {
        let mut w = ComboWindow::default();
        // switched on: icon, then the answer
        w.note_request(SkillEnum::TkReadystorm, 1.0);
        w.stance_icon(SkillEnum::TkReadystorm, 1.02);
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 2.0, 1.03), None);
        // a press the server dropped (its act delay) and the window right after it: still the window
        w.note_request(SkillEnum::TkReadystorm, 5.0);
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 2.0, 5.2), Some(SkillEnum::TkStormkick));
    }

    #[test]
    fn a_press_in_the_window_is_sent_again_until_it_lands() {
        let mut w = ComboWindow::default();
        w.stance_shown(SkillEnum::TkReadystorm, 2.0, 10.0);
        w.pressed(SkillEnum::TkStormkick, 7, 10.1);
        assert_eq!(w.resend_due(10.13), None);
        assert_eq!(w.resend_due(10.17), Some((SkillEnum::TkStormkick, 7)));
        assert_eq!(w.resend_due(10.2), None);
        assert_eq!(w.resend_due(10.24), Some((SkillEnum::TkStormkick, 7)));
        w.skill_used(SkillEnum::TkStormkick, 10.45);
        assert_eq!(w.resend_due(10.6), None);
        // not inside a window: no resend
        w.pressed(SkillEnum::TkStormkick, 7, 11.0);
        assert_eq!(w.resend_due(11.5), None);
    }

    #[test]
    fn an_unanswered_stance_is_sent_again_until_its_icon_comes() {
        let mut w = ComboWindow::default();
        w.stance_pressed(SkillEnum::TkReadydown, 1, 1.0);
        assert_eq!(w.resend_due(1.1), None);
        assert_eq!(w.resend_due(1.3), Some((SkillEnum::TkReadydown, 1)));
        w.stance_icon(SkillEnum::TkReadydown, 1.32);
        assert_eq!(w.resend_due(1.6), None);
        // never answered: four tries, then it gives up
        w.stance_pressed(SkillEnum::TkReadyturn, 1, 5.0);
        let tries = (1..40).filter(|i| w.resend_due(5.0 + *i as f32 * 0.05).is_some()).count();
        assert_eq!(tries, 4);
    }

    #[test]
    fn a_late_stance_answer_is_a_window() {
        let mut w = ComboWindow::default();
        w.note_request(SkillEnum::TkReadydown, 10.0);
        assert_eq!(w.stance_shown(SkillEnum::TkReadydown, 2.0, 11.5), Some(SkillEnum::TkDownkick));
    }

    #[test]
    fn the_kick_closes_its_window() {
        let mut w = ComboWindow::default();
        w.stance_shown(SkillEnum::TkReadyturn, 2.0, 5.0);
        assert!(matches!(w.mark(SkillEnum::TkTurnkick, 5.5), ComboMark::Ready { .. }));
        assert!(w.skill_used(SkillEnum::TkTurnkick, 5.6).is_empty());
        assert_eq!(w.mark(SkillEnum::TkTurnkick, 5.7), ComboMark::Waiting);
    }

    #[test]
    fn esma_waits_for_its_ready_status() {
        let mut w = ComboWindow::default();
        assert_eq!(w.mark(SkillEnum::SlSma, 1.0), ComboMark::Waiting);
        w.sma_ready(true, 3.0, 1.0);
        assert!(w.is_open(SkillEnum::SlSma, 2.0));
        w.pressed(SkillEnum::SlSma, 10, 2.0);
        assert_eq!(w.resend_due(2.15), Some((SkillEnum::SlSma, 10)));
        w.sma_ready(false, 0.0, 2.5);
        assert!(!w.is_open(SkillEnum::SlSma, 2.6));
    }

    #[test]
    fn a_rankers_window_takes_any_kick_and_chains() {
        let mut w = ComboWindow { ranker: true, chains: true, ..Default::default() };
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 2.0, 10.0), Some(SkillEnum::TkStormkick));
        for k in KICKS {
            assert!(w.is_open(k, 10.5), "{k:?}");
        }
        // Heel Drop lands: the other three open again for the full window
        assert_eq!(w.skill_used(SkillEnum::TkDownkick, 11.5).len(), 3);
        // the same blow's second line keeps the chain
        assert!(w.skill_used(SkillEnum::TkDownkick, 11.52).is_empty());
        assert!(w.is_open(SkillEnum::TkTurnkick, 11.6));
        assert!(!w.is_open(SkillEnum::TkDownkick, 11.6));
        assert!(w.is_open(SkillEnum::TkTurnkick, 13.4));
        // a press in the chain is sent again until it lands
        w.pressed(SkillEnum::TkTurnkick, 7, 11.7);
        assert_eq!(w.resend_due(11.85), Some((SkillEnum::TkTurnkick, 7)));
        // not a ranker: only the stance's own kick
        let mut w = ComboWindow::default();
        w.stance_shown(SkillEnum::TkReadystorm, 2.0, 10.0);
        assert!(!w.is_open(SkillEnum::TkDownkick, 10.5));
        assert!(w.skill_used(SkillEnum::TkStormkick, 10.6).is_empty());
    }

    #[test]
    fn a_wrong_kick_inside_another_kicks_window_is_held_back() {
        let mut w = ComboWindow::default();
        // no window: a kick is not held back here (the server drops it alone, nothing to lose)
        assert!(!w.wrong_kick(SkillEnum::TkTurnkick, 1.0));
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 1.5, 10.0), Some(SkillEnum::TkStormkick));
        assert!(w.wrong_kick(SkillEnum::TkTurnkick, 10.2));
        assert!(w.wrong_kick(SkillEnum::TkCounter, 10.2));
        assert!(!w.wrong_kick(SkillEnum::TkStormkick, 10.2));
        // not a kick: never held back here
        assert!(!w.wrong_kick(SkillEnum::TkReadyturn, 10.2));
        // the lit kick is still open after the wrong press
        assert!(w.is_open(SkillEnum::TkStormkick, 10.3));
        // the window over: nothing held back
        assert!(!w.wrong_kick(SkillEnum::TkTurnkick, 11.6));
        // a ranker: every kick is open, then the kick just used is the wrong one (it would end the chain)
        let mut r = ComboWindow { ranker: true, chains: true, ..Default::default() };
        r.stance_shown(SkillEnum::TkReadydown, 1.5, 20.0);
        assert!(!r.wrong_kick(SkillEnum::TkTurnkick, 20.1));
        r.skill_used(SkillEnum::TkTurnkick, 20.3);
        assert!(r.wrong_kick(SkillEnum::TkTurnkick, 20.9));
        assert!(!r.wrong_kick(SkillEnum::TkStormkick, 20.9));
    }

    #[test]
    fn a_top_ten_taekwon_under_lv_90_chains_from_its_stance_kick() {
        // tk-low0: rank 1 at base 60. The stance opens only its own kick (castbegin wants pc_is_taekwon_ranker),
        // but the kick landed chains the other three (skill_combo asks pc_famerank alone)
        let mut w = ComboWindow { chains: true, ..Default::default() };
        assert_eq!(w.stance_shown(SkillEnum::TkReadystorm, 1.78, 10.0), Some(SkillEnum::TkStormkick));
        assert!(!w.is_open(SkillEnum::TkDownkick, 10.1));
        assert!(w.wrong_kick(SkillEnum::TkDownkick, 10.1), "nothing on its way yet: Heel Drop would end the window");
        // Tornado Kick pressed (its act delay keeps it a few tries), Heel Drop pressed before it lands: queued
        w.pressed(SkillEnum::TkStormkick, 7, 10.1);
        assert!(!w.wrong_kick(SkillEnum::TkDownkick, 10.2));
        assert!(w.queue_after_press(SkillEnum::TkDownkick, 7, 10.2));
        assert_eq!(w.queued(), Some(SkillEnum::TkDownkick));
        // Tornado Kick lands: the other three open, Heel Drop is the press now, sent at once and again until it lands
        assert_eq!(w.skill_used(SkillEnum::TkStormkick, 10.3).len(), 3);
        assert_eq!(w.resend_due(10.3), Some((SkillEnum::TkDownkick, 7)));
        assert_eq!(w.resend_due(10.33), None);
        assert_eq!(w.resend_due(10.37), Some((SkillEnum::TkDownkick, 7)));
        assert_eq!(w.skill_used(SkillEnum::TkDownkick, 10.6).len(), 3);
        assert!(w.is_open(SkillEnum::TkTurnkick, 12.3));
        assert!(!w.is_open(SkillEnum::TkDownkick, 10.7));
        // not in the top 10: the kick ends it, and another kick is still held back while one is on its way
        let mut w = ComboWindow::default();
        w.stance_shown(SkillEnum::TkReadystorm, 1.78, 10.0);
        w.pressed(SkillEnum::TkStormkick, 7, 10.1);
        assert!(w.wrong_kick(SkillEnum::TkDownkick, 10.2));
        assert!(w.skill_used(SkillEnum::TkStormkick, 10.3).is_empty());
        assert!(!w.is_open(SkillEnum::TkDownkick, 10.4));
    }

    #[test]
    fn quick_kicks_queue_behind_the_one_on_its_way() {
        // tk-a0: Heel Drop landed, Roundhouse pressed (inside Heel Drop's act delay, sent again), then Counter Kick
        // pressed 0.3 s later: Counter used to replace Roundhouse, which never landed
        let mut w = ComboWindow { ranker: true, chains: true, ..Default::default() };
        w.stance_shown(SkillEnum::TkReadystorm, 1.78, 10.0);
        w.skill_used(SkillEnum::TkDownkick, 10.5);
        w.pressed(SkillEnum::TkTurnkick, 7, 10.55);
        assert!(w.queue_after_press(SkillEnum::TkCounter, 7, 10.85));
        assert_eq!(w.resend_due(10.9), Some((SkillEnum::TkTurnkick, 7)));
        // bk: the kick last in line pressed again is that same press (a double-tap): taken, not queued twice
        assert!(w.queue_after_press(SkillEnum::TkCounter, 7, 10.9));
        assert_eq!(w.queued_all(), vec![SkillEnum::TkCounter]);
        w.skill_used(SkillEnum::TkTurnkick, 10.95);
        assert_eq!(w.resend_due(10.95), Some((SkillEnum::TkCounter, 7)));
        // no press on its way: nothing queued, a press goes out at once
        let mut w = ComboWindow { ranker: true, chains: true, ..Default::default() };
        w.stance_shown(SkillEnum::TkReadystorm, 1.78, 20.0);
        assert!(!w.queue_after_press(SkillEnum::TkDownkick, 7, 20.1));
        // the window shut with the press never landing: the queue goes with it
        w.pressed(SkillEnum::TkDownkick, 7, 20.1);
        assert!(w.queue_after_press(SkillEnum::TkTurnkick, 7, 20.2));
        assert_eq!(w.resend_due(22.0), None);
        assert_eq!(w.queued(), None);
    }

    /// bk: a playtester's "2 or 3 at most": mashed X-Y-B-RT while Tornado Kick was on its way kept only the last press
    /// (RT), so Heel Drop and Roundhouse never went. Now they land in the order pressed, a double-tap is one press,
    /// and the line stops at QUEUE_MAX
    #[test]
    fn mashed_kicks_land_in_the_order_pressed() {
        let mut w = ComboWindow { ranker: true, chains: true, ..Default::default() };
        w.stance_shown(SkillEnum::TkReadystorm, 1.68, 10.0);
        w.pressed(SkillEnum::TkStormkick, 7, 10.05);
        for (k, at) in [(SkillEnum::TkDownkick, 10.1), (SkillEnum::TkDownkick, 10.15), (SkillEnum::TkTurnkick, 10.2), (SkillEnum::TkCounter, 10.3)] {
            assert!(w.queue_after_press(k, 7, at));
        }
        assert_eq!(w.queued_all(), vec![SkillEnum::TkDownkick, SkillEnum::TkTurnkick, SkillEnum::TkCounter]);
        let mut landed = vec![SkillEnum::TkStormkick];
        let mut t = 10.4;
        w.skill_used(SkillEnum::TkStormkick, t);
        while let Some((k, _)) = w.resend_due(t) {
            t += 0.42;
            w.skill_used(k, t);
            landed.push(k);
        }
        assert_eq!(landed, vec![SkillEnum::TkStormkick, SkillEnum::TkDownkick, SkillEnum::TkTurnkick, SkillEnum::TkCounter]);
        // the chain is still open for the other three after the last
        assert!(w.is_open(SkillEnum::TkStormkick, t + 0.1));
        // a full line: the last press is replaced, the earlier ones kept
        let mut w = ComboWindow { ranker: true, chains: true, ..Default::default() };
        w.stance_shown(SkillEnum::TkReadystorm, 1.68, 20.0);
        w.pressed(SkillEnum::TkStormkick, 7, 20.05);
        for k in [SkillEnum::TkDownkick, SkillEnum::TkTurnkick, SkillEnum::TkCounter, SkillEnum::TkDownkick] {
            assert!(w.queue_after_press(k, 7, 20.1));
        }
        assert_eq!(w.queued_all(), vec![SkillEnum::TkDownkick, SkillEnum::TkTurnkick, SkillEnum::TkDownkick]);
    }

    /// bk: the cue says when the next kick lands (after the last blow's act delay) and how long the window has left
    #[test]
    fn the_cue_waits_out_the_act_delay() {
        assert!((act_delay_secs(300) - 0.4).abs() < 1e-6);
        assert!((act_delay_secs(0) - 0.4).abs() < 1e-6);
        let mut w = ComboWindow { ranker: true, chains: true, act_secs: 0.35, ..Default::default() };
        w.stance_shown(SkillEnum::TkReadystorm, 1.68, 10.0);
        let ComboMark::Ready { wait, .. } = w.mark(SkillEnum::TkDownkick, 10.1) else { panic!("lit") };
        assert!((wait - 0.25).abs() < 1e-3);
        let ComboMark::Ready { wait, ready_age, left, .. } = w.mark(SkillEnum::TkDownkick, 10.5) else { panic!("lit") };
        assert_eq!(wait, 0.0);
        assert!((ready_age - 0.15).abs() < 1e-3 && left > 0.6);
        // a kick lands: the others wait its act delay again
        w.skill_used(SkillEnum::TkDownkick, 11.0);
        assert!(matches!(w.mark(SkillEnum::TkTurnkick, 11.1), ComboMark::Ready { wait, .. } if wait > 0.2));
        assert!(matches!(w.mark(SkillEnum::TkTurnkick, 11.4), ComboMark::Ready { wait, .. } if wait == 0.0));
        // a Monk's follower: no act delay of its own here (its window already starts after it)
        let mut m = ComboWindow { act_secs: 0.35, ..Default::default() };
        m.combo_delay(0.5, 1.0);
        m.skill_used(SkillEnum::MoTripleattack, 1.02);
        assert!(matches!(m.mark(SkillEnum::MoChaincombo, 1.1), ComboMark::Ready { wait, .. } if wait == 0.0));
    }

    #[test]
    fn a_monk_follower_pressed_early_waits_for_its_window() {
        let mut w = ComboWindow::default();
        w.combo_delay(0.5, 1.0);
        assert_eq!(w.skill_used(SkillEnum::MoTripleattack, 1.02), &[SkillEnum::MoChaincombo, SkillEnum::SrDragoncombo]);
        w.pressed(SkillEnum::MoChaincombo, 5, 1.1);
        // Combo Finish before Chain Combo lands: queued, not sent (it would be dropped)
        assert!(w.queue_after_press(SkillEnum::MoCombofinish, 5, 1.2));
        // a skill outside the chain is never queued
        assert!(!w.queue_after_press(SkillEnum::MoBodyrelocation, 5, 1.2));
        w.combo_delay(0.5, 1.3);
        assert_eq!(w.skill_used(SkillEnum::MoChaincombo, 1.31), &[SkillEnum::MoCombofinish]);
        assert_eq!(w.resend_due(1.31), Some((SkillEnum::MoCombofinish, 5)));
    }

    #[test]
    fn a_combo_delay_opens_the_blows_followers() {
        let mut w = ComboWindow::default();
        w.combo_delay(0.8, 1.0);
        assert_eq!(w.skill_used(SkillEnum::MoTripleattack, 1.05), &[SkillEnum::MoChaincombo, SkillEnum::SrDragoncombo]);
        assert!(w.is_open(SkillEnum::MoChaincombo, 1.5));
        // the window runs 0.3 s past the delay: the only part that takes the follower
        assert!(w.is_open(SkillEnum::MoChaincombo, 2.1));
        assert!(!w.is_open(SkillEnum::MoChaincombo, 2.2));
        w.combo_delay(0.7, 1.6);
        assert_eq!(w.skill_used(SkillEnum::MoChaincombo, 1.62), &[SkillEnum::MoCombofinish]);
        assert!(!w.is_open(SkillEnum::MoChaincombo, 1.7));
        assert!(w.is_open(SkillEnum::MoCombofinish, 1.7));
        // the finish with nothing after it ends the chain
        assert!(w.skill_used(SkillEnum::MoCombofinish, 2.0).is_empty());
        assert!(!w.is_open(SkillEnum::MoCombofinish, 2.1));
    }

    #[test]
    fn asura_lights_up_but_never_waits() {
        let w = ComboWindow::default();
        assert_eq!(w.mark(SkillEnum::MoExtremityfist, 0.0), ComboMark::None);
        assert_eq!(w.mark(SkillEnum::MgFirebolt, 0.0), ComboMark::None);
    }

    #[test]
    fn the_kick_window_follows_agi_and_dex() {
        assert!((kick_window_secs(1, 1) - 2.294).abs() < 1e-3);
        assert!((kick_window_secs(100, 100) - 1.7).abs() < 1e-3);
        assert!((kick_window_secs(500, 500) - 0.3).abs() < 1e-3);
    }
}
