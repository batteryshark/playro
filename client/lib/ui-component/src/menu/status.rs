//! Status: the six stats with their raise buttons, the traits for a 4th job, what they add up to.
use super::frame::{self, COLUMN_GAP, Hint, Key, Keys};
use super::{ACTION_BASE_ID, ROW_BASE_ID};
use crate::BuildCtx;
use crate::game::status_window::{StatRow, combat, raise, stat_rows, trait_rows};
use crate::hud::style;
use nostalre_game::character::is_fourth_job;
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const STATS: [&str; 6] = ["STR", "AGI", "VIT", "INT", "DEX", "LUK"];
const TRAITS: [&str; 6] = ["POW", "STA", "WIS", "SPL", "CON", "CRT"];
/// ux: what the picked stat gives, one short line
const ABOUT: [&str; 12] = [
    "Melee attack · carry weight",
    "Attack speed · dodge",
    "HP · defence · recovery",
    "Magic attack · SP · magic defence",
    "Hit · ranged attack · cast speed",
    "Critical · perfect dodge",
    "P.ATK: raw attack power",
    "RES: physical resistance",
    "MRES: magic resistance",
    "S.MATK: raw magic power",
    "H.PLUS: more healing",
    "C.RATE: harder criticals",
];
const COMBAT: [&str; 8] = ["ATK", "MATK", "HIT", "CRIT", "DEF", "MDEF", "FLEE", "ASPD"];
/// Twelve rows and two headings fit a 720-high screen
const ROW_H: f32 = 34.0;
const LEFT_W: f32 = 380.0;
const NAME_W: f32 = 64.0;
const VALUE_W: f32 = 46.0;
const BONUS_W: f32 = 56.0;
const PLUS: f32 = 26.0;

#[derive(Default)]
pub(super) struct Status {
    /// STR to LUK, then POW to CRT
    picked: usize,
    /// fx2 (rv2 F1): the points put on the rows but not sent yet; Confirm sends them, Reset drops them
    staged: Staged,
}

/// fx2 (rv2 F1): what one more point costs on a stat at `value` (rAthena's PC_STATUS_POINT_COST: 2 up to 10, one more
/// each ten after; from 100, 16 and four more each five)
pub(super) fn point_cost(value: u16) -> u16 {
    if value < 100 { value.saturating_sub(1) / 10 + 2 } else { 16 + 4 * ((value - 100) / 5) }
}

/// fx2 (rv2 F1): status points put on the twelve rows (STR..LUK, POW..CRT) before they are spent: a stat point is
/// permanent, so + and − only stage them, the preview shows the staged total, and Confirm sends them
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Staged {
    pub add: [u16; 12],
}

impl Staged {
    /// The cost of a row's `k`-th extra point (from 0): the server's cost for the first, then as the cost rises with
    /// the value (a trait point costs the same each time)
    pub fn step_cost(row: &StatRow, k: u16, is_trait: bool) -> u16 {
        if row.cost == 0 {
            return 0;
        }
        if is_trait || k == 0 {
            return row.cost;
        }
        let drift = i32::from(point_cost(row.base.saturating_add(k))) - i32::from(point_cost(row.base));
        (i32::from(row.cost) + drift).max(1) as u16
    }

    /// What `n` points on a row cost in all
    pub fn cost_of(row: &StatRow, n: u16, is_trait: bool) -> u32 {
        (0..n).map(|k| u32::from(Self::step_cost(row, k, is_trait))).sum()
    }

    /// The points the staged rows of one pool (stats from 0, traits from 6) take
    pub fn spent(&self, rows: &[StatRow; 6], first: usize) -> u32 {
        let is_trait = first >= 6;
        rows.iter().enumerate().map(|(i, r)| Self::cost_of(r, self.add[first + i], is_trait)).sum()
    }

    /// Whether row `i` (of its pool `rows`, which starts at `first`) can take one more point out of `points`
    pub fn can_add(&self, i: usize, rows: &[StatRow; 6], first: usize, points: u32) -> bool {
        let row = &rows[i - first];
        let next = Self::step_cost(row, self.add[i], first >= 6);
        next > 0 && self.spent(rows, first) + u32::from(next) <= points
    }

    pub fn put(&mut self, i: usize) {
        self.add[i] = self.add[i].saturating_add(1);
    }

    /// One point taken back from row `i`; false when it had none
    pub fn take_back(&mut self, i: usize) -> bool {
        let had = self.add[i] > 0;
        self.add[i] = self.add[i].saturating_sub(1);
        had
    }

    pub fn reset(&mut self) {
        self.add = [0; 12];
    }

    pub fn any(&self) -> bool {
        self.add.iter().any(|&n| n > 0)
    }

    /// The single-point requests Confirm sends, row by row in order (the server checks each)
    pub fn events(&self, stats: &[StatRow; 6], traits: &[StatRow; 6]) -> Vec<GameEvent> {
        let mut out = Vec::new();
        for (i, &n) in self.add.iter().enumerate() {
            let (row, is_trait) = if i < 6 { (&stats[i], false) } else { (&traits[i - 6], true) };
            for _ in 0..n {
                out.push(raise(row, is_trait));
            }
        }
        out
    }

