//! lx (d57m): Laphine Synthesis and Laphine Upgrade, the windows rAthena opens for a `laphine_synthesis()` box (a
//! "... Combination Scroll" / SynthesisBox, such as the World Cup scroll 23824) and a `laphine_upgrade()` box (an
//! Illusion / Sage Legacy cube, a refining ticket). What a box takes, gives and does comes from the bundled server db,
//! as the server reads it: `laphine_synthesis.yml`, `laphine_upgrade.yml`, `item_group_db.yml` (what a synthesis
//! gives), `item_randomopt_group.yml` (the options an upgrade rolls). Item names are AegisNames, resolved through
//! [`ItemDb`]. The rules mirror rAthena's `clif_parse_laphine_synthesis` / `clif_parse_laphine_upgrade` (clif.cpp),
//! so the window offers only what the server takes.
//!
//! The files are read with a line scan (rAthena writes them in one fixed layout), as item_db.rs reads its own.

use crate::item::Item;
use crate::item_db::ItemDb;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// rAthena's MAX_REFINE
pub const MAX_REFINE: u8 = 20;

/// One requirement of a synthesis: `amount` of the item, from one bag stack
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub aegis: String,
    pub amount: u16,
}

/// A `laphine_synthesis.yml` entry
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Synthesis {
    pub aegis: String,
    pub reward_group: String,
    /// How many requirements (bag stacks) the server wants (RequiredRequirementsCount, default 1)
    pub required: u16,
    pub requirements: Vec<Requirement>,
    pub min_refine: u8,
    pub max_refine: u8,
}

/// A `laphine_upgrade.yml` entry
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Upgrade {
    pub aegis: String,
    pub option_group: Option<String>,
    pub targets: Vec<String>,
    pub min_refine: u8,
    pub max_refine: u8,
    pub result_refine: u8,
    pub result_refine_min: u8,
    pub result_refine_max: u8,
    pub cards_allowed: bool,
    pub required_options: u8,
}

pub(crate) fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `key: value` of a line (`- ` taken off), the value without a comment or quotes
pub(crate) fn key_value(body: &str) -> Option<(&str, &str)> {
    let body = body.strip_prefix("- ").unwrap_or(body);
    let (k, v) = body.split_once(':')?;
    let v = v.split(" #").next().unwrap_or("").trim();
    let v = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v);
    Some((k.trim(), v))
}

/// The meaningful lines of a db file: (indent, body), comments and blanks left out
pub(crate) fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().filter_map(|l| {
        let t = l.trim_end();
        let b = t.trim_start();
        (!b.is_empty() && !b.starts_with('#')).then(|| (indent(t), b))
    })
}

pub(crate) fn num<T: std::str::FromStr + Default>(v: &str) -> T {
    v.parse().unwrap_or_default()
}

pub fn parse_synthesis(text: &str) -> Vec<Synthesis> {
    let mut out: Vec<Synthesis> = Vec::new();
    let mut in_requirements = false;
    for (ind, body) in lines(text) {
        let Some((k, v)) = key_value(body) else { continue };
        if ind == 2 && body.starts_with("- Item:") {
            out.push(Synthesis {
                aegis: v.to_string(),
                reward_group: String::new(),
                required: 1,
                requirements: Vec::new(),
                min_refine: 0,
                max_refine: MAX_REFINE,
            });
            in_requirements = false;
            continue;
        }
        let Some(e) = out.last_mut() else { continue };
        match ind {
            4 => {
                in_requirements = k == "Requirements";
                match k {
                    "RewardGroup" => e.reward_group = v.to_string(),
                    "RequiredRequirementsCount" => e.required = num(v),
                    "MinimumRefine" => e.min_refine = num(v),
                    "MaximumRefine" => e.max_refine = num(v),
                    _ => {}
                }
            }
            6 if in_requirements && k == "Item" => e.requirements.push(Requirement { aegis: v.to_string(), amount: 1 }),
            8 if in_requirements && k == "Amount" => {
                if let Some(r) = e.requirements.last_mut() {
                    r.amount = num(v);
                }
            }
            _ => {}
        }
    }
    out
}

pub fn parse_upgrade(text: &str) -> Vec<Upgrade> {
    let mut out: Vec<Upgrade> = Vec::new();
    let mut in_targets = false;
    for (ind, body) in lines(text) {
        let Some((k, v)) = key_value(body) else { continue };
        if ind == 2 && body.starts_with("- Item:") {
            out.push(Upgrade { aegis: v.to_string(), max_refine: MAX_REFINE, ..Default::default() });
            in_targets = false;
            continue;
        }
        let Some(e) = out.last_mut() else { continue };
        match ind {
            4 => {
                in_targets = k == "TargetItems";
                match k {
                    "RandomOptionGroup" => e.option_group = Some(v.to_string()),
                    "MinimumRefine" => e.min_refine = num(v),
                    "MaximumRefine" => e.max_refine = num(v),
                    "ResultRefine" => e.result_refine = num(v),
                    "ResultRefineMinimum" => e.result_refine_min = num(v),
                    "ResultRefineMaximum" => e.result_refine_max = num(v),
                    "CardsAllowed" => e.cards_allowed = v == "true",
                    "RequiredRandomOptions" => e.required_options = num(v),
                    _ => {}
                }
            }
            6 if in_targets && k == "Item" => e.targets.push(v.to_string()),
            _ => {}
        }
    }
    out
}

