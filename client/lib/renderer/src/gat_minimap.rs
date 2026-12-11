//! fx3 (rv3 W1): a minimap for a map the game data has none of (the Novice's cabin iz_int, Remote Island int_land):
//! drawn from the map's walkable cells (its .gat), in the look of kRO's minimaps: the ground a pale parchment, its
//! edge darker, water blue, the rest see-through. Laid out as kRO's images are: square, the map at a uniform scale
//! of 1 / max(width, height), centred (`MinimapWindow::cell_to_uv`), north up.

use nostalre_formats::gat::GatFile;
use nostalre_formats::grf::GrfArchive;

/// Pixels per cell (an 80-cell cabin: 320 pixels; capped so a large map stays at most `MAX_SIZE`)
const PER_CELL: u32 = 4;
const MAX_SIZE: u32 = 1024;

const GROUND: [u8; 4] = [214, 204, 172, 255];
const EDGE: [u8; 4] = [120, 104, 78, 255];
const WATER: [u8; 4] = [104, 150, 196, 255];
const NONE: [u8; 4] = [0, 0, 0, 0];

/// The map whose minimap `name` is (`data/texture/유저인터페이스/map/<map>.bmp`), None for another texture
pub fn minimap_map(name: &str) -> Option<&str> {
    let prefix = nostalre_resources::ui::minimap::of("");
    let stem = name.strip_prefix(prefix.strip_suffix(".bmp")?)?.strip_suffix(".bmp")?;
    (!stem.is_empty() && !stem.contains('/') && !stem.starts_with("map_")).then_some(stem)
}

/// The image for `gat`
pub fn from_gat(gat: &GatFile) -> image::RgbaImage {
    let (w, h) = (gat.width.max(1) as u32, gat.height.max(1) as u32);
    let span = w.max(h);
    let k = PER_CELL.min((MAX_SIZE / span).max(1));
    let size = span * k;
    let (ox, oy) = ((span - w) / 2 * k, (span - h) / 2 * k);
    let mut img = image::RgbaImage::from_pixel(size, size, image::Rgba(NONE));
    let walk = |x: i32, y: i32| gat.is_walkable(x, y);
    for cy in 0..h as i32 {
        for cx in 0..w as i32 {
            let cell = &gat.cells[(cy * w as i32 + cx) as usize];
            let colour = if cell.is_water() && cell.is_walkable() {
                WATER
            } else if cell.is_walkable() {
                let edge = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| !walk(cx + dx, cy + dy));
                if edge { EDGE } else { GROUND }
            } else {
                continue;
            };
            // north up: the map's top row (y = h - 1) is the image's first
            let px = ox + cx as u32 * k;
            let py = oy + (h - 1 - cy as u32) * k;
            for y in py..py + k {
                for x in px..px + k {
                    img.put_pixel(x, y, image::Rgba(colour));
                }
            }
        }
    }
    img
}

/// The minimap `name` made from its map's cells, when it is a minimap's path and the map's .gat is in the data
pub fn generate(name: &str, grf: &GrfArchive) -> Option<image::RgbaImage> {
    let map = minimap_map(name)?;
    let data = grf.read_file(&nostalre_resources::map::gat(map)).ok()?;
    let gat = GatFile::parse(&data).ok()?;
    tracing::info!("minimap: none in the data for {map}: drawn from its {}x{} cells", gat.width, gat.height);
    Some(from_gat(&gat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_formats::gat::GatCell;

    fn gat(w: i32, h: i32, walkable: impl Fn(i32, i32) -> bool) -> GatFile {
        let mut cells = Vec::new();
        for y in 0..h {
            for x in 0..w {
                // the GAT's walkable + shootable flags, as the parser sets them
                let flags = if walkable(x, y) { 0b11 } else { 0 };
                cells.push(GatCell { height_sw: 0.0, height_se: 0.0, height_nw: 0.0, height_ne: 0.0, cell_flags: flags });
            }
        }
        GatFile { version: (1, 2), width: w, height: h, cells }
    }

    #[test]
    fn the_walkable_cells_make_the_minimap_north_up_and_centred() {
        // 10 wide, 5 tall: a 3x3 room at cells (2..5, 1..4)
        let g = gat(10, 5, |x, y| (2..5).contains(&x) && (1..4).contains(&y));
        let img = from_gat(&g);
        assert_eq!(img.dimensions(), (40, 40));
        // the map is 20 pixels tall, centred: rows 10..30; cell (3, 2) is the room's middle: ground
        let at = |cx: u32, cy: u32| img.get_pixel(cx * 4 + 1, 10 + (4 - cy) * 4 + 1).0;
        assert_eq!(at(3, 2), GROUND);
        assert_eq!(at(2, 2), EDGE, "the room's edge is drawn darker");
        assert_eq!(at(3, 3), EDGE, "north edge, at the top");
        assert_eq!(at(7, 2), NONE, "a wall is see-through");
        assert_eq!(img.get_pixel(0, 0).0, NONE, "outside the map");
    }

    #[test]
    fn only_a_maps_minimap_is_made() {
        assert_eq!(minimap_map(&nostalre_resources::ui::minimap::of("iz_int")), Some("iz_int"));
        assert_eq!(minimap_map(nostalre_resources::ui::minimap::MAP_ARROW), None);
        assert_eq!(minimap_map("data/texture/other/iz_int.bmp"), None);
    }
}
