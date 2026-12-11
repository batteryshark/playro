//! The menu's first page: the character, the companions, the bag and where you are.
use super::{frame, items};
use crate::BuildCtx;
use crate::helper::format::format_thousands;
use crate::hud::style::{self, Fill};
use crate::hud::{Place, place_name};
use nostalre_game::character::{is_fourth_job, job_class_name};
use nostalre_game::pet::{HungerState, IntimacyState};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

const LABEL_W: f32 = 96.0;
const NUMBER_W: f32 = 170.0;
const BAR_H: f32 = 10.0;
const EXP_H: f32 = 6.0;
const ROW_GAP: f32 = 8.0;
const SECTION_GAP: f32 = 30.0;
const COLUMN_GAP: f32 = 28.0;
/// nc: the build's name, quieter than DIM
const BUILD_INK: [f32; 4] = [0.83, 0.86, 0.93, 0.55];
/// nc: the build's name on the glass card: small
const BUILD_SCALE: f32 = 0.78;

pub(super) fn build(ui: &mut UiFrame, ctx: &BuildCtx, area: Rect, place: Option<&Place>) {
    let y = character(ui, ctx, area);
    let y = companions(ui, ctx, area, y + SECTION_GAP);
    session(ui, ctx, area, y + SECTION_GAP, place);
    // nc: which build this is, small and quiet at the bottom right
    let line = style::line(ui);
    style::text_right(ui, area.x + area.w, style::baseline(ui, area.y + area.h - line), &nostalre_game::build_info::label(), BUILD_INK);
}

fn character(ui: &mut UiFrame, ctx: &BuildCtx, area: Rect) -> f32 {
    let c = &*ctx.character;
    let line = style::line(ui);
    let (x, mut y) = (area.x, area.y);
    let baseline = style::baseline(ui, y);
    style::text_bold(ui, x, baseline, &c.name, style::TEXT);
    let job_x = x + style::measure_bold(ui, &c.name) + 14.0;
    style::text(
        ui,
        job_x,
        baseline,
        job_class_name(ctx.job_class),
        style::DIM,
    );
    y += line + ROW_GAP;

    let facts = [
        ("Base Lv", c.base_level.to_string()),
        ("Job Lv", c.job_level.to_string()),
        ("Stat points", c.status_point.to_string()),
        ("Skill points", c.skill_point.to_string()),
    ];
    let baseline = style::baseline(ui, y);
    let mut fx = x;
    for (label, value) in &facts {
        style::text(ui, fx, baseline, label, style::DIM);
        fx += style::measure(ui, label) + 6.0;
        style::text_bold(ui, fx, baseline, value, style::TEXT);
        fx += style::measure_bold(ui, value) + 22.0;
    }
    y += line + ROW_GAP;

    let mut gauges = vec![
        ("HP", c.hp, c.max_hp, style::HP),
        ("SP", c.sp, c.max_sp, style::SP),
    ];
    if is_fourth_job(ctx.job_class) && c.traits.max_ap > 0 {
        gauges.push(("AP", c.traits.ap, c.traits.max_ap, style::AP));
    }
    for (label, cur, max, fill) in gauges {
        let numbers = format!(
            "{} / {}",
            format_thousands(i64::from(cur)),
            format_thousands(i64::from(max))
        );
        y = gauge(
            ui,
            area,
            y,
            (label, &numbers),
            style::ratio(cur, max),
            BAR_H,
            fill,
        );
    }
    for (label, ratio, fill) in [
        ("Base EXP", c.base_exp_percentage(), style::EXP),
        ("Job EXP", c.job_exp_percentage(), style::JOB_EXP),
    ] {
        let pct = format!("{:.1}%", (ratio * 1000.0).floor() * 0.1);
        y = gauge(ui, area, y, (label, &pct), ratio, EXP_H, fill);
    }
    y - ROW_GAP
}

/// A label, a bar and its numbers on one line (`text`: the label, the numbers); a thin bar is an EXP one, on
/// the lighter track. Returns the y under it
fn gauge(
    ui: &mut UiFrame,
    area: Rect,
    y: f32,
    (label, numbers): (&str, &str),
    ratio: f32,
    h: f32,
    fill: Fill,
) -> f32 {
    let line = style::line(ui);
    let baseline = style::baseline(ui, y);
    style::text(ui, area.x, baseline, label, style::DIM);
    let bar_x = area.x + LABEL_W;
    let bar_w = (area.w - LABEL_W - NUMBER_W).max(40.0);
    let bar = Rect::new(bar_x, y + ((line - h) / 2.0).floor(), bar_w, h);
    if h < BAR_H {
        style::bar_light(ui, bar, ratio, fill);
    } else {
        style::bar(ui, bar, ratio, fill);
    }
    style::text_right(ui, area.x + area.w, baseline, numbers, style::TEXT);
    y + line + ROW_GAP
}