/// One pick of an item group (`item_group_db.yml`): the item, how many, its weight among the subgroup's
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupItem {
    pub aegis: String,
    pub amount: u16,
    pub rate: u32,
}

/// A subgroup: every item (`Algorithm: All`) or one of them by rate
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubGroup {
    pub all: bool,
    pub items: Vec<GroupItem>,
}

/// The subgroups of item group `name` in `text` (`  - Group: NAME`), None when it is not there
pub fn parse_group(text: &str, name: &str) -> Option<Vec<SubGroup>> {
    let head = format!("  - Group: {name}\n");
    let at = text.find(&head).or_else(|| text.find(&format!("  - Group: {name}\r\n")))?;
    let rest = &text[at + head.len()..];
    let end = rest.find("\n  - Group:").map_or(rest.len(), |e| e + 1);
    let mut out: Vec<SubGroup> = Vec::new();
    for (ind, body) in lines(&rest[..end]) {
        let Some((k, v)) = key_value(body) else { continue };
        match (ind, k) {
            (6, "SubGroup") => out.push(SubGroup { all: false, items: Vec::new() }),
            (8, "Algorithm") => {
                if let Some(s) = out.last_mut() {
                    s.all = v == "All";
                }
            }
            (12, "Item") => {
                if let Some(s) = out.last_mut() {
                    s.items.push(GroupItem { aegis: v.to_string(), amount: 1, rate: 0 });
                }
            }
            (12, "Amount") | (12, "Rate") => {
                if let Some(i) = out.last_mut().and_then(|s| s.items.last_mut()) {
                    if k == "Amount" {
                        i.amount = num(v);
                    } else {
                        i.rate = num(v);
                    }
                }
            }
            _ => {}
        }
    }
    out.retain(|s| !s.items.is_empty());
    Some(out)
}

/// One random option an upgrade may roll: the option's constant and its value's range
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionRoll {
    pub option: String,
    pub min: i32,
    pub max: i32,
}

/// A random option group (`item_randomopt_group.yml`): the options each slot may get; then up to `max_random` more
/// from `random`
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OptionGroup {
    pub slots: Vec<Vec<OptionRoll>>,
    pub max_random: u8,
    pub random: Vec<OptionRoll>,
}

pub fn parse_option_group(text: &str, name: &str) -> Option<OptionGroup> {
    let head = format!("    Group: {name}");
    let at = text.lines().position(|l| l.trim_end() == head)?;
    let mut g = OptionGroup::default();
    let mut in_random = false;
    for (ind, body) in lines(&text.lines().skip(at + 1).collect::<Vec<_>>().join("\n")) {
        if ind <= 2 {
            break;
        }
        let Some((k, v)) = key_value(body) else { continue };
        match (ind, k) {
            (4, "Slots") => in_random = false,
            (4, "Random") => in_random = true,
            (4, "MaxRandom") => g.max_random = num(v),
            (6, "Slot") => g.slots.push(Vec::new()),
            (10, "Option") if !in_random => {
                if let Some(s) = g.slots.last_mut() {
                    s.push(OptionRoll { option: v.to_string(), min: 0, max: 0 });
                }
            }
            (6, "Option") if in_random => g.random.push(OptionRoll { option: v.to_string(), min: 0, max: 0 }),
            (12, "MinValue" | "MaxValue") | (8, "MinValue" | "MaxValue") => {
                let roll = if in_random { g.random.last_mut() } else { g.slots.last_mut().and_then(|s| s.last_mut()) };
                if let Some(r) = roll {
                    if k == "MinValue" {
                        r.min = num(v);
                    } else {
                        r.max = num(v);
                    }
                }
            }
            _ => {}
        }
    }
    Some(g)
}

