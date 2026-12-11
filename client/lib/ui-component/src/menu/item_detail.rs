//! The picked item, as Items and Equipment show it: its art, name and kind, its card slots, its description.
//! Also the item pieces both screens draw in their lists: its icon and full name.
use super::CARD_BASE_ID;
use super::frame::{self, NOT_APPRAISED, ScrolledText, Textures};
use crate::hud::style;
use nostalre_game::char_name::CharNameCache;
use nostalre_game::data_table::DataTable;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::event::GameEvent;
use nostalre_game::item::{Item, ItemType};
use nostalre_ui::draw::strip_color_codes;
use nostalre_ui::frame::{Response, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The item's art (`collection/`, 75 by 100 in kRO's data)
const ART_W: f32 = 75.0;
const ART_H: f32 = 100.0;
const ART_PAD: f32 = 6.0;
const CARD: f32 = 30.0;
const CARD_GAP: f32 = 6.0;
const CARD_ICON: f32 = 24.0;
/// An empty card in a slot (rAthena's `card[i]` reads 0; kRO also marks 0xffff)
const SLOT_EMPTY: u32 = 0xffff;
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

fn type_label(t: ItemType) -> &'static str {
    match t {
        ItemType::Healing => "Healing",
        ItemType::Usable | ItemType::DelayConsume => "Usable",
        ItemType::Cash => "Cash item",
        ItemType::Armor => "Armour",
        ItemType::Weapon => "Weapon",
        ItemType::Card => "Card",
        ItemType::PetEgg => "Pet egg",
        ItemType::PetArmor => "Pet armour",
        ItemType::Ammo => "Ammunition",
        ItemType::ShadowGear => "Shadow gear",
        ItemType::Etc | ItemType::Unknown | ItemType::Unknown2 | ItemType::Max => "Etc",
    }
}

/// fx2 (rv2 F48): what an item is, for its pane's second line: a piece of gear by where it goes ("Upper headgear",
/// "Shield", "Two-handed weapon"), not its database type (a hat was "Armour"); anything else by its type
pub(super) fn kind_label(item: &Item) -> String {
    if matches!(item.item_type, ItemType::Armor | ItemType::Weapon) && item.location != 0 {
        let label = nostalre_game::item_db::eqp::label(item.location);
        return match label {
            "Two-handed" => "Two-handed weapon".to_string(),
            "Equipment" => type_label(item.item_type).to_string(),
            l if l.ends_with(" head") => format!("{l}gear"),
            l => l.to_string(),
        };
    }
    type_label(item.item_type).to_string()
}

/// An item's full name: refine, slots, cards, maker
pub(super) fn display_name(data: &DataTable, producers: &CharNameCache, item: &Item) -> String {
    format_equipment_display_name(
        item,
        data.item_slot_count.as_ref(),
        data.card_name.as_ref(),
        producers,
    )
}

/// An item's icon, greyed while it is not appraised
pub(super) fn icon(ui: &mut UiFrame, item: &Item, r: Rect) {
    if let Some(path) = item.icon_path() {
        frame::image(ui, r, path, tint(item));
    }
}

fn tint(item: &Item) -> [f32; 4] {
    if item.is_identified {
        WHITE
    } else {
        NOT_APPRAISED
    }
}

/// What the panel shows of one item, worked out when the picked item (or its refine, cards, appraisal) changes
struct Shown {
    key: u64,
    name_rows: Vec<String>,
    art: Option<String>,
}

#[derive(Default)]
pub(super) struct ItemDetail {
    shown: Option<Shown>,
    about: ScrolledText,
    /// iOS: the description wrapped for the glass pane (for which item, how wide), and its first line in sight
    glass: Option<(u64, u32)>,
    /// st: with the item's sets (worn pieces lit) after the description
    glass_lines: Vec<(String, [f32; 4])>,
    glass_sets: Option<Vec<(usize, usize)>>,
    glass_offset: usize,
}

/// What a shown item's text depends on
fn key(item: &Item) -> u64 {
    let mut h = DefaultHasher::new();
    (
        item.index,
        item.item_id,
        item.is_identified,
        item.refining_level,
        item.slot,
    )
        .hash(&mut h);
    h.finish()
}

