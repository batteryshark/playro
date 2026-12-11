//! fe: the Novice cabin's first tips, and (Q3) the academy's NPC lines, in the player's own controls. rAthena's academy.txt (iz_int#intro_start)
//! announces kRO's PC wording in red ("clicking the ground with the left mouse button", "holding down the right
//! mouse button"): the first thing a new player reads, on a phone or with a controller. The server's lines are
//! stock rAthena (another server sends the same), so the client says them its own way; any other text is left as
//! it came.

/// What the player plays with
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    /// Mouse and keyboard (the desktop): the server's words are right
    Mouse,
    /// Touch, landscape: the portrait opens the menu
    Touch,
    /// fx3 (rv3 F5): touch held upright: no portrait; the deck's buttons (Items, Gear, Skills, Map, Chat, Quests,
    /// Menu) under the game
    Upright,
    Pad,
}

const MOVE: &str = "[Tip] You can move to the desired point by clicking the ground with the left mouse button.";
const ROTATE: &str = "[Tip] While holding down the right mouse button, drag to rotate the screen.";
/// fx3 (rv3 F5): the cabin's third tip, not a PC one but kRO's words for the portal
const WARP: &str = "[Tip] You can leave through the bluish warp gate.";

/// The tip `text` for `controls`, when it is one of the cabin's mouse tips; None to show `text` unchanged
pub fn rephrase(text: &str, controls: Controls) -> Option<&'static str> {
    let text = text.trim();
    match (text, controls) {
        (_, Controls::Mouse) => None,
        (WARP, _) => Some("[Tip] Leave through the glowing blue portal."),
        (MOVE, Controls::Touch | Controls::Upright) => Some("[Tip] Tap the ground to walk there, or use the stick."),
        (MOVE, Controls::Pad) => Some("[Tip] Walk with the left stick."),
        (ROTATE, Controls::Touch | Controls::Upright) => Some("[Tip] Drag across the ground to turn the camera. Pinch to zoom."),
        (ROTATE, Controls::Pad) => Some("[Tip] Turn the camera with the right stick."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cabins_mouse_tips_follow_the_players_controls() {
        assert_eq!(rephrase(MOVE, Controls::Touch), Some("[Tip] Tap the ground to walk there, or use the stick."));
        assert_eq!(rephrase(MOVE, Controls::Pad), Some("[Tip] Walk with the left stick."));
        assert_eq!(rephrase(ROTATE, Controls::Touch).map(|t| t.contains("mouse")), Some(false));
        assert_eq!(rephrase(ROTATE, Controls::Pad), Some("[Tip] Turn the camera with the right stick."));
        // the desktop keeps the server's words; other lines pass through
        assert_eq!(rephrase(MOVE, Controls::Mouse), None);
        assert_eq!(rephrase("[Tip] Leave this area to continue.", Controls::Touch), None);
        assert_eq!(rephrase(&format!("{ROTATE} "), Controls::Pad), Some("[Tip] Turn the camera with the right stick."));
    }

    /// The lines are rAthena's (npc/re/jobs/novice/academy.txt): a change there must show here
    #[test]
    fn the_lines_are_academys() {
        let academy = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../server/npc/re/jobs/novice/academy.txt");
        let Ok(bytes) = std::fs::read(academy) else { return }; // not beside a PlayRO checkout
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains(MOVE) && text.contains(ROTATE));
    }
}

