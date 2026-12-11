//! mJ: colour-blind palettes (Settings › Comfort › Colours). The UI's colour cues (HP / SP / enemy bars, the low-HP
//! alarm, item rarity, party marks, monster names, good / bad verdicts such as the element matchup) come out of here
//! in the palette picked; the drawing helpers that take a bar's fill pass it through [`fill`], so the HUD's bars
//! follow without each caller knowing. Standard keeps every colour as it was. The palettes after Okabe and Ito's
//! colour-blind-safe set: red-green (protanopia, deuteranopia) moves the cues onto blue / orange / purple (HP blue,
//! SP purple, the enemy and low HP orange, good blue and bad orange), blue-yellow (tritanopia) onto red / green /
//! magenta (SP magenta), each pair also apart in lightness.
use crate::hud::style::{self, Fill};
use std::sync::atomic::{AtomicU8, Ordering};

static MODE: AtomicU8 = AtomicU8::new(0);

/// The palette: 0 standard, 1 protanopia, 2 deuteranopia, 3 tritanopia
pub fn set(mode: u8) {
    MODE.store(mode.min(3), Ordering::Relaxed);
}

pub fn mode() -> u8 {
    MODE.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Standard,
    RedGreen,
    BlueYellow,
}

fn kind() -> Kind {
    match mode() {
        1 | 2 => Kind::RedGreen,
        3 => Kind::BlueYellow,
        _ => Kind::Standard,
    }
}