impl ItemDetail {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        data: &DataTable,
        producers: &CharNameCache,
        item: &Item,
        area: Rect,
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
    ) {
        let line = style::line(ui);
        let box_w = ART_W + 2.0 * ART_PAD;
        let box_h = ART_H + 2.0 * ART_PAD;
        let tx = area.x + box_w + 16.0;
        let tw = (area.x + area.w - tx).max(0.0);
        let key = key(item);
        if self.shown.as_ref().is_none_or(|s| s.key != key) {
            let name = display_name(data, producers, item);
            let art = item
                .resource_name
                .as_ref()
                .map(|n| nostalre_resources::ui::collection::named(n));
            if let Some(path) = &art {
                textures.want(path);
            }
            self.shown = Some(Shown {
                key,
                name_rows: style::wrap(ui, &name, tw).into_iter().take(2).collect(),
                art,
            });
        }
        let Some(shown) = &self.shown else {
            return;
        };

        style::slot(ui, Rect::new(area.x, area.y, box_w, box_h), false);
        if let Some(path) = &shown.art {
            let art = Rect::new(area.x + ART_PAD, area.y + ART_PAD, ART_W, ART_H);
            frame::image(ui, art, path.clone(), tint(item));
        }
        let mut y = area.y;
        for row in &shown.name_rows {
            style::text_bold(ui, tx, style::baseline(ui, y), row, style::TEXT);
            y += line;
        }
        let kind = if !item.is_identified {
            "Not appraised".to_string()
        } else if item.is_damaged {
            "Damaged".to_string()
        } else {
            kind_label(item)
        };
        style::text(ui, tx, style::baseline(ui, y + 2.0), &kind, style::DIM);
        y += line + 10.0;
        cards(ui, data, item, tx, y, textures, events);

        let y = area.y + box_h + 14.0;
        style::rule(ui, area.x, y, area.w);
        let text = Rect::new(area.x, y + 12.0, area.w, area.y + area.h - y - 12.0);
        self.about.build(ui, key, text, || {
            strip_color_codes(&crate::item_text::description_lines(data, item.item_id, item.is_identified, item.item_type).join("\n"))
        });
    }
}