/// A random option's constant in a few words: `VAR_ATKPERCENT` "ATK %", `RACE_DAMAGE_UNDEAD` "Damage vs Undead"
pub fn option_label(option: &str) -> String {
    let fixed = match option {
        "VAR_MAXHPAMOUNT" => "Max HP",
        "VAR_MAXSPAMOUNT" => "Max SP",
        "VAR_MAXHPPERCENT" => "Max HP %",
        "VAR_MAXSPPERCENT" => "Max SP %",
        "VAR_STRAMOUNT" => "STR",
        "VAR_AGIAMOUNT" => "AGI",
        "VAR_VITAMOUNT" => "VIT",
        "VAR_INTAMOUNT" => "INT",
        "VAR_DEXAMOUNT" => "DEX",
        "VAR_LUKAMOUNT" => "LUK",
        "VAR_ATTPOWER" => "ATK",
        "VAR_ATKPERCENT" => "ATK %",
        "VAR_ATTMPOWER" => "MATK",
        "VAR_MAGICATKPERCENT" => "MATK %",
        "VAR_ITEMDEFPOWER" => "DEF",
        "VAR_MDEFPOWER" => "MDEF",
        "VAR_HITSUCCESSVALUE" => "HIT",
        "VAR_AVOIDSUCCESSVALUE" => "FLEE",
        "VAR_PLUSAVOIDSUCCESSVALUE" => "Perfect Dodge",
        "VAR_CRITICALSUCCESSVALUE" => "CRIT",
        "VAR_PLUSASPD" => "ASPD",
        "VAR_PLUSASPDPERCENT" => "ASPD %",
        "VAR_HPACCELERATION" => "HP recovery %",
        "VAR_SPACCELERATION" => "SP recovery %",
        "DEC_SPELL_CAST_TIME" => "Variable cast -%",
        "DEC_SPELL_DELAY_TIME" => "After-cast delay -%",
        "DEC_SP_CONSUMPTION" => "SP cost -%",
        "HEAL_VALUE" | "HEAL_MODIFY_PERCENT" => "Healing %",
        "DAMAGE_CRI_TARGET" => "Critical damage %",
        "RANGE_ATTACK_DAMAGE_TARGET" => "Ranged damage %",
        "MELEE_ATTACK_DAMAGE_TARGET" => "Melee damage %",
        "RANGE_ATTACK_DAMAGE_USER" => "Ranged resist %",
        "WEAPON_INDESTRUCTIBLE" => "Unbreakable weapon",
        "BODY_INDESTRUCTIBLE" => "Unbreakable armor",
        "DAMAGE_SIZE_PERFECT" => "No size penalty",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    let title = |s: &str| {
        let s = match s {
            "FISHS" => "Fish",
            "NOTHING" => "Neutral",
            "TELEKINESIS" => "Ghost",
            "SAINT" => "Holy",
            "DARKNESS" => "Shadow",
            "GROUND" => "Earth",
            "DEVIL" => "Demon",
            "HUMAN" => "Demi-Human",
            "MIDIUM" => "Medium",
            "ALLBUTNOTHING" => "All but Neutral",
            other => other,
        };
        let mut c = s.chars();
        c.next().map_or(String::new(), |f| f.to_string() + &c.as_str().to_lowercase())
    };
    let parts: Vec<&str> = option.split('_').collect();
    let what = |from: usize, to: usize| parts.get(from..to).map(|p| p.iter().map(|w| title(w)).collect::<Vec<_>>().join(" "));
    let n = parts.len();
    let label = match parts.as_slice() {
        ["RACE", "DAMAGE", ..] => what(2, n).map(|w| format!("Damage vs {w} %")),
        ["RACE", "MDAMAGE", ..] => what(2, n).map(|w| format!("Magic vs {w} %")),
        ["RACE", "TOLERACE", ..] => what(2, n).map(|w| format!("{w} resist %")),
        ["RACE", "CRI", "PERCENT", ..] => what(3, n).map(|w| format!("CRIT vs {w}")),
        ["RACE", "IGNORE", "DEF", "PERCENT", ..] => what(4, n).map(|w| format!("Ignore {w} DEF %")),
        ["RACE", "IGNORE", "MDEF", "PERCENT", ..] => what(4, n).map(|w| format!("Ignore {w} MDEF %")),
        ["DAMAGE", "PROPERTY", .., "TARGET"] => what(2, n - 1).map(|w| format!("Damage vs {w} %")),
        ["MDAMAGE", "PROPERTY", .., "TARGET"] => what(2, n - 1).map(|w| format!("Magic vs {w} %")),
        ["DAMAGE", "PROPERTY", .., "USER"] => what(2, n - 1).map(|w| format!("{w} attack resist %")),
        ["MDAMAGE", "PROPERTY", .., "USER"] => what(2, n - 1).map(|w| format!("{w} magic resist %")),
        ["DAMAGE", "SIZE", .., "TARGET"] => what(2, n - 1).map(|w| format!("Damage vs {w} %")),
        ["MDAMAGE", "SIZE", .., "TARGET"] => what(2, n - 1).map(|w| format!("Magic vs {w} %")),
        ["DAMAGE", "SIZE", .., "USER"] | ["MDAMAGE", "SIZE", .., "USER"] => what(2, n - 1).map(|w| format!("{w} resist %")),
        ["ATTR", "TOLERACE", ..] => what(2, n).map(|w| format!("{w} resist %")),
        ["WEAPON", "ATTR", ..] => what(2, n).map(|w| format!("{w} weapon")),
        ["BODY", "ATTR", ..] => what(2, n).map(|w| format!("{w} armor")),
        ["CLASS", "DAMAGE", c, "TARGET"] => Some(format!("Damage vs {} %", title(c))),
        ["CLASS", "DAMAGE", c, "USER"] => Some(format!("{} resist %", title(c))),
        ["CLASS", "MDAMAGE", c] => Some(format!("Magic vs {} %", title(c))),
        ["CLASS", "IGNORE", "DEF", "PERCENT", c] => Some(format!("Ignore {} DEF %", title(c))),
        ["CLASS", "IGNORE", "MDEF", "PERCENT", c] => Some(format!("Ignore {} MDEF %", title(c))),
        ["ADDSKILLMDAMAGE", ..] => what(1, n).map(|w| format!("{w} magic %")),
        _ => None,
    };
    label.unwrap_or_else(|| parts.iter().map(|w| title(w)).collect::<Vec<_>>().join(" "))
}

/// The two tables, read once
#[derive(Default)]
pub struct LaphineDb {
    synthesis: HashMap<String, Synthesis>,
    upgrade: HashMap<String, Upgrade>,
}

static DB: OnceLock<LaphineDb> = OnceLock::new();

impl LaphineDb {
    /// The tables from the server's `db` folder (`re/`, then `import/` over it); empty without one
    pub fn get() -> &'static LaphineDb {
        DB.get_or_init(|| crate::item_db::db_dir().map(|d| Self::load(&d)).unwrap_or_default())
    }

    pub fn load(dir: &Path) -> LaphineDb {
        let mut db = LaphineDb::default();
        for sub in ["re", "import"] {
            if let Ok(text) = std::fs::read_to_string(dir.join(sub).join("laphine_synthesis.yml")) {
                db.synthesis.extend(parse_synthesis(&text).into_iter().map(|e| (e.aegis.to_lowercase(), e)));
            }
            if let Ok(text) = std::fs::read_to_string(dir.join(sub).join("laphine_upgrade.yml")) {
                db.upgrade.extend(parse_upgrade(&text).into_iter().map(|e| (e.aegis.to_lowercase(), e)));
            }
        }
        db
    }

    pub fn from_text(synthesis: &str, upgrade: &str) -> LaphineDb {
        LaphineDb {
            synthesis: parse_synthesis(synthesis).into_iter().map(|e| (e.aegis.to_lowercase(), e)).collect(),
            upgrade: parse_upgrade(upgrade).into_iter().map(|e| (e.aegis.to_lowercase(), e)).collect(),
        }
    }

    pub fn synthesis(&self, aegis: &str) -> Option<&Synthesis> {
        self.synthesis.get(&aegis.to_lowercase())
    }

    pub fn upgrade(&self, aegis: &str) -> Option<&Upgrade> {
        self.upgrade.get(&aegis.to_lowercase())
    }
}

