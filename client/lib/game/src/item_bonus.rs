//! d26 (TODO 14): the plain bonuses of an item's script (`bonus bStr,1;`), for the comparison cards. Only
//! top-level `bonus <name>,<number>;` lines are read; anything else (an `if`, `getrefine()`, `autobonus`,
//! `bonus2`, `skill`, a combo...) marks the item as having a special effect, which the card names and leaves to
//! the description. The server's own status calculation gives the exact totals (compare.rs).

/// What the cards compare, in the order they list it
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stat {
    Atk,
    Matk,
    Def,
    Mdef,
    Str,
    Agi,
    Vit,
    Int,
    Dex,
    Luk,
    MaxHp,
    MaxSp,
    MaxHpRate,
    MaxSpRate,
    AtkRate,
    MatkRate,
    Aspd,
    AspdRate,
    Hit,
    Flee,
    PerfectDodge,
    Crit,
    CastRate,
    DelayRate,
    LongAtkRate,
    ShortAtkRate,
    CritAtkRate,
    HealPower,
    SpCostRate,
    HpRegenRate,
    SpRegenRate,
    SpeedRate,
}

impl Stat {
    pub fn label(self) -> &'static str {
        match self {
            Stat::Atk => "ATK",
            Stat::Matk => "MATK",
            Stat::Def => "DEF",
            Stat::Mdef => "MDEF",
            Stat::Str => "STR",
            Stat::Agi => "AGI",
            Stat::Vit => "VIT",
            Stat::Int => "INT",
            Stat::Dex => "DEX",
            Stat::Luk => "LUK",
            Stat::MaxHp => "Max HP",
            Stat::MaxSp => "Max SP",
            Stat::MaxHpRate => "Max HP %",
            Stat::MaxSpRate => "Max SP %",
            Stat::AtkRate => "ATK %",
            Stat::MatkRate => "MATK %",
            Stat::Aspd => "ASPD",
            Stat::AspdRate => "ASPD %",
            Stat::Hit => "HIT",
            Stat::Flee => "FLEE",
            Stat::PerfectDodge => "Perfect dodge",
            Stat::Crit => "CRIT",
            Stat::CastRate => "Cast time %",
            Stat::DelayRate => "After-cast delay %",
            Stat::LongAtkRate => "Ranged damage %",
            Stat::ShortAtkRate => "Melee damage %",
            Stat::CritAtkRate => "Critical damage %",
            Stat::HealPower => "Heal power %",
            Stat::SpCostRate => "SP cost %",
            Stat::HpRegenRate => "HP regen %",
            Stat::SpRegenRate => "SP regen %",
            Stat::SpeedRate => "Move speed %",
        }
    }

    /// Whether less is better (cast time, delay, SP cost)
    pub fn lower_is_better(self) -> bool {
        matches!(self, Stat::CastRate | Stat::DelayRate | Stat::SpCostRate)
    }
}

/// A script's plain bonuses, and whether it does more than those
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bonuses {
    pub stats: Vec<(Stat, i32)>,
    pub special: bool,
}

impl Bonuses {
    pub fn add(&mut self, stat: Stat, v: i32) {
        if let Some(s) = self.stats.iter_mut().find(|(s, _)| *s == stat) {
            s.1 += v;
        } else {
            self.stats.push((stat, v));
        }
    }

    pub fn get(&self, stat: Stat) -> i32 {
        self.stats.iter().find(|(s, _)| *s == stat).map_or(0, |s| s.1)
    }

    pub fn merge(&mut self, other: &Bonuses) {
        for &(s, v) in &other.stats {
            self.add(s, v);
        }
        self.special |= other.special;
    }
}

