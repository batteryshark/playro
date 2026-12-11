// opt1 — single value (rathena `e_sc_opt1`)
pub const OPT1_STONE: i16 = 1;
pub const OPT1_FREEZE: i16 = 2;
pub const OPT1_STUN: i16 = 3;
pub const OPT1_SLEEP: i16 = 4;
pub const OPT1_STONEWAIT: i16 = 6; // petrifying — still mobile
pub const OPT1_BURNING: i16 = 7;
pub const OPT1_IMPRISON: i16 = 8;

// opt2 — bitmask (rathena `e_sc_opt2`)
pub const OPT2_POISON: i16 = 0x0001;
pub const OPT2_CURSE: i16 = 0x0002;
pub const OPT2_SILENCE: i16 = 0x0004;
pub const OPT2_CONFUSION: i16 = 0x0008;
pub const OPT2_BLIND: i16 = 0x0010;
pub const OPT2_ANGELUS: i16 = 0x0020;
pub const OPT2_BLEEDING: i16 = 0x0040;
pub const OPT2_DEADLYPOISON: i16 = 0x0080;
pub const OPT2_FEAR: i16 = 0x0100;

/// bk: the status icons the player's body and health states stand for (kRO's EFST_BODYSTATE_* 875-882 and
/// EFST_HEALTHSTATE_* 883-891, art BD_*.tga / HL_*.tga in data.grf). rAthena gives Stone, Freeze, Stun, Sleep,
/// Poison, Curse, Silence, Confusion, Blind, Deadly Poison and Fear no icon of their own (status.yml: an opt1/opt2
/// only), so the client draws one from the state. Bleeding and Burning are left out: the server shows them with
/// their own icons (EFST_BLOODING 124, EFST_BURNT 737); Angelus is a buff with its own icon.
pub const AILMENT_ICONS: [i16; 13] = [875, 876, 877, 878, 880, 882, 883, 884, 885, 886, 887, 890, 891];

