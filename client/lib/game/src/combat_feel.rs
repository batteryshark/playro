//! mG (modern pass, "Combat feel"): the options for how combat feels, all client side and each optional (Settings ›
//! Gameplay › Combat feel): a hit-stop on crits and big skill hits, screen shake, haptics strength (the phone and the
//! controller), a light beam over rare drops, what auto-loot picks up, and the warning when a boss starts a big cast.
//! None of it changes the server's timing: the hit-stop holds the sprites' animation clocks only.
use models::enums::skill_enums::SkillEnum;
use serde::{Deserialize, Serialize};

/// Screen shake's ways
pub const SHAKE_LABELS: [&str; 3] = ["Off", "Light", "Strong"];
/// Haptics' strengths (the phone and the controller)
pub const HAPTIC_LABELS: [&str; 4] = ["Off", "Light", "Normal", "Strong"];
/// What auto-loot takes
pub const LOOT_FILTER_LABELS: [&str; 3] = ["Everything", "Cards + gear", "My list"];
/// rAthena keeps this many items in a character's @alootid list (`AUTOLOOTITEM_SIZE`)
pub const LOOT_LIST_MAX: usize = 10;

/// rAthena's item types (`mmo.hpp` `item_types`), as bits of `autoloottype`
const IT_ARMOR: u16 = 4;
const IT_WEAPON: u16 = 5;
const IT_CARD: u16 = 6;
const IT_SHADOWGEAR: u16 = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatFeel {
    /// A short freeze (and a flash on a crit) as a critical or a big skill hit lands
    pub hit_stop: bool,
    /// 0 off, 1 light, 2 strong: big hits taken, a boss's big skills, the effects' own quakes
    pub shake: u8,
    /// 0 off .. 3 strong: the phone's taps (touch play) and the controller's rumble
    pub haptics: u8,
    /// A light beam and glint over cards and rare equipment on the ground
    pub loot_beam: bool,
    /// 0 everything, 1 cards and equipment, 2 the list (`loot_list`); with Auto-loot on
    pub loot_filter: u8,
    /// Item ids auto-loot takes on "My list" (at most `LOOT_LIST_MAX`)
    pub loot_list: Vec<u32>,
    /// A boss's long or dangerous cast: a banner, a bigger cast bar and its area on the ground
    pub boss_warning: bool,
}

impl Default for CombatFeel {
    fn default() -> Self {
        Self { hit_stop: true, shake: 1, haptics: 2, loot_beam: true, loot_filter: 0, loot_list: Vec::new(), boss_warning: true }
    }
}

impl CombatFeel {
    /// The haptics' scale: 0 (off) to 1.4 (strong); 1 is the d21 patterns as tuned
    pub fn haptic_scale(&self) -> f32 {
        match self.haptics {
            0 => 0.0,
            1 => 0.6,
            2 => 1.0,
            _ => 1.4,
        }
    }

    /// The shake's scale: 0 (off), 1 (light), 1.8 (strong)
    pub fn shake_scale(&self) -> f32 {
        match self.shake {
            0 => 0.0,
            1 => 1.0,
            _ => 1.8,
        }
    }

    /// What the server's autoloot is set to, with Auto-loot `on`
    pub fn autoloot(&self, on: bool) -> AutoLoot {
        if !on {
            return AutoLoot { rate: 0, type_mask: 0, ids: Vec::new() };
        }
        match self.loot_filter {
            1 => AutoLoot {
                rate: 0,
                type_mask: [IT_ARMOR, IT_WEAPON, IT_CARD, IT_SHADOWGEAR].iter().fold(0, |m, t| m | 1 << t),
                ids: Vec::new(),
            },
            2 => AutoLoot { rate: 0, type_mask: 0, ids: self.loot_list.iter().copied().take(LOOT_LIST_MAX).collect() },
            _ => AutoLoot { rate: 10000, type_mask: 0, ids: Vec::new() },
        }
    }

    /// Adds `id` to "My list" (false: there already, or full)
    pub fn list_add(&mut self, id: u32) -> bool {
        if self.loot_list.contains(&id) || self.loot_list.len() >= LOOT_LIST_MAX {
            return false;
        }
        self.loot_list.push(id);
        true
    }

    pub fn list_remove(&mut self, id: u32) -> bool {
        let n = self.loot_list.len();
        self.loot_list.retain(|&i| i != id);
        self.loot_list.len() != n
    }
}

