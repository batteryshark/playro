use std::io::{Cursor, Read};

use byteorder::{LittleEndian as LE, ReadBytesExt};
use models::enums::EnumWithMaskValueU16;
use models::enums::cell::CellType;

use crate::FormatError;

pub struct GatCell {
    pub height_sw: f32,
    pub height_se: f32,
    pub height_nw: f32,
    pub height_ne: f32,
    pub cell_flags: u16,
}

impl GatCell {
    pub fn is_walkable(&self) -> bool {
        self.cell_flags & CellType::Walkable.as_flag() != 0
    }

    pub fn is_water(&self) -> bool {
        self.cell_flags & CellType::Water.as_flag() != 0
    }

    pub fn is_shootable(&self) -> bool {
        self.cell_flags & CellType::Shootable.as_flag() != 0
    }

    pub fn interpolate_height(&self, fx: f32, fy: f32) -> f32 {
        let top = self.height_sw * (1.0 - fx) + self.height_se * fx;
        let bot = self.height_nw * (1.0 - fx) + self.height_ne * fx;
        top * (1.0 - fy) + bot * fy
    }
}

/// Only the low byte is the cell type, as rAthena's map cache stores it: newer maps set high flag bits (seen:
/// 0x80000000 on walkable and blocked cells), which must not turn a walkable cell into a wall.
fn raw_cell_to_flags(raw: i32) -> u16 {
    match raw & 0xFF {
        0 | 2 | 4 | 6 => CellType::Walkable.as_flag() | CellType::Shootable.as_flag(),
        3 => {
            CellType::Walkable.as_flag() | CellType::Shootable.as_flag() | CellType::Water.as_flag()
        }
        5 => CellType::Shootable.as_flag(),
        _ => 0,
    }
}

pub struct GatFile {
    pub version: (u8, u8),
    pub width: i32,
    pub height: i32,
    pub cells: Vec<GatCell>,
}

impl GatFile {
    pub fn parse(data: &[u8]) -> Result<Self, FormatError> {
        let mut r = Cursor::new(data);
        let (version, width, height) = Self::parse_header(&mut r)?;
        let cells = Self::parse_cells(&mut r, width, height)?;
        Ok(GatFile {
            version,
            width,
            height,
            cells,
        })
    }

    fn parse_header(r: &mut Cursor<&[u8]>) -> Result<((u8, u8), i32, i32), FormatError> {
        let mut magic = [0u8; 4];
        r.read_exact(&mut magic)?;
        if &magic != b"GRAT" {
            return Err(FormatError::InvalidMagic);
        }
        let ver_major = r.read_u8()?;
        let ver_minor = r.read_u8()?;
        let width = r.read_i32::<LE>()?;
        let height = r.read_i32::<LE>()?;
        Ok(((ver_major, ver_minor), width, height))
    }

    fn parse_cells(
        r: &mut Cursor<&[u8]>,
        width: i32,
        height: i32,
    ) -> Result<Vec<GatCell>, FormatError> {
        let cell_count = (width as usize) * (height as usize);
        let mut cells = Vec::with_capacity(cell_count);
        for _ in 0..cell_count {
            cells.push(GatCell {
                height_sw: r.read_f32::<LE>()?,
                height_se: r.read_f32::<LE>()?,
                height_nw: r.read_f32::<LE>()?,
                height_ne: r.read_f32::<LE>()?,
                cell_flags: raw_cell_to_flags(r.read_i32::<LE>()?),
            });
        }
        Ok(cells)
    }

    pub fn is_walkable(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        self.cells[(y * self.width + x) as usize].is_walkable()
    }

    /// Replaces a cell's terrain flags from a raw GAT cell type, as the server sends
    /// on Ice Wall and script cell changes.
    pub fn set_cell_type(&mut self, x: i32, y: i32, raw_type: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        self.cells[(y * self.width + x) as usize].cell_flags = raw_cell_to_flags(raw_type);
        true
    }

    pub fn get_height(&self, x: f32, y: f32) -> f32 {
        let cx = x as i32;
        let cy = y as i32;
        if cx < 0 || cy < 0 || cx >= self.width || cy >= self.height {
            return 0.0;
        }
        self.cells[(cy * self.width + cx) as usize].interpolate_height(x.fract(), y.fract())
    }

    /// rw: the height for a point `(x, y)` of a flat mark on the ground (a target ring, a loot glow) centred on
    /// `(cx, cy)`. The mark lies on the ground the centre stands on: the centre cell's own slope carried out to the
    /// point, and the terrain there only within [`DECAL_HEIGHT_BAND`] of that. A point over a wall, a cliff or off
    /// the map takes the slope alone, so a ring by a wall never climbs it, while one on a ramp or stairs still
    /// follows them.
    pub fn decal_height(&self, cx: f32, cy: f32, x: f32, y: f32) -> f32 {
        let (ox, oy) = (cx.floor() as i32, cy.floor() as i32);
        if ox < 0 || oy < 0 || ox >= self.width || oy >= self.height {
            return self.get_height(x, y);
        }
        let own = &self.cells[(oy * self.width + ox) as usize];
        let plane = own.interpolate_height(x - ox as f32, y - oy as f32);
        let (px, py) = (x.floor() as i32, y.floor() as i32);
        if !self.is_walkable(px, py) {
            return plane;
        }
        self.get_height(x, y).clamp(plane - DECAL_HEIGHT_BAND, plane + DECAL_HEIGHT_BAND)
    }
}