/// AegisName (any case) to item id, over the item db
pub struct AegisIds(HashMap<String, u32>);

impl AegisIds {
    pub fn new(db: &ItemDb) -> Self {
        Self(db.all().map(|e| (e.aegis.to_lowercase(), e.id)).collect())
    }

    pub fn id(&self, aegis: &str) -> Option<u32> {
        self.0.get(&aegis.to_lowercase()).copied()
    }
}

/// The item group `name` from the server's db (`import/` first), resolved: (subgroups of (item id, amount, rate))
pub fn reward_group(name: &str) -> Vec<SubGroup> {
    let Some(dir) = crate::item_db::db_dir() else { return Vec::new() };
    ["import", "re"]
        .iter()
        .filter_map(|sub| std::fs::read_to_string(dir.join(sub).join("item_group_db.yml")).ok())
        .find_map(|text| parse_group(&text, name))
        .unwrap_or_default()
}

/// The random option group `name` from the server's db (`import/` first)
pub fn option_group(name: &str) -> Option<OptionGroup> {
    let dir = crate::item_db::db_dir()?;
    ["import", "re"]
        .iter()
        .filter_map(|sub| std::fs::read_to_string(dir.join(sub).join("item_randomopt_group.yml")).ok())
        .find_map(|text| parse_option_group(&text, name))
}

// ---- a synthesis, resolved against the bag ----

/// A requirement with its item id
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Need {
    pub item_id: u32,
    pub amount: u16,
}

/// Why a bag stack can't go in
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// Fewer than the requirement's amount in the stack (or none in the bag)
    Short,
    Equipped,
    /// Its refine outside the recipe's range
    Refine,
}

/// One row of a synthesis: a requirement and the bag stack that would meet it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SynthRow {
    /// The requirement's place in the recipe
    pub need: usize,
    pub item_id: u32,
    pub amount: u16,
    /// The bag stack (its index), None when the bag has none
    pub index: Option<u16>,
    /// What the stack holds (0 without one)
    pub have: i32,
    pub refine: u8,
    pub unfit: Option<Unfit>,
}

/// The rows of a synthesis over `bag`: every stack that meets a requirement; for a requirement none meets, its best
/// stack (the largest) or a row with none, so the window can say what is short
pub fn synthesis_rows(needs: &[Need], min_refine: u8, max_refine: u8, bag: &[Item]) -> Vec<SynthRow> {
    let mut rows = Vec::new();
    for (k, need) in needs.iter().enumerate() {
        let stacks: Vec<SynthRow> = bag
            .iter()
            .filter(|i| i.item_id == need.item_id && i.count > 0)
            .map(|i| {
                let unfit = if i.wear_state != 0 {
                    Some(Unfit::Equipped)
                } else if i.refining_level < min_refine || i.refining_level > max_refine {
                    Some(Unfit::Refine)
                } else if i32::from(i.count) < i32::from(need.amount) {
                    Some(Unfit::Short)
                } else {
                    None
                };
                SynthRow {
                    need: k,
                    item_id: need.item_id,
                    amount: need.amount,
                    index: Some(i.index),
                    have: i32::from(i.count),
                    refine: i.refining_level,
                    unfit,
                }
            })
            .collect();
        if stacks.iter().any(|r| r.unfit.is_none()) {
            rows.extend(stacks.into_iter().filter(|r| r.unfit.is_none()));
        } else if let Some(best) = stacks.into_iter().max_by_key(|r| (r.unfit == Some(Unfit::Short), r.have)) {
            rows.push(best);
        } else {
            rows.push(SynthRow {
                need: k,
                item_id: need.item_id,
                amount: need.amount,
                index: None,
                have: 0,
                refine: 0,
                unfit: Some(Unfit::Short),
            });
        }
    }
    rows
}

