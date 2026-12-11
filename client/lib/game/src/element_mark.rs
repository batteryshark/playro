//! mf: the element a status or a hotbar skill stands for, where one icon covers several elements, so the HUD can
//! mark the icon with the element's colour (`nostalre_ui_component::element_badge`).
//!
//! - Mild Wind (TK_SEVENWIND): rAthena (skills/taekwon/sevenwind.cpp) starts SC_SEVENWIND, which has no icon (never
//!   sent), and with it the endow status of the level's element (db/re/skill_db.yml: 1 Earth, 2 Wind, 3 Water,
//!   4 Fire, 5 Ghost, 6 Dark, 7 Holy): SC_EARTHWEAPON .. SC_ASPERSIO, whose icons the client shows. Those icons get
//!   the mark (a Sage's endows and Aspersio too: the same statuses).
//! - An elemental converter or Cursed Water (ITEM_ENCHANTARMS): SC_ENCHANTARMS, icon EFST_WEAPONPROPERTY (64), sent
//!   with val1 (status.yml SendVal1), which is the element (status.cpp: `sc->getSCE(SC_ENCHANTARMS)->val1`).
//! - Silvervine Stem Spear (SU_SV_STEMSPEAR): levels 1-5 Earth, Fire, Water, Wind, Ghost (its damage; no status).
use crate::skill::SkillEnum;

/// rAthena's e_element: 0 Neutral, 1 Water, 2 Earth, 3 Fire, 4 Wind, 5 Poison, 6 Holy, 7 Dark, 8 Ghost, 9 Undead
pub const ELEMENT_NAMES: [&str; 10] = ["Neutral", "Water", "Earth", "Fire", "Wind", "Poison", "Holy", "Shadow", "Ghost", "Undead"];
pub const WATER: u8 = 1;
pub const EARTH: u8 = 2;
pub const FIRE: u8 = 3;
pub const WIND: u8 = 4;
pub const HOLY: u8 = 6;
pub const DARK: u8 = 7;
pub const GHOST: u8 = 8;

/// The EFST of the status SC_ENCHANTARMS shows (EFST_WEAPONPROPERTY)
pub const EFST_WEAPONPROPERTY: i16 = 64;

/// The element a player status marks: an endow (Mild Wind's, a Sage's, Aspersio) by its icon, a converter's by the
/// value the server sent. None for any other status
pub fn status_element(efst: i16, val1: i32) -> Option<u8> {
    match efst {
        17 => Some(HOLY),  // EFST_ASPERSIO (SC_ASPERSIO; Mild Wind 7)
        90 => Some(FIRE),  // EFST_PROPERTYFIRE (SC_FIREWEAPON)
        91 => Some(WATER), // EFST_PROPERTYWATER
        92 => Some(WIND),  // EFST_PROPERTYWIND
        93 => Some(EARTH), // EFST_PROPERTYGROUND
        146 => Some(DARK), // EFST_PROPERTYDARK (SC_SHADOWWEAPON)
        148 => Some(GHOST), // EFST_PROPERTYTELEKINESIS (SC_GHOSTWEAPON)
        EFST_WEAPONPROPERTY => u8::try_from(val1).ok().filter(|&e| e < 10),
        _ => None,
    }
}

/// The element a skill at `level` takes where it changes by level under one icon (Mild Wind, Stem Spear)
pub fn skill_element(skill: SkillEnum, level: i16) -> Option<u8> {
    const SEVEN_WIND: [u8; 7] = [EARTH, WIND, WATER, FIRE, GHOST, DARK, HOLY];
    const STEM_SPEAR: [u8; 5] = [EARTH, FIRE, WATER, WIND, GHOST];
    let at = |table: &[u8]| usize::try_from(level).ok().filter(|&l| l >= 1).map(|l| table[(l - 1).min(table.len() - 1)]);
    match skill {
        SkillEnum::TkSevenwind => at(&SEVEN_WIND),
        SkillEnum::SuSvStemspear => at(&STEM_SPEAR),
        _ => None,
    }
}

/// The element's name ("Fire"), for a note or a tooltip
pub fn element_name(element: u8) -> &'static str {
    ELEMENT_NAMES.get(usize::from(element)).copied().unwrap_or("Neutral")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mild_wind_and_stem_spear_take_their_levels_elements() {
        let mild: Vec<_> = (1..=7).map(|l| skill_element(SkillEnum::TkSevenwind, l).map(element_name)).collect();
        assert_eq!(mild, ["Earth", "Wind", "Water", "Fire", "Ghost", "Shadow", "Holy"].map(Some));
        let spear: Vec<_> = (1..=5).map(|l| skill_element(SkillEnum::SuSvStemspear, l).map(element_name)).collect();
        assert_eq!(spear, ["Earth", "Fire", "Water", "Wind", "Ghost"].map(Some));
        assert_eq!(skill_element(SkillEnum::TkSevenwind, 0), None, "no level, no mark");
        assert_eq!(skill_element(SkillEnum::MgColdbolt, 5), None);
    }

    #[test]
    fn the_statuses_mild_wind_starts_and_a_converter_are_marked() {
        // each Mild Wind level's status (sevenwind.cpp) marks the level's element
        for (level, efst) in [(1, 93), (2, 92), (3, 91), (4, 90), (5, 148), (6, 146), (7, 17)] {
            assert_eq!(status_element(efst, level), skill_element(SkillEnum::TkSevenwind, level as i16), "level {level}");
        }
        // a converter: the element in val1 (Flame Heart 3 fire, Cursed Water 7 dark)
        assert_eq!(status_element(EFST_WEAPONPROPERTY, 3), Some(FIRE));
        assert_eq!(status_element(EFST_WEAPONPROPERTY, 7), Some(DARK));
        assert_eq!(status_element(EFST_WEAPONPROPERTY, 42), None);
        assert_eq!(status_element(10, 10), None, "Blessing: none");
    }
}
