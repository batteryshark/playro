//! sr (docs/SERVER-RULES-DESIGN.md step 7, PlayRO repo): Server Rules, the server's gameplay rules on one glass
//! sheet beside Settings (client-only settings stay in Settings). Built from what the server sent in its capability
//! handshake (`PRS|d|` metadata, `PRS|r|` values: [`nostalre_game::server_caps`]), so a rule the server adds needs no
//! client code. Six tabs, the manifest's groups: Difficulty, Classes, Economy, World, Events, Quality of life.
//!
//! Each row: the rule's title, its value (blue when it differs from the default, the default named under it), and
//! for a GM the way to change it: a toggle or a choice by a tap on the row (the next choice), a rate, percent or
//! number by its − and + (the presets: 0.5x .. 100x for a rate). The foot: "Reset this tab" and "Reset all". A
//! change goes to the server as a whisper (`set#key#value`, the client's [`GameEvent::ServerRuleSet`]); the server
//! checks the GM level and the range, applies it with the same functions its NPCs use and tells every client, so
//! the row shows the new value when the server says. Anyone else sees the rules read-only. On a server without
//! PlayRO's rules the sheet says so (the menu hides its entry there).
use std::collections::HashMap;

use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_game::server_caps::{RuleKind, RuleMeta};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const SERVER_RULES_WINDOW_ID: WidgetId = WidgetId(9700);
const CLOSE_ID: WidgetId = WidgetId(9701);
const TAB_BASE: u32 = 9702; // 9702..9707
const RESET_TAB_ID: WidgetId = WidgetId(9708);
const RESET_ALL_ID: WidgetId = WidgetId(9709);
const LIST_SCROLL: (WidgetId, WidgetId) = (WidgetId(9710), WidgetId(9711));
const ROW_BASE: u32 = 9720; // 9720..9739
const MINUS_BASE: u32 = 9740; // 9740..9759
const PLUS_BASE: u32 = 9760; // 9760..9779
const MAX_ROWS: usize = 20;

/// The manifest's groups, in the page's order (docs/SERVER-MODS.md)
pub const GROUPS: [&str; 6] = ["Difficulty", "Classes", "Economy", "World", "Events", "Quality of life"];

/// A rate's steps (hundredths: 0.5x .. 100x, Server Settings' presets)
const RATE_STEPS: [i32; 12] = [50, 100, 200, 300, 500, 1000, 1500, 2000, 2500, 5000, 7500, 10000];
/// A death penalty's (hundredths of a percent)
const PERCENT_STEPS: [i32; 9] = [0, 50, 100, 200, 300, 500, 1000, 2000, 5000];
/// A number's
const NUMBER_STEPS: [i32; 16] = [0, 1, 2, 5, 10, 20, 25, 50, 100, 150, 200, 250, 500, 750, 999, 1000];

/// What the server said, as the page shows it
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesState {
    /// The handshake has not answered yet
    Checking,
    /// A server without PlayRO's rules
    None,
    Rules { gm: bool, rules: Vec<RuleMeta>, values: HashMap<String, i32> },
}

pub struct ServerRulesWindow {
    open: bool,
    tab: usize,
    offset: usize,
    /// Set by the client each frame while open
    pub state: RulesState,
}

impl Default for ServerRulesWindow {
    fn default() -> Self {
        Self { open: false, tab: 0, offset: 0, state: RulesState::Checking }
    }
}

/// A value in words: "2.5x", "1%", "On", "Story", "100"
pub fn format_value(rule: &RuleMeta, v: i32) -> String {
    let hundredths = |v: i32| {
        let whole = v / 100;
        let frac = (v % 100).abs();
        if frac == 0 {
            format!("{whole}")
        } else if frac % 10 == 0 {
            format!("{whole}.{}", frac / 10)
        } else {
            format!("{whole}.{frac:02}")
        }
    };
    match &rule.kind {
        RuleKind::Toggle => if v != 0 { "On" } else { "Off" }.to_string(),
        RuleKind::Choice => rule.choices.iter().find(|(c, _)| *c == v).map_or_else(|| v.to_string(), |(_, n)| n.clone()),
        RuleKind::Rate => format!("{}x", hundredths(v)),
        RuleKind::Percent => format!("{}%", hundredths(v)),
        RuleKind::Number | RuleKind::Other(_) => v.to_string(),
    }
}

