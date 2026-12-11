//! d57b: the world map's fog layer without kRO's map grid.
//!
//! kRO's painted world map (`worldmap.bmp`) carries a faint grid of one-texel light lines, the borders of the maps it
//! was laid out on. Lit, under the minimaps, they read as part of the art; through the fog's dark tint (fw) they were
//! the only detail left, a grid of map borders across the dark continent. The fog layer is drawn from a copy with
//! those lines taken out: a texel that is a one-texel light ridge across (brighter than both its neighbours on one
//! axis), where the texel next to it along the line is one too, takes the mean of those two neighbours.

use image::RgbaImage;

/// The fog layer's texture key (built from the painted world map, not in any GRF)
pub const FOG_WORLD_TEXTURE: &str = nostalre_resources::ui::WORLDMAP_FOG;

/// How much brighter (red + green) than both neighbours a texel must be to be part of a line
const RIDGE: i32 = 12;

/// `img` without its one-texel light lines (vertical and horizontal); returns how many texels were changed
pub fn without_grid_lines(img: &mut RgbaImage) -> usize {
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return 0;
    }
    let src = img.clone();
    let lum = |x: u32, y: u32| {
        let p = src.get_pixel(x, y);
        p[0] as i32 + p[1] as i32
    };
    // a vertical ridge at (x, y): brighter than left and right
    let v_ridge = |x: u32, y: u32| x > 0 && x + 1 < w && lum(x, y) > lum(x - 1, y).max(lum(x + 1, y)) + RIDGE;
    let h_ridge = |x: u32, y: u32| y > 0 && y + 1 < h && lum(x, y) > lum(x, y - 1).max(lum(x, y + 1)) + RIDGE;
    // the colour only: a texel keeps its own alpha (the painted map's keyed-out texels stay as they are)
    let mean = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| {
        image::Rgba([0, 1, 2, 3].map(|i| if i == 3 { 255 } else { ((a[i] as u16 + b[i] as u16) / 2) as u8 }))
    };
    let opaque = |x: u32, y: u32| src.get_pixel(x, y)[3] == 255;
    // a texel is only mended from opaque neighbours (a keyed-out texel's black would read as dark land)
    let around_opaque = |x: u32, y: u32| {
        (x.saturating_sub(1)..=(x + 1).min(w - 1)).all(|nx| (y.saturating_sub(1)..=(y + 1).min(h - 1)).all(|ny| opaque(nx, ny)))
    };
    let mut changed = 0;
    for y in 0..h {
        for x in 0..w {
            if !around_opaque(x, y) {
                continue;
            }
            let vertical = v_ridge(x, y) && ((y > 0 && v_ridge(x, y - 1)) || (y + 1 < h && v_ridge(x, y + 1)));
            let horizontal = h_ridge(x, y) && ((x > 0 && h_ridge(x - 1, y)) || (x + 1 < w && h_ridge(x + 1, y)));
            let fixed = match (vertical, horizontal) {
                // a crossing: the diagonal neighbours are off both lines
                (true, true) => {
                    let a = mean(src.get_pixel(x - 1, y - 1), src.get_pixel(x + 1, y + 1));
                    let b = mean(src.get_pixel(x + 1, y - 1), src.get_pixel(x - 1, y + 1));
                    mean(&a, &b)
                }
                (true, false) => mean(src.get_pixel(x - 1, y), src.get_pixel(x + 1, y)),
                (false, true) => mean(src.get_pixel(x, y - 1), src.get_pixel(x, y + 1)),
                (false, false) => continue,
            };
            let own = src.get_pixel(x, y)[3];
            img.put_pixel(x, y, image::Rgba([fixed[0], fixed[1], fixed[2], own]));
            changed += 1;
        }
    }
    // a crossing's own texel is a ridge on neither axis (its neighbours on each axis are line too): the mean of its
    // diagonal neighbours when both lines meet there
    let fixed_src = img.clone();
    let line_v = |x: u32, y: u32| x > 0 && x + 1 < w && y > 0 && y + 1 < h && v_ridge(x, y - 1) && v_ridge(x, y + 1);
    let line_h = |x: u32, y: u32| x > 0 && x + 1 < w && y > 0 && y + 1 < h && h_ridge(x - 1, y) && h_ridge(x + 1, y);
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            if around_opaque(x, y) && line_v(x, y) && line_h(x, y) && !v_ridge(x, y) && !h_ridge(x, y) {
                let a = mean(fixed_src.get_pixel(x - 1, y - 1), fixed_src.get_pixel(x + 1, y + 1));
                let b = mean(fixed_src.get_pixel(x + 1, y - 1), fixed_src.get_pixel(x - 1, y + 1));
                img.put_pixel(x, y, mean(&a, &b));
                changed += 1;
            }
        }
    }
    changed
}