/// fe (Q3): the academy's NPC lines that tell a PC player which key or click (rAthena npc/re/jobs/novice/academy.txt,
/// Izlude's Criatura Academy and its trainers), each as the server sends it, then for touch, then for a controller.
/// Exact lines only: a phrase cut out of its sentence read badly. Colour codes are kept where the line had them
const DIALOG: &[(&str, &str, &str)] = &[
    (
        "In order to talk with me.. click my body..",
        "In order to talk with me.. tap me, or Talk..",
        "In order to talk with me.. come close and press A..",
    ),
    (
        "^4d4dffYou can equip gear or use items by simply double clicking them.",
        "^4d4dffYou can equip gear or use items by tapping them in Items.",
        "^4d4dffYou can equip gear or use items by pressing A on them in Items.",
    ),
    (
        "Either double click or drag & drop to equip or unequip them.^000000",
        "Tap them to equip or unequip them.^000000",
        "Press A on them to equip or unequip them.^000000",
    ),
    (
        "^4d4dffQuestinfo Shortcut is Alt + U^000000",
        "^4d4dffYour quests are under Quest: tap your portrait^000000",
        "^4d4dffPress Menu, then Quests, to see your quests^000000",
    ),
    (
        "Quest window can be opened by pressing the ^4d4dffAlt + u^000000 key.",
        "Tap your portrait, then ^4d4dffQuest^000000, to see your quests.",
        "Press ^4d4dffMenu^000000 and pick Quests to see your quests.",
    ),
    (
        "Quest window can be opened by pressing ^4d4dffAlt + u^000000 keys together.",
        "Tap your portrait, then ^4d4dffQuest^000000, to see your quests.",
        "Press ^4d4dffMenu^000000 and pick Quests to see your quests.",
    ),
    (
        "You can check received quests by pressing ^ff0000Alt + U^000000.",
        "You can check received quests under ^ff0000Quest^000000 (tap your portrait).",
        "You can check received quests in the ^ff0000menu's Quests^000000.",
    ),
    (
        "If you are confused, Please check the quest status by pressing ^3131FF<Alt+U>^000000 anytime.",
        "If you are confused, check the quest under ^3131FFQuest^000000 (tap your portrait) anytime.",
        "If you are confused, check the quest in the ^3131FFmenu's Quests^000000 anytime.",
    ),
    (
        "If you are confused, Please check the quest status by clicking ^3131FF<Alt+U>^000000 anytime.",
        "If you are confused, check the quest under ^3131FFQuest^000000 (tap your portrait) anytime.",
        "If you are confused, check the quest in the ^3131FFmenu's Quests^000000 anytime.",
    ),
    (
        "You can open the Item window by clicking on the 'item' icon on top left portion of the screen.",
        "You can open your items by tapping your portrait, then Items.",
        "Press Menu, then Items, to see your items.",
    ),
    (
        "Either ^4d4dffdouble click on the item^000000 you intend to use",
        "Either ^4d4dfftap the item^000000 you intend to use",
        "Either ^4d4dffpress A on the item^000000 you intend to use",
    ),
    (
        "^4d4dffItems can be used or equipped with simply double-clicking.",
        "^4d4dffItems can be used or equipped with a tap.",
        "^4d4dffItems can be used or equipped with A.",
    ),
    (
        "Item window can be opened with shortcut key Alt+E",
        "Your items open from your portrait: tap it, then Items",
        "Press Menu, then Items, to see your items",
    ),
    (
        "^4d4dffEquipped Items can be seen by pressing Alt + Q.",
        "^4d4dffWhat you wear is in the menu's Gear tab.",
        "^4d4dffWhat you wear is in the menu's Gear tab.",
    ),
    (
        "^4d4dff Equipped items can be checked with Alt+ Q",
        "^4d4dff What you wear is in the menu's Gear tab",
        "^4d4dff What you wear is in the menu's Gear tab",
    ),
    (
        "For detailed info on individual items^4d4dff, right-click ^000000on the item.",
        "For detailed info on an item^4d4dff, tap it ^000000in Items.",
        "For detailed info on an item^4d4dff, pick it ^000000in Items.",
    ),
    (
        "For detailed info on individual items^4d4dff, right click ^000000on that item.",
        "For detailed info on an item^4d4dff, tap it ^000000in Items.",
        "For detailed info on an item^4d4dff, pick it ^000000in Items.",
    ),
    (
        "^4d4dffRight-clicking on the item icon^4d4dff brings up detailed info on the item.",
        "^4d4dffTapping the item^4d4dff brings up detailed info on it.",
        "^4d4dffPicking the item^4d4dff brings up detailed info on it.",
    ),
    (
        "Right clicking on the item icon ^4d4dffbrings up the detailed info on the item",
        "Tapping the item ^4d4dffbrings up the detailed info on it",
        "Picking the item ^4d4dffbrings up the detailed info on it",
    ),
    (
        "Right clicking on the item icon ^4d4dffon the basic item window at the upper left corner brings up the detailed info on the item",
        "Tapping the item ^4d4dffin Items brings up the detailed info on it",
        "Picking the item ^4d4dffin Items brings up the detailed info on it",
    ),
    (
        "Items can also be dragged onto the location where you wish to equip it.",
        "A tap on a piece of gear puts it on where it goes.",
        "A on a piece of gear puts it on where it goes.",
    ),
    (
        "You can either double click ^4d4dffthe items to be equipped^000000 or drag it to the equipment window.",
        "You can tap ^4d4dffthe items to be equipped^000000 in Items.",
        "You can press A on ^4d4dffthe items to be equipped^000000 in Items.",
    ),
    (
        "or drag it onto^4d4dff the equipment window and use it^000000",
        "or tap it^4d4dff in Items to put it on^000000",
        "or press A on it^4d4dff in Items to put it on^000000",
    ),
    (
        "^4d4dff The registered items and equipment at^4d4dff the slots can be immediately used or armed by pressing the reponding F1 - F9 keys.",
        "^4d4dff The items and skills on^4d4dff your hotbar's slots, round the Attack button, are used with a tap.",
        "^4d4dff The items and skills on^4d4dff your hotbar are used with its buttons.",
    ),
    (
        "It is a simple use.. ^4d4dffEach slot responds to individual keys from F1 to F9^000000.",
        "It is a simple use.. ^4d4dffTap a slot round the Attack button^000000.",
        "It is a simple use.. ^4d4dffEach slot is a button on your hotbar^000000.",
    ),
    (
        "You can register needed items or skills at ^4d4dffshortcut slots by dragging the icons.",
        "You can put needed items or skills on ^4d4dffyour hotbar: hold an empty slot to pick one.",
        "You can put needed items or skills on ^4d4dffyour hotbar: hold a slot's button to pick one.",
    ),
    (
        "By setting the ^4d4dffshortcut keys as you want, you can use the responding shortcut key.",
        "By setting ^4d4dffyour hotbar as you want, a tap uses what is on it.",
        "By setting ^4d4dffyour hotbar as you want, its buttons use what is on it.",
    ),
    (
        "Dragging the right hand corner at the shortcut window, you can open up more skill shortcut pages.",
        "The small page button by your hotbar shows more slots.",
        "Your hotbar has more sets: switch them with its set button.",
    ),
    (
        "Now open the skill window and register [First Aid] as shortcut key, then use it.",
        "Now open Skills and put [First Aid] on your hotbar (Use, or hold an empty slot), then use it.",
        "Now open Skills and put [First Aid] on your hotbar, then use it.",
    ),
    (
        "To use skills, click the skill icon on the skill window. Then drag and register it on the ^0000cdshortcut window^000000 to use conveniently.",
        "To use skills, tap Use on the skill in Skills, or put it on ^0000cdyour hotbar^000000 to use conveniently.",
        "To use skills, pick Use on the skill in Skills, or put it on ^0000cdyour hotbar^000000 to use conveniently.",
    ),
    (
        "When you scoll the mouse on the skill icon, there pops up the details about the skill. Please read it.",
        "Tap a skill in Skills and its details show. Please read them.",
        "Pick a skill in Skills and its details show. Please read them.",
    ),
    (
        "If you want to know more anout skill, then open the skill window by pressing the key ^0000cdALT+S^000000",
        "If you want to know more about skills, open ^0000cdSkills^000000 (tap your portrait)",
        "If you want to know more about skills, open the menu's ^0000cdSkills^000000 tab",
    ),
    (
        "Press ^4d4dffALT + S^000000 to open your Skill window to see your skills.",
        "Open ^4d4dffSkills^000000 (tap your portrait) to see your skills.",
        "Open the menu's ^4d4dffSkills^000000 tab to see your skills.",
    ),
    (
        "Open up your skill window by pressing <Alt+S> and find the skills in the Misc TAB.",
        "Open Skills (tap your portrait) and find the skills there.",
        "Open the menu's Skills tab and find the skills there.",
    ),
    (
        "^ff0000To open the skill window use the short cut Alt + S. The skill will be located in the ETC tab.^000000",
        "^ff0000Skills opens from your portrait; the skill is there.^000000",
        "^ff0000Skills is a tab of the menu; the skill is there.^000000",
    ),
    (
        "^ff0000Equip (double click or drag to equipment window)^000000 and open the ^ff0000skill window(Alt+S)^000000 to see the skills in manual.",
        "^ff0000Equip it (tap it in Items)^000000 and open ^ff0000Skills^000000 to see the manual's skills.",
        "^ff0000Equip it (A on it in Items)^000000 and open ^ff0000Skills^000000 to see the manual's skills.",
    ),
    (
        "^ff0000You can then drag the skill to your hot bar for easy use!.^000000",
        "^ff0000You can then put the skill on your hotbar for easy use!^000000",
        "^ff0000You can then put the skill on your hotbar for easy use!^000000",
    ),
    (
        "Now. I will give you a Merchant's manual. Equipped with it. Press Alt + S key and look at the skill window.",
        "Now. I will give you a Merchant's manual. Equip it, then look in Skills.",
        "Now. I will give you a Merchant's manual. Equip it, then look in the menu's Skills tab.",
    ),
    (
        "Clicking the [MISC] tab on the skill window, you can see the Merchant manual skills.",
        "In Skills you can see the Merchant manual's skills.",
        "In the menu's Skills tab you can see the Merchant manual's skills.",
    ),
    (
        "Load the thief guide receved by Mayssel and open the skill window by pressing Alt+S key,",
        "Equip the thief guide Mayssel gave you and open Skills,",
        "Equip the thief guide Mayssel gave you and open the menu's Skills tab,",
    ),
    (
        "Register Envenom regisstered on the ETC compartment, by pressing shortcut key^000000",
        "Put Envenom on your hotbar and use it from there^000000",
        "Put Envenom on your hotbar and use it from there^000000",
    ),
    (
        "The <^ff0000Play Dead^000000> skill is in your skill list which you can open by pressing <Alt + S>, Please do not forget to use it, it will save you when you are in a danger.",
        "The <^ff0000Play Dead^000000> skill is in your Skills. Please do not forget to use it, it will save you when you are in a danger.",
        "The <^ff0000Play Dead^000000> skill is in your Skills. Please do not forget to use it, it will save you when you are in a danger.",
    ),
    (
        "The status window can be opened and closed with the shortcut Alt + A^000000.",
        "Your stats are under Character (tap your portrait)^000000.",
        "Your stats are in the menu's Character tab^000000.",
    ),
    (
        "If you want to know more about the role of other stats, ^0000cdopen the status window by pressing ALT+Q.^000000",
        "If you want to know more about the role of other stats, ^0000cdopen Character and pick a stat.^000000",
        "If you want to know more about the role of other stats, ^0000cdopen the menu's Character tab.^000000",
    ),
    (
        "The item window can be opened by pressing Alt + E or using the menu button.^000000",
        "Your items open from your portrait: tap it, then Items.^000000",
        "Press Menu, then Items, to see your items.^000000",
    ),
    (
        "Open inventory with ^3131FFAlt+E^000000 key, if you find unnecessaty items, sell them to ^3131FFmerchant^000000 or put into ^3131FFwarehouse^000000 by using kafra service~.",
        "Open ^3131FFItems^000000; if you find unnecessary items, sell them to a ^3131FFmerchant^000000 or put them in ^3131FFstorage^000000 with the Kafra service~.",
        "Open the menu's ^3131FFItems^000000; if you find unnecessary items, sell them to a ^3131FFmerchant^000000 or put them in ^3131FFstorage^000000 with the Kafra service~.",
    ),
    (
        "Ta use the guide, first ya need to equip it. ^ff0000To open the equipment window the Shortcut key is Alt + E.^000000",
        "Ta use the guide, first ya need to equip it. ^ff0000Tap it in Items to put it on.^000000",
        "Ta use the guide, first ya need to equip it. ^ff0000Press A on it in Items to put it on.^000000",
    ),
    (
        "Sometimes I forget ta do that too! ^ff0000Drag the item from your inventory to the appropriate slot in the equipment window. Alternatively you can double click the item in inventory.^000000",
        "Sometimes I forget ta do that too! ^ff0000Tap the item in Items and it goes where it belongs.^000000",
        "Sometimes I forget ta do that too! ^ff0000Press A on the item in Items and it goes where it belongs.^000000",
    ),
    (
        "You have received ^A2563E<Assignment A>^000000 details. Please press ALT + U to check them.",
        "You have received ^A2563E<Assignment A>^000000 details. Check them under Quest (tap your portrait).",
        "You have received ^A2563E<Assignment A>^000000 details. Check them in the menu's Quests.",
    ),
    (
        "You have received ^A2563E<Assignment B>^000000 details. Please press ALT + U to check them.",
        "You have received ^A2563E<Assignment B>^000000 details. Check them under Quest (tap your portrait).",
        "You have received ^A2563E<Assignment B>^000000 details. Check them in the menu's Quests.",
    ),
    (
        "You have received ^A2563E<Assignment C>^000000 details. Please press ALT + U to check them.",
        "You have received ^A2563E<Assignment C>^000000 details. Check them under Quest (tap your portrait).",
        "You have received ^A2563E<Assignment C>^000000 details. Check them in the menu's Quests.",
    ),
    (
        "You have received ^A2563E<Assignment D>^000000 details. Please press ALT + U to check them.",
        "You have received ^A2563E<Assignment D>^000000 details. Check them under Quest (tap your portrait).",
        "You have received ^A2563E<Assignment D>^000000 details. Check them in the menu's Quests.",
    ),
    (
        "Press ^4d4dff[Ctrl] and [ ~ ] on your keyboard and you can see the world map^000000.",
        "The world map is ^4d4dffMap^000000 on the menu's first page.",
        "The world map is ^4d4dffMap^000000 on the menu's first page.",
    ),
    (
        "Left-Click your mouse on the name of the trainer you are looking for and I will give guide you to them.",
        "Tap the name of the trainer you are looking for and I will guide you to them.",
        "Pick the name of the trainer you are looking for and I will guide you to them.",
    ),
    (
        "If you click on the ^B9062F[area name]^000000, I can ^B9062Fnavigate^000000 a path for you to follow.",
        "If you tap the ^B9062F[area name]^000000, I can ^B9062Fnavigate^000000 a path for you to follow.",
        "If you pick the ^B9062F[area name]^000000, I can ^B9062Fnavigate^000000 a path for you to follow.",
    ),
    (
        "By clicking on the introduced ^B9062F[base camp name]^000000, I will offer you guidance so follow the ^B9062FRed Arrows^000000.",
        "Tap the ^B9062F[base camp name]^000000 and I will offer you guidance, so follow the ^B9062FRed Arrows^000000.",
        "Pick the ^B9062F[base camp name]^000000 and I will offer you guidance, so follow the ^B9062FRed Arrows^000000.",
    ),
    (
        "^3131FFdouble click^000000 the taming item in your inventory and select which monster to tame.",
        "^3131FFtap^000000 the taming item in Items and select which monster to tame.",
        "^3131FFpress A on^000000 the taming item in Items and select which monster to tame.",
    ),
    (
        "^3131FFRight-click^000000 on your pet and select ^3131ffCheck the Pet Status^000000 to check on its status. Or you can press ^3131FF<Alt+J>^000000.",
        "Your pet's status is under ^3131ffCompanions^000000 in the menu.",
        "Your pet's status is under ^3131ffCompanions^000000 in the menu.",
    ),
    (
        "^3131FFDouble click the unripe apple^000000 that I gave you and ^3131FFselect^000000 a ^3131FFLittle Poring^000000 that you fancy.",
        "^3131FFTap the unripe apple^000000 that I gave you in Items and ^3131FFselect^000000 a ^3131FFLittle Poring^000000 that you fancy.",
        "^3131FFPress A on the unripe apple^000000 that I gave you in Items and ^3131FFselect^000000 a ^3131FFLittle Poring^000000 that you fancy.",
    ),
    (
        "^3131FFDouble click the unripe apple^000000 that I gave you and ^3131FFselect^000000 your preferred ^3131FFLittle Poring^000000.",
        "^3131FFTap the unripe apple^000000 that I gave you in Items and ^3131FFselect^000000 your preferred ^3131FFLittle Poring^000000.",
        "^3131FFPress A on the unripe apple^000000 that I gave you in Items and ^3131FFselect^000000 your preferred ^3131FFLittle Poring^000000.",
    ),
    (
        "Press ^3131FFClick^000000 in the center of the pop-up slot machine to tame the monster..",
        "^3131FFTap^000000 the center of the pop-up slot machine to tame the monster..",
        "^3131FFPress A^000000 on the pop-up slot machine to tame the monster..",
    ),
    (
        "The all you have to do is ^3131FFclick ^0000 the middle of the slot machine.",
        "Then all you have to do is ^3131FFtap ^000000the middle of the slot machine.",
        "Then all you have to do is ^3131FFpress A ^000000on the slot machine.",
    ),
    (
        "TThe click the centre of the slot machine.",
        "Then tap the centre of the slot machine.",
        "Then press A on the slot machine.",
    ),
    (
        "Read the combination kit by ^4d4dffright-clicking^000000, and ^4d4dffclick the book shaped icon^000000 which will open up the explanation window.",
        "Read the combination kit by ^4d4dfftapping it in Items^000000; its sheet explains it.",
        "Read the combination kit by ^4d4dffpicking it in Items^000000; its sheet explains it.",
    ),
    (
        "The icon on the right side called Cash Shop, if you click on it, whether you're in a town, dungeon, or field, you can still buy items anywhere you want.",
        "The Cash Shop lets you buy items anywhere, whether you're in a town, dungeon, or field.",
        "The Cash Shop lets you buy items anywhere, whether you're in a town, dungeon, or field.",
    ),
];

