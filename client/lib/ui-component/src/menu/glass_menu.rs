//! iOS: the menu in the glass look (design/concepts-v1, concept-inventory): one frosted sheet over the dimmed
//! world, the screens as tabs across its header (Menu, Character, Skills, Items, Equipment, Settings: tapped, or LB /
//! RB with a controller; ux: the rail down the left is gone, its width the screens'), the round ✕ on its corner as
//! the footer's Close (6393). The menu's home shows the character and the other commands as kRO's menu icons
//! (Quests, Journal, World map, Companions; Party, Guild, Friends, Mail, Chat room; Cart, Storage, Porter, Server
//! rules), the quick row under them (Resume, Character select, Quit game). Questions (Quit, Drop how many, which
//! skill-bar slot) come up as a small sheet over it.
use super::frame::{self, Keys, Sheet};
use super::{
    CMD_BASE_ID, COMMANDS, CRUMB_ID, Command, DROP_STEP_BASE_ID, MENU_BG_ID, MENU_WINDOW_ID, MODAL_ID, Menu,
    KEEP_EDITING_ID, NO_ID, Screen, YES_ID, home,
};
use crate::BuildCtx;
use crate::glass;
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{UiFrame, WidgetId, WindowOrder};
use nostalre_ui::rect::Rect;

/// ux: the home's icon tiles, in their order (grouped: the adventure, the people, the belongings and the rules);
/// the screens are the tabs, Resume / Character select / Quit game the quick row
/// fy2 (rv4 W7): no Quests or Journal tile: both are header tabs (the tabs carry the same ids, 6314 / 6315)
const HOME: [Command; 13] = [
    Command::WorldMap,
    Command::Companions,
    Command::ServerRules,
    Command::Party,
    Command::Guild,
    Command::Friends,
    Command::Mail,
    Command::ChatRoom,
    Command::Cart,
    Command::Storage,
    Command::Porter,
    Command::Bank,
    Command::Dungeon,
];

/// pI-3: the screens' entries with the menu's home first (the sheet's measures)
pub(super) const RAIL_LEN: usize = PAD_TABS.len() - 1;

/// d19: a controller's tabs, in LB / RB order (where the points are spent first)
/// d40: Menu first (Start's landing, the quick actions), then the screens
/// ta: Quests and Journal among them (their windows drawn in the frame), before Settings
const PAD_TABS: [Screen; 8] =
    [Screen::Home, Screen::Status, Screen::Skills, Screen::Items, Screen::Equipment, Screen::Quests, Screen::Journal, Screen::Settings];

/// ta: the command whose id a screen's tab carries (the ids the sim scripts tap: 6310 + the command's index)
fn tab_command_index(t: Screen) -> usize {
    match t {
        Screen::Quests => super::command_index(|c| c == Command::Quests),
        Screen::Journal => super::command_index(|c| c == Command::Journal),
        _ => super::command_index(|c| c.screen() == Some(t)),
    }
}

/// A screen's name on the sheet and the rail
fn title(screen: Screen) -> &'static str {
    match screen {
        Screen::Home => "Menu",
        Screen::Items => "Items",
        Screen::Equipment => "Gear",
        Screen::Skills => "Skills",
        Screen::Status => "Character",
        Screen::Settings => "Settings",
        Screen::Companions => "Companions",
        Screen::Quests => "Quests",
        Screen::Journal => "Journal",
    }
}

impl Menu {
    pub(super) fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.embed_at = None;
        let screen = Rect::new(0.0, 0.0, ui.ctx.screen_width, ui.ctx.screen_height);
        ui.ensure_in_z_order_with(MENU_WINDOW_ID, WindowOrder::Foreground);
        ui.enter_window(MENU_WINDOW_ID, screen);
        ui.interact(MENU_BG_ID, screen);
        glass::veil(ui);
        // hb: the windows under the menu leave the right stick to it (its descriptions take it)
        crate::glass_sheet::stick_cover(ui, MENU_WINDOW_ID);
        let s = Sheet::new(ui);
        let mut keys = Keys::read(ui);
        self.pad = ui.ctx.pad_labels;
        let modal = self.confirm.is_some() || self.leaving.is_some() || self.picker.is_some() || self.items.asking();
        if self.pad {
            // d19: a controller's menu: the screens as tabs across the header, LB / RB between them
            glass::sheet(ui, s.rect, "");
            if let Some(screen) = self.pad_tabs(ui, ctx, &s, &keys, modal)
                && self.may_leave(super::Leave::Screen(screen))
            {
                self.set_screen(screen);
                self.cursor = tab_command_index(screen);
            }
            if self.screen == Screen::Home {
                device_status(ui, &s, TABS_END.get());
            }
            if modal {
                let question_keys = keys;
                self.screen_glass(ui, ctx, &s, &Keys::default(), &mut events);
                if !self.open {
                    return events;
                }
                ui.ensure_in_z_order_with(MODAL_ID, WindowOrder::Foreground);
                ui.enter_window(MODAL_ID, screen);
                ui.interact(MODAL_ID, screen);
                self.question_glass(ui, ctx, &s, question_keys, &mut events);
            } else {
                keys.next_screen = false;
                keys.prev_screen = false;
                self.screen_glass(ui, ctx, &s, &keys, &mut events);
            }
            if self.open {
                self.pad_prompts(ui, &s, modal);
            }
            if self.open && frame::glass_close(ui, &s) {
                self.confirm = None;
                self.picker = None;
                self.close_asking();
            }
            return events;
        }
        // ux (X9): touch has the controller's tabs across the header too (tapped), the rail's width the screen's;
        // upright the rows across the top (in the tabs' order)
        let tapped = if s.rail_cols > 0 {
            glass::sheet(ui, s.rect, title(self.screen));
            let entries: Vec<(WidgetId, &str, bool)> = PAD_TABS
                .iter()
                .map(|&t| {
                    let id = if t == Screen::Home {
                        CRUMB_ID
                    } else {
                        WidgetId(CMD_BASE_ID + tab_command_index(t) as u32)
                    };
                    (id, title(t), t == self.screen)
                })
                .collect();
            TABS_END.set(s.rect.x + s.rect.w / 2.0 + 90.0);
            frame::rail(ui, &s, &entries).filter(|_| !modal).map(|i| PAD_TABS[i])
        } else {
            glass::sheet(ui, s.rect, "");
            self.pad_tabs(ui, ctx, &s, &keys, modal)
        };
        if let Some(screen) = tapped {
            if screen == Screen::Home {
                // fx2 (rv2 F1): staged points ask first
                if self.may_leave(super::Leave::Screen(Screen::Home)) {
                    self.set_screen(Screen::Home);
                    self.cursor = super::command_index(|c| c == Command::Resume);
                }
            } else {
                self.pick(COMMANDS[tab_command_index(screen)], ctx, &mut events);
            }
        }
        if self.screen == Screen::Home {
            device_status(ui, &s, TABS_END.get());
        }

