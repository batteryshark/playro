//! d26 (TODO 14): the gear comparison as Diablo 3 draws it: the item's card beside the card of what is worn in
//! the slot it would take (both accessories for an accessory), its numbers with green ▲ / red ▼ against what it
//! replaces, a red "Can't equip" with the reason, and under the cards "Your character": the totals before → after
//! as the embedded map server works them out (nostalre_game::compare).
//!
//! Drawn by the item's information sheet (touch: beside the item's own information; game/item_info_window.rs)
//! and by the glass menu's Items screen while its compare view is on (controller: R3; menu/items.rs).
use crate::glass;
use nostalre_game::character::Character;
use nostalre_game::compare::{self, CardStats, CompareResult, CompareSpec, StatusTotals};
use nostalre_game::data_table::DataTable;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::item::Item;
use nostalre_game::item_bonus::Stat;
use nostalre_game::item_db::{Gender, ItemDb, eqp};
use nostalre_ui::draw::{TextureRef, strip_color_codes};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;
use std::collections::HashSet;
use std::sync::Mutex;

pub const BAD: [f32; 4] = glass::rgba(206, 52, 52, 1.0);
const GAP: f32 = 12.0;
const PAD: f32 = 12.0;

/// The icons the cards drew that the client has not loaded yet (`take_wanted_textures`)
static WANTED: Mutex<(Vec<String>, Option<HashSet<String>>)> = Mutex::new((Vec::new(), None));

pub(crate) fn want(path: &str) {
    if let Ok(mut w) = WANTED.lock() {
        let asked = w.1.get_or_insert_with(HashSet::new);
        if asked.insert(path.to_string()) {
            w.0.push(path.to_string());
        }
    }
}

/// The icons to load (the client asks each frame)
pub fn take_wanted_textures() -> Vec<String> {
    WANTED.lock().map(|mut w| std::mem::take(&mut w.0)).unwrap_or_default()
}

/// Whether `item` can be compared: equipment not worn now, that the server's database (or the item) places
pub fn applies(item: &Item) -> bool {
    if !item.is_equipment() || !item.is_identified || item.is_ammunition() || item.is_equipped() {
        return false;
    }
    let loc = if item.location != 0 {
        item.location
    } else {
        ItemDb::get().and_then(|db| db.item(item.item_id)).map_or(0, |e| e.locations)
    };
    loc != 0
}

/// Whether the item is the bag's own (an item info sheet opened from storage, a shop... is not)
pub fn in_bag(c: &Character, item: &Item) -> bool {
    c.inventory
        .get_item(item.index)
        .is_some_and(|i| i.item_id == item.item_id && i.refining_level == item.refining_level && i.slot == item.slot)
}

fn name_of(c: &Character, data: &DataTable, item: &Item) -> String {
    strip_color_codes(&format_equipment_display_name(
        item,
        data.item_slot_count.as_ref(),
        data.card_name.as_ref(),
        &c.char_names,
    ))
}

/// The arrow of a difference: ▲ green when better, ▼ red when worse (`lower_better` flips the colours)
fn delta_arrow(ui: &mut UiFrame, x: f32, cy: f32, size: f32, d: i32, lower_better: bool) {
    let better = (d > 0) != lower_better;
    let color = if better { glass::GOOD } else { BAD };
    let h = size * 0.55;
    if d > 0 {
        glass::push(ui, glass::triangle([x + size / 2.0, cy - h / 2.0], [x + size, cy + h / 2.0], [x, cy + h / 2.0], color));
    } else {
        glass::push(ui, glass::triangle([x, cy - h / 2.0], [x + size, cy - h / 2.0], [x + size / 2.0, cy + h / 2.0], color));
    }
}

