//! st (d57l): an item's equipment sets as lines for its details (the item info sheet, the menu's item pane, the
//! comparison): "Morrigane set 2/4", the pieces (worn ones green, "· worn"; the glass font has no ✓), the bonus in words. The sets themselves:
//! [`nostalre_game::item_sets`].
use nostalre_game::data_table::DataTable;
use nostalre_game::item_sets::{ItemSet, SetIndex};

/// How a set line is drawn
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    /// A set's heading, not complete
    Head,
    /// A complete set's heading (lit)
    Complete,
    /// A worn piece
    Worn,
    /// A piece not worn
    Missing,
    /// The bonus
    Bonus,
    /// A complete set's bonus (in effect)
    Active,
}

impl Tint {
    pub fn glass(self) -> [f32; 4] {
        use crate::glass;
        match self {
            Tint::Head => glass::INK,
            Tint::Complete => SET_GOLD,
            Tint::Worn => glass::GOOD,
            Tint::Missing => glass::INK_FAINT,
            Tint::Bonus => glass::INK_SOFT,
            Tint::Active => glass::GOOD,
        }
    }

    /// kRO's colour code for the desktop description
    pub fn code(self) -> &'static str {
        match self {
            Tint::Head => "^000088",
            Tint::Complete => "^AA6600",
            Tint::Worn => "^008800",
            Tint::Missing => "^777777",
            Tint::Bonus => "^000000",
            Tint::Active => "^008800",
        }
    }
}

/// A complete set's gold (the star, the heading)
pub const SET_GOLD: [f32; 4] = crate::glass::rgba(170, 110, 10, 1.0);

/// The sets of `item_id` with `worn` (from [`nostalre_game::item_sets::worn_ids`]); empty until the databases are
/// read
pub fn sets(data: &DataTable, item_id: u32, worn: &[u32]) -> Vec<ItemSet> {
    let Some(index) = SetIndex::get() else {
        return Vec::new();
    };
    index.sets_of(
        item_id,
        worn,
        |id| {
            let n = data.item_name_for(id, true);
            if n.starts_with("Item #") {
                nostalre_game::item_db::ItemDb::get().and_then(|d| d.item(id)).map(|e| e.name.clone()).unwrap_or(n)
            } else {
                n
            }
        },
        &crate::item_text::GameNames(data),
    )
}

/// The sets as lines: a blank line, then for each "Morrigane set 2/4", its pieces ("Morrigane's Manteau · worn",
/// green; "Morrigane's Belt" faint), "Set bonus:" and the bonus lines
pub fn lines(sets: &[ItemSet]) -> Vec<(String, Tint)> {
    let mut out = Vec::new();
    for s in sets {
        out.push((String::new(), Tint::Bonus));
        let done = s.complete();
        let head = if done { format!("{} · complete", s.title()) } else { s.title() };
        out.push((head, if done { Tint::Complete } else { Tint::Head }));
        for p in &s.pieces {
            if p.worn {
                out.push((format!("  {} · worn", p.name), Tint::Worn));
            } else {
                out.push((format!("  {}", p.name), Tint::Missing));
            }
        }
        if !s.bonus.is_empty() {
            let t = if done { Tint::Active } else { Tint::Bonus };
            out.push((if done { "Set bonus (on):".to_string() } else { "Set bonus:".to_string() }, t));
            for b in &s.bonus {
                out.push((format!("  {b}"), t));
            }
        }
    }
    out
}

/// What the sets' lines depend on (to rewrap when a piece goes on or off)
pub fn key(sets: &[ItemSet]) -> Vec<(usize, usize)> {
    sets.iter().map(|s| (s.worn(), s.pieces.len())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::item_sets::SetPiece;

    #[test]
    fn a_set_reads_as_lines() {
        let piece = |n: &str, worn| SetPiece { item_id: None, name: n.into(), worn };
        let mut s = ItemSet {
            name: "Morrigane".into(),
            pieces: vec![piece("Morrigane's Manteau", true), piece("Morrigane's Belt", false)],
            bonus: vec!["STR +2".into()],
            cards: false,
        };
        let l = lines(std::slice::from_ref(&s));
        let text: Vec<&str> = l.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(text, vec!["", "Morrigane set 1/2", "  Morrigane's Manteau · worn", "  Morrigane's Belt", "Set bonus:", "  STR +2"]);
        assert_eq!(l[2].1, Tint::Worn);
        assert_eq!(l[3].1, Tint::Missing);
        s.pieces[1].worn = true;
        let l = lines(std::slice::from_ref(&s));
        assert_eq!(l[1], ("Morrigane set 2/2 · complete".to_string(), Tint::Complete));
        assert_eq!(l[4], ("Set bonus (on):".to_string(), Tint::Active));
        assert_eq!(key(&[s]), vec![(2, 2)]);
    }
}