impl ItemDetail {
    /// iOS: the picked item on the glass pane `pane` (its warm face drawn by the screen): the game's icon large in
    /// a gold ring, the name, its kind, the card slots as tiles (a tap shows the card), the description wrapped,
    /// with round arrows while it runs longer than the pane
    #[allow(clippy::too_many_arguments)]
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        data: &DataTable,
        producers: &CharNameCache,
        item: &Item,
        pane: Rect,
        textures: &mut Textures,
        events: &mut Vec<GameEvent>,
        (junk, fav, mark, notes): (JunkPill, bool, &str, &str),
        worn: &[u32],
    ) {
        use crate::glass;
        let touch = ui.touch_min().max(44.0).ceil();
        let pad = 16.0;
        let key = key(item);
        let cx = pane.x + pane.w / 2.0;
        let size = (pane.h * 0.23).clamp(70.0, 124.0).floor();
        // s111: the item's picture (its collection art, a card's illustration) on a warm face, 3 by 4, as tall as the
        // old medallion and a little more; the icon on the medallion when the game has no picture for it
        let art_h = (size * 1.2).floor();
        let art_w = (art_h * 0.75).floor();
        let paths = crate::art::candidates(data, item);
        for p in &paths {
            textures.want(p);
        }
        if let Some(path) = item.icon_path() {
            textures.want(&path);
        }
        let ring = match crate::art::pick(&paths) {
            crate::art::Picked::Art(path) => {
                let face = glass::centred(cx, pane.y + pad + art_h / 2.0, art_w + 12.0, art_h + 12.0);
                glass::push(ui, glass::rounded(glass::inset(face, -1.5), 13.5, glass::GOLD_LIGHT));
                glass::face(ui, face, 12.0);
                glass::image(ui, glass::centred_in(face, art_w, art_h), nostalre_ui::draw::TextureRef::Named(path.to_string().into()), tint(item));
                // a card's illustration: a tap shows it whole
                if crate::art::is_illustration(path) && ui.interact(super::ART_ID, face).clicked() {
                    events.push(GameEvent::ShowCardIllustration { item_id: item.item_id });
                }
                face
            }
            picked => {
                let ring = glass::centred(cx, pane.y + pad + size / 2.0, size, size);
                glass::medallion(ui, ring);
                if picked == crate::art::Picked::Icon
                    && let Some(path) = item.icon_path()
                {
                    let s = frame::icon_fit(size);
                    glass::image(ui, glass::centred_in(ring, s, s), nostalre_ui::draw::TextureRef::Named(path.into()), tint(item));
                }
                ring
            }
        };
        // d26 (touch): equipment: a Compare pill on the pane's corner opens the item's sheet, which compares it with
        // what is worn (as holding the item does)
        if !ui.ctx.pad_labels && crate::compare::applies(item) {
            let label = "Compare";
            let w = (glass::measure_bold(ui, label, 0.9) + 28.0).ceil();
            let h = (glass::line(ui, 0.9) + 12.0).ceil();
            let r = Rect::new(pane.x + pane.w - w - 10.0, pane.y + 10.0, w, h);
            let hit = ui.touch_hit(r);
            let resp = ui.interact(super::COMPARE_ID, hit);
            glass::push(ui, glass::rounded(r, h / 2.0, glass::GOLD_LIGHT));
            glass::push(ui, glass::rounded_grad(glass::inset(r, 1.5), h / 2.0 - 1.5, glass::NAVY_TOP, glass::NAVY_BOTTOM));
            glass::text_centered(ui, r.x + r.w / 2.0, glass::baseline_in(ui, r, 0.9), label, glass::WHITE, 0.9);
            if resp.clicked() {
                events.push(GameEvent::ShowItemInfoDirect { item: Box::new(item.clone()) });
            }
        }
        let mut y = ring.y + ring.h + 8.0;
        let name = display_name(data, producers, item);
        let rows = glass::wrap(ui, &name, pane.w - 2.0 * pad, glass::TITLE);
        let rows: Vec<String> = if rows.len() > 2 {
            vec![rows[0].clone(), glass::fit(ui, &rows[1..].join(" "), pane.w - 2.0 * pad, glass::TITLE)]
        } else {
            rows
        };
        for row in &rows {
            let w = glass::measure_bold(ui, row, glass::TITLE);
            glass::text_bold(ui, (cx - w / 2.0).floor(), glass::baseline(ui, y, glass::TITLE), row, glass::INK, glass::TITLE);
            y += glass::line(ui, glass::TITLE);
        }
        let kind = if !item.is_identified {
            "Not appraised".to_string()
        } else if item.is_damaged {
            "Damaged".to_string()
        } else if item.count > 1 {
            format!("{} · {} in your bag", kind_label(item), item.count)
        } else {
            kind_label(item)
        };
        let color = if item.is_damaged { glass::WARN } else { glass::INK_SOFT };
        glass::text_centered(ui, cx, glass::baseline(ui, y, 1.0), &kind, color, 1.0);
        y += glass::line(ui, 1.0) + 6.0;
        // fx2 (rv2 F44): the cell's marks in words ("E: worn · On your hotbar")
        if !notes.is_empty() {
            let line = glass::fit(ui, notes, pane.w - 2.0 * pad, 0.85);
            glass::text_centered(ui, cx, glass::baseline(ui, y, 0.85), &line, glass::INK_SOFT, 0.85);
            y += glass::line(ui, 0.85) + 6.0;
        }

        // fx2 (rv2 F23): the item's marks as one row of standard toggle chips under its name (they were 20-pt pills
        // in the corner): Favourite (mH-1), Junk (sg: marked / a rule's / never; a tap walks junk, never, back to
        // the rules), the stash mark (sv: auto, always, never, restock); lit when set. A controller's L3 walks them
        // (the chips show where it is); a finger taps them
        {
            let chip_h = (touch * 0.8).floor();
            let cgap = 8.0;
            let cw = ((pane.w - 2.0 * pad - 2.0 * cgap) / 3.0).floor();
            let junk_on = matches!(junk, JunkPill::Marked | JunkPill::Auto);
            let stash_on = mark != nostalre_game::stash::Mark::Rules.label();
            let chips: [(WidgetId, &str, bool); 3] = [
                (super::FAV_ID, "Favourite", fav),
                (super::JUNK_ID, junk.label(), junk_on),
                (super::STASH_MARK_ID, mark, stash_on),
            ];
            let finger = !ui.ctx.pad_labels;
            for (k, (id, label, on)) in chips.iter().enumerate() {
                let r = Rect::new(pane.x + pad + k as f32 * (cw + cgap), y, cw, chip_h);
                let tapped = if finger { glass::tab_capped(ui, *id, r, label, *on, 0.92) } else {
                    glass::tab_face(ui, r, label, *on, 0.92);
                    false
                };
                if tapped {
                    events.extend(match k {
                        0 => vec![GameEvent::FavouriteToggled { item_id: item.item_id }],
                        1 => junk.tap(item.item_id),
                        _ => vec![GameEvent::StashMarkCycled { item_id: item.item_id }],
                    });
                }
            }
            y += chip_h + 8.0;
        }

        // the card slots
        let slots = if item.is_equipment() && item.producer_char_id().is_none() {
            data.item_slot_count.as_ref().map_or(0, |t| t.get_slot_count(item.item_id)) as usize
        } else {
            0
        }
        .min(item.slot.len());
        if slots > 0 {
            let cs = touch;
            let cgap = 8.0;
            let total = slots as f32 * cs + (slots as f32 - 1.0) * cgap;
            let mut x = (cx - total / 2.0).floor();
            for i in 0..slots {
                let r = Rect::new(x, y, cs, cs);
                let resp = ui.interact(WidgetId(CARD_BASE_ID + i as u32), r);
                glass::tile(ui, r, false);
                let card = item.slot[i];
                if card != 0 && card != SLOT_EMPTY {
                    if let Some(path) = data.item_icon_path(card) {
                        textures.want(&path);
                        let s = frame::icon_fit(cs);
                        glass::image(ui, glass::centred_in(r, s, s), nostalre_ui::draw::TextureRef::Named(path.into()), WHITE);
                    }
                    if resp.clicked() || resp.right_clicked() {
                        events.push(GameEvent::ShowCardInfo { item_id: card });
                    }
                } else {
                    crate::bag_view::socket(ui, r);
                }
                x += cs + cgap;
            }
            y += cs + 8.0;
        }

        // the description
        glass::rule(ui, pane.x + pad, y, pane.w - 2.0 * pad);
        y += 8.0;
        // fx2 (rv2 F23): jx's drop lookup as a text link under the description (it was a blue pill used nowhere else)
        let mut bottom = pane.y + pane.h;
        if !ui.ctx.pad_labels && crate::game::item_info_window::droppable(item.item_id) {
            let lh = glass::line(ui, 1.0);
            let link = Rect::new(pane.x + pad, bottom - lh - 4.0, pane.w - 2.0 * pad, lh + 4.0);
            if link.y - y > 2.0 * lh {
                let label = "Where it drops";
                let w = glass::measure_bold(ui, label, 1.0);
                let r = Rect::new(link.x, link.y, w + 22.0, link.h);
                let resp = ui.interact(super::DROPS_ID, ui.touch_hit(r));
                glass::text_bold(ui, link.x, glass::baseline_in(ui, link, 1.0), label, glass::BLUE_BOTTOM, 1.0);
                glass::chevron(ui, link.x + w + 12.0, link.y + link.h / 2.0, 1.0, 0.0, (lh * 0.22).floor(), glass::BLUE_BOTTOM);
                if resp.clicked() {
                    events.push(GameEvent::DropLookup { item_id: item.item_id });
                }
                bottom = link.y - 4.0;
            }
        }
        let text = Rect::new(pane.x + pad, y, pane.w - 2.0 * pad, bottom - y);
        if text.h < glass::line(ui, 1.0) {
            return;
        }
        // ul (X10): the pane's thin bar, not a column of arrows
        let width = (text.w - glass::PANE_BAR - 6.0).max(40.0);
        // st: the item's equipment sets (and a card's card sets), wrapped again as pieces go on and off
        let sets = if item.is_equipment() || item.is_card() { crate::item_sets::sets(data, item.item_id, worn) } else { Vec::new() };
        let sets_key = crate::item_sets::key(&sets);
        if self.glass != Some((key, width as u32)) || self.glass_sets.as_ref() != Some(&sets_key) {
            let same_item = self.glass == Some((key, width as u32));
            self.glass = Some((key, width as u32));
            self.glass_sets = Some(sets_key);
            // pB2 (TODO 28): a generated description where the client's says nothing ("...")
            let about = strip_color_codes(
                &crate::item_text::description_lines(data, item.item_id, item.is_identified, item.item_type).join("\n"),
            );
            let wrap = |l: &str, colour: [f32; 4]| -> Vec<(String, [f32; 4])> {
                let w = glass::wrap(ui, l, width, 1.0);
                if w.is_empty() { vec![(String::new(), colour)] } else { w.into_iter().map(|r| (r, colour)).collect() }
            };
            self.glass_lines = about.lines().flat_map(|l| wrap(l, glass::INK_SOFT)).collect();
            while self.glass_lines.last().is_some_and(|l| l.0.trim().is_empty()) {
                self.glass_lines.pop();
            }
            for (l, tint) in crate::item_sets::lines(&sets) {
                self.glass_lines.extend(wrap(&l, tint.glass()));
            }
            if !same_item {
                self.glass_offset = 0;
            }
        }
        self.glass_offset = glass::scrolled_tinted_lines(ui, super::DESC_SCROLL, text, &self.glass_lines, self.glass_offset, 1.0);
    }
}

