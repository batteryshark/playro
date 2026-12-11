//! mJ: comfort and accessibility settings (Settings › Comfort): text size, colour-blind palettes and the screen
//! filter, the controller's button map, hold or toggle for held buttons, chill auto-attack. One struct, kept in the
//! client's config as `comfort` and sent whole as `GameEvent::ComfortChanged` when any of it changes.
use serde::{Deserialize, Serialize};

/// Text size steps (Settings › Comfort › Text size)
pub const TEXT_SIZE_LABELS: [&str; 4] = ["Small", "Normal", "Large", "Huge"];
/// The font's height at each step, as a factor of the normal one
pub const TEXT_SIZE_FACTORS: [f32; 4] = [0.85, 1.0, 1.2, 1.4];

/// Colour-blind palettes (Settings › Comfort › Colours)
pub const PALETTE_LABELS: [&str; 4] = ["Standard", "Protanopia", "Deuteranopia", "Tritanopia"];

/// The controller's digital buttons that can be remapped, in the Settings' order. `Buttons` below holds, for each
/// function (the logical button the game reads), the physical button that triggers it
pub const PAD_BUTTONS: usize = 10;
pub const PAD_BUTTON_LABELS: [&str; PAD_BUTTONS] = ["A", "B", "X", "Y", "LB", "RB", "L3", "R3", "Menu", "View"];

/// A held button that can be a toggle instead (Settings › Comfort › Hold or toggle)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum HoldAction {
    /// The controller's LT: hotbar set 2 (with LB set 3) while held; as a toggle a tap latches it
    HotbarSet = 0,
    /// The controller's L3 held: the quest tracker peeks; as a toggle a long press keeps it shown until the next
    QuestPeek = 1,
}