/// rw: how far a ground mark's point may leave the slope of the cell its centre stands on, world units (a cell is
/// 5 across): enough for the bend of a hill or a stair's next step, not a wall
pub const DECAL_HEIGHT_BAND: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn build_gat_bytes(width: i32, height: i32, cells: &[(f32, f32, f32, f32, i32)]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"GRAT");
        data.push(1);
        data.push(2);
        data.extend_from_slice(&width.to_le_bytes());
        data.extend_from_slice(&height.to_le_bytes());
        for &(h1, h2, h3, h4, flag) in cells {
            data.extend_from_slice(&h1.to_le_bytes());
            data.extend_from_slice(&h2.to_le_bytes());
            data.extend_from_slice(&h3.to_le_bytes());
            data.extend_from_slice(&h4.to_le_bytes());
            data.extend_from_slice(&flag.to_le_bytes());
        }
        data
    }

    #[test]
    fn a_ground_mark_by_a_wall_stays_on_the_floor() {
        // 3x1: floor at 0, the centre cell at 0, a wall cell at -40 (up) to the east
        let cells = [(0.0, 0.0, 0.0, 0.0, 0), (0.0, 0.0, 0.0, 0.0, 0), (-40.0, -40.0, -40.0, -40.0, 1)];
        let gat = GatFile::parse(&build_gat_bytes(3, 1, &cells)).unwrap();
        // the raw sample over the wall climbs it
        assert_eq!(gat.get_height(2.2, 0.5), -40.0);
        // the mark centred on (1.5, 0.5) reaching 0.8 east does not
        assert_eq!(gat.decal_height(1.5, 0.5, 2.3, 0.5), 0.0);
        assert_eq!(gat.decal_height(1.5, 0.5, 0.7, 0.5), 0.0);
        // a walkable ledge far above (a cliff top): only the band
        let cells = [(0.0, 0.0, 0.0, 0.0, 0), (-30.0, -30.0, -30.0, -30.0, 0)];
        let gat = GatFile::parse(&build_gat_bytes(2, 1, &cells)).unwrap();
        assert_eq!(gat.decal_height(0.5, 0.5, 1.3, 0.5), -DECAL_HEIGHT_BAND);
        // off the map: the slope
        assert_eq!(gat.decal_height(0.5, 0.5, -0.3, 0.5), 0.0);
    }

    #[test]
    fn a_ground_mark_on_a_ramp_or_stairs_follows_them() {
        // a ramp east: each cell rises 5 (heights go negative upward), the next cell carries on
        let cells = [(0.0, -5.0, 0.0, -5.0, 0), (-5.0, -10.0, -5.0, -10.0, 0), (-10.0, -15.0, -10.0, -15.0, 0)];
        let gat = GatFile::parse(&build_gat_bytes(3, 1, &cells)).unwrap();
        for x in [0.7_f32, 1.2, 1.5, 1.9, 2.3] {
            let h = gat.decal_height(1.5, 0.5, x, 0.5);
            assert!((h - gat.get_height(x, 0.5)).abs() < 1e-4, "ramp at {x}: {h}");
        }
        // stairs: flat steps 1.5 apart: the next step's height is kept
        let cells = [(0.0, 0.0, 0.0, 0.0, 0), (-1.5, -1.5, -1.5, -1.5, 0), (-3.0, -3.0, -3.0, -3.0, 0)];
        let gat = GatFile::parse(&build_gat_bytes(3, 1, &cells)).unwrap();
        assert_eq!(gat.decal_height(1.5, 0.5, 2.3, 0.5), -3.0);
        assert_eq!(gat.decal_height(1.5, 0.5, 0.7, 0.5), 0.0);
    }

    #[test]
    fn parse_2x2_gat_and_check_walkability_and_height() {
        let cells = [
            (0.0, 2.0, 4.0, 6.0, 0),
            (1.0, 1.0, 1.0, 1.0, 1),
            (10.0, 10.0, 10.0, 10.0, 3),
            (5.0, 5.0, 5.0, 5.0, 5),
        ];
        let data = build_gat_bytes(2, 2, &cells);
        let gat = GatFile::parse(&data).unwrap();

        assert_eq!(gat.width, 2);
        assert_eq!(gat.height, 2);
        assert_eq!(gat.cells.len(), 4);

        assert!(gat.is_walkable(0, 0));
        assert!(!gat.is_walkable(1, 0));
        assert!(gat.is_walkable(0, 1));
        assert!(!gat.is_walkable(1, 1));
        assert!(!gat.is_walkable(-1, 0));
        assert!(!gat.is_walkable(0, 2));

        assert!(!gat.cells[0].is_water());
        assert!(gat.cells[2].is_water());

        assert!(gat.cells[0].is_shootable());
        assert!(!gat.cells[1].is_shootable());
        assert!(gat.cells[3].is_shootable());
        assert!(!gat.cells[3].is_walkable());

        assert_eq!(gat.get_height(0.0, 0.0), 0.0);
        assert_eq!(gat.get_height(1.0, 0.0), 1.0);
    }

    #[test]
    fn high_flag_bits_leave_the_cell_type() {
        // clock_01, icecastle...: 0x80000000 | type, which the server reads as the type
        assert_eq!(raw_cell_to_flags(0x8000_0000_u32 as i32), raw_cell_to_flags(0));
        assert_eq!(raw_cell_to_flags(0x8000_0001_u32 as i32), raw_cell_to_flags(1));
        assert_eq!(raw_cell_to_flags(0x8000_0005_u32 as i32), raw_cell_to_flags(5));
    }
}
