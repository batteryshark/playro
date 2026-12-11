//! d45: Companions: the pet, the homunculus and the mercenary, and what the character rides or carries, on one
//! glass page: how each one is (HP, hunger, intimacy) and the orders a mouse gave them through right-clicks and
//! Alt-clicks (feed, attack my target, standby, the AI's settings, a pet's commands; off the Peco, the falcon, the
//! cart). Touch taps a button; a controller moves along them with the D-pad and presses A.
use super::frame::{self, Hint, Keys};
use crate::BuildCtx;
use crate::glass;
use nostalre_game::event::GameEvent;
use nostalre_game::pet::{HungerState, IntimacyState};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

use super::COMPANION_BUTTON_BASE_ID as BUTTON_BASE_ID;

#[derive(Default)]
pub(super) struct Companions {
    picked: usize,
    /// fx2 (rv2 F16): the page's Back row was tapped (the menu goes home)
    back: bool,
}

/// fx2 (rv2 F16): the page's Back button (the last of the page's ids, 6679)
const BACK_ID: WidgetId = WidgetId(BUTTON_BASE_ID + 39);

/// fx2 (rv2 F16): what the empty page says
const NONE_TITLE: &str = "No companions yet";
const NONE_HELP: &str = "Pets, homunculi, mercenaries and mounts show here with their orders. Tame a monster, hire a mercenary or raise a homunculus.";

/// One order: its label and what it sends
struct Order {
    label: &'static str,
    event: Box<dyn Fn() -> GameEvent>,
}

/// One companion's card: its name and state lines, then its orders
struct Card {
    title: String,
    lines: Vec<String>,
    orders: Vec<Order>,
}

/// rAthena's option bits for what is ridden or carried (sprite_path.rs)
const OPTION_FALCON: i32 = 0x10;
const OPTION_RIDING: i32 = 0x20;
const OPTION_CART: i32 = 0x08 | 0x80 | 0x100 | 0x200 | 0x400;
const OPTION_DRAGON: i32 = 0x80000 | 0x800000 | 0x1000000 | 0x2000000 | 0x4000000;
const OPTION_WUGRIDER: i32 = 0x200000;
const OPTION_MADOGEAR: i32 = 0x400000;

