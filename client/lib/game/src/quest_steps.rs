//! fx3 (rv3 Q1, F2): what the quest card says to do next, short and imperative, where kRO's data only has a story
//! paragraph ("You must escape from ship that wrecked on desert island after a…"). The first quests of the game
//! (the Novice's cabin and Remote Island: rAthena npc/re/jobs/novice/academy.txt) have a curated step with its
//! target on the map the player stands on; before the first quest is given the cabin still says what to do
//! ("Leave the cabin"). Every other quest: the step made from the quest db (quest-titles.py), else the summary's
//! first sentence.

/// Wood (6008): what the Sailor's quest (21008) wants, two of them from the island's Porings
pub const WOOD: u32 = 6008;
/// The island's Poring (npc/re/mobs/int_land.txt)
pub const ISLAND_PORING: u32 = 2401;
/// "Escape the Wreck": set by the Wounded Swordsman in the cabin, completed by Captain Carocc on the island
pub const ESCAPE_THE_WRECK: u32 = 21001;
/// "The first battle": Captain Carocc's 2 Wood for the Sailor
pub const FIRST_BATTLE: u32 = 21008;
/// Doram's first ("Beginning"): Vigilante Ajegna on Ravioli Plain
pub const DORAM_BEGINNING: u32 = 7711;

/// A curated next step
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The card's line: "Leave the cabin", "Get Wood from Porings 1 / 2"
    pub step: String,
    /// The cell on the player's map to go to (None: a hunt: the nearest `hunt` monster in sight)
    pub target: Option<(u16, u16)>,
    /// Who is there ("Captain Carocc"), named after the step on the card
    pub who: Option<&'static str>,
    /// A hunt: the monster to go for
    pub hunt: Option<u32>,
}

/// The intro maps: the cabin (iz_int, iz_int01..04) and Remote Island (int_land, int_land01..04)
fn family(map: &str) -> Option<&'static str> {
    let m = crate::map_key(map);
    let rest = |base: &str| m.strip_prefix(base).is_some_and(|r| r.is_empty() || (r.len() == 2 && r.chars().all(|c| c.is_ascii_digit())));
    if rest("iz_int") {
        Some("iz_int")
    } else if rest("int_land") {
        Some("int_land")
    } else {
        None
    }
}

/// The cabin's first room (the player wakes at 18,30): its door is at 27,30 (#room_out, to 51,30)
fn in_first_room(at: (u16, u16)) -> bool {
    at.0 < 40
}

/// A curated step for quest `quest` (None: no quest under way) on map `here` at cell `at`; `bag` counts an item.
/// None: not one of the first quests, or not on its maps
pub fn curated(quest: Option<u32>, here: &str, at: (u16, u16), bag: &dyn Fn(u32) -> i32) -> Option<Step> {
    let fam = family(here);
    let to = |step: &str, x: u16, y: u16, who: Option<&'static str>| Step { step: step.to_string(), target: Some((x, y)), who, hunt: None };
    match (quest, fam) {
        // the cabin: out of the first room, the Wounded Swordsman (who gives 21001), then the ladder up (#ship_out)
        (None | Some(ESCAPE_THE_WRECK), Some("iz_int")) if in_first_room(at) => Some(to("Leave the cabin", 27, 30, None)),
        (None, Some("iz_int")) => Some(to("Talk to the Wounded Swordsman", 56, 32, Some("Wounded Swordsman"))),
        (Some(ESCAPE_THE_WRECK), Some("iz_int")) => Some(to("Go up on deck", 56, 15, None)),
        // the island: the captain (completes 21001, gives 21008)
        (Some(ESCAPE_THE_WRECK), Some("int_land")) => Some(to("Find Captain Carocc", 78, 103, Some("Captain Carocc"))),
        (Some(FIRST_BATTLE), Some("int_land")) => {
            let have = bag(WOOD).clamp(0, 2);
            if have < 2 {
                Some(Step { step: format!("Get Wood from Porings {have} / 2"), target: None, who: None, hunt: Some(ISLAND_PORING) })
            } else {
                Some(to("Bring the Wood to the Sailor", 58, 69, Some("Sailor")))
            }
        }
        // the island with nothing under way: the captain first, then (21008 done) the ship to Izlude
        (None, Some("int_land")) => Some(to("Find Captain Carocc", 78, 103, Some("Captain Carocc"))),
        _ => None,
    }
}