fn companions(ui: &mut UiFrame, ctx: &BuildCtx, area: Rect, top: f32) -> f32 {
    let line = style::line(ui);
    let y = frame::section(ui, area.x, top, area.w, "Companions");
    // a companion's name, what it is or how it feels, its HP
    let mut cards: Vec<(String, String, Option<f32>)> = Vec::new();
    if ctx.pet.gid.is_some() {
        let note = format!(
            "{} · {}",
            IntimacyState::from_value(ctx.pet.intimacy).label(),
            HungerState::from_value(ctx.pet.hunger).label()
        );
        cards.push((ctx.pet.name.clone(), note, None));
    }
    if let Some(h) = ctx.homunculus {
        let note = if h.is_alive() {
            "Homunculus"
        } else {
            "Homunculus · resting"
        };
        let hp = style::ratio(h.hp, h.max_hp);
        cards.push((format!("{} Lv {}", h.name, h.level), note.into(), Some(hp)));
    }
    if let Some(m) = ctx.mercenary {
        let hp = style::ratio(m.hp, m.max_hp);
        cards.push((
            format!("{} Lv {}", m.name, m.level),
            "Mercenary".into(),
            Some(hp),
        ));
    }
    if cards.is_empty() {
        style::text(
            ui,
            area.x,
            style::baseline(ui, y),
            "No companions",
            style::DIM,
        );
        return y + line;
    }
    let col_w = ((area.w - COLUMN_GAP * 2.0) / 3.0).floor();
    let mut bottom = y;
    for (i, (name, note, bar)) in cards.iter().enumerate() {
        let x = area.x + i as f32 * (col_w + COLUMN_GAP);
        let mut cy = y;
        let name = style::fit(ui, name, col_w);
        style::text_bold(ui, x, style::baseline(ui, cy), &name, style::TEXT);
        cy += line + 2.0;
        if let Some(ratio) = bar {
            style::bar(ui, Rect::new(x, cy + 2.0, col_w, 6.0), *ratio, style::HP);
            cy += 12.0;
        }
        let note = style::fit(ui, note, col_w);
        style::text(ui, x, style::baseline(ui, cy), &note, style::DIM);
        bottom = bottom.max(cy + line);
    }
    bottom
}

fn session(ui: &mut UiFrame, ctx: &BuildCtx, area: Rect, top: f32, place: Option<&Place>) {
    let line = style::line(ui);
    let y = frame::section(ui, area.x, top, area.w, "Bag and place");
    let inv = &ctx.character.inventory;
    let mut facts = vec![
        (
            "Zeny",
            format!("{} z", format_thousands(i64::from(inv.zeny))),
        ),
        ("Weight", items::weight(inv)),
        ("Slots", items::slots(inv)),
    ];
    if let Some(p) = place {
        facts.push(("Location", place_name(ctx.data, &p.map).to_string()));
    }
    facts.push(("Last saved", last_saved()));
    let col_w = ((area.w - COLUMN_GAP * 3.0) / facts.len() as f32 - COLUMN_GAP + COLUMN_GAP / facts.len() as f32).floor();
    for (i, (label, value)) in facts.iter().enumerate() {
        let x = area.x + i as f32 * (col_w + COLUMN_GAP);
        style::text(ui, x, style::baseline(ui, y), label, style::DIM);
        let value = style::fit(ui, value, col_w);
        let color = if *label == "Weight" && inv.is_overweight() {
            style::WARN
        } else {
            style::TEXT
        };
        style::text_bold(ui, x, style::baseline(ui, y + line + 2.0), &value, color);
    }
}

/// ux (status M): the fame in short: "500 · Rank #1", "500"; None for a job without a ranking
pub(super) fn fame_short(c: &nostalre_game::character::Character, job: u16) -> Option<String> {
    c.fame_line(job)?;
    let kind = nostalre_game::character::ranking_kind(job)?;
    let fame = c.fame.filter(|f| f.kind == kind);
    let total = fame.map_or(0, |f| f.total);
    Some(match fame.and_then(|f| f.rank) {
        Some(rank) => format!("{} · Rank #{rank}", format_thousands(i64::from(total))),
        None => format_thousands(i64::from(total)),
    })
}

/// pB2: "hh:mm" of the last forced save this session, else that the server saves on its own
fn last_saved() -> String {
    nostalre_game::save_status::last_saved().unwrap_or_else(|| "Autosaving".to_string())
}

/// fx2 (rv2 F53): the Stat points / Skill points chips on the home's card
const STAT_POINTS_CHIP_ID: u32 = 19020;
const SKILL_POINTS_CHIP_ID: u32 = 19021;

/// mh: the gap between the home's tiles
const TILE_GAP: f32 = 10.0;
/// mh: a tile's label line under its icon (body size) and the air around them, for choosing the columns
const TILE_LABEL: f32 = 38.0;

/// mh: the character card's least height upright (its name, job and the four gauges, the build's line), from the
/// text's line heights (`title_line`, `body_line`)
pub(super) fn card_need(title_line: f32, body_line: f32, build_line: f32) -> f32 {
    (14.0 + title_line + body_line + 10.0 + 4.0 * (body_line + 6.0) + 8.0 + build_line + 8.0).ceil()
}

/// mh: the columns for `n` tiles in `w` x `h`: the count (3 to 6) giving the largest icon, an icon being at most
/// 0.62 of a tile's width and its height less the label's line; ties to fewer columns
pub(super) fn tile_columns(n: usize, w: f32, h: f32) -> usize {
    let n = n.max(1);
    let size = |cols: usize| {
        let rows = n.div_ceil(cols);
        let tw = (w - TILE_GAP * (cols as f32 - 1.0)) / cols as f32;
        let th = (h - TILE_GAP * (rows as f32 - 1.0)) / rows as f32;
        (tw * 0.68).min(th - TILE_LABEL)
    };
    // 3 to 6 across (playtest: two giant tiles a row upright looked clunky), never one tile alone on the last row
    // when another count avoids it; of those, the largest icon
    let lone = |cols: usize| n > cols && n % cols == 1;
    let pick_by = |keep: &dyn Fn(usize) -> bool| {
        (3..=6usize.min(n.max(3)))
            .filter(|&c| keep(c))
            .fold(None, |best: Option<(f32, usize)>, c| match best {
                Some((b, _)) if size(c) <= b + 0.5 => best,
                _ => Some((size(c), c)),
            })
    };
    let pick = |only_full: bool| pick_by(&|c| !only_full || !lone(c));
    // fx2 (rv2 F17): a room wider than tall (landscape) takes a grid with no holes (ten tiles 5 + 5, not 4 + 4 + 2)
    // when its icon is at least 70% of the largest; upright keeps 4 across, the last row centred
    if w > h
        && let (Some((big, _)), Some((exact, ec))) = (pick(false), pick_by(&|c| n % c == 0))
        && exact >= 0.7 * big
    {
        return ec;
    }
    match (pick(false), pick(true)) {
        // a full last row if its icon is at least 70% of the largest
        (Some((big, c)), Some((full, fc))) => if full >= 0.7 * big { fc } else { c },
        (Some((_, c)), None) => c,
        _ => 3,
    }
}