/// The value a tap on the row gives (a toggle flipped, the next choice); None for a stepped kind
pub fn tapped_value(rule: &RuleMeta, v: i32) -> Option<i32> {
    match rule.kind {
        RuleKind::Toggle => Some(if v != 0 { 0 } else { 1 }),
        RuleKind::Choice => {
            let i = rule.choices.iter().position(|(c, _)| *c == v);
            let next = i.map_or(0, |i| (i + 1) % rule.choices.len().max(1));
            rule.choices.get(next).map(|(c, _)| *c)
        }
        _ => None,
    }
}

/// ux: a rule's title without an explanation in parentheses ("Appraiser (identify the bag)" → "Appraiser"); a
/// one-word unit ("(seconds)") stays
pub fn short_title(title: &str) -> &str {
    match title.find(" (") {
        Some(at) if title.ends_with(')') && title[at + 2..title.len() - 1].split_whitespace().count() > 1 => &title[..at],
        _ => title,
    }
}

/// fx2 (rv2 F41): a rule's description line under its title
const DESC_SCALE: f32 = 0.85;

/// fx2 (rv2 F41): the pill's step for any kind: a choice's previous or next (round), a stepped kind's preset
pub fn rule_step(rule: &RuleMeta, v: i32, up: bool) -> Option<i32> {
    if rule.kind == RuleKind::Choice {
        let n = rule.choices.len();
        if n < 2 {
            return None;
        }
        let i = rule.choices.iter().position(|(c, _)| *c == v).unwrap_or(0);
        let next = if up { (i + 1) % n } else { (i + n - 1) % n };
        return rule.choices.get(next).map(|(c, _)| *c);
    }
    stepped_value(rule, v, up)
}

/// fx2 (rv2 F41): what a rule does, in a line: the client's words for the rules it knows (the server sends a title
/// only), else the explanation the title carried in parentheses ("Appraiser (identify the bag)")
pub fn describe(rule: &RuleMeta) -> Option<String> {
    let known = match rule.key.as_str() {
        "base" => "Experience from monsters toward your base level",
        "job" => "Experience from monsters toward your job level",
        "quest" => "Experience quests give when you hand them in",
        "common" => "How often monsters drop materials and loot",
        "heal" => "How often monsters drop potions and food",
        "use" => "How often monsters drop other usable items",
        "equip" => "How often monsters drop weapons and armour",
        "card" => "How often monsters drop cards",
        "mvp" => "The items an MVP gives the one who beat it",
        "treasure" => "What guild castles' treasure boxes hold",
        "death_b" => "Base experience lost when you die",
        "death_j" => "Job experience lost when you die",
        "tk_kills" => "Kills a Taekwon Mission asks for",
        "tk_fame" => "Fame points a finished Taekwon Mission gives",
        "overweight_attack" => "At 90% weight or more you cannot attack (classic RO)",
        "solo_party" => "Party-only quests and skills work for a party of one",
        "jobs_instant" => "The Job Master changes your class without the job quest",
        "rk_after" => "What Taekwon Rankers keep once they change class",
        "rk_cap" => "The highest level a Taekwon can reach",
        "item_auto_get" => "Monster drops go straight into your bag",
        "mvp_difficulty" => "How hard MVP bosses fight back",
        "mvp_grace" => "How long a boss waits before it fights after you arrive",
        "auto_identify" => "Unknown items are identified when you pick them up",
        "kafra_bank" => "Every Kafra and the Storage Bell can bank your zeny",
        "portable_storage" => "Open your Kafra storage anywhere with the Storage Bell",
        "porter" => "The Tool Dealer Bell sends a porter to sell your junk",
        "porter_trip" => "How long the porter is away selling",
        "quest_objects_hidden" => "Quest objects show only while you are on their quest",
        "solo_item_storage" => "Any item can go in storage or the cart",
        "solo_item_drop" => "Any item can be dropped",
        "journal_items" => "The Journal keeps a record of the items you have found",
        "drop_lookup" => "The Journal shows which monsters drop an item",
        "xmas_event" => "Christmas towns, monsters and quests",
        "mvp_room" => "An NPC opens a private room to fight MVPs alone",
        "wing_smith" => "An NPC makes Butterfly and Fly Wings",
        _ if rule.key.starts_with("era_") => "This era's maps, monsters and quests",
        _ => "",
    };
    if !known.is_empty() {
        return Some(known.to_string());
    }
    let short = short_title(&rule.title);
    (short.len() < rule.title.len()).then(|| {
        let note = rule.title[short.len() + 2..rule.title.len() - 1].trim();
        let mut c = note.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    })
}

