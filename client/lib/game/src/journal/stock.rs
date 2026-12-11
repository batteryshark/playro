//! sx (d57m): rAthena's own achievements (`db/re/achievement_db.yml`, ids under 900000): 361 of them progress on the
//! server (feature.achievement), 227 with a reward (an item, a buff script, a title) the player claims with
//! CZ_REQ_ACH_REWARD (0x0a25). The Journal lists them as "Classic" next to PlayRO's own; this reads the file the way
//! rAthena does (the parts the Journal shows) and says in short words what each one wants.

use super::Lazy;

/// The Journal's groups of the classic achievements (rAthena's `Group`s folded into five)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Explore,
    Battle,
    Growth,
    Pets,
    Life,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Explore, Kind::Battle, Kind::Growth, Kind::Pets, Kind::Life];

    pub fn of_group(group: &str) -> Kind {
        match group {
            "Adventure" => Kind::Explore,
            "Battle" => Kind::Battle,
            "Goal_Level" | "Goal_Status" | "Job_Change" | "Goal_Achieve" => Kind::Growth,
            "Taming" => Kind::Pets,
            _ => Kind::Life,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Explore => "Explore",
            Kind::Battle => "Battle",
            Kind::Growth => "Growth",
            Kind::Pets => "Pets",
            Kind::Life => "Life",
        }
    }
}

/// One objective (`Targets`): the monster (AegisName) when it is a kill, how many
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Target {
    pub mob: Option<String>,
    pub count: u32,
}

/// What a claim gives (`Rewards`)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reward {
    /// AegisName and amount
    pub item: Option<(String, u32)>,
    /// A script runs (rAthena's are short buffs: Blessing, Increase AGI...)
    pub script: Option<String>,
    pub title: i32,
}

