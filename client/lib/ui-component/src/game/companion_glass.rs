//! pE (handheld): the pet, homunculus and mercenary windows as one kind of glass sheet: the companion's picture in
//! a medallion with its name and level (a field to name it while it has none), its gauges (HP, SP, hunger,
//! intimacy, experience) as bars, its numbers in two columns, and its commands as pills at the foot.
use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph as G;
use nostalre_ui::draw::TextureRef;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

/// A gauge: its label, the value as words, how full, red under a quarter when `alarm`
pub(crate) struct Gauge {
    pub label: &'static str,
    pub value: String,
    pub ratio: f32,
    pub alarm: bool,
}

/// What a companion's sheet shows
pub(crate) struct Card {
    pub window: WidgetId,
    pub title: &'static str,
    pub name: String,
    pub level: String,
    pub picture: Option<String>,
    /// ul: the client draws the companion's own head (its sprite) in the medallion: the face is left empty for it
    pub live_face: bool,
    pub gauges: Vec<Gauge>,
    /// Two columns of label and value (Atk, Def...), then lines under them (Loyalty, Expiration...)
    pub stats: Vec<(&'static str, String)>,
}

/// The ids a sheet takes: the ✕, the name field and its button
pub(crate) struct Ids {
    pub close: WidgetId,
    pub name_field: WidgetId,
    pub name_button: WidgetId,
}

/// What was tapped
#[derive(Default)]
pub(crate) struct Taps {
    pub action: Option<usize>,
    pub name: Option<String>,
    pub closed: bool,
    /// ul: with `live_face`, where the head goes: (draw call index, the medallion's inner face)
    pub face: Option<(usize, Rect)>,
}

/// The sheet; `rename` the name field while the companion can still be named; `actions` the foot's pills
pub(crate) fn sheet(ui: &mut UiFrame, card: &Card, ids: &Ids, rename: Option<&mut TextInput>, actions: &[(WidgetId, &str, bool, bool)], touch_hint: &str) -> Taps {
    let mut taps = Taps::default();
    // hb: its hints known up front: the bar takes one row (the sheet is tight upright)
    let pad: [(&[G], &str); 1] = [(&[G::A], "Choose")];
    let s = glass_sheet::open_hinted(ui, card.window, card.title, (980.0, 560.0), &pad);
    let c = s.content;
    let touch = s.touch;
    glass::face(ui, c, 14.0);
    let inner = glass::inset(c, 14.0);
    let lh = glass::line(ui, 1.0);

    // the picture, the name, the level
    // tp: upright (a narrow sheet) the picture is smaller, so the mercenary's eleven numbers fit under the gauges
    let big = (touch * if inner.w < 700.0 { 1.5 } else { 2.2 }).min(inner.h * 0.4).floor();
    let ring = Rect::new(inner.x, inner.y, big, big);
    glass::medallion(ui, ring);
    match &card.picture {
        Some(path) => glass::image(ui, glass::centred_in(ring, big * 0.8, big * 0.8), TextureRef::Named(path.clone().into()), glass::WHITE),
        None if card.live_face => {
            // the face the head is drawn into (as the HUD's status card portrait): a soft sky inside the rim
            let f = glass::inset(ring, (big * 0.09).max(5.0) + 1.0);
            glass::push(ui, glass::rounded_grad(f, f.w / 2.0, glass::rgba(214, 232, 250, 1.0), glass::rgba(176, 206, 240, 1.0)));
            taps.face = Some((ui.draw_calls.len(), f));
        }
        None => {
            let initial: String = card.name.chars().take(1).collect();
            glass::text_centered(ui, ring.x + ring.w / 2.0, glass::baseline_in(ui, ring, glass::TITLE * 1.4), &initial, glass::INK_SOFT, glass::TITLE * 1.4);
        }
    }
    let nx = ring.x + ring.w + 16.0;
    let col_w = ((inner.w - big - 16.0 - 24.0) / 2.0).floor();
    // mC: narrow (upright) the field takes the column and Name goes under it, the level beside Name
    let mut level_at = (nx, inner.y + touch + 6.0);
    // hb: how far the name's block reaches (narrow, the Name button under the field: the gauges start under it, as
    // the picture shrinks when a controller's hint bar takes the sheet's foot)
    let mut name_h = touch + 6.0 + glass::line(ui, glass::BODY);
    match rename {
        Some(input) => {
            let bw = (touch * 2.4).floor();
            // hb: stacked (upright) nothing stands right of the name: the field and Name take the whole width there,
            // on one row, before Name goes under the field
            let gw0 = big + 16.0 + col_w;
            let col_w = if inner.x + inner.w - (inner.x + gw0 + 24.0) < 240.0 { inner.x + inner.w - nx } else { col_w };
            let narrow = col_w - bw - 8.0 < 160.0;
            let fr = if narrow { Rect::new(nx, inner.y, col_w, touch) } else { Rect::new(nx, inner.y, col_w - bw - 8.0, touch) };
            let br = if narrow { Rect::new(nx, inner.y + touch + 6.0, bw, touch) } else { Rect::new(fr.x + fr.w + 8.0, fr.y, bw, touch) };
            if narrow {
                name_h = name_h.max(2.0 * touch + 6.0);
                level_at = (nx + bw + 12.0, inner.y + touch + 6.0 + (touch - glass::line(ui, glass::BODY)) / 2.0);
            }
            glass::field(ui, ids.name_field, fr, input);
            if input.text.is_empty() {
                glass::text(ui, fr.x + 12.0, glass::baseline_in(ui, fr, 1.0), &card.name, glass::INK_FAINT, 1.0);
            }
            if glass::button_enabled(ui, ids.name_button, br, "Name", glass::Kind::Secondary, !input.text.trim().is_empty()) {
                taps.name = Some(input.text.trim().to_string());
                input.text.clear();
                input.cursor_pos = 0;
            }
        }
        None => {
            let name = glass::fit_bold(ui, &card.name, col_w, glass::TITLE);
            glass::text_bold(ui, nx, glass::baseline(ui, inner.y, glass::TITLE), &name, glass::INK, glass::TITLE);
        }
    }
    glass::text(ui, level_at.0, glass::baseline(ui, level_at.1, glass::BODY), &card.level, glass::INK_SOFT, glass::BODY);

    // the gauges under the picture and name
    let mut y = inner.y + big.max(name_h) + 14.0;
    let gw = big + 16.0 + col_w;
    // the numbers on the right; mC: too narrow there (upright), under the gauges across the sheet
    let stacked = inner.x + inner.w - (inner.x + gw + 24.0) < 240.0;
    // hb: stacked (upright), the numbers go under the gauges in two columns while they fit there; where they would
    // run past the face (the homunculus: five gauges, a controller's hint bar along the foot) they go in one column
    // beside the gauges, where the sheet is empty; the gauges close up first (to a little over a line and a bar)
    let bottom = inner.y + inner.h;
    let n_stats = card.stats.len() as f32;
    let n_gauges = card.gauges.len() as f32;
    let grid_need = (n_stats / 2.0).ceil() * (lh + 4.0) + 10.0;
    let side_x = inner.x + gw + 24.0;
    let side_w = inner.x + inner.w - side_x;
    let side = stacked
        && y + n_gauges * (lh + 15.0) + grid_need > bottom
        && side_w >= 150.0
        && y + (n_stats - 1.0).max(0.0) * (lh + 2.0) + lh <= bottom;
    let gstep = if stacked && !side && n_gauges > 0.0 {
        ((bottom - y - grid_need) / n_gauges).clamp(lh + 15.0, lh + 22.0).floor()
    } else {
        lh + 22.0
    };
    let gy0 = y;
    for g in &card.gauges {
        glass_sheet::stat(ui, inner.x, inner.x + gw, y, g.label, &g.value, 1.0);
        let bar = Rect::new(inner.x, y + lh + 4.0, gw, 8.0);
        if g.label == "SP" {
            // ul (audit): SP blue, as the HUD's orb and Character's bar
            glass::bar(ui, bar, g.ratio.clamp(0.0, 1.0), glass::rgba(110, 168, 246, 1.0), glass::rgba(46, 102, 212, 1.0));
        } else {
            glass_sheet::meter(ui, bar, g.ratio, g.alarm);
        }
        y += gstep;
    }

    let rx = if stacked { inner.x } else { inner.x + gw + 24.0 };
    let rw = inner.x + inner.w - rx;
    let top = if stacked { y + 4.0 } else { inner.y };
    let half = ((rw - 20.0) / 2.0).floor();
    if side {
        let step = ((bottom - gy0 - lh) / (n_stats - 1.0).max(1.0)).clamp(lh + 2.0, lh + 12.0).floor();
        for (k, (label, value)) in card.stats.iter().enumerate() {
            glass_sheet::stat(ui, side_x, side_x + side_w, gy0 + k as f32 * step, label, value, 1.0);
        }
    } else if stacked {
        // tp (mercenary upright): the lines under the grid (Loyalty, Summons · kills, Contract ends) ran past the
        // sheet into its foot; stacked, they join the two-column grid and the rows close up to fit what is left
        let rows = (card.stats.len() as f32 / 2.0).ceil().max(1.0);
        let room = inner.y + inner.h - top;
        // the last row's line ends inside the face: the steps share what is left above it
        let step = (lh + 12.0).min((room - lh - 6.0) / (rows - 1.0).max(1.0)).max(lh + 2.0).floor();
        for (k, (label, value)) in card.stats.iter().enumerate() {
            let x = rx + (k % 2) as f32 * (half + 20.0);
            glass_sheet::stat(ui, x, x + half, top + (k / 2) as f32 * step, label, value, 1.0);
        }
    } else {
        let step = lh + 12.0;
        let (grid, lines): (Vec<_>, Vec<_>) = card.stats.iter().enumerate().partition(|(k, _)| *k < 8);
        for (k, (label, value)) in grid {
            let col = (k % 2) as f32;
            let row = (k / 2) as f32;
            let x = rx + col * (half + 20.0);
            glass_sheet::stat(ui, x, x + half, top + row * step, label, value, 1.0);
        }
        let mut ly = inner.y + 4.0 * step + 10.0;
        if !lines.is_empty() {
            glass::rule(ui, rx, ly - 6.0, rw);
        }
        for (_, (label, value)) in lines {
            glass_sheet::stat(ui, rx, rx + rw, ly, label, value, 1.0);
            ly += step;
        }
    }

    let (tapped, start) = s.actions(ui, actions);
    taps.action = tapped;
    s.hints(ui, start, &pad, touch_hint);
    taps.closed = s.close(ui, ids.close);
    taps
}