/// `bonus <name>` → what it adds to (several for the stat groups)
pub(crate) fn stats_of(name: &str) -> Option<&'static [Stat]> {
    use Stat::*;
    Some(match name {
        "bStr" => &[Str],
        "bAgi" => &[Agi],
        "bVit" => &[Vit],
        "bInt" => &[Int],
        "bDex" => &[Dex],
        "bLuk" => &[Luk],
        "bAllStats" => &[Str, Agi, Vit, Int, Dex, Luk],
        "bAgiVit" => &[Agi, Vit],
        "bAgiDexStr" => &[Agi, Dex, Str],
        "bMaxHP" => &[MaxHp],
        "bMaxSP" => &[MaxSp],
        "bMaxHPrate" => &[MaxHpRate],
        "bMaxSPrate" => &[MaxSpRate],
        "bBaseAtk" | "bAtk" => &[Atk],
        "bAtkRate" => &[AtkRate],
        "bMatk" => &[Matk],
        "bMatkRate" => &[MatkRate],
        "bDef" => &[Def],
        "bMdef" => &[Mdef],
        "bHit" => &[Hit],
        "bFlee" => &[Flee],
        "bFlee2" => &[PerfectDodge],
        "bCritical" => &[Crit],
        "bAspd" => &[Aspd],
        "bAspdRate" => &[AspdRate],
        "bVariableCastrate" | "bCastrate" => &[CastRate],
        "bDelayrate" => &[DelayRate],
        "bLongAtkRate" => &[LongAtkRate],
        "bShortAtkRate" => &[ShortAtkRate],
        "bCritAtkRate" => &[CritAtkRate],
        "bHealPower" => &[HealPower],
        "bUseSPrate" => &[SpCostRate],
        "bHPrecovRate" => &[HpRegenRate],
        "bSPrecovRate" => &[SpRegenRate],
        "bSpeedRate" | "bSpeedAddRate" => &[SpeedRate],
        _ => return None,
    })
}

/// The script's statements at brace depth 0, and whether any were inside braces
fn top_level(script: &str) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut nested = false;
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut in_str = false;
    for ch in script.chars() {
        if in_str {
            cur.push(ch);
            if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                cur.push(ch);
            }
            '{' => {
                if depth == 0 && !cur.trim().is_empty() {
                    // `if (...) {`: the head is a statement of its own (special)
                    out.push(std::mem::take(&mut cur));
                }
                depth += 1;
                nested = true;
            }
            '}' => {
                depth -= 1;
                if depth <= 0 {
                    depth = 0;
                    cur.clear();
                }
            }
            ';' if depth == 0 => out.push(std::mem::take(&mut cur)),
            _ if depth == 0 => cur.push(ch),
            _ => {}
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    let out = out
        .into_iter()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty() && !s.starts_with("//"))
        .collect();
    (out, nested)
}

/// An item's (or a card's) script read for its plain bonuses
pub fn parse(script: &str) -> Bonuses {
    let mut b = Bonuses::default();
    let (statements, nested) = top_level(script);
    b.special |= nested;
    for s in statements {
        let Some(rest) = s.strip_prefix("bonus ") else {
            b.special = true;
            continue;
        };
        let Some((name, value)) = rest.split_once(',') else {
            b.special = true;
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        match (stats_of(name), value.parse::<i32>()) {
            (Some(stats), Ok(v)) => {
                for &stat in stats {
                    b.add(stat, v);
                }
            }
            _ => b.special = true,
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_bonuses_are_read_and_the_rest_is_special() {
        let b = parse("bonus bStr,2;\nbonus bMaxHP,100;\nbonus bAllStats,1;");
        assert_eq!(b.get(Stat::Str), 3);
        assert_eq!(b.get(Stat::Luk), 1);
        assert_eq!(b.get(Stat::MaxHp), 100);
        assert!(!b.special);

        let b = parse("bonus bAtkRate,5;\nif (getrefine() >= 7) {\n  bonus bAtkRate,5;\n}");
        assert_eq!(b.get(Stat::AtkRate), 5);
        assert!(b.special);

        let b = parse("bonus bAtk,getrefine()*2;");
        assert_eq!(b.get(Stat::Atk), 0);
        assert!(b.special);

        let b = parse("bonus2 bAddRace,RC_Demon,10;\nbonus bLuk,1;");
        assert_eq!(b.get(Stat::Luk), 1);
        assert!(b.special);

        let b = parse("autobonus \"{ bonus bAtk,50; }\",10,5000;");
        assert!(b.special);
        assert_eq!(b.get(Stat::Atk), 0);
        assert_eq!(parse(""), Bonuses::default());
    }
}