impl HoldAction {
    pub const ALL: [HoldAction; 2] = [HoldAction::HotbarSet, HoldAction::QuestPeek];

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ComfortSettings {
    /// 0 small, 1 normal, 2 large, 3 huge
    pub text_size: u8,
    /// 0 standard, 1 protanopia, 2 deuteranopia, 3 tritanopia
    pub palette: u8,
    /// The whole screen through a colour filter for the palette's kind (daltonized)
    pub screen_filter: bool,
    /// For each function (`PAD_BUTTON_LABELS`' order) the physical button's index in the same order; identity by default
    pub pad_map: [u8; PAD_BUTTONS],
    /// `HoldAction` bits set: that action toggles instead of holding
    pub toggles: u8,
    /// Attack on a monster goes on with the nearest of its kind close by, until any movement input
    pub chill_attack: bool,
    /// fw: the world map's fog of war (places not yet been to dark, unnamed and unsearchable); on by default. A key
    /// of its own (d56b's rule): older builds ignore it
    pub map_fog: bool,
    /// kg: long names in pills are cut with an ellipsis instead of sliding (off: they slide). A key of its own
    pub reduce_motion: bool,
    /// fx3 (rv3 T17): the map coordinates under the minimap and on the menu's card ("18, 26"). A key of its own:
    /// absent (a config from before) they show, as they did; a new install writes it off (client config.rs)
    pub coordinates: bool,
}

static COORDINATES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// fx3 (rv3 T17): the client says whether the coordinates show (Settings › Comfort › Show coordinates)
pub fn set_show_coordinates(on: bool) {
    COORDINATES.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// fx3: the HUD and the menu draw the coordinates only while this is on
pub fn show_coordinates() -> bool {
    COORDINATES.load(std::sync::atomic::Ordering::Relaxed)
}

impl Default for ComfortSettings {
    fn default() -> Self {
        Self { text_size: 1, palette: 0, screen_filter: false, pad_map: IDENTITY, toggles: 0, chill_attack: false, map_fog: true, reduce_motion: false, coordinates: true }
    }
}

pub const IDENTITY: [u8; PAD_BUTTONS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

impl ComfortSettings {
    pub fn text_factor(&self) -> f32 {
        TEXT_SIZE_FACTORS[(self.text_size as usize).min(TEXT_SIZE_FACTORS.len() - 1)]
    }

    /// The screen filter's kind (0 none): the palette's, while the filter is on
    pub fn filter_mode(&self) -> u32 {
        if self.screen_filter { u32::from(self.palette.min(3)) } else { 0 }
    }

    pub fn toggles(&self, action: HoldAction) -> bool {
        self.toggles & action.bit() != 0
    }

    pub fn set_toggle(&mut self, action: HoldAction, on: bool) {
        if on {
            self.toggles |= action.bit();
        } else {
            self.toggles &= !action.bit();
        }
    }

    /// The pad map, repaired: a permutation of the ten buttons (a broken one from an edited config is the identity)
    pub fn pad_map(&self) -> [u8; PAD_BUTTONS] {
        let mut seen = [false; PAD_BUTTONS];
        for &p in &self.pad_map {
            match seen.get_mut(p as usize) {
                Some(s) if !*s => *s = true,
                _ => return IDENTITY,
            }
        }
        self.pad_map
    }

    /// `function` now on `physical`; the function that had `physical` takes `function`'s old button (a swap)
    pub fn assign_pad(&mut self, function: usize, physical: u8) {
        let mut map = self.pad_map();
        if function >= PAD_BUTTONS || physical as usize >= PAD_BUTTONS {
            return;
        }
        let old = map[function];
        if let Some(other) = map.iter().position(|&p| p == physical) {
            map[other] = old;
        }
        map[function] = physical;
        self.pad_map = map;
    }

    /// Buttons pressed (bit i = physical button i, `PAD_BUTTON_LABELS`' order) as the functions they trigger
    pub fn remap_bits(&self, physical: u16) -> u16 {
        let map = self.pad_map();
        let mut out = 0;
        for (function, &p) in map.iter().enumerate() {
            if physical & (1 << p) != 0 {
                out |= 1 << function;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_comfort_keeps_its_coordinates() {
        let old: ComfortSettings = serde_json::from_str(r#"{"text_size": 2}"#).unwrap();
        assert!(old.coordinates);
        let off: ComfortSettings = serde_json::from_str(r#"{"coordinates": false}"#).unwrap();
        assert!(!off.coordinates);
    }

    #[test]
    fn map_fog_is_on_by_default_and_an_old_comfort_reads_with_it_on() {
        assert!(ComfortSettings::default().map_fog);
        let old: ComfortSettings = serde_json::from_str(r#"{"text_size": 2, "chill_attack": true}"#).unwrap();
        assert!(old.map_fog && old.text_size == 2);
        let off: ComfortSettings = serde_json::from_str(r#"{"map_fog": false}"#).unwrap();
        assert!(!off.map_fog);
    }

    #[test]
    fn the_default_map_leaves_every_button_alone() {
        let c = ComfortSettings::default();
        for i in 0..PAD_BUTTONS {
            assert_eq!(c.remap_bits(1 << i), 1 << i);
        }
    }

    #[test]
    fn assigning_a_taken_button_swaps_the_two() {
        let mut c = ComfortSettings::default();
        // A's function on the physical B: B's function takes the physical A
        c.assign_pad(0, 1);
        assert_eq!(c.pad_map[..2], [1, 0]);
        assert_eq!(c.remap_bits(1 << 1), 1 << 0, "pressing B does A's job");
        assert_eq!(c.remap_bits(1 << 0), 1 << 1);
        assert_eq!(c.remap_bits(0b11), 0b11);
    }

    #[test]
    fn a_broken_map_reads_as_the_default() {
        let c = ComfortSettings { pad_map: [0, 0, 2, 3, 4, 5, 6, 7, 8, 9], ..Default::default() };
        assert_eq!(c.pad_map(), IDENTITY);
    }

    #[test]
    fn toggles_are_per_action() {
        let mut c = ComfortSettings::default();
        c.set_toggle(HoldAction::QuestPeek, true);
        assert!(c.toggles(HoldAction::QuestPeek));
        assert!(!c.toggles(HoldAction::HotbarSet));
        c.set_toggle(HoldAction::QuestPeek, false);
        assert_eq!(c.toggles, 0);
    }
}