/// ux: the home's measures: the character's card, the commands' tiles (`tiles` of them) and the quick row under
/// them (`quick`: Resume, Character select, Quit game). In landscape the card is at the left and the commands at
/// the right; upright the card on top, `card_need` tall (its name, job and gauges: the facts are the Character tab's)
/// mh (playtest: "very small icons and they don't take up a lot of screen real estate"): the tiles fill the room left,
/// in as many columns as give the largest icon (5 across on a phone or the Deck in landscape, 4 upright), as tall
/// as the room allows (at most 1.3 times their width, the grid then centred in its room)
pub(super) fn layout(s: &frame::Sheet, tiles: usize, quick: usize, card_need: f32) -> (Rect, Vec<Rect>, Vec<Rect>) {
    let area = s.content;
    let gap = s.gap;
    let tgap = TILE_GAP;
    let nq = quick.max(1) as f32;
    // mh: a short landscape sheet (a phone on its side): the quick row stacks under the card, at the left, so the
    // tiles get the sheet's whole height (under them it left three rows of tiles too short for a big icon)
    let stacked = !s.narrow && area.h < 360.0;
    let card_w = if stacked { (area.w * 0.30).clamp(220.0, 320.0) } else { (area.w * 0.36).clamp(250.0, 400.0) };
    let card_w = card_w.min(area.w * 0.5).floor();
    let (card, rx, ry, quick_rects): (Rect, f32, f32, Vec<Rect>) = if s.narrow {
        // fx2 (rv2 F17, d58w's gap): upright the grid sits right under the card, and the height the tiles leave (they
        // stop at 1.3 times their width) goes back to the card, which then shows its facts (zeny, weight, points, map)
        let need = card_need.min(area.h * 0.42).floor();
        // fy2 (rv4 W7): the quick row under the tiles counted in (with four tiles, one row, the tiles were left a
        // sliver once the quick row took its height out of theirs)
        let quick_h = (s.touch * 1.2).max(52.0).floor() + 2.0 * tgap;
        let room = area.h - need - gap - quick_h;
        let cols = tile_columns(tiles, area.w, room);
        let rows = tiles.div_ceil(cols).max(1) as f32;
        let tw = ((area.w - tgap * (cols as f32 - 1.0)) / cols as f32).floor();
        let th = ((room - tgap * (rows - 1.0)) / rows).min(tw * 1.3).floor();
        let used = rows * th + (rows - 1.0) * tgap + quick_h;
        let card_h = (area.h - used - gap).max(need).floor();
        let card = Rect::new(area.x, area.y, area.w, card_h);
        (card, area.x, card.y + card.h + gap, Vec::new())
    } else if stacked {
        let qh = s.touch.max(46.0).floor();
        let col = (0..quick).map(|i| Rect::new(area.x, area.y + area.h - (nq - i as f32) * qh - (nq - 1.0 - i as f32) * 8.0, card_w, qh)).collect::<Vec<_>>();
        let top = col.first().map_or(area.y + area.h, |r: &Rect| r.y);
        let card = Rect::new(area.x, area.y, card_w, (top - gap - area.y).max(0.0));
        (card, area.x + card_w + gap + 4.0, area.y, col)
    } else {
        let card = Rect::new(area.x, area.y, card_w, area.h);
        (card, card.x + card.w + gap + 4.0, area.y, Vec::new())
    };
    let rw = area.x + area.w - rx;
    let rh = area.y + area.h - ry;
    // the quick row at the foot, thumb-sized (stacked: already placed)
    let (quick_rects, room) = if stacked {
        (quick_rects, rh)
    } else {
        let qh = (s.touch * 1.2).max(52.0).floor();
        let qw = ((rw - tgap * (nq - 1.0)) / nq).floor();
        ((0..quick).map(|i| Rect::new(rx + i as f32 * (qw + tgap), ry + rh - qh, qw, qh)).collect(), rh - qh - 2.0 * tgap)
    };
    // the tiles, filling the room
    let cols = tile_columns(tiles, rw, room);
    let rows = tiles.div_ceil(cols).max(1);
    let tw = ((rw - tgap * (cols as f32 - 1.0)) / cols as f32).floor();
    let th = ((room - tgap * (rows as f32 - 1.0)) / rows as f32).min(tw * 1.3).floor();
    let used = rows as f32 * th + (rows as f32 - 1.0) * tgap;
    let top = ry + ((room - used) / 2.0).max(0.0).floor();
    // fx2 (rv2 F17): a last row short of tiles is centred (upright ten: 4, 4 and the last two in the middle)
    let last_row = rows - 1;
    let in_last = tiles - last_row * cols;
    let tile_rects = (0..tiles)
        .map(|n| {
            let (row, col) = (n / cols, n % cols);
            let shift = if row == last_row && in_last < cols { ((cols - in_last) as f32 * (tw + tgap) / 2.0).floor() } else { 0.0 };
            Rect::new(rx + shift + col as f32 * (tw + tgap), top + row as f32 * (th + tgap), tw, th)
        })
        .collect();
    (card, tile_rects, quick_rects)
}

