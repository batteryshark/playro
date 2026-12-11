//! sr (docs/SERVER-RULES-DESIGN.md, PlayRO repo): what the server this client talks to has. A PlayRO server
//! answers a whisper to `NPC:PRS_Rules` saying `caps` with `PRS|` lines (server_rules.txt, a coloured server message
//! the network layer takes out of the chat); a stock rAthena server has no such NPC, so the whisper goes to a player
//! of that name and comes back "target not found" (ZC_ACK_WHISPER). Every client feature that needs a PlayRO server
//! mod asks [`ServerCaps::has`] with the mod's id (docs/SERVER-MODS.md); the host's own hooks (auto-loot, compare,
//! walk...) are `host.<name>` in the same table.
//!
//! The wire, in order:
//! ```text
//! PRS|h|<protocol>|<playro_server level>|<gm 0/1>
//! PRS|m|<mod>=<ver>;<mod>=<ver>;...          (one or more)
//! PRS|d|<key>|<group>|<kind>|<default>|<min>|<max>|<choices>|<title>   (one per rule)
//! PRS|r|<key>=<value>;...                    (one or more; later ones alone after any change)
//! PRS|e
//! PRS|x|<key>|<why>                          (a refused request)
//! PRS|u|<map>,<map>,...                      (the warper's unlocked places: in the answer, and one at each unlock)
//! ```
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::RwLock;
use std::time::{Duration, Instant};

/// sr: the mods in force now, for the tables every window reads (quest targets...): None until the server says
static ACTIVE: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// sr: the client's copy of [`ServerCaps::active_mods`] (None: not known yet, every row shown)
pub fn set_active_mods(mods: Option<HashSet<String>>) {
    if let Ok(mut a) = ACTIVE.write() {
        *a = mods;
    }
}

/// sr: the rules' values now, for the tables (the Taekwon's level cap...)
static RULES: RwLock<Option<HashMap<String, i32>>> = RwLock::new(None);

/// sr: the client's copy of the rules' values (None: not known yet, or no PlayRO server)
pub fn set_rule_values(values: Option<HashMap<String, i32>>) {
    if let Ok(mut r) = RULES.write() {
        *r = values;
    }
}

/// sr: a rule's value now (None: not known, or no such rule)
pub fn rule_value(key: &str) -> Option<i32> {
    RULES.read().ok().and_then(|r| r.as_ref().and_then(|m| m.get(key).copied()))
}

/// sr (C12): the Taekwon's and Baby Taekwon's base level cap: our server's rule `rk_cap` (175 or 99) with rk-cap,
/// the official 99 without it, 175 (as before) while the server has not said
pub fn taekwon_cap() -> u16 {
    let has = ACTIVE.read().ok().and_then(|a| a.as_ref().map(|s| s.contains("rk-cap")));
    taekwon_cap_of(has, rule_value("rk_cap"))
}

/// [`taekwon_cap`] from whether the server has rk-cap (None: not known) and its rule
fn taekwon_cap_of(has: Option<bool>, rule: Option<i32>) -> u16 {
    match has {
        None => 175,
        Some(false) => 99,
        Some(true) => rule.map_or(175, |v| v.clamp(1, 275) as u16),
    }
}

/// sr: whether a table row of `mod_id` (None: stock) shows: a stock row always, a mod's while the server has it on
pub fn mod_active(mod_id: Option<&str>) -> bool {
    let Some(m) = mod_id else { return true };
    ACTIVE.read().map_or(true, |a| a.as_ref().is_none_or(|set| set.contains(m)))
}

/// qs: whether the server has the mod and has it on now: false while not known (unlike [`mod_active`], which shows a
/// table row until the server says)
pub fn mod_on(mod_id: &str) -> bool {
    ACTIVE.read().is_ok_and(|a| a.as_ref().is_some_and(|set| set.contains(mod_id)))
}