/// The step below (`up` false) or above a value: the kind's presets and the default, in the rule's range
pub fn stepped_value(rule: &RuleMeta, v: i32, up: bool) -> Option<i32> {
    let steps: &[i32] = match rule.kind {
        RuleKind::Rate => &RATE_STEPS,
        RuleKind::Percent => &PERCENT_STEPS,
        RuleKind::Number => &NUMBER_STEPS,
        _ => return None,
    };
    let mut all: Vec<i32> = steps.iter().copied().chain([rule.default]).filter(|s| (rule.min..=rule.max).contains(s)).collect();
    all.sort_unstable();
    all.dedup();
    if up { all.into_iter().find(|&s| s > v) } else { all.into_iter().rev().find(|&s| s < v) }
}

impl ServerRulesWindow {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    fn build_sheet(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let sheet = glass_sheet::open(ui, SERVER_RULES_WINDOW_ID, "Game rules", (1060.0, 640.0));
        let touch = sheet.touch;
        let c = sheet.content;
        let (gm, rules, values) = match &self.state {
            RulesState::Checking => {
                glass_sheet::empty(ui, c, "Asking the server…");
                if sheet.close(ui, CLOSE_ID) {
                    self.open = false;
                }
                return events;
            }
            RulesState::None => {
                glass_sheet::empty(ui, c, "No rules on this server");
                if sheet.close(ui, CLOSE_ID) {
                    self.open = false;
                }
                return events;
            }
            RulesState::Rules { gm, rules, values } => (*gm, rules.clone(), values.clone()),
        };
        // the tabs; hb: LB / RB turn them (as the other glass sheets with tabs)
        glass_sheet::offer_shoulder_tabs(ui, SERVER_RULES_WINDOW_ID);
        let step = glass_sheet::shoulder_step(ui, SERVER_RULES_WINDOW_ID);
        if step != 0 {
            self.tab = (self.tab as i32 + step).rem_euclid(GROUPS.len() as i32) as usize;
            self.offset = 0;
        }
        // ta: each tab as wide as its label asks, and no ellipsis first (upright "Quality…": the tab's own label
        // shrinks a step, then takes two lines)
        let widths = glass::tab_widths(ui, &GROUPS, c.w, 8.0, 200.0);
        for (i, label) in GROUPS.iter().enumerate() {
            let r = Rect::new(c.x + widths[i].0, c.y, widths[i].1, touch);
            if glass::tab(ui, WidgetId(TAB_BASE + i as u32), r, label, self.tab == i) && self.tab != i {
                self.tab = i;
                self.offset = 0;
            }
        }
        let body = Rect::new(c.x, c.y + touch + glass_sheet::GAP, c.w, c.y + c.h - (c.y + touch + glass_sheet::GAP));
        let group = GROUPS[self.tab];
        let shown: Vec<&RuleMeta> = rules.iter().filter(|r| r.group == group).collect();
        let value = |r: &RuleMeta| values.get(&r.key).copied().unwrap_or(r.default);
        if shown.is_empty() {
            glass_sheet::empty(ui, body, "No rules here");
        } else {
            // ux: one line a rule at touch height: the title left; the value right (a switch for On / Off), "default
            // X" faint before it only when changed; fx2 (rv2 F41): a line under the title saying what the rule does,
            // and a GM's steps as Settings' ◂ value ▸ pill (its halves the − and + targets), not round − / + buttons
            let lh = glass::line(ui, 1.0);
            let small = glass::line(ui, DESC_SCALE);
            let row_h = touch.max(lh + small + 16.0).floor();
            let mut offset = self.offset;
            let rows = glass_sheet::rows(ui, LIST_SCROLL, ROW_BASE, MAX_ROWS, body, row_h, &mut offset, shown.len(), None);
            self.offset = offset;
            for (slot, (i, r, tapped, _, _)) in rows.into_iter().enumerate() {
                let rule = shown[i];
                let v = value(rule);
                let changed = v != rule.default;
                glass::row(ui, r, false);
                let x = r.x + 16.0;
                let toggle = rule.kind == RuleKind::Toggle;
                let pill_rule = gm && !toggle && (stepped_value(rule, v, true).is_some() || stepped_value(rule, v, false).is_some() || rule.kind == RuleKind::Choice);
                let shown_v = format_value(rule, v);
                let ink = if changed { glass::BLUE_BOTTOM } else { glass::INK };
                // the value's place at the right
                let value_left = if toggle {
                    let ph = (touch * 0.6).floor();
                    let sw = (ph * 1.7).floor();
                    let sr = Rect::new(r.x + r.w - 16.0 - sw, r.y + ((r.h - ph) / 2.0).floor(), sw, ph);
                    glass::switch(ui, sr, v != 0);
                    sr.x
                } else if pill_rule {
                    let pw = (glass::measure_bold(ui, &shown_v, glass::BODY) + 80.0).max(170.0).ceil();
                    let ph = (touch - 6.0).min(r.h - 8.0).floor();
                    let f = Rect::new(r.x + r.w - 12.0 - pw, r.y + ((r.h - ph) / 2.0).floor(), pw, ph);
                    let (down, up) = (rule_step(rule, v, false), rule_step(rule, v, true));
                    let left = Rect::new(f.x, f.y, (f.w / 2.0).floor(), f.h);
                    let right = Rect::new(left.x + left.w, f.y, f.w - left.w, f.h);
                    let minus = ui.interact(WidgetId(MINUS_BASE + slot as u32), left).clicked();
                    let plus = ui.interact(WidgetId(PLUS_BASE + slot as u32), right).clicked();
                    glass::face(ui, f, (f.h / 2.0).floor());
                    let cy = f.y + f.h / 2.0;
                    glass::chevron(ui, f.x + 16.0, cy, -1.0, 0.0, 14.0, if down.is_some() { glass::INK_SOFT } else { glass::INK_FAINT });
                    glass::chevron(ui, f.x + f.w - 16.0, cy, 1.0, 0.0, 14.0, if up.is_some() { glass::INK_SOFT } else { glass::INK_FAINT });
                    let label = glass::fit_bold(ui, &shown_v, f.w - 64.0, glass::BODY);
                    glass::text_centered(ui, f.x + f.w / 2.0, glass::baseline_in(ui, f, glass::BODY), &label, ink, glass::BODY);
                    if let Some(nv) = if minus { down } else if plus { up } else { None } {
                        events.push(GameEvent::ServerRuleSet { key: rule.key.clone(), value: nv });
                    }
                    f.x
                } else {
                    let vw = glass::measure_bold(ui, &shown_v, 1.0);
                    let value_right = r.x + r.w - 16.0;
                    glass::text_bold(ui, value_right - vw, glass::baseline_in(ui, r, 1.0), &shown_v, ink, 1.0);
                    value_right - vw
                };
                let mut right = value_left - 16.0;
                if changed {
                    let d = format!("default {}", format_value(rule, rule.default));
                    let dw = glass::measure(ui, &d, 0.85);
                    if right - dw > x + 160.0 {
                        glass::text_right(ui, right, glass::baseline_in(ui, r, 0.85), &d, glass::INK_SOFT, 0.85);
                        right -= dw + 16.0;
                    }
                }
                let desc = describe(rule);
                let top = if desc.is_some() { r.y + ((r.h - lh - small - 2.0) / 2.0).floor() } else { r.y + ((r.h - lh) / 2.0).floor() };
                let title = glass::fit_bold(ui, short_title(&rule.title), right - x, 1.0);
                glass::text_bold(ui, x, glass::baseline(ui, top, 1.0), &title, glass::INK, 1.0);
                if let Some(d) = desc {
                    let d = glass::fit(ui, &d, right - x, DESC_SCALE);
                    glass::text(ui, x, glass::baseline(ui, top + lh + 2.0, DESC_SCALE), &d, glass::INK_SOFT, DESC_SCALE);
                }
                if gm
                    && !pill_rule
                    && tapped
                    && let Some(nv) = tapped_value(rule, v)
                {
                    events.push(GameEvent::ServerRuleSet { key: rule.key.clone(), value: nv });
                }
            }
        }
        // the foot: resets (GM) or the read-only note
        if gm {
            let differs = |r: &&RuleMeta| value(r) != r.default;
            let tab_dirty = shown.iter().any(differs);
            let any_dirty = rules.iter().any(|r| value(r) != r.default);
            let (tapped, start) = sheet.actions(ui, &[(RESET_TAB_ID, "Reset this tab", false, tab_dirty), (RESET_ALL_ID, "Reset all", false, any_dirty)]);
            let reset: Vec<&RuleMeta> = match tapped {
                Some(0) => shown.iter().copied().filter(differs).collect(),
                Some(1) => rules.iter().filter(|r| value(r) != r.default).collect(),
                _ => Vec::new(),
            };
            events.extend(reset.into_iter().map(|r| GameEvent::ServerRuleSet { key: r.key.clone(), value: r.default }));
            sheet.hints(ui, start, &[(&[G::LB, G::RB], "Tabs"), (&[G::A], "Change")], "");
        } else {
            sheet.hints(ui, sheet.foot.x + sheet.foot.w, &[(&[G::LB, G::RB], "Tabs")], "Read only");
        }
        if sheet.close(ui, CLOSE_ID) {
            self.open = false;
        }
        events
    }
}

