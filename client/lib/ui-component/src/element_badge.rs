//! mf: a small element-coloured corner on an icon whose element changes under one picture (Mild Wind's and a Sage's
//! endows, a converter's weapon property, Mild Wind and Stem Spear on the hotbar; `nostalre_game::element_mark`).
//! No text: the element's name is in the status's tap note or the tooltip. Colours: the usual element colours in the
//! Standard palette; with a colour-blind palette (mJ, Settings › Comfort › Colours) Okabe and Ito's set, the elements
//! kept apart in lightness too.
use crate::hud::style;
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_ui::frame::UiFrame;
use nostalre_ui::rect::Rect;

const fn rgb(c: u32) -> [f32; 4] {
    [((c >> 16) & 0xff) as f32 / 255.0, ((c >> 8) & 0xff) as f32 / 255.0, (c & 0xff) as f32 / 255.0, 1.0]
}

/// Neutral, Water, Earth, Fire, Wind, Poison, Holy, Shadow, Ghost, Undead
const STANDARD: [u32; 10] = [0xb4b4b4, 0x2f7bff, 0xa0703a, 0xff4a1c, 0x3cc24a, 0x9b4fc8, 0xffe36a, 0x2c1f45, 0xc6b2ff, 0x6c7a5e];
/// Okabe and Ito: water blue, earth orange, fire vermilion, wind bluish green, holy yellow, shadow black, ghost sky
/// blue, poison reddish purple
const COLOUR_BLIND: [u32; 10] = [0xb4b4b4, 0x0072b2, 0xe69f00, 0xd55e00, 0x009e73, 0xcc79a7, 0xf0e442, 0x111111, 0x56b4e9, 0x7a7a7a];

/// The element's colour in the palette picked
pub fn colour(element: u8) -> [f32; 4] {
    let table = if crate::palette::mode() == 0 { &STANDARD } else { &COLOUR_BLIND };
    rgb(table[usize::from(element).min(9)])
}

fn triangle(a: [f32; 2], b: [f32; 2], c: [f32; 2], color: [f32; 4]) -> (Vec<UiVertex>, Vec<u32>) {
    let v = |p: [f32; 2]| UiVertex { position: p, tex_coord: [0.5, 0.5], color };
    (vec![v(a), v(b), v(c)], vec![0, 1, 2])
}

/// The corner's size on an icon `side` across: about a third of it, at least 7
pub fn corner_size(side: f32) -> f32 {
    (side * 0.36).max(7.0).floor()
}

/// The mark: a triangle in `r`'s top-right corner in the element's colour, an edge along its long side (dark; light
/// for Shadow) so it reads on any icon; `alpha` for a faint slot
pub fn corner(ui: &mut UiFrame, r: Rect, element: u8, alpha: f32) {
    let s = corner_size(r.w.min(r.h));
    let (x1, y0) = (r.x + r.w, r.y);
    let edge = 1.5;
    let c = colour(element);
    // a dark element (Shadow) gets a light edge, the others a dark one
    let dark = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] < 0.2;
    let rim = if dark { [0.92, 0.9, 1.0, 0.9 * alpha] } else { [0.05, 0.06, 0.1, 0.8 * alpha] };
    style::push_white(ui, triangle([x1 - s - edge, y0], [x1, y0], [x1, y0 + s + edge], rim));
    style::push_white(ui, triangle([x1 - s, y0], [x1, y0], [x1, y0 + s], [c[0], c[1], c[2], alpha]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_element_has_its_own_colour_in_each_palette() {
        for table in [&STANDARD, &COLOUR_BLIND] {
            for (i, a) in table.iter().enumerate() {
                for b in &table[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
        // the elements Mild Wind and Stem Spear go through stay apart in lightness with a colour-blind palette
        let light = |c: u32| {
            let c = rgb(c);
            0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
        };
        let used = [1usize, 2, 3, 4, 6, 7, 8];
        for (i, &a) in used.iter().enumerate() {
            for &b in &used[i + 1..] {
                let (la, lb) = (light(COLOUR_BLIND[a]), light(COLOUR_BLIND[b]));
                let near = (la - lb).abs() < 0.04;
                // a pair this close in lightness differs in hue a colour-blind eye keeps (blue against orange)
                assert!(!near || (COLOUR_BLIND[a] & 0xff) .abs_diff(COLOUR_BLIND[b] & 0xff) > 0x60, "{a} {b}");
            }
        }
        assert_eq!(corner_size(26.0), 9.0);
    }
}
