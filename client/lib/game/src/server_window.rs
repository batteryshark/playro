//! nl: a window the server opens that this client does not have (Laphine synthesis and upgrade, item reform, the
//! enchant and grade enchant windows). rAthena counts each as busy until the client closes it: no NPC answers, no
//! item is used, and only a map change clears it (playtest, d57k: the "World Cup Hat of Honor Combination Scroll", a
//! Laphine synthesis box, then no NPC until a portal). The client closes such a window as soon as it opens
//! (lib/network/src/server_window.rs) and says so with [`explain`].

/// A window of the server's the client has none of
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServerWindow {
    /// ZC_RANDOM_COMBINE_ITEM_UI_OPEN: a "... SynthesisBox" / "... Combination Scroll" (`laphine_synthesis`)
    LaphineSynthesis,
    /// ZC_RANDOM_UPGRADE_ITEM_UI_OPEN: an upgrade box (`laphine_upgrade`)
    LaphineUpgrade,
    /// ZC_OPEN_REFORM_UI (`item_reform`)
    ItemReform,
    /// ZC_UI_OPEN_V3 type 10 (`item_enchant`)
    Enchant,
    /// ZC_UI_OPEN type 8 (`enchantgradeui`)
    GradeEnchant,
}

impl ServerWindow {
    pub const ALL: [ServerWindow; 5] = [
        ServerWindow::LaphineSynthesis,
        ServerWindow::LaphineUpgrade,
        ServerWindow::ItemReform,
        ServerWindow::Enchant,
        ServerWindow::GradeEnchant,
    ];

    /// The window's name as a player would know it
    pub fn label(self) -> &'static str {
        match self {
            ServerWindow::LaphineSynthesis => "Synthesis",
            ServerWindow::LaphineUpgrade => "Upgrade",
            ServerWindow::ItemReform => "Item Reform",
            ServerWindow::Enchant => "Enchant",
            ServerWindow::GradeEnchant => "Grade Enchant",
        }
    }

    /// Whether the window opens from an item of the bag (its data is that item's id)
    pub fn from_item(self) -> bool {
        matches!(
            self,
            ServerWindow::LaphineSynthesis | ServerWindow::LaphineUpgrade | ServerWindow::ItemReform
        )
    }
}

/// What the client says when it closed such a window: a toast (title, detail) and a chat line
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    pub title: String,
    pub detail: String,
    pub chat: String,
}

/// The words for `window`, opened by `item` (its name, for a window an item opens)
pub fn explain(window: ServerWindow, item: Option<&str>) -> Explanation {
    let label = window.label();
    let kept = if window.from_item() { " The item was not used up." } else { "" };
    // the toast is one line: short words; the chat line names the item
    let title = format!("{label} window");
    let detail = if window.from_item() {
        "Not in PlayRO yet; closed, item kept".to_string()
    } else {
        "Not in PlayRO yet; closed".to_string()
    };
    let chat = match item {
        Some(name) if window.from_item() => format!(
            "{name} opens the {label} window, which PlayRO doesn't have yet. Closed it so NPCs and items keep working.{kept}"
        ),
        _ => format!(
            "The server opened the {label} window, which PlayRO doesn't have yet. Closed it so NPCs and items keep working."
        ),
    };
    Explanation { title, detail, chat }
}

/// rAthena's MSI_BUSY at our packet version (msgstringtable line 1924, "Any work in progress (NPC dialog,
/// manufacturing ...) quit and try again."): the answer to an NPC click (or an item) while the server thinks a window
/// or dialog is open
pub const MSG_BUSY: u16 = 1923;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_cup_scroll_is_named_and_kept() {
        let e = explain(ServerWindow::LaphineSynthesis, Some("World Cup Hat of Honor Combination Scroll"));
        assert_eq!(e.title, "Synthesis window");
        assert_eq!(e.detail, "Not in PlayRO yet; closed, item kept");
        assert!(e.chat.starts_with("World Cup Hat of Honor Combination Scroll opens the Synthesis window"));
        assert!(e.chat.contains("NPCs and items keep working"));
    }

    #[test]
    fn a_window_no_item_opened_is_named_by_itself() {
        let e = explain(ServerWindow::GradeEnchant, None);
        assert_eq!(e.title, "Grade Enchant window");
        assert_eq!(e.detail, "Not in PlayRO yet; closed");
        assert!(e.chat.starts_with("The server opened the Grade Enchant window"));
        // the enchant window's data is a lua index, not an item: no item name even if one was guessed
        let e = explain(ServerWindow::Enchant, Some("Something"));
        assert!(e.chat.starts_with("The server opened the Enchant window"));
    }

    #[test]
    fn every_window_has_a_label() {
        for w in ServerWindow::ALL {
            assert!(!w.label().is_empty());
        }
    }
}