impl Reward {
    pub fn is_empty(&self) -> bool {
        self.item.is_none() && self.script.is_none() && self.title == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StockDef {
    pub id: u32,
    pub group: String,
    pub name: String,
    pub targets: Vec<Target>,
    pub condition: Option<String>,
    pub dependents: Vec<u32>,
    pub reward: Reward,
    pub score: u32,
}

impl StockDef {
    pub fn kind(&self) -> Kind {
        Kind::of_group(&self.group)
    }

    /// The name without rAthena's "(1)" style numbers kept tight: "I found it! (1)" stays as it is
    pub fn has_reward(&self) -> bool {
        !self.reward.is_empty()
    }

    /// What it wants, in a few words; `mob_name` names a monster's AegisName
    pub fn describe(&self, mob_name: &dyn Fn(&str) -> Option<String>) -> String {
        if let Some(t) = self.targets.iter().find(|t| t.mob.is_some()) {
            let aegis = t.mob.as_deref().unwrap_or_default();
            let name = mob_name(aegis).unwrap_or_else(|| aegis.replace('_', " ").to_lowercase());
            let verb = if self.group == "Taming" { "Tame" } else { "Defeat" };
            return if t.count > 1 { format!("{verb} {name} ×{}", t.count) } else { format!("{verb} {name}") };
        }
        if let Some(c) = &self.condition
            && let Some(text) = describe_condition(&self.group, c)
        {
            return text;
        }
        match self.dependents.len() {
            0 => {}
            1 => return "Finish the one before".into(),
            n => return format!("Finish {n} others"),
        }
        match self.group.as_str() {
            "Adventure" => "Find the spot on this map".into(),
            "Battle" => "Clear the challenge".into(),
            "Chatting" | "Chatting_Count" | "Chatting_Create" | "Chatting_Dying" => "Talk to the right people".into(),
            "Eat" => "Eat something special".into(),
            "Job_Change" => "Change job".into(),
            "Marry" => "Get married".into(),
            "Party" => "Form a party".into(),
            "Baby" => "Adopt or be adopted".into(),
            "Add_Friend" => "Make friends".into(),
            "Enchant_Success" | "Enchant_Fail" => "Refine gear".into(),
            _ => "Keep playing".into(),
        }
    }

    /// The objectives' total and how much of it `objectives` holds (None when it has no counted objective)
    pub fn progress(&self, objectives: &[i32; 10]) -> Option<(u64, u64)> {
        let want: u64 = self.targets.iter().map(|t| u64::from(t.count.max(1))).sum();
        if want <= 1 {
            return None;
        }
        let have: u64 = self
            .targets
            .iter()
            .zip(objectives.iter())
            .map(|(t, &n)| (n.max(0) as u64).min(u64::from(t.count.max(1))))
            .sum();
        Some((have, want))
    }
}

/// A condition in words, for the patterns rAthena's file uses
fn describe_condition(group: &str, c: &str) -> Option<String> {
    let c = c.trim();
    if c == "true" {
        return Some("Log in".into());
    }
    let num_after = |key: &str| -> Option<u64> {
        let at = c.find(key)? + key.len();
        let rest = c[at..].trim_start_matches(|ch: char| ch == ' ' || ch == '>' || ch == '=');
        rest.split(|ch: char| !ch.is_ascii_digit()).next()?.parse().ok()
    };
    if let Some(n) = num_after("AchievementLevel") {
        return Some(format!("Reach achievement level {n}"));
    }
    if let Some(n) = num_after("BaseLevel") {
        return Some(format!("Reach base level {n}"));
    }
    if let Some(n) = num_after("JobLevel") {
        return Some(format!("Reach job level {n}"));
    }
    if let Some(at) = c.find("readparam(b") {
        let stat: String = c[at + 11..].chars().take_while(|ch| ch.is_ascii_alphabetic()).collect();
        let n = num_after(")")?;
        return Some(format!("Raise {} to {n}", stat.to_uppercase()));
    }
    if c.starts_with("Class") {
        return Some("Change job".into());
    }
    let n = num_after("ARG0")?;
    Some(match group {
        "Get_Item" => format!("Find an item worth {} z", thousands(n)),
        "Get_Zeny" => format!("Get {} z at once", thousands(n)),
        "Spend_Zeny" => format!("Spend {} z at once", thousands(n)),
        "Add_Friend" if n > 1 => format!("Make {n} friends"),
        "Enchant_Success" => match num_after("ARG1") {
            Some(r) => format!("Refine to +{r}"),
            None => "Refine gear".into(),
        },
        "Enchant_Fail" => "Fail a refine".into(),
        _ => return None,
    })
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, Default)]
pub struct StockDb {
    /// In the file's order
    pub list: Vec<StockDef>,
}

static DB: Lazy<StockDb> = Lazy::new();

impl StockDb {
    /// The bundled `re/achievement_db.yml`, read on a thread the first time it is asked
    pub fn get() -> Option<&'static StockDb> {
        DB.get("stock-achievement-db", || {
            let dir = super::db_dir()?;
            let text = std::fs::read_to_string(dir.join("re/achievement_db.yml")).ok()?;
            let db = StockDb::parse(&text);
            (!db.list.is_empty()).then_some(db)
        })
    }