/// qs: the mod that lets the Kafra storage and the cart take NoStorage / NoCart and bound items (rule `solo_item_storage`)
pub const SOLO_ITEM_STORAGE: &str = "solo-item-storage";
/// qs: the mod that lets NoDrop and bound items be dropped (rule `solo_item_drop`)
pub const SOLO_ITEM_DROP: &str = "solo-item-drop";
/// id: the mod that makes every item come identified (drops, rewards; the bag, cart and storage at login; rule
/// `auto_identify`). Nothing in the client needs it today: the server sends items identified
pub const AUTO_IDENTIFY: &str = "auto-identify";
/// pk: the Kafra Storage Bell opens the storage anywhere out of combat (rule `portable_storage`; porter.rs)
pub const PORTABLE_STORAGE: &str = "portable-storage";
/// pk: the Tool Dealer Bell's porter sells the bag's junk (rule `porter`; porter.rs)
pub const PORTER: &str = "porter";
/// kb: the bank at every Kafra and by the Kafra Storage Bell (rule `kafra_bank`; kafra_bank.txt): the menu's Bank tile
pub const KAFRA_BANK: &str = "kafra-bank";
/// qh: quest objects (heaps, traces, marks) hidden from a player off their quest (rule `quest_objects_hidden`;
/// quest_objects.txt); while on, a silent tap's note asks it which quest the object is part of (field_object.rs)
pub const QUEST_OBJECTS_HIDDEN: &str = "quest-objects-hidden";
/// mw: warps kRO's minimaps paint that rAthena left out (Geffen Dungeon B3 -> B4...; rule `restored_warps`,
/// restored_warps.txt): world.txt's `W@restored-warps` rows, and minimap_dots.txt's `X@restored-warps` covers for
/// their painted dots while it is off
pub const RESTORED_WARPS: &str = "restored-warps";

/// The marker the script's lines start with
pub const PREFIX: &str = "PRS|";
/// The whisper target of the handshake and the rule changes
pub const RULES_NPC: &str = "NPC:PRS_Rules";
/// The Journal's whisper target (journal.txt)
pub const JOURNAL_NPC: &str = "NPC:PRS_Journal";
/// No answer in this long: a stock server
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// The protocol this client speaks
pub const PROTOCOL: u32 = 1;

/// How a rule is shown and edited
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleKind {
    Toggle,
    /// One of `choices`
    Choice,
    /// Hundredths: 250 is 2.5x
    Rate,
    /// Hundredths of a percent: 100 is 1%
    Percent,
    Number,
    /// A kind this client does not know (shown read-only)
    Other(String),
}

impl RuleKind {
    fn parse(s: &str) -> Self {
        match s {
            "toggle" => Self::Toggle,
            "choice" => Self::Choice,
            "rate" => Self::Rate,
            "percent" => Self::Percent,
            "number" => Self::Number,
            other => Self::Other(other.to_string()),
        }
    }
}

/// One rule as the server describes it (`PRS|d|`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleMeta {
    pub key: String,
    /// Difficulty, Classes, Economy, World, Events, Quality of life
    pub group: String,
    pub kind: RuleKind,
    pub default: i32,
    pub min: i32,
    pub max: i32,
    /// For a choice: (value, name)
    pub choices: Vec<(i32, String)>,
    pub title: String,
}

/// What a PlayRO server said it has
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayRo {
    pub protocol: u32,
    /// The battle flag `playro_server`: 0 for PlayRO scripts on stock C++
    pub level: u32,
    pub mods: HashMap<String, u32>,
    pub rules: Vec<RuleMeta>,
    pub values: HashMap<String, i32>,
    /// Whether this character may change the rules
    pub gm: bool,
    /// The warper's places this character has unlocked (`PRS|u|`); None: the server sent none
    pub unlocked: Option<HashSet<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CapsState {
    /// Not asked yet, or no answer yet
    #[default]
    Unknown,
    /// A stock server (or one without server_rules.txt): no PlayRO mod
    Vanilla,
    PlayRo(PlayRo),
}

/// Who a whisper's acknowledgement (ZC_ACK_WHISPER, which names no target) answers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhisperFrom {
    /// The handshake's whisper
    Probe,
    /// One the player sent
    Player,
}