    /// Staged points that no longer fit (a pool's points went down: spent elsewhere, a reset): all dropped
    pub fn keep_valid(&mut self, stats: &[StatRow; 6], stat_points: u32, traits: &[StatRow; 6], trait_points: u32) {
        if self.spent(stats, 0) > stat_points || self.spent(traits, 6) > trait_points {
            self.reset();
        }
    }
}

/// fx2 (rv2 F1): the desktop menu's hints on Character: Enter stages a point; with points staged, Del takes one back
/// and Space confirms them
pub(super) fn desktop_hints(staged: bool) -> Vec<Hint> {
    let mut hints = vec![Hint::MOVE, Hint::tap("Enter", "add", Key::Enter)];
    if staged {
        hints.push(Hint::tap("Del", "take back", Key::Remove));
        hints.push(Hint::tap("Space", "confirm", Key::Confirm));
    }
    hints.push(Hint::BACK);
    hints
}

/// fx2 (rv2 F1): [`Status::staged_summary`] on its own (tests): the points the staged rows spend and the rows
pub(super) fn staged_summary(staged: &Staged, stats: &[StatRow; 6], traits: &[StatRow; 6]) -> Option<(u32, String)> {
    if !staged.any() {
        return None;
    }
    let spend = staged.spent(stats, 0) + staged.spent(traits, 6);
    let rows: Vec<String> = staged
        .add
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(i, n)| format!("{} +{n}", if i < 6 { STATS[i] } else { TRAITS[i - 6] }))
        .collect();
    Some((spend, rows.join(" · ")))
}

impl Status {
    pub fn footer(&self) -> (String, Vec<Hint>) {
        (
            ABOUT[self.picked].to_string(),
            desktop_hints(self.staged.any()),
        )
    }

    /// fx2 (rv2 F1): points staged and not sent (the controller's Start confirms them then)
    pub fn has_staged(&self) -> bool {
        self.staged.any()
    }

    /// fy2 (rv4 W1): the stat points left after what is staged (the Character tab's badge)
    pub fn stat_points_left(&self, c: &nostalre_game::character::Character) -> u32 {
        c.status_point.saturating_sub(self.staged.spent(&stat_rows(c), 0))
    }

    /// fx2 (rv2 F1): what is staged, for the question asked on leaving: the points it spends and its rows
    /// ("STR +2 · AGI +1"); None with nothing staged
    pub fn staged_summary(&self, c: &nostalre_game::character::Character) -> Option<(u32, String)> {
        let (stats, traits) = (stat_rows(c), trait_rows(c));
        staged_summary(&self.staged, &stats, &traits)
    }

    /// fx2 (rv2 F1): the staged points sent (Confirm), the rows cleared
    pub fn confirm_staged(&mut self, c: &nostalre_game::character::Character) -> Vec<GameEvent> {
        let events = self.staged.events(&stat_rows(c), &trait_rows(c));
        self.staged.reset();
        events
    }

    /// fx2 (rv2 F1): the staged points dropped (Discard)
    pub fn discard_staged(&mut self) {
        self.staged.reset();
    }