/// mh: the disc under a tile's icon (`w` x `h`, its label `label_line` tall): as large as the tile allows
pub(super) fn disc_size(w: f32, h: f32, label_line: f32) -> f32 {
    (w * 0.68).min(h - label_line - 16.0).clamp(28.0, 128.0).floor()
}

/// mh: [`card_need`] in this frame's text
pub(super) fn card_need_in(ui: &UiFrame) -> f32 {
    use crate::glass;
    card_need(glass::line(ui, glass::TITLE), glass::line(ui, 1.0), glass::line(ui, BUILD_SCALE))
}

/// ux: a controller's D-pad on the home's tiles and quick row (`rects`, in that order): the nearest one in the
/// direction pressed (across rows the one most under or over it), else where it was
pub(super) fn step_grid(rects: &[Rect], at: usize, (left, right, up, down): (bool, bool, bool, bool)) -> usize {
    let Some(from) = rects.get(at) else {
        return 0;
    };
    let (fx, fy) = (from.x + from.w / 2.0, from.y + from.h / 2.0);
    let mut best: Option<(f32, usize)> = None;
    for (i, r) in rects.iter().enumerate() {
        let (dx, dy) = (r.x + r.w / 2.0 - fx, r.y + r.h / 2.0 - fy);
        let (main, side) = if left {
            (-dx, dy.abs())
        } else if right {
            (dx, dy.abs())
        } else if up {
            (-dy, dx.abs())
        } else if down {
            (dy, dx.abs())
        } else {
            return at;
        };
        if main <= 1.0 || side > main.max(1.0) * 4.0 && (left || right) {
            continue;
        }
        let cost = main + 2.0 * side;
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, i));
        }
    }
    best.map_or(at, |(_, i)| i)
}

