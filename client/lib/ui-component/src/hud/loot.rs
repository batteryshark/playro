//! d28 (TODO 15d): loot you can read at a glance, out of the action. Drops on the ground glow by rarity (cards gold,
//! equipment purple, the rest no glow), a soft ring round each on the ground; what comes into the bag runs down a
//! short feed at the left under the status card (icon, name × count, the rarity's colour on its edge), each line
//! fading out after a few seconds.
//! pj (d57o): no button on the lines (sg's Junk pill on every line was clutter). A tap on a common line, or a hold on
//! any line but a card's, opens that one line's actions beside it: Junk and Details. A tap on equipment or a card
//! still opens its sheet at once; a controller's View + L3 still marks the newest pickup junk.
use crate::glass as g;
use nostalre_game::item::ItemType;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

/// How rare a drop is, for its glow and its feed line
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Equipment,
    Card,
}

impl Rarity {
    pub fn of(kind: ItemType) -> Self {
        match kind {
            ItemType::Card => Rarity::Card,
            ItemType::Weapon | ItemType::Armor | ItemType::ShadowGear => Rarity::Equipment,
            _ => Rarity::Common,
        }
    }

    pub fn colour(self) -> [f32; 4] {
        // mJ: the colour-blind palette's pair
        let (card, equipment) = crate::palette::rarity(g::rgba(255, 206, 84, 1.0), g::rgba(190, 120, 255, 1.0));
        match self {
            Rarity::Card => card,
            Rarity::Equipment => equipment,
            Rarity::Common => g::rgba(225, 232, 244, 1.0),
        }
    }
}

/// A drop on the ground: its ring on the ground (projected by the client), how rare it is
#[derive(Debug, Clone, PartialEq)]
pub struct LootGlow {
    pub centre: [f32; 2],
    pub ring: Vec<[f32; 2]>,
    pub rarity: Rarity,
    /// mG: a card or rare equipment with Rare drop beam on: seconds since it came into view (its beam rises and
    /// fades over the first `BEAM_SECS`, then a glint every `GLINT_EVERY`); None: no beam
    pub beam_age: Option<f32>,
}

/// mG: the beam's life and the glint's period, seconds
pub const BEAM_SECS: f32 = 3.0;
const GLINT_EVERY: f32 = 2.4;
const GLINT_SECS: f32 = 0.45;

/// mG: the beam over a rare drop: a column of the rarity's light fading upwards (strong as it lands, then gone),
/// and a four-point glint that flashes now and then
fn beam(ui: &mut UiFrame, gl: &LootGlow, age: f32) {
    let c = gl.rarity.colour();
    let (min_x, max_x) = gl.ring.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let span = (max_x - min_x).max(8.0);
    if age < BEAM_SECS {
        // rises over a quarter second, holds, fades over the last second
        let rise = (age / 0.25).clamp(0.0, 1.0);
        let fade = ((BEAM_SECS - age) / 1.0).clamp(0.0, 1.0);
        let a = rise * fade;
        let h = span * 4.5 * (0.6 + 0.4 * rise);
        let w = span * 0.32;
        let r = Rect::new(gl.centre[0] - w / 2.0, gl.centre[1] - h, w, h);
        g::push(ui, g::rounded_grad(r, w / 2.0, [c[0], c[1], c[2], 0.0], [c[0], c[1], c[2], 0.55 * a]));
        let core = Rect::new(gl.centre[0] - w * 0.15, gl.centre[1] - h * 0.85, w * 0.3, h * 0.85);
        g::push(ui, g::rounded_grad(core, w * 0.15, [1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 0.7 * a]));
    }
    // the glint: a small star just over the drop, flashing for GLINT_SECS every GLINT_EVERY
    let phase = age % GLINT_EVERY;
    if phase < GLINT_SECS {
        let t = phase / GLINT_SECS;
        let s = (t * std::f32::consts::PI).sin();
        let size = span * 0.55 * s;
        let thin = size * 0.18;
        let at = [gl.centre[0] + span * 0.15, gl.centre[1] - span * 0.55];
        let col = [1.0, 1.0, 1.0, 0.95 * s];
        for (dx, dy) in [(size, 0.0), (0.0, size)] {
            let (px, py) = (if dy == 0.0 { 0.0 } else { thin }, if dx == 0.0 { 0.0 } else { thin });
            let tip_a = [at[0] - dx, at[1] - dy];
            let tip_b = [at[0] + dx, at[1] + dy];
            let side_a = [at[0] - px, at[1] - py];
            let side_b = [at[0] + px, at[1] + py];
            g::push(ui, g::triangle(tip_a, side_a, tip_b, col));
            g::push(ui, g::triangle(tip_a, side_b, tip_b, col));
        }
        g::push(ui, g::rounded(Rect::new(at[0] - thin * 1.5, at[1] - thin * 1.5, thin * 3.0, thin * 3.0), thin * 1.5, [c[0], c[1], c[2], 0.9 * s]));
    }
}