/// The rows picked at the start: one fit stack per requirement in the recipe's order, then more fit stacks, up to
/// `required` (row indices)
pub fn auto_pick(rows: &[SynthRow], required: usize) -> Vec<usize> {
    let mut picks: Vec<usize> = Vec::new();
    let mut needs_met: Vec<usize> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if r.unfit.is_none() && !needs_met.contains(&r.need) && picks.len() < required {
            picks.push(i);
            needs_met.push(r.need);
        }
    }
    for (i, r) in rows.iter().enumerate() {
        if r.unfit.is_none() && !picks.contains(&i) && picks.len() < required {
            picks.push(i);
        }
    }
    picks.sort_unstable();
    picks
}

/// A tap on row `row`: off when picked; else on, the oldest pick giving way when `required` are picked. Unfit rows
/// take no pick
pub fn toggle_pick(picks: &mut Vec<usize>, rows: &[SynthRow], row: usize, required: usize) {
    if let Some(at) = picks.iter().position(|&p| p == row) {
        picks.remove(at);
        return;
    }
    if rows.get(row).is_none_or(|r| r.unfit.is_some() || r.index.is_none()) || required == 0 {
        return;
    }
    if picks.len() >= required {
        picks.remove(0);
    }
    picks.push(row);
}

/// What CZ_REQ_RANDOM_COMBINE_ITEM sends for `picks`: (bag index, amount), distinct stacks; None unless exactly
/// `required` fit ones
pub fn submission(rows: &[SynthRow], picks: &[usize], required: usize) -> Option<Vec<(u16, u16)>> {
    let mut out: Vec<(u16, u16)> = Vec::new();
    for &p in picks {
        let r = rows.get(p)?;
        let index = r.index?;
        if r.unfit.is_some() || out.iter().any(|(i, _)| *i == index) {
            return None;
        }
        out.push((index, r.amount));
    }
    (out.len() == required && required > 0).then_some(out)
}

// ---- an upgrade, resolved against the bag ----

/// Why a target in the bag can't be upgraded (rAthena's checks, in its order)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    Unidentified,
    Equipped,
    RefineLow(u8),
    RefineHigh(u8),
    Cards,
    Options(u8),
}

impl Blocked {
    pub fn words(self) -> String {
        match self {
            Blocked::Unidentified => "Not appraised".into(),
            Blocked::Equipped => "Equipped".into(),
            Blocked::RefineLow(n) => format!("Needs +{n} or more"),
            Blocked::RefineHigh(n) => format!("Needs +{n} or less"),
            Blocked::Cards => "Has cards".into(),
            Blocked::Options(n) => format!("Needs {n} random options"),
        }
    }
}

/// Whether `item` can go into upgrade `u` (its id already one of the targets)
pub fn upgrade_block(u: &Upgrade, item: &Item) -> Option<Blocked> {
    if !item.is_identified {
        return Some(Blocked::Unidentified);
    }
    if item.wear_state != 0 {
        return Some(Blocked::Equipped);
    }
    if item.refining_level < u.min_refine {
        return Some(Blocked::RefineLow(u.min_refine));
    }
    if item.refining_level > u.max_refine {
        return Some(Blocked::RefineHigh(u.max_refine));
    }
    if !u.cards_allowed && item.slot.iter().any(|&c| c != 0) {
        return Some(Blocked::Cards);
    }
    if u.required_options > 0 {
        let have = item.options.iter().rposition(|o| o.id != 0).map_or(0, |i| i + 1);
        if have < usize::from(u.required_options) {
            return Some(Blocked::Options(u.required_options));
        }
    }
    None
}

/// What an upgrade does to the refine (rAthena's order)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefineOutcome {
    Kept,
    /// Exactly this (never lower than now)
    Becomes(u8),
    /// A roll in this range (inclusive)
    Between(u8, u8),
}

pub fn refine_outcome(u: &Upgrade, now: u8) -> RefineOutcome {
    if u.result_refine > 0 {
        RefineOutcome::Becomes(now.max(u.result_refine))
    } else if u.result_refine_max > 0 {
        let lo = if u.result_refine_min > 0 { u.result_refine_min } else { now };
        if lo >= u.result_refine_max { RefineOutcome::Becomes(lo.min(u.result_refine_max)) } else { RefineOutcome::Between(lo, u.result_refine_max) }
    } else if u.result_refine_min > 0 {
        RefineOutcome::Between(u.result_refine_min, MAX_REFINE)
    } else {
        RefineOutcome::Kept
    }
}