/// "▲ 24" right-aligned at `right`
fn delta(ui: &mut UiFrame, right: f32, top: f32, d: i32, lower_better: bool, s: f32) {
    if d == 0 {
        return;
    }
    let better = (d > 0) != lower_better;
    let color = if better { glass::GOOD } else { BAD };
    let text = d.abs().to_string();
    let w = glass::measure_bold(ui, &text, s);
    glass::text_bold(ui, right - w, glass::baseline(ui, top, s), &text, color, s);
    let size = (glass::line(ui, s) * 0.55).floor();
    delta_arrow(ui, right - w - size - 4.0, top + glass::line(ui, s) / 2.0, size, d, lower_better);
}

fn fmt_value(stat: Stat, v: i32) -> String {
    let pct = stat.label().ends_with('%');
    let sign = if v > 0 && !matches!(stat, Stat::Atk | Stat::Matk | Stat::Def | Stat::Mdef) { "+" } else { "" };
    if pct { format!("{sign}{v}%") } else { format!("{sign}{v}") }
}

fn short_label(stat: Stat) -> &'static str {
    stat.label().trim_end_matches(" %")
}

/// The reason the character cannot wear it, from the server's answer, else from what the client knows
fn cant_equip(c: &Character, card: &CardStats, res: Option<&CompareResult>) -> Option<String> {
    let mut parts = Vec::new();
    let level_short = (card.req_level > 0 && c.base_level < card.req_level)
        || (card.req_level_max > 0 && c.base_level > card.req_level_max);
    match res {
        Some(r) if r.status == 0 && !r.equip_ok => {
            if r.why & compare::why::LEVEL != 0 {
                if card.req_level_max > 0 && c.base_level > card.req_level_max {
                    parts.push(format!("level {} at most", card.req_level_max));
                } else {
                    parts.push(format!("needs level {}", card.req_level));
                }
            }
            if r.why & compare::why::GENDER != 0 {
                parts.push(match card.gender {
                    Some(Gender::Female) => "women only".to_string(),
                    Some(Gender::Male) => "men only".to_string(),
                    None => "wrong gender".to_string(),
                });
            }
            if r.why & compare::why::JOB != 0 {
                parts.push("not for your job".to_string());
            }
            if r.why & compare::why::OTHER != 0 {
                parts.push("not allowed here".to_string());
            }
        }
        Some(_) => {}
        None if level_short => parts.push(format!("needs level {}", card.req_level)),
        None => {}
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// One card's lines (label, value, delta) and its notes
struct CardText {
    title: String,
    sub: String,
    icon: Option<String>,
    rows: Vec<(String, String, i32, bool)>,
    notes: Vec<(String, [f32; 4])>,
    banner: Option<String>,
    empty: bool,
}

/// st: what wearing `item` in place of `replaced` does to the sets: "Morrigane set 1/4 → 2/4", "Completes Morrigane
/// set", "Breaks Morrigane set" (a replaced piece's complete set)
pub fn set_notes(c: &Character, data: &DataTable, item: &Item, replaced: &[Item]) -> Vec<(String, [f32; 4])> {
    use nostalre_game::item_sets::worn_ids;
    let before = worn_ids(c.inventory.all_items());
    let gone: Vec<&Item> = replaced.iter().collect();
    let mut on = item.clone();
    if on.wear_state == 0 {
        on.wear_state = 1;
    }
    let after = worn_ids(
        c.inventory.all_items().iter().filter(|i| !gone.iter().any(|g| g.index == i.index) && i.index != item.index).chain(std::iter::once(&on)),
    );
    let mut notes = Vec::new();
    for (was, now) in crate::item_sets::sets(data, item.item_id, &before).iter().zip(crate::item_sets::sets(data, item.item_id, &after).iter()) {
        let name = if was.name.is_empty() { "the set".to_string() } else { format!("{} set", was.name) };
        if now.complete() && !was.complete() {
            notes.push((format!("Completes {name} ({}/{})", now.worn(), now.pieces.len()), glass::GOOD));
        } else if now.worn() != was.worn() {
            notes.push((format!("{}: {}/{n} → {}/{n}", name, was.worn(), now.worn(), n = now.pieces.len()), glass::INK_SOFT));
        }
    }
    for r in replaced {
        for (was, now) in crate::item_sets::sets(data, r.item_id, &before).iter().zip(crate::item_sets::sets(data, r.item_id, &after).iter()) {
            if was.complete() && !now.complete() {
                let name = if was.name.is_empty() { "a set".to_string() } else { format!("{} set", was.name) };
                notes.push((format!("Breaks {name} ({}/{n} → {}/{n})", was.worn(), now.worn(), n = was.pieces.len()), BAD));
            }
        }
    }
    notes
}

fn card_notes(card: &CardStats, data: &DataTable, item: &Item) -> Vec<(String, [f32; 4])> {
    let mut notes = Vec::new();
    if card.unknown {
        notes.push(("No server data for this item".to_string(), glass::INK_FAINT));
        return notes;
    }
    let mut bits = Vec::new();
    if card.slots > 0 {
        bits.push(format!("{} slot{}", card.slots, if card.slots == 1 { "" } else { "s" }));
    }
    bits.push(format!("Weight {}", (card.weight as f32 / 10.0)));
    if card.req_level > 1 {
        bits.push(format!("Lv {}", card.req_level));
    }
    notes.push((bits.join(" · "), glass::INK_SOFT));
    if card.refine > 0 {
        let what = if card.refine_bonus > 0 {
            format!("Refined +{} (+{} {})", card.refine, card.refine_bonus, if item.is_weapon() { "ATK" } else { "DEF" })
        } else {
            format!("Refined +{}", card.refine)
        };
        notes.push((what, glass::INK_SOFT));
    }
    let cards: Vec<String> = if item.producer_char_id().is_none() {
        item.slot
            .iter()
            .filter(|&&s| s != 0 && s != 0xffff)
            .map(|&s| data.item_name.as_ref().map_or(s.to_string(), |t| t.get_name_or_id(s)))
            .collect()
    } else {
        Vec::new()
    };
    if !cards.is_empty() {
        notes.push((cards.join(", "), glass::INK_SOFT));
    }
    if card.bonuses.special {
        // dx: what the numbers above do not show, in words (was "+ special effect (see its description)")
        let lines = special_lines(data, item);
        let amber = glass::rgba(150, 96, 20, 1.0);
        for l in lines.iter().take(SPECIAL_SHOWN) {
            notes.push((format!("+ {l}"), amber));
        }
        if lines.len() > SPECIAL_SHOWN {
            notes.push((format!("+ {} more (in its description)", lines.len() - SPECIAL_SHOWN), amber));
        }
    }
    notes
}

/// How many effect lines a comparison card lists before "+ N more"
const SPECIAL_SHOWN: usize = 3;

/// dx: the item's and its cards' effects the card's numbers do not show (conditions, chances, damage against...)
pub fn special_lines(data: &DataTable, item: &Item) -> Vec<String> {
    let Some(db) = ItemDb::get() else { return Vec::new() };
    let names = crate::item_text::GameNames(data);
    let mut out: Vec<String> = Vec::new();
    let mut scripts: Vec<&str> = db.item(item.item_id).map(|e| e.script.as_str()).into_iter().collect();
    if item.producer_char_id().is_none() {
        for &c in item.slot.iter() {
            if c != 0 && c != 0xffff
                && let Some(ce) = db.item(c)
            {
                scripts.push(ce.script.as_str());
            }
        }
    }
    for s in scripts {
        for l in nostalre_game::bonus_text::special_lines(s, &names) {
            if !out.contains(&l) {
                out.push(l);
            }
        }
    }
    out
}

fn slot_name(pos: u32) -> &'static str {
    eqp::label(pos)
}

/// The comparison in `area`: the cards side by side over "Your character". `with_item` draws the item's own card
/// (off when the item's information is drawn beside it). Returns false when there is nothing to compare.
#[allow(clippy::too_many_arguments)]
pub fn draw(ui: &mut UiFrame, c: &mut Character, data: &DataTable, item: &Item, in_bag: bool, area: Rect, with_item: bool) -> bool {
    if !applies(item) {
        return false;
    }
    let db = ItemDb::get();
    let new = CardStats::of(db, item);
    if new.locations == 0 {
        return false;
    }
    let fp = compare::fingerprint(c);
    // the server's answers: one, or one per hand for an accessory
    let acc = new.locations == eqp::ACC;
    let specs: Vec<(u32, CompareSpec)> = if acc {
        vec![(eqp::ACC_L, CompareSpec::of(item, in_bag, eqp::ACC_L)), (eqp::ACC_R, CompareSpec::of(item, in_bag, eqp::ACC_R))]
    } else {
        vec![(0, CompareSpec::of(item, in_bag, 0))]
    };
    let results: Vec<(u32, Option<CompareResult>)> = specs.iter().map(|(p, s)| (*p, c.compare.want(*s, fp))).collect();

    let shown: Vec<(u32, Option<Item>)> =
        compare::shown_equipped(c, new.locations).into_iter().map(|(p, i)| (p, i.cloned())).collect();
    let replaced: Vec<Item> = compare::replaced(c, new.locations, None).into_iter().cloned().collect();
    let replaced_cards: Vec<CardStats> = replaced.iter().map(|i| CardStats::of(db, i)).collect();
    let replaced_refs: Vec<&CardStats> = replaced_cards.iter().collect();
    let deltas = compare::deltas(&new, &replaced_refs);

    // the cards' text
    let mut cards: Vec<CardText> = Vec::new();
    if with_item {
        let first = results.first().and_then(|(_, r)| r.as_ref());
        let vs = if replaced.is_empty() {
            "This item · nothing worn there".to_string()
        } else if acc {
            let hand = if replaced.first().is_some_and(|i| i.wear_state & eqp::ACC_L != 0) { "left" } else { "right" };
            format!("This item · vs your {hand} accessory")
        } else {
            "This item · vs what you wear".to_string()
        };
        let rows = deltas
            .iter()
            .filter(|(_, v, d)| *v != 0 || *d != 0)
            .map(|(s, v, d)| (short_label(*s).to_string(), fmt_value(*s, *v), *d, s.lower_is_better()))
            .collect();
        let mut notes = card_notes(&new, data, item);
        notes.extend(set_notes(c, data, item, &replaced));
        cards.push(CardText {
            title: name_of(c, data, item),
            sub: vs,
            icon: item.icon_path(),
            rows,
            notes,
            banner: cant_equip(c, &new, first),
            empty: false,
        });
    }
    for (pos, worn) in &shown {
        match worn {
            Some(w) => {
                let wc = CardStats::of(db, w);
                let rows = wc
                    .bonuses
                    .stats
                    .iter()
                    .filter(|(_, v)| *v != 0)
                    .map(|(s, v)| (short_label(*s).to_string(), fmt_value(*s, *v), 0, false))
                    .collect();
                cards.push(CardText {
                    title: name_of(c, data, w),
                    sub: format!("Equipped · {}", slot_name(w.wear_state)),
                    icon: w.icon_path(),
                    rows,
                    notes: card_notes(&wc, data, w),
                    banner: None,
                    empty: false,
                });
            }
            None => cards.push(CardText {
                title: "Nothing equipped".to_string(),
                sub: slot_name(*pos).to_string(),
                icon: None,
                rows: Vec::new(),
                notes: Vec::new(),
                banner: None,
                empty: true,
            }),
        }
    }

    // "Your character": the totals that change
    let mut bands: Vec<Band> = Vec::new();
    for (pos, r) in &results {
        let heading = if acc {
            let hand = if *pos == eqp::ACC_L { "left" } else { "right" };
            format!("Your character · in the {hand} hand")
        } else {
            "Your character".to_string()
        };
        match r {
            None => bands.push((heading, Vec::new(), Some("Working it out…".to_string()))),
            Some(r) if r.status == 3 => bands.push((heading, Vec::new(), Some("Bag full: no room to try it on".to_string()))),
            Some(r) if r.status != 0 => bands.push((heading, Vec::new(), Some("No totals for this item".to_string()))),
            Some(r) if !r.equip_ok => bands.push((heading, Vec::new(), Some("You can't wear it, so no totals".to_string()))),
            Some(r) => {
                let changes: Vec<Cell> = changes(&r.before, &r.after).into_iter().map(|(l, b, a)| (l, b, a, None)).collect();
                let note = changes.is_empty().then(|| "No change to your totals".to_string());
                bands.push((heading, changes, note));
            }
        }
    }
    // an accessory that changes the same in either hand: one band
    if acc && results.len() == 2 {
        let same = match (&results[0].1, &results[1].1) {
            (Some(a), Some(b)) => a.after == b.after && a.status == b.status && a.equip_ok == b.equip_ok,
            _ => false,
        };
        if same || results.iter().any(|(_, r)| r.is_some_and(|r| !r.equip_ok)) {
            bands.truncate(1);
            bands[0].0 = "Your character · in either hand".to_string();
        } else if let (Some(l), Some(r)) = (&results[0].1, &results[1].1)
            && l.status == 0
            && r.status == 0
        {
            // one band: where the hands differ, both totals (left / right)
            let rows: Vec<Cell> = l
                .before
                .rows()
                .iter()
                .zip(l.after.rows().iter())
                .zip(r.after.rows().iter())
                .filter(|((b, a1), a2)| b.1 != a1.1 || b.1 != a2.1)
                .map(|((b, a1), a2)| (b.0, b.1, a1.1, (a1.1 != a2.1).then_some(a2.1)))
                .collect();
            let note = rows.is_empty().then(|| "No change to your totals".to_string());
            bands = vec![("Your character · left hand / right hand".to_string(), rows, note)];
        }
    }

    // sizes: a step smaller until it fits
    let n = cards.len().max(1) as f32;
    let card_w = ((area.w - GAP * (n - 1.0)) / n).min(360.0).floor();
    let total_w = card_w * n + GAP * (n - 1.0);
    let x0 = (area.x + (area.w - total_w) / 2.0).floor();
    let band_cols = ((area.w / 190.0).floor() as usize).clamp(2, 6);
    let mut s = 1.0;
    for step in [1.0, 0.9, 0.8, 0.72] {
        s = step;
        if layout_height(ui, &cards, &bands, card_w, band_cols, s) <= area.h {
            break;
        }
    }
    let lh = glass::line(ui, s);
    let card_h = cards.iter().map(|k| card_height(ui, k, card_w, s)).fold(0.0, f32::max);

    // the cards
    for (i, k) in cards.iter().enumerate() {
        let r = Rect::new(x0 + i as f32 * (card_w + GAP), area.y, card_w, card_h);
        glass::face(ui, r, 12.0);
        if i == 0 && with_item {
            glass::push(ui, glass::rounded(Rect::new(r.x, r.y, r.w, 4.0), 2.0, glass::GOLD));
        }
        let mut y = r.y + PAD;
        let icon = (lh * 2.0).floor();
        let tx = r.x + PAD + icon + 10.0;
        let tw = r.x + r.w - PAD - tx;
        let tile = Rect::new(r.x + PAD, y, icon, icon);
        glass::tile(ui, tile, false);
        if let Some(path) = &k.icon {
            want(path);
            let is = (icon * 0.75).floor();
            glass::image(ui, glass::centred_in(tile, is, is), TextureRef::Named(path.clone().into()), [1.0; 4]);
        }
        let title_color = if k.empty { glass::INK_FAINT } else { glass::INK };
        let rows = glass::wrap(ui, &k.title, tw, s);
        for row in rows.iter().take(2) {
            glass::text_bold(ui, tx, glass::baseline(ui, y, s), row, title_color, s);
            y += lh;
        }
        let sub = glass::fit(ui, &k.sub, tw, s * 0.88);
        glass::text(ui, tx, glass::baseline(ui, y, s * 0.88), &sub, glass::INK_SOFT, s * 0.88);
        y = (y + glass::line(ui, s * 0.88)).max(r.y + PAD + icon) + 8.0;
        if let Some(b) = &k.banner {
            for row in glass::wrap(ui, &format!("Can't equip: {b}"), r.w - 2.0 * PAD - 12.0, s) {
                let br = Rect::new(r.x + PAD, y, r.w - 2.0 * PAD, lh + 6.0);
                glass::push(ui, glass::rounded(br, 6.0, glass::rgba(206, 52, 52, 0.12)));
                glass::text_bold(ui, br.x + 6.0, glass::baseline(ui, y + 3.0, s), &row, BAD, s);
                y += lh + 6.0;
            }
            y += 4.0;
        }
        glass::rule(ui, r.x + PAD, y, r.w - 2.0 * PAD);
        y += 6.0;
        if k.rows.is_empty() && !k.empty && k.notes.is_empty() {
            glass::text(ui, r.x + PAD, glass::baseline(ui, y, s), "No bonuses", glass::INK_FAINT, s);
            y += lh;
        }
        let value_x = r.x + r.w * 0.52;
        for (label, value, d, lower) in &k.rows {
            glass::text(ui, r.x + PAD, glass::baseline(ui, y, s), label, glass::INK_SOFT, s);
            glass::text_bold(ui, value_x, glass::baseline(ui, y, s), value, glass::INK, s);
            delta(ui, r.x + r.w - PAD, y, *d, *lower, s);
            y += lh;
        }
        if !k.notes.is_empty() {
            y += 4.0;
        }
        for (note, color) in &k.notes {
            for row in glass::wrap(ui, note, r.w - 2.0 * PAD, s * 0.88) {
                glass::text(ui, r.x + PAD, glass::baseline(ui, y, s * 0.88), &row, *color, s * 0.88);
                y += glass::line(ui, s * 0.88);
            }
        }
    }

    // your character
    let mut y = area.y + card_h + GAP;
    let bw = area.w;
    for (heading, changes, note) in &bands {
        let rows_n = if changes.is_empty() { 1 } else { changes.len().div_ceil(band_cols) };
        let bh = PAD * 2.0 + lh + 4.0 + rows_n as f32 * lh;
        let r = Rect::new(area.x, y, bw, bh);
        glass::face(ui, r, 12.0);
        glass::text_bold(ui, r.x + PAD, glass::baseline(ui, r.y + PAD, s), heading, glass::INK, s);
        let mut yy = r.y + PAD + lh + 4.0;
        if let Some(n) = note {
            glass::text(ui, r.x + PAD, glass::baseline(ui, yy, s), n, glass::INK_SOFT, s);
        }
        let cw = (r.w - 2.0 * PAD) / band_cols as f32;
        for (i, (label, before, after, other)) in changes.iter().enumerate() {
            let cx = r.x + PAD + (i % band_cols) as f32 * cw;
            if i > 0 && i % band_cols == 0 {
                yy += lh;
            }
            match other {
                // the hands differ: both, coloured by the better one
                Some(o) => {
                    let best = (*after).max(*o) - before;
                    let color = if best > 0 { glass::GOOD } else if best < 0 { BAD } else { glass::INK };
                    arrow_text(ui, cx, yy, &format!("{label} {before}"), &format!("{after} / {o}"), color, s);
                }
                None => {
                    arrow_text(ui, cx, yy, &format!("{label} {before}"), &after.to_string(), glass::INK, s);
                    delta(ui, cx + cw - 8.0, yy, after - before, false, s);
                }
            }
        }
        y += bh + 8.0;
    }
    true
}

/// "ATK 18 → 26" with the arrow drawn (the TV's font has no arrow glyph)
fn arrow_text(ui: &mut UiFrame, x: f32, top: f32, before: &str, after: &str, color: [f32; 4], s: f32) {
    let base = glass::baseline(ui, top, s);
    glass::text(ui, x, base, before, color, s);
    let lh = glass::line(ui, s);
    let ax = x + glass::measure(ui, before, s) + lh * 0.25;
    let aw = (lh * 0.6).floor();
    let cy = top + lh * 0.52;
    glass::push(ui, glass::line_mesh([ax, cy], [ax + aw * 0.7, cy], (lh * 0.08).max(1.5), color));
    glass::push(ui, glass::triangle([ax + aw, cy], [ax + aw * 0.55, cy - aw * 0.3], [ax + aw * 0.55, cy + aw * 0.3], color));
    glass::text(ui, ax + aw + lh * 0.25, base, after, color, s);
}

/// d27: [`arrow_text`] and [`delta`] for the stat preview
pub fn arrow_text_pub(ui: &mut UiFrame, x: f32, top: f32, before: &str, after: &str, color: [f32; 4], s: f32) {
    arrow_text(ui, x, top, before, after, color, s);
}

pub fn delta_pub(ui: &mut UiFrame, right: f32, top: f32, d: i32, lower_better: bool, s: f32) {
    delta(ui, right, top, d, lower_better, s);
}

/// fx2 (rv2 F26): one of a piece's key numbers for a pane (Equipment's): its value, and what is worn there had
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyLine {
    pub label: &'static str,
    /// What the worn piece(s) it would replace have (None: nothing to compare with)
    pub before: Option<i32>,
    pub now: i32,
}

impl KeyLine {
    /// "DEF 3 → 5", or "DEF 5" with nothing to compare (or the same)
    pub fn text(&self) -> String {
        match self.before {
            Some(b) if b != self.now => format!("{} {b} → {}", self.label, self.now),
            _ => format!("{} {}", self.label, self.now),
        }
    }

    /// The change against what is worn (0 with nothing to compare)
    pub fn delta(&self) -> i32 {
        self.before.map_or(0, |b| self.now - b)
    }
}

/// fx2 (rv2 F26): a piece's key numbers (ATK, MATK, DEF, MDEF with its refine, then its card slots) and, with
/// `worn` (what it would replace; None when the piece is the worn one), each against what is worn there
pub fn key_lines(new: &CardStats, worn: Option<&[&CardStats]>) -> Vec<KeyLine> {
    let mut out = Vec::new();
    for (stat, label) in [(Stat::Atk, "ATK"), (Stat::Matk, "MATK"), (Stat::Def, "DEF"), (Stat::Mdef, "MDEF")] {
        let now = new.bonuses.get(stat);
        let before = worn.map(|w| w.iter().map(|c| c.bonuses.get(stat)).sum::<i32>());
        if now != 0 || before.is_some_and(|b| b != 0) {
            out.push(KeyLine { label, before, now });
        }
    }
    if new.slots > 0 {
        out.push(KeyLine { label: "Slots", before: None, now: i32::from(new.slots) });
    }
    out
}

/// fx2 (rv2 F26): [`key_lines`] for `item` from the game's item database, against what it would replace on `slot`
/// (an accessory's hand) unless `worn_one` (the item is the worn piece itself)
pub fn item_key_lines(c: &Character, item: &Item, slot: Option<u32>, worn_one: bool) -> Vec<KeyLine> {
    let db = ItemDb::get();
    let new = CardStats::of(db, item);
    if new.unknown {
        return Vec::new();
    }
    if worn_one {
        return key_lines(&new, None);
    }
    let replaced: Vec<CardStats> = compare::replaced(c, new.locations, slot).into_iter().map(|i| CardStats::of(db, i)).collect();
    let refs: Vec<&CardStats> = replaced.iter().collect();
    key_lines(&new, Some(&refs))
}

/// The rows of the status window that differ (label, before, after)
pub fn changes(before: &StatusTotals, after: &StatusTotals) -> Vec<(&'static str, i32, i32)> {
    before
        .rows()
        .iter()
        .zip(after.rows().iter())
        .filter(|(b, a)| b.1 != a.1)
        .map(|(b, a)| (b.0, b.1, a.1))
        .collect()
}

/// A "Your character" cell: label, before, after (and the other hand's after, for an accessory)
type Cell = (&'static str, i32, i32, Option<i32>);
type Band = (String, Vec<Cell>, Option<String>);

fn card_height(ui: &UiFrame, k: &CardText, w: f32, s: f32) -> f32 {
    let lh = glass::line(ui, s);
    let small = glass::line(ui, s * 0.88);
    let icon = (lh * 2.0).floor();
    let tw = w - 2.0 * PAD - icon - 10.0;
    let title = glass::wrap(ui, &k.title, tw, s).len().clamp(1, 2) as f32 * lh + small;
    let mut h = PAD + title.max(icon) + 8.0;
    if let Some(b) = &k.banner {
        h += glass::wrap(ui, &format!("Can't equip: {b}"), w - 2.0 * PAD - 12.0, s).len() as f32 * (lh + 6.0) + 4.0;
    }
    h += 6.0 + k.rows.len().max(1) as f32 * lh;
    if !k.notes.is_empty() {
        h += 4.0;
    }
    for (note, _) in &k.notes {
        h += glass::wrap(ui, note, w - 2.0 * PAD, s * 0.88).len() as f32 * small;
    }
    h + PAD
}

fn layout_height(
    ui: &UiFrame,
    cards: &[CardText],
    bands: &[Band],
    card_w: f32,
    cols: usize,
    s: f32,
) -> f32 {
    let lh = glass::line(ui, s);
    let cards_h = cards.iter().map(|k| card_height(ui, k, card_w, s)).fold(0.0, f32::max);
    let bands_h: f32 = bands
        .iter()
        .map(|(_, ch, _)| PAD * 2.0 + lh + 4.0 + (if ch.is_empty() { 1 } else { ch.len().div_ceil(cols) }) as f32 * lh + 8.0)
        .sum();
    cards_h + GAP + bands_h
}

#[cfg(test)]
mod key_line_tests {
    use super::*;

    fn card(stats: &[(Stat, i32)], slots: u8) -> CardStats {
        let mut c = CardStats { slots, ..Default::default() };
        for &(s, v) in stats {
            c.bonuses.add(s, v);
        }
        c
    }

    /// fx2 (rv2 F26): a Guard (DEF 5, one slot) against a worn Buckler (DEF 3): "DEF 3 → 5" up 2; alone "DEF 5"
    #[test]
    fn key_lines_compare_with_what_is_worn() {
        let guard = card(&[(Stat::Def, 5)], 1);
        let buckler = card(&[(Stat::Def, 3), (Stat::Mdef, 1)], 0);
        let lines = key_lines(&guard, Some(&[&buckler]));
        assert_eq!(lines.iter().map(KeyLine::text).collect::<Vec<_>>(), vec!["DEF 3 → 5", "MDEF 1 → 0", "Slots 1"]);
        assert_eq!(lines[0].delta(), 2);
        assert_eq!(lines[1].delta(), -1);
        let alone = key_lines(&guard, None);
        assert_eq!(alone.iter().map(KeyLine::text).collect::<Vec<_>>(), vec!["DEF 5", "Slots 1"]);
        assert_eq!(alone[0].delta(), 0);
        let empty_slot = key_lines(&guard, Some(&[]));
        assert_eq!(empty_slot[0].text(), "DEF 0 → 5");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_totals_that_move_are_listed() {
        let before = StatusTotals { atk1: 1, atk2: 17, max_hp: 40, amotion: 590, ..Default::default() };
        let after = StatusTotals { atk1: 1, atk2: 57, max_hp: 40, amotion: 590, ..Default::default() };
        assert_eq!(changes(&before, &after), vec![("ATK", 18, 58)]);
        assert!(changes(&before, &before).is_empty());
    }

    #[test]
    fn worn_or_unknown_items_are_not_compared() {
        use models::enums::item::ItemType;
        let mut i = Item::from_tables(1201, ItemType::Weapon, &Default::default());
        i.location = eqp::HAND_R;
        assert!(applies(&i));
        i.wear_state = eqp::HAND_R;
        assert!(!applies(&i), "what is worn is not compared with itself");
        let potion = Item::from_tables(501, ItemType::Healing, &Default::default());
        assert!(!applies(&potion));
    }
}
