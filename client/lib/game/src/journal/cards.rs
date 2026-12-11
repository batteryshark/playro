//! The card album's sets: rAthena's item combos (`db/re/item_combos.yml`, then `db/import/item_combos.yml`)
//! whose every piece is a card, and their bonus scripts in words where the bonus is a plain one.

use super::Lazy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSet {
    /// The pieces (item AegisNames)
    pub pieces: Vec<String>,
    /// The bonus script as written
    pub script: String,
}

#[derive(Debug, Default)]
pub struct Combos {
    /// Every combo, cards or not
    pub all: Vec<CardSet>,
}

static DB: Lazy<Combos> = Lazy::new();

impl Combos {
    pub fn get() -> Option<&'static Combos> {
        DB.get("item-combos", || {
            let dir = super::db_dir()?;
            let mut all = Vec::new();
            for file in ["re/item_combos.yml", "import/item_combos.yml"] {
                if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                    all.extend(parse_combos(&text));
                }
            }
            (!all.is_empty()).then_some(Combos { all })
        })
    }

    /// The combos whose every piece `is_card` says is a card
    pub fn card_sets<'a>(&'a self, is_card: impl Fn(&str) -> bool + 'a) -> impl Iterator<Item = &'a CardSet> + 'a {
        self.all.iter().filter(move |c| c.pieces.len() > 1 && c.pieces.iter().all(|p| is_card(p)))
    }
}

/// The combos of one item_combos file: each `Combo:` list of a `Combos:` entry is one set, with the entry's script
pub fn parse_combos(text: &str) -> Vec<CardSet> {
    let mut out = Vec::new();
    let mut entry_sets: Vec<Vec<String>> = Vec::new();
    let mut script = String::new();
    let mut in_script = false;
    let flush = |sets: &mut Vec<Vec<String>>, script: &mut String, out: &mut Vec<CardSet>| {
        for pieces in sets.drain(..) {
            if !pieces.is_empty() {
                out.push(CardSet { pieces, script: script.trim().to_string() });
            }
        }
        script.clear();
    };
    for line in text.lines() {
        if line.starts_with("  - Combos:") {
            flush(&mut entry_sets, &mut script, &mut out);
            in_script = false;
            continue;
        }
        let t = line.trim();
        if in_script {
            if line.starts_with("      ") {
                script.push_str(t);
                script.push('\n');
                continue;
            }
            in_script = false;
        }
        if t == "- Combo:" {
            entry_sets.push(Vec::new());
        } else if let Some(piece) = t.strip_prefix("- ")
            && line.starts_with("          ")
            && let Some(set) = entry_sets.last_mut()
        {
            let piece = piece.split('#').next().unwrap_or("").trim();
            if !piece.is_empty() {
                set.push(piece.to_string());
            }
        } else if let Some(s) = line.strip_prefix("    Script:") {
            let s = s.trim();
            if s == "|" {
                in_script = true;
            } else {
                script.push_str(s.trim_matches('"'));
            }
        }
    }
    flush(&mut entry_sets, &mut script, &mut out);
    out
}

/// A bonus script in words (dx: the item sheets' reader, [`crate::bonus_text`]: every bonus, its conditions and
/// chances; was a list of ~25 plain bonuses and "Special effect" for the rest)
pub fn describe_bonus(script: &str, names: &dyn crate::bonus_text::Names) -> Vec<String> {
    crate::bonus_text::lines(script, names)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMBOS: &str = r#"Body:
  - Combos:
      - Combo:
          - Dragon_Slayer    # 1166
          - Dragon_Breath    # 2527
      - Combo:
          - Gae_Bolg    # 1474
          - Dragon_Breath    # 2527
    Script: |
      bonus2 bAddRace,RC_Dragon,5;
  - Combos:
      - Combo:
          - Mantis_Card
          - Kukre_Card
    Script: |
      bonus bStr,3;
      bonus bMaxHPrate,10;
  - Combos:
      - Combo:
          - A_Card
          - B_Card
    Script: "bonus bAgi,1;"
"#;

    #[test]
    fn combos_read_as_sets() {
        let c = parse_combos(COMBOS);
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].pieces, vec!["Dragon_Slayer", "Dragon_Breath"]);
        assert_eq!(c[1].script, "bonus2 bAddRace,RC_Dragon,5;");
        assert_eq!(c[2].pieces, vec!["Mantis_Card", "Kukre_Card"]);
        assert_eq!(c[2].script, "bonus bStr,3;\nbonus bMaxHPrate,10;");
        assert_eq!(c[3].script, "bonus bAgi,1;");
        let combos = Combos { all: c };
        let sets: Vec<_> = combos.card_sets(|p| p.ends_with("_Card")).collect();
        assert_eq!(sets.len(), 2);
    }

    #[test]
    fn bonuses_read_in_words() {
        let n = &crate::bonus_text::NoNames;
        assert_eq!(describe_bonus("bonus bStr,3;\nbonus bMaxHPrate,10;", n), vec!["STR +3", "Max HP +10%"]);
        assert_eq!(
            describe_bonus("bonus bDef,-2; bonus2 bAddRace,RC_Dragon,5;", n),
            vec!["DEF -2", "Increases physical damage against Dragon race monsters by 5%"]
        );
    }

    #[test]
    fn the_bundled_combos_read_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(file) = here
            .ancestors()
            .map(|p| p.join("upstream/server/db/re/item_combos.yml"))
            .find(|p| p.exists())
        else {
            return;
        };
        let c = parse_combos(&std::fs::read_to_string(file).unwrap());
        assert!(c.len() > 300);
        let sets = Combos { all: c };
        assert!(sets.card_sets(|p| p.ends_with("_Card")).count() > 20);
    }
}