    pub fn parse(text: &str) -> StockDb {
        #[derive(PartialEq)]
        enum In {
            None,
            Targets,
            Dependents,
            Rewards,
        }
        let mut list: Vec<StockDef> = Vec::new();
        let mut section = In::None;
        for line in text.lines() {
            // a comment after a value ("Name: Glastheim Challenge Mode # Complete 100 times?")
            let line = match line.find(" #") {
                Some(at) => &line[..at],
                None => line,
            };
            if let Some(id) = line.strip_prefix("  - Id: ") {
                if let Ok(id) = id.trim().parse::<u32>()
                    && id < super::FIRST_PLAYRO_ACHIEVEMENT
                {
                    list.push(StockDef { id, ..Default::default() });
                }
                section = In::None;
                continue;
            }
            let Some(cur) = list.last_mut() else { continue };
            let indent = line.len() - line.trim_start().len();
            let t = line.trim();
            if indent == 4 {
                section = In::None;
                if let Some((k, v)) = t.split_once(':') {
                    let v = unquote(v);
                    match k {
                        "Group" => cur.group = v.to_string(),
                        "Name" => cur.name = v.to_string(),
                        "Condition" => cur.condition = Some(v.trim().to_string()),
                        "Score" => cur.score = v.parse().unwrap_or(0),
                        "Targets" => section = In::Targets,
                        "Dependents" => section = In::Dependents,
                        "Rewards" => section = In::Rewards,
                        _ => {}
                    }
                }
                continue;
            }
            match section {
                In::Targets => {
                    if t.starts_with("- Id:") {
                        cur.targets.push(Target { mob: None, count: 1 });
                    } else if let Some(v) = t.strip_prefix("Mob: ")
                        && let Some(tg) = cur.targets.last_mut()
                    {
                        tg.mob = Some(v.trim().to_string());
                    } else if let Some(v) = t.strip_prefix("Count: ")
                        && let Some(tg) = cur.targets.last_mut()
                    {
                        tg.count = v.trim().parse().unwrap_or(1);
                    }
                }
                In::Dependents => {
                    if let Some((k, v)) = t.split_once(':')
                        && v.trim() == "true"
                        && let Ok(id) = k.trim().parse()
                    {
                        cur.dependents.push(id);
                    }
                }
                In::Rewards => {
                    if let Some((k, v)) = t.split_once(':') {
                        let v = unquote(v);
                        match k {
                            "Item" => cur.reward.item = Some((v.to_string(), 1)),
                            "Amount" => {
                                if let Some(item) = cur.reward.item.as_mut() {
                                    item.1 = v.parse().unwrap_or(1);
                                }
                            }
                            "Script" => cur.reward.script = Some(v.trim().to_string()),
                            "TitleId" => cur.reward.title = v.parse().unwrap_or(0),
                            _ => {}
                        }
                    }
                }
                In::None => {}
            }
        }
        StockDb { list }
    }

    pub fn get_def(&self, id: u32) -> Option<&StockDef> {
        self.list.iter().find(|a| a.id == id)
    }

    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &StockDef> {
        self.list.iter().filter(move |a| a.kind() == kind)
    }

    /// (achievement, title) for each achievement whose reward is a title
    pub fn titles(&self) -> impl Iterator<Item = (u32, i32)> + '_ {
        self.list.iter().filter(|a| a.reward.title != 0).map(|a| (a.id, a.reward.title))
    }
}