impl Window for ServerRulesWindow {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for ServerRulesWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        self.build_sheet(ui)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles_lose_their_explanations_but_keep_units() {
        assert_eq!(super::short_title("Appraiser (identify the bag)"), "Appraiser");
        assert_eq!(super::short_title("Porter's trip (seconds)"), "Porter's trip (seconds)");
        assert_eq!(super::short_title("Base EXP"), "Base EXP");
    }

    use super::*;

    fn rule(kind: RuleKind, default: i32, min: i32, max: i32, choices: &[(i32, &str)]) -> RuleMeta {
        RuleMeta {
            key: "k".into(),
            group: "Difficulty".into(),
            kind,
            default,
            min,
            max,
            choices: choices.iter().map(|(v, n)| (*v, n.to_string())).collect(),
            title: "T".into(),
        }
    }

    #[test]
    fn values_read_as_the_npc_says_them() {
        let rate = rule(RuleKind::Rate, 100, 0, 100000, &[]);
        assert_eq!(format_value(&rate, 250), "2.5x");
        assert_eq!(format_value(&rate, 50), "0.5x");
        assert_eq!(format_value(&rate, 10000), "100x");
        let pct = rule(RuleKind::Percent, 100, 0, 10000, &[]);
        assert_eq!(format_value(&pct, 100), "1%");
        assert_eq!(format_value(&pct, 5), "0.05%");
        let mvp = rule(RuleKind::Choice, 0, 0, 2, &[(0, "Original"), (1, "Story"), (2, "Heroic")]);
        assert_eq!(format_value(&mvp, 1), "Story");
        assert_eq!(format_value(&rule(RuleKind::Toggle, 0, 0, 1, &[]), 1), "On");
    }