fn cards(ctx: &BuildCtx) -> Vec<Card> {
    let mut cards = Vec::new();
    if let Some(h) = ctx.homunculus.filter(|h| !h.vaporized) {
        cards.push(Card {
            title: format!("{} · Homunculus Lv {}", h.name, h.level),
            lines: vec![
                format!("HP {} / {} · SP {} / {}", h.hp, h.max_hp, h.sp, h.max_sp),
                format!(
                    "Hunger {} · Intimacy {}",
                    HungerState::from_value(h.hunger).label(),
                    IntimacyState::from_value(h.intimacy).label()
                ),
            ],
            orders: vec![
                Order { label: "Attack my target", event: Box::new(|| GameEvent::CompanionAttackTarget { is_mercenary: false }) },
                Order { label: "Standby / follow", event: Box::new(|| GameEvent::ToggleCompanionStandby { is_mercenary: false }) },
                Order { label: "Feed", event: Box::new(|| GameEvent::RequestHomunMenu { command: 1 }) },
                Order { label: "Skills", event: Box::new(|| GameEvent::ToggleHomunSkillWindow) },
                Order { label: "Details", event: Box::new(|| GameEvent::ToggleHomunculusWindow) },
                Order { label: "AI settings", event: Box::new(|| GameEvent::ToggleCompanionAiConfig) },
            ],
        });
    }
    if let Some(m) = ctx.mercenary {
        cards.push(Card {
            title: format!("{} · Mercenary Lv {}", m.name, m.level),
            lines: vec![format!("HP {} / {} · SP {} / {}", m.hp, m.max_hp, m.sp, m.max_sp)],
            orders: vec![
                Order { label: "Attack my target", event: Box::new(|| GameEvent::CompanionAttackTarget { is_mercenary: true }) },
                Order { label: "Standby / follow", event: Box::new(|| GameEvent::ToggleCompanionStandby { is_mercenary: true }) },
                Order { label: "Details", event: Box::new(|| GameEvent::ToggleMercenaryWindow) },
            ],
        });
    }
    if ctx.pet.gid.is_some() {
        let p = ctx.pet;
        cards.push(Card {
            title: format!("{} · Pet Lv {}", p.name, p.level),
            lines: vec![format!(
                "Hunger {} · Intimacy {}",
                HungerState::from_value(p.hunger).label(),
                IntimacyState::from_value(p.intimacy).label()
            )],
            orders: vec![
                Order { label: "Feed", event: Box::new(|| GameEvent::RequestPetFeed) },
                Order { label: "Performance", event: Box::new(|| GameEvent::RequestPetCommand { csub: 2 }) },
                Order { label: "Return to egg", event: Box::new(|| GameEvent::RequestPetCommand { csub: 3 }) },
                Order { label: "Take off accessory", event: Box::new(|| GameEvent::RequestPetCommand { csub: 4 }) },
            ],
        });
    }
    let option = ctx.character.player_option;
    let mut carried = Vec::new();
    if option & (OPTION_RIDING | OPTION_DRAGON | OPTION_WUGRIDER | OPTION_MADOGEAR) != 0 {
        carried.push("riding");
    }
    if option & OPTION_FALCON != 0 {
        carried.push("a falcon");
    }
    if option & OPTION_CART != 0 || ctx.character.cart_design.is_some() {
        carried.push("a cart");
    }
    if !carried.is_empty() {
        cards.push(Card {
            title: "Mount, falcon, cart".to_string(),
            lines: vec![format!("You have {}.", carried.join(", "))],
            orders: vec![Order { label: "Off", event: Box::new(|| GameEvent::RequestRemoveOption) }],
        });
    }
    cards
}

impl Companions {
    /// fx2 (rv2 F16): the Back row was tapped since the last call
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    pub fn footer(&self) -> (String, Vec<Hint>) {
        (String::new(), vec![Hint::MOVE, Hint::BACK])
    }