/// The rings under the drops that have a rarity (drawn first: under the HUD)
pub fn glows(ui: &mut UiFrame, glows: &[LootGlow]) {
    let pulse = 0.8 + 0.2 * (ui.elapsed_secs * 3.0).sin();
    for gl in glows.iter().filter(|g| g.rarity != Rarity::Common && g.ring.len() >= 3) {
        let c = gl.rarity.colour();
        let n = gl.ring.len();
        // a soft fill, then a brighter rim
        for i in 0..n {
            let (a, b) = (gl.ring[i], gl.ring[(i + 1) % n]);
            g::push(ui, g::triangle(gl.centre, a, b, [c[0], c[1], c[2], 0.22 * pulse]));
            g::push(ui, g::line_mesh(a, b, 2.5, [c[0], c[1], c[2], 0.85 * pulse]));
        }
        if let Some(age) = gl.beam_age {
            beam(ui, gl, age);
        }
    }
}

const FEED_MAX: usize = 4;
const FEED_SECS: f32 = 4.0;
const FEED_FADE: f32 = 0.6;

#[derive(Debug, Clone)]
struct FeedLine {
    name: String,
    count: u16,
    icon: Option<String>,
    rarity: Rarity,
    /// The UI's clock when it was first drawn
    born: Option<f32>,
    /// mH-2: the bag's index of the item (a tap on an equipment or card line opens its sheet, which compares)
    item: Option<u16>,
    /// sg: the item's id (its actions' Junk marks it junk) and whether it is junk already
    item_id: Option<u32>,
    junk: bool,
}

/// mH-2: the feed's lines' taps, 15240..15243
const LINE_BASE: u32 = 15240;

/// pj: the open line's actions (one line's at a time): Junk, Details (the sim scripts' tap_target)
pub const JUNK_ID: u32 = 15244;
pub const DETAILS_ID: u32 = 15245;

/// pj: how long a pickup line is held to open its actions, seconds
pub const HOLD_SECS: f32 = 0.5;

/// pj: how long a line with its actions open stays before it starts its usual fade, seconds
pub const OPEN_SECS: f32 = 6.0;

/// pj: what a tap on a pickup line does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineTap {
    /// equipment or a card: its sheet (mH-2)
    Sheet(u16),
    /// a common item: its actions open (or close)
    Actions,
    None,
}

/// pj: what a finger on the feed's lines did this frame
#[derive(Debug, Clone, PartialEq, Eq)]
enum Press {
    None,
    /// held `HOLD_SECS`: the line's actions opened
    Opened,
    /// a short press let go on the line (its name)
    Tap(String),
}