impl RefineOutcome {
    /// "Refine: +4 → +7", "+4 → +4 to +9", "+4 kept"
    pub fn words(self, now: u8) -> String {
        match self {
            RefineOutcome::Kept => format!("+{now} kept"),
            RefineOutcome::Becomes(n) if n == now => format!("+{now} kept"),
            RefineOutcome::Becomes(n) => format!("+{now} → +{n}"),
            RefineOutcome::Between(lo, hi) => format!("+{now} → +{lo} to +{hi}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::ItemOption;

    const SYNTH: &str = "Header:\n  Type: LAPHINE_SYNTHESIS_DB\n  Version: 1\n\nBody:\n  - Item: Shadow_Mix_Recipe\n    RewardGroup: SHADOW_EXCHANGE_BOX\n    RequiredRequirementsCount: 3\n    Requirements:\n      - Item: S_Physical_Earring\n      - Item: S_Magical_Earring\n  - Item: Bs_Item_M_S_42\n    RewardGroup: BS_ITEM_M_S_42\n    RequiredRequirementsCount: 2\n    Requirements:\n      - Item: Zelunium\n        Amount: 10\n      - Item: Shine_Spear_Blade\n        Amount: 50\n  - Item: Refined_Box\n    RewardGroup: X\n    MinimumRefine: 7\n    MaximumRefine: 9\n    Requirements:\n      - Item: Sword\n";

    const UPG: &str = "Body:\n  - Item: Ein_Ddbox\n    RandomOptionGroup: EIN_DDBOX\n    TargetItems:\n      - Item: Ein_BHSWORD\n      - Item: Ein_1HDAGGER\n  - Item: Metal_Rifine_Ticket\n    ResultRefine: 7\n    CardsAllowed: true\n    TargetItems:\n      - Item: Metal_Dagger\n  - Item: Roll_Box\n    ResultRefineMinimum: 4\n    ResultRefineMaximum: 9\n    MinimumRefine: 2\n    MaximumRefine: 9\n    RequiredRandomOptions: 2\n    TargetItems:\n      - Item: Knife\n";

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: models::enums::item::ItemType::Etc,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: String::new(),
            resource_name: None,
        }
    }

    #[test]
    fn the_world_cup_scroll_reads_as_the_server_reads_it() {
        let db = LaphineDb::from_text(SYNTH, UPG);
        let s = db.synthesis("bs_item_m_s_42").expect("23824's recipe");
        assert_eq!(s.reward_group, "BS_ITEM_M_S_42");
        assert_eq!(s.required, 2);
        assert_eq!(
            s.requirements,
            vec![Requirement { aegis: "Zelunium".into(), amount: 10 }, Requirement { aegis: "Shine_Spear_Blade".into(), amount: 50 }]
        );
        assert_eq!((s.min_refine, s.max_refine), (0, MAX_REFINE));
        // defaults: amount 1, refine limits
        let mix = db.synthesis("Shadow_Mix_Recipe").unwrap();
        assert_eq!(mix.required, 3);
        assert!(mix.requirements.iter().all(|r| r.amount == 1));
        let r = db.synthesis("Refined_Box").unwrap();
        assert_eq!((r.required, r.min_refine, r.max_refine), (1, 7, 9));
    }

    #[test]
    fn upgrades_read_with_their_defaults() {
        let db = LaphineDb::from_text(SYNTH, UPG);
        let e = db.upgrade("Ein_Ddbox").unwrap();
        assert_eq!(e.option_group.as_deref(), Some("EIN_DDBOX"));
        assert_eq!(e.targets, vec!["Ein_BHSWORD", "Ein_1HDAGGER"]);
        assert!(!e.cards_allowed);
        assert_eq!(e.max_refine, MAX_REFINE);
        let t = db.upgrade("Metal_Rifine_Ticket").unwrap();
        assert_eq!((t.result_refine, t.cards_allowed, t.option_group.clone()), (7, true, None));
        let r = db.upgrade("Roll_Box").unwrap();
        assert_eq!((r.result_refine_min, r.result_refine_max, r.min_refine, r.max_refine, r.required_options), (4, 9, 2, 9, 2));
    }

    #[test]
    fn the_world_cup_hat_group_and_a_random_group() {
        let text = "Body:\n  - Group: BS_ITEM_M_S_41\n    SubGroups:\n      - SubGroup: 0\n        Algorithm: All\n        List:\n          - Index: 0\n            Item: Other\n  - Group: BS_ITEM_M_S_42\n    SubGroups:\n      - SubGroup: 0\n        Algorithm: All\n        List:\n          - Index: 0\n            Item: Glory_FB_Hat\n  - Group: BOX\n    SubGroups:\n      - SubGroup: 1\n        List:\n          - Index: 0\n            Item: Apple\n            Rate: 3\n            Amount: 5\n          - Index: 1\n            Item: Banana\n            Rate: 1\n";
        assert_eq!(
            parse_group(text, "BS_ITEM_M_S_42"),
            Some(vec![SubGroup { all: true, items: vec![GroupItem { aegis: "Glory_FB_Hat".into(), amount: 1, rate: 0 }] }])
        );
        let b = parse_group(text, "BOX").unwrap();
        assert!(!b[0].all);
        assert_eq!(b[0].items[0], GroupItem { aegis: "Apple".into(), amount: 5, rate: 3 });
        assert_eq!(b[0].items[1].rate, 1);
        assert_eq!(parse_group(text, "BS_ITEM_M_S_4"), None);
    }

    #[test]
    fn an_option_group_slot_by_slot_then_the_random_ones() {
        let text = "Body:\n  - Id: 1\n    Group: EIN_DDBOX\n    Slots:\n      - Slot: 1\n        Options:\n          - Option: VAR_ATTPOWER\n            MinValue: 5\n            MaxValue: 45\n            Chance: 5000\n          - Option: VAR_ATKPERCENT\n            MinValue: 1\n            MaxValue: 10\n      - Slot: 2\n        Options:\n          - Option: VAR_PLUSASPD\n            MinValue: 1\n            MaxValue: 2\n    MaxRandom: 1\n    Random:\n      - Option: VAR_MAXHPAMOUNT\n        MinValue: 50\n        MaxValue: 100\n  - Id: 2\n    Group: OTHER\n    Slots:\n      - Slot: 1\n        Options:\n          - Option: VAR_STRAMOUNT\n";
        let g = parse_option_group(text, "EIN_DDBOX").unwrap();
        assert_eq!(g.slots.len(), 2);
        assert_eq!(g.slots[0], vec![OptionRoll { option: "VAR_ATTPOWER".into(), min: 5, max: 45 }, OptionRoll { option: "VAR_ATKPERCENT".into(), min: 1, max: 10 }]);
        assert_eq!(g.slots[1][0].max, 2);
        assert_eq!(g.max_random, 1);
        assert_eq!(g.random, vec![OptionRoll { option: "VAR_MAXHPAMOUNT".into(), min: 50, max: 100 }]);
        assert_eq!(parse_option_group(text, "OTHER").unwrap().slots, vec![vec![OptionRoll { option: "VAR_STRAMOUNT".into(), min: 0, max: 0 }]]);
    }

    #[test]
    fn option_labels_are_short_words() {
        assert_eq!(option_label("VAR_ATKPERCENT"), "ATK %");
        assert_eq!(option_label("RACE_DAMAGE_UNDEAD"), "Damage vs Undead %");
        assert_eq!(option_label("DAMAGE_PROPERTY_SAINT_TARGET"), "Damage vs Holy %");
        assert_eq!(option_label("ATTR_TOLERACE_FIRE"), "Fire resist %");
        assert_eq!(option_label("DAMAGE_SIZE_MIDIUM_TARGET"), "Damage vs Medium %");
        assert_eq!(option_label("CLASS_DAMAGE_BOSS_TARGET"), "Damage vs Boss %");
        assert_eq!(option_label("SOMETHING_NEW"), "Something New");
    }

    /// The World Cup scroll: 10 Zelunium (25731), 50 Shining Spear Blade (7109)
    fn world_cup() -> Vec<Need> {
        vec![Need { item_id: 25731, amount: 10 }, Need { item_id: 7109, amount: 50 }]
    }

    #[test]
    fn the_world_cup_scroll_picks_both_stacks_when_the_bag_has_them() {
        let bag = vec![item(2, 23824, 1), item(3, 25731, 12), item(4, 7109, 50), item(5, 501, 3)];
        let rows = synthesis_rows(&world_cup(), 0, MAX_REFINE, &bag);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.unfit.is_none()));
        let picks = auto_pick(&rows, 2);
        assert_eq!(submission(&rows, &picks, 2), Some(vec![(3, 10), (4, 50)]));
    }

    #[test]
    fn short_stacks_say_so_and_cant_be_sent() {
        let bag = vec![item(3, 25731, 12), item(4, 7109, 49)];
        let rows = synthesis_rows(&world_cup(), 0, MAX_REFINE, &bag);
        assert_eq!(rows[1].unfit, Some(Unfit::Short));
        assert_eq!(rows[1].have, 49);
        let picks = auto_pick(&rows, 2);
        assert_eq!(picks, vec![0]);
        assert_eq!(submission(&rows, &picks, 2), None);
        // none at all in the bag
        let rows = synthesis_rows(&world_cup(), 0, MAX_REFINE, &[]);
        assert_eq!(rows.iter().map(|r| (r.index, r.have)).collect::<Vec<_>>(), vec![(None, 0), (None, 0)]);
    }

    #[test]
    fn worn_or_refined_out_of_range_gear_is_not_offered() {
        let needs = vec![Need { item_id: 1101, amount: 1 }];
        let mut worn = item(3, 1101, 1);
        worn.wear_state = 2;
        let mut low = item(4, 1101, 1);
        low.refining_level = 5;
        let mut ok = item(5, 1101, 1);
        ok.refining_level = 7;
        let rows = synthesis_rows(&needs, 7, 9, &[worn.clone(), low.clone()]);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].unfit.is_some());
        let rows = synthesis_rows(&needs, 7, 9, &[worn, low, ok]);
        assert_eq!(rows.iter().map(|r| (r.index, r.unfit)).collect::<Vec<_>>(), vec![(Some(5), None)]);
    }

    #[test]
    fn pick_three_of_many_and_taps_swap_the_oldest() {
        // Shadow mix: 3 of any shadow pieces, the same id twice from two stacks allowed
        let needs = vec![Need { item_id: 24001, amount: 1 }, Need { item_id: 24002, amount: 1 }];
        let bag = vec![item(2, 24001, 1), item(3, 24001, 1), item(4, 24002, 1), item(5, 24001, 1)];
        let rows = synthesis_rows(&needs, 0, MAX_REFINE, &bag);
        assert_eq!(rows.len(), 4);
        let mut picks = auto_pick(&rows, 3);
        // one of each requirement first, then the next stack
        assert_eq!(picks.iter().map(|&p| rows[p].index.unwrap()).collect::<Vec<_>>(), vec![2, 3, 4]);
        toggle_pick(&mut picks, &rows, 1, 3); // off
        assert_eq!(picks, vec![0, 3]);
        toggle_pick(&mut picks, &rows, 2, 3); // on
        toggle_pick(&mut picks, &rows, 1, 3); // on, full: the oldest gives way
        assert_eq!(picks, vec![3, 2, 1]);
        assert_eq!(submission(&rows, &picks, 3).map(|s| s.len()), Some(3));
        assert_eq!(submission(&rows, &picks[..2], 3), None);
    }

    #[test]
    fn upgrade_targets_follow_the_servers_checks() {
        let db = LaphineDb::from_text(SYNTH, UPG);
        let ein = db.upgrade("Ein_Ddbox").unwrap();
        let mut dagger = item(5, 28771, 1);
        assert_eq!(upgrade_block(ein, &dagger), None);
        dagger.slot[0] = 4001;
        assert_eq!(upgrade_block(ein, &dagger), Some(Blocked::Cards));
        let ticket = db.upgrade("Metal_Rifine_Ticket").unwrap();
        assert_eq!(upgrade_block(ticket, &dagger), None);
        dagger.wear_state = 2;
        assert_eq!(upgrade_block(ticket, &dagger), Some(Blocked::Equipped));
        let roll = db.upgrade("Roll_Box").unwrap();
        let mut knife = item(6, 1201, 1);
        assert_eq!(upgrade_block(roll, &knife), Some(Blocked::RefineLow(2)));
        knife.refining_level = 3;
        assert_eq!(upgrade_block(roll, &knife), Some(Blocked::Options(2)));
        knife.options[1] = ItemOption { id: 1, value: 5, param: 0 };
        assert_eq!(upgrade_block(roll, &knife), None);
        knife.is_identified = false;
        assert_eq!(upgrade_block(roll, &knife), Some(Blocked::Unidentified));
    }

    #[test]
    fn refine_outcomes_as_rathena_rolls_them() {
        let db = LaphineDb::from_text(SYNTH, UPG);
        let ticket = db.upgrade("Metal_Rifine_Ticket").unwrap();
        assert_eq!(refine_outcome(ticket, 0), RefineOutcome::Becomes(7));
        assert_eq!(refine_outcome(ticket, 9), RefineOutcome::Becomes(9));
        assert_eq!(refine_outcome(ticket, 0).words(0), "+0 → +7");
        assert_eq!(refine_outcome(ticket, 9).words(9), "+9 kept");
        let roll = db.upgrade("Roll_Box").unwrap();
        assert_eq!(refine_outcome(roll, 3), RefineOutcome::Between(4, 9));
        let ein = db.upgrade("Ein_Ddbox").unwrap();
        assert_eq!(refine_outcome(ein, 5), RefineOutcome::Kept);
        let up_only = Upgrade { result_refine_max: 9, ..Default::default() };
        assert_eq!(refine_outcome(&up_only, 6), RefineOutcome::Between(6, 9));
        let min_only = Upgrade { result_refine_min: 5, ..Default::default() };
        assert_eq!(refine_outcome(&min_only, 0), RefineOutcome::Between(5, MAX_REFINE));
    }

    /// The bundled server db, when the checkout has it: the World Cup scroll and the two upgrade boxes the sims use
    #[test]
    fn the_shipped_db_has_the_sims_boxes() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = [here.join("../../../server/db"), here.join("../../../../../upstream/server/db")].into_iter().find(|d| d.exists());
        let Some(dir) = dir else { return };
        if !dir.join("re/laphine_synthesis.yml").exists() {
            return;
        }
        let db = LaphineDb::load(&dir);
        let s = db.synthesis("Bs_Item_M_S_42").unwrap();
        assert_eq!(s.requirements.len(), 2);
        assert!(db.upgrade("Metal_Rifine_Ticket").unwrap().targets.iter().any(|t| t == "Metal_Dagger"));
        let groups = std::fs::read_to_string(dir.join("re/item_group_db.yml")).unwrap();
        assert_eq!(parse_group(&groups, "BS_ITEM_M_S_42").unwrap()[0].items[0].aegis, "Glory_FB_Hat");
        let opts = std::fs::read_to_string(dir.join("re/item_randomopt_group.yml")).unwrap();
        assert!(!parse_option_group(&opts, "EIN_DDBOX").unwrap().slots.is_empty());
    }
}