/// A buff script's words: "Blessing", "Increase AGI"; else "A blessing"
pub fn script_label(script: &str) -> String {
    let s = script.to_uppercase();
    for (key, label) in [
        ("SC_BLESSING", "Blessing"),
        ("SC_INCREASEAGI", "Increase AGI"),
        ("SC_ASSUMPTIO", "Assumptio"),
        ("SC_KYRIE", "Kyrie Eleison"),
        ("SC_MAGNIFICAT", "Magnificat"),
        ("SC_GLORIA", "Gloria"),
    ] {
        if s.contains(key) {
            return format!("{label} buff");
        }
    }
    "A buff".into()
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YML: &str = r#"Header:
  Type: ACHIEVEMENT_DB
  Version: 2

Body:
  - Id: 120001
    Group: Adventure
    Name: North Prontera Field Exploration(1)
    Rewards:
      Item: Shabby_Purse
    Score: 10
  - Id: 128001
    Group: Battle
    Name: Strange Guest
    Targets:
      - Id: 0
        Mob: XM_CELINE_KIMI
        Count: 10
    Score: 10
  - Id: 129021
    Group: Battle
    Name: Glastheim Challenge Mode # Complete 100 times?
    Rewards:
      TitleId: 1045
    Score: 10
  - Id: 129016
    Group: Adventure
    Name: Arunafeltz Explorer
    Dependents:
      129014: true
      129015: true
    Rewards:
      Item: Old_Violet_Box
      Amount: 2
    Score: 50
  - Id: 200001
    Group: Goal_Level
    Name: Reaching Level 10
    Condition: " BaseLevel >= 10 "
    Rewards:
      Script: " specialeffect2 EF_BLESSING; sc_start SC_BLESSING,30000,10; "
      TitleId: 1023
    Score: 10
  - Id: 200010
    Group: Goal_Status
    Name: STR 90
    Condition: " readparam(bStr) >= 90 "
    Score: 10
  - Id: 220023
    Group: Get_Item
    Name: I found it! (1)
    Condition: " ARG0 >= 100000 "
    Score: 10
  - Id: 110001
    Group: Chatting
    Name: A fan of this polarity
    Targets:
      - Id: 0
        Count: 1
      - Id: 1
        Count: 1
      - Id: 2
        Count: 1
    Score: 10
  - Id: 900001
    Name: "PlayRO's own"
    Score: 10
"#;

    #[test]
    fn the_file_reads_as_rathena_reads_it() {
        let db = StockDb::parse(YML);
        assert_eq!(db.list.len(), 8, "PlayRO's 900000+ stay out");
        let a = db.get_def(120_001).unwrap();
        assert_eq!((a.name.as_str(), a.kind()), ("North Prontera Field Exploration(1)", Kind::Explore));
        assert_eq!(a.reward.item, Some(("Shabby_Purse".into(), 1)));
        let g = db.get_def(129_021).unwrap();
        assert_eq!((g.name.as_str(), g.reward.title), ("Glastheim Challenge Mode", 1045));
        let e = db.get_def(129_016).unwrap();
        assert_eq!((e.dependents.clone(), e.reward.item.clone()), (vec![129_014, 129_015], Some(("Old_Violet_Box".into(), 2))));
        let l = db.get_def(200_001).unwrap();
        assert_eq!((l.kind(), l.reward.title, l.score), (Kind::Growth, 1023, 10));
        assert!(l.reward.script.as_deref().unwrap().contains("SC_BLESSING"));
        assert_eq!(db.titles().collect::<Vec<_>>(), vec![(129_021, 1045), (200_001, 1023)]);
        assert_eq!(db.of_kind(Kind::Battle).count(), 2);
    }

    #[test]
    fn each_says_what_it_wants() {
        let db = StockDb::parse(YML);
        let mob = |a: &str| (a == "XM_CELINE_KIMI").then(|| "Celine Kimi".to_string());
        let says = |id: u32| db.get_def(id).unwrap().describe(&mob);
        assert_eq!(says(128_001), "Defeat Celine Kimi ×10");
        assert_eq!(says(129_016), "Finish 2 others");
        assert_eq!(describe_condition("Goal_Level", " true "), Some("Log in".to_string()));
        assert_eq!(says(200_001), "Reach base level 10");
        assert_eq!(says(200_010), "Raise STR to 90");
        assert_eq!(says(220_023), "Find an item worth 100,000 z");
        assert_eq!(says(120_001), "Find the spot on this map");
        assert_eq!(says(110_001), "Talk to the right people");
        assert_eq!(script_label(db.get_def(200_001).unwrap().reward.script.as_deref().unwrap()), "Blessing buff");
    }

    #[test]
    fn progress_counts_the_objectives() {
        let db = StockDb::parse(YML);
        let mut o = [0; 10];
        o[0] = 4;
        assert_eq!(db.get_def(128_001).unwrap().progress(&o), Some((4, 10)));
        o[0] = 1;
        o[2] = 1;
        assert_eq!(db.get_def(110_001).unwrap().progress(&o), Some((2, 3)));
        assert_eq!(db.get_def(120_001).unwrap().progress(&o), None);
    }

    #[test]
    fn the_bundled_file_reads_when_present() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(file) = here
            .ancestors()
            .map(|p| p.join("upstream/server/db/re/achievement_db.yml"))
            .find(|p| p.exists())
        else {
            return;
        };
        let db = StockDb::parse(&std::fs::read_to_string(file).unwrap());
        assert!(db.list.len() > 300, "{}", db.list.len());
        assert!(db.list.iter().filter(|a| a.has_reward()).count() > 200);
        assert_eq!(db.titles().count(), 17);
        assert!(db.list.iter().all(|a| !a.name.is_empty() && !a.group.is_empty()));
    }
}