/// The title of the card when no quest is under way but `curated(None, ..)` has a step
pub const NO_QUEST_TITLE: &str = "Shipwrecked";

/// Short steps for quests whose generated step is clumsy ("Talk to Vigilante Ajegna in Ravioli Plain")
pub fn short_step(quest: u32) -> Option<&'static str> {
    match quest {
        DORAM_BEGINNING => Some("Talk to Vigilante Ajegna"),
        _ => None,
    }
}

/// The first sentence of `text` (kRO's summaries are paragraphs): up to the first ". ", "! " or "? ", else the whole
/// first line
pub fn first_sentence(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if matches!(b, b'.' | b'!' | b'?') && bytes.get(i + 1).is_none_or(|n| *n == b' ') {
            // "Yo Ho!" is a sentence too short to say anything: go on to the next one
            if i < 12 {
                continue;
            }
            return line[..=i].trim_end_matches('.').trim().to_string();
        }
    }
    line.trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: u32) -> i32 {
        0
    }

    #[test]
    fn the_cabin_says_what_to_do_before_and_after_the_first_quest() {
        let s = curated(None, "iz_int", (18, 30), &none).unwrap();
        assert_eq!((s.step.as_str(), s.target), ("Leave the cabin", Some((27, 30))));
        let s = curated(None, "iz_int02", (51, 30), &none).unwrap();
        assert_eq!(s.step, "Talk to the Wounded Swordsman");
        assert_eq!(s.who, Some("Wounded Swordsman"));
        let s = curated(Some(ESCAPE_THE_WRECK), "iz_int.gat", (52, 30), &none).unwrap();
        assert_eq!((s.step.as_str(), s.target), ("Go up on deck", Some((56, 15))));
        let s = curated(Some(ESCAPE_THE_WRECK), "int_land", (85, 107), &none).unwrap();
        assert_eq!((s.step.as_str(), s.target, s.who), ("Find Captain Carocc", Some((78, 103)), Some("Captain Carocc")));
        // not the intro maps, not the intro quests
        assert_eq!(curated(None, "izlude", (128, 142), &none), None);
        assert_eq!(curated(Some(ESCAPE_THE_WRECK), "iz_int_x", (52, 30), &none), None);
        assert_eq!(curated(Some(1000), "int_land", (85, 107), &none), None);
    }

    #[test]
    fn the_first_battle_counts_the_wood_then_sends_you_to_the_sailor() {
        let s = curated(Some(FIRST_BATTLE), "int_land", (78, 100), &|i| if i == WOOD { 1 } else { 0 }).unwrap();
        assert_eq!(s.step, "Get Wood from Porings 1 / 2");
        assert_eq!((s.target, s.hunt), (None, Some(ISLAND_PORING)));
        let s = curated(Some(FIRST_BATTLE), "int_land01", (78, 100), &|_| 5).unwrap();
        assert_eq!((s.step.as_str(), s.target, s.who), ("Bring the Wood to the Sailor", Some((58, 69)), Some("Sailor")));
    }

    #[test]
    fn a_summary_gives_its_first_sentence() {
        assert_eq!(
            first_sentence("Find ship repair materials that was stolen by Poring. I was asked by crew to bring back 2 piece of Lumbers."),
            "Find ship repair materials that was stolen by Poring"
        );
        assert_eq!(
            first_sentence("Yo Ho! I am a fabulous Doram from Pa~sta! I've climbed Laviol mountain."),
            "Yo Ho! I am a fabulous Doram from Pa~sta!"
        );
        assert_eq!(first_sentence("\n  Talk to Emily\n"), "Talk to Emily");
        assert_eq!(first_sentence("Version 1.5 is out. Go"), "Version 1.5 is out");
        assert_eq!(first_sentence(""), "");
    }
}