/// What came into the bag lately
#[derive(Debug, Default)]
pub struct LootFeed {
    lines: Vec<FeedLine>,
    /// pj: the line whose actions show (its name), and when they opened (the UI's clock)
    open: Option<String>,
    opened: f32,
    /// pj: the line a finger is on: its name, since when, and whether its hold opened the actions (then its
    /// release is no tap)
    hold: Option<(String, f32, bool)>,
    /// sg: the Junk action tapped (the item id), taken by the client
    junk_tap: Option<u32>,
    /// pj: the open line the client last logged
    told: Option<String>,
    /// pj: where the feed took taps when last drawn (its lines' and the actions' tap areas): a finger down
    /// anywhere else closes the actions (`pressed_at`)
    hits: Vec<Rect>,
}

impl LootFeed {
    pub fn push(&mut self, name: String, count: u16, icon: Option<String>, rarity: Rarity) {
        // the same item again while its line shows: its count grows
        if let Some(l) = self.lines.iter_mut().find(|l| l.name == name) {
            l.count = l.count.saturating_add(count);
            l.born = None;
            return;
        }
        self.lines.push(FeedLine { name, count, icon, rarity, born: None, item: None, item_id: None, junk: false });
        if self.lines.len() > FEED_MAX {
            self.lines.remove(0);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// mH-2: the line named `name` is the bag's item at `index`; sg: its item id, and whether it is junk already
    pub fn link(&mut self, name: &str, index: u16, item_id: u32, junk: bool) {
        if let Some(l) = self.lines.iter_mut().find(|l| l.name == name) {
            l.item = Some(index);
            l.item_id = Some(item_id);
            l.junk = junk;
        }
    }

    /// sg: a line that can be marked junk: its item known, not a card, not junk yet
    fn junkable(l: &FeedLine) -> bool {
        l.item_id.is_some() && l.rarity != Rarity::Card && !l.junk
    }

    /// pj: a line with actions (Junk, Details): in the bag, not a card
    fn has_actions(l: &FeedLine) -> bool {
        l.item.is_some() && l.item_id.is_some() && l.rarity != Rarity::Card
    }

    /// pj: what a tap on the line does: equipment and cards their sheet, a common item its actions
    fn tap_of(l: &FeedLine) -> LineTap {
        match l.item {
            None => LineTap::None,
            Some(i) if l.rarity != Rarity::Common => LineTap::Sheet(i),
            Some(_) if Self::has_actions(l) => LineTap::Actions,
            Some(_) => LineTap::None,
        }
    }

    /// pj: the line named `name` tapped (a short press let go on it): its sheet's bag index, or its actions open
    /// (closed when they were open)
    fn tap(&mut self, name: &str, now: f32) -> Option<u16> {
        let l = self.lines.iter_mut().find(|l| l.name == name)?;
        match Self::tap_of(l) {
            LineTap::Sheet(i) => {
                l.born = Some(now);
                self.open = None;
                Some(i)
            }
            LineTap::Actions => {
                l.born = Some(now);
                self.open = if self.open.as_deref() == Some(name) { None } else { Some(name.to_string()) };
                self.opened = now;
                None
            }
            LineTap::None => None,
        }
    }

    /// pj: this frame a finger is on the line `down` (None: on none; `finger`: a finger is down somewhere). A hold
    /// of `HOLD_SECS` on a line with actions opens them, once; a short press let go on its line is a tap (as iOS
    /// does it: on the release, so a hold never opens a sheet; a finger slid off is no tap)
    fn press(&mut self, down: Option<&str>, finger: bool, now: f32) -> Press {
        let Some(name) = down else {
            return match self.hold.take() {
                Some((n, _, false)) if !finger => Press::Tap(n),
                _ => Press::None,
            };
        };
        match &mut self.hold {
            Some((n, t, fired)) if n == name => {
                if *fired || now - *t < HOLD_SECS {
                    return Press::None;
                }
                *fired = true;
                let Some(l) = self.lines.iter_mut().find(|l| l.name == name && Self::has_actions(l)) else { return Press::None };
                l.born = Some(now);
                self.open = Some(name.to_string());
                self.opened = now;
                Press::Opened
            }
            _ => {
                self.hold = Some((name.to_string(), now, false));
                Press::None
            }
        }
    }

    /// pj: the line whose actions show (its name)
    pub fn open_line(&self) -> Option<&str> {
        self.open.as_deref()
    }

    /// pj: a finger came down at `x`, `y` (UI points; the client, from every press, the world's included: a tap on
    /// the world never reaches the UI as a click). Off the feed it closes the open actions, and the tap goes on to
    /// do what it does (walk, attack, a button), as a tap off the text input does with the keyboard. True when it
    /// closed them
    pub fn pressed_at(&mut self, x: f32, y: f32) -> bool {
        if self.open.is_none() || self.hits.iter().any(|r| r.contains(x, y)) {
            return false;
        }
        self.open = None;
        true
    }

    /// pj: the open line when it changed since the last call (Some(None): closed), for the client's log
    pub fn open_changed(&mut self) -> Option<Option<String>> {
        (self.told != self.open).then(|| {
            self.told = self.open.clone();
            self.open.clone()
        })
    }

    /// pj: the open line's Junk: the item marked (its id, for the client); the actions close
    fn junk_open(&mut self, now: f32) -> Option<u32> {
        let name = self.open.take()?;
        let l = self.lines.iter_mut().find(|l| l.name == name && Self::junkable(l))?;
        l.junk = true;
        l.born = Some(now);
        l.item_id
    }

    /// pj: the open line's Details: its sheet (the bag index); the actions close
    fn details_open(&mut self) -> Option<u16> {
        let name = self.open.take()?;
        self.lines.iter().find(|l| l.name == name).and_then(|l| l.item)
    }

    /// pj: the name of the pickup line of item `item_id`, while it shows (the client's "Marked junk" note)
    pub fn name_of(&self, item_id: u32) -> Option<&str> {
        self.lines.iter().find(|l| l.item_id == Some(item_id)).map(|l| l.name.as_str())
    }

    /// sg: View + L3: the newest pickup that can be marked junk (its item id); its line stays a while
    pub fn mark_newest_junk(&mut self) -> Option<u32> {
        let i = self.lines.iter().rposition(Self::junkable)?;
        let l = &mut self.lines[i];
        l.junk = true;
        l.born = None;
        l.item_id
    }

    /// sg: the Junk action tapped this frame (the item id)
    pub fn take_junk_tap(&mut self) -> Option<u32> {
        self.junk_tap.take()
    }

    /// le: the newest line that opens a sheet (equipment or a card, its bag index known): what a controller's
    /// View + R3 opens, as a tap on it does
    fn newest_openable(&self) -> Option<usize> {
        self.lines.iter().rposition(|l| l.item.is_some() && l.rarity != Rarity::Common)
    }

    /// le: the controller's way in (View + R3): the newest equipment or card line's bag index; its line stays a
    /// while longer
    pub fn open_newest(&mut self) -> Option<u16> {
        let i = self.newest_openable()?;
        let l = &mut self.lines[i];
        l.born = None;
        l.item
    }
}

/// pj: a line's (or its action's) tap area: a finger's room, but no taller than its row, so a tap never lands on
/// the line above or below as well (the rows are closer than a finger)
fn row_hit(ui: &UiFrame, r: Rect) -> Rect {
    let hit = ui.touch_hit(r);
    let top = hit.y.max(r.y - 2.0);
    let bottom = (hit.y + hit.h).min(r.y + r.h + 2.0);
    Rect::new(hit.x, top, hit.w, bottom - top)
}

/// The feed in a column `w` wide from `x`, its newest line's bottom at `bottom`, older lines above it, each line
/// centred in the column
/// mH-2: returns the bag index of an equipment or card line tapped (touch): its sheet opens, comparing it with
/// what is worn; pj: or of the open line's Details
/// le: `pad`: a controller plays (its glyphs): the newest such line shows "View R3 Details" beside it
/// pj (touch): a tap on a common line, or a hold on any line but a card's, opens its actions beside it (Junk,
/// Details); a second tap on the line or a finger down anywhere else (a control, the world) closes them, else they
/// fade with the line
pub fn feed(ui: &mut UiFrame, feed: &mut LootFeed, x: f32, bottom: f32, w: f32, pad: Option<crate::pad_glyph::PadStyle>) -> Option<u16> {
    let mut tapped = None;
    let now = ui.elapsed_secs;
    feed.lines.retain(|l| l.born.is_none_or(|b| now - b < FEED_SECS));
    if feed.open.as_ref().is_some_and(|o| !feed.lines.iter().any(|l| &l.name == o)) || ui.ctx.pad_labels {
        feed.open = None;
    }
    let hinted = pad.and_then(|_| feed.newest_openable());
    let touch = !ui.ctx.pad_labels;
    let mut down_on: Option<String> = None;
    feed.hits.clear();
    let mut action: Option<u32> = None;
    let mut on_feed = false;
    let scale = 0.85;
    let lh = g::line(ui, scale);
    let h = (lh + 8.0).ceil();
    let mut y = bottom - feed.lines.len() as f32 * (h + 4.0) + 4.0;
    let keep = feed.open.clone().filter(|_| now - feed.opened < OPEN_SECS);
    for (n, l) in feed.lines.iter_mut().enumerate() {
        // pj: a line with its actions open stays (fully shown) a while longer
        if keep.as_deref() == Some(l.name.as_str()) {
            l.born = Some(now - 0.15);
        }
        let born = *l.born.get_or_insert(now);
        let age = now - born;
        let alpha = ((FEED_SECS - age) / FEED_FADE).clamp(0.0, 1.0) * (age / 0.15).clamp(0.0, 1.0);
        let label = if l.count > 1 { format!("{} × {}", l.name, l.count) } else { l.name.clone() };
        // d33: measured as drawn (bold; d28 measured regular text, so bold names ran into the right edge), even
        // padding, the icon's room only when there is one, the box as wide as its text up to `w`, an ellipsis only
        // when the name does not fit
        const PAD_L: f32 = 12.0;
        const PAD_R: f32 = 12.0;
        const GAP: f32 = 6.0;
        let icon = (lh + 2.0).floor();
        let icon_room = if l.icon.is_some() { icon + GAP } else { 0.0 };
        let text = g::fit_bold(ui, &label, (w - PAD_L - icon_room - PAD_R).max(0.0), scale);
        let tw = g::measure_bold(ui, &text, scale);
        let lw = (PAD_L + icon_room + tw + PAD_R).ceil().min(w);
        let r = Rect::new((x + (w - lw) / 2.0).floor(), y, lw, h);
        let open = touch && feed.open.as_deref() == Some(l.name.as_str());
        let fill = if open { [0.10, 0.14, 0.26, 0.75 * alpha] } else { [0.02, 0.04, 0.1, 0.55 * alpha] };
        g::push(ui, g::rounded(r, h / 2.0, fill));
        let c = l.rarity.colour();
        g::push(ui, g::rounded(Rect::new(r.x + 4.0, r.y + 5.0, 3.0, r.h - 10.0), 1.5, [c[0], c[1], c[2], alpha]));
        if let Some(path) = &l.icon {
            g::image(ui, Rect::new(r.x + PAD_L, r.y + ((h - icon) / 2.0).floor(), icon, icon), TextureRef::Named(path.clone().into()), [1.0, 1.0, 1.0, alpha]);
        }
        let colour = if l.rarity == Rarity::Common { [1.0, 1.0, 1.0, alpha] } else { [c[0], c[1], c[2], alpha] };
        g::text_bold(ui, (r.x + PAD_L + icon_room).floor(), g::baseline_in(ui, r, scale), &text, colour, scale);
        // mH-2: equipment and cards: a tap opens the item's sheet (equipment compared with what is worn); pj: a
        // common line's tap, or any line's hold (not a card's), its actions
        if touch && LootFeed::tap_of(l) != LineTap::None {
            let hit = row_hit(ui, r);
            feed.hits.push(hit);
            let resp = ui.interact(nostalre_ui::frame::WidgetId(LINE_BASE + n as u32), hit);
            // d56: not through a window over the line
            let free = !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y);
            if resp.hovered() && free {
                on_feed = true;
                if ui.ctx.mouse_down {
                    down_on = Some(l.name.clone());
                }
            }
        }
        // pj: the open line's actions beside it, on its left (on the right they ran into the HUD's Talk and skill
        // buttons in landscape): Junk (Marked once it is), Details
        if open {
            // fx1 (rv1 E1): the HUD's glass buttons' look (navy, gold rim), larger type and taller than the line
            let ps = 0.95;
            let pills = [(JUNK_ID, if l.junk { "Marked" } else { "Junk" }, !l.junk), (DETAILS_ID, "Details", true)];
            // at least a finger wide, so the two never share a tap (touch_hit would widen them into each other)
            let widths = pills.map(|(_, label, _)| (g::measure_bold(ui, label, ps) + 22.0).max(ui.touch_min()).ceil());
            let mut px = r.x - widths.iter().map(|w| w + 6.0).sum::<f32>();
            for ((id, label, live), pw) in pills.into_iter().zip(widths) {
                let ph = (h + 10.0).max(32.0).floor();
                let pr = Rect::new(px, (r.y + h - ph).floor(), pw, ph);
                let (fill, ink) = if live { ([0.05, 0.1, 0.22, 0.9 * alpha], [1.0, 1.0, 1.0, alpha]) } else { ([0.30, 0.32, 0.38, 0.6 * alpha], [1.0, 1.0, 1.0, 0.7 * alpha]) };
                g::push(ui, g::rounded(pr, ph / 2.0, [0.94, 0.82, 0.52, 0.9 * alpha]));
                g::push(ui, g::rounded(g::inset(pr, 1.5), ph / 2.0 - 1.5, fill));
                g::text_centered(ui, pr.x + pr.w / 2.0, g::baseline_in(ui, pr, ps), label, ink, ps);
                let hit = row_hit(ui, pr);
                feed.hits.push(hit);
                let resp = ui.interact(nostalre_ui::frame::WidgetId(id), hit);
                if resp.hovered() {
                    on_feed = true;
                }
                if live && resp.clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
                    action = Some(id);
                }
                px += pw + 6.0;
            }
        }
        let hint_x = r.x + r.w + 4.0;
        // le: a controller: View + R3 opens the newest equipment or card line's sheet; the glyphs say so beside it
        // (pj: sg's "View L3 Junk" hint is gone; View + L3 still marks the newest pickup junk, Controls lists it)
        if let Some(style) = pad
            && hinted == Some(n)
        {
            use crate::pad_glyph::{hint, PadGlyph};
            let size = (h * 0.62).floor();
            let ink = [1.0, 1.0, 1.0, 0.9 * alpha];
            let hw = (2.0 * size + 12.0 + g::measure_bold(ui, "Details", 0.72) + 12.0).ceil();
            g::push(ui, g::rounded(Rect::new(hint_x, r.y, hw, h), h / 2.0, [0.02, 0.04, 0.1, 0.45 * alpha]));
            hint(ui, style, &[PadGlyph::View, PadGlyph::R3], hint_x + 6.0, r.y + h / 2.0, size, "Details", ink, 0.72, alpha);
        }
        y += h + 4.0;
    }
    if !touch {
        return tapped;
    }
    match action {
        Some(JUNK_ID) => feed.junk_tap = feed.junk_open(now),
        Some(_) => tapped = feed.details_open(),
        // a tap on another control closes the actions (a tap on the world: `pressed_at`, from the client)
        None if (ui.ctx.mouse_clicked || ui.ctx.mouse_down) && !on_feed => feed.open = None,
        None => {}
    }
    if let Press::Tap(name) = feed.press(down_on.as_deref(), ui.ctx.mouse_down, now) {
        tapped = feed.tap(&name, now);
    }
    tapped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feed_merges_repeats_and_keeps_the_last_few() {
        let mut f = LootFeed::default();
        f.push("Jellopy".into(), 1, None, Rarity::Common);
        f.push("Jellopy".into(), 2, None, Rarity::Common);
        assert_eq!(f.lines.len(), 1);
        assert_eq!(f.lines[0].count, 3);
        for i in 0..6 {
            f.push(format!("Item {i}"), 1, None, Rarity::Common);
        }
        assert_eq!(f.lines.len(), FEED_MAX);
        assert_eq!(Rarity::of(ItemType::Card), Rarity::Card);
        assert_eq!(Rarity::of(ItemType::Weapon), Rarity::Equipment);
    }