/// The server's capabilities and rules, and the handshake's state
#[derive(Debug, Default)]
pub struct ServerCaps {
    pub state: CapsState,
    /// The answer being read (PRS|h .. PRS|e)
    reading: Option<PlayRo>,
    /// When the handshake's whisper went out (None: not this session yet)
    probe_sent: Option<Instant>,
    /// The whispers waiting for an acknowledgement, oldest first. A whisper to an NPC that exists gets none: the
    /// probe leaves the queue when PRS|h comes
    acks: VecDeque<WhisperFrom>,
    /// The host's hooks (`host.autoloot`, ...), set by the client
    pub host: HashSet<String>,
    /// The last refusal (`PRS|x|key|why`)
    pub refused: Option<(String, String)>,
}

impl ServerCaps {
    /// Whether the server (or the host, for `host.<name>`) has the mod. False while Unknown or Vanilla
    pub fn has(&self, id: &str) -> bool {
        if let Some(h) = id.strip_prefix("host.") {
            return self.host.contains(h);
        }
        matches!(&self.state, CapsState::PlayRo(p) if p.mods.contains_key(id))
    }

    /// sr: whether the mod is there and switched on: a mod with a rule of its own name (`closed-fields` and the
    /// rule `closed_fields`, `era-payon` and `era_payon`) counts only while that rule is not 0
    pub fn on(&self, id: &str) -> bool {
        self.has(id) && self.rule(&id.replace('-', "_")).is_none_or(|v| v != 0)
    }

    /// sr: the mods on now (None: not known yet); a stock server: none
    pub fn active_mods(&self) -> Option<HashSet<String>> {
        match &self.state {
            CapsState::Unknown => None,
            CapsState::Vanilla => Some(HashSet::new()),
            CapsState::PlayRo(p) => Some(p.mods.keys().filter(|m| self.on(m)).cloned().collect()),
        }
    }

    /// sr: the warper's places this character has unlocked, when the server says (with `warper`)
    pub fn unlocked(&self) -> Option<&HashSet<String>> {
        self.playro().filter(|_| self.on("warper")).and_then(|p| p.unlocked.as_ref())
    }

    /// A rule's value now
    pub fn rule(&self, key: &str) -> Option<i32> {
        match &self.state {
            CapsState::PlayRo(p) => p.values.get(key).copied(),
            _ => None,
        }
    }

    /// Whether this character may change the rules (and has a GM's commands)
    pub fn gm(&self) -> bool {
        matches!(&self.state, CapsState::PlayRo(p) if p.gm)
    }

    pub fn is_known(&self) -> bool {
        self.state != CapsState::Unknown
    }

    pub fn is_vanilla(&self) -> bool {
        self.state == CapsState::Vanilla
    }

    pub fn playro(&self) -> Option<&PlayRo> {
        match &self.state {
            CapsState::PlayRo(p) => Some(p),
            _ => None,
        }
    }

    /// A new map-server session (first entry, a reconnect): ask again
    pub fn reset(&mut self) {
        let host = std::mem::take(&mut self.host);
        *self = Self { host, ..Self::default() };
    }

    /// Whether the handshake's whisper is due (once a session)
    pub fn probe_due(&self) -> bool {
        self.probe_sent.is_none()
    }

    /// The handshake's whisper went out
    pub fn probe_sent(&mut self, now: Instant) {
        self.probe_sent = Some(now);
        self.acks.push_back(WhisperFrom::Probe);
    }

    /// A whisper the player sent (its acknowledgement is theirs)
    pub fn player_whispered(&mut self) {
        self.acks.push_back(WhisperFrom::Player);
    }

    /// A whisper's acknowledgement came: whose it is. The probe's (result "target not found"): a stock server
    pub fn ack(&mut self, result: u8) -> WhisperFrom {
        let from = self.acks.pop_front().unwrap_or(WhisperFrom::Player);
        if from == WhisperFrom::Probe && result != 0 && self.reading.is_none() && !matches!(self.state, CapsState::PlayRo(_)) {
            self.state = CapsState::Vanilla;
        }
        from
    }

