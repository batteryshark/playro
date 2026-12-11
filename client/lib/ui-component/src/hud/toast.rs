//! pB2 (Track B 7): short feedback toasts, Genshin style: a small glass pill in the upper middle that fades in, holds
//! a moment and fades out, never taking a tap. Level up and job level up (the character's levels rising), a quest
//! done (it left the log with no step of the same name taking its place), an item stored or put in the cart (the
//! client tells). Drawn over every window. (nc: saves and cloud syncs are chat lines now, client/src/save_notes.rs.)
use crate::BuildCtx;
use crate::glass as g;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// A toast's whole life on screen, seconds
pub const TOAST_SECS: f32 = 2.6;
const FADE_IN: f32 = 0.18;
const FADE_OUT: f32 = 0.5;
/// At most this many at once (the oldest gives way)
const MAX: usize = 3;

/// What a toast says, for its accent
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Level,
    JobLevel,
    Quest,
    Stored,
    Cart,
    /// mH-4: a short note ("No healing items")
    Note,
    /// mF: one of PlayRO's achievements done
    Achievement,
    /// qs: the server refused to store, cart or drop an item (and the Server Rules row that would allow it)
    Refused,
    /// fm: a treasure chest tapped in a field: its exploration achievement
    Treasure,
}

impl ToastKind {
    fn accent(self) -> [f32; 4] {
        match self {
            ToastKind::Level => g::rgba(240, 190, 60, 1.0),
            ToastKind::JobLevel => g::rgba(120, 200, 110, 1.0),
            ToastKind::Quest => g::rgba(250, 160, 60, 1.0),
            ToastKind::Stored | ToastKind::Cart => g::rgba(110, 168, 246, 1.0),
            ToastKind::Note => g::rgba(150, 160, 185, 1.0),
            ToastKind::Achievement | ToastKind::Treasure => g::rgba(196, 152, 72, 1.0),
            ToastKind::Refused => g::rgba(226, 120, 80, 1.0),
        }
    }