    /// le: View + R3 opens the newest equipment or card line (as a tap does); common items and lines not yet in
    /// the bag are passed over
    #[test]
    fn the_controller_opens_the_newest_gear_or_card_line() {
        let mut f = LootFeed::default();
        assert_eq!(f.open_newest(), None);
        f.push("Knife".into(), 1, None, Rarity::Equipment);
        f.link("Knife", 5, 1201, false);
        f.push("Poring Card".into(), 1, None, Rarity::Card);
        f.link("Poring Card", 9, 4001, false);
        f.push("Jellopy".into(), 1, None, Rarity::Common);
        f.link("Jellopy", 3, 909, false);
        f.push("Main Gauche".into(), 1, None, Rarity::Equipment);
        assert_eq!(f.open_newest(), Some(9), "the newest with a bag index, not Jellopy");
        f.link("Main Gauche", 11, 1207, false);
        assert_eq!(f.open_newest(), Some(11));
    }

    /// sg: View + L3 marks the newest pickup junk: never a card, never one junk already, nothing not in the bag yet
    #[test]
    fn the_controller_marks_the_newest_pickup_junk() {
        let mut f = LootFeed::default();
        assert_eq!(f.mark_newest_junk(), None);
        f.push("Jellopy".into(), 1, None, Rarity::Common);
        f.link("Jellopy", 3, 909, false);
        f.push("Poring Card".into(), 1, None, Rarity::Card);
        f.link("Poring Card", 9, 4001, false);
        f.push("Fluff".into(), 1, None, Rarity::Common);
        f.link("Fluff", 4, 914, true);
        f.push("Knife".into(), 1, None, Rarity::Equipment);
        assert_eq!(f.mark_newest_junk(), Some(909), "not the Knife (no bag index yet), Fluff (junk already) or the card");
        assert_eq!(f.mark_newest_junk(), None, "Jellopy is junk now");
        f.link("Knife", 5, 1201, false);
        assert_eq!(f.mark_newest_junk(), Some(1201));
    }