/// The character's autoloot on the map server: `rate` in 1/100 % (10000 every drop), `type_mask` rAthena's
/// `autoloottype` bits, `ids` its `autolootid` list
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AutoLoot {
    pub rate: i32,
    pub type_mask: u16,
    pub ids: Vec<u32>,
}

/// A boss's cast worth a warning: a known dangerous skill, or any cast this long (ms)
pub const BOSS_LONG_CAST_MS: u32 = 1500;

/// The skills monsters (MVPs above all) cast that hurt or disable a wide area, and the radius they cover round the
/// caster in cells (rAthena's SplashArea at a middle level: the cast packet carries no level), or 0 when the
/// area comes from the cast's own ground cell or target
pub fn dangerous_boss_skill(skill: SkillEnum) -> Option<u16> {
    Some(match skill {
        SkillEnum::NpcEarthquake | SkillEnum::NpcWidesouldrain | SkillEnum::NpcPulsestrike | SkillEnum::NpcWideweb => 7,
        SkillEnum::NpcHelljudgement => 14,
        SkillEnum::NpcDragonfear
        | SkillEnum::NpcWidesilence
        | SkillEnum::NpcWidefreeze
        | SkillEnum::NpcWidebleeding
        | SkillEnum::NpcWidestone
        | SkillEnum::NpcWideconfuse
        | SkillEnum::NpcWidesleep
        | SkillEnum::NpcWidecurse
        | SkillEnum::NpcWidestun
        | SkillEnum::NpcWidecriticalwound
        | SkillEnum::NpcGranddarkness
        | SkillEnum::NpcVenomfog => 5,
        SkillEnum::NpcFirestorm => 3,
        SkillEnum::NpcDarkbreath
        | SkillEnum::NpcDarkstrike
        | SkillEnum::NpcDarkthunder
        | SkillEnum::NpcDarknessattack
        | SkillEnum::WzMeteor
        | SkillEnum::WzStormgust
        | SkillEnum::WzVermilion
        | SkillEnum::MgThunderstorm
        | SkillEnum::HwGravitation
        | SkillEnum::WzHeavendrive => 0,
        _ => return None,
    })
}

/// le (d57): the player's skills whose hit gets the hit-stop whatever it does (each job's nukes and big strikes: Bash
/// on a Poring did not qualify by damage in mG-a, as the Poring's HP is not known and crits raised the usual blow).
/// Buffs, traps, ground ticks of small skills (Fire Wall, Napalm Beat) and the like are not here: those go by damage
pub fn big_player_skill(skill: SkillEnum) -> bool {
    use SkillEnum::*;
    matches!(
        skill,
        SmBash
            | SmMagnum
            | KnBowlingbash
            | KnBrandishspear
            | KnPierce
            | KnSpearstab
            | KnSpearboomerang
            | LkSpiralpierce
            | MgColdbolt
            | MgFirebolt
            | MgLightningbolt
            | MgSoulstrike
            | MgFireball
            | MgThunderstorm
            | WzJupitel
            | WzEarthspike
            | WzHeavendrive
            | WzMeteor
            | WzStormgust
            | WzVermilion
            | WzWaterball
            | WzFirepillar
            | WzSightrasher
            | HwNapalmvulcan
            | HwMagiccrasher
            | AcDouble
            | AcShower
            | SnSharpshooting
            | HtBlitzbeat
            | AsSonicblow
            | AsGrimtooth
            | AsSplasher
            | AlHolylight
            | PrMagnus
            | MoFingeroffensive
            | MoInvestigate
            | MoExtremityfist
            | ChTigerfist
            | ChChaincrush
            | CrShieldcharge
            | CrShieldboomerang
            | CrHolycross
            | CrGrandcross
            | PaShieldchain
            | PaPressure
            | McMammonite
            | McCartrevolution
            | RgBackstap
            | RgRaid
            | AmAcidterror
            | BaMusicalstrike
            | DcThrowarrow
            | TkStormkick
            | TkDownkick
            | TkTurnkick
            | TkCounter
            | TkJumpkick
            | NjHuuma
            | GsDesperado
            | GsTracking
    )
}

/// The monsters the server's mob_db marks as bosses (`Class: Boss`, or an MVP), by id; read once on a thread from
/// the server's db folder (as item_db). The spawn packet's boss flag is not set for them (Baphomet came in false).
static BOSSES: std::sync::OnceLock<std::collections::HashSet<u16>> = std::sync::OnceLock::new();
static BOSSES_STARTED: std::sync::Once = std::sync::Once::new();

