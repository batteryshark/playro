//! Top right: ping, the round minimap, where you are, the quests you follow.
use super::HudInput;
use super::style;
use crate::BuildCtx;
use crate::helper::format::format_thousands;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const RIGHT: f32 = 16.0;
const TOP: f32 = 14.0;
const MAP: f32 = 190.0;
const QUESTS_W: f32 = 270.0;
const MAX_QUESTS: usize = 3;
const QUEST_GAP: f32 = 10.0;
const OBJECTIVE_INDENT: f32 = 16.0;
const DOT: f32 = 6.0;
const MENU_BTN_ID: WidgetId = WidgetId(7000);
/// iOS: the Items button beside Menu
const ITEMS_BTN_ID: WidgetId = WidgetId(7001);
/// iOS: Menu and Items as buttons a thumb finds (44 points tall on an iPhone at its 225% scale: 0.75 point a unit)
const TOUCH_BTN_W: f32 = 104.0;
const TOUCH_BTN_H: f32 = 58.0;
const TOUCH_BTN_GAP: f32 = 10.0;

/// Draws the corner and returns the minimap's square
pub fn build(ui: &mut UiFrame, ctx: &BuildCtx, input: &HudInput) -> Rect {
    let line = style::line(ui);
    let right = ui.ctx.screen_width - RIGHT;
    let mut y = TOP;
    if let Some(ms) = input.ping_ms {
        style::text_right(
            ui,
            right,
            style::baseline(ui, y),
            &format!("ping {ms} ms"),
            style::DIM,
        );
    }
    y += line + 4.0;

    let map = Rect::new(right - MAP, y, MAP, MAP);
    y += MAP + 4.0;
    if let Some(place) = &input.place {
        let name = super::place_name(ctx.data, &place.map);
        let coords = if nostalre_game::comfort::show_coordinates() { format!("{}, {}", place.x, place.y) } else { String::new() };
        let baseline = style::baseline(ui, y);
        let coords_w = style::measure(ui, &coords);
        style::text_right(ui, right, baseline, &coords, style::DIM);
        let name = style::fit(ui, name, MAP.max(QUESTS_W) - coords_w - 8.0);
        style::text_right(ui, right - coords_w - 8.0, baseline, &name, style::TEXT);
        y += line;
    }

    let active: Vec<_> = ctx.quest_log.quests.iter().filter(|q| q.active).collect();
    if active.is_empty() {
        return map;
    }
    y += 16.0;
    let left = right - QUESTS_W;
    style::heading_rule(ui, left, y, QUESTS_W, "Quests");
    y += line + 6.0;
    for quest in active.iter().take(MAX_QUESTS) {
        let title = ctx
            .data
            .quest_display
            .as_ref()
            .map(|t| t.title(quest.id))
            .unwrap_or_else(|| format!("Quest {}", quest.id));
        let title = style::fit(ui, &title, QUESTS_W);
        style::text_bold(ui, left, style::baseline(ui, y), &title, style::ACCENT);
        y += line + 2.0;
        for o in &quest.objectives {
            let done = o.required > 0 && o.current >= o.required;
            let count = if o.required > 0 {
                format!("{} / {}", o.current, o.required)
            } else {
                o.current.to_string()
            };
            let baseline = style::baseline(ui, y);
            let dot_y = y + ((line - DOT) / 2.0).floor();
            style::dot(ui, left + OBJECTIVE_INDENT - DOT - 6.0, dot_y, DOT, done);
            let count_w = style::measure(ui, &count);
            let (name_color, count_color) = if done {
                (style::DIM_MORE, style::GOOD)
            } else {
                (style::DIM, style::TEXT)
            };
            style::text_right(ui, right, baseline, &count, count_color);
            let name_w = QUESTS_W - OBJECTIVE_INDENT - count_w - 10.0;
            let name = style::fit(ui, &o.name, name_w);
            style::text(ui, left + OBJECTIVE_INDENT, baseline, &name, name_color);
            y += line;
        }
        y += QUEST_GAP;
    }
    map
}

const BOTTOM: f32 = 10.0;