/// An NPC's line for `controls`, when it is one of the academy's PC lines (or, for every player, one of the
/// tutorial's typos, [`TYPOS`]); None to show it as the server sent it
pub fn rephrase_dialog(line: &str, controls: Controls) -> Option<String> {
    if let Some((_, fixed)) = TYPOS.iter().find(|(typo, _)| squeezed(typo) == squeezed(line)) {
        return Some((*fixed).to_string());
    }
    if controls == Controls::Mouse {
        return None;
    }
    // spaces as words apart: academy.txt has a few doubled ones ("icon^4d4dff  brings")
    let line = squeezed(line);
    DIALOG.iter().find(|(pc, ..)| squeezed(pc) == line).map(|(_, touch, pad)| match controls {
        Controls::Pad => (*pad).to_string(),
        Controls::Upright => upright(touch),
        _ => (*touch).to_string(),
    })
}

/// fx3 (rv3 F11): the tutorial's typos and odd lines (academy.txt), fixed for every player
const TYPOS: &[(&str, &str)] = &[
    ("[Captain Carlock]", "[Captain Carocc]"),
    ("Speaking of Porings, you have to equip your gears.", "Speaking of Porings, you have to equip your gear."),
    ("^4d4dffSkill distribution^000000 should be done.", "^4d4dffSpend your stat points^000000."),
];