    fn feed_of_three() -> LootFeed {
        let mut f = LootFeed::default();
        f.push("Jellopy".into(), 10, None, Rarity::Common);
        f.link("Jellopy", 3, 909, false);
        f.push("Knife".into(), 1, None, Rarity::Equipment);
        f.link("Knife", 5, 1201, false);
        f.push("Poring Card".into(), 1, None, Rarity::Card);
        f.link("Poring Card", 9, 4001, false);
        f.push("Fluff".into(), 1, None, Rarity::Common);
        f
    }

    /// pj: a tap on a common line opens its actions (again: closes them); on equipment or a card its sheet at once
    /// (mH-2, the actions close); a line not in the bag yet does nothing
    #[test]
    fn a_tap_opens_a_common_lines_actions_and_a_gears_sheet() {
        let mut f = feed_of_three();
        assert_eq!(f.tap("Jellopy", 1.0), None);
        assert_eq!(f.open_line(), Some("Jellopy"));
        assert_eq!(f.tap("Jellopy", 1.5), None);
        assert_eq!(f.open_line(), None, "a second tap closes them");
        f.tap("Jellopy", 2.0);
        assert_eq!(f.tap("Knife", 2.2), Some(5), "gear: its sheet");
        assert_eq!(f.open_line(), None);
        assert_eq!(f.tap("Poring Card", 2.4), Some(9), "a card: its sheet");
        assert_eq!(f.tap("Fluff", 2.6), None, "not in the bag yet");
        assert_eq!(f.open_line(), None);
    }

