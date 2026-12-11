//! Skills: the job's tree (rAthena's skill tree, `nostalre_game::skill_tree`), one page per job of its line.
//! A skill sits a column right of everything it needs; what it needs from an earlier job sits faded in the
//! first column. Lines run from a skill to the ones it opens.
use super::bar_picker::ToBar;
use super::frame::{self, Hint, ICON, Key, Keys, ScrolledText, TABS_H, Textures};
use super::{NODE_BASE_ID, NODE_IDS};
use crate::BuildCtx;
use crate::game::hotkey_bar::skill_fits;
use crate::hud::style;
use nostalre_game::character::job_class_name;
use nostalre_game::data_table::skill_name_table::format_skill_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::skill::{SkillEnum, SkillList, skill_icon_path};
use nostalre_game::skill_tree::{self, TreeSkill};
use nostalre_ui::draw;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const DETAIL_H: f32 = 160.0;
const MAX_PITCH: f32 = 190.0;
const NODE_GAP: f32 = 26.0;
const NODE_H: f32 = 40.0;
const ROW_PITCH: f32 = 48.0;
const MIN_ROW_GAP: f32 = 4.0;
const ELBOW: f32 = 12.0;
const LOCKED_ALPHA: f32 = 0.45;
/// The lines: faint, to the picked skill in the accent, from it in the picked row's blue
const LINE_DIM: [f32; 4] = style::faded(style::ACCENT, 0.18);
const LINE_OUT: [f32; 4] = style::PICKED_LINE;
const NODE_BG: [f32; 4] = [10.0 / 255.0, 16.0 / 255.0, 38.0 / 255.0, 0.7];
/// A node's ring: faint, the picked one in the accent, what the picked one needs in blue
const NODE_RING: [f32; 4] = style::faded(style::ACCENT, 0.3);
const NODE_RING_NEED: [f32; 4] = style::PICKED_LINE;

/// A skill on the page: from this job, or one an earlier job brings that a skill here needs
struct Node {
    skill: SkillEnum,
    max: u8,
    requires: &'static [(SkillEnum, u8)],
    /// The nodes of what it needs, on this page
    needs: Vec<usize>,
    /// From an earlier job
    earlier: bool,
    col: usize,
    row: usize,
    icon: String,
}

#[derive(Default)]
pub(super) struct Skills {
    /// The job the pages were laid out for
    job: Option<u16>,
    pages: Vec<(u16, Vec<Node>)>,
    /// The pages' tabs: their jobs' names
    labels: Vec<&'static str>,
    page: usize,
    picked: usize,
    /// The first row in sight
    offset: usize,
    /// Which rows are in sight (first, last, of how many), when the page is taller than the screen
    rows_shown: Option<(usize, usize, usize)>,
    /// The picked skill's description
    about: ScrolledText,
    /// iOS: the picked skill's description wrapped for the glass pane (for which skill, how wide), its first line
    glass_about: Option<((u64, u32), Vec<String>, usize)>,
    /// d45: the "Other" page's skills (outside the job's tree: copied by Plagiarism, from cards and equipment, the
    /// homunculus' and the mercenary's), as last laid out
    other: Vec<SkillEnum>,
    /// d45: a use level tapped on the pane (sent after it is drawn)
    level_event: Option<(SkillEnum, i16)>,
    /// d46: Warp Portal's "Memo this place" tapped
    memo_event: bool,
    /// ts: a skill was used from the screen this frame (the menu closes for its target)
    used: bool,
    /// fx2 (rv2 F20): levels put on skills but not learnt yet, one entry a level in the order they were added
    /// (Confirm sends them in that order); Reset drops them
    staged: Vec<SkillEnum>,
    /// fx2 (rv2 F21): a need tapped on the pane: picked next frame
    jump: Option<usize>,
}

/// fx2 (rv2 F20): the + on a skill's row, a real button: its ids past the rows' (a page has far fewer than
/// `NODE_IDS / 2` skills)
const NODE_PLUS_OFFSET: u32 = NODE_IDS / 2;

/// fx2 (rv2 F20): whether one more level can be staged on a skill learnt to `level` of `max`, with `staged` levels on
/// it already and `left` skill points not staged elsewhere: the server says it can go up now (`upgradable`), and
/// past the first staged level the next ones are as open as it was
pub(super) fn can_stage(left: u32, level: i16, max: u8, staged: u8, upgradable: bool) -> bool {
    left > 0 && (upgradable || staged > 0) && level + i16::from(staged) < i16::from(max)
}

/// fx2 (rv2 F1): the staged levels as (points, "Bash +2 · Sword Mastery +1"), each skill once in the order first staged
pub(super) fn staged_skill_summary(staged: &[SkillEnum], name: impl Fn(SkillEnum) -> String) -> Option<(u32, String)> {
    if staged.is_empty() {
        return None;
    }
    let mut seen: Vec<(SkillEnum, u32)> = Vec::new();
    for &s in staged {
        match seen.iter_mut().find(|(k, _)| *k == s) {
            Some((_, n)) => *n += 1,
            None => seen.push((s, 1)),
        }
    }
    let rows: Vec<String> = seen.iter().map(|(s, n)| format!("{} +{n}", name(*s))).collect();
    Some((staged.len() as u32, rows.join(" · ")))
}

/// fx2 (rv2 F20): the requests Confirm sends: a level up for each staged level, in the order staged
pub(super) fn stage_events(staged: &[SkillEnum]) -> Vec<GameEvent> {
    staged.iter().map(|&skill| GameEvent::RequestSkillLevelUp { skill }).collect()
}

/// fx2 (rv2 F21): what a locked skill waits for: the first of its needs not met, as "Needs Sword Mastery 1"
pub(super) fn first_unmet(requires: &[(SkillEnum, u8)], level_of: impl Fn(SkillEnum) -> i16) -> Option<(SkillEnum, u8)> {
    requires.iter().copied().find(|&(need, lv)| level_of(need) < i16::from(lv))
}

use super::{MEMO_ID, USE_LV_DOWN_ID, USE_LV_UP_ID};

/// d45: the page of skills outside the job's tree
const OTHER_PAGE: u16 = u16::MAX;

/// d45: the skills the character (and its companions) can use that its job's tree does not hold, with their level
fn other_skills(ctx: &BuildCtx, tree: &[TreeSkill]) -> Vec<(SkillEnum, i16)> {
    let in_tree = |s: SkillEnum| tree.iter().any(|t| t.entry.skill == s);
    let mut out: Vec<(SkillEnum, i16)> = ctx
        .character
        .skills
        .skills()
        .iter()
        .filter(|s| s.level > 0 && !in_tree(s.skill) && s.skill != SkillEnum::NvBasic)
        .map(|s| (s.skill, s.level))
        .collect();
    let companions = ctx.homunculus.map(|h| h.skills.as_slice()).into_iter().chain(ctx.mercenary.map(|m| m.skills.as_slice()));
    for list in companions {
        for s in list.iter().filter(|s| s.level > 0) {
            if !out.iter().any(|(k, _)| *k == s.skill) {
                out.push((s.skill, s.level));
            }
        }
    }
    out
}

/// d45: a companion's skill (homunculus, mercenary) and its level
pub(super) fn companion_skill_level(ctx: &BuildCtx, skill: SkillEnum) -> Option<i16> {
    ctx.homunculus
        .map(|h| h.skills.as_slice())
        .into_iter()
        .chain(ctx.mercenary.map(|m| m.skills.as_slice()))
        .flat_map(|l| l.iter())
        .find(|s| s.skill == skill && s.level > 0 && s.skill_target_type != nostalre_game::skill::SkillTargetType::Passive)
        .map(|s| s.level)
}

