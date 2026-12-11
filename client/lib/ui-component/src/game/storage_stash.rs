//! sv: the glass storage's two batch sheets, over the storage like its amount question.
//!
//! - **Stash**: the rules as switches (Cards, Gems and ores, Rare items, Already in storage, Equipment not worn, Marked
//!   "always"), each with how many stacks it would pick, and the preview: every stack that goes, with its rule. What a
//!   rule picked but a guard kept (worn, hotbar, gear set, favourite, marked never, restocked, quest item) and what
//!   the full storage left behind are counted under it. "Stash 37 items" sends them (client stash.rs, one at a time).
//! - **Take all**: the storage's stacks of the kind (and search) shown, into the bag (or the cart) as far as the bag's
//!   kinds and the 90% weight line allow, the stack that would cross it in part.
//!
//! Touch: a switch's row toggles it; the buttons. Controller: Up/Down a rule, X toggles it, A goes, B back.
use crate::glass;
use crate::helper::format::format_thousands;
use nostalre_game::character::Character;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::event::{GameEvent, StashMove};
use nostalre_game::item::Item;
use nostalre_game::stash::{self, Guard, REASONS};
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const CANCEL_ID: WidgetId = WidgetId(15620);
const GO_ID: WidgetId = WidgetId(15621);
const SCROLL: (WidgetId, WidgetId) = (WidgetId(15622), WidgetId(15623));
const RULE_BASE: u32 = 15624; // 15624..15629
const ROW_BASE: u32 = 15630; // 15630..15659
const MAX_ROWS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SheetKind {
    Stash,
    Take,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sheet {
    pub kind: SheetKind,
    /// The controller's rule (Stash)
    pub focus: usize,
    pub offset: usize,
}

impl Sheet {
    pub(crate) fn new(kind: SheetKind) -> Self {
        Self { kind, focus: 0, offset: 0 }
    }
}

/// What the sheet would do, as it now stands
#[derive(Debug, Clone, Default)]
pub(crate) struct Prepared {
    pub lines: Vec<stash::Line>,
    pub moves: Vec<StashMove>,
    /// The muted line under the preview (what stayed and why)
    pub note: String,
    pub would: [usize; 6],
    pub items: i64,
}

/// The kept stacks counted by why: "2 worn, 1 on the hotbar"
fn kept_note(kept: &[(u32, Guard)]) -> String {
    let order = [Guard::Worn, Guard::Hotbar, Guard::GearSet, Guard::Favourite, Guard::Never, Guard::Restock, Guard::Quest];
    order
        .iter()
        .filter_map(|g| {
            let n = kept.iter().filter(|(_, k)| k == g).count();
            (n > 0).then(|| format!("{n} {}", g.label()))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The Stash's plan for the bag (or the cart, `cart`)
pub(crate) fn prepare_stash(c: &Character, cart: bool) -> Prepared {
    let guild = c.storage.guild;
    let source = if cart { c.cart.all_items() } else { c.inventory.all_items() };
    let plan = stash::plan(source, c.storage.all_items(), c.storage.free(), &c.stash, &stash::Keep::of(c), |i| stash::db_facts(i, guild));
    let mut notes = Vec::new();
    let kept = kept_note(&plan.kept);
    if !kept.is_empty() {
        // ul: "3 kept (2 worn, 1 Never)" (was "Kept: 2 worn, 1 marked never")
        // one reason alone needs no count of its own: "1 kept (favourite)"
        let why = if kept.matches(", ").count() == 0 { kept.split_once(' ').map_or(kept.clone(), |(_, w)| w.to_string()) } else { kept };
        notes.push(format!("{} kept ({why})", plan.kept.len()));
    }
    if plan.no_room > 0 {
        notes.push(format!("{} left: the storage is full", plan.no_room));
    }
    Prepared {
        moves: plan.lines.iter().map(|l| StashMove { withdraw: false, cart, index: l.index, item_id: l.item_id, count: l.count }).collect(),
        items: plan.items(),
        lines: plan.lines,
        note: notes.join(" · "),
        would: plan.would,
    }
}

/// Take all: `listed` (the storage's stacks shown) into the bag or the cart
pub(crate) fn prepare_take(c: &Character, cart: bool, listed: &[&Item]) -> Prepared {
    let wanted: Vec<(&Item, i64)> = listed.iter().map(|i| (*i, i64::from(i.count))).collect();
    let (room, carried) = if cart {
        let k = &c.cart;
        let room = stash::Room {
            weight: i64::from(k.weight),
            max_weight: i64::from(k.max_weight),
            kinds: k.all_items().iter().filter(|i| i.count > 0).count(),
            max_kinds: usize::try_from(k.max_count.max(0)).unwrap_or(0).max(1),
            line_percent: 100,
        };
        (room, k.all_items())
    } else {
        (stash::Room::of_bag(&c.inventory, stash::MAJOR_OVERWEIGHT_PERCENT), c.inventory.all_items())
    };
    let plan = stash::take(&wanted, carried, room, stash::unit_weight);
    let note = if plan.left > 0 {
        let why = if cart { "the cart is full" } else { "the bag is full or would reach 90% weight" };
        format!("{} left in the storage: {why}", plan.left)
    } else {
        String::new()
    };
    let items = plan.lines.iter().map(|l| i64::from(l.count)).sum();
    Prepared {
        moves: plan.lines.iter().map(|l| StashMove { withdraw: true, cart, index: l.index, item_id: l.item_id, count: l.count }).collect(),
        lines: plan.lines,
        note,
        would: [0; 6],
        items,
    }
}

/// The sheet's keys: Up/Down the rule, X (`toggle`) toggles it, Enter goes. Returns the events and whether the
/// sheet is done
pub(crate) fn keys(sheet: &mut Sheet, c: &Character, p: &Prepared, up: bool, down: bool, toggle: bool, enter: bool) -> (Vec<GameEvent>, bool) {
    let mut events = Vec::new();
    if sheet.kind == SheetKind::Stash {
        let n = REASONS.len();
        if up {
            sheet.focus = (sheet.focus + n - 1) % n;
        }
        if down {
            sheet.focus = (sheet.focus + 1) % n;
        }
        if toggle {
            let mut rules = c.stash.rules;
            REASONS[sheet.focus.min(n - 1)].toggle(&mut rules);
            events.push(GameEvent::StashRulesChanged { rules });
        }
    } else if up {
        sheet.offset = sheet.offset.saturating_sub(1);
    } else if down {
        sheet.offset += 1;
    }
    if enter && !p.moves.is_empty() {
        events.push(go(sheet.kind, p));
        return (events, true);
    }
    (events, false)
}

fn go(kind: SheetKind, p: &Prepared) -> GameEvent {
    let label = match kind {
        SheetKind::Stash => "Stashed",
        SheetKind::Take => "Took",
    };
    GameEvent::StashMoves { moves: p.moves.clone(), label }
}

/// The verb on the go button: "Stash 37 items"
/// fx2 (rv2 F55): whether `n` rule rows `row_h` tall (and their gaps) fit `room` in one column
pub(crate) fn rules_fit_beside(room: f32, row_h: f32, n: usize) -> bool {
    n as f32 * (row_h + 6.0) - 6.0 <= room
}

pub(crate) fn go_label(kind: SheetKind, items: i64) -> String {
    let verb = match kind {
        SheetKind::Stash => "Stash",
        SheetKind::Take => "Take",
    };
    match items {
        0 => format!("{verb}: nothing"),
        1 => format!("{verb} 1 item"),
        n => format!("{verb} {} items", format_thousands(n)),
    }
}

/// Draws the sheet over `over` (the storage sheet). Returns the events and whether it is done
pub(crate) fn build(ui: &mut UiFrame, data: &nostalre_game::data_table::DataTable, c: &Character, over: Rect, touch: f32, sheet: &mut Sheet, p: &Prepared, cart: bool) -> (Vec<GameEvent>, bool) {
    let mut events = Vec::new();
    let mut done = false;
    glass::push(ui, glass::rounded(over, 18.0, glass::rgba(10, 16, 34, 0.32)));
    let w = (over.w - 24.0).min(980.0);
    let h = over.h - 20.0;
    let r = glass::centred(over.x + over.w / 2.0, over.y + over.h / 2.0, w, h);
    let title = match (sheet.kind, cart) {
        (SheetKind::Stash, false) => "Stash from your bag",
        (SheetKind::Stash, true) => "Stash from the cart",
        (SheetKind::Take, false) => "Take all into your bag",
        (SheetKind::Take, true) => "Take all into the cart",
    };
    let body = glass::sheet(ui, r, title);
    let pad = 14.0;
    let pad_mode = ui.ctx.pad_labels;
    let foot = touch;
    let bottom = r.y + r.h - pad - foot;
    let mut list_top = body.y + pad;
    let mut list_x = r.x + pad;
    let mut list_w = r.w - 2.0 * pad;

    // the rules (Stash): beside the preview when wide, two columns over it when narrow
    if sheet.kind == SheetKind::Stash {
        // fx2 (rv2 F55): the rule rows a touch target tall (they were 38 pt): beside the preview while six fit, else
        // two columns over it
        let touch_row = touch.max(44.0);
        let wide = r.w >= 700.0 && rules_fit_beside(bottom - 10.0 - body.y - pad, touch_row, REASONS.len());
        let cols = if wide { 1 } else { 2 };
        let rule_w = if wide { (r.w * 0.38).floor() } else { ((r.w - 2.0 * pad - 8.0) / 2.0).floor() };
        let rows_n = REASONS.len().div_ceil(cols) as f32;
        // the switches share the height above the buttons (wide) or take at most half of it (narrow)
        let room = if wide { bottom - 10.0 - body.y - pad } else { (bottom - body.y - pad) * 0.5 };
        let rule_h = ((room / rows_n) - 6.0).min(touch_row * 1.2).max(touch_row).floor();
        for (k, reason) in REASONS.iter().enumerate() {
            let (col, row) = (k % cols, k / cols);
            let rr = Rect::new(r.x + pad + col as f32 * (rule_w + 8.0), body.y + pad + row as f32 * (rule_h + 6.0), rule_w, rule_h);
            let on = reason.on(&c.stash.rules);
            let resp = ui.interact(WidgetId(RULE_BASE + k as u32), rr);
            glass::row(ui, rr, pad_mode && sheet.focus == k);
            let sw = Rect::new(rr.x + 10.0, rr.y + (rr.h - 26.0) / 2.0, 46.0, 26.0);
            glass::switch(ui, sw, on);
            let count = p.would[k];
            let right = if count > 0 { count.to_string() } else { String::new() };
            let base = glass::baseline_in(ui, rr, 1.0);
            glass::text_right(ui, rr.x + rr.w - 12.0, base, &right, if on { glass::INK } else { glass::INK_FAINT }, 1.0);
            let label = glass::fit_bold(ui, reason.label(), rr.w - 76.0 - glass::measure(ui, &right, 1.0) - 12.0, 1.0);
            glass::text_bold(ui, sw.x + sw.w + 10.0, base, &label, if on { glass::INK } else { glass::INK_SOFT }, 1.0);
            if resp.clicked() {
                sheet.focus = k;
                let mut rules = c.stash.rules;
                reason.toggle(&mut rules);
                events.push(GameEvent::StashRulesChanged { rules });
            }
        }
        let rows = REASONS.len().div_ceil(cols);
        if wide {
            list_x = r.x + pad + rule_w + 14.0;
            list_w = r.x + r.w - pad - list_x;
        } else {
            list_top = body.y + pad + rows as f32 * (rule_h + 6.0) + 4.0;
        }
    }

    // the preview
    let note_h = if p.note.is_empty() { 0.0 } else { glass::line(ui, 0.9) + 6.0 };
    let area = Rect::new(list_x, list_top, list_w, (bottom - 10.0 - note_h - list_top).max(touch));
    glass::face(ui, glass::inset(area, -4.0), 12.0);
    let source: &[Item] = match (sheet.kind, cart) {
        (SheetKind::Stash, false) => c.inventory.all_items(),
        (SheetKind::Stash, true) => c.cart.all_items(),
        (SheetKind::Take, _) => c.storage.all_items(),
    };
    let row_h = (touch * 0.9).max(40.0).floor();
    let gap = 6.0;
    let fit = (((area.h + gap) / (row_h + gap)).floor() as usize).clamp(1, MAX_ROWS);
    // fx2 (rv2 F12): the thin bar's room on touch (no arrows)
    let gutter = glass::list_gutter(ui);
    sheet.offset = glass::scroll(ui, SCROLL, area, gutter, (sheet.offset, fit, p.lines.len()));
    let row_w = if p.lines.len() > fit { area.w - gutter - 8.0 } else { area.w };
    for slot in 0..fit {
        let i = sheet.offset + slot;
        let Some(line) = p.lines.get(i) else { break };
        let Some(item) = source.iter().find(|it| it.index == line.index && it.item_id == line.item_id) else { continue };
        let rr = Rect::new(area.x, area.y + slot as f32 * (row_h + gap), row_w, row_h);
        let resp = ui.interact(WidgetId(ROW_BASE + slot as u32), rr);
        glass::row(ui, rr, false);
        let ic = (row_h - 10.0).min(32.0).floor();
        let tile = Rect::new(rr.x + 6.0, rr.y + ((row_h - ic) / 2.0).floor(), ic, ic);
        if let Some(path) = item.icon_path() {
            glass::image(ui, tile, TextureRef::Named(path.into()), [1.0; 4]);
        }
        let count = if line.count > 1 || line.count < item.count { format!("× {}", format_thousands(i64::from(line.count))) } else { String::new() };
        let tag = line.reason.map(|r| r.tag()).unwrap_or("");
        let base = glass::baseline_in(ui, rr, 1.0);
        let mut right = rr.x + rr.w - 10.0;
        if !count.is_empty() {
            glass::text_right(ui, right, base, &count, glass::INK, 1.0);
            right -= glass::measure(ui, &count, 1.0) + 10.0;
        }
        if !tag.is_empty() {
            let tw = (glass::measure_bold(ui, tag, 0.75) + 14.0).ceil();
            let th = (glass::line(ui, 0.75) + 6.0).ceil();
            let tr = Rect::new(right - tw, rr.y + (rr.h - th) / 2.0, tw, th);
            glass::push(ui, glass::rounded(tr, th / 2.0, glass::rgba(70, 102, 168, 0.16)));
            glass::text_bold(ui, tr.x + 7.0, glass::baseline_in(ui, tr, 0.75), tag, glass::NAVY_BOTTOM, 0.75);
            right = tr.x - 8.0;
        }
        let name = format_equipment_display_name(item, data.item_slot_count.as_ref(), data.card_name.as_ref(), &c.char_names);
        let x = tile.x + tile.w + 10.0;
        let name = glass::fit(ui, &name, right - x, 1.0);
        glass::text(ui, x, base, &name, glass::INK, 1.0);
        if resp.right_clicked() {
            events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
        }
    }
    if p.lines.is_empty() {
        let empty = match sheet.kind {
            SheetKind::Stash => "Nothing in the bag matches the rules that are on.",
            SheetKind::Take => "Nothing here to take.",
        };
        glass::text(ui, area.x + 12.0, glass::baseline(ui, area.y + 12.0, glass::BODY), empty, glass::INK_FAINT, glass::BODY);
    }
    if !p.note.is_empty() {
        let note = glass::fit(ui, &p.note, list_w, 0.9);
        glass::text(ui, list_x, glass::baseline(ui, area.y + area.h + 6.0, 0.9), &note, glass::INK_SOFT, 0.9);
    }

    // the buttons
    let bw = (r.w * 0.3).clamp(150.0, 300.0).floor();
    let cancel = Rect::new(r.x + pad, bottom, (bw * 0.7).floor(), foot);
    // narrow (upright): the go button takes the rest of the row, so "Stash 37 items" reads whole
    let ok_w = if r.w < 700.0 { r.w - 2.0 * pad - cancel.w - 12.0 } else { bw };
    let ok = Rect::new(r.x + r.w - pad - ok_w, bottom, ok_w, foot);
    // fx2 (rv2 F55): the button counts the lines listed (5 lines, not their 50 units)
    let label = go_label(sheet.kind, p.lines.len() as i64);
    if glass::button(ui, CANCEL_ID, cancel, if pad_mode { "" } else { "Cancel" }, glass::Kind::Secondary) {
        done = true;
    }
    if glass::button_enabled(ui, GO_ID, ok, if pad_mode { "" } else { &label }, glass::Kind::Primary, !p.moves.is_empty()) && !done {
        events.push(go(sheet.kind, p));
        done = true;
    }
    if pad_mode {
        use crate::pad_glyph::{PadGlyph, PadStyle, button_label};
        button_label(ui, PadStyle::Xbox, PadGlyph::B, cancel, "Cancel", glass::INK, glass::BODY);
        button_label(ui, PadStyle::Xbox, PadGlyph::A, ok, &label, glass::WHITE, glass::BODY);
        if sheet.kind == SheetKind::Stash {
            crate::pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::Up, PadGlyph::Down], cancel.x + cancel.w + 18.0, cancel.y + cancel.h / 2.0, 18.0, "Rule", glass::INK_SOFT, 0.85, 1.0);
            crate::pad_glyph::hint(ui, PadStyle::Xbox, &[PadGlyph::X], cancel.x + cancel.w + 130.0, cancel.y + cancel.h / 2.0, 18.0, "On/off", glass::INK_SOFT, 0.85, 1.0);
        }
    }
    (events, done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::enums::item::ItemType;

    fn item(index: u16, item_id: u32, item_type: ItemType, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: format!("item {item_id}"),
            resource_name: None,
        }
    }

    fn at_storage() -> Character {
        let mut c = Character::new();
        c.inventory.add_item(item(2, 501, ItemType::Healing, 30));
        c.inventory.add_item(item(3, 4001, ItemType::Card, 2));
        c.inventory.add_item(item(4, 717, ItemType::Etc, 9));
        c.inventory.add_item(item(5, 909, ItemType::Etc, 25));
        c.inventory.max_weight = 10_000;
        c.storage.open_with_pending(1, 600);
        c.storage.add_item(item(0, 909, ItemType::Etc, 12));
        c
    }

    #[test]
    fn the_stash_sheet_previews_and_sends_deposits_and_x_toggles_a_rule() {
        let c = at_storage();
        let p = prepare_stash(&c, false);
        assert_eq!(p.lines.iter().map(|l| l.item_id).collect::<Vec<_>>(), vec![4001, 717, 909]);
        assert_eq!(p.items, 2 + 9 + 25);
        assert_eq!(go_label(SheetKind::Stash, p.lines.len() as i64), "Stash 3 items");
        assert!(rules_fit_beside(400.0, 60.0, 6) && !rules_fit_beside(356.0, 66.0, 6));
        let mut s = Sheet::new(SheetKind::Stash);
        let (events, done) = keys(&mut s, &c, &p, false, false, true, false);
        assert!(!done);
        assert!(matches!(events.as_slice(), [GameEvent::StashRulesChanged { rules }] if !rules.cards));
        let (events, done) = keys(&mut s, &c, &p, false, true, false, true);
        assert!(done);
        assert_eq!(s.focus, 1);
        let [GameEvent::StashMoves { moves, label }] = events.as_slice() else { panic!("{events:?}") };
        assert_eq!(*label, "Stashed");
        assert_eq!(moves.len(), 3);
        assert!(moves.iter().all(|m| !m.withdraw && !m.cart));
    }

    #[test]
    fn a_favourite_is_kept_and_said_so() {
        let mut c = at_storage();
        c.bag.favourites.insert(4001);
        let p = prepare_stash(&c, false);
        assert!(!p.lines.iter().any(|l| l.item_id == 4001));
        assert_eq!(p.note, "1 kept (favourite)");
    }

    #[test]
    fn take_all_withdraws_what_is_listed() {
        let mut c = at_storage();
        c.inventory.weight = 9_500;
        let stored: Vec<&Item> = c.storage.all_items().iter().collect();
        let p = prepare_take(&c, false, &stored);
        // without the item db a Jellopy weighs nothing here: all 12 come
        assert_eq!(p.items, 12);
        assert!(p.moves.iter().all(|m| m.withdraw));
        assert_eq!(go_label(SheetKind::Take, 0), "Take: nothing");
    }
}