    /// pj: a press is a tap on its release; a hold of HOLD_SECS opens the actions of any line but a card's, and
    /// its release is no tap (no sheet); a finger slid off the line is no tap
    #[test]
    fn a_hold_opens_the_actions_and_its_release_is_no_tap() {
        let mut f = feed_of_three();
        assert_eq!(f.press(Some("Knife"), true, 0.0), Press::None);
        assert_eq!(f.press(None, false, 0.1), Press::Tap("Knife".into()), "a short press let go: a tap");
        assert_eq!(f.press(Some("Knife"), true, 1.0), Press::None);
        assert_eq!(f.press(Some("Knife"), true, 1.3), Press::None);
        assert_eq!(f.press(Some("Knife"), true, 1.0 + HOLD_SECS), Press::Opened);
        assert_eq!(f.open_line(), Some("Knife"));
        assert_eq!(f.press(Some("Knife"), true, 2.0), Press::None, "once per press");
        assert_eq!(f.press(None, false, 2.1), Press::None, "the release opens no sheet");
        assert_eq!(f.press(Some("Poring Card"), true, 3.0), Press::None);
        assert_eq!(f.press(Some("Poring Card"), true, 4.0), Press::None, "a card has no actions");
        assert_eq!(f.open_line(), Some("Knife"));
        assert_eq!(f.press(None, false, 4.1), Press::None);
        assert_eq!(f.press(Some("Jellopy"), true, 5.0), Press::None);
        assert_eq!(f.press(None, true, 5.1), Press::None, "slid off, the finger still down");
        assert_eq!(f.press(None, false, 5.2), Press::None);
    }