    /// fx2 (rv2 F1, F13): the controller's hints on this screen: A adds a point, X takes one back, Start confirms
    pub fn pad_hints(&self) -> Vec<(&'static [crate::pad_glyph::PadGlyph], &'static str)> {
        use crate::pad_glyph::PadGlyph;
        let mut rows: Vec<(&'static [PadGlyph], &'static str)> = vec![(&[PadGlyph::A], "Add")];
        if self.staged.any() {
            rows.push((&[PadGlyph::X], "Take back"));
            rows.push((&[PadGlyph::Menu], "Confirm"));
            rows.push((&[PadGlyph::B], "Close"));
        } else {
            rows.push((&[PadGlyph::B, PadGlyph::Menu], "Close"));
        }
        rows
    }

    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        ctx: &BuildCtx,
        area: Rect,
        keys: &Keys,
        events: &mut Vec<GameEvent>,
    ) {
        let c = &*ctx.character;
        let has_traits = is_fourth_job(ctx.job_class);
        let rows = if has_traits { 12 } else { 6 };
        self.picked = frame::step(keys, self.picked, rows);
        let left_w = LEFT_W.min(area.w * 0.5);
        let mut raised = None;
        self.staged.keep_valid(&stat_rows(c), c.status_point, &trait_rows(c), c.traits.points);

        let y = frame::section(ui, area.x, area.y, left_w, "Stats");
        let stats = stat_rows(c);
        if let Some(i) = self.rows(ui, area.x, y, left_w, &stats, &STATS, 0, c.status_point) {
            raised = Some(i);
        }
        let mut y = y + 6.0 * ROW_H + 18.0;
        y = frame::section(ui, area.x, y, left_w, "Traits");
        let traits = trait_rows(c);
        if has_traits {
            if let Some(i) = self.rows(ui, area.x, y, left_w, &traits, &TRAITS, 6, c.traits.points)
            {
                raised = Some(i);
            }
        } else {
            let line = "Trait points come with the 4th job.";
            style::text(ui, area.x, style::baseline(ui, y), line, style::DIM);
        }

        if keys.enter {
            raised = Some(self.picked);
        }
        // fx2 (rv2 F1): the desktop menu stages too: Enter or + puts a point on the row, Del takes one back, Space
        // sends them (leaving asks: Menu::leave_question)
        if let Some(i) = raised {
            let (pool, first, points) = if i < 6 { (&stats, 0, c.status_point) } else { (&traits, 6, c.traits.points) };
            if self.staged.can_add(i, pool, first, points) {
                self.staged.put(i);
            }
        }
        if keys.remove {
            self.staged.take_back(self.picked);
        }
        if keys.confirm && self.staged.any() {
            events.extend(self.staged.events(&stats, &traits));
            self.staged.reset();
        }

        let x = area.x + left_w + COLUMN_GAP;
        let w = area.w - left_w - COLUMN_GAP;
        let y = frame::section(ui, x, area.y, w, "Combat");
        let values = combat(c);
        grid(ui, x, y, w, &COMBAT, &values);
        if has_traits {
            let t = &c.traits;
            let y = frame::section(ui, x, y + 4.0 * ROW_H + 18.0, w, "Trait combat");
            let labels = [
                "P.ATK",
                "S.MATK",
                "RES",
                "MRES",
                "H.PLUS",
                "C.RATE",
                "Trait points",
            ];
            let values = [
                t.p_atk,
                t.s_matk,
                t.res,
                t.mres,
                t.h_plus,
                t.c_rate,
                t.points as i32,
            ]
            .map(|v| v.to_string());
            grid(ui, x, y, w, &labels, &values);
        }
    }

    /// Six rows from `top`, numbered from `first`; returns the one whose raise was clicked
    #[allow(clippy::too_many_arguments)]
    fn rows(
        &mut self,
        ui: &mut UiFrame,
        x: f32,
        top: f32,
        w: f32,
        rows: &[StatRow; 6],
        names: &[&str; 6],
        first: usize,
        points: u32,
    ) -> Option<usize> {
        let line = style::line(ui);
        let mut raised = None;
        for (i, (row, name)) in rows.iter().zip(names).enumerate() {
            let index = first + i;
            let rect = Rect::new(x, top + i as f32 * ROW_H, w, ROW_H);
            let id = WidgetId(ROW_BASE_ID + index as u32);
            if frame::row(ui, id, rect, index == self.picked).clicked() {
                self.picked = index;
            }
            let baseline = frame::row_baseline(ui, rect);
            let mut cx = x + frame::ROW_TEXT;
            style::text_bold(ui, cx, baseline, name, style::TEXT);
            cx += NAME_W;
            // fx2 (rv2 F1): a staged row reads "40 → 43"
            let staged = self.staged.add[index];
            let value = if staged > 0 { format!("{} → {}", row.base, row.base + staged) } else { row.base.to_string() };
            style::text_right(
                ui,
                cx + VALUE_W + if staged > 0 { 36.0 } else { 0.0 },
                baseline,
                &value,
                if staged > 0 { style::ACCENT } else { style::TEXT },
            );
            cx += VALUE_W + 10.0 + if staged > 0 { 36.0 } else { 0.0 };
            if row.bonus != 0 {
                let bonus = format!("{:+}", row.bonus);
                style::text(ui, cx, baseline, &bonus, style::GOOD);
            }
            cx += BONUS_W;
            let next = Staged::step_cost(row, staged, first >= 6);
            if next > 0 {
                style::text(ui, cx, baseline, &format!("cost {next}"), style::DIM);
            }
            if self.staged.can_add(index, rows, first, points) {
                let plus = Rect::new(
                    x + w - PLUS - 6.0,
                    rect.y + ((ROW_H - PLUS) / 2.0).floor(),
                    PLUS,
                    PLUS,
                );
                let resp = ui.interact(WidgetId(ACTION_BASE_ID + index as u32), plus);
                style::slot(ui, plus, resp.hovered());
                let pw = style::measure_bold(ui, "+");
                let pb = style::baseline(ui, plus.y + ((PLUS - line) / 2.0).floor());
                style::text_bold(
                    ui,
                    plus.x + ((PLUS - pw) / 2.0).floor(),
                    pb,
                    "+",
                    style::ACCENT,
                );
                if resp.clicked() {
                    self.picked = index;
                    raised = Some(index);
                }
            }
        }
        raised
    }
}

/// fx2 (rv2 F54): ATK, MATK, HIT, CRIT, DEF, MDEF, FLEE, ASPD as totals (the preview's numbers), not kRO's "base + bonus"
/// fy2 (rv4 W1): the stats' header: "16 of 30 points left" while points are staged, else "30 points"
fn points_note(left: u32, all: u32) -> String {
    if left < all { format!("{left} of {all} points left") } else { format!("{all} point{}", if all == 1 { "" } else { "s" }) }
}

pub(super) fn combat_totals(c: &nostalre_game::character::Character) -> [String; 8] {
    let aspd = (200.0 - c.aspd as f32 / 10.0).max(0.0).floor() as i32;
    [
        c.atk1 + c.atk2,
        c.matk1 + c.matk2,
        c.hit,
        c.critical,
        c.def1 + c.def2,
        c.mdef1 + c.mdef2,
        c.flee1,
        aspd,
    ]
    .map(|v| v.to_string())
}