    /// How long it shows, seconds
    fn life(self) -> f32 {
        // qs: a refusal and its Server Rules row are read, not glanced at
        // fm: and a treasure chest's (it vanished as it was tapped: what it was must not go by in a blink)
        if matches!(self, ToastKind::Refused | ToastKind::Treasure) { 4.5 } else { TOAST_SECS }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Toast {
    kind: ToastKind,
    /// Bold, first ("Level up", "Stored")
    title: String,
    /// After it, in the softer ink ("Base Lv 12", "Red Potion")
    detail: String,
    /// Stored / Cart: how many (the same item again while it shows adds up)
    count: u32,
    /// The UI's clock when it was first drawn
    born: Option<f32>,
    /// fx3 (rv3 W10): news about the world ("New area"), not about the sheet: it waits while a glass sheet is up
    world: bool,
}

/// The toasts waiting and showing, and what the HUD saw last (to notice a level, a quest or a save)
#[derive(Debug, Default)]
pub struct Toasts {
    list: Vec<Toast>,
    /// (character name, base level, job level, stat points) last seen
    levels: Option<(String, u16, u32, u32)>,
    /// fy1 (rv4 H1): the level-up banner's points: the stat points before the level and the banner's levels part; the
    /// gain is what came since (the points' packet may come a frame after the level's)
    level_points: Option<(u32, String, u32)>,
    /// fy1 (rv4 H5): a quest's completion banner whose rewards are still being counted: (quest title, the EXP and
    /// levels the frame before it left the log, frames left to count)
    quest_reward: Option<(String, (u64, u64, u16, u32), u32)>,
    /// (base EXP, job EXP, base level, job level) the frame before
    exp_prev: Option<(u64, u64, u16, u32)>,
    /// fy1 (rv4 H5): a banner waiting for the one showing (a quest's completion and the level it gave)
    pub next_banner: Option<(String, String)>,
    /// (character name, the quests in the log) last seen
    quests: Option<(String, Vec<u32>)>,
    /// fx1 (rv1 F5, D1): a level up or a boss's arrival, shown as a banner in the area banner's style: (title, sub
    /// line, when first drawn)
    pub level_banner: Option<(String, String, Option<f32>)>,
    /// fx1 (rv1 D1): the bosses whose arrival was announced
    pub bosses_seen: Vec<u32>,
}

impl Toasts {
    fn push(&mut self, kind: ToastKind, title: &str, detail: String, count: u32) {
        if matches!(kind, ToastKind::Stored | ToastKind::Cart)
            && let Some(t) = self.list.iter_mut().find(|t| t.kind == kind && t.detail == detail)
        {
            t.count = t.count.saturating_add(count);
            t.born = None;
            return;
        }
        // a newer level replaces the one still showing
        if matches!(kind, ToastKind::Level | ToastKind::JobLevel) {
            self.list.retain(|t| t.kind != kind);
        }
        self.list.push(Toast { kind, title: title.to_string(), detail, count, born: None, world: false });
        if self.list.len() > MAX {
            self.list.remove(0);
        }
    }

    /// The client: `count` of an item went into storage
    pub fn stored(&mut self, name: &str, count: u32) {
        self.push(ToastKind::Stored, "Stored", name.to_string(), count.max(1));
    }

    /// The client: `count` of an item went into the cart
    pub fn carted(&mut self, name: &str, count: u32) {
        self.push(ToastKind::Cart, "Added to cart", name.to_string(), count.max(1));
    }

    /// mH-4: a short note (a newer one replaces it)
    pub fn note(&mut self, title: &str, detail: &str) {
        self.list.retain(|t| t.kind != ToastKind::Note);
        self.push(ToastKind::Note, title, detail.to_string(), 0);
    }

    /// qs: the server refused an item ("Can't store", "Blue Potion · quest item"), and the Server Rules row that would
    /// allow it under it ("Server Rules", "Quality of life > Store any item"); they replace an earlier refusal
    pub fn refused(&mut self, title: &str, detail: &str, hint: Option<&str>) {
        self.list.retain(|t| t.kind != ToastKind::Refused);
        self.push(ToastKind::Refused, title, detail.to_string(), 0);
        if let Some(h) = hint {
            self.push(ToastKind::Refused, "Game rules", h.to_string(), 0);
        }
    }

    /// fx1 (rv1 D1): a boss came into sight: its name as a banner, once a boss
    pub fn boss_arrived(&mut self, id: u32, name: &str) {
        if self.bosses_seen.contains(&id) {
            return;
        }
        self.bosses_seen.push(id);
        if self.bosses_seen.len() > 32 {
            self.bosses_seen.remove(0);
        }
        self.level_banner = Some((name.to_string(), "Boss".to_string(), None));
    }

    /// mF: the client: an achievement was done
    pub fn achievement(&mut self, name: &str) {
        self.push(ToastKind::Achievement, "Achievement", name.to_string(), 1);
    }

    /// fm: a treasure chest was tapped: "Treasure found!", its achievement
    pub fn treasure(&mut self, title: &str, detail: &str) {
        self.push(ToastKind::Treasure, title, detail.to_string(), 0);
    }

    /// fx3 (rv3 W10): a new area found: held while a sheet is up
    pub fn area(&mut self, name: &str) {
        self.push(ToastKind::Note, "New area", name.to_string(), 1);
        if let Some(t) = self.list.last_mut() {
            t.world = true;
        }
    }

    /// fx3 (rv3 F9): a quest came in, a warper place opened ("New quest" · "First Battle")
    pub fn quest_news(&mut self, title: &str, detail: &str) {
        self.push(ToastKind::Quest, title, detail.to_string(), 1);
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Notices what changed since the last look: a level, a quest gone
    pub fn watch(&mut self, ctx: &BuildCtx) {
        let c = &*ctx.character;
        // levels: only for the same character, once it has some (not at login, nor a job change's job level 1)
        let now = (c.name.clone(), c.base_level, c.job_level, c.status_point);
        if let Some((name, base, job, sp_before)) = self.levels.clone()
            && name == now.0
            && base > 0
        {
            // fx1 (rv1 F5): the loop's reward is a banner, not the toast "HP is full" gets; base and job in one
            let mut parts = Vec::new();
            if now.1 > base {
                parts.push(format!("Base {}", now.1));
            }
            if job > 0 && now.2 > job {
                parts.push(format!("Job {}", now.2));
            }
            if !parts.is_empty() {
                let levels = parts.join(" · ");
                // fy1 (rv4 H1): the points the level gave ("+15 stat points"), not the unspent total
                self.level_points = (now.1 > base).then(|| (sp_before, levels.clone(), 0));
                self.show_banner("Level up", levels);
            }
        }
        // fy1 (rv4 H1): the gain follows a points packet that came after the level's, while the banner shows
        if let Some((before, levels, best)) = &mut self.level_points {
            let showing = self.level_banner.as_ref().is_some_and(|b| b.0 == "Level up" && b.1.starts_with(levels.as_str()))
                || self.next_banner.as_ref().is_some_and(|b| b.0 == "Level up" && b.1.starts_with(levels.as_str()));
            if !showing || c.name != now.0 {
                self.level_points = None;
            } else {
                *best = (*best).max(c.status_point.saturating_sub(*before));
                let sub = level_sub(levels, *best);
                for b in [self.level_banner.as_mut().map(|b| (&b.0, &mut b.1)), self.next_banner.as_mut().map(|b| (&b.0, &mut b.1))]
                    .into_iter()
                    .flatten()
                {
                    if b.0 == "Level up" && b.1.starts_with(levels.as_str()) {
                        *b.1 = sub.clone();
                    }
                }
            }
        }
        if !c.name.is_empty() {
            self.levels = Some(now);
        }
        // quests: one that left the log is done, unless a quest of the same title came in its place (a step)
        let ids: Vec<u32> = ctx.quest_log.quests.iter().map(|q| q.id).collect();
        if let Some((name, before)) = self.quests.take()
            && name == c.name
        {
            let title = |id: u32| ctx.data.quest_display.as_ref().map(|t| t.title(id)).unwrap_or_default();
            let added: Vec<String> = ids.iter().filter(|id| !before.contains(id)).map(|&id| title(id)).collect();
            let gone: Vec<u32> = before.into_iter().filter(|id| !ids.contains(id)).collect();
            // a whole log gone at once is a reload, not a dozen quests done
            if gone.len() <= 2 {
                for id in gone {
                    let t = title(id);
                    if !added.contains(&t) {
                        let t = if t.is_empty() || t == "Unknown Quest" { "Quest".to_string() } else { t };
                        // fy1 (rv4 H5): a moment, not a pill the size of a sale's: the banner, its rewards under
                        // the name as the server's EXP comes in
                        let exp = self.exp_prev.unwrap_or((c.base_exp, c.job_exp, c.base_level, c.job_level));
                        self.quest_reward = Some((t.clone(), exp, QUEST_REWARD_FRAMES));
                        self.show_banner("Quest complete", t);
                        // fy3 (rv4 M2): and heard
                        nostalre_ui::cue::cue(nostalre_ui::cue::Cue::QuestDone);
                    }
                }
            }
        }
        if !c.name.is_empty() {
            self.quests = Some((c.name.clone(), ids));
        }
        // fy1 (rv4 H5): the quest's EXP, counted for a moment after it left the log (a script gives it just before
        // or after), on the banner's second line
        if let Some((title, (b0, j0, bl, jl), frames)) = &mut self.quest_reward {
            *frames = frames.saturating_sub(1);
            let base = if c.base_level == *bl { c.base_exp.saturating_sub(*b0) } else { 0 };
            let job = if c.job_level == *jl { c.job_exp.saturating_sub(*j0) } else { 0 };
            let sub = quest_sub(title, base, job);
            let title = title.clone();
            for b in [self.level_banner.as_mut().map(|b| (&b.0, &mut b.1)), self.next_banner.as_mut().map(|b| (&b.0, &mut b.1))]
                .into_iter()
                .flatten()
            {
                if b.0 == "Quest complete" && b.1.starts_with(title.as_str()) {
                    *b.1 = sub.clone();
                }
            }
            if *frames == 0 {
                self.quest_reward = None;
            }
        }
        self.exp_prev = Some((c.base_exp, c.job_exp, c.base_level, c.job_level));
    }

    /// fy1 (rv4 H5): a banner now, or after the one showing
    fn show_banner(&mut self, title: &str, sub: String) {
        match &self.level_banner {
            Some(b) if b.0 != title => self.next_banner = Some((title.to_string(), sub)),
            _ => self.level_banner = Some((title.to_string(), sub, None)),
        }
    }

    /// The banner showing is done: the one waiting comes up
    pub fn banner_done(&mut self) {
        self.level_banner = self.next_banner.take().map(|(t, s)| (t, s, None));
    }

    /// Draws the toasts in the upper middle, the newest under the older ones, from `top` down, each ending left of
    /// `right` when given (moved left from the middle as far as needed)
    pub fn draw(&mut self, ui: &mut UiFrame, top: f32, right: Option<f32>) {
        let now = ui.elapsed_secs;
        self.list.retain(|t| t.born.is_none_or(|b| now - b < t.kind.life()));
        let scale = g::BODY;
        let lh = g::line(ui, scale);
        let h = (lh + 16.0).ceil();
        // ul (audit: refusal toasts drew over the sheet's section headers): with a glass sheet up, the toasts sit on
        // its bottom edge (half over the foot's padding, half under the sheet; on the screen), the newest lowest, so
        // they cover neither its headers nor (upright, where the foot's buttons reach the middle) its buttons
        // fy2 (rv4 S2): never on the sheet's content: a strip above the sheet (or under it) where the screen has one,
        // else the toasts wait (unshown, their time not started) until it closes, as tips do
        let sheet = g::sheet_on_screen(ui);
        let sh = ui.ctx.screen_height;
        let (mut y, right, floor) = match sheet {
            Some(r) => {
                let (above, below) = (r.y - 8.0, sh - (r.y + r.h) - 8.0);
                let n = self.list.iter().filter(|t| !t.world || t.born.is_some()).count() as f32;
                if above >= h {
                    let fit = ((above + 6.0) / (h + 6.0)).floor().min(n.max(1.0));
                    ((r.y - 6.0 - fit * (h + 6.0) + 6.0).max(4.0).floor(), None, r.y - 2.0)
                } else if below >= h {
                    ((r.y + r.h + 8.0).floor(), None, sh - 2.0)
                } else {
                    (0.0, None, -1.0)
                }
            }
            None => (top, right, f32::MAX),
        };
        let sw = ui.ctx.screen_width;
        for t in &mut self.list {
            if sheet.is_some() && t.world && t.born.is_none() {
                continue;
            }
            // fy2 (rv4 S2): no room left in the strip: this one waits for the sheet to close
            if y + h > floor {
                if t.born.is_none() {
                    continue;
                }
                break;
            }
            let born = *t.born.get_or_insert(now);
            let a = alpha(now - born, t.kind.life());
            let detail = if t.count > 1 { format!("{} × {}", t.detail, t.count) } else { t.detail.clone() };
            let dot = 10.0;
            let (pad, gap) = (16.0, 8.0);
            let tw = g::measure_bold(ui, &t.title, scale);
            let room = (sw * 0.6).min(560.0) - 2.0 * pad - dot - 2.0 * gap - tw;
            let detail = g::fit(ui, &detail, room.max(40.0), scale);
            let dw = if detail.is_empty() { 0.0 } else { gap + g::measure(ui, &detail, scale) };
            let w = (pad + dot + gap + tw + dw + pad).ceil();
            // a short rise as it comes in
            let rise = (1.0 - ((now - born) / FADE_IN).clamp(0.0, 1.0)) * 8.0;
            let mut x0 = ((sw - w) / 2.0).floor();
            if let Some(right) = right
                && x0 + w > right
            {
                x0 = (right - w).max(8.0).floor();
            }
            let r = Rect::new(x0, (y - rise).floor(), w, h);
            // fy1 (rv4 C1): a toast is transient information: the navy glass (as the chat, the pickups, the hints and
            // the banners' ribbon), not the cream glass of what the player owns or presses
            g::push(ui, g::rounded(Rect::new(r.x, r.y + 1.5, r.w, r.h), h / 2.0, [0.0, 0.0, 0.0, 0.22 * a]));
            g::info_surface(ui, r, h / 2.0, a);
            let c = t.kind.accent();
            g::push(ui, g::rounded(Rect::new(r.x + pad, r.y + (h - dot) / 2.0, dot, dot), dot / 2.0, [c[0], c[1], c[2], a]));
            let baseline = g::baseline_in(ui, r, scale);
            let ink = [g::INFO_INK[0], g::INFO_INK[1], g::INFO_INK[2], a];
            let soft = [g::INFO_INK_SOFT[0], g::INFO_INK_SOFT[1], g::INFO_INK_SOFT[2], a];
            let x = r.x + pad + dot + gap;
            g::text_bold(ui, x, baseline, &t.title, ink, scale);
            if !detail.is_empty() {
                g::text(ui, x + tw + gap, baseline, &detail, soft, scale);
            }
            y += h + 6.0;
        }
    }
}

/// fy1 (rv4 H5): how many frames a quest's EXP is counted after it left the log (about a second)
const QUEST_REWARD_FRAMES: u32 = 60;

/// fy1 (rv4 H1): the level-up banner's line: the levels, then the points the level gave
fn level_sub(levels: &str, gain: u32) -> String {
    if gain > 0 { format!("{levels} · +{gain} stat points") } else { levels.to_string() }
}

/// fy1 (rv4 H5): the quest banner's line: its name, then the EXP it gave
fn quest_sub(title: &str, base: u64, job: u64) -> String {
    let group = |n: u64| crate::helper::format::format_thousands(n as i64);
    match (base, job) {
        (0, 0) => title.to_string(),
        (b, 0) => format!("{title} · +{} base EXP", group(b)),
        (0, j) => format!("{title} · +{} job EXP", group(j)),
        (b, j) => format!("{title} · +{} base · +{} job EXP", group(b), group(j)),
    }
}

/// A toast's opacity `t` seconds into a life of `life`
fn alpha(t: f32, life: f32) -> f32 {
    if t < 0.0 || t >= life {
        0.0
    } else if t < FADE_IN {
        t / FADE_IN
    } else if t > life - FADE_OUT {
        (life - t) / FADE_OUT
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_game::quest::{Quest, QuestLog};

    fn quest(id: u32) -> Quest {
        Quest { id, active: true, end_time: None, objectives: Vec::new() }
    }

    #[test]
    fn a_refusal_and_its_rule_show_together_and_replace_an_earlier_one() {
        let mut t = Toasts::default();
        t.refused("Can't store", "Blue Potion · quest item", Some("Quality of life > Store any item"));
        assert_eq!(t.list.len(), 2);
        assert_eq!(t.list[1].title, "Game rules");
        t.refused("Can't drop", "Crate · quest item", None);
        assert_eq!(t.list.len(), 1);
        assert_eq!(t.list[0].title, "Can't drop");
        assert!(ToastKind::Refused.life() > TOAST_SECS);
    }

    #[test]
    fn news_toasts_say_what_came_and_an_area_waits_for_sheets() {
        let mut t = Toasts::default();
        t.quest_news("New quest", "First Battle");
        t.area("Prontera Field 5");
        assert_eq!(t.list[0].title, "New quest");
        assert_eq!(t.list[0].detail, "First Battle");
        assert!(!t.list[0].world && t.list[1].world);
        assert_eq!(t.list[1].title, "New area");
    }

    #[test]
    fn a_level_up_toasts_but_logging_in_does_not() {
        let mut c = Character { name: "Hero".into(), base_level: 10, job_level: 5, ..Default::default() };
        let data = DataTable::default();
        let mut t = Toasts::default();
        t.watch(&BuildCtx::test(&mut c, &data));
        assert!(t.is_empty(), "the first look only remembers");
        c.base_level = 11;
        c.job_level = 6;
        c.status_point = 3;
        t.watch(&BuildCtx::test(&mut c, &data));
        // fx1 (rv1 F5): one banner for both
        assert_eq!(t.level_banner.as_ref().map(|b| b.1.as_str()), Some("Base 11 · Job 6 · +3 stat points"));
        t.level_banner = None;
        // fy1 (rv4 H1): with points unspent the banner says what the level gave, also when the points come a frame
        // late; spending them while it shows does not take the line back
        c.status_point = 30;
        t.watch(&BuildCtx::test(&mut c, &data));
        c.base_level = 12;
        t.watch(&BuildCtx::test(&mut c, &data));
        assert_eq!(t.level_banner.as_ref().map(|b| b.1.as_str()), Some("Base 12"));
        c.status_point = 45;
        t.watch(&BuildCtx::test(&mut c, &data));
        assert_eq!(t.level_banner.as_ref().map(|b| b.1.as_str()), Some("Base 12 · +15 stat points"));
        c.status_point = 40;
        t.watch(&BuildCtx::test(&mut c, &data));
        assert_eq!(t.level_banner.as_ref().map(|b| b.1.as_str()), Some("Base 12 · +15 stat points"));
        t.level_banner = None;
        // a job change (job level back to 1), then another character: nothing
        c.job_level = 1;
        t.watch(&BuildCtx::test(&mut c, &data));
        c.name = "Other".into();
        c.base_level = 50;
        t.watch(&BuildCtx::test(&mut c, &data));
        assert!(t.level_banner.is_none());
    }

    #[test]
    fn a_quest_leaving_the_log_is_done_unless_it_is_a_step() {
        let mut c = Character { name: "Hero".into(), base_level: 10, ..Default::default() };
        let data = DataTable::default();
        let mut t = Toasts::default();
        let mut log = QuestLog::default();
        log.add(quest(1));
        log.add(quest(2));
        let watch = |t: &mut Toasts, c: &mut Character, log: &QuestLog| {
            let mut ctx = BuildCtx::test(c, &data);
            ctx.quest_log = Box::leak(Box::new(QuestLog { quests: log.quests.clone() }));
            t.watch(&ctx);
        };
        watch(&mut t, &mut c, &log);
        // a step: 1 replaced by 3 of the same (empty, no table) title
        log.remove(1);
        log.add(quest(3));
        watch(&mut t, &mut c, &log);
        assert!(t.is_empty());
        log.remove(2);
        watch(&mut t, &mut c, &log);
        // fy1 (rv4 H5): a banner with what the quest gave, counted as the EXP comes in
        assert!(t.is_empty());
        assert_eq!(t.level_banner.as_ref().map(|b| (b.0.as_str(), b.1.as_str())), Some(("Quest complete", "Quest")));
        c.base_exp += 500;
        c.job_exp += 1200;
        watch(&mut t, &mut c, &log);
        assert_eq!(t.level_banner.as_ref().map(|b| b.1.as_str()), Some("Quest · +500 base · +1,200 job EXP"));
        // a level up then waits for it
        c.base_level = 11;
        watch(&mut t, &mut c, &log);
        assert_eq!(t.next_banner.as_ref().map(|b| b.0.as_str()), Some("Level up"));
        t.banner_done();
        assert_eq!(t.level_banner.as_ref().map(|b| b.0.as_str()), Some("Level up"));
    }

    #[test]
    fn a_save_shows_no_toast_and_stores_add_up() {
        let mut c = Character::default();
        let data = DataTable::default();
        let mut t = Toasts::default();
        // nc: a save or a sync is a chat line now (save_status::SaveWatch), never a pill
        nostalre_game::save_status::note_saved(12, 34);
        nostalre_game::save_status::note_synced(12, 35);
        t.watch(&BuildCtx::test(&mut c, &data));
        t.watch(&BuildCtx::test(&mut c, &data));
        assert!(t.is_empty());
        t.stored("Jellopy", 2);
        t.stored("Jellopy", 3);
        t.carted("Jellopy", 1);
        assert_eq!(t.list.len(), 2);
        assert_eq!(t.list[0].count, 5);
    }

    #[test]
    fn a_toast_fades_in_holds_and_out() {
        assert_eq!(alpha(0.0, TOAST_SECS), 0.0);
        assert_eq!(alpha(1.0, TOAST_SECS), 1.0);
        assert!(alpha(TOAST_SECS - 0.1, TOAST_SECS) < 0.5);
        assert_eq!(alpha(TOAST_SECS, TOAST_SECS), 0.0);
    }
}