const fn rgba(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

/// The low-HP bar's standard fill (`hud::mobile::LOW_HP`)
const LOW_HP_STD: Fill = Fill(rgba(255, 110, 100), rgba(200, 20, 24));

/// A bar's fill in the palette: HP, SP, the enemy's HP and the low-HP alarm change, other fills stay
pub fn fill(f: Fill) -> Fill {
    let k = kind();
    if k == Kind::Standard {
        return f;
    }
    let is = |o: Fill| f.0 == o.0 && f.1 == o.1;
    match k {
        Kind::RedGreen if is(style::HP) => Fill(rgba(0x86, 0xcc, 0xf5), rgba(0x00, 0x6e, 0xb4)),
        Kind::RedGreen if is(style::SP) => Fill(rgba(0xe6, 0x9c, 0xd0), rgba(0x9a, 0x30, 0x84)),
        Kind::RedGreen if is(style::ENEMY_HP) => Fill(rgba(0xff, 0xc0, 0x60), rgba(0xd5, 0x5e, 0x00)),
        Kind::RedGreen if is(LOW_HP_STD) => Fill(rgba(0xff, 0xa0, 0x40), rgba(0xd5, 0x5e, 0x00)),
        Kind::BlueYellow if is(style::SP) => Fill(rgba(0xff, 0x8c, 0xc8), rgba(0xc8, 0x28, 0x82)),
        Kind::BlueYellow if is(style::HP) => Fill(rgba(0x7a, 0xf0, 0x8c), rgba(0x10, 0x8a, 0x3a)),
        _ => f,
    }
}

/// The colour an ink or a text takes in the palette: the cues above as text (the HP / SP numbers' inks, the low-HP
/// ink), the HUD's good / warn texts; any other colour as it is
pub fn colour(c: [f32; 4]) -> [f32; 4] {
    let k = kind();
    if k == Kind::Standard {
        return c;
    }
    let same = |o: [f32; 4]| c[0] == o[0] && c[1] == o[1] && c[2] == o[2];
    let with_alpha = |o: [f32; 4]| [o[0], o[1], o[2], c[3]];
    // the HUD's (style) and the glass's good and warn, the touch HUD's HP / SP / low-HP inks
    let good = [style::GOOD, crate::glass::GOOD, rgba(38, 150, 64)];
    let warn = [style::WARN, crate::glass::WARN, rgba(205, 24, 28)];
    let sp_ink = rgba(40, 96, 206);
    if good.iter().any(|&o| same(o)) {
        return with_alpha(good_colour(c[0] + c[1] + c[2] > 1.6));
    }
    if warn.iter().any(|&o| same(o)) {
        return with_alpha(bad_colour(c[0] + c[1] + c[2] > 1.6));
    }
    if same(sp_ink) {
        return with_alpha(if k == Kind::BlueYellow { rgba(0xc8, 0x28, 0x82) } else { rgba(0x9a, 0x30, 0x84) });
    }
    c
}

/// Good (a verdict, a matchup over 100%, done): light for dark grounds, else dark for light ones
pub fn good_colour(light: bool) -> [f32; 4] {
    match (kind(), light) {
        (Kind::RedGreen, true) => rgba(0x8c, 0xc8, 0xff),
        (Kind::RedGreen, false) => rgba(0x00, 0x6e, 0xb4),
        (Kind::BlueYellow, true) => rgba(0x7a, 0xf0, 0x8c),
        (Kind::BlueYellow, false) => rgba(0x10, 0x8a, 0x3a),
        (Kind::Standard, true) => style::GOOD,
        (Kind::Standard, false) => crate::glass::GOOD,
    }
}

/// Bad (a warning, a matchup under 100%)
pub fn bad_colour(light: bool) -> [f32; 4] {
    match (kind(), light) {
        (Kind::RedGreen, true) => rgba(0xff, 0xb0, 0x40),
        (Kind::RedGreen, false) => rgba(0xd5, 0x5e, 0x00),
        (Kind::BlueYellow, true) => rgba(0xff, 0x8c, 0x8c),
        (Kind::BlueYellow, false) => rgba(0xc8, 0x20, 0x30),
        (Kind::Standard, true) => style::WARN,
        (Kind::Standard, false) => crate::glass::WARN,
    }
}

/// The element / size matchup pill: over 100% good, under bad, else grey
pub fn verdict(total: i32, standard: [f32; 4]) -> [f32; 4] {
    match (kind(), total.cmp(&100)) {
        (Kind::Standard, _) | (_, std::cmp::Ordering::Equal) => standard,
        (_, std::cmp::Ordering::Greater) => good_colour(false),
        (_, std::cmp::Ordering::Less) => bad_colour(false),
    }
}

/// Item rarity: (card, equipment) in the palette, standard otherwise
pub fn rarity(card: [f32; 4], equipment: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    match kind() {
        Kind::Standard => (card, equipment),
        Kind::RedGreen => (rgba(0xf0, 0xc8, 0x28), rgba(0x56, 0xb4, 0xe9)),
        Kind::BlueYellow => (rgba(0xff, 0x78, 0x5a), rgba(0x3c, 0xd2, 0xe6)),
    }
}

/// The map's party marks: (leader, member) as RGB
pub fn party_marks(leader: [f32; 3], member: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    match kind() {
        Kind::BlueYellow => ([1.0, 0.45, 0.4], [0.3, 0.9, 1.0]),
        Kind::RedGreen => ([1.0, 0.85, 0.2], [0.34, 0.7, 0.91]),
        Kind::Standard => (leader, member),
    }
}

/// The bars over characters in the world (the classic ones, `BarStyle`'s colours): the player's green and its low
/// red, SP's blue
pub fn world_bar(c: [f32; 4]) -> [f32; 4] {
    let k = kind();
    let same = |o: [f32; 4]| (c[0] - o[0]).abs() < 0.01 && (c[1] - o[1]).abs() < 0.01 && (c[2] - o[2]).abs() < 0.01;
    let hp = rgba(0x10, 0xef, 0x21);
    let low = rgba(0xff, 0x00, 0x00);
    let sp = rgba(0x18, 0x63, 0xde);
    let out = match k {
        Kind::Standard => return c,
        Kind::RedGreen if same(hp) => rgba(0x56, 0xb4, 0xe9),
        Kind::RedGreen if same(low) => rgba(0xe6, 0x9f, 0x00),
        Kind::RedGreen if same(sp) => rgba(0xcc, 0x79, 0xa7),
        Kind::BlueYellow if same(sp) => rgba(0xe0, 0x40, 0xa0),
        _ => return c,
    };
    [out[0], out[1], out[2], c[3]]
}

/// A monster's name over it (standard a pale red, which red-green blindness reads as the NPCs' grey-blue)
pub fn monster_name(standard: [f32; 4]) -> [f32; 4] {
    match kind() {
        Kind::RedGreen => [1.0, 0.82, 0.45, standard[3]],
        Kind::BlueYellow => [1.0, 0.7, 0.75, standard[3]],
        Kind::Standard => standard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test touches the global mode (tests run in parallel), each palette in turn
    #[test]
    fn standard_changes_nothing_and_the_others_move_the_cues() {
        set(0);
        assert_eq!(fill(style::HP).0, style::HP.0);
        assert_eq!(colour(style::GOOD), style::GOOD);
        set(2);
        assert_ne!(fill(style::HP).0, style::HP.0, "red-green: HP off green");
        assert_ne!(fill(style::ENEMY_HP).0, style::ENEMY_HP.0);
        assert_eq!(fill(style::EXP).0, style::EXP.0, "other bars stay");
        let g = colour([style::GOOD[0], style::GOOD[1], style::GOOD[2], 0.5]);
        assert_eq!(g[3], 0.5, "the alpha stays");
        assert_ne!(verdict(125, [0.0; 4]), verdict(80, [0.0; 4]));
        set(3);
        assert_ne!(fill(style::SP).0, style::SP.0, "blue-yellow: SP off blue");
        let (card, equip) = rarity([0.0; 4], [0.0; 4]);
        assert_ne!(card, equip);
        set(0);
    }
}