/// Bottom right: zeny, weight, slots and the menu's key, which a tap opens too; (Menu tapped, Items tapped).
/// iOS has no key for it: Menu and Items buttons there instead.
pub fn wallet(ui: &mut UiFrame, ctx: &BuildCtx) -> (bool, bool) {
    if nostalre_resources::platform::handheld() {
        return touch_wallet(ui, ctx);
    }
    (key_wallet(ui, ctx), false)
}

/// iOS: Items and Menu buttons in the corner, zeny and weight over them
fn touch_wallet(ui: &mut UiFrame, ctx: &BuildCtx) -> (bool, bool) {
    let inv = &ctx.character.inventory;
    let line = style::line(ui);
    let right = ui.ctx.screen_width - RIGHT;
    // 44 points tall at least (touch_min), whatever the scale
    let btn_h = TOUCH_BTN_H.max(ui.touch_min());
    let top = ui.ctx.screen_height - BOTTOM - btn_h;
    let menu_r = Rect::new(right - TOUCH_BTN_W, top, TOUCH_BTN_W, btn_h);
    let items_r = Rect::new(menu_r.x - TOUCH_BTN_GAP - TOUCH_BTN_W, top, TOUCH_BTN_W, btn_h);
    let mut tapped = [false; 2];
    for (i, (id, r, label)) in [(ITEMS_BTN_ID, items_r, "Items"), (MENU_BTN_ID, menu_r, "Menu")]
        .into_iter()
        .enumerate()
    {
        // a window drawn over the button last frame (a shop, a dialog drawn larger) takes the tap: the HUD is
        // built before the windows
        let covered = ui.state.window_drawn_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
        let clicked = !covered && ui.interact(id, r).clicked();
        style::pill_button(ui, r);
        let baseline = style::baseline(ui, r.y + ((r.h - line) / 2.0).floor());
        style::text_centered(ui, r.x + r.w / 2.0, baseline, label, style::TEXT);
        // nm: the bag's new items
        if i == 0 {
            crate::item_marks::count_badge(ui, r.x + r.w + 4.0, r.y + 2.0, crate::item_marks::new_in_bag(ctx.character), 0.7);
        }
        tapped[i] = clicked;
    }
    let percent = if inv.max_weight > 0 {
        inv.weight * 100 / inv.max_weight
    } else {
        0
    };
    let mut y = top - 4.0 - line;
    let weight = format!("Weight {percent}% · {} / {}", inv.all_items().len(), inv.slots);
    let color = if inv.is_overweight() {
        style::WARN
    } else {
        style::DIM
    };
    style::text_right(ui, right, style::baseline(ui, y), &weight, color);
    y -= line;
    let zeny = format!("{} z", format_thousands(i64::from(inv.zeny)));
    style::text_right(ui, right, style::baseline(ui, y), &zeny, style::TEXT);
    (tapped[1], tapped[0])
}

fn key_wallet(ui: &mut UiFrame, ctx: &BuildCtx) -> bool {
    let inv = &ctx.character.inventory;
    let line = style::line(ui);
    let right = ui.ctx.screen_width - RIGHT;
    let mut y = ui.ctx.screen_height - BOTTOM - line;
    // a handheld's Back button opens it beside the pad
    let menu_line = if ui.ctx.pad_labels || crate::menu::HANDHELD {
        "Back  Menu"
    } else {
        "Esc  Menu"
    };
    let menu_w = style::measure(ui, menu_line);
    let menu = ui.interact(MENU_BTN_ID, Rect::new(right - menu_w, y, menu_w, line));
    let color = if menu.hovered() {
        style::TEXT
    } else {
        style::DIM
    };
    style::text_right(ui, right, style::baseline(ui, y), menu_line, color);
    y -= line + 4.0;
    let percent = if inv.max_weight > 0 {
        inv.weight * 100 / inv.max_weight
    } else {
        0
    };
    let weight = format!(
        "Weight {percent}% · {} / {}",
        inv.all_items().len(),
        inv.slots
    );
    let color = if inv.is_overweight() {
        style::WARN
    } else {
        style::DIM
    };
    style::text_right(ui, right, style::baseline(ui, y), &weight, color);
    y -= line;
    let zeny = format!("{} z", format_thousands(i64::from(inv.zeny)));
    style::text_right(ui, right, style::baseline(ui, y), &zeny, style::TEXT);
    menu.clicked()
}