    /// Once a frame: no answer within [`PROBE_TIMEOUT`] is a stock server (an answer cut short is taken as it is).
    /// True when the state changed
    pub fn check_timeout(&mut self, now: Instant) -> bool {
        if self.state != CapsState::Unknown {
            return false;
        }
        let Some(at) = self.probe_sent else { return false };
        if now.duration_since(at) < PROBE_TIMEOUT {
            return false;
        }
        self.state = match self.reading.take() {
            Some(p) => CapsState::PlayRo(p),
            None => CapsState::Vanilla,
        };
        true
    }

    /// A `PRS|` line. False when it is not one (it then belongs in the chat). The state turns PlayRO at `PRS|e`
    pub fn apply_line(&mut self, line: &str) -> bool {
        let Some(rest) = line.strip_prefix(PREFIX) else { return false };
        let mut f = rest.split('|');
        let tag = f.next().unwrap_or("");
        match tag {
            "h" => {
                let num = |s: Option<&str>| s.and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
                let protocol = num(f.next());
                let level = num(f.next());
                let gm = num(f.next()) != 0;
                self.reading = Some(PlayRo { protocol, level, gm, ..PlayRo::default() });
                // the probe is answered: an NPC whisper gets no acknowledgement
                if let Some(i) = self.acks.iter().position(|w| *w == WhisperFrom::Probe) {
                    self.acks.remove(i);
                }
            }
            "m" => {
                if let Some(p) = self.reading.as_mut() {
                    for (k, v) in pairs(f.next().unwrap_or("")) {
                        p.mods.insert(k, v.max(0) as u32);
                    }
                }
            }
            "d" => {
                let parts: Vec<&str> = f.collect();
                if let (Some(p), true) = (self.reading.as_mut(), parts.len() >= 8) {
                    let int = |s: &str| s.trim().parse::<i32>().unwrap_or(0);
                    let meta = RuleMeta {
                        key: parts[0].to_string(),
                        group: parts[1].to_string(),
                        kind: RuleKind::parse(parts[2]),
                        default: int(parts[3]),
                        min: int(parts[4]),
                        max: int(parts[5]),
                        choices: parts[6]
                            .split(',')
                            .filter_map(|c| c.split_once('='))
                            .filter_map(|(v, n)| Some((v.trim().parse().ok()?, n.to_string())))
                            .collect(),
                        // a title with a '|' in it: the rest of the line
                        title: parts[7..].join("|"),
                    };
                    p.rules.retain(|r| r.key != meta.key);
                    p.rules.push(meta);
                }
            }
            "r" => {
                let values = pairs(f.next().unwrap_or(""));
                if let Some(p) = self.reading.as_mut() {
                    p.values.extend(values);
                } else if let CapsState::PlayRo(p) = &mut self.state {
                    p.values.extend(values);
                }
            }
            "e" => {
                if let Some(p) = self.reading.take() {
                    self.state = CapsState::PlayRo(p);
                }
            }
            "u" => {
                let maps = f.next().unwrap_or("").split(',').filter(|m| !m.is_empty()).map(str::to_string);
                let target = match (self.reading.as_mut(), &mut self.state) {
                    (Some(p), _) => Some(p),
                    (None, CapsState::PlayRo(p)) => Some(p),
                    _ => None,
                };
                if let Some(p) = target {
                    p.unlocked.get_or_insert_with(HashSet::new).extend(maps);
                }
            }
            "x" => {
                let key = f.next().unwrap_or("").to_string();
                let why = f.next().unwrap_or("").to_string();
                self.refused = Some((key, why));
            }
            _ => {}
        }
        true
    }

    /// One line for the log
    pub fn summary(&self) -> String {
        match &self.state {
            CapsState::Unknown => "unknown".into(),
            CapsState::Vanilla => "vanilla (no PlayRO mods)".into(),
            CapsState::PlayRo(p) => {
                let mut mods: Vec<&str> = p.mods.keys().map(String::as_str).collect();
                mods.sort_unstable();
                format!(
                    "PlayRO protocol {} level {}, gm {}, {} mods ({}), {} rules, {} values, {} warper places unlocked",
                    p.protocol,
                    p.level,
                    p.gm,
                    p.mods.len(),
                    mods.join(","),
                    p.rules.len(),
                    p.values.len(),
                    p.unlocked.as_ref().map_or("no".to_string(), |u| u.len().to_string())
                )
            }
        }
    }
}