        if modal {
            // the keys are the question's
            let question_keys = keys;
            keys = Keys::default();
            self.screen_glass(ui, ctx, &s, &keys, &mut events);
            if !self.open {
                return events;
            }
            ui.ensure_in_z_order_with(MODAL_ID, WindowOrder::Foreground);
            ui.enter_window(MODAL_ID, screen);
            ui.interact(MODAL_ID, screen);
            self.question_glass(ui, ctx, &s, question_keys, &mut events);
        } else {
            self.screen_glass(ui, ctx, &s, &keys, &mut events);
        }
        if !self.open {
            return events;
        }
        if frame::glass_close(ui, &s) {
            self.confirm = None;
            self.picker = None;
            self.close_asking();
        }
        events
    }

    /// d19: the controller's tab strip across the header: LB ‹ Character · Skills · Inventory · Equipment · Menu ·
    /// Settings › RB, the open one lit, a badge on Character / Skills while points wait; LB / RB turn it. Returns the
    /// screen to turn to
    fn pad_tabs(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, s: &Sheet, keys: &Keys, modal: bool) -> Option<Screen> {
        use crate::pad_glyph::{self, PadGlyph, PadStyle};
        let band = Rect::new(s.rect.x + 1.5, s.rect.y + 1.5, s.rect.w - 3.0, glass::header_height(ui));
        let gsize = (band.h * 0.5).clamp(20.0, 28.0).round();
        let lb_w = pad_glyph::width(PadGlyph::LB, gsize);
        let scale = glass::BODY;
        let names: Vec<&str> = PAD_TABS.iter().map(|&t| title(t)).collect();
        let badge = |t: Screen| match t {
            // fy2 (rv4 W1): the badge follows what is left once points are staged (the header's "16 of 30 points left")
            Screen::Status if ctx.character.can_raise_a_stat() => self.status.stat_points_left(ctx.character),
            Screen::Skills if ctx.character.can_learn_a_skill() => ctx.character.skill_point,
            // nm: the bag's new items
            Screen::Items => crate::item_marks::new_in_bag(ctx.character) as u32,
            // fy2 (rv4 W7): the quests done (back to their NPC), the badge the Quests tile had
            Screen::Quests => home::quests_badge(ctx.quest_log).and_then(|n| n.parse().ok()).unwrap_or(0),
            _ => 0,
        };
        let gap = 4.0;
        let measure = |ui: &UiFrame, pad_x: f32| -> Vec<f32> {
            names.iter().zip(PAD_TABS).map(|(n, t)| glass::measure_bold(ui, n, scale) + 2.0 * pad_x + if badge(t) > 0 { 30.0 } else { 0.0 }).collect()
        };
        let room = s.close.x - band.x - 16.0;
        // the LB / RB glyphs at the strip's ends (a controller's), the tabs between, centred left of the ✕
        let ends = if self.pad { lb_w + 24.0 } else { 4.0 };
        let fits_in = room - 2.0 * ends;
        // mh: eight tabs on the Deck's 1280x800 or an upright phone: tighter first, then the row scrolls (whole tabs,
        // the open one kept in view, a chevron at a side with more) instead of the text going under body size
        let mut pad_x = 16.0;
        let mut widths = measure(ui, pad_x);
        if row_width(&widths, gap) > fits_in {
            pad_x = 10.0;
            widths = measure(ui, pad_x);
        }
        let at = PAD_TABS.iter().position(|&t| t == self.screen).unwrap_or(0);
        // fx2 (rv2 F18): upright by touch, when the labels would scroll: every tab but the open one as its icon (all
        // eight then fit, none hidden), the open one named
        let icon_w = (band.h - 14.0 + 10.0).floor();
        let icons = s.narrow && !self.pad && row_width(&widths, gap) > fits_in && {
            let w: Vec<f32> = widths.iter().enumerate().map(|(i, &w)| if i == at { w } else { icon_w }).collect();
            row_width(&w, gap) <= fits_in
        };
        if icons {
            widths = widths.iter().enumerate().map(|(i, &w)| if i == at { w } else { icon_w }).collect();
        }
        let scrolls = row_width(&widths, gap) > fits_in;
        // (a controller's LB / RB glyphs say there are more; touch gets arrowheads to tap)
        let chev = if scrolls && !self.pad { 26.0 } else { 0.0 };
        let window = fits_in - 2.0 * chev;
        // a finger dragged along the row: a tab's worth (64 points) a step
        let strip = Rect::new(band.x + ends, band.y, fits_in, band.h);
        let (mx, down, pressed) = (ui.ctx.mouse_x, ui.ctx.mouse_down, ui.ctx.mouse_pressed);
        let mut dragged = false;
        if scrolls && !modal {
            if pressed && strip.contains(mx, ui.ctx.mouse_y) {
                self.tab_drag = Some((mx, self.tab_first));
            } else if !down {
                self.tab_drag = None;
            }
            if let Some((x0, from)) = self.tab_drag
                && down
            {
                let steps = ((x0 - mx) / 64.0).round() as isize;
                if steps != 0 {
                    dragged = true;
                }
                self.tab_first = from.saturating_add_signed(steps).min(widths.len() - 1);
            }
        }
        let (first, last) = if scrolls {
            // the open tab is brought into view when it changes (LB / RB, a tap, the menu opened on it), not while
            // the row is scrolled by hand (an arrowhead, a finger)
            let relaid = (self.tab_room - window).abs() > 0.5;
            tab_window(&widths, gap, window, at, self.tab_first, dragged || (self.tab_at == Some(at) && !relaid))
        } else {
            (0, widths.len())
        };
        self.tab_room = window;
        self.tab_first = first;
        self.tab_at = Some(at);
        let shown = row_width(&widths[first..last], gap);
        let start = if scrolls { band.x + ends + chev } else { band.x + ((room - shown) / 2.0).max(ends).floor() };
        let th = (band.h - 14.0).floor();
        let ty = band.y + ((band.h - th) / 2.0).floor();
        let mut x = start;
        let mut clicked = None;
        for (i, (name, w)) in names.iter().zip(&widths).enumerate().take(last).skip(first) {
            let r = Rect::new(x, ty, *w, th);
            // touch: the ids the rail had (Menu 6302, the screens their command's), which sim scripts tap
            let id = if self.pad {
                nostalre_ui::frame::WidgetId(super::PAD_TAB_BASE_ID + i as u32)
            } else if PAD_TABS[i] == Screen::Home {
                CRUMB_ID
            } else {
                nostalre_ui::frame::WidgetId(CMD_BASE_ID + tab_command_index(PAD_TABS[i]) as u32)
            };
            if ui.interact(id, ui.touch_hit(r)).clicked() && self.tab_drag.is_none_or(|(x0, _)| (x0 - mx).abs() < 12.0) {
                clicked = Some(i);
            }
            let active = i == at;
            if active {
                glass::push(ui, glass::rounded(r, th / 2.0, glass::GOLD_LIGHT));
                glass::push(ui, glass::rounded_grad(glass::inset(r, 1.5), th / 2.0 - 1.5, glass::NAVY_TOP, glass::NAVY_BOTTOM));
            }
            let ink = if active { glass::WHITE } else { glass::INK_SOFT };
            let n = badge(PAD_TABS[i]);
            if icons && !active {
                // fx2 (rv2 F18): the screen's kRO icon (Menu: three bars), a dot while points wait
                let icon = super::COMMANDS.get(tab_command_index(PAD_TABS[i])).and_then(|c| c.icon()).filter(|_| PAD_TABS[i] != Screen::Home);
                if let Some(path) = icon {
                    // fy2 (rv4 C2): the one icon treatment, as the home's tiles; art: the painted medallion
                    let side = (th * 0.92).floor();
                    let ir = Rect::new((r.x + (r.w - side) / 2.0).floor(), (r.y + (r.h - side) / 2.0).floor(), side, side);
                    super::command_icon(ui, ir, path, &mut self.textures);
                } else {
                    let bw = (th * 0.5).floor();
                    for k in 0..3 {
                        let bar = Rect::new((r.x + (r.w - bw) / 2.0).floor(), (r.y + r.h / 2.0 - 7.0 + k as f32 * 6.0).floor(), bw, 3.0);
                        glass::push(ui, glass::rounded(bar, 1.5, glass::INK_SOFT));
                    }
                }
                if n > 0 {
                    let d = 10.0;
                    glass::push(ui, glass::rounded(Rect::new(r.x + r.w - d - 2.0, r.y + 2.0, d, d), d / 2.0, glass::rgba(232, 92, 52, 1.0)));
                }
                x += w + gap;
                continue;
            }
            glass::text_bold(ui, r.x + pad_x, glass::baseline_in(ui, r, scale), name, ink, scale);
            if n > 0 {
                let d = 22.0;
                let b = Rect::new(r.x + r.w - pad_x - d + 4.0, r.y + (r.h - d) / 2.0, d, d);
                glass::push(ui, glass::rounded(b, d / 2.0, glass::rgba(232, 92, 52, 1.0)));
                let t = if n > 99 { "99+".to_string() } else { n.to_string() };
                let tw = glass::measure_bold(ui, &t, 0.8);
                glass::text_bold(ui, (b.x + (d - tw) / 2.0).floor(), glass::baseline_in(ui, b, 0.8), &t, glass::WHITE, 0.8);
            }
            x += w + gap;
        }
        let row_end = if scrolls { band.x + ends + fits_in - chev } else { x - gap };
        if scrolls {
            // the chevrons: more tabs that way (touch: tapped, a step)
            for (left, more, cx) in [(true, first > 0, start - chev / 2.0), (false, last < widths.len(), row_end + chev / 2.0)] {
                if !more {
                    continue;
                }
                let r = Rect::new(cx - chev / 2.0, ty, chev, th);
                let id = nostalre_ui::frame::WidgetId(super::TAB_CHEVRON_ID + u32::from(!left));
                if !self.pad && !modal && ui.interact(id, ui.touch_hit(r)).clicked() {
                    self.tab_first = if left { first.saturating_sub(1) } else { (first + 1).min(widths.len() - 1) };
                }
                // a small arrowhead that way
                let (cy, k) = (ty + th / 2.0, if left { -1.0 } else { 1.0 });
                glass::push(ui, glass::triangle([cx + 5.0 * k, cy], [cx - 4.0 * k, cy - 8.0], [cx - 4.0 * k, cy + 8.0], glass::INK_SOFT));
            }
        }
        if self.pad {
            pad_glyph::draw(ui, PadStyle::Xbox, PadGlyph::LB, band.x + ends - 12.0 - lb_w / 2.0 + if scrolls { 0.0 } else { start - band.x - ends }, band.y + band.h / 2.0, gsize, 1.0);
            pad_glyph::draw(ui, PadStyle::Xbox, PadGlyph::RB, row_end + chev + 12.0 + lb_w / 2.0, band.y + band.h / 2.0, gsize, 1.0);
            TABS_END.set(row_end + chev + 12.0 + lb_w);
        } else {
            TABS_END.set(row_end + chev);
        }
        if modal {
            return None;
        }
        let n = PAD_TABS.len();
        let next = if let Some(i) = clicked {
            i
        } else if keys.next_screen {
            (at + 1) % n
        } else if keys.prev_screen {
            (at + n - 1) % n
        } else {
            return None;
        };
        (PAD_TABS[next] != self.screen).then_some(PAD_TABS[next])
    }

    /// d19: the controller's button prompts (ul: a row along the sheet's foot, as hb's windows): A select, B close
    /// (back from a question), LB/RB tabs, LT/RT the screen's own tabs where it has them
    fn pad_prompts(&self, ui: &mut UiFrame, s: &Sheet, modal: bool) {
        use crate::pad_glyph::PadGlyph;
        let pages = matches!(self.screen, Screen::Items | Screen::Skills | Screen::Equipment | Screen::Settings | Screen::Quests | Screen::Journal);
        // d40: a question says what A and B answer; the top level says B closes, deeper B goes back; Start closes
        let top = self.screen == Screen::Home || !self.screen_has_inner();
        // ta: the hints of the window drawn in the frame (Quests, Journal)
        let extra = if matches!(self.screen, Screen::Quests | Screen::Journal) { crate::glass_sheet::embedded_hints() } else { Vec::new() };
        let mut rows: Vec<(&[PadGlyph], &str)> = match self.confirm {
            _ if modal && self.leaving.is_some() => vec![(&[PadGlyph::A], "Confirm"), (&[PadGlyph::Y], "Discard"), (&[PadGlyph::B], "Stay")],
            Some(c) if modal => vec![(&[PadGlyph::A], c.confirm_verb()), (&[PadGlyph::B], "Cancel")],
            _ if modal => vec![(&[PadGlyph::A], "Select"), (&[PadGlyph::B], "Back")],
            // the top level: B and Start both close (one hint); deeper, B goes back and Start still closes
            _ if top => vec![(&[PadGlyph::A], "Select"), (&[PadGlyph::B, PadGlyph::Menu], "Close")],
            _ => vec![(&[PadGlyph::A], "Select"), (&[PadGlyph::B], "Back"), (&[PadGlyph::Menu], "Close")],
        };
        // fx2 (rv2 F13): Items and Equipment: A is the verb it performs; where the pane's own button carries the A
        // glyph ("A Use", "A Equip") the row leaves it out, no "Select" beside it
        let own_a = match self.screen {
            Screen::Items => Some(self.items.pad_a()),
            Screen::Equipment => Some(self.equipment.pad_a()),
            _ => None,
        };
        if !modal && let Some(a) = own_a {
            match a {
                Some(verb) => rows[0].1 = verb,
                None => {
                    rows.remove(0);
                }
            }
        }
        // fx2 (rv2 F1, F20): Character and Skills say what A does there and, with points staged, that Start confirms
        if !modal && self.confirm.is_none() {
            let own = match self.screen {
                Screen::Status => Some(self.status.pad_hints()),
                Screen::Skills => Some(self.skills.pad_hints()),
                _ => None,
            };
            if let Some(own) = own {
                rows = own;
            }
        }
        if !modal {
            // hb: a description in sight (an item's, a skill's): the right stick scrolls it (before A, as sp's bar)
            if crate::glass_sheet::stick_pane_after(ui, MENU_WINDOW_ID) {
                rows.insert(0, (&[PadGlyph::RStick], "Scroll"));
            }
            rows.push((&[PadGlyph::LB, PadGlyph::RB], "Tabs"));
            if matches!(self.screen, Screen::Quests | Screen::Journal) {
                // ta: the window in the frame draws no hint row of its own: its hints (LT / RT pages, scroll, search)
                // in this one, after the menu's
                for (g, label) in &extra {
                    rows.push((g.as_slice(), *label));
                }
            } else if pages {
                // fx2 (rv2 F13): LT / RT are a window's second level, its filters or sub-tabs: "Filter" everywhere
                rows.push((&[PadGlyph::LT, PadGlyph::RT], if self.screen == Screen::Settings { "Pages" } else { "Filter" }));
            }
            // d26: the gear comparison; d28: the junk mark
            if self.screen == Screen::Items
                && let Some(label) = self.items.compare_hint()
            {
                rows.push((&[PadGlyph::R3], label));
            }
            if self.screen == Screen::Items && self.items.has_pick() {
                // mH-1: L3 walks the mark: favourite, junk, none
                rows.push((&[PadGlyph::L3], "Mark"));
            }
            // fx2 (rv2 F13): at most five hints: the stick's Scroll waits first, then the last ones
            if own_a.is_some() || matches!(self.screen, Screen::Status | Screen::Skills) {
                if rows.len() > 5 {
                    rows.retain(|(g, _)| g.first() != Some(&PadGlyph::RStick));
                }
                rows.truncate(5);
            }
        }
        // ul (X2): hb's one centred row along the sheet's foot, a rule over it (the pill across the sheet's bottom
        // edge is gone); short of room the last hints wait
        // a question (the drop picker, a confirm) carries its own glyphs on its buttons: no row repeating them
        if s.hints.h <= 0.0 || modal {
            return;
        }
        glass::rule(ui, s.hints.x + 4.0, s.hints.y - 5.0, s.hints.w - 8.0);
        crate::glass_sheet::hint_bar(ui, s.hints, &rows, 1);
    }

    /// The open screen in the sheet's content
    fn screen_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx, s: &Sheet, keys: &Keys, events: &mut Vec<GameEvent>) {
        // fy3 (rv4 M1): a tab's body cross-fades with the one before
        ui.motion(glass::key_of("menu tab", self.screen as u64), nostalre_ui::motion::Motion::Fade);
        let mut to_bar = None;
        match self.screen {
            Screen::Home => {
                let mut keys = *keys;
                // d45: Cart only with a cart; sr: Server rules only on our server; pk: the bells' tiles with a bell
                let has_cart = ctx.character.cart_design.is_some();
                let tiles: Vec<(usize, Option<String>)> = HOME
                    .iter()
                    .filter(|&&c| {
                        (c != Command::Cart || has_cart)
                            && (c != Command::ServerRules || self.server_rules_shown)
                            && (c != Command::Storage || self.storage_tile.is_some())
                            && (c != Command::Porter || self.porter_tile.is_some())
                            && (c != Command::Dungeon || self.dungeon_tile)
                            && (c != Command::Bank || self.bank_tile.is_some())
                            // fx3 (rv3 T11): single player has no other players: no Guild, Friends or chat room, and
                            // Party only while there is one; online (rs's Play online) all of them
                            && super::multiplayer_tile_shown(c, super::settings::online().is_some(), ctx.party.is_some())
                    })
                    .map(|&c| {
                        // mh: mail waiting, quests done (back to their NPC), the porter's load or trip
                        let badge = match c {
                            Command::Porter => self.porter_tile.as_deref().and_then(home::porter_badge),
                            Command::Mail => ctx.character.mail.unread.then(|| "New".to_string()),
                            Command::Quests => home::quests_badge(ctx.quest_log),
                            _ => None,
                        };
                        (super::command_index(|k| k == c), badge)
                    })
                    .collect();
                // d40: the quick actions (Resume, Character select, Quit game), the controller's landing on Resume
                let quick: Vec<usize> = super::QUICK.iter().map(|&q| super::command_index(|c| c == q)).collect();
                let order: Vec<usize> = tiles.iter().map(|t| t.0).chain(quick.iter().copied()).collect();
                if !order.contains(&self.cursor) {
                    self.cursor = quick[0];
                }
                let (_, tile_rects, quick_rects) = home::layout(s, tiles.len(), quick.len(), home::card_need_in(ui));
                let rects: Vec<Rect> = tile_rects.into_iter().chain(quick_rects).collect();
                let at = order.iter().position(|&i| i == self.cursor).unwrap_or(0);
                // ux: the D-pad (and the keyboard's arrows) walk the grid as it is drawn
                let next = home::step_grid(&rects, at, (keys.left, keys.right, keys.up, keys.down));
                self.cursor = order[next.min(order.len() - 1)];
                if let Some(i) = home::build_glass(ui, ctx, s, (self.place.as_ref(), self.home_quest.as_deref()), &tiles, &quick, self.cursor, &mut self.textures) {
                    self.cursor = i;
                    keys.enter = true;
                }
                if keys.enter {
                    self.pick(COMMANDS[self.cursor], ctx, events);
                }
            }
            Screen::Items => {
                self.items.porter = self.porter_tile.is_some();
                let footer = self.items.footer(ctx);
                self.items
                    .build_glass(ui, ctx, s, keys, &footer.1, &mut self.textures, &mut to_bar, events);
                // fx2 (rv2 F24): a wing or a town scroll used: the menu closes before the map changes under it
                if self.items.take_moved() {
                    self.close();
                }
            }
            Screen::Equipment => {
                let footer = self.equipment.footer(ctx);
                if self.equipment.build_glass(ui, ctx, s, keys, &footer.1, &mut self.textures, events) {
                    self.close();
                }
            }
            Screen::Skills => {
                let footer = self.skills.footer(ctx);
                self.skills
                    .build_glass(ui, ctx, s, keys, &footer, &mut self.textures, &mut to_bar, events);
                // ts: a skill used from the screen: the menu gets out of the way for its target
                if self.skills.take_used() {
                    self.close();
                    self.used_skill = true;
                }
            }
            Screen::Status => self.status.build_glass(ui, ctx, s, keys, events),
            Screen::Companions => {
                if self.companions.build_glass(ui, ctx, s, keys, events) {
                    self.close();
                    self.return_after = Some(false);
                    self.return_to = Some(Command::Companions);
                }
                // fx2 (rv2 F16): the page's Back row
                if self.companions.take_back() {
                    self.set_screen(Screen::Home);
                }
            }
            Screen::Settings => {
                let footer = self.settings.footer();
                self.settings.build_glass(ui, s, keys, &footer, events)
            }
            // ta: the quest and Journal windows draw themselves in the content (the client, after the menu)
            Screen::Quests => self.embed_at = Some((super::Embedded::Quests, s.content)),
            Screen::Journal => self.embed_at = Some((super::Embedded::Journal, s.content)),
        }
        if let Some(what) = to_bar {
            self.picker = Some(super::bar_picker::BarPicker::new(what));
        }
    }

    /// The question over the screen: Character Select or Exit, how many to drop, which slot of the skill bar
    fn question_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx, s: &Sheet, mut keys: Keys, events: &mut Vec<GameEvent>) {
        let pad = 18.0;
        let bh = s.row();
        // fx2 (rv2 F1): leaving Character or Skills with staged points: spend them or drop them (B stays)
        if let Some((title, rows)) = self.leave_question(ctx) {
            let lines = glass::wrap(ui, &rows, (s.rect.w * 0.6).max(320.0), glass::BODY);
            let lh = glass::line(ui, glass::BODY);
            let text_w = lines.iter().map(|l| glass::measure(ui, l, glass::BODY)).fold(0.0, f32::max);
            // fy2 (rv4 W3): by touch a third, quiet way out: "Keep editing" (a controller's B does it, in the hints)
            let stay = !self.pad;
            let n = if stay { 3.0 } else { 2.0 };
            let w = (text_w + 2.0 * pad).max(n * if stay { 190.0 } else { 200.0 } + (n + 1.0) * pad).min(s.rect.w - 16.0);
            let h = glass::header_height(ui) + pad + lines.len() as f32 * lh + pad + bh + pad;
            let body = frame::glass_modal(ui, s, w, h, &title);
            for (k, l) in lines.iter().enumerate() {
                glass::text_centered(ui, body.x + body.w / 2.0, glass::baseline(ui, body.y + pad + k as f32 * lh, glass::BODY), l, glass::INK, glass::BODY);
            }
            let by = body.y + body.h - pad - bh;
            let bw = ((body.w - (n + 1.0) * pad) / n).floor();
            let (no_r, yes_r) = (Rect::new(body.x + body.w - 2.0 * (pad + bw), by, bw, bh), Rect::new(body.x + body.w - pad - bw, by, bw, bh));
            let label = |text: &'static str| if self.pad { "" } else { text };
            if stay && glass::button(ui, KEEP_EDITING_ID, Rect::new(body.x + pad, by, bw, bh), "Keep editing", glass::Kind::Secondary) {
                self.leaving = None;
                return;
            }
            let discard = glass::button(ui, NO_ID, no_r, label("Discard"), glass::Kind::Secondary);
            let confirm = glass::button(ui, YES_ID, yes_r, label("Confirm"), glass::Kind::Primary);
            if self.pad {
                use crate::pad_glyph::{PadGlyph, PadStyle, button_label};
                button_label(ui, PadStyle::Xbox, PadGlyph::Y, no_r, "Discard", glass::INK, glass::BODY);
                button_label(ui, PadStyle::Xbox, PadGlyph::A, yes_r, "Confirm", glass::WHITE, glass::BODY);
            }
            let answer = if confirm || keys.enter || keys.confirm {
                Some(super::LeaveAnswer::Confirm)
            } else if discard || keys.remove {
                Some(super::LeaveAnswer::Discard)
            } else {
                None
            };
            if let Some(answer) = answer {
                self.leave_answered(answer, ctx, events);
            }
            return;
        }
        if self.leaving.is_some() {
            // nothing staged after all (spent elsewhere): go on
            self.leave_answered(super::LeaveAnswer::Discard, ctx, events);
            return;
        }
        if let Some(command) = self.confirm {
            let question = command.confirm().unwrap_or_default();
            let w = (glass::measure(ui, question, glass::BODY) + 2.0 * pad).max(2.0 * 180.0 + 3.0 * pad);
            let h = glass::header_height(ui) + pad + glass::line(ui, glass::BODY) + pad + bh + pad;
            let body = frame::glass_modal(ui, s, w, h, if command == Command::ExitGame { "Quit game" } else { "Character select" });
            glass::text_centered(
                ui,
                body.x + body.w / 2.0,
                glass::baseline(ui, body.y + pad, glass::BODY),
                question,
                glass::INK,
                glass::BODY,
            );
            let by = body.y + body.h - pad - bh;
            let bw = ((body.w - 3.0 * pad) / 2.0).floor();
            // ux (X7): Cancel on the left, the verb on the right; ca: with a controller each says its button (B Cancel,
            // A Return / Quit), as the amount question and the death dialog's do (the hint row is under the question)
            let (no_r, yes_r) = (Rect::new(body.x + pad, by, bw, bh), Rect::new(body.x + body.w - pad - bw, by, bw, bh));
            let label = |text: &'static str| if self.pad { "" } else { text };
            let no = glass::button(ui, NO_ID, no_r, label("Cancel"), glass::Kind::Secondary);
            let yes = glass::button(ui, YES_ID, yes_r, label(command.confirm_verb()), glass::Kind::Primary);
            if self.pad {
                use crate::pad_glyph::{PadGlyph, PadStyle, button_label};
                let style = PadStyle::Xbox;
                button_label(ui, style, PadGlyph::B, no_r, "Cancel", glass::INK, glass::BODY);
                button_label(ui, style, PadGlyph::A, yes_r, command.confirm_verb(), glass::WHITE, glass::BODY);
            }
            if yes || keys.enter {
                self.confirm_answered(true, events);
            } else if no {
                self.confirm = None;
            }
            return;
        }
        if self.picker.is_some() && self.pad {
            // d20: the controller's picker: the bar as the controller's buttons
            let (set, direct) = (ui.ctx.pad_set, ui.ctx.pad_direct.take());
            let done = self
                .picker
                .as_mut()
                .is_some_and(|p| p.build_pad(ui, ctx, s, &keys, set, direct, &mut self.textures, events));
            if done || keys.back {
                self.picker = None;
            }
            return;
        }
        if self.picker.is_some() {
            let (_, hints) = self.picker.as_ref().map(|p| p.footer(ctx)).unwrap_or_default();
            let done = self
                .picker
                .as_mut()
                .is_some_and(|p| p.build_glass(ui, ctx, s, &mut keys, &hints, &mut self.textures, events));
            if done || keys.back {
                self.picker = None;
            }
            return;
        }
        if self.items.asking() {
            // ux: the shared amount picker (amount.rs)
            let ids = crate::amount::AmountIds {
                steps: std::array::from_fn(|i| WidgetId(DROP_STEP_BASE_ID + i as u32)),
                field: super::items::DROP_FIELD_ID,
                slider: super::items::DROP_SLIDER_ID,
                cancel: NO_ID,
                max: super::items::DROP_MAX_ID,
                ok: YES_ID,
                window: None,
            };
            self.items.drop_glass(ui, ctx, s.rect, &ids, &keys, events);
        }
    }
}