/// Lays out one page: earlier skills in the first column, then each skill one column right of what it needs,
/// near the rows of what it needs
fn layout(tree: &[TreeSkill], page: u16) -> Vec<Node> {
    let own: Vec<&TreeSkill> = tree.iter().filter(|s| s.page == page).collect();
    let mut nodes: Vec<Node> = Vec::new();
    for s in &own {
        for &(need, _) in s.entry.requires {
            let earlier = !own.iter().any(|o| o.entry.skill == need);
            if earlier && !nodes.iter().any(|n| n.skill == need) {
                let found = tree.iter().find(|t| t.entry.skill == need);
                nodes.push(Node {
                    skill: need,
                    max: found.map_or(0, |t| t.entry.max_level),
                    requires: &[],
                    needs: Vec::new(),
                    earlier: true,
                    col: 0,
                    row: nodes.len(),
                    icon: skill_icon_path(need),
                });
            }
        }
    }
    let base = usize::from(!nodes.is_empty());
    let first_own = nodes.len();
    for s in &own {
        nodes.push(Node {
            skill: s.entry.skill,
            max: s.entry.max_level,
            requires: s.entry.requires,
            needs: Vec::new(),
            earlier: false,
            col: base,
            row: 0,
            icon: skill_icon_path(s.entry.skill),
        });
    }
    for i in first_own..nodes.len() {
        let needs = nodes[i]
            .requires
            .iter()
            .filter_map(|(need, _)| nodes.iter().position(|n| n.skill == *need))
            .collect();
        nodes[i].needs = needs;
    }
    // columns: one right of the deepest need, until nothing moves (the tree has no cycles)
    for _ in 0..nodes.len() {
        let mut moved = false;
        for i in first_own..nodes.len() {
            let col = nodes[i]
                .needs
                .iter()
                .map(|&n| nodes[n].col + 1)
                .max()
                .unwrap_or(base)
                .max(base);
            if col != nodes[i].col {
                nodes[i].col = col;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    // rows: column by column, near the middle of what a skill needs
    let cols = nodes.iter().map(|n| n.col).max().unwrap_or(0);
    for col in base..=cols {
        let mut members: Vec<(usize, f32)> = (first_own..nodes.len())
            .filter(|&i| nodes[i].col == col)
            .map(|i| {
                let rows: Vec<f32> = nodes[i]
                    .needs
                    .iter()
                    .map(|&n| nodes[n].row as f32)
                    .collect();
                let mid = if rows.is_empty() {
                    f32::MAX
                } else {
                    rows.iter().sum::<f32>() / rows.len() as f32
                };
                (i, mid)
            })
            .collect();
        members.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut next = 0;
        for (i, mid) in members {
            let want = if mid == f32::MAX {
                next
            } else {
                mid.round() as usize
            };
            nodes[i].row = want.max(next);
            next = nodes[i].row + 1;
        }
    }
    nodes
}

fn level(list: &SkillList, skill: SkillEnum) -> i16 {
    list.get_skill(skill).map_or(0, |s| s.level)
}

fn met(list: &SkillList, node: &Node) -> bool {
    node.requires
        .iter()
        .all(|&(need, lv)| level(list, need) >= i16::from(lv))
}

impl Skills {
    /// The pages laid out again when the job changed (or the skills outside its tree did); their icons asked for
    /// once
    fn refresh(&mut self, ctx: &BuildCtx, textures: &mut Textures) {
        let job = ctx.job_class;
        let tree = skill_tree::tree(job);
        let other = other_skills(ctx, &tree);
        let other_ids: Vec<SkillEnum> = other.iter().map(|(s, _)| *s).collect();
        if self.job == Some(job) && self.other == other_ids {
            return;
        }
        let same_job = self.job == Some(job);
        let mut pages: Vec<(u16, Vec<Node>)> = skill_tree::pages(job, &tree)
            .into_iter()
            .map(|page| (page, layout(&tree, page)))
            .collect();
        // d45: "Other": in a grid, four across
        if !other.is_empty() {
            let nodes = other
                .iter()
                .enumerate()
                .map(|(i, (skill, lv))| Node {
                    skill: *skill,
                    max: (*lv).clamp(0, 255) as u8,
                    requires: &[],
                    needs: Vec::new(),
                    earlier: false,
                    col: i % 4,
                    row: i / 4,
                    icon: skill_icon_path(*skill),
                })
                .collect();
            pages.push((OTHER_PAGE, nodes));
        }
        self.pages = pages;
        self.labels = self
            .pages
            .iter()
            .map(|(job, _)| if *job == OTHER_PAGE { "Other" } else { job_class_name(*job) })
            .collect();
        for (_, nodes) in &self.pages {
            for n in nodes {
                textures.want(&n.icon);
            }
        }
        self.job = Some(job);
        self.other = other_ids;
        if same_job && self.page < self.pages.len() {
            self.picked = self.picked.min(self.nodes().len().saturating_sub(1));
            return;
        }
        // the job's own page first (the last of its line), not "Other"
        let own_pages = self.pages.iter().filter(|(p, _)| *p != OTHER_PAGE).count();
        self.page = own_pages.saturating_sub(1);
        self.picked = self.first_own();
        self.offset = 0;
    }

    fn on_other_page(&self) -> bool {
        self.pages.get(self.page).is_some_and(|(p, _)| *p == OTHER_PAGE)
    }

    /// The top line's note: the skill points, and the rows in sight on a tall page
    pub fn summary(&self, skill_points: u32) -> String {
        match self.rows_shown {
            Some((first, last, rows)) => {
                format!("rows {first} to {last} of {rows} · Skill points {skill_points}")
            }
            None => format!("Skill points {skill_points}"),
        }
    }

    fn nodes(&self) -> &[Node] {
        self.pages.get(self.page).map_or(&[], |(_, n)| n.as_slice())
    }

    fn first_own(&self) -> usize {
        self.nodes().iter().position(|n| !n.earlier).unwrap_or(0)
    }

    fn can_learn(ctx: &BuildCtx, skill: SkillEnum) -> bool {
        let c = &*ctx.character;
        c.skill_point > 0 && c.skills.get_skill(skill).is_some_and(|s| s.upgradable)
    }

    /// fx2 (rv2 F20): levels staged on `skill`
    fn staged_on(&self, skill: SkillEnum) -> u8 {
        self.staged.iter().filter(|&&s| s == skill).count().min(255) as u8
    }

    /// fx2 (rv2 F20): skill points not staged
    fn points_left(&self, ctx: &BuildCtx) -> u32 {
        ctx.character.skill_point.saturating_sub(self.staged.len() as u32)
    }

    /// fx2 (rv2 F20): whether `skill` (of `max` levels) can take one more staged level
    fn can_stage_skill(&self, ctx: &BuildCtx, skill: SkillEnum, max: u8) -> bool {
        let Some(s) = ctx.character.skills.get_skill(skill) else { return false };
        can_stage(self.points_left(ctx), s.level, max, self.staged_on(skill), s.upgradable)
    }

    /// fx2 (rv2 F20): levels staged and not learnt
    pub fn has_staged(&self) -> bool {
        !self.staged.is_empty()
    }

    /// fx2 (rv2 F1): what is staged, for the question asked on leaving: the levels (a point each) and the skills
    /// ("Bash +2 · Sword Mastery +1"); None with nothing staged
    pub fn staged_summary(&self, ctx: &BuildCtx) -> Option<(u32, String)> {
        let names = ctx.data.skill_name.as_ref();
        staged_skill_summary(&self.staged, |s| format_skill_display_name(s, names).to_string())
    }

    /// fx2 (rv2 F1): the staged levels learnt (Confirm), in the order staged
    pub fn confirm_staged(&mut self) -> Vec<GameEvent> {
        stage_events(&std::mem::take(&mut self.staged))
    }

    /// fx2 (rv2 F1): the staged levels dropped (Discard)
    pub fn discard_staged(&mut self) {
        self.staged.clear();
    }

    /// fx2 (rv2 F20, F13): the controller's hints: A adds a level, Y takes one back, Start learns them
    pub fn pad_hints(&self) -> Vec<(&'static [crate::pad_glyph::PadGlyph], &'static str)> {
        use crate::pad_glyph::PadGlyph;
        let mut rows: Vec<(&'static [PadGlyph], &'static str)> = vec![(&[PadGlyph::A], "Add level")];
        if self.has_staged() {
            rows.push((&[PadGlyph::Y], "Take back"));
            rows.push((&[PadGlyph::Menu], "Confirm"));
            rows.push((&[PadGlyph::B], "Close"));
        } else {
            rows.push((&[PadGlyph::B, PadGlyph::Menu], "Close"));
        }
        rows
    }

    /// Learnt and used, so it can go on the skill bar
    fn fits_bar(ctx: &BuildCtx, skill: SkillEnum) -> bool {
        ctx.character
            .skills
            .get_skill(skill)
            .is_some_and(skill_fits)
            || companion_skill_level(ctx, skill).is_some()
    }

    /// d45: the picked skill's level to use, when it can be used at a lower one: (chosen, learnt)
    fn use_level(ctx: &BuildCtx, skill: SkillEnum) -> Option<(i16, i16)> {
        let s = ctx.character.skills.get_skill(skill)?;
        let selectable = s.level > 1
            && s.skill_target_type != nostalre_game::skill::SkillTargetType::Passive
            && ctx.data.skill_use_level.as_ref().is_some_and(|t| t.supports_level_select(skill));
        selectable.then(|| (s.use_level(), s.level))
    }

    /// ts: what using `skill` from the screen sends: what its hotbar slot sends (`HotkeyBar::execute_slot`): the
    /// level it is used at where one can be picked, else the level learnt; a companion's skill to the companion.
    /// None for a skill not learnt or passive (no SP: what the bar takes)
    fn use_event(ctx: &BuildCtx, skill: SkillEnum) -> Option<GameEvent> {
        use nostalre_game::skill_action::{SkillCaster, skill_caster};
        if let Some(s) = ctx.character.skills.get_skill(skill).filter(|s| skill_fits(s)) {
            let level = if ctx.data.skill_use_level.as_ref().is_some_and(|t| t.supports_level_select(skill)) {
                s.use_level()
            } else {
                s.level
            };
            return Some(match skill_caster(skill) {
                SkillCaster::Player => GameEvent::RequestUseSkill { skill, level },
                SkillCaster::Mercenary => GameEvent::RequestCompanionUseSkill { is_mercenary: true, skill, level },
                SkillCaster::Homunculus => GameEvent::RequestCompanionUseSkill { is_mercenary: false, skill, level },
            });
        }
        let level = companion_skill_level(ctx, skill)?;
        let is_mercenary = matches!(skill_caster(skill), SkillCaster::Mercenary);
        Some(GameEvent::RequestCompanionUseSkill { is_mercenary, skill, level })
    }

    /// ts: learnt and passive (always on: nothing to use)
    fn passive(ctx: &BuildCtx, skill: SkillEnum) -> bool {
        ctx.character
            .skills
            .get_skill(skill)
            .is_some_and(|s| s.level > 0 && s.skill_target_type == nostalre_game::skill::SkillTargetType::Passive)
    }

    /// ts: the picked skill used (U, R3, the pane's Use): its event sent, `used` set for the menu to close
    fn use_picked(&mut self, ctx: &BuildCtx, keys: &Keys, events: &mut Vec<GameEvent>) {
        if !(keys.use_skill || keys.compare) {
            return;
        }
        let Some(skill) = self.nodes().get(self.picked).map(|n| n.skill) else {
            return;
        };
        // (the client logs the request: "trace: skill request", and "skill from the menu")
        if let Some(event) = Self::use_event(ctx, skill) {
            events.push(event);
            self.used = true;
        }
    }

    /// ts, tests: the screen laid out for `ctx` with `skill` picked
    #[cfg(test)]
    pub(super) fn pick_for_test(&mut self, ctx: &BuildCtx, skill: SkillEnum) {
        self.refresh(ctx, &mut Textures::default());
        for (p, (_, nodes)) in self.pages.iter().enumerate() {
            if let Some(i) = nodes.iter().position(|n| n.skill == skill) {
                (self.page, self.picked) = (p, i);
                return;
            }
        }
        panic!("{skill:?} on no page");
    }

    /// ts: a skill was used from the screen since the last call
    pub(super) fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }

    pub fn footer(&self, ctx: &BuildCtx) -> (String, Vec<Hint>) {
        let mut hints = vec![Hint::MOVE, Hint::TABS];
        // ts: a learnt skill that is used: Use, as its hotbar slot (first: the pane's first button)
        let usable = self.nodes().get(self.picked).is_some_and(|n| Self::use_event(ctx, n.skill).is_some());
        if usable {
            hints.push(Hint::USE);
        }
        if self
            .nodes()
            .get(self.picked)
            .is_some_and(|n| Self::fits_bar(ctx, n.skill))
        {
            hints.push(Hint::TO_BAR);
        }
        // d45: a skill used at a chosen level: the second action steps it down (wrapping)
        if self.nodes().get(self.picked).is_some_and(|n| self.staged_on(n.skill) > 0) {
            // fx2 (rv2 F20): a level staged on it: the second action takes one back
            hints.push(Hint::tap("Del", "take back", Key::Remove));
        } else if self.nodes().get(self.picked).is_some_and(|n| Self::use_level(ctx, n.skill).is_some()) {
            hints.push(Hint::tap("Del", "use level", Key::Remove));
        }
        let names = ctx.data.skill_name.as_ref();
        let help = match self.nodes().get(self.picked) {
            Some(_) if self.on_other_page() => {
                "Skills outside your job's tree: copied, from equipment, your companions'.".to_string()
            }
            Some(node) if frame::glass() && self.can_stage_skill(ctx, node.skill, node.max) => {
                // fx2 (rv2 F20): a level is staged; Confirm learns the staged levels
                hints.push(Hint::tap("Enter", "add level", Key::Enter));
                let name = format_skill_display_name(node.skill, names);
                format!("Adds a level to {name}; Confirm learns it.")
            }
            Some(node) if !frame::glass() && self.can_stage_skill(ctx, node.skill, node.max) => {
                // fx2 (rv2 F1): the desktop menu stages levels too; Space learns them
                hints.push(Hint::tap("Enter", "add level", Key::Enter));
                let name = format_skill_display_name(node.skill, names);
                match self.staged_summary(ctx) {
                    Some((n, rows)) => format!("Staged ({n}): {rows}. Space learns them."),
                    None => format!("Enter adds a level to {name}; Space learns it."),
                }
            }
            _ if !frame::glass() && self.has_staged() => {
                let (n, rows) = self.staged_summary(ctx).unwrap_or_default();
                format!("Staged ({n}): {rows}. Space learns them.")
            }
            Some(node) if node.earlier && usable => {
                "From an earlier job: Use casts it as its hotbar slot does.".to_string()
            }
            Some(node) if node.earlier => {
                "From an earlier job: learnt on that job's page.".to_string()
            }
            Some(node) if Self::passive(ctx, node.skill) => "Passive: always on, nothing to use.".to_string(),
            Some(_) if usable => "Use casts it as its hotbar slot does: pick the target after.".to_string(),
            _ => "Lines run from a skill to the ones it opens.".to_string(),
        };
        if self.has_staged() && !frame::glass() {
            hints.push(Hint::tap("Space", "confirm", Key::Confirm));
        }
        hints.push(Hint::BACK);
        (help, hints)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        area: Rect,
        keys: &Keys,
        textures: &mut Textures,
        to_bar: &mut Option<ToBar>,
        events: &mut Vec<GameEvent>,
    ) {
        self.refresh(ctx, textures);
        let clicked = frame::tabs(ui, area.x, area.y, &self.labels, self.page);
        let page = frame::switch_tab(keys, self.page, self.pages.len(), clicked);
        if page != self.page {
            self.page = page;
            self.picked = self.first_own();
            self.offset = 0;
        }
        let before = self.picked;
        self.picked = self.moved(keys);

        let tree = Rect::new(area.x, area.y + TABS_H, area.w, area.h - TABS_H - DETAIL_H);
        let cols = self.nodes().iter().map(|n| n.col + 1).max().unwrap_or(1);
        let pitch = (tree.w / cols as f32).min(MAX_PITCH).floor();
        let node_w = pitch - NODE_GAP;
        let rows = self.nodes().iter().map(|n| n.row + 1).max().unwrap_or(0);
        // rows close up to fit the page, down to a small gap, then it scrolls
        let row_pitch = ((tree.h - NODE_H) / rows.saturating_sub(1).max(1) as f32)
            .clamp(NODE_H + MIN_ROW_GAP, ROW_PITCH)
            .floor();
        let visible = ((tree.h + row_pitch - NODE_H) / row_pitch).floor() as usize;
        if let Some(row) = self.nodes().get(self.picked).map(|n| n.row) {
            let follow = before != self.picked;
            frame::scroll(ui, tree, &mut self.offset, row, rows, visible, follow);
        }
        let place = |n: &Node| {
            (n.row >= self.offset && n.row < self.offset + visible).then(|| {
                Rect::new(
                    tree.x + n.col as f32 * pitch,
                    tree.y + (n.row - self.offset) as f32 * row_pitch,
                    node_w,
                    NODE_H,
                )
            })
        };

        let nodes = self.nodes();
        for (to, n) in nodes.iter().enumerate() {
            for &from in &n.needs {
                let (Some(a), Some(b)) = (place(&nodes[from]), place(n)) else {
                    continue;
                };
                let (color, thick) = if to == self.picked {
                    (style::ACCENT, 2.0)
                } else if from == self.picked {
                    (LINE_OUT, 2.0)
                } else {
                    (LINE_DIM, 1.0)
                };
                link(ui, a, b, color, thick);
            }
        }

        let list = &ctx.character.skills;
        let needed_by_picked: &[usize] = nodes.get(self.picked).map_or(&[], |p| &p.needs);
        let mut picked = None;
        let mut learn = None;
        for (i, n) in nodes.iter().enumerate().take(NODE_IDS as usize) {
            let Some(rect) = place(n) else {
                continue;
            };
            let resp = ui.interact(WidgetId(NODE_BASE_ID + i as u32), rect);
            if resp.clicked() {
                picked = Some(i);
            }
            if resp.double_clicked() {
                learn = Some(n.skill);
            }
            let ring = if i == self.picked {
                style::ACCENT
            } else if needed_by_picked.contains(&i) {
                NODE_RING_NEED
            } else {
                NODE_RING
            };
            let open = n.earlier || met(list, n);
            let alpha = if open { 1.0 } else { LOCKED_ALPHA };
            node(ui, ctx, n, rect, ring, alpha, Self::can_learn(ctx, n.skill));
        }
        let picked = picked.unwrap_or(self.picked);
        if keys.enter {
            learn = nodes.get(picked).map(|n| n.skill);
        }
        // fx2 (rv2 F1): the desktop menu stages a level (Enter, a double click); Del takes the last back, Space learns
        // them (leaving asks: Menu::leave_question)
        let learn_max = learn.and_then(|skill| nodes.iter().find(|n| n.skill == skill && !n.earlier).map(|n| (skill, n.max)));
        let picked_skill = nodes.get(picked).map(|n| n.skill);
        if let Some((skill, max)) = learn_max
            && self.can_stage_skill(ctx, skill, max)
        {
            self.staged.push(skill);
        }
        if keys.remove
            && let Some(skill) = picked_skill
            && let Some(at) = self.staged.iter().rposition(|&s| s == skill)
        {
            self.staged.remove(at);
        }
        if keys.confirm && self.has_staged() {
            events.extend(self.confirm_staged());
        }
        if self.staged.len() as u32 > ctx.character.skill_point {
            self.staged.clear();
        }
        if keys.to_bar
            && let Some(skill) = picked_skill
            && Self::fits_bar(ctx, skill)
        {
            *to_bar = Some(ToBar::Skill(skill));
        }
        self.picked = picked;
        self.use_picked(ctx, keys, events);

        self.rows_shown =
            (rows > visible).then(|| (self.offset + 1, (self.offset + visible).min(rows), rows));

        let detail = Rect::new(area.x, tree.y + tree.h, area.w, DETAIL_H);
        self.detail(ui, ctx, detail);
    }

    /// The node the arrow keys move to: up and down in its column, left and right to the nearest row of
    /// the next column that has a skill
    fn moved(&self, keys: &Keys) -> usize {
        let nodes = self.nodes();
        let Some(cur) = nodes.get(self.picked) else {
            return 0;
        };
        let nearest = |pick: &dyn Fn(&Node) -> bool, by: &dyn Fn(&Node) -> usize| {
            nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| pick(n))
                .min_by_key(|(_, n)| by(n))
                .map(|(i, _)| i)
        };
        let target = if keys.up {
            nearest(&|n| n.col == cur.col && n.row < cur.row, &|n| {
                cur.row - n.row
            })
        } else if keys.down {
            nearest(&|n| n.col == cur.col && n.row > cur.row, &|n| {
                n.row - cur.row
            })
        } else if keys.left {
            nearest(&|n| n.col < cur.col, &|n| {
                (cur.col - n.col) * 100 + n.row.abs_diff(cur.row)
            })
        } else if keys.right {
            nearest(&|n| n.col > cur.col, &|n| {
                (n.col - cur.col) * 100 + n.row.abs_diff(cur.row)
            })
        } else {
            None
        };
        target.unwrap_or(self.picked)
    }

    /// Under the tree: the picked skill, what it needs and opens, its description
    fn detail(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, area: Rect) {
        let Some(n) = self
            .pages
            .get(self.page)
            .and_then(|(_, nodes)| nodes.get(self.picked))
        else {
            return;
        };
        let names = ctx.data.skill_name.as_ref();
        let picked = self.picked;
        let opens: Vec<&str> = self
            .nodes()
            .iter()
            .filter(|m| m.needs.contains(&picked))
            .map(|m| format_skill_display_name(m.skill, names))
            .collect();
        let line = style::line(ui);
        let c = &*ctx.character;
        style::rule(ui, area.x, area.y + 6.0, area.w);
        let top = area.y + 18.0;
        let bottom = area.y + area.h;

        // what it is
        let col_w = (area.w * 0.3).floor();
        frame::image(
            ui,
            Rect::new(area.x, top, 36.0, 36.0),
            n.icon.clone(),
            [1.0; 4],
        );
        let tx = area.x + 48.0;
        let tw = col_w - 48.0 - 16.0;
        let name = style::fit(ui, format_skill_display_name(n.skill, names), tw);
        style::text_bold(ui, tx, style::baseline(ui, top), &name, style::TEXT);
        let other = self.on_other_page();
        let lv = if other { i16::from(n.max) } else { level(&c.skills, n.skill) };
        let state = if other {
            if c.skills.get_skill(n.skill).is_some() { "Outside your tree" } else { "Companion's skill" }
        } else if n.earlier {
            "Earlier job"
        } else if !met(&c.skills, n) {
            "Locked"
        } else if lv >= i16::from(n.max) {
            "Mastered"
        } else if lv == 0 {
            "Not learnt"
        } else {
            "Learnt"
        };
        let passive = if Self::passive(ctx, n.skill) { " · Passive" } else { "" };
        let state = format!("{state}{passive} · {lv} / {}", n.max);
        style::text(ui, tx, style::baseline(ui, top + line), &state, style::DIM);
        let mut y = top + 2.0 * line;
        if let Some(cost) = cost(ctx, n.skill, lv) {
            style::text(ui, tx, style::baseline(ui, y), &cost, style::DIM);
            y += line;
        }
        let opens = if opens.is_empty() {
            "Opens nothing on this page".to_string()
        } else {
            format!("Opens {}", opens.join(", "))
        };
        let rows = ((bottom - y) / line).floor().max(0.0) as usize;
        for row in style::wrap(ui, &opens, col_w - 16.0).iter().take(rows) {
            style::text(ui, area.x, style::baseline(ui, y), row, style::DIM);
            y += line;
        }

        // what it needs
        let x = area.x + col_w;
        let w = (area.w * 0.28).floor();
        let mut y = frame::section(ui, x, top, w - 16.0, "Needs");
        if n.requires.is_empty() {
            style::text(ui, x, style::baseline(ui, y), "Nothing", style::DIM);
        }
        let room = ((bottom - y) / line).floor().max(1.0) as usize;
        let shown = if n.requires.len() > room {
            room - 1
        } else {
            room
        };
        for &(need, need_lv) in n.requires.iter().take(shown) {
            let done = level(&c.skills, need) >= i16::from(need_lv);
            style::dot(ui, x, y + ((line - 6.0) / 2.0).floor(), 6.0, done);
            let label = format!("{} {need_lv}", format_skill_display_name(need, names));
            let label = style::fit(ui, &label, w - 32.0);
            style::text(ui, x + 14.0, style::baseline(ui, y), &label, style::TEXT);
            y += line;
        }
        if n.requires.len() > shown {
            let more = format!("and {} more", n.requires.len() - shown);
            style::text(ui, x + 14.0, style::baseline(ui, y), &more, style::DIM);
        }

        // what it does
        let x = x + w;
        let w = area.x + area.w - x;
        let y = frame::section(ui, x, top, w, "About");
        let skill = n.skill;
        let text = Rect::new(x, y, w, bottom - y);
        let controls = controls(ui);
        self.about
            .build(ui, u64::from(skill.id()), text, || about(ctx, skill, controls));
    }
}

// --- iOS: the glass skills screen: the job's pages as tabs, the page's skills as large rows in two columns (in the
// tree's order: what a skill needs comes before it; locked ones faint), the picked skill on a warm pane at the
// right with what it needs and opens, its description, Level up and To bar as big buttons
impl Skills {
    /// The page's nodes in the tree's order: column by column, top to bottom
    fn glass_order(&self) -> Vec<usize> {
        let nodes = self.nodes();
        let mut order: Vec<usize> = (0..nodes.len()).collect();
        order.sort_by_key(|&i| (nodes[i].col, nodes[i].row));
        order
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        s: &frame::Sheet,
        keys: &Keys,
        footer: &(String, Vec<Hint>),
        textures: &mut Textures,
        to_bar: &mut Option<ToBar>,
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        self.refresh(ctx, textures);
        if let Some(at) = self.jump.take().filter(|&at| at < self.nodes().len()) {
            self.picked = at;
        }
        let area = s.content;
        let touch = s.row();
        let gap = s.gap;
        let mut keys = *keys;
        // pI-3: upright the picked skill's pane goes under the list
        let (left, pane) = s.split(area, 0.4, 300.0, 420.0, 0.42);
        let left_w = left.w;

        // the pages
        let n = self.labels.len().max(1) as f32;
        let tab_w = ((left_w * 0.7 - 8.0 * (n - 1.0)) / n).min(200.0).floor();
        let mut clicked = None;
        for (i, label) in self.labels.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (tab_w + 8.0), area.y, tab_w, touch);
            if glass::tab(ui, WidgetId(super::TAB_BASE_ID + i as u32), r, label, i == self.page) {
                clicked = Some(i);
            }
        }
        let points = format!("Skill points {}", ctx.character.skill_point);
        let tabs_row = Rect::new(area.x, area.y, left_w, touch);
        glass::text_bold(ui, area.x + left_w - glass::measure_bold(ui, &points, glass::BODY) - 4.0, glass::baseline_in(ui, tabs_row, glass::BODY), &points, glass::INK, glass::BODY);
        let page = frame::switch_tab(&keys, self.page, self.pages.len(), clicked);
        if page != self.page {
            self.page = page;
            self.picked = self.first_own();
            self.offset = 0;
        }

        // the pane's buttons first: their taps are this frame's keys
        glass::face(ui, pane, 16.0);
        let buttons = Rect::new(pane.x + 14.0, pane.y + pane.h - 14.0 - touch, pane.w - 28.0, touch);
        if let Some(key) = frame::glass_actions(ui, buttons, &footer.1) {
            keys.press(key);
        }
        // fx2 (rv2 F20): staged levels: Reset and the primary Confirm over the pane's buttons
        let stage_bar = self.has_staged().then(|| Rect::new(buttons.x, buttons.y - 10.0 - touch, buttons.w, touch));
        let mut confirm = keys.confirm && self.has_staged();
        if let Some(bar) = stage_bar {
            let rw = (bar.w * 0.34).floor();
            let reset = Rect::new(bar.x, bar.y, rw, bar.h);
            let ok = Rect::new(bar.x + rw + 10.0, bar.y, bar.w - rw - 10.0, bar.h);
            if glass::button(ui, WidgetId(super::SKILL_STAGE_RESET_ID), reset, "Reset", glass::Kind::Secondary) {
                self.staged.clear();
            }
            let n = self.staged.len();
            let label = format!("Confirm ({n} point{})", if n == 1 { "" } else { "s" });
            let scale = glass::fit_scale(ui, &label, ok.w - 16.0, glass::TITLE);
            if glass::button_scaled(ui, WidgetId(super::SKILL_STAGE_CONFIRM_ID), ok, if ui.ctx.pad_labels { "" } else { &label }, glass::Kind::Primary, true, scale) {
                confirm = true;
            }
            if ui.ctx.pad_labels {
                crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::Menu, ok, &label, glass::WHITE, glass::BODY);
            }
        }
        if confirm {
            events.extend(stage_events(&std::mem::take(&mut self.staged)));
        }
        // staged levels that no longer fit the points (spent elsewhere): dropped
        if self.staged.len() as u32 > ctx.character.skill_point {
            self.staged.clear();
        }

        // the skills: two columns of rows
        let order = self.glass_order();
        let list = Rect::new(area.x, area.y + touch + gap, left_w, left.h - touch - gap);
        let rgap = 6.0;
        let col_gap = 10.0;
        let rows_fit = (((list.h + rgap) / (touch + rgap)).floor() as usize).max(1);
        let rh = ((list.h - rgap * (rows_fit as f32 - 1.0)) / rows_fit as f32).min(touch * 1.2).floor();
        let scrolls = order.len() > 2 * rows_fit;
        let gutter = glass::list_gutter(ui);
        let lw = if scrolls { list.w - gutter - gap } else { list.w };
        // a page whose skills all fit one column takes one, wide enough for their names
        let one_column = order.len() <= rows_fit;
        let cw = if one_column { lw.min(560.0).floor() } else { ((lw - col_gap) / 2.0).floor() };
        // the keys: up and down through the order, left and right a column across
        let at = order.iter().position(|&i| i == self.picked).unwrap_or(0);
        let len = order.len();
        let moved = if len == 0 {
            0
        } else if keys.up {
            at.checked_sub(1).unwrap_or(len - 1)
        } else if keys.down {
            (at + 1) % len
        } else if keys.left {
            at.saturating_sub(rows_fit)
        } else if keys.right {
            (at + rows_fit).min(len - 1)
        } else {
            at
        };
        if moved != at {
            self.picked = order[moved];
            // the first row in sight, by pages of two columns
            let page_of = moved / (2 * rows_fit);
            self.offset = page_of * rows_fit;
        }
        // offset counts rows of the two columns read as one list: rows_fit per column
        let first = glass::scroll(ui, super::TREE_SCROLL, list, gutter, (self.offset / rows_fit.max(1), 1, len.div_ceil(2 * rows_fit).max(1)));
        self.offset = first * rows_fit;
        let start = self.offset * 2;
        let list_skills = &ctx.character.skills;
        let mut learn = None;
        // fx2 (rv2 F43): one size for every name in sight, the smallest any of them needs (not a size a row)
        let plus_side = (rh - 8.0).max(touch.min(rh));
        let name_room = |r_w: f32, r_h: f32| r_w - 10.0 - (r_h - 12.0) - 10.0 - plus_side - 8.0 - 6.0;
        let name_scale = order
            .iter()
            .skip(start)
            .take(2 * rows_fit)
            .map(|&i| {
                let n = &self.pages[self.page].1[i];
                let name = format_skill_display_name(n.skill, ctx.data.skill_name.as_ref());
                glass::fit_scale(ui, name, name_room(cw, rh), 1.0)
            })
            .fold(1.0_f32, f32::min);
        for (slot, &i) in order.iter().skip(start).take(2 * rows_fit).enumerate() {
            let n = &self.pages[self.page].1[i];
            let (col, row) = (slot / rows_fit, slot % rows_fit);
            let r = Rect::new(list.x + col as f32 * (cw + col_gap), list.y + row as f32 * (rh + rgap), cw, rh);
            let resp = ui.interact(WidgetId(NODE_BASE_ID + i as u32), r);
            glass::row(ui, r, i == self.picked);
            if resp.clicked() {
                self.picked = i;
            }
            if resp.double_clicked() {
                learn = Some(n.skill);
            }
            let open = n.earlier || met(list_skills, n);
            let alpha = if open { 1.0 } else { LOCKED_ALPHA };
            let t = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            glass::tile(ui, t, false);
            let k = frame::icon_fit(t.w);
            glass::image(ui, glass::centred_in(t, k, k), nostalre_ui::draw::TextureRef::Named(n.icon.clone().into()), [1.0, 1.0, 1.0, alpha * if n.earlier { 0.6 } else { 1.0 }]);
            let tx = t.x + t.w + 10.0;
            let can = !n.earlier && self.can_stage_skill(ctx, n.skill, n.max);
            let staged = self.staged_on(n.skill);
            // fy2 (rv4 W4): a row with no + takes its whole width for the name and the note
            let tw = r.x + r.w - 6.0 - if can { plus_side + 8.0 } else { 6.0 } - tx;
            let name = format_skill_display_name(n.skill, ctx.data.skill_name.as_ref());
            let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * if open { 1.0 } else { 0.55 }];
            let lv = level(list_skills, n.skill);
            let unmet = (!open).then(|| first_unmet(n.requires, |s| level(list_skills, s))).flatten();
            let note = if n.earlier {
                format!("Earlier job · {lv} / {}", n.max)
            } else if let Some((need, need_lv)) = unmet {
                // fx2 (rv2 F21): what it waits for, not only "Locked"
                format!("Needs {} {need_lv}", format_skill_display_name(need, ctx.data.skill_name.as_ref()))
            } else if !open {
                format!("Locked · {lv} / {}", n.max)
            } else if staged > 0 {
                format!("Lv {lv} → {} / {}", lv + i16::from(staged), n.max)
            } else {
                format!("Lv {lv} / {}", n.max)
            };
            let color = if staged > 0 {
                glass::BLUE_BOTTOM
            } else if lv >= i16::from(n.max) {
                glass::GOOD
            } else {
                glass::INK_SOFT
            };
            // fy2 (rv4 W4): where the row is tall enough the name runs to two lines at full size (no "Two-Handed S…"),
            // else (ux, fx2 F43) the list's one smaller size before it is cut
            let (name_rows, ns) = if 2.0 * glass::line(ui, 1.0) + glass::line(ui, 0.9) <= r.h - 8.0 {
                let mut rows = glass::wrap_bold(ui, name, tw, 1.0);
                if rows.len() > 2 {
                    let rest = rows[1..].join(" ");
                    rows.truncate(1);
                    rows.push(glass::fit_bold(ui, &rest, tw, 1.0));
                }
                (rows, 1.0)
            } else {
                (vec![glass::fit_bold(ui, name, tw, name_scale)], name_scale)
            };
            // fy2 (rv4 W4): a one-line name leaves room for the note's second line ("Needs Two-Handed Sword Mastery 10")
            let note_rows = if name_rows.len() == 1 && ns >= 1.0 && glass::measure(ui, &note, 0.9) > tw {
                let mut rows = glass::wrap(ui, &note, tw, 0.9);
                if rows.len() > 2 {
                    let rest = rows[1..].join(" ");
                    rows.truncate(1);
                    rows.push(glass::fit(ui, &rest, tw, 0.9));
                }
                rows
            } else {
                vec![glass::fit(ui, &note, tw, 0.9)]
            };
            let name_h = name_rows.len().max(1) as f32 * glass::line(ui, ns);
            let two = name_h + note_rows.len() as f32 * glass::line(ui, 0.9);
            let y0 = r.y + ((r.h - two) / 2.0).floor();
            for (k, row) in name_rows.iter().enumerate() {
                let y = y0 + k as f32 * glass::line(ui, ns);
                glass::text_bold(ui, tx, glass::baseline(ui, y, ns), row, fade(if n.earlier { glass::INK_SOFT } else { glass::INK }), ns);
            }
            let y0 = y0 + name_h - glass::line(ui, 1.0);
            for (k, row) in note_rows.iter().enumerate() {
                let y = y0 + glass::line(ui, 1.0) + k as f32 * glass::line(ui, 0.9);
                glass::text(ui, tx, glass::baseline(ui, y, 0.9), row, fade(color), 0.9);
            }
            // fx2 (rv2 F20): the + is a real button (a touch target tall) that stages a level; none where none can go in
            if can {
                let p = Rect::new(r.x + r.w - 6.0 - plus_side, r.y + (r.h - plus_side) / 2.0, plus_side, plus_side);
                if glass::button(ui, WidgetId(NODE_BASE_ID + NODE_PLUS_OFFSET + i as u32), p, "", glass::Kind::Secondary) {
                    self.picked = i;
                    learn = Some(n.skill);
                }
                let (mx, my) = (p.x + p.w / 2.0, p.y + p.h / 2.0);
                let arm = (p.w * 0.2).floor();
                glass::push(ui, glass::line_mesh([mx - arm, my], [mx + arm, my], 4.0, glass::INK));
                glass::push(ui, glass::line_mesh([mx, my - arm], [mx, my + arm], 4.0, glass::INK));
            }
        }
        if keys.enter {
            learn = self.nodes().get(self.picked).map(|n| n.skill);
        }
        if let Some(skill) = learn {
            let max = self.nodes().iter().find(|n| n.skill == skill && !n.earlier).map(|n| n.max);
            if max.is_some_and(|m| self.can_stage_skill(ctx, skill, m)) {
                self.staged.push(skill);
            }
        }
        if keys.to_bar
            && let Some(skill) = self.nodes().get(self.picked).map(|n| n.skill)
            && Self::fits_bar(ctx, skill)
        {
            *to_bar = Some(ToBar::Skill(skill));
        }
        self.use_picked(ctx, &keys, events);
        // d45: the level it is used at (and put on the bar at), one down, from 1 back to the top
        let picked_skill = self.nodes().get(self.picked).map(|n| n.skill);
        if keys.remove
            && let Some(skill) = picked_skill
            && let Some(at) = self.staged.iter().rposition(|&s| s == skill)
        {
            // fx2 (rv2 F20): a staged level taken back (the last one put on it)
            self.staged.remove(at);
            keys.remove = false;
        }
        if keys.remove
            && let Some(skill) = self.nodes().get(self.picked).map(|n| n.skill)
            && let Some((now, max)) = Self::use_level(ctx, skill)
        {
            let level = if now <= 1 { max } else { now - 1 };
            events.push(GameEvent::SetSkillUseLevel { skill, level });
        }
        self.rows_shown = None;

        // the pane
        let pane_end = stage_bar.map_or(buttons.y, |b| b.y);
        self.detail_glass(ui, ctx, Rect::new(pane.x, pane.y, pane.w, pane_end - 10.0 - pane.y));
        if let Some((skill, level)) = self.level_event.take() {
            events.push(GameEvent::SetSkillUseLevel { skill, level });
        }
        if std::mem::take(&mut self.memo_event) {
            events.push(GameEvent::RequestMemoPlace);
        }
    }

    /// The picked skill on the pane: its icon in a gold ring, name, level, cost, what it needs and opens, about
    fn detail_glass(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, pane: Rect) {
        use crate::glass;
        let Some(n) = self.pages.get(self.page).and_then(|(_, nodes)| nodes.get(self.picked)) else {
            return;
        };
        let names = ctx.data.skill_name.as_ref();
        let c = &*ctx.character;
        let pad = 16.0;
        let (px, pw) = (pane.x + pad, pane.w - 2.0 * pad);
        let size = (ui.touch_min().max(44.0) * 1.2).floor();
        let ring = Rect::new(px, pane.y + pad, size, size);
        glass::medallion(ui, ring);
        let k = frame::icon_fit(size);
        glass::image(ui, glass::centred_in(ring, k, k), nostalre_ui::draw::TextureRef::Named(n.icon.clone().into()), [1.0; 4]);
        let tx = ring.x + ring.w + 12.0;
        let tw = px + pw - tx;
        let name = format_skill_display_name(n.skill, names);
        let rows = glass::wrap(ui, name, tw, glass::BODY);
        let mut y = ring.y + 2.0;
        for row in rows.iter().take(2) {
            glass::text_bold(ui, tx, glass::baseline(ui, y, glass::BODY), row, glass::INK, glass::BODY);
            y += glass::line(ui, glass::BODY);
        }
        let lv = level(&c.skills, n.skill);
        let state = if n.earlier {
            "Earlier job"
        } else if !met(&c.skills, n) {
            "Locked"
        } else if lv >= i16::from(n.max) {
            "Mastered"
        } else if lv == 0 {
            "Not learnt"
        } else {
            "Learnt"
        };
        // ts: a passive one says so (no Use button: always on)
        let passive = if Self::passive(ctx, n.skill) { " · Passive" } else { "" };
        let staged = self.staged_on(n.skill);
        let level_text = if staged > 0 {
            format!("{state}{passive} · Lv {lv} → {} / {}", lv + i16::from(staged), n.max)
        } else {
            format!("{state}{passive} · Lv {lv} / {}", n.max)
        };
        let level_text = glass::fit(ui, &level_text, tw, 1.0);
        glass::text(ui, tx, glass::baseline(ui, y, 1.0), &level_text, if staged > 0 { glass::BLUE_BOTTOM } else { glass::INK_SOFT }, 1.0);
        y += glass::line(ui, 1.0);
        // d45: the level it is used at: tap - / + (the controller's second action steps it down)
        if let Some((now, max)) = Self::use_level(ctx, n.skill) {
            let h = glass::line(ui, 1.0).max(ui.touch_min().min(36.0));
            let minus = Rect::new(tx, y, h, h);
            let label = format!("Use at Lv {now} / {max}");
            let lw = glass::measure_bold(ui, &label, 1.0);
            let plus = Rect::new(tx + h + 8.0 + lw + 8.0, y, h, h);
            for (r, t, id, to) in [(minus, "-", USE_LV_DOWN_ID, (now - 1).max(1)), (plus, "+", USE_LV_UP_ID, (now + 1).min(max))] {
                glass::push(ui, glass::rounded(r, h / 2.0, glass::BLUE_BOTTOM));
                glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline_in(ui, r, 1.0), t, glass::WHITE, 1.0);
                if ui.interact(WidgetId(id), r).clicked() && to != now {
                    self.level_event = Some((n.skill, to));
                }
            }
            glass::text_bold(ui, tx + h + 8.0, glass::baseline_in(ui, Rect::new(tx, y, 1.0, h), 1.0), &label, glass::INK, 1.0);
            y += h + 2.0;
        }
        if let Some(cost) = cost(ctx, n.skill, lv) {
            glass::text(ui, tx, glass::baseline(ui, y, 1.0), &cost, glass::INK_SOFT, 1.0);
            y += glass::line(ui, 1.0);
        }
        let mut y = y.max(ring.y + ring.h) + 8.0;
        let lh = glass::line(ui, 1.0);
        // d46: Warp Portal: memo the place here (the /memo command, without typing it)
        if n.skill == SkillEnum::AlWarp && level(&c.skills, n.skill) > 0 {
            let h = ui.touch_min().max(36.0).min(44.0);
            let r = Rect::new(px, y, (pw * 0.6).floor(), h);
            if glass::button(ui, WidgetId(MEMO_ID), r, "Memo this place", glass::Kind::Secondary) {
                self.memo_event = true;
            }
            y += h + 6.0;
        }
        // what it needs, ticked when met
        if !n.requires.is_empty() {
            let mut jump = None;
            for &(need, need_lv) in n.requires.iter().take(3) {
                let done = level(&c.skills, need) >= i16::from(need_lv);
                let dot = Rect::new(px, y + (lh - 10.0) / 2.0, 10.0, 10.0);
                glass::push(ui, glass::rounded(dot, 5.0, if done { glass::GOOD } else { glass::INK_FAINT }));
                // fx2 (rv2 F21): a need on this page is a link: a tap picks it
                let at = self.nodes().iter().position(|m| m.skill == need && !m.earlier);
                let label = format!("Needs {} {need_lv}{}", format_skill_display_name(need, names), if at.is_some() && !done { " >" } else { "" });
                let label = glass::fit(ui, &label, pw - 18.0, 1.0);
                glass::text(ui, px + 18.0, glass::baseline(ui, y, 1.0), &label, if done { glass::INK } else { glass::BLUE_BOTTOM }, 1.0);
                if let Some(at) = at.filter(|_| !done) {
                    let k = n.requires.iter().position(|r| r.0 == need).unwrap_or(0) as u32;
                    if ui.interact(WidgetId(NODE_BASE_ID + NODE_PLUS_OFFSET + 120 + k), Rect::new(px, y, pw, lh)).clicked() {
                        jump = Some(at);
                    }
                }
                y += lh;
            }
            if jump.is_some() {
                self.jump = jump;
            }
        }
        let picked = self.picked;
        let opens: Vec<&str> = self
            .nodes()
            .iter()
            .filter(|m| m.needs.contains(&picked))
            .map(|m| format_skill_display_name(m.skill, names))
            .collect();
        if !opens.is_empty() {
            let text = format!("Opens {}", opens.join(", "));
            for row in glass::wrap(ui, &text, pw, 1.0).iter().take(2) {
                glass::text(ui, px, glass::baseline(ui, y, 1.0), row, glass::INK_SOFT, 1.0);
                y += lh;
            }
        }
        // d27: the next level's numbers (the server's skill db) and its line of the description
        if !n.earlier && lv < i16::from(n.max) {
            y += 4.0;
            let next = (lv + 1) as u8;
            let heading = if lv == 0 { format!("At Lv {next}") } else { format!("Lv {lv} to {next}") };
            y = frame::glass_section(ui, px - 4.0, y, pw + 4.0, &heading);
            let mut bits: Vec<String> = Vec::new();
            if let Some(db) = nostalre_game::skill_db::SkillDb::get().and_then(|d| d.skill(u32::from(n.skill.id()))) {
                let secs = |ms: i32| if ms % 1000 == 0 { format!("{} s", ms / 1000) } else { format!("{:.1} s", ms as f32 / 1000.0) };
                let pair = |now: Option<i32>, then: Option<i32>, f: &dyn Fn(i32) -> String| -> Option<String> {
                    let then = then.filter(|&v| v > 0)?;
                    Some(match now.filter(|&v| v > 0 && lv > 0) {
                        Some(now) if now != then => format!("{} to {}", f(now), f(then)),
                        _ => f(then),
                    })
                };
                let cur = lv.max(0) as u8;
                if let Some(t) = pair(db.sp(cur), db.sp(next), &|v| v.to_string()) {
                    bits.push(format!("SP {t}"));
                }
                if let Some(t) = pair(db.cast(cur), db.cast(next), &secs) {
                    bits.push(format!("Cast {t}"));
                }
                if let Some(t) = pair(db.fixed_cast(cur), db.fixed_cast(next), &secs) {
                    bits.push(format!("Fixed cast {t}"));
                }
                if let Some(t) = pair(db.delay(cur), db.delay(next), &secs) {
                    bits.push(format!("Delay {t}"));
                }
                if let Some(t) = pair(db.cooldown(cur), db.cooldown(next), &secs) {
                    bits.push(format!("Cooldown {t}"));
                }
            }
            if bits.is_empty() {
                bits.push("No cost or cast time".to_string());
            }
            for row in glass::wrap(ui, &bits.join(" · "), pw, 1.0).iter().take(2) {
                glass::text(ui, px, glass::baseline(ui, y, 1.0), row, glass::INK, 1.0);
                y += lh;
            }
            let desc = ctx.data.skill_description.as_ref().and_then(|t| t.get_description(n.skill));
            if let Some(line) = desc.and_then(|d| nostalre_game::skill_db::level_line(d, next)) {
                let line = nostalre_game::skill_text::for_controls(&strip_codes(&line), controls(ui));
                for row in glass::wrap(ui, &line, pw, 1.0).iter().take(2) {
                    glass::text(ui, px, glass::baseline(ui, y, 1.0), row, glass::GOOD, 1.0);
                    y += lh;
                }
            }
        }
        y += 4.0;
        glass::rule(ui, px, y, pw);
        y += 8.0;
        let text = Rect::new(px, y, pw, pane.y + pane.h - y);
        if text.h < lh {
            return;
        }
        // ul (X10): the pane's thin bar, not a column of arrows
        let width = (text.w - glass::PANE_BAR - 6.0).max(40.0);
        let skill = n.skill;
        let key = (u64::from(skill.id()), width as u32);
        if self.glass_about.as_ref().map(|(k, _, _)| *k) != Some(key) {
            let about = about(ctx, skill, controls(ui));
            let lines: Vec<String> = about
                .lines()
                .flat_map(|l| {
                    let w = glass::wrap(ui, l, width, 1.0);
                    if w.is_empty() { vec![String::new()] } else { w }
                })
                .collect();
            self.glass_about = Some((key, lines, 0));
        }
        if let Some((_, lines, offset)) = &mut self.glass_about {
            *offset = glass::scrolled_lines(ui, super::SKILL_DESC_SCROLL, text, lines, *offset, glass::INK_SOFT, 1.0);
        }
    }
}