/// iOS: an item in short on a glass pane, from `top`: its icon on a tile, its name and kind beside it, its card
/// slots under them as tiles (a tap shows the card); returns the y under it
#[allow(clippy::too_many_arguments)]
pub(super) fn glass_summary(
    ui: &mut UiFrame,
    data: &DataTable,
    producers: &CharNameCache,
    item: &Item,
    x: f32,
    top: f32,
    w: f32,
    textures: &mut Textures,
    events: &mut Vec<GameEvent>,
    second: Option<&str>,
) -> f32 {
    use crate::glass;
    let touch = ui.touch_min().max(44.0).ceil();
    let path = item.icon_path();
    if let Some(p) = &path {
        textures.want(p);
    }
    // s111: the item's picture (collection art) in a 3 by 4 frame when the game has one, else its icon's tile
    let paths = crate::art::candidates(data, item);
    for p in &paths {
        textures.want(p);
    }
    let t = match crate::art::pick(&paths) {
        crate::art::Picked::Art(art) => {
            let h = (touch * 1.6).floor();
            let t = Rect::new(x, top, (h * 0.75).floor(), h);
            glass::push(ui, glass::rounded(glass::inset(t, -1.5), 11.5, glass::GOLD_LIGHT));
            glass::face(ui, t, 10.0);
            glass::image(ui, glass::inset(t, 4.0), nostalre_ui::draw::TextureRef::Named(art.to_string().into()), tint(item));
            t
        }
        _ => {
            let t = Rect::new(x, top, touch, touch);
            frame::glass_item_tile(ui, t, path, tint(item), None, false);
            t
        }
    };
    let tx = t.x + t.w + 12.0;
    let tw = x + w - tx;
    let name = glass::fit_bold(ui, &display_name(data, producers, item), tw, glass::BODY);
    let lh = glass::line(ui, glass::BODY) + glass::line(ui, 1.0);
    let y0 = top + ((t.h - lh) / 2.0).floor();
    glass::text_bold(ui, tx, glass::baseline(ui, y0, glass::BODY), &name, glass::INK, glass::BODY);
    // fy2 (rv4 W5): the caller's line in the kind's place (the Gear pane: its numbers, the pane's title says the kind)
    let kind = if !item.is_identified {
        "Not appraised".to_string()
    } else if let Some(line) = second.filter(|l| !l.is_empty()) {
        glass::fit(ui, line, tw, 1.0)
    } else if item.is_damaged {
        "Damaged".to_string()
    } else {
        kind_label(item)
    };
    let kind_y = y0 + glass::line(ui, glass::BODY);
    glass::text(ui, tx, glass::baseline(ui, kind_y, 1.0), &kind, glass::INK_SOFT, 1.0);
    let mut y = top + t.h + 8.0;
    let slots = if item.is_equipment() && item.producer_char_id().is_none() {
        data.item_slot_count.as_ref().map_or(0, |t| t.get_slot_count(item.item_id)) as usize
    } else {
        0
    }
    .min(item.slot.len());
    if slots > 0 {
        // fy2 (rv4 W5): the circles say what they are: "Card slots" before them (over them where the row is short)
        let label = "Card slots";
        let lw = glass::measure(ui, label, 0.9).ceil() + 14.0;
        let inline = lw + slots as f32 * (touch + 8.0) <= w;
        let x = if inline {
            glass::text(ui, x, glass::baseline(ui, y + ((touch - glass::line(ui, 0.9)) / 2.0).floor(), 0.9), label, glass::INK_SOFT, 0.9);
            x + lw
        } else {
            glass::text(ui, x, glass::baseline(ui, y, 0.9), label, glass::INK_SOFT, 0.9);
            y += glass::line(ui, 0.9) + 4.0;
            x
        };
        for i in 0..slots {
            let r = Rect::new(x + i as f32 * (touch + 8.0), y, touch, touch);
            let resp = ui.interact(WidgetId(CARD_BASE_ID + i as u32), r);
            glass::tile(ui, r, false);
            let card = item.slot[i];
            if card != 0 && card != SLOT_EMPTY {
                if let Some(path) = data.item_icon_path(card) {
                    textures.want(&path);
                    let s = frame::icon_fit(touch);
                    glass::image(ui, glass::centred_in(r, s, s), nostalre_ui::draw::TextureRef::Named(path.into()), WHITE);
                }
                if resp.clicked() || resp.right_clicked() {
                    events.push(GameEvent::ShowCardInfo { item_id: card });
                }
            } else {
                crate::bag_view::socket(ui, r);
            }
        }
        y += touch + 8.0;
    }
    y
}