    #[test]
    fn a_tap_flips_a_toggle_and_walks_the_choices() {
        let mvp = rule(RuleKind::Choice, 0, 0, 2, &[(0, "Original"), (1, "Story"), (2, "Heroic")]);
        assert_eq!(tapped_value(&mvp, 0), Some(1));
        assert_eq!(tapped_value(&mvp, 2), Some(0));
        assert_eq!(tapped_value(&rule(RuleKind::Toggle, 0, 0, 1, &[]), 0), Some(1));
        assert_eq!(tapped_value(&rule(RuleKind::Rate, 100, 0, 100000, &[]), 100), None);
    }

    #[test]
    fn the_steps_go_through_the_presets_in_range() {
        let rate = rule(RuleKind::Rate, 100, 0, 100000, &[]);
        assert_eq!(stepped_value(&rate, 100, true), Some(200));
        assert_eq!(stepped_value(&rate, 100, false), Some(50));
        assert_eq!(stepped_value(&rate, 50, false), None);
        assert_eq!(stepped_value(&rate, 10000, true), None);
        // a value between presets steps to the next one
        assert_eq!(stepped_value(&rate, 250, true), Some(300));
        // kills per mission 1..250, default 100
        let kills = rule(RuleKind::Number, 100, 1, 250, &[]);
        assert_eq!(stepped_value(&kills, 1, false), None);
        assert_eq!(stepped_value(&kills, 250, true), None);
        assert_eq!(stepped_value(&kills, 100, true), Some(150));
        // the default is a step even when no preset
        let odd = rule(RuleKind::Number, 7, 0, 10, &[]);
        assert_eq!(stepped_value(&odd, 5, true), Some(7));
    }

    /// fx2 (rv2 F41): every rule says what it does; a choice's pill steps both ways
    #[test]
    fn rules_are_described_and_choices_step_both_ways() {
        let mut appraiser = rule(RuleKind::Toggle, 1, 0, 1, &[]);
        appraiser.key = "appraiser".into();
        appraiser.title = "Appraiser (identify the bag)".into();
        assert_eq!(describe(&appraiser).as_deref(), Some("Identify the bag"));
        let mut solo = rule(RuleKind::Toggle, 0, 0, 1, &[]);
        solo.key = "solo_party".into();
        solo.title = "Solo party content".into();
        assert!(describe(&solo).is_some_and(|d| d.contains("party of one")));
        let mut bare = rule(RuleKind::Toggle, 0, 0, 1, &[]);
        bare.key = "unknown".into();
        assert_eq!(describe(&bare), None);
        let mvp = rule(RuleKind::Choice, 0, 0, 2, &[(0, "Original"), (1, "Story"), (2, "Heroic")]);
        assert_eq!(rule_step(&mvp, 0, false), Some(2));
        assert_eq!(rule_step(&mvp, 0, true), Some(1));
        let rate = rule(RuleKind::Rate, 100, 0, 100000, &[]);
        assert_eq!(rule_step(&rate, 100, true), Some(200));
    }
}