/// SP at the level learnt (the first level before then), and the reach once learnt
fn cost(ctx: &BuildCtx, skill: SkillEnum, lv: i16) -> Option<String> {
    let known = ctx.character.skills.get_skill(skill);
    let sp = ctx
        .data
        .skill_use_level
        .as_ref()
        .and_then(|t| t.sp_at_level(skill, lv.max(1)))
        .or(known.map(|s| s.sp_cost))
        .filter(|&sp| sp > 0);
    let range = known.map(|s| s.attack_range).filter(|&r| r > 1);
    match (sp, range) {
        (Some(sp), Some(r)) => Some(format!("SP {sp} · range {r}")),
        (Some(sp), None) => Some(format!("SP {sp}")),
        (None, Some(r)) => Some(format!("Range {r}")),
        (None, None) => None,
    }
}

/// fx3 (rv3 T12): what the player plays with, for a description's PC text
fn controls(ui: &UiFrame) -> nostalre_game::tutorial_tips::Controls {
    use nostalre_game::tutorial_tips::Controls;
    if ui.ctx.pad_labels {
        Controls::Pad
    } else if nostalre_resources::platform::handheld() {
        Controls::Touch
    } else {
        Controls::Mouse
    }
}

/// The skill's description without its name line, re-flowed (ux: [`reflow_about`]); fx3: its PC text in the player's
/// controls
fn about(ctx: &BuildCtx, skill: SkillEnum, controls: nostalre_game::tutorial_tips::Controls) -> String {
    let name = format_skill_display_name(skill, ctx.data.skill_name.as_ref());
    ctx.data
        .skill_description
        .as_ref()
        .and_then(|t| t.get_description(skill))
        .map(|lines| {
            let lines: Vec<String> = lines
                .iter()
                .map(|l| draw::strip_color_codes(l))
                .skip_while(|l| l.trim().is_empty() || l.trim() == name)
                .collect();
            reflow_about(&lines)
                .iter()
                .map(|l| nostalre_game::skill_text::for_controls(l, controls))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// ux: kRO's skill text keeps its hard line breaks ("Enables the caster / to run / with incredible speed. At
/// levels / 7 and"); wrapped again they read ragged. A line goes on the one before it unless that one is empty or
/// the line starts a label ("[Lv 1]", "Type:", "- ", "*"). "Max Level:" goes (the header says it); "Skill Form:", "Type:"
/// and "Target:" fold into one line "Active · Supportive · Caster".
fn reflow_about(lines: &[String]) -> Vec<String> {
    fn labelled(l: &str) -> bool {
        let t = l.trim_start();
        if t.starts_with('[') || t.starts_with('-') || t.starts_with('*') || t.starts_with('•') || t.starts_with('<') {
            return true;
        }
        // "Label: value" with a short label (no sentence before the colon)
        t.split_once(':').is_some_and(|(k, _)| !k.is_empty() && k.len() <= 22 && !k.contains('.') && !k.contains(','))
    }
    let field = |l: &str, keys: &[&str]| -> Option<String> {
        let (k, v) = l.trim().split_once(':')?;
        keys.iter().any(|key| k.trim().eq_ignore_ascii_case(key)).then(|| v.trim().to_string())
    };
    let mut out: Vec<String> = Vec::new();
    let mut folded: Vec<String> = Vec::new();
    let mut fold_at = None;
    let mut joinable = false;
    for l in lines {
        let t = l.trim();
        if field(t, &["Max Level", "Max Lv", "MAX Lv"]).is_some() {
            continue;
        }
        if let Some(v) = field(t, &["Skill Form", "Form", "Type", "Target"]) {
            if fold_at.is_none() {
                fold_at = Some(out.len());
                out.push(String::new());
            }
            if !v.is_empty() {
                folded.push(v);
            }
            joinable = false;
            continue;
        }
        if t.is_empty() {
            if out.last().is_some_and(|p| !p.is_empty()) {
                out.push(String::new());
            }
            joinable = false;
            continue;
        }
        // kRO's "Description:" label says nothing
        let t = t.strip_prefix("Description:").map_or(t, str::trim_start);
        if t.is_empty() {
            continue;
        }
        if joinable && !labelled(t) {
            let last = out.last_mut().expect("a line to join");
            last.push(' ');
            last.push_str(t);
        } else {
            out.push(t.to_string());
        }
        joinable = true;
    }
    if let Some(at) = fold_at {
        if folded.is_empty() {
            out.remove(at);
        } else {
            out[at] = folded.join(" · ");
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

/// A node: its icon, name and level, a "+" while a point can go in
fn node(
    ui: &mut UiFrame,
    ctx: &BuildCtx,
    n: &Node,
    r: Rect,
    ring: [f32; 4],
    alpha: f32,
    learnable: bool,
) {
    let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    let earlier = if n.earlier { 0.6 } else { 1.0 };
    style::push_white(ui, draw::rounded_rect(r.x, r.y, r.w, r.h, 6.0, fade(ring)));
    style::push_white(
        ui,
        draw::rounded_rect(
            r.x + 1.0,
            r.y + 1.0,
            r.w - 2.0,
            r.h - 2.0,
            5.0,
            fade(NODE_BG),
        ),
    );
    let pad = ((r.h - ICON) / 2.0).floor();
    let icon = Rect::new(r.x + pad, r.y + pad, ICON, ICON);
    frame::image(ui, icon, n.icon.clone(), [1.0, 1.0, 1.0, alpha * earlier]);
    let tx = r.x + pad + ICON + 8.0;
    let plus_w = if learnable { 18.0 } else { 0.0 };
    let max_w = r.x + r.w - tx - 6.0 - plus_w;
    let name = format_skill_display_name(n.skill, ctx.data.skill_name.as_ref());
    let name = style::fit_small(ui, name, max_w);
    let lv = level(&ctx.character.skills, n.skill);
    let text_color = fade(if n.earlier { style::DIM } else { style::TEXT });
    style::outlined(ui, tx, r.y + 17.0, &name, text_color);
    let lv_color = if lv >= i16::from(n.max) {
        style::GOOD
    } else {
        style::DIM
    };
    style::outlined(
        ui,
        tx,
        r.y + 33.0,
        &format!("{lv} / {}", n.max),
        fade(lv_color),
    );
    if learnable {
        style::outlined(ui, r.x + r.w - 6.0 - 10.0, r.y + 25.0, "+", style::ACCENT);
    }
}

/// A line from `a`'s right edge to `b`'s left, bent once just after `a`
fn link(ui: &mut UiFrame, a: Rect, b: Rect, color: [f32; 4], thick: f32) {
    let y1 = (a.y + a.h / 2.0).floor();
    let y2 = (b.y + b.h / 2.0).floor();
    let x1 = a.x + a.w;
    let xb = x1 + ELBOW;
    let mut seg = |x: f32, y: f32, w: f32, h: f32| {
        style::push_quad(ui, draw::quad_vertices(x, y, w, h, color));
    };
    if y1 == y2 {
        seg(x1, y1, b.x - x1, thick);
        return;
    }
    seg(x1, y1, xb - x1, thick);
    seg(xb, y1.min(y2), thick, (y2 - y1).abs() + thick);
    seg(xb, y2, b.x - xb, thick);
}

#[cfg(test)]
pub(super) mod tests {

    fn flow(text: &[&str]) -> Vec<String> {
        super::reflow_about(&text.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_description_flows_into_paragraphs_with_its_labels_kept() {
        let out = flow(&[
            "Max Level: 10",
            "Skill Form: Active",
            "Type: Supportive",
            "Target: Caster",
            "Enables the caster",
            "to run",
            "with incredible speed. At levels",
            "7 and up it lasts longer.",
            "",
            "[Lv 1]: Speed +5%",
            "[Lv 2]: Speed +10%",
        ]);
        assert_eq!(
            out,
            vec![
                "Active · Supportive · Caster",
                "Enables the caster to run with incredible speed. At levels 7 and up it lasts longer.",
                "",
                "[Lv 1]: Speed +5%",
                "[Lv 2]: Speed +10%",
            ]
        );
        // a labelled line's value carries on over the next lines
        assert_eq!(flow(&["Content: Raises AGI", "and speed."]), vec!["Content: Raises AGI and speed."]);
        assert_eq!(flow(&["Max Level: 5"]), Vec::<String>::new());
    }

    use super::*;

    const KNIGHT: u16 = 7;

    fn learnt(skill: SkillEnum, level: i16, sp_cost: i16, kind: nostalre_game::skill::SkillTargetType) -> nostalre_game::skill::SkillData {
        nostalre_game::skill::SkillData { skill, level, selected_level: level, sp_cost, attack_range: 9, upgradable: false, skill_target_type: kind }
    }

    pub(in crate::menu) fn mage() -> nostalre_game::character::Character {
        use nostalre_game::skill::SkillTargetType as T;
        let mut c = nostalre_game::character::Character::new();
        c.skills.set_skills(vec![
            learnt(SkillEnum::MgSrecovery, 5, 0, T::Passive),
            learnt(SkillEnum::MgSight, 1, 10, T::MySelf),
            learnt(SkillEnum::MgColdbolt, 5, 20, T::Target),
            learnt(SkillEnum::MgFirewall, 5, 40, T::Ground),
            learnt(SkillEnum::MgThunderstorm, 0, 29, T::Ground),
        ]);
        c
    }

    #[test]
    fn a_learnt_skill_is_used_as_its_hotbar_slot_and_a_passive_or_unlearnt_one_is_not() {
        let data = nostalre_game::data_table::DataTable::new();
        let mut c = mage();
        let ctx = BuildCtx::test(&mut c, &data);
        for (skill, level) in [(SkillEnum::MgSight, 1), (SkillEnum::MgColdbolt, 5), (SkillEnum::MgFirewall, 5)] {
            assert!(
                matches!(Skills::use_event(&ctx, skill), Some(GameEvent::RequestUseSkill { skill: s, level: l }) if s == skill && l == level),
                "{skill:?}"
            );
        }
        assert!(Skills::use_event(&ctx, SkillEnum::MgSrecovery).is_none());
        assert!(Skills::passive(&ctx, SkillEnum::MgSrecovery));
        assert!(!Skills::passive(&ctx, SkillEnum::MgSight));
        assert!(Skills::use_event(&ctx, SkillEnum::MgThunderstorm).is_none());
    }

    #[test]
    fn use_shows_for_a_skill_that_is_used_and_says_passive_for_one_that_is_not() {
        let data = nostalre_game::data_table::DataTable::new();
        let mut c = mage();
        let mut ctx = BuildCtx::test(&mut c, &data);
        ctx.job_class = 2;
        let mut screen = Skills::default();
        screen.pick_for_test(&ctx, SkillEnum::MgSight);
        let (_, hints) = screen.footer(&ctx);
        assert!(hints.iter().any(|h| h.key == Some(Key::Use)));
        screen.pick_for_test(&ctx, SkillEnum::MgSrecovery);
        let (help, hints) = screen.footer(&ctx);
        assert!(!hints.iter().any(|h| h.key == Some(Key::Use)));
        assert!(help.contains("Passive"), "{help}");
        // U on a passive one sends nothing and leaves the menu as it is
        let mut events = Vec::new();
        let keys = Keys { use_skill: true, ..Keys::default() };
        screen.use_picked(&ctx, &keys, &mut events);
        assert!(events.is_empty() && !screen.take_used());
        // R3 (C on the menu) on Fire Wall: its request, as its slot's
        screen.pick_for_test(&ctx, SkillEnum::MgFirewall);
        let keys = Keys { compare: true, ..Keys::default() };
        screen.use_picked(&ctx, &keys, &mut events);
        assert!(matches!(events.as_slice(), [GameEvent::RequestUseSkill { skill: SkillEnum::MgFirewall, level: 5 }]));
        assert!(screen.take_used() && !screen.take_used());
    }

    #[test]
    fn a_skill_sits_right_of_what_it_needs_and_earlier_skills_come_first() {
        let tree = skill_tree::tree(KNIGHT);
        let nodes = layout(&tree, KNIGHT);
        let find = |s| nodes.iter().find(|n| n.skill == s).unwrap();
        let bash = find(SkillEnum::SmBash);
        assert!(bash.earlier);
        assert_eq!(bash.col, 0);
        let pierce = find(SkillEnum::KnPierce);
        let mastery = find(SkillEnum::KnSpearmastery);
        assert_eq!(pierce.col, mastery.col + 1);
        let bowling = find(SkillEnum::KnBowlingbash);
        for (need, _) in bowling.requires {
            assert!(find(*need).col < bowling.col);
        }
        // no two nodes share a cell
        for (i, a) in nodes.iter().enumerate() {
            for b in &nodes[i + 1..] {
                assert!((a.col, a.row) != (b.col, b.row));
            }
        }
    }

    #[test]
    fn a_level_is_staged_while_points_and_levels_are_left() {
        // the server says it can go up: as many levels as points, up to its most
        assert!(can_stage(3, 0, 10, 0, true));
        assert!(can_stage(3, 0, 10, 2, true));
        assert!(!can_stage(0, 0, 10, 0, true), "no points left");
        assert!(!can_stage(5, 8, 10, 2, true), "at its most with the staged ones");
        // not open now (locked, or the server says no): nothing staged; once one is staged the rest follow
        assert!(!can_stage(5, 0, 10, 0, false));
        assert!(can_stage(5, 0, 10, 1, false));
    }

    #[test]
    fn confirm_learns_the_staged_levels_in_order() {
        let staged = [SkillEnum::SmSword, SkillEnum::SmSword, SkillEnum::SmBash];
        let events = stage_events(&staged);
        assert_eq!(events.len(), 3);
        assert!(matches!(events[0], GameEvent::RequestSkillLevelUp { skill: SkillEnum::SmSword }));
        assert!(matches!(events[2], GameEvent::RequestSkillLevelUp { skill: SkillEnum::SmBash }));
        let mut skills = Skills::default();
        assert!(!skills.has_staged());
        assert_eq!(skills.pad_hints().iter().map(|h| h.1).collect::<Vec<_>>(), ["Add level", "Close"]);
        skills.staged.push(SkillEnum::SmBash);
        assert!(skills.has_staged());
        assert_eq!(skills.staged_on(SkillEnum::SmBash), 1);
        assert_eq!(skills.pad_hints().iter().map(|h| h.1).collect::<Vec<_>>(), ["Add level", "Take back", "Confirm", "Close"]);
    }

    #[test]
    fn a_locked_skill_names_the_first_need_not_met() {
        let needs = [(SkillEnum::SmSword, 1u8), (SkillEnum::SmBash, 5u8)];
        let lv = |s: SkillEnum| if s == SkillEnum::SmSword { 1 } else { 2 };
        assert_eq!(first_unmet(&needs, lv), Some((SkillEnum::SmBash, 5)));
        assert_eq!(first_unmet(&needs, |_| 10), None);
        assert_eq!(first_unmet(&needs, |_| 0), Some((SkillEnum::SmSword, 1)));
    }

    #[test]
    fn every_job_page_lays_out() {
        for job in [0, 1, 7, 4008, 4054, 4252] {
            let tree = skill_tree::tree(job);
            for page in skill_tree::pages(job, &tree) {
                assert!(!layout(&tree, page).is_empty(), "job {job} page {page}");
            }
        }
    }
}

/// d27: a description line without the client's colour codes
fn strip_codes(line: &str) -> String {
    nostalre_ui::draw::strip_color_codes(line)
}
    /// fx2 (rv2 F1): the staged levels for the leaving question: each skill once, its levels counted, in staged order
    #[test]
    fn the_staged_levels_are_summed_up_for_the_question() {
        let name = |s: SkillEnum| format!("{s:?}");
        assert_eq!(staged_skill_summary(&[], name), None);
        let staged = [SkillEnum::SmSword, SkillEnum::SmBash, SkillEnum::SmSword];
        assert_eq!(staged_skill_summary(&staged, name), Some((3, "SmSword +2 · SmBash +1".to_string())));
    }