/// The card slots of an equipment: what is in each, empty ones framed; a click shows the card
fn cards(
    ui: &mut UiFrame,
    data: &DataTable,
    item: &Item,
    x: f32,
    y: f32,
    textures: &mut Textures,
    events: &mut Vec<GameEvent>,
) {
    if !item.is_equipment() || item.producer_char_id().is_some() {
        return;
    }
    let count = data
        .item_slot_count
        .as_ref()
        .map_or(0, |t| t.get_slot_count(item.item_id));
    for i in 0..usize::from(count).min(item.slot.len()) {
        let rect = Rect::new(x + i as f32 * (CARD + CARD_GAP), y, CARD, CARD);
        let resp = ui.interact(WidgetId(CARD_BASE_ID + i as u32), rect);
        style::slot(ui, rect, resp.hovered());
        let card = item.slot[i];
        if card == 0 || card == SLOT_EMPTY {
            continue;
        }
        if let Some(path) = data.item_icon_path(card) {
            textures.want(&path);
            let pad = ((CARD - CARD_ICON) / 2.0).floor();
            let icon = Rect::new(rect.x + pad, rect.y + pad, CARD_ICON, CARD_ICON);
            frame::image(ui, icon, path, WHITE);
        }
        if resp.hovered()
            && let Some(name) = data.item_name.as_ref().map(|t| t.get_name_or_id(card))
        {
            ui.tooltip(rect.x, rect.y + CARD + 4.0, &name);
        }
        if resp.clicked() {
            events.push(GameEvent::ShowCardInfo { item_id: card });
        }
    }
}