/// Whether monster `job` is a boss or an MVP (false until the mob db is read)
pub fn is_boss_mob(job: u16) -> bool {
    if let Some(set) = BOSSES.get() {
        return set.contains(&job);
    }
    BOSSES_STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("boss-db".into()).spawn(|| {
            let mut set = std::collections::HashSet::new();
            if let Some(dir) = crate::item_db::db_dir() {
                for file in ["re/mob_db.yml", "import/mob_db.yml"] {
                    if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                        set.extend(boss_ids(&text));
                    }
                }
            }
            tracing::info!("boss db: {} bosses and MVPs", set.len());
            let _ = BOSSES.set(set);
        });
    });
    false
}

/// The ids of a mob_db.yml's entries with `Class: Boss` or `Mvp: true` / MvpExp
fn boss_ids(text: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let mut id: Option<u16> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("- Id:") {
            id = v.trim().parse().ok();
        } else if (t == "Class: Boss" || t == "Mvp: true" || t.starts_with("MvpExp:"))
            && let Some(i) = id
            && out.last() != Some(&i)
        {
            out.push(i);
        }
    }
    out
}

/// Whether a boss starting `skill` with a `cast_ms` cast gets the warning
pub fn boss_cast_warns(skill: SkillEnum, cast_ms: u32) -> bool {
    cast_ms > 0 && (cast_ms >= BOSS_LONG_CAST_MS || dangerous_boss_skill(skill).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// le: the big skills of the brief (Bash, Magnum Break, Bowling Bash, the bolts) qualify; plain support doesn't
    #[test]
    fn the_big_skills_are_listed() {
        for s in [SkillEnum::SmBash, SkillEnum::SmMagnum, SkillEnum::KnBowlingbash, SkillEnum::MgFirebolt, SkillEnum::MgColdbolt, SkillEnum::MgLightningbolt, SkillEnum::WzJupitel] {
            assert!(big_player_skill(s), "{s:?}");
        }
        for s in [SkillEnum::AlHeal, SkillEnum::AlBlessing, SkillEnum::MgFirewall, SkillEnum::MgNapalmbeat, SkillEnum::SmProvoke] {
            assert!(!big_player_skill(s), "{s:?}");
        }
    }

    #[test]
    fn autoloot_follows_the_switch_and_the_filter() {
        let mut f = CombatFeel::default();
        assert_eq!(f.autoloot(false), AutoLoot { rate: 0, type_mask: 0, ids: vec![] });
        assert_eq!(f.autoloot(true).rate, 10000);
        f.loot_filter = 1;
        let a = f.autoloot(true);
        assert_eq!(a.rate, 0);
        assert_eq!(a.type_mask, (1 << 4) | (1 << 5) | (1 << 6) | (1 << 12));
        f.loot_filter = 2;
        assert!(f.list_add(4001));
        assert!(!f.list_add(4001));
        assert_eq!(f.autoloot(true), AutoLoot { rate: 0, type_mask: 0, ids: vec![4001] });
        assert!(f.list_remove(4001));
        assert!(!f.list_remove(4001));
    }

    #[test]
    fn the_list_holds_what_rathena_holds() {
        let mut f = CombatFeel::default();
        for id in 0..20 {
            f.list_add(500 + id);
        }
        assert_eq!(f.loot_list.len(), LOOT_LIST_MAX);
    }

    #[test]
    fn scales_are_off_at_zero() {
        let f = CombatFeel { shake: 0, haptics: 0, ..Default::default() };
        assert_eq!(f.shake_scale(), 0.0);
        assert_eq!(f.haptic_scale(), 0.0);
        assert_eq!(CombatFeel::default().haptic_scale(), 1.0);
    }

    #[test]
    fn bosses_come_from_the_mob_db() {
        let yml = "Body:\n  - Id: 1002\n    AegisName: PORING\n  - Id: 1039\n    MvpExp: 100\n    Class: Boss\n    Modes:\n      Mvp: true\n  - Id: 1086\n    Class: Boss\n";
        assert_eq!(boss_ids(yml), vec![1039, 1086]);
    }

    #[test]
    fn a_boss_warns_on_a_long_cast_or_a_dangerous_skill() {
        assert!(boss_cast_warns(SkillEnum::NpcEarthquake, 500));
        assert!(boss_cast_warns(SkillEnum::MgFirebolt, 2000));
        assert!(!boss_cast_warns(SkillEnum::MgFirebolt, 800));
        assert!(!boss_cast_warns(SkillEnum::NpcEarthquake, 0));
        assert_eq!(dangerous_boss_skill(SkillEnum::NpcHelljudgement), Some(14));
    }
}