/// fx3 (rv3 F4): kRO's "!- Information -!" (or "! - Information -!") line that opens a page of system notes the NPC
/// does not speak: the dialog's name plate says "Tip" instead and the line goes
pub fn is_info_header(line: &str) -> bool {
    let plain: String = strip_codes(line).chars().filter(|c| !c.is_whitespace()).collect();
    plain.eq_ignore_ascii_case("!-Information-!")
}

/// A line without kRO's ^rrggbb colour codes
fn strip_codes(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^' {
            let code: String = chars.clone().take(6).collect();
            if code.len() == 6 && code.chars().all(|h| h.is_ascii_hexdigit()) {
                for _ in 0..6 {
                    chars.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// fx3 (rv3 F5): a touch line said for the upright layout, where the deck's buttons are under the game and there is
/// no portrait: the most specific phrases first
fn upright(touch: &str) -> String {
    const SAID: &[(&str, &str)] = &[
        ("Your items open from your portrait: tap it, then Items", "Tap Items below to see your items"),
        ("You can open your items by tapping your portrait, then Items.", "You can open your items with Items, below."),
        ("Tap your portrait, then ^4d4dffQuest^000000, to see your quests.", "Tap ^4d4dffQuests^000000 below to see your quests."),
        ("Your quests are under Quest: tap your portrait", "Your quests are under Quests, below"),
        ("Your stats are under Character (tap your portrait)", "Your stats are under Character (Menu, below)"),
        ("Skills opens from your portrait; the skill is there.", "Skills is below; the skill is there."),
        ("the menu's Gear tab", "Gear, below"),
        ("Map^000000 on the menu's first page", "Map^000000, below"),
        ("Quest^000000 (tap your portrait)", "Quests^000000 (below)"),
        ("Quest (tap your portrait)", "Quests (below)"),
        ("(tap your portrait)", "(below)"),
    ];
    let mut text = touch.to_string();
    for (from, to) in SAID {
        text = text.replace(from, to);
    }
    text
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod dialog_tests {
    use super::*;

    #[test]
    fn the_academys_pc_lines_are_said_for_touch_and_the_controller() {
        let line = "Quest window can be opened by pressing the ^4d4dffAlt + u^000000 key.";
        assert!(rephrase_dialog(line, Controls::Touch).unwrap().contains("Quest"));
        assert!(rephrase_dialog(line, Controls::Pad).unwrap().contains("Menu"));
        assert_eq!(rephrase_dialog(line, Controls::Mouse), None);
        assert_eq!(rephrase_dialog("Go and get ^4d4dff1 Red Herb^000000.", Controls::Touch), None);
        // academy.txt's doubled spaces
        assert!(rephrase_dialog("^4d4dffRight-clicking on the item icon^4d4dff  brings up detailed info on the item.", Controls::Touch).is_some());
        for (pc, touch, pad) in DIALOG {
            for said in [touch, pad] {
                let low = said.to_lowercase();
                assert!(!low.contains("alt") && !low.contains("click") && !low.contains("f1") && !low.contains("drag"), "{pc} -> {said}");
            }
        }
    }

    /// fx3 (rv3 F5): upright there is no portrait; a controller has no "Menu button" sentence
    #[test]
    fn upright_lines_point_at_the_deck_and_pad_lines_at_menu() {
        for (pc, touch, pad) in DIALOG {
            let up = rephrase_dialog(pc, Controls::Upright).unwrap();
            assert!(!up.contains("portrait"), "{pc} -> {up}");
            assert_eq!(up == *touch, !touch.contains("portrait") && !touch.contains("Gear tab") && !touch.contains("menu's first page"), "{pc} -> {up}");
            assert!(!pad.contains("Menu button") && !pad.contains("Equipment"), "{pad}");
        }
        assert_eq!(rephrase_dialog("Item window can be opened with shortcut key Alt+E", Controls::Upright).as_deref(), Some("Tap Items below to see your items"));
        assert_eq!(rephrase("[Tip] Drag across the ground", Controls::Upright), None);
        assert_eq!(rephrase(MOVE, Controls::Upright), rephrase(MOVE, Controls::Touch));
        assert_eq!(rephrase(WARP, Controls::Pad), Some("[Tip] Leave through the glowing blue portal."));
    }

    /// fx3 (rv3 F4, F11): the information header and the tutorial's typos
    #[test]
    fn the_information_header_and_typos() {
        assert!(is_info_header("!- Information -!"));
        assert!(is_info_header("! - Information -!"));
        assert!(is_info_header("^4d4dff!- Information -!^000000"));
        assert!(!is_info_header("Information about the ship"));
        assert_eq!(rephrase_dialog("[Captain Carlock]", Controls::Mouse).as_deref(), Some("[Captain Carocc]"));
        assert_eq!(rephrase_dialog("^4d4dffSkill distribution^000000 should be done.", Controls::Touch).as_deref(), Some("^4d4dffSpend your stat points^000000."));
        assert_eq!(rephrase_dialog("[Captain Carocc]", Controls::Touch), None);
    }

    /// Every PC line is one the academy sends (a change there must show here)
    #[test]
    fn the_lines_are_academys() {
        let academy = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../server/npc/re/jobs/novice/academy.txt");
        let Ok(bytes) = std::fs::read(academy) else { return };
        let text = String::from_utf8_lossy(&bytes);
        let text = squeezed(&text);
        for (pc, ..) in DIALOG {
            assert!(text.contains(&squeezed(pc)), "not in academy.txt: {pc}");
        }
    }
}

/// fx3 (rv3 F3): a page's "[Wounded]" plate for the NPC "Wounded Swordsman#intro_npc02": the script's bracket name
/// shortened the NPC's own; the plate says the whole name ("[Wounded Swordsman]"). None when it is not a shortening
pub fn fuller_speaker(line: &str, npc_name: &str) -> Option<String> {
    let short = line.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    let full = npc_name.split('#').next().unwrap_or("").trim();
    if short.is_empty() || full.len() <= short.len() || !full.starts_with(short) {
        return None;
    }
    full[short.len()..].starts_with(' ').then(|| format!("[{full}]"))
}

#[cfg(test)]
mod speaker_tests {
    use super::*;

    #[test]
    fn a_shortened_plate_says_the_npcs_whole_name() {
        assert_eq!(fuller_speaker("[Wounded]", "Wounded Swordsman#intro_npc02_iz_int").as_deref(), Some("[Wounded Swordsman]"));
        assert_eq!(fuller_speaker("[Wounded Swordsman]", "Wounded Swordsman#x"), None);
        assert_eq!(fuller_speaker("[Wound]", "Wounded Swordsman"), None, "a word cut short is not a shortening");
        assert_eq!(fuller_speaker("[Sailor]", "Captain Carocc"), None);
        assert_eq!(fuller_speaker("Hello", "Wounded Swordsman"), None);
    }
}