/// The fog layer has no holes: a keyed-out texel inside the map (the painted map's pure-black ink) is drawn black
/// rather than letting the sheet's sea show through the dark as a bright speck; the outer frame keeps its alpha.
/// Returns how many were filled.
pub fn fill_holes(img: &mut RgbaImage) -> usize {
    let (w, h) = img.dimensions();
    let mut filled = 0;
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let p = img.get_pixel_mut(x, y);
            if p[3] < 255 {
                *p = image::Rgba([0, 0, 0, 255]);
                filled += 1;
            }
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(w: u32, h: u32) -> RgbaImage {
        // a painting: a soft gradient with a broad light patch
        RgbaImage::from_fn(w, h, |x, y| {
            let patch = if (10..20).contains(&x) && (10..20).contains(&y) { 60 } else { 0 };
            image::Rgba([(40 + x + patch) as u8, (50 + y + patch) as u8, 30, 255])
        })
    }

    #[test]
    fn the_map_grid_goes_and_the_painting_stays() {
        let clean = field(32, 32);
        let mut img = clean.clone();
        for i in 0..32 {
            for (x, y) in [(7, i), (i, 24)] {
                let p = img.get_pixel_mut(x, y);
                p[0] = p[0].saturating_add(50);
                p[1] = p[1].saturating_add(45);
            }
        }
        assert!(without_grid_lines(&mut img) >= 60);
        for y in 1..31 {
            for x in 1..31 {
                let (a, b) = (img.get_pixel(x, y), clean.get_pixel(x, y));
                for c in 0..3 {
                    assert!((a[c] as i32 - b[c] as i32).abs() <= 2, "{x},{y}: {a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn keyed_out_texels_and_their_neighbours_are_left_as_they_are() {
        // the painted map as loaded: its pure black keyed out (alpha 0); a light texel between two of them is no line
        let mut img = field(32, 32);
        for y in 0..32 {
            img.put_pixel(9, y, image::Rgba([0, 0, 0, 0]));
            img.put_pixel(11, y, image::Rgba([0, 0, 0, 0]));
        }
        let before = img.clone();
        without_grid_lines(&mut img);
        for y in 0..32 {
            for x in 8..13 {
                assert_eq!(img.get_pixel(x, y), before.get_pixel(x, y), "{x},{y}");
            }
        }
        // a line elsewhere still goes, and every texel keeps its alpha
        let mut img = field(32, 32);
        for y in 0..32 {
            let p = img.get_pixel_mut(25, y);
            p[0] += 50;
            p[1] += 50;
        }
        assert!(without_grid_lines(&mut img) >= 30);
        assert!(img.pixels().all(|p| p[3] == 255));
    }

    #[test]
    fn holes_inside_are_filled_black_the_frame_is_kept() {
        let mut img = field(8, 8);
        img.put_pixel(3, 3, image::Rgba([0, 0, 0, 0]));
        img.put_pixel(0, 5, image::Rgba([0, 0, 0, 0]));
        assert_eq!(fill_holes(&mut img), 1);
        assert_eq!(img.get_pixel(3, 3), &image::Rgba([0, 0, 0, 255]));
        assert_eq!(img.get_pixel(0, 5)[3], 0);
    }

    #[test]
    fn a_single_bright_speck_or_a_broad_patch_is_left_alone() {
        let mut img = field(32, 32);
        img.get_pixel_mut(5, 5)[0] = 250;
        let before = img.clone();
        assert_eq!(without_grid_lines(&mut img), 0);
        assert_eq!(img, before);
    }
}