/// `a=1;b=2` (a bad number is skipped)
fn pairs(s: &str) -> Vec<(String, i32)> {
    s.split(';')
        .filter_map(|kv| kv.split_once('='))
        .filter_map(|(k, v)| Some((k.trim().to_string(), v.trim().parse::<i32>().ok()?)))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// The whisper that changes a rule (the Server Rules page; GM only, checked by the server)
pub fn set_request(key: &str, value: i32) -> String {
    format!("set#{key}#{value}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playro() -> ServerCaps {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        for l in [
            "PRS|h|1|20261112|1",
            "PRS|m|journal=1;warper=1;achievements=1",
            "PRS|m|tk-mission-kills=20261112",
            "PRS|d|mvp_difficulty|Difficulty|choice|0|0|2|0=Original,1=Story,2=Heroic|MVP difficulty",
            "PRS|d|base|Economy|rate|100|0|100000||Base EXP",
            "PRS|r|mvp_difficulty=1;base=250",
            "PRS|r|tk_kills=100",
            "PRS|e",
        ] {
            assert!(c.apply_line(l), "{l}");
        }
        c
    }

    #[test]
    fn a_playro_answer_turns_the_caps_on_at_its_end() {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        assert!(c.apply_line("PRS|h|1|20261112|0"));
        assert!(c.apply_line("PRS|m|journal=1"));
        // not before PRS|e
        assert!(!c.has("journal") && !c.is_known());
        assert!(c.apply_line("PRS|e"));
        assert!(c.has("journal") && !c.has("warper") && !c.gm());
        let c = playro();
        assert!(c.has("warper") && c.has("tk-mission-kills") && c.gm());
        let p = c.playro().unwrap();
        assert_eq!((p.protocol, p.level, p.mods["tk-mission-kills"]), (1, 20261112, 20261112));
        assert_eq!(c.rule("mvp_difficulty"), Some(1));
        assert_eq!(c.rule("base"), Some(250));
        assert_eq!(c.rule("tk_kills"), Some(100));
        assert_eq!(c.rule("nope"), None);
        let mvp = &p.rules[0];
        assert_eq!(mvp.kind, RuleKind::Choice);
        assert_eq!(mvp.choices, vec![(0, "Original".to_string()), (1, "Story".to_string()), (2, "Heroic".to_string())]);
        assert_eq!((mvp.group.as_str(), mvp.title.as_str(), mvp.default, mvp.max), ("Difficulty", "MVP difficulty", 0, 2));
        assert_eq!(p.rules[1].kind, RuleKind::Rate);
        assert!(p.rules[1].choices.is_empty());
    }

    #[test]
    fn a_change_later_updates_the_rule() {
        let mut c = playro();
        assert!(c.apply_line("PRS|r|mvp_difficulty=2"));
        assert_eq!(c.rule("mvp_difficulty"), Some(2));
        assert!(c.apply_line("PRS|x|base|not allowed"));
        assert_eq!(c.refused, Some(("base".into(), "not allowed".into())));
        // other lines are the chat's
        assert!(!c.apply_line("PRJ|e"));
        assert!(!c.apply_line("Warper: Payon unlocked."));
    }

    #[test]
    fn target_not_found_for_the_probe_is_a_stock_server() {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        assert_eq!(c.ack(1), WhisperFrom::Probe);
        assert!(c.is_vanilla() && !c.has("journal") && c.rule("base").is_none() && !c.gm());
        // a later whisper's acknowledgement is the player's
        c.player_whispered();
        assert_eq!(c.ack(0), WhisperFrom::Player);
        // with nothing waiting: the player's
        assert_eq!(c.ack(1), WhisperFrom::Player);
    }

    #[test]
    fn a_playro_answer_takes_the_probe_off_the_ack_queue() {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        c.player_whispered();
        c.apply_line("PRS|h|1|20261112|1");
        // the player's whisper's "not found" is theirs, and the answer still completes
        assert_eq!(c.ack(1), WhisperFrom::Player);
        c.apply_line("PRS|e");
        assert!(matches!(c.state, CapsState::PlayRo(_)));
    }

    #[test]
    fn silence_is_a_stock_server_and_a_cut_answer_counts() {
        let t0 = Instant::now();
        let mut c = ServerCaps::default();
        assert!(c.probe_due());
        c.probe_sent(t0);
        assert!(!c.probe_due());
        assert!(!c.check_timeout(t0 + Duration::from_secs(9)));
        assert!(c.check_timeout(t0 + PROBE_TIMEOUT));
        assert!(c.is_vanilla());
        // the late "not found" of that probe changes nothing and is not the player's error to show
        assert_eq!(c.ack(1), WhisperFrom::Probe);
        let mut c = ServerCaps::default();
        c.probe_sent(t0);
        c.apply_line("PRS|h|1|0|0");
        c.apply_line("PRS|m|journal=1");
        assert!(c.check_timeout(t0 + PROBE_TIMEOUT));
        assert!(c.has("journal"));
        assert_eq!(c.playro().unwrap().level, 0);
    }

    #[test]
    fn a_new_session_asks_again_and_keeps_the_host() {
        let mut c = playro();
        c.host.insert("autoloot".into());
        assert!(c.has("host.autoloot") && !c.has("host.walk"));
        c.reset();
        assert!(c.probe_due() && !c.is_known() && !c.has("journal"));
        assert!(c.has("host.autoloot"));
    }

    #[test]
    fn a_mod_with_a_rule_of_its_name_is_on_only_while_the_rule_is() {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        for l in ["PRS|h|1|20261112|1", "PRS|m|era-payon=1;closed-fields=1;warper=1", "PRS|r|era_payon=0;closed_fields=1", "PRS|e"] {
            c.apply_line(l);
        }
        assert!(c.has("era-payon") && !c.on("era-payon"));
        assert!(c.on("closed-fields") && c.on("warper"));
        let a = c.active_mods().unwrap();
        assert!(a.contains("warper") && !a.contains("era-payon"));
        c.apply_line("PRS|r|era_payon=1");
        assert!(c.on("era-payon"));
        assert_eq!(ServerCaps::default().active_mods(), None);
    }

    #[test]
    fn the_warpers_unlocked_places_come_in_the_answer_and_one_by_one() {
        let mut c = ServerCaps::default();
        c.probe_sent(Instant::now());
        for l in ["PRS|h|1|20261112|0", "PRS|m|warper=1", "PRS|u|prontera,izlude", "PRS|u|payon", "PRS|e"] {
            c.apply_line(l);
        }
        let u = c.unlocked().unwrap();
        assert!(u.contains("prontera") && u.contains("payon") && !u.contains("geffen"));
        c.apply_line("PRS|u|geffen");
        assert!(c.unlocked().unwrap().contains("geffen"));
        // none unlocked yet: an empty line, an empty set
        let mut c = ServerCaps::default();
        for l in ["PRS|h|1|20261112|0", "PRS|m|warper=1", "PRS|u|", "PRS|e"] {
            c.apply_line(l);
        }
        assert!(c.unlocked().unwrap().is_empty());
    }

    #[test]
    fn the_taekwon_cap_follows_the_server() {
        assert_eq!(taekwon_cap_of(None, None), 175);
        assert_eq!(taekwon_cap_of(Some(false), Some(175)), 99);
        assert_eq!(taekwon_cap_of(Some(true), Some(99)), 99);
        assert_eq!(taekwon_cap_of(Some(true), None), 175);
    }

    #[test]
    fn the_set_request_is_a_whisper_split_on_hashes() {
        assert_eq!(set_request("mvp_difficulty", 2), "set#mvp_difficulty#2");
    }
}