/// A list row with an item: its icon, its name cut to fit, `note` on the right
pub(super) fn item_row(
    ui: &mut UiFrame,
    id: WidgetId,
    rect: Rect,
    picked: bool,
    item: &Item,
    name: &str,
    note: Option<&str>,
) -> Response {
    let resp = frame::row(ui, id, rect, picked);
    let icon_x = rect.x + frame::ROW_TEXT;
    let icon_y = rect.y + ((rect.h - frame::ICON) / 2.0).floor();
    icon(
        ui,
        item,
        Rect::new(icon_x, icon_y, frame::ICON, frame::ICON),
    );
    let baseline = frame::row_baseline(ui, rect);
    let note_w = note.map_or(0.0, |n| style::measure(ui, n) + 16.0);
    let name_x = icon_x + frame::ICON + 10.0;
    let name = style::fit(ui, name, rect.x + rect.w - name_x - note_w - 8.0);
    style::text(ui, name_x, baseline, &name, style::TEXT);
    if let Some(note) = note {
        style::text_right(ui, rect.x + rect.w - 8.0, baseline, note, style::DIM);
    }
    resp
}

/// sg: the item pane's Junk pill: what the item is now, and what a tap (or L3 past the favourite) makes it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JunkPill {
    Off,
    Marked,
    /// A rule makes it junk
    Auto,
    Never,
}