/// Labels and values in two columns
fn grid(ui: &mut UiFrame, x: f32, top: f32, w: f32, labels: &[&str], values: &[String]) {
    let line = style::line(ui);
    let col_w = ((w - COLUMN_GAP) / 2.0).floor();
    let rows = labels.len().div_ceil(2);
    for (i, (label, value)) in labels.iter().zip(values).enumerate() {
        let (col, row) = (i / rows, i % rows);
        let cx = x + col as f32 * (col_w + COLUMN_GAP);
        let baseline = style::baseline(
            ui,
            top + row as f32 * ROW_H + ((ROW_H - line) / 2.0).floor(),
        );
        style::text(ui, cx, baseline, label, style::DIM);
        style::text_right(ui, cx + col_w, baseline, value, style::TEXT);
    }
}

// --- iOS: the glass status screen: the stats (and a 4th job's traits) as large rows, each with a round + while a
// point can go in, the combat values and what the picked stat does on a warm pane beside them
impl Status {
    pub fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx, s: &frame::Sheet, keys: &Keys, events: &mut Vec<GameEvent>) {
        use crate::glass;
        let area = s.content;
        let gap = s.gap + 4.0;
        {
            let c = &*ctx.character;
            let (stats, traits) = (stat_rows(c), trait_rows(c));
            self.staged.keep_valid(&stats, c.status_point, &traits, c.traits.points);
        }
        // d27: the picked stat raised (fx2: by the points staged on it, else by one), as the map server works it out
        // (asked before `c` borrows)
        let preview_n = if self.picked < 6 { self.staged.add[self.picked].clamp(1, 255) as u8 } else { 1 };
        let preview = (self.picked < 6).then(|| {
            let fp = nostalre_game::compare::fingerprint(ctx.character);
            let key = (self.picked as u8, preview_n);
            ctx.character.stat_preview.want(key, fp).or_else(|| ctx.character.stat_preview.last(key))
        }).flatten();
        // fy2 (rv4 W2): every staged stat's own preview (its points), summed: the combat block shows "84 → 86"
        let staged_deltas = {
            let fp = nostalre_game::compare::fingerprint(ctx.character);
            let mut sum: Vec<(&'static str, i32)> = Vec::new();
            for i in 0..6 {
                let n = self.staged.add[i];
                if n == 0 {
                    continue;
                }
                let key = (i as u8, n.min(255) as u8);
                let got = ctx.character.stat_preview.want(key, fp).or_else(|| ctx.character.stat_preview.last(key));
                if let Some(p) = got.filter(|p| p.status == 0) {
                    for (label, before, after) in crate::compare::changes(&p.before, &p.after) {
                        match sum.iter_mut().find(|(l, _)| *l == label) {
                            Some(e) => e.1 += after - before,
                            None => sum.push((label, after - before)),
                        }
                    }
                }
            }
            sum
        };
        let delta_of = |label: &str| staged_deltas.iter().find(|(l, _)| *l == label).map_or(0, |e| e.1);
        let c = &*ctx.character;
        let has_traits = is_fourth_job(ctx.job_class);
        let rows = if has_traits { 12 } else { 6 };
        self.picked = frame::step(keys, self.picked, rows).min(rows - 1);
        // pI-3: upright the stats (and traits) take the top, the pane goes under them
        let (cols, rows_h) = if s.narrow {
            (if has_traits { 2.0 } else { 1.0 }, (area.h * 0.5).floor())
        } else {
            (if has_traits { 3.0 } else { 2.0 }, area.h)
        };
        let col_w = ((area.w - gap * (cols - 1.0)) / cols).floor();
        let stats_w = if has_traits || s.narrow { col_w } else { (area.w * 0.5).floor() };
        let stats = stat_rows(c);
        let traits = trait_rows(c);
        let left = c.status_point.saturating_sub(self.staged.spent(&stats, 0));
        // fy2 (rv4 W1): one count: "16 of 30 points left" while points are staged, else "30 points"
        let points = points_note(left, c.status_point);
        let mut step = self.glass_rows(ui, Rect::new(area.x, area.y, stats_w, rows_h), ("Stats", &points), &stats, &STATS, 0, c.status_point);
        let mut x = area.x + stats_w + gap;
        if has_traits {
            let left = c.traits.points.saturating_sub(self.staged.spent(&traits, 6));
            let points = points_note(left, c.traits.points);
            if let Some(t) = self.glass_rows(ui, Rect::new(x, area.y, col_w, rows_h), ("Traits", &points), &traits, &TRAITS, 6, c.traits.points) {
                step = Some(t);
            }
            x += col_w + gap;
        }
        // fx2 (rv2 F1): a controller's A adds a point to the picked row, X takes one back (the keyboard's Enter, S)
        if keys.enter {
            step = Some((self.picked, true));
        }
        if keys.to_bar {
            step = Some((self.picked, false));
        }
        if let Some((i, add)) = step {
            let (pool, first, points) = if i < 6 { (&stats, 0, c.status_point) } else { (&traits, 6, c.traits.points) };
            if !add {
                self.staged.take_back(i);
            } else if self.staged.can_add(i, pool, first, points) {
                self.staged.put(i);
            }
        }
        if keys.remove {
            self.staged.reset();
        }

        // the pane: what the picked stat does, the combat values
        let pane = if s.narrow {
            let y = area.y + rows_h + gap;
            Rect::new(area.x, y, area.w, area.y + area.h - y)
        } else {
            Rect::new(x, area.y, area.x + area.w - x, area.h)
        };
        glass::face(ui, pane, 16.0);
        // fx2 (rv2 F1, F19): the pane's foot: Reset and the one primary, Confirm, with what it spends
        let touch = ui.touch_min().max(44.0).ceil();
        let foot = Rect::new(pane.x + 14.0, pane.y + pane.h - 14.0 - touch, pane.w - 28.0, touch);
        let spend = self.staged.spent(&stats, 0) + self.staged.spent(&traits, 6);
        let reset_w = (foot.w * 0.34).floor();
        let reset = Rect::new(foot.x, foot.y, reset_w, foot.h);
        let confirm = Rect::new(foot.x + reset_w + 10.0, foot.y, foot.w - reset_w - 10.0, foot.h);
        let any = self.staged.any();
        let reset_label = if ui.ctx.pad_labels { "" } else { "Reset" };
        if glass::button_enabled(ui, WidgetId(super::STAGE_RESET_ID), reset, reset_label, glass::Kind::Secondary, any) {
            self.staged.reset();
        }
        if ui.ctx.pad_labels {
            crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::Y, reset, "Reset", glass::INK, glass::BODY);
        }
        let confirm_label = if any { format!("Confirm ({spend} point{})", if spend == 1 { "" } else { "s" }) } else { "Confirm".to_string() };
        let scale = glass::fit_scale(ui, &confirm_label, confirm.w - 16.0, glass::TITLE);
        if glass::button_scaled(ui, WidgetId(super::STAGE_CONFIRM_ID), confirm, if ui.ctx.pad_labels { "" } else { &confirm_label }, glass::Kind::Primary, any, scale)
            || (keys.confirm && any)
        {
            events.extend(self.staged.events(&stats, &traits));
            self.staged.reset();
        }
        if ui.ctx.pad_labels {
            crate::pad_glyph::button_label(ui, crate::pad_glyph::PadStyle::Xbox, crate::pad_glyph::PadGlyph::Menu, confirm, &confirm_label, if any { glass::WHITE } else { glass::INK }, glass::BODY);
        }
        let pane_bottom = foot.y - 8.0;
        let pad = 18.0;
        let (px, pw) = (pane.x + pad, pane.w - 2.0 * pad);
        let mut y = pane.y + 14.0;
        let job = format!("{} · {}", c.name, nostalre_game::character::job_class_name(ctx.job_class));
        let job = glass::fit_bold(ui, &job, pw, glass::BODY);
        glass::text_bold(ui, px, glass::baseline(ui, y, glass::BODY), &job, glass::INK, glass::BODY);
        y += glass::line(ui, glass::BODY) + 4.0;
        // d44: fame and a Taekwon Ranker's perks
        // ux: "Fame 500 · Rank #1", the Ranker's perks on one line under it
        if let Some(fame) = super::home::fame_short(c, ctx.job_class).filter(|f| f != "0" || c.is_taekwon_ranker(ctx.job_class)) {
            let line = glass::fit(ui, &format!("Fame {fame}"), pw, 1.0);
            glass::text_bold(ui, px, glass::baseline(ui, y, 1.0), &line, glass::INK, 1.0);
            y += glass::line(ui, 1.0);
            if c.is_taekwon_ranker(ctx.job_class) {
                let perks = if nostalre_game::character::is_after_taekwon(ctx.job_class) {
                    "Ranker (kept): 3× HP/SP · Taekwon skills · kick chains"
                } else {
                    "Ranker: 3× HP/SP · Taekwon skills · kick chains"
                };
                let perks = glass::fit(ui, perks, pw, 1.0);
                glass::text(ui, px, glass::baseline(ui, y, 1.0), &perks, glass::INK_SOFT, 1.0);
                y += glass::line(ui, 1.0);
            }
            y += 4.0;
        }
        // d47: a Taekwon's mission and its progress
        if let Some(m) = &c.tk_mission {
            let line = glass::fit(ui, &format!("Mission {}", m.line()), pw, 1.0);
            glass::text_bold(ui, px, glass::baseline(ui, y, 1.0), &line, glass::INK, 1.0);
            y += glass::line(ui, 1.0) + 4.0;
        }
        // fx2 (rv2 F54): the line says which stat it describes
        let names = STATS.iter().chain(TRAITS.iter()).collect::<Vec<_>>();
        let about = glass::fit(ui, &format!("{}: {}", names[self.picked], ABOUT[self.picked]), pw, 1.0);
        glass::text(ui, px, glass::baseline(ui, y, 1.0), &about, glass::INK_SOFT, 1.0);
        y += glass::line(ui, 1.0);
        y += 8.0;
        let mut grid_at = |y: f32, heading: &str, labels: &[&str], values: &[String]| -> f32 {
            let y = frame::glass_section(ui, px - 4.0, y, pw + 4.0, heading);
            let lh = glass::line(ui, glass::BODY) + 4.0;
            let cgap = 24.0;
            let cw = ((pw - cgap) / 2.0).floor();
            let per = labels.len().div_ceil(2);
            for (i, (label, value)) in labels.iter().zip(values).enumerate() {
                let (col, row) = (i / per, i % per);
                let cx = px + col as f32 * (cw + cgap);
                let b = glass::baseline(ui, y + row as f32 * lh, glass::BODY);
                glass::text(ui, cx, b, label, glass::INK_SOFT, glass::BODY);
                // fy2 (rv4 W2): a total the staged points change: "84 → 86", the new figure in the staging blue
                let d = delta_of(label);
                match value.parse::<i32>() {
                    Ok(v) if d != 0 => {
                        let to = format!("→ {}", v + d);
                        let tw = glass::measure_bold(ui, &to, glass::BODY);
                        glass::text_bold(ui, cx + cw - tw, b, &to, glass::BLUE_BOTTOM, glass::BODY);
                        glass::text_right(ui, cx + cw - tw - 6.0, b, value, glass::INK_SOFT, glass::BODY);
                    }
                    _ => glass::text_right(ui, cx + cw, b, value, glass::INK, glass::BODY),
                }
            }
            y + per as f32 * lh + 8.0
        };
        // fx2 (rv2 F54): the totals, as the preview's "ATK 86 → 87" counts them (not "69 + 17")
        let values = combat_totals(c);
        y = grid_at(y, "Combat", &COMBAT, &values);
        if has_traits {
            let t = &c.traits;
            let labels = ["P.ATK", "S.MATK", "RES", "MRES", "H.PLUS", "C.RATE"];
            let values = [t.p_atk, t.s_matk, t.res, t.mres, t.h_plus, t.c_rate].map(|v| v.to_string());
            y = grid_at(y, "Trait combat", &labels, &values);
        }
        // d27: what one more point in the picked stat does to the totals (the server's own calculation); it takes
        // the place of the note on trait points
        if self.picked < 6 {
            let staged = self.staged.add[self.picked];
            let left = c.status_point.saturating_sub(self.staged.spent(&stats, 0));
            let end = self.glass_preview(ui, preview, &stats[self.picked], STATS[self.picked], (staged, left), px, y, pw, pane_bottom);
            // fx2 (rv2 F54): the pane's lower half: HP, SP and what the character carries, where there is room
            let lh = glass::line(ui, 1.0) + 2.0;
            // fy2 (rv4 W1): no second points count here while staging (the header says it); W2: Max HP / SP with the
            // staged change
            let fmt = |v: i64| crate::helper::format::format_thousands(v);
            let staged_to = |v: i64, label: &str| match delta_of(label) {
                0 => fmt(v),
                d => format!("{} → {}", fmt(v), fmt(v + i64::from(d))),
            };
            let mut body = vec![
                ("Max HP", staged_to(i64::from(c.max_hp), "Max HP")),
                ("Max SP", staged_to(i64::from(c.max_sp), "Max SP")),
                ("Weight limit", fmt(i64::from(c.inventory.max_weight / 10))),
            ];
            if !self.has_staged() {
                body.push(("Points", c.status_point.to_string()));
            }
            let top = end + 10.0;
            if top + glass::line(ui, 1.0) + 8.0 + 2.0 * lh <= pane_bottom {
                let y = frame::glass_section(ui, px - 4.0, top, pw + 4.0, "Body");
                let cgap = 24.0;
                let cw = ((pw - cgap) / 2.0).floor();
                for (i, (label, value)) in body.iter().enumerate() {
                    let (col, row) = (i / 2, i % 2);
                    let cx = px + col as f32 * (cw + cgap);
                    let b = glass::baseline(ui, y + row as f32 * lh, 1.0);
                    glass::text(ui, cx, b, label, glass::INK_SOFT, 1.0);
                    glass::text_right(ui, cx + cw, b, value, glass::INK, 1.0);
                }
            }
        } else if !has_traits {
            let note = "Trait points come with the 4th job.";
            if y + glass::line(ui, 1.0) < pane_bottom {
                glass::text(ui, px, glass::baseline(ui, y, 1.0), note, glass::INK_FAINT, 1.0);
            }
        }
    }

    /// A column of six stat rows under its heading (`points` on its right): each with a − and a + that stage a point
    /// (fx2, rv2 F1 / F19: secondary steppers, a + greyed when the next point is not affordable); returns the row
    /// whose stepper was tapped and whether it was the +
    #[allow(clippy::too_many_arguments)]
    fn glass_rows(
        &mut self,
        ui: &mut UiFrame,
        col: Rect,
        (heading, points_note): (&str, &str),
        rows: &[StatRow; 6],
        names: &[&str; 6],
        first: usize,
        points: u32,
    ) -> Option<(usize, bool)> {
        use crate::glass;
        let touch = ui.touch_min().max(44.0).ceil();
        let y = frame::glass_section(ui, col.x, col.y, col.w - glass::measure_bold(ui, points_note, 1.0) - 14.0, heading);
        glass::text_bold(ui, col.x + col.w - glass::measure_bold(ui, points_note, 1.0) - 4.0, glass::baseline(ui, col.y, 1.0), points_note, glass::INK, 1.0);
        let rgap = 6.0;
        let rh = ((col.y + col.h - y - 5.0 * rgap) / 6.0).min(touch * 1.15).floor().max(touch.min(40.0));
        let mut step = None;
        for (i, (row, name)) in rows.iter().zip(names).enumerate() {
            let index = first + i;
            let r = Rect::new(col.x, y + i as f32 * (rh + rgap), col.w, rh);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + index as u32), r);
            glass::row(ui, r, index == self.picked);
            if resp.clicked() || resp.right_clicked() {
                self.picked = index;
            }
            let b = glass::baseline_in(ui, r, glass::TITLE);
            glass::text_bold(ui, r.x + 16.0, b, name, glass::INK, glass::BODY);
            let mut cx = r.x + 16.0 + glass::measure_bold(ui, "WWWW", glass::BODY);
            let staged = self.staged.add[index];
            let base = row.base.to_string();
            glass::text_bold(ui, cx, b, &base, glass::INK, glass::TITLE);
            cx += glass::measure_bold(ui, "000", glass::TITLE) + 8.0;
            if staged > 0 {
                // "40 → 43": the staged value in blue
                let to = format!("→ {}", row.base + staged);
                glass::text_bold(ui, cx, b, &to, glass::BLUE_BOTTOM, glass::TITLE);
                cx += glass::measure_bold(ui, &to, glass::TITLE) + 8.0;
            } else if row.bonus != 0 {
                glass::text(ui, cx, b, &format!("{:+}", row.bonus), glass::GOOD, glass::BODY);
                cx += glass::measure(ui, "+00", glass::BODY) + 8.0;
            }
            let side = (rh - 8.0).max(touch.min(rh));
            let plus = Rect::new(r.x + r.w - side - 4.0, r.y + (rh - side) / 2.0, side, side);
            let minus = Rect::new(plus.x - side - 6.0, plus.y, side, side);
            let next = Staged::step_cost(row, staged, first >= 6);
            let can = self.staged.can_add(index, rows, first, points);
            if next > 0 {
                let cost = format!("cost {next}");
                let cw = glass::measure(ui, &cost, 1.0);
                if minus.x - 10.0 - cw > cx {
                    glass::text_right(ui, minus.x - 10.0, b, &cost, if can { glass::INK_FAINT } else { glass::WARN }, 1.0);
                }
            }
            let took = glass::button_enabled(ui, WidgetId(super::STAGE_BASE_ID + index as u32), minus, "", glass::Kind::Secondary, staged > 0);
            let put = glass::button_enabled(ui, WidgetId(ACTION_BASE_ID + index as u32), plus, "", glass::Kind::Secondary, can);
            // the − and + drawn large, as the ✕ is
            for (r, on, vertical) in [(minus, staged > 0, false), (plus, can, true)] {
                let (mx, my) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                let arm = (r.w * 0.2).floor();
                let ink = if on { glass::INK } else { glass::INK_FAINT };
                glass::push(ui, glass::line_mesh([mx - arm, my], [mx + arm, my], 4.0, ink));
                if vertical {
                    glass::push(ui, glass::line_mesh([mx, my - arm], [mx, my + arm], 4.0, ink));
                }
            }
            if put && can {
                self.picked = index;
                step = Some((index, true));
            }
            if took {
                self.picked = index;
                step = Some((index, false));
            }
        }
        step
    }

    /// d27: "STR +1 (2 points)": the totals that change, before → after, under the combat values; returns the y
    /// under it
    #[allow(clippy::too_many_arguments)]
    fn glass_preview(
        &self,
        ui: &mut UiFrame,
        preview: Option<nostalre_game::server_query::StatPreview>,
        row: &StatRow,
        name: &str,
        (staged, left): (u16, u32),
        px: f32,
        y: f32,
        pw: f32,
        bottom: f32,
    ) -> f32 {
        use crate::glass;
        // fx2 (rv2 F1): with points staged, what they add up to ("STR 40 → 43 · 17 points left"); else the next one
        let heading = if staged > 0 {
            format!("{name} {} → {} · {left} point{} left", row.base, row.base + staged, if left == 1 { "" } else { "s" })
        } else if row.cost > 0 {
            format!("{name} +1 · {} point{}{}", row.cost, if row.cost == 1 { "" } else { "s" }, if left < u32::from(row.cost) { " (not enough)" } else { "" })
        } else {
            format!("{name} +1")
        };
        let mut y = frame::glass_section(ui, px - 4.0, y, pw + 4.0, &heading);
        let lh = glass::line(ui, 1.0) + 2.0;
        let Some(p) = preview else {
            glass::text(ui, px, glass::baseline(ui, y, 1.0), "Working it out...", glass::INK_FAINT, 1.0);
            return y + lh;
        };
        if p.status == 2 {
            glass::text(ui, px, glass::baseline(ui, y, 1.0), "At its highest already", glass::INK_FAINT, 1.0);
            return y + lh;
        }
        // ul (audit: the preview repeated "STR 81 → 82" while the row shows "80 +1"): only the derived numbers
        let mut changes = crate::compare::changes(&p.before, &p.after);
        changes.retain(|c| c.0 != name);
        let cgap = 18.0;
        let cw = ((pw - cgap) / 2.0).floor();
        for (i, (label, before, after)) in changes.iter().enumerate() {
            let (col, r) = (i % 2, i / 2);
            let top = y + r as f32 * lh;
            if top + lh > bottom {
                break;
            }
            let cx = px + col as f32 * (cw + cgap);
            crate::compare::arrow_text_pub(ui, cx, top, &format!("{label} {before}"), &after.to_string(), glass::INK, 1.0);
            crate::compare::delta_pub(ui, cx + cw, top, after - before, false, 1.0);
        }
        y += changes.len().div_ceil(2) as f32 * lh;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(base: u16, cost: u16) -> StatRow {
        StatRow { base, bonus: 0, cost, status_id: 13 }
    }

    /// fx2 (rv2 F1): the question's line names the staged rows and what they spend; the desktop's hints follow
    #[test]
    fn the_staged_rows_are_summed_up_for_the_question() {
        let stats = [row(40, 5), row(20, 3), row(1, 2), row(1, 2), row(1, 2), row(1, 2)];
        let traits = [row(0, 0), row(0, 0), row(0, 0), row(0, 0), row(0, 0), row(0, 0)];
        let mut staged = Staged::default();
        assert_eq!(staged_summary(&staged, &stats, &traits), None);
        staged.put(0);
        staged.put(0);
        staged.put(1);
        assert_eq!(staged_summary(&staged, &stats, &traits), Some((5 + 6 + 3, "STR +2 · AGI +1".to_string())));
        let keys = |staged| desktop_hints(staged).iter().map(|h| h.key).collect::<Vec<_>>();
        assert!(!keys(false).contains(&Some(Key::Confirm)));
        assert!(keys(true).contains(&Some(Key::Confirm)) && keys(true).contains(&Some(Key::Remove)));
    }

    #[test]
    fn a_stat_point_costs_as_rathena_counts_it() {
        assert_eq!(point_cost(1), 2);
        assert_eq!(point_cost(10), 2);
        assert_eq!(point_cost(11), 3);
        assert_eq!(point_cost(40), 5);
        assert_eq!(point_cost(41), 6);
        assert_eq!(point_cost(99), 11);
        assert_eq!(point_cost(100), 16);
        assert_eq!(point_cost(105), 20);
    }

    #[test]
    fn staged_points_cost_more_as_the_value_rises() {
        // rv2: STR 40 cost 5, then 6 (30 points to 19 in two taps)
        let r = row(40, 5);
        assert_eq!(Staged::step_cost(&r, 0, false), 5);
        assert_eq!(Staged::step_cost(&r, 1, false), 6);
        assert_eq!(Staged::cost_of(&r, 2, false), 11);
        // a trait point costs the same each time; a row at its cap (cost 0) takes none
        assert_eq!(Staged::cost_of(&row(5, 1), 3, true), 3);
        assert_eq!(Staged::step_cost(&row(99, 0), 0, false), 0);
    }

    #[test]
    fn plus_stages_until_the_points_run_out_and_nothing_is_sent_before_confirm() {
        let stats: [StatRow; 6] = std::array::from_fn(|i| StatRow { base: 40, bonus: 0, cost: 5, status_id: 13 + i as u16 });
        let traits: [StatRow; 6] = std::array::from_fn(|i| StatRow { base: 0, bonus: 0, cost: 0, status_id: 219 + i as u16 });
        let mut s = Staged::default();
        assert!(!s.any());
        // 12 points: STR 40 (5), 41 (6), then 42 would cost 6 more
        assert!(s.can_add(0, &stats, 0, 12));
        s.put(0);
        assert!(s.can_add(0, &stats, 0, 12));
        s.put(0);
        assert_eq!(s.spent(&stats, 0), 11);
        assert!(!s.can_add(0, &stats, 0, 12));
        assert!(!s.can_add(1, &stats, 0, 12), "AGI's 5 does not fit the 1 left");
        // take one back: the point is free again
        assert!(s.take_back(0));
        assert!(s.can_add(1, &stats, 0, 12));
        s.put(1);
        // Confirm: one request a point, in row order
        let events = s.events(&stats, &traits);
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], GameEvent::RequestStatChange { status_id: 13, amount: 1 }));
        assert!(matches!(events[1], GameEvent::RequestStatChange { status_id: 14, amount: 1 }));
        // Reset: nothing staged; nothing taken back from an empty row
        s.reset();
        assert!(!s.any());
        assert!(!s.take_back(0));
    }

    #[test]
    fn staged_points_that_no_longer_fit_are_dropped() {
        let stats: [StatRow; 6] = std::array::from_fn(|_| row(40, 5));
        let traits: [StatRow; 6] = std::array::from_fn(|_| row(0, 0));
        let mut s = Staged::default();
        s.put(2);
        s.put(2);
        s.keep_valid(&stats, 11, &traits, 0);
        assert!(s.any());
        s.keep_valid(&stats, 10, &traits, 0);
        assert!(!s.any());
    }

    #[test]
    fn the_controller_hints_name_the_verbs_and_start_confirms_only_with_points_staged() {
        let mut st = Status::default();
        let labels = |st: &Status| st.pad_hints().iter().map(|h| h.1).collect::<Vec<_>>();
        assert_eq!(labels(&st), ["Add", "Close"]);
        assert!(!st.has_staged());
        st.staged.put(0);
        assert!(st.has_staged());
        assert_eq!(labels(&st), ["Add", "Take back", "Confirm", "Close"]);
    }

    #[test]
    fn combat_shows_totals() {
        let mut c = nostalre_game::character::Character::default();
        (c.atk1, c.atk2, c.def1, c.def2, c.flee1, c.flee2) = (69, 17, 10, 5, 80, 3);
        let v = combat_totals(&c);
        assert_eq!(v[0], "86");
        assert_eq!(v[4], "15");
        assert_eq!(v[6], "80");
    }
}
