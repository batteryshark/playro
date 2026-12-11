//! fx3 (rv3 T12): kRO's skill descriptions speak to a PC player ("Right click on a player to initiate", "Alt+(0~9)
//! and Ctrl+(1,-,=.) Alt+L will open Emoticon Window", "Press the Insert key or type /sit"). On a handheld the
//! common ones are said in the player's controls (a phrase table, as tutorial_tips does for the academy), and
//! whatever else names a key or a mouse button is cut from that point to the sentence's end.

use crate::tutorial_tips::Controls;

/// A PC phrase, then for touch, then for a controller ("" drops it)
const PHRASES: &[(&str, &str, &str)] = &[
    ("Press the Insert key or type /sit.", "Sit from the quick menu (hold Chat).", "Sit from the quick menu (hold View)."),
    ("Press the Insert key or type /sit", "Sit from the quick menu (hold Chat)", "Sit from the quick menu (hold View)"),
    ("Right click on a player to initiate.", "", ""),
    ("Right click on a player to initiate", "", ""),
    ("Alt+L will open Emoticon Window.", "Emotes are in the quick menu.", "Emotes are in the quick menu."),
];

/// What marks a PC control in a sentence (lower case)
const KEY_WORDS: &[&str] = &[
    "alt+", "alt +", "ctrl+", "ctrl +", "shift+", "shift +", "insert key", "right click", "right-click", "left click",
    "left-click", "double click", "double-click", "mouse", "keyboard", "hotkey", "shortcut key",
];

/// Words left dangling before a cut ("Press the", "and", "by pressing")
const DANGLING: &[&str] = &["press the", "press", "by pressing", "pressing", "by", "and", "or", "with", "using", "use", "the", "to"];

/// A skill description's line in the player's controls: unchanged with a mouse
pub fn for_controls(line: &str, controls: Controls) -> String {
    if controls == Controls::Mouse {
        return line.to_string();
    }
    let mut text = line.to_string();
    for (pc, touch, pad) in PHRASES {
        if text.contains(pc) {
            text = text.replace(pc, if controls == Controls::Pad { pad } else { touch });
        }
    }
    let kept: Vec<String> = sentences(&text).into_iter().filter_map(cut_keys).collect();
    kept.join(" ").trim().to_string()
}

/// The text in sentences: a split after ". ", "! " or "? " (a "=.)" inside brackets stays)
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?') && chars.get(i + 1).is_some_and(|n| *n == ' ') {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// A sentence up to its first PC control, without the words that led to it; None when nothing is left
fn cut_keys(sentence: String) -> Option<String> {
    let low = sentence.to_lowercase();
    let Some(at) = KEY_WORDS.iter().filter_map(|k| low.find(k)).min() else {
        return Some(sentence);
    };
    let mut head = sentence[..at].trim_end().to_string();
    loop {
        let low = head.to_lowercase();
        let Some(w) = DANGLING.iter().find(|w| low == **w || low.ends_with(&format!(" {w}"))) else { break };
        head.truncate(head.len() - w.len());
        head = head.trim_end().trim_end_matches(',').trim_end().to_string();
    }
    // a label alone ("[Lv 2]:") says nothing
    let bare = head.trim_end_matches(':').trim();
    if bare.is_empty() || (bare.starts_with('[') && bare.ends_with(']')) {
        return None;
    }
    let ends = head.ends_with(['.', '!', '?', ':']);
    Some(if ends { head } else { format!("{head}.") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_basic_skills_pc_text_is_said_in_the_players_controls() {
        let lv1 = "[Lv 1]: Enables Trading You can trade Item and Zeny with other Player. Right click on a player to initiate.";
        assert_eq!(for_controls(lv1, Controls::Touch), "[Lv 1]: Enables Trading You can trade Item and Zeny with other Player.");
        let lv2 = "[Lv 2]: Enables Emotions Alt+(0~9) and Ctrl+(1,-,=.) Alt+L will open Emoticon Window.";
        assert_eq!(for_controls(lv2, Controls::Touch), "[Lv 2]: Enables Emotions.");
        let lv3 = "[Lv 3]: Enables Sitting Doubles HP and SP regen speed. Press the Insert key or type /sit.";
        assert_eq!(for_controls(lv3, Controls::Pad), "[Lv 3]: Enables Sitting Doubles HP and SP regen speed. Sit from the quick menu (hold View).");
        let lv4 = "[Lv 4]: Enables Chat Room Creation Alt+C to open a chat room window.";
        assert_eq!(for_controls(lv4, Controls::Touch), "[Lv 4]: Enables Chat Room Creation.");
        // the desktop keeps kRO's words; text without keys is as it was
        assert_eq!(for_controls(lv2, Controls::Mouse), lv2);
        assert_eq!(for_controls("Hits a single target.", Controls::Touch), "Hits a single target.");
        assert_eq!(for_controls("Alt+L will open Emoticon Window.", Controls::Touch), "Emotes are in the quick menu.");
        for line in [lv1, lv2, lv3, lv4] {
            let said = for_controls(line, Controls::Touch).to_lowercase();
            assert!(!said.contains("alt") && !said.contains("click") && !said.contains("insert"), "{said}");
        }
    }
}