impl JunkPill {
    pub fn of(item: &nostalre_game::item::Item, bag: &nostalre_game::character::BagPrefs) -> Self {
        match nostalre_game::junk::junk_why(item, bag) {
            Some(nostalre_game::junk::Why::Marked) => JunkPill::Marked,
            Some(nostalre_game::junk::Why::Auto(_)) => JunkPill::Auto,
            None if bag.never_junk.contains(&item.item_id) => JunkPill::Never,
            None => JunkPill::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            // ux: Marked shows as the pill lit, not as words
            JunkPill::Off => "Junk",
            JunkPill::Marked => "Junk",
            JunkPill::Auto => "Auto junk",
            JunkPill::Never => "Never junk",
        }
    }

    /// A tap: off → junk; junk (marked or a rule's) → never junk; never → back to the rules
    pub fn tap(self, item_id: u32) -> Vec<GameEvent> {
        match self {
            JunkPill::Off => vec![GameEvent::JunkToggled { item_id }],
            JunkPill::Marked | JunkPill::Auto => vec![GameEvent::NeverJunkToggled { item_id }],
            JunkPill::Never => vec![GameEvent::NeverJunkToggled { item_id }],
        }
    }
}

#[cfg(test)]
mod junk_pill_tests {
    use super::*;
    use nostalre_game::data_table::DataTable;

    /// fx2 (rv2 F48): a hat is "Upper headgear", a two-handed sword a "Two-handed weapon", a potion "Healing"
    #[test]
    fn gear_is_named_by_where_it_goes() {
        use nostalre_game::item_db::eqp;
        let mut hat = Item::from_tables(2220, ItemType::Armor, &DataTable::new());
        hat.location = eqp::HEAD_TOP;
        assert_eq!(kind_label(&hat), "Upper headgear");
        hat.location = eqp::ARMOR;
        assert_eq!(kind_label(&hat), "Armour");
        let mut sword = Item::from_tables(1158, ItemType::Weapon, &DataTable::new());
        sword.location = eqp::ARMS;
        assert_eq!(kind_label(&sword), "Two-handed weapon");
        let potion = Item::from_tables(501, ItemType::Healing, &DataTable::new());
        assert_eq!(kind_label(&potion), "Healing");
    }

    #[test]
    fn the_junk_pill_walks_junk_never_and_back() {
        assert!(matches!(JunkPill::Off.tap(909).as_slice(), [GameEvent::JunkToggled { item_id: 909 }]));
        assert!(matches!(JunkPill::Marked.tap(909).as_slice(), [GameEvent::NeverJunkToggled { item_id: 909 }]));
        assert!(matches!(JunkPill::Auto.tap(909).as_slice(), [GameEvent::NeverJunkToggled { item_id: 909 }]));
        assert!(matches!(JunkPill::Never.tap(909).as_slice(), [GameEvent::NeverJunkToggled { item_id: 909 }]));
        assert_eq!(JunkPill::Auto.label(), "Auto junk");
    }
}