    /// pj: the actions: Junk marks the open line's item (once; the actions close), Details opens its sheet
    #[test]
    fn junk_marks_the_open_line_and_details_opens_its_sheet() {
        let mut f = feed_of_three();
        assert_eq!(f.junk_open(0.0), None, "nothing open");
        f.tap("Jellopy", 0.0);
        assert_eq!(f.junk_open(0.1), Some(909));
        assert_eq!(f.open_line(), None);
        f.tap("Jellopy", 0.2);
        assert_eq!(f.junk_open(0.3), None, "junk already");
        f.tap("Jellopy", 0.4);
        assert_eq!(f.details_open(), Some(3));
        assert_eq!(f.open_line(), None);
        assert_eq!(f.open_changed(), None, "opened and closed since: nothing to tell");
        f.tap("Fluff", 0.5);
        f.tap("Jellopy", 0.5);
        assert_eq!(f.open_changed(), Some(Some("Jellopy".into())));
        assert_eq!(f.open_changed(), None);
        f.tap("Jellopy", 0.6);
        assert_eq!(f.open_changed(), Some(None));
        // a finger down off the feed (the world) closes them; on the feed's tap areas it leaves them to the feed
        f.tap("Jellopy", 0.7);
        f.hits = vec![Rect::new(100.0, 400.0, 120.0, 30.0)];
        assert!(!f.pressed_at(150.0, 410.0), "on a line: the feed's own tap");
        assert_eq!(f.open_line(), Some("Jellopy"));
        assert!(f.pressed_at(500.0, 120.0), "on the world: closed");
        assert_eq!(f.open_line(), None);
        assert!(!f.pressed_at(500.0, 120.0), "nothing open: nothing to close");
        assert_eq!(f.name_of(909), Some("Jellopy"));
        assert_eq!(f.name_of(1), None);
        assert_eq!(f.mark_newest_junk(), Some(1201), "View + L3: the Knife now (Jellopy is junk, the card never)");
    }
}