/// mh: a row of tabs `widths` wide with `gap` between
fn row_width(widths: &[f32], gap: f32) -> f32 {
    widths.iter().sum::<f32>() + gap * (widths.len().max(1) as f32 - 1.0)
}

/// mh: the tabs shown (`first`..`last`) of a row too wide for `room`: from `prev_first` as far as fit, moved so the
/// open tab `at` is in view (unless the row is `held`: a finger dragging it, or the open tab unchanged since), then back while the end leaves room
fn tab_window(widths: &[f32], gap: f32, room: f32, at: usize, prev_first: usize, held: bool) -> (usize, usize) {
    let n = widths.len();
    let fits = |a: usize, b: usize| b <= n && b > a && row_width(&widths[a..b], gap) <= room;
    let last_from = |a: usize| {
        let mut b = a + 1;
        while b < n && fits(a, b + 1) {
            b += 1;
        }
        b.min(n)
    };
    let mut first = prev_first.min(n.saturating_sub(1));
    if !held {
        if at < first {
            first = at;
        }
        while at >= last_from(first) && first < at {
            first += 1;
        }
    }
    // no empty room at the end: earlier tabs back in while they fit
    while first > 0 && fits(first - 1, n) {
        first -= 1;
    }
    (first, last_from(first))
}

thread_local! {
    /// pF2: where the controller's tab strip ends (its RB glyph), this frame
    static TABS_END: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// pF2: the device's clock and battery at the header's right, left of the ✕ (the menu's home): "9:41 AM", a battery
/// gauge and "85%" (green while charging, orange at 20% and under on battery); nothing without a host's hooks or when
/// it would reach `left` (the title, the controller's tabs). An unknown battery (the simulator) shows the clock alone
fn device_status(ui: &mut UiFrame, s: &Sheet, left: f32) {
    use nostalre_game::device_status::{self as d, Charge};
    let clock = d::clock();
    let battery = d::battery();
    if clock.is_none() && battery.is_none() {
        return;
    }
    let band = Rect::new(s.rect.x + 1.5, s.rect.y + 1.5, s.rect.w - 3.0, glass::header_height(ui));
    let scale = glass::BODY;
    let (icon_w, icon_h) = (26.0, 13.0);
    let pct = battery.map(|b| format!("{}%", b.percent));
    let full_clock_w = clock.as_deref().map_or(0.0, |c| glass::measure_bold(ui, c, scale));
    let pct_w = pct.as_deref().map_or(0.0, |p| glass::measure(ui, p, scale));
    let full_battery_w = if battery.is_some() { icon_w + 3.0 + 6.0 + pct_w } else { 0.0 };
    let end = s.close.x - 14.0;
    let room = end - left - 12.0;
    // both; else the battery alone (a phone's controller tabs leave little room); else the clock alone
    let both = full_clock_w + full_battery_w + if clock.is_some() && battery.is_some() { 18.0 } else { 0.0 };
    let (clock, clock_w, battery, battery_w) = if both <= room {
        (clock, full_clock_w, battery, full_battery_w)
    } else if battery.is_some() && full_battery_w <= room {
        (None, 0.0, battery, full_battery_w)
    } else if clock.is_some() && full_clock_w <= room {
        (clock, full_clock_w, None, 0.0)
    } else {
        return;
    };
    let total = clock_w + battery_w + if clock.is_some() && battery.is_some() { 18.0 } else { 0.0 };
    let mut x = (end - total).floor();
    let baseline = glass::baseline_in(ui, band, scale);
    if let Some(c) = &clock {
        glass::text_bold(ui, x, baseline, c, glass::INK, scale);
        x += clock_w + 18.0;
    }
    if let (Some(b), Some(p)) = (battery, pct) {
        let cy = band.y + band.h / 2.0;
        let body = Rect::new(x, (cy - icon_h / 2.0).floor(), icon_w, icon_h);
        let color = match b.charge {
            Charge::Charging | Charge::Full => glass::GOOD,
            Charge::Draining if b.percent <= 20 => glass::WARN,
            Charge::Draining => glass::INK_SOFT,
        };
        glass::push(ui, glass::rounded(body, 3.0, glass::INK_SOFT));
        glass::push(ui, glass::rounded(glass::inset(body, 1.5), 2.0, glass::HEADER_BOTTOM));
        let inner = glass::inset(body, 3.0);
        let fill = (inner.w * f32::from(b.percent.min(100)) / 100.0).max(1.5);
        glass::push(ui, glass::rounded(Rect::new(inner.x, inner.y, fill, inner.h), 1.0, color));
        glass::fill(ui, Rect::new(body.x + body.w, cy - 3.0, 2.5, 6.0), glass::INK_SOFT);
        if b.charge == Charge::Charging {
            // a small bolt over the gauge
            let (bx, by) = (body.x + body.w / 2.0, cy);
            glass::push(ui, glass::triangle([bx + 1.5, by - 6.0], [bx - 3.5, by + 1.0], [bx + 0.5, by + 1.0], glass::WHITE));
            glass::push(ui, glass::triangle([bx - 1.5, by + 6.0], [bx + 3.5, by - 1.0], [bx - 0.5, by - 1.0], glass::WHITE));
        }
        glass::text(ui, x + icon_w + 3.0 + 6.0, baseline, &p, if color == glass::WARN { glass::WARN } else { glass::INK_SOFT }, scale);
    }
}

#[cfg(test)]
mod ta_tests {
    use super::*;

    #[test]
    fn quests_and_journal_are_tabs_with_their_commands_ids() {
        // ta: the menu's tab row holds Quests and Journal before Settings; their tabs carry their commands' ids
        let at = |t: Screen| PAD_TABS.iter().position(|&x| x == t).unwrap();
        assert!(at(Screen::Equipment) < at(Screen::Quests) && at(Screen::Quests) < at(Screen::Journal) && at(Screen::Journal) < at(Screen::Settings));
        assert_eq!(COMMANDS[tab_command_index(Screen::Quests)], Command::Quests);
        assert_eq!(COMMANDS[tab_command_index(Screen::Journal)], Command::Journal);
        assert_eq!(COMMANDS[tab_command_index(Screen::Items)], Command::Items);
        assert_eq!(title(Screen::Journal), "Journal");
    }

    #[test]
    fn the_embedded_windows_hints_reach_the_menus_row() {
        // ta: Quests / Journal in the frame draw no hint row: theirs go to the menu's one
        use crate::pad_glyph::PadGlyph;
        crate::glass_sheet::set_embedded_hints(vec![(vec![PadGlyph::LT, PadGlyph::RT], "Pages")]);
        let h = crate::glass_sheet::embedded_hints();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].1, "Pages");

    }

    /// mh: the header's eight tabs too wide for the Deck or an upright phone: whole tabs, the open one in view
    #[test]
    fn a_tab_row_too_wide_scrolls_to_keep_the_open_tab_in_view() {
        let w = [60.0, 100.0, 60.0, 60.0, 100.0, 70.0, 70.0, 80.0];
        let gap = 4.0;
        // 230 holds three of the first tabs
        assert_eq!(tab_window(&w, gap, 230.0, 0, 0, false), (0, 3));
        // the open tab past the window: it moves until that tab is the last shown
        let (first, last) = tab_window(&w, gap, 230.0, 5, 0, false);
        assert!(first <= 5 && 5 < last, "{first}..{last}");
        assert!(row_width(&w[first..last], gap) <= 230.0);
        // back to the first tab: the window follows
        assert_eq!(tab_window(&w, gap, 230.0, 0, first, false).0, 0);
        // at the end no empty room is left: earlier tabs come back in
        let (first, last) = tab_window(&w, gap, 230.0, 7, 7, false);
        assert_eq!(last, 8);
        assert!(row_width(&w[first - 1..], gap) > 230.0);
        // a finger dragging leaves the window where the drag put it, open tab or not
        assert_eq!(tab_window(&w, gap, 230.0, 0, 3, true).0, 3);
        // room for all: all
        assert_eq!(tab_window(&w, gap, 1000.0, 4, 2, false), (0, 8));
    }
}