    /// Returns true when the order pressed opens a window (the menu steps aside for it, as its commands do)
    pub fn build_glass(&mut self, ui: &mut UiFrame, ctx: &BuildCtx, s: &frame::Sheet, keys: &Keys, events: &mut Vec<GameEvent>) -> bool {
        // fx2 (rv2 F16): the page is not one of the header's tabs, so it says what it is and has a way back
        let bh = s.touch;
        // (the font has no ‹: a drawn chevron before the word, the label padded to leave it room)
        let label = "   Menu";
        let bw = (glass::measure_bold(ui, label, 1.0) + 36.0).ceil().max(110.0);
        let br = Rect::new(s.content.x, s.content.y, bw, bh);
        if glass::button(ui, BACK_ID, br, label, glass::Kind::Secondary) {
            self.back = true;
        }
        let lw = glass::measure_bold(ui, label, 1.0);
        glass::chevron(ui, (br.x + (bw - lw) / 2.0 + 6.0).floor(), br.y + bh / 2.0, -1.0, 0.0, 7.0, glass::INK);
        let tr = Rect::new(s.content.x + bw + 16.0, s.content.y, s.content.w - bw - 16.0, bh);
        glass::text_bold(ui, tr.x, glass::baseline_in(ui, tr, glass::TITLE), "Companions", glass::INK, glass::TITLE);
        let top = s.content.y + bh + s.gap;
        let area = Rect::new(s.content.x, top, s.content.w, (s.content.y + s.content.h - top).max(bh));
        let cards = cards(ctx);
        if cards.is_empty() {
            glass::face(ui, area, 16.0);
            crate::glass_sheet::empty_state(ui, glass::inset(area, 8.0), Some(crate::glass_sheet::icons::COMPANIONS), NONE_TITLE, NONE_HELP, None);
            return false;
        }
        let total: usize = cards.iter().map(|c| c.orders.len()).sum();
        let gap = s.gap;
        // pI-3: upright the cards one under another
        let cols = if cards.len() > 1 && !s.narrow { 2 } else { 1 };
        let cw = ((area.w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let rows = cards.len().div_ceil(cols);
        let ch = ((area.h - gap * (rows as f32 - 1.0)) / rows as f32).floor();
        let pad = 14.0;
        // the cards and their buttons laid out first (a button that does not fit its card: None), so the D-pad can
        // move the way the buttons stand
        let mut card_rects = Vec::new();
        let mut info_rects = Vec::new();
        let mut buttons: Vec<Option<Rect>> = Vec::with_capacity(total);
        for (i, card) in cards.iter().enumerate() {
            let r = Rect::new(area.x + (i % cols) as f32 * (cw + gap), area.y + (i / cols) as f32 * (ch + gap), cw, ch);
            let info_h = pad + glass::line(ui, glass::TITLE) + 4.0 + card.lines.len() as f32 * glass::line(ui, glass::BODY) + 6.0;
            let (info, rects) = card_layout(r, info_h, card.orders.len(), bh, pad);
            for b in rects {
                buttons.push((b.y + b.h <= r.y + r.h + 1.0).then_some(b));
            }
            info_rects.push(info);
            card_rects.push(r);
        }
        // pB2: the D-pad moves to the nearest button that way (up/down a row, left/right a column, across cards)
        self.picked = self.picked.min(total - 1);
        let dir = if keys.down {
            Some((0.0, 1.0))
        } else if keys.up {
            Some((0.0, -1.0))
        } else if keys.right {
            Some((1.0, 0.0))
        } else if keys.left {
            Some((-1.0, 0.0))
        } else {
            None
        };
        if let (Some(d), Some(from)) = (dir, buttons[self.picked]) {
            self.picked = nearest(&buttons, from, d).unwrap_or(self.picked);
        }
        let mut n = 0usize;
        let mut pressed = None;
        for (i, card) in cards.iter().enumerate() {
            let r = card_rects[i];
            glass::face(ui, r, 16.0);
            // ta: the name and its facts at the screen's sizes (they were in small print, the card's top third)
            let info = info_rects[i];
            let mut y = info.y + pad;
            let title = glass::fit_bold(ui, &card.title, info.w - 2.0 * pad, glass::TITLE);
            glass::text_bold(ui, info.x + pad, glass::baseline(ui, y, glass::TITLE), &title, glass::INK, glass::TITLE);
            y += glass::line(ui, glass::TITLE) + 4.0;
            for l in &card.lines {
                let l = glass::fit(ui, l, info.w - 2.0 * pad, glass::BODY);
                glass::text(ui, info.x + pad, glass::baseline(ui, y, glass::BODY), &l, glass::INK_SOFT, glass::BODY);
                y += glass::line(ui, glass::BODY);
            }
            // the orders, two across
            for order in &card.orders {
                let Some(b) = buttons[n] else {
                    n += 1;
                    continue;
                };
                let kind = if n == self.picked { glass::Kind::Primary } else { glass::Kind::Secondary };
                if glass::button(ui, WidgetId(BUTTON_BASE_ID + n as u32), b, order.label, kind) {
                    self.picked = n;
                    pressed = Some((order.event)());
                }
                if n == self.picked && keys.enter {
                    pressed = Some((order.event)());
                }
                n += 1;
            }
        }
        let opens = pressed.as_ref().is_some_and(|e| {
            matches!(
                e,
                GameEvent::ToggleHomunSkillWindow
                    | GameEvent::ToggleHomunculusWindow
                    | GameEvent::ToggleMercenaryWindow
                    | GameEvent::ToggleCompanionAiConfig
            )
        });
        events.extend(pressed);
        opens
    }
}

/// The button nearest `from` in the direction `d` (an offset across the way counting double and a half), as the
/// controller's focus moves in the windows
fn nearest(buttons: &[Option<Rect>], from: Rect, d: (f32, f32)) -> Option<usize> {
    let c = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let o = c(from);
    buttons
        .iter()
        .enumerate()
        .filter_map(|(i, b)| b.map(|b| (i, c(b))))
        .filter_map(|(i, p)| {
            let (vx, vy) = (p.0 - o.0, p.1 - o.1);
            let along = vx * d.0 + vy * d.1;
            let across = (vx * d.1 - vy * d.0).abs();
            (along > 4.0).then_some((along + 2.5 * across, i))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}

/// ta: a companion's card `r` laid out to use it (its buttons sat in its top third): wide and short, the name and
/// facts on the left, the orders two across on the right; else the facts on top and the orders under them; the
/// order rows share the height left (each at least `bh`, at most 1.6 of it), centred. (facts' rect, buttons)
pub(super) fn card_layout(r: Rect, info_h: f32, n: usize, bh: f32, pad: f32) -> (Rect, Vec<Rect>) {
    let rows = n.div_ceil(2).max(1) as f32;
    let side = r.w >= 2.0 * r.h && r.w > 640.0;
    let (info, area) = if side {
        let iw = (r.w * 0.36).floor();
        (Rect::new(r.x, r.y, iw, r.h), Rect::new(r.x + iw, r.y + pad, r.w - iw - pad, r.h - 2.0 * pad))
    } else {
        (Rect::new(r.x, r.y, r.w, info_h), Rect::new(r.x + pad, r.y + info_h, r.w - 2.0 * pad, r.h - info_h - pad))
    };
    let vgap = 10.0;
    let h = ((area.h - (rows - 1.0) * vgap) / rows).clamp(bh, (bh * 1.6).floor()).floor();
    let used = rows * h + (rows - 1.0) * vgap;
    let top = area.y + ((area.h - used) / 2.0).max(0.0).floor();
    let bw = ((area.w - 10.0) / 2.0).floor();
    let rects = (0..n)
        .map(|k| Rect::new(area.x + (k % 2) as f32 * (bw + 10.0), top + (k / 2) as f32 * (h + vgap), bw, h))
        .collect();
    (info, rects)
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn a_lone_companion_fills_its_page() {
        // ta: one homunculus on a landscape page: the facts left, six orders two across filling the height
        let r = Rect::new(100.0, 80.0, 1000.0, 400.0);
        let (info, b) = card_layout(r, 120.0, 6, 58.0, 14.0);
        assert!(info.w < r.w / 2.0 && info.h == r.h, "facts beside: {info:?}");
        assert_eq!(b.len(), 6);
        let bottom = b.iter().map(|x| x.y + x.h).fold(0.0, f32::max);
        assert!(bottom > r.y + r.h * 0.75, "the orders reach down the page: {bottom}");
        assert!(b.iter().all(|x| x.h >= 58.0 && x.x >= info.x + info.w && x.y + x.h <= r.y + r.h));
        // upright (narrow and tall): the facts on top, the orders under them
        let r = Rect::new(10.0, 80.0, 560.0, 700.0);
        let (info, b) = card_layout(r, 120.0, 6, 58.0, 14.0);
        assert!(info.w == r.w && b.iter().all(|x| x.y >= info.y + info.h && x.y + x.h <= r.y + r.h));
    }

    #[test]
    fn the_d_pad_moves_the_way_the_buttons_stand() {
        // two across, three rows
        let b = |x: f32, y: f32| Some(Rect::new(x, y, 100.0, 40.0));
        let buttons = [b(0.0, 0.0), b(110.0, 0.0), b(0.0, 50.0), b(110.0, 50.0), b(0.0, 100.0), b(110.0, 100.0)];
        let at = |i: usize| buttons[i].unwrap();
        assert_eq!(nearest(&buttons, at(0), (0.0, 1.0)), Some(2));
        assert_eq!(nearest(&buttons, at(0), (1.0, 0.0)), Some(1));
        assert_eq!(nearest(&buttons, at(3), (0.0, -1.0)), Some(1));
        assert_eq!(nearest(&buttons, at(5), (0.0, 1.0)), None);
    }
}