/// iOS: the menu's home on the glass sheet: the character on a warm face at the left (level, HP, SP, EXP, the bag,
/// where you are), the other commands as kRO's menu icons at the right (`tiles`: each command's index in the menu's
/// list and a badge, the porter's), the quick row under them (Resume, Character select, Quit game). Returns the command
/// (its index in the menu's list) tapped
#[allow(clippy::too_many_arguments)]
pub(super) fn build_glass(
    ui: &mut UiFrame,
    ctx: &BuildCtx,
    s: &frame::Sheet,
    (place, quest): (Option<&Place>, Option<&str>),
    tiles: &[(usize, Option<String>)],
    quick: &[usize],
    cursor: usize,
    textures: &mut frame::Textures,
) -> Option<usize> {
    use crate::glass;
    let (card, tile_rects, quick_rects) = layout(s, tiles.len(), quick.len(), card_need_in(ui));
    glass::face(ui, card, 16.0);
    let c = &*ctx.character;
    let pad = 18.0;
    let (x, w) = (card.x + pad, card.w - 2.0 * pad);
    let mut y = card.y + 14.0;
    let name = glass::fit_bold(ui, &c.name, w, glass::TITLE);
    glass::text_bold(ui, x, glass::baseline(ui, y, glass::TITLE), &name, glass::INK, glass::TITLE);
    y += glass::line(ui, glass::TITLE);
    let job = format!("{} · Base Lv {} · Job Lv {}", job_class_name(ctx.job_class), c.base_level, c.job_level);
    let job = glass::fit(ui, &job, w, 1.0);
    glass::text(ui, x, glass::baseline(ui, y, 1.0), &job, glass::INK_SOFT, 1.0);
    y += glass::line(ui, 1.0) + 10.0;

    let lh = glass::line(ui, 1.0);
    let label_w = glass::measure(ui, "Base EXP", 1.0) + 12.0;
    let gauges_end = card.y + card.h - 8.0 - glass::line(ui, BUILD_SCALE);
    let mut gauge = |y: &mut f32, label: &str, numbers: &str, ratio: f32, fill: Fill, thin: bool| {
        // mh: upright the card is only as tall as its gauges; a screen too short for them all drops the last
        if *y + lh > gauges_end {
            return;
        }
        let baseline = glass::baseline(ui, *y, 1.0);
        glass::text(ui, x, baseline, label, glass::INK_SOFT, 1.0);
        let nw = glass::measure(ui, numbers, 1.0);
        glass::text_right(ui, x + w, baseline, numbers, glass::INK, 1.0);
        let bh = if thin { 6.0 } else { 9.0 };
        let bar = Rect::new(x + label_w, (*y + (lh - bh) / 2.0).floor(), (w - label_w - nw - 12.0).max(30.0), bh);
        glass::bar(ui, bar, ratio, fill.0, fill.1);
        *y += lh + 6.0;
    };
    let mut gauges = vec![("HP", c.hp, c.max_hp, style::HP), ("SP", c.sp, c.max_sp, style::SP)];
    if is_fourth_job(ctx.job_class) && c.traits.max_ap > 0 {
        gauges.push(("AP", c.traits.ap, c.traits.max_ap, style::AP));
    }
    for (label, cur, max, fill) in gauges {
        let numbers = format!("{} / {}", format_thousands(i64::from(cur)), format_thousands(i64::from(max)));
        gauge(&mut y, label, &numbers, style::ratio(cur, max), fill, false);
    }
    for (label, ratio, fill) in [
        ("Base EXP", c.base_exp_percentage(), style::EXP),
        ("Job EXP", c.job_exp_percentage(), style::JOB_EXP),
    ] {
        let pct = format!("{:.1}%", (ratio * 1000.0).floor() * 0.1);
        gauge(&mut y, label, &pct, ratio, fill, true);
    }
    y += 4.0;
    glass::rule(ui, x, y, w);
    y += 10.0;

    // the bag, the points, where you are, the companions: label and value pairs
    let inv = &c.inventory;
    let mut facts: Vec<(&str, String, bool)> = vec![
        ("Zeny", format!("{} z", format_thousands(i64::from(inv.zeny))), false),
        ("Weight", items::weight(inv), inv.is_overweight()),
        ("Stat points", c.status_point.to_string(), false),
        ("Skill points", c.skill_point.to_string(), false),
    ];
    // d44: fame (Blacksmith, Alchemist, Taekwon), the place in the top 10 and a Taekwon Ranker
    // ux: only with points or a place
    if let Some(fame) = fame_short(c, ctx.job_class).filter(|f| f != "0") {
        facts.push(("Fame", fame, false));
    }
    // d47: a Taekwon's mission and its progress (our server tells it after every mission kill)
    if let Some(m) = &c.tk_mission {
        facts.push(("Mission", m.line(), false));
    }
    if let Some(p) = place {
        facts.push((
            "Location",
            // fx3 (rv3 T17): the cell only with Show coordinates
            if nostalre_game::comfort::show_coordinates() {
                format!("{} · {}, {}", place_name(ctx.data, &p.map), p.x, p.y)
            } else {
                place_name(ctx.data, &p.map).to_string()
            },
            false,
        ));
    }
    let mut companions = Vec::new();
    if ctx.pet.gid.is_some() {
        companions.push(format!("{} ({})", ctx.pet.name, IntimacyState::from_value(ctx.pet.intimacy).label()));
    }
    if let Some(h) = ctx.homunculus {
        companions.push(format!("{} Lv {}", h.name, h.level));
    }
    if let Some(m) = ctx.mercenary {
        companions.push(format!("{} Lv {}", m.name, m.level));
    }
    // ux: no "None" / "Autosaving" filler rows
    if !companions.is_empty() {
        facts.push(("Companions", companions.join(", "), false));
    }
    // fy2 (rv4 W7): the tracked quest, in the card's free lower part (the Quests tile is gone: it is a tab)
    if let Some(q) = quest.filter(|q| !q.is_empty()) {
        facts.push(("Quest", q.to_string(), false));
    }
    // pB2: the last forced save this session (leaving the app, focus lost, sleep)
    if let Some(saved) = nostalre_game::save_status::last_saved() {
        facts.push(("Last saved", saved, false));
    }
    let fact_label_w = glass::measure(ui, "Stat points", 1.0) + 16.0;
    // nc: the build's name in small print at the card's foot; the facts stop above it
    let build_h = glass::line(ui, BUILD_SCALE);
    glass::text_right(
        ui,
        card.x + card.w - pad,
        glass::baseline(ui, card.y + card.h - 8.0 - build_h, BUILD_SCALE),
        &nostalre_game::build_info::label(),
        glass::INK_FAINT,
        BUILD_SCALE,
    );
    let mut tapped_fact = None;
    for (label, value, warn) in &facts {
        if y + lh > card.y + card.h - 8.0 - build_h {
            break;
        }
        let baseline = glass::baseline(ui, y, 1.0);
        glass::text(ui, x, baseline, label, glass::INK_SOFT, 1.0);
        let ink = if *warn { glass::WARN } else { glass::INK };
        let room = w - fact_label_w;
        // ta: a value too long for its line (the map's name and cell: "Prontera, Capital of Rune Midgard · 160,...")
        // takes a second line when the card has one, before it is cut
        let rows = if glass::measure_bold(ui, value, 1.0) > room && y + 2.0 * lh + 4.0 <= card.y + card.h - 8.0 - build_h {
            bold_rows(ui, value, room)
        } else {
            vec![value.clone()]
        };
        // fx2 (rv2 F53): unspent points are a chip that opens where they are spent (Character, Skills)
        let chip = match *label {
            "Stat points" if value != "0" => Some((STAT_POINTS_CHIP_ID, 3usize)),
            "Skill points" if value != "0" => Some((SKILL_POINTS_CHIP_ID, 2usize)),
            _ => None,
        };
        if let Some((id, command)) = chip {
            let text = value.clone();
            let cw = (glass::measure_bold(ui, &text, 1.0) + 24.0).ceil();
            let r = Rect::new(x + fact_label_w - 8.0, y - 3.0, cw, lh + 6.0);
            let resp = ui.interact(nostalre_ui::frame::WidgetId(id), ui.touch_hit(r));
            let held = resp.hovered() && ui.ctx.mouse_down;
            glass::tile(ui, r, held);
            glass::text_bold(ui, r.x + 12.0, glass::baseline(ui, y, 1.0), &text, glass::NAVY_BOTTOM, 1.0);
            if resp.clicked() {
                tapped_fact = Some(command);
            }
            y += lh + 6.0;
            continue;
        }
        for (k, row) in rows.iter().take(2).enumerate() {
            let row = glass::fit_bold(ui, row, room, 1.0);
            glass::text_bold(ui, x + fact_label_w, glass::baseline(ui, y + k as f32 * lh, 1.0), &row, ink, 1.0);
        }
        y += rows.len().min(2) as f32 * lh + 4.0;
    }

    // the commands: kRO's icon on a disc over its short name (mh: big, filling the room)
    let mut tapped = tapped_fact;
    // fx2 (rv2 F43): one label size for every tile, the smallest any needs ("Companions" was a step smaller alone)
    let label_scale = tiles
        .iter()
        .zip(&tile_rects)
        .filter_map(|(&(i, _), r)| super::COMMANDS.get(i).map(|c| glass::fit_scale(ui, c.short(), r.w - 10.0, glass::BODY)))
        .fold(glass::BODY, f32::min);
    for (&(i, ref badge), &r) in tiles.iter().zip(&tile_rects) {
        let Some(command) = super::COMMANDS.get(i).copied() else { continue };
        let resp = ui.interact(nostalre_ui::frame::WidgetId(super::CMD_BASE_ID + i as u32), r);
        let held = resp.hovered() && ui.ctx.mouse_down;
        let focused = i == cursor;
        tile(ui, r, command, badge.as_deref(), held || focused, focused && ui.ctx.pad_labels, textures, label_scale);
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    for (&i, &r) in quick.iter().zip(&quick_rects) {
        let Some(command) = super::COMMANDS.get(i).copied() else { continue };
        let resp = ui.interact(nostalre_ui::frame::WidgetId(super::CMD_BASE_ID + i as u32), r);
        let held = resp.hovered() && ui.ctx.mouse_down;
        glass::row(ui, r, held || i == cursor);
        let label = command.label();
        let scale = glass::fit_scale(ui, label, r.w - 16.0, glass::BODY);
        let label = glass::fit_bold(ui, label, r.w - 16.0, scale);
        let lw = glass::measure_bold(ui, &label, scale);
        glass::text_bold(ui, (r.x + (r.w - lw) / 2.0).floor(), glass::baseline_in(ui, r, scale), &label, glass::INK, scale);
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    tapped
}

/// mh: a home tile in `r`: a large glass card, kRO's icon (Scale2x'd, crisp) on a disc, the short name under it in
/// body size, a badge at the top right; `lit` held or the cursor's, `ring` a controller's heavy focus ring
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut UiFrame, r: Rect, command: super::Command, badge: Option<&str>, lit: bool, ring: bool, textures: &mut frame::Textures, scale: f32) {
    use crate::glass;
    let radius = (r.h * 0.16).clamp(10.0, 18.0).floor();
    if ring {
        // seen from the couch: a thick pulsing blue frame (glass::row adds its white edge inside)
        let pulse = 0.8 + 0.2 * (ui.elapsed_secs * 5.0).sin();
        glass::push(ui, glass::rounded(glass::inset(r, -8.0), radius + 8.0, glass::rgba(40, 110, 236, pulse)));
    }
    glass::row(ui, r, lit);
    let label = command.short();
    let lh = glass::line(ui, scale);
    let disc = disc_size(r.w, r.h, lh);
    let top = r.y + ((r.h - disc - lh - 4.0) / 2.0).floor();
    let d = Rect::new((r.x + (r.w - disc) / 2.0).floor(), top, disc, disc);
    // fy2 (rv4 C2, fy3's token): the interface's one icon treatment, the painted set's navy medallion with its gold
    // ring (a held or picked tile's ring glows warmer)
    if lit {
        glass::push(ui, glass::rounded(glass::inset(d, -4.0), disc / 2.0 + 4.0, glass::rgba(255, 214, 120, 0.9)));
    }
    // art (rv4 C2): the painted medallion (kRO's art in the navy disc without the painted art)
    match command.icon() {
        Some(path) => super::command_icon(ui, d, path, textures),
        None => glass::icon_disc(ui, d, None, false),
    }
    let label = glass::fit_bold(ui, label, r.w - 10.0, scale);
    let lw = glass::measure_bold(ui, &label, scale);
    glass::text_bold(ui, (r.x + (r.w - lw) / 2.0).floor(), glass::baseline(ui, d.y + disc + 4.0, scale), &label, glass::INK, scale);
    if let Some(b) = badge {
        badge_pill(ui, r.x + r.w - 6.0, r.y + 6.0, b);
    }
}

/// mh: the Quests tile's badge: the quests whose hunts are all done (back to their NPC), if any
pub(super) fn quests_badge(log: &nostalre_game::quest::QuestLog) -> Option<String> {
    let ready = log
        .quests
        .iter()
        .filter(|q| q.active && !q.objectives.is_empty() && q.objectives.iter().all(|o| o.required > 0 && o.current >= o.required))
        .count();
    (ready > 0).then(|| ready.to_string())
}

/// ux: a small orange pill at a tile's top right (`right`, `top`): the porter's load or trip (mh: mail waiting,
/// quests done)
fn badge_pill(ui: &mut UiFrame, right: f32, top: f32, text: &str) {
    use crate::glass;
    let scale = 0.85;
    let h = (glass::line(ui, scale) + 2.0).ceil();
    let w = (glass::measure_bold(ui, text, scale) + 10.0).max(h).ceil();
    let b = Rect::new(right - w, top, w, h);
    // fy2 (rv4 C1): the one pill (fy3's glass::pill_surface), its alert tone
    glass::pill_surface(ui, b, glass::Tone::Alert, 1.0);
    glass::text_bold(ui, (b.x + 5.0).floor(), glass::baseline_in(ui, b, scale), text, glass::Tone::Alert.ink(), scale);
}

/// ux: the porter's tile line (the client's) as a badge: "Away · back in 30 s" → "30 s", "12 junk · about 340 z" → "12"
pub(super) fn porter_badge(line: &str) -> Option<String> {
    if let Some(rest) = line.strip_prefix("Away · back in ") {
        return Some(rest.to_string());
    }
    let (n, rest) = line.split_once(' ')?;
    (rest.starts_with("junk") && n.parse::<u32>().is_ok()).then(|| n.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_lone_tile_on_the_last_row_when_a_fuller_grid_is_close() {
        for (w, h) in [(560.0, 900.0), (600.0, 1000.0), (1000.0, 520.0)] {
            let c = tile_columns(10, w, h);
            assert_ne!(10 % c, 1, "{w}x{h}: {c} columns leaves one tile alone");
        }
    }
    use super::*;

    /// fx2 (rv2 F17): landscape ten tiles fill 5 + 5 (no holes); upright the grid sits under the card (no gap: the
    /// card takes the height the tiles leave) and the last row's two tiles are centred
    #[test]
    fn the_home_grid_has_no_holes_and_no_gaps() {
        let text = frame::SheetText { header: 52.0, rail_label: 90.0 };
        let land = frame::Sheet::layout(874.0, 402.0, 44.0, text, false, 10);
        let (_, tiles, _) = layout(&land, 10, 3, 200.0);
        let rows: std::collections::BTreeSet<i32> = tiles.iter().map(|r| r.y as i32).collect();
        assert_eq!(rows.len(), 2, "landscape touch: {tiles:?}");
        let up = frame::Sheet::layout(402.0, 874.0, 44.0, text, false, 10);
        let (card, tiles, _) = layout(&up, 10, 3, 200.0);
        assert!((tiles[0].y - (card.y + card.h + up.gap)).abs() < 1.5, "grid right under the card: {card:?} {:?}", tiles[0]);
        assert!(card.h > 200.0, "the card takes the room: {card:?}");
        let cols = tiles.iter().filter(|r| (r.y - tiles[0].y).abs() < 1.0).count();
        let last = &tiles[(10 - 10 % cols) % 10..];
        let (Some(a), Some(b)) = (last.first(), last.last()) else { return };
        let (l, r) = (a.x - up.content.x, up.content.x + up.content.w - (b.x + b.w));
        assert!((l - r).abs() < 3.0, "last row centred: {l} vs {r}");
    }

    fn sheet(w: f32, h: f32) -> frame::Sheet {
        let text = frame::SheetText { header: 52.0, rail_label: 90.0 };
        frame::Sheet::layout(w, h, 44.0, text, true, 6)
    }

    #[test]
    fn the_home_tiles_and_quick_row_fit_beside_the_card_landscape_and_upright() {
        let upright_touch = frame::Sheet::layout(402.0, 874.0, 44.0, frame::SheetText { header: 52.0, rail_label: 90.0 }, false, 6);
        for (w, h, s) in [(874.0, 402.0, None), (956.0, 440.0, None), (402.0, 874.0, None), (402.0, 874.0, Some(upright_touch)), (1366.0, 1024.0, None)] {
            let s = s.unwrap_or_else(|| sheet(w, h));
            for n in [4, 6, 10, 13] {
                let (card, tiles, quick) = layout(&s, n, 3, 200.0);
                // fy2 (rv4 W7): four tiles (no Quests / Journal) stay icon-sized upright too, not squashed
                assert!(tiles.iter().all(|t| t.h >= 0.8 * t.w.min(120.0)), "{w}x{h} {n}: tiles squashed {tiles:?}");
                let all: Vec<Rect> = tiles.iter().chain(&quick).copied().collect();
                for (i, r) in all.iter().enumerate() {
                    assert!(r.x >= s.content.x - 0.5 && r.x + r.w <= s.content.x + s.content.w + 0.5, "{w}x{h} {n}: {i} {r:?}");
                    assert!(r.y >= s.content.y - 0.5 && r.y + r.h <= s.content.y + s.content.h + 0.5, "{w}x{h} {n}: {i} {r:?}");
                    assert!(r.w >= 44.0 && r.h >= 44.0, "{w}x{h} {n}: {i} too small {r:?}");
                    let apart = card.x + card.w <= r.x || r.y >= card.y + card.h;
                    assert!(apart, "{w}x{h}: {i} on the card");
                    for o in &all[i + 1..] {
                        let overlap = r.x < o.x + o.w && o.x < r.x + r.w && r.y < o.y + o.h && o.y < r.y + r.h;
                        assert!(!overlap, "{w}x{h} {n}: {r:?} over {o:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_d_pad_walks_the_home_grid_and_reaches_the_quick_row() {
        let (l, r, u, d) =
            ((true, false, false, false), (false, true, false, false), (false, false, true, false), (false, false, false, true));
        // mh: every size the grid is drawn at: right along a row, down a column, the last row down to the quick row
        for (name, s) in sizes() {
            let (_, tiles, quick) = layout(&s, 13, 3, 200.0);
            let cols = tiles.iter().filter(|t| t.y == tiles[0].y).count();
            let all: Vec<Rect> = tiles.iter().chain(&quick).copied().collect();
            let q = tiles.len();
            assert_eq!(step_grid(&all, 0, r), 1, "{name}");
            assert_eq!(step_grid(&all, 1, l), 0, "{name}");
            assert_eq!(step_grid(&all, 0, d), cols, "{name}");
            assert_eq!(step_grid(&all, cols, u), 0, "{name}");
            if quick[0].x < tiles[0].x {
                // a phone on its side: the quick row stacked at the left, under the card
                assert_eq!(step_grid(&all, q, d), q + 1, "{name}");
                assert_eq!(step_grid(&all, q + 1, d), q + 2, "{name}");
                assert!(step_grid(&all, q + 2, r) < q, "{name}: right from Quit game to a tile");
                assert!(step_grid(&all, 0, l) >= q, "{name}: left from the first tile to the quick row");
            } else {
                assert_eq!(step_grid(&all, cols - 1, r), cols - 1, "{name}: the row's end stays");
                assert!(step_grid(&all, q - 1, d) >= q, "{name}");
                assert!(step_grid(&all, q, u) < q, "{name}");
                assert_eq!(step_grid(&all, q, r), q + 1, "{name}");
                assert_eq!(step_grid(&all, q + 2, d), q + 2, "{name}");
            }
        }
    }

    /// mh: the sizes the tiles come out at (the phone in landscape, the Deck's 1280x800 at 1.35 pixels a point,
    /// upright touch and controller); `cargo test -- --nocapture` prints them
    /// in the UI's units, as the sim and the Linux build log them: the iPhone 18 Pro at UI scale 200% is 1125x603
    /// units on its side (the side insets off), a tap 66; the Deck 1280x800 at 100%, a tap 44 x 1.35
    fn sizes() -> Vec<(&'static str, frame::Sheet)> {
        let text = frame::SheetText { header: 44.0, rail_label: 90.0 };
        let with_hints = |mut s: frame::Sheet| {
            s.reserve_hints(34.0);
            s
        };
        vec![
            ("phone landscape touch", frame::Sheet::layout(1125.0, 603.0, 66.0, text, true, 8)),
            ("phone landscape pad", with_hints(frame::Sheet::layout(1125.0, 603.0, 66.0, text, true, 8))),
            ("deck 1280x800 pad", with_hints(frame::Sheet::layout(1280.0, 800.0, 59.4, text, true, 8))),
            ("deck 1280x800 touch", frame::Sheet::layout(1280.0, 800.0, 59.4, text, true, 8)),
            ("upright touch", frame::Sheet::layout(603.0, 1240.0, 66.0, text, true, 8)),
            ("upright pad", with_hints(frame::Sheet::layout(603.0, 1240.0, 66.0, text, true, 8))),
            // a phone at UI scale 100% (units = points): short enough that the quick row stacks under the card
            ("small phone landscape at 100%", with_hints(frame::Sheet::layout(874.0, 402.0, 44.0, text, true, 8))),
        ]
    }

    #[test]
    fn the_home_tiles_fill_their_room_with_big_icons() {
        for (name, s) in sizes() {
            for n in [10, 13] {
                let (card, tiles, quick) = layout(&s, n, 3, 200.0);
                let cols = tiles.iter().filter(|r| r.y == tiles[0].y).count();
                let t = tiles[0];
                let disc = disc_size(t.w, t.h, 22.0);
                println!("{name} {n}: content {:.0}x{:.0}, card {:.0}x{:.0}, {cols} across, tile {:.0}x{:.0}, disc ~{disc}, quick {:.0}x{:.0}", s.content.w, s.content.h, card.w, card.h, t.w, t.h, quick[0].w, quick[0].h);
                // the grid's last row reaches the quick row (no empty band under it) unless the tiles hit their cap
                let bottom = tiles.iter().map(|r| r.y + r.h).fold(0.0, f32::max);
                let capped = t.h >= (t.w * 1.3).floor() - 0.5;
                let floor = if quick[0].x < tiles[0].x { s.content.y + s.content.h } else { quick[0].y - 2.0 * TILE_GAP };
                assert!(capped || floor - bottom <= 3.0, "{name} {n}: a gap under the tiles {floor} {bottom} {:?}", s.content);
                // a phone on its side with a controller (its hint row under the sheet) is the shortest: three rows
                let least = if name.starts_with("small") { 34.0 } else { 56.0 };
                assert!(disc >= least, "{name} {n}: the icon is small ({disc})");
                assert!(quick[0].h >= 46.0 && quick[0].w >= 88.0, "{name}: the quick row is thumb-sized");
            }
        }
    }

    #[test]
    fn the_home_columns_follow_the_room() {
        // wide and short: five across; upright (narrow and tall): fewer
        assert_eq!(tile_columns(13, 460.0, 230.0), 5);
        let c = tile_columns(13, 360.0, 420.0);
        assert!(c <= 5 && 13 % c != 1, "upright 13 tiles: {c} across");
        assert_eq!(tile_columns(4, 400.0, 200.0), 4);
    }

    #[test]
    fn the_porter_line_becomes_a_badge() {
        assert_eq!(porter_badge("Away · back in 30 s").as_deref(), Some("30 s"));
        assert_eq!(porter_badge("12 junk · about 340 z").as_deref(), Some("12"));
        assert_eq!(porter_badge("No junk marked"), None);
        assert_eq!(porter_badge("Sells your junk"), None);
    }
}

/// ta: `text` broken into lines of bold text at most `max` wide: at its " · " first (the map's cell stays whole),
/// else at spaces (glass::wrap measures the regular face, narrower than the bold one the facts use, so its single line
/// was still cut)
fn bold_rows(ui: &UiFrame, text: &str, max: f32) -> Vec<String> {
    let fits = |t: &str| crate::glass::measure_bold(ui, t, 1.0) <= max;
    let mut rows: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut push = |cur: &mut String, part: &str, sep: &str, rows: &mut Vec<String>| {
        let next = if cur.is_empty() { part.to_string() } else { format!("{cur}{sep}{part}") };
        if !cur.is_empty() && !fits(&next) {
            rows.push(std::mem::replace(cur, part.to_string()));
        } else {
            *cur = next;
        }
    };
    for part in text.split(" · ") {
        if fits(part) {
            push(&mut cur, part, " · ", &mut rows);
        } else {
            for word in part.split(' ') {
                push(&mut cur, word, " ", &mut rows);
            }
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows

}