/// bk: the EFST icons (see [`AILMENT_ICONS`]) for these body/health states, in a fixed order
pub fn ailment_icons(body_state: i16, health_state: i16) -> Vec<i16> {
    let mut out = Vec::new();
    match body_state {
        OPT1_STONE => out.push(875),
        OPT1_FREEZE => out.push(876),
        OPT1_STUN => out.push(877),
        OPT1_SLEEP => out.push(878),
        OPT1_STONEWAIT => out.push(880),
        OPT1_IMPRISON => out.push(882),
        _ => {}
    }
    for (bit, efst) in [
        (OPT2_BLIND, 887),
        (OPT2_SILENCE, 885),
        (OPT2_CONFUSION, 886),
        (OPT2_CURSE, 884),
        (OPT2_FEAR, 891),
    ] {
        if health_state & bit != 0 {
            out.push(efst);
        }
    }
    // Deadly Poison (rAthena sets both bits for it): one icon, the heavy one
    if health_state & OPT2_DEADLYPOISON != 0 {
        out.push(890);
    } else if health_state & OPT2_POISON != 0 {
        out.push(883);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AilmentOverlay {
    Stun,
    Sleep,
    Curse,
    Freeze,
}

impl AilmentOverlay {
    pub const ALL: [AilmentOverlay; 4] = [
        AilmentOverlay::Stun,
        AilmentOverlay::Sleep,
        AilmentOverlay::Curse,
        AilmentOverlay::Freeze,
    ];

    pub fn sprite(self) -> (&'static str, usize) {
        match self {
            AilmentOverlay::Stun => (nostalre_resources::sprite::effect::STATUS_STUN, 0),
            AilmentOverlay::Sleep => (nostalre_resources::sprite::effect::STATUS_SLEEP, 0),
            AilmentOverlay::Curse => (nostalre_resources::sprite::effect::STATUS_CURSE, 0),
            AilmentOverlay::Freeze => (nostalre_resources::sprite::effect::ICE_BLOCK, 0),
        }
    }

    /// True for overlays that encase the body at its ground origin; false for
    /// the head-top billboards (stun/sleep/curse).
    pub fn on_body(self) -> bool {
        matches!(self, AilmentOverlay::Freeze)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AilmentVisual {
    pub tint: Option<[u8; 3]>,
    pub motion_locked: bool,
    /// al: Stone and Petrifying draw the sprite in greys (kRO's stone look), times `tint`
    pub grayscale: bool,
    /// Applies only when the local player holds the status.
    pub local_fullscreen_blind: bool,
}

pub fn ailment_visual(body_state: i16, health_state: i16, rooted: bool) -> AilmentVisual {
    AilmentVisual {
        tint: ailment_tint(body_state, health_state, rooted),
        motion_locked: rooted || matches!(body_state, OPT1_FREEZE | OPT1_STONE),
        grayscale: matches!(body_state, OPT1_STONE | OPT1_STONEWAIT),
        local_fullscreen_blind: health_state & OPT2_BLIND != 0,
    }
}

/// Health-state colors override body-state ones; order: Curse > Bleeding > Poison > Freeze > Stone > StoneWait > Root.
fn ailment_tint(body_state: i16, health_state: i16, rooted: bool) -> Option<[u8; 3]> {
    if health_state & OPT2_CURSE != 0 {
        return Some([200, 50, 50]);
    }
    if health_state & OPT2_BLEEDING != 0 {
        return Some([200, 32, 0]);
    }
    if health_state & (OPT2_POISON | OPT2_DEADLYPOISON) != 0 {
        return Some([0, 192, 64]);
    }
    match body_state {
        OPT1_FREEZE => Some([0, 128, 255]),
        // al: in greys (`grayscale`): a mid stone grey, Petrifying a lighter one on its way there
        OPT1_STONE => Some([200, 200, 200]),
        OPT1_STONEWAIT => Some([235, 235, 235]),
        _ if rooted => Some([64, 64, 64]),
        _ => None,
    }
}

/// STONEWAIT does not block movement; opt2 bits never do. Root (Blade Stop)
/// immobilizes both bound actors.
pub fn movement_blocked(body_state: i16, rooted: bool) -> bool {
    rooted
        || matches!(
            body_state,
            OPT1_STONE | OPT1_FREEZE | OPT1_STUN | OPT1_SLEEP
        )
}

pub fn ailment_overlays(body_state: i16, health_state: i16) -> Vec<AilmentOverlay> {
    let mut out = Vec::new();
    match body_state {
        OPT1_STUN => out.push(AilmentOverlay::Stun),
        OPT1_SLEEP => out.push(AilmentOverlay::Sleep),
        OPT1_FREEZE => out.push(AilmentOverlay::Freeze),
        _ => {}
    }
    if health_state & OPT2_CURSE != 0 {
        out.push(AilmentOverlay::Curse);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ailment_state_has_its_icon() {
        assert!(ailment_icons(0, 0).is_empty());
        assert_eq!(ailment_icons(0, OPT2_BLIND), vec![887]);
        assert_eq!(ailment_icons(0, OPT2_POISON | OPT2_SILENCE), vec![885, 883]);
        assert_eq!(ailment_icons(0, OPT2_POISON | OPT2_DEADLYPOISON), vec![890]);
        assert_eq!(ailment_icons(OPT1_STUN, OPT2_CURSE | OPT2_CONFUSION | OPT2_FEAR), vec![877, 886, 884, 891]);
        for (body, efst) in [(OPT1_STONE, 875), (OPT1_FREEZE, 876), (OPT1_SLEEP, 878), (OPT1_STONEWAIT, 880), (OPT1_IMPRISON, 882)] {
            assert_eq!(ailment_icons(body, 0), vec![efst]);
        }
        // Bleeding and Burning come with the server's own icons; Angelus is a buff
        assert!(ailment_icons(OPT1_BURNING, OPT2_BLEEDING | OPT2_ANGELUS).is_empty());
        for body in 0..16 {
            for health in 0..0x200 {
                assert!(ailment_icons(body, health).iter().all(|e| AILMENT_ICONS.contains(e)));
            }
        }
    }

    #[test]
    fn ailment_visual_tint_precedence_and_motion_lock() {
        let v = ailment_visual(OPT1_FREEZE, 0, false);
        assert_eq!(v.tint, Some([0, 128, 255]));
        assert!(v.motion_locked);

        let v = ailment_visual(0, OPT2_POISON, false);
        assert_eq!(v.tint, Some([0, 192, 64]));
        assert!(!v.motion_locked);

        let v = ailment_visual(0, OPT2_POISON | OPT2_BLEEDING | OPT2_CURSE, false);
        assert_eq!(v.tint, Some([200, 50, 50]));

        let v = ailment_visual(OPT1_FREEZE, OPT2_POISON, false);
        assert_eq!(v.tint, Some([0, 192, 64]));
        assert!(v.motion_locked);

        let v = ailment_visual(OPT1_STONEWAIT, 0, false);
        assert_eq!(v.tint, Some([235, 235, 235]));
        assert!(!v.motion_locked);
        assert!(v.grayscale);

        let v = ailment_visual(OPT1_STONE, 0, false);
        assert_eq!(v.tint, Some([200, 200, 200]));
        assert!(v.motion_locked && v.grayscale);
        assert!(!ailment_visual(OPT1_FREEZE, OPT2_POISON, false).grayscale);
        assert!(!ailment_visual(0, 0, true).grayscale);
    }

    #[test]
    fn root_darkens_and_locks_but_yields_to_a_stronger_status() {
        let v = ailment_visual(0, 0, true);
        assert_eq!(v.tint, Some([64, 64, 64]));
        assert!(v.motion_locked);

        // A real status tint still wins over Root's dark grey.
        let v = ailment_visual(0, OPT2_POISON, true);
        assert_eq!(v.tint, Some([0, 192, 64]));
        assert!(v.motion_locked, "still immobile while rooted");
    }

    #[test]
    fn movement_blocked_excludes_stonewait_and_opt2() {
        assert!(movement_blocked(OPT1_STONE, false));
        assert!(movement_blocked(OPT1_FREEZE, false));
        assert!(movement_blocked(OPT1_STUN, false));
        assert!(movement_blocked(OPT1_SLEEP, false));
        assert!(!movement_blocked(OPT1_STONEWAIT, false));
        assert!(!movement_blocked(0, false));
        assert!(movement_blocked(0, true), "root blocks movement");
    }

    #[test]
    fn overlays_combine_body_and_health_states() {
        assert_eq!(ailment_overlays(OPT1_STUN, 0), vec![AilmentOverlay::Stun]);
        assert_eq!(
            ailment_overlays(OPT1_STUN, OPT2_CURSE),
            vec![AilmentOverlay::Stun, AilmentOverlay::Curse]
        );
        assert_eq!(
            ailment_overlays(OPT1_FREEZE, 0),
            vec![AilmentOverlay::Freeze]
        );
        assert!(AilmentOverlay::Freeze.on_body());
        assert!(!AilmentOverlay::Stun.on_body());
        assert!(ailment_overlays(0, OPT2_ANGELUS).is_empty());
        assert!(ailment_overlays(0, OPT2_BLIND).is_empty());
    }
}
