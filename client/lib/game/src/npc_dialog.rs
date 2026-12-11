use std::time::{Duration, Instant};

/// How long a Next goes unanswered before its button comes back: the server ignores a Next sent from too
/// far from the NPC (npc_checknear) and its script keeps waiting, so the player has to be able to send it
/// again once nearer.
const UNANSWERED_NEXT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcDialogState {
    Idle,
    DisplayingText,
    WaitingForMenu,
    WaitingForNumberInput,
    WaitingForStringInput,
    WaitingForDealType,
}

/// PlayRO mD: a long menu's tab: a row "#tab#Name" ("#tab*#Name" the open one) is drawn as a tab over the list,
/// not as a row; picking it answers that row (the script shows the menu again on that tab)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTab {
    pub label: String,
    pub open: bool,
    /// The answer that picks it (its row in the server's menu, from 1)
    pub reply: u8,
}

/// mD: the tabs out of a menu's rows: (tabs, the other rows, each row's answer)
pub fn split_menu_tabs(items: Vec<String>) -> (Vec<MenuTab>, Vec<String>, Vec<u8>) {
    let mut tabs = Vec::new();
    let mut rows = Vec::new();
    let mut replies = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        let reply = (i + 1).min(255) as u8;
        let tab = item
            .strip_prefix("#tab*#")
            .map(|l| (l, true))
            .or_else(|| item.strip_prefix("#tab#").map(|l| (l, false)));
        match tab {
            Some((label, open)) => tabs.push(MenuTab { label: label.trim().to_string(), open, reply }),
            None => {
                rows.push(item);
                replies.push(reply);
            }
        }
    }
    (tabs, rows, replies)
}

/// wg: a menu row "#back#Back to Dungeons" is the way up out of a submenu (the warper's dungeon floors): drawn as a
/// row, and B / Escape (and the touch sheet's Cancel) answer it instead of cancelling the dialog
pub const BACK_ROW: &str = "#back#";
/// wg: a menu row "#sel#Glast Heim" is the one picked as the menu opens (the group a Back came from)
pub const SELECTED_ROW: &str = "#sel#";

/// wg: the menu's rows with the "#back#" / "#sel#" marks taken off: (rows, the Back row, the row picked first)
pub fn split_menu_marks(items: Vec<String>) -> (Vec<String>, Option<usize>, Option<usize>) {
    let mut back = None;
    let mut sel = None;
    let rows = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let mut row = item.as_str();
            loop {
                if let Some(r) = row.strip_prefix(BACK_ROW) {
                    back.get_or_insert(i);
                    row = r;
                } else if let Some(r) = row.strip_prefix(SELECTED_ROW) {
                    sel.get_or_insert(i);
                    row = r;
                } else {
                    break;
                }
            }
            row.to_string()
        })
        .collect();
    (rows, back, sel)
}

/// fx3 (rv3 W7): a favourite's star on a menu row. The warper (when the client said `caps#page#star`) marks a place
/// row "#fav#Alberta" ("#fav*#" a favourite now) and follows it with a row "#star#": that row is not drawn, its
/// answer is the star's (the script toggles the favourite and shows the menu again). A client without stars shows
/// neither (the server sends them only on asking); "#sel#" may come first ("#sel##fav#...")
pub const FAV_ROW: &str = "#fav#";
pub const FAV_ON_ROW: &str = "#fav*#";
pub const STAR_ROW: &str = "#star#";

/// fx3: a row's star: whether it is on, and the answer that toggles it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuStar {
    pub on: bool,
    pub reply: u8,
}

/// fx3 (rv3 W7): the "#star#" rows taken out (their answers given to the row before as its star) and the "#fav#" /
/// "#fav*#" marks off the rows: (rows, answers, each row's star)
pub fn split_menu_stars(items: Vec<String>, replies: Vec<u8>) -> (Vec<String>, Vec<u8>, Vec<Option<MenuStar>>) {
    let mut rows: Vec<String> = Vec::new();
    let mut out_replies: Vec<u8> = Vec::new();
    let mut stars: Vec<Option<MenuStar>> = Vec::new();
    // the fav mark of each row kept, until its "#star#" row comes
    let mut marks: Vec<Option<bool>> = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        let reply = replies.get(i).copied().unwrap_or((i + 1).min(255) as u8);
        if item.starts_with(STAR_ROW) {
            if let (Some(star), Some(Some(on))) = (stars.last_mut(), marks.last()) {
                *star = Some(MenuStar { on: *on, reply });
            }
            continue;
        }
        let (sel, rest) = match item.strip_prefix(SELECTED_ROW) {
            Some(r) => (SELECTED_ROW, r),
            None => ("", item.as_str()),
        };
        let (mark, label) = if let Some(l) = rest.strip_prefix(FAV_ON_ROW) {
            (Some(true), l)
        } else if let Some(l) = rest.strip_prefix(FAV_ROW) {
            (Some(false), l)
        } else {
            (None, rest)
        };
        rows.push(format!("{sel}{label}"));
        out_replies.push(reply);
        stars.push(None);
        marks.push(mark);
    }
    (rows, out_replies, stars)
}

/// ux: a menu row that only leaves the dialog ("Cancel", "Exit", "I'll pass."), colour codes and punctuation aside
pub fn is_cancel_row(row: &str) -> bool {
    let mut text = String::new();
    let mut chars = row.chars().peekable();
    while let Some(c) = chars.next() {
        // kRO colour codes: ^RRGGBB
        if c == '^' {
            let code: String = chars.clone().take(6).collect();
            if code.len() == 6 && code.chars().all(|h| h.is_ascii_hexdigit()) {
                for _ in 0..6 {
                    chars.next();
                }
                continue;
            }
        }
        text.push(c);
    }
    let t = text.trim().trim_end_matches(['.', '!', '~']).trim().to_ascii_lowercase();
    matches!(
        t.as_str(),
        "cancel" | "exit" | "leave" | "quit" | "close" | "end" | "nothing" | "never mind" | "nevermind" | "no thanks"
            | "no, thanks" | "i'll pass" | "i'm leaving" | "i am leaving" | "leave it" | "nothing, thanks"
    )
}

#[derive(Debug)]
pub struct NpcDialogData {
    pub state: NpcDialogState,
    pub npc_id: u32,
    pub text: String,
    pub next_button: bool,
    pub close_button: bool,
    pub menu_items: Vec<String>,
    /// mD: the menu's tabs ("#tab#" rows, not in `menu_items`)
    pub menu_tabs: Vec<MenuTab>,
    /// mD: each of `menu_items`' answer (its row in the server's menu, tabs counted)
    menu_replies: Vec<u8>,
    /// wg: the menu's Back row ("#back#"), in `menu_items`
    pub menu_back: Option<usize>,
    /// fx3 (rv3 W7): each of `menu_items`' favourite star ("#fav#" + "#star#" rows), if it has one
    pub menu_stars: Vec<Option<MenuStar>>,
    /// ux: the answer of the script's own last "Cancel" / "Exit" row, taken out of `menu_items` (the dialog's
    /// Cancel button, B and Escape answer it)
    menu_cancel: Option<u8>,
    pub selected_menu_index: usize,
    pub menu_scroll_offset: usize,
    pub say_visible: bool,
    clear_text_on_next: bool,
    /// When the last Next went out, until the server answers it.
    next_sent_at: Option<Instant>,
    /// d57: B / Escape / ✕ on a page with only Next: the Next went out and the menu after it is cancelled (or the
    /// Close after it pressed) as soon as it comes, so the dialog goes; another page stops it (shown as usual)
    leaving: bool,
}

/// d57: what a dialog being left answers the server's next step with
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveReply {
    /// The menu that came: cancelled (255), as its Cancel does
    CancelMenu,
    /// The last page's Close
    Close,
}

impl Default for NpcDialogData {
    fn default() -> Self {
        Self::new()
    }
}

impl NpcDialogData {
    pub fn new() -> Self {
        Self {
            state: NpcDialogState::Idle,
            npc_id: 0,
            text: String::new(),
            next_button: false,
            close_button: false,
            menu_items: Vec::new(),
            menu_tabs: Vec::new(),
            menu_replies: Vec::new(),
            menu_back: None,
            menu_stars: Vec::new(),
            menu_cancel: None,
            selected_menu_index: 0,
            menu_scroll_offset: 0,
            say_visible: false,
            clear_text_on_next: false,
            next_sent_at: None,
            leaving: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.state != NpcDialogState::Idle
    }

    /// The answer for the menu's row `row` (tab rows taken out of the list counted)
    pub fn menu_choice(&self, row: usize) -> u8 {
        self.menu_replies.get(row).copied().unwrap_or((row + 1).min(255) as u8)
    }

    /// wg: the answer of the menu's Back row, when it has one (B / Escape go up a level instead of cancelling)
    pub fn back_choice(&self) -> Option<u8> {
        self.menu_back.map(|row| self.menu_choice(row))
    }

    /// ux: what the dialog's Cancel (B, Escape) answers: the script's own Cancel row when it had one, else 255
    pub fn cancel_choice(&self) -> u8 {
        self.menu_cancel.unwrap_or(255)
    }

    pub fn has_text(&self) -> bool {
        !self.text.is_empty()
    }

    /// A dialog packet from `npc_id` starts a new conversation when it is another NPC's, or comes after the
    /// server ended the last script (its Close showing): the last one's text, buttons and menu go (a map change
    /// closes the dialog itself: ui-component NpcDialog::close_on_map_change).
    fn begin(&mut self, npc_id: u32) {
        if self.state != NpcDialogState::Idle && (self.npc_id != npc_id || self.close_button) {
            self.close();
        }
    }

    pub fn open_text(&mut self, npc_id: u32, text: &str) {
        self.begin(npc_id);
        self.next_sent_at = None;
        if self.clear_text_on_next || self.state == NpcDialogState::Idle || self.npc_id != npc_id {
            self.text.clear();
            self.clear_text_on_next = false;
        }
        self.say_visible = true;
        self.npc_id = npc_id;
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(text);
        self.state = NpcDialogState::DisplayingText;
    }

    /// The script's `clear`: its text goes, the dialog stays open and the script carries on.
    pub fn clear_text(&mut self, npc_id: u32) {
        if self.npc_id == npc_id {
            self.text.clear();
        }
    }

    pub fn wait_for_next(&mut self, npc_id: u32) {
        self.begin(npc_id);
        self.next_sent_at = None;
        self.say_visible = true;
        self.npc_id = npc_id;
        if self.state == NpcDialogState::Idle {
            self.state = NpcDialogState::DisplayingText;
        }
        self.next_button = true;
    }

    pub fn wait_for_close(&mut self) {
        self.next_sent_at = None;
        if !self.say_visible {
            self.close();
            return;
        }
        self.close_button = true;
    }

    pub fn show_menu(&mut self, npc_id: u32, items: Vec<String>) {
        self.begin(npc_id);
        self.next_sent_at = None;
        self.npc_id = npc_id;
        let (tabs, items, replies) = split_menu_tabs(items);
        let (items, replies, mut stars) = split_menu_stars(items, replies);
        let (mut items, back, sel) = split_menu_marks(items);
        let mut replies = replies;
        // ux: the script's last row "Cancel" (or Exit, Leave...) is the dialog's Cancel button: not a row too
        self.menu_cancel = None;
        let last = items.len().wrapping_sub(1);
        if items.len() >= 2 && back != Some(last) && sel != Some(last) && is_cancel_row(&items[last]) {
            self.menu_cancel = Some(replies.get(last).copied().unwrap_or((last + 1).min(255) as u8));
            items.pop();
            replies.truncate(items.len());
            stars.truncate(items.len());
        }
        self.menu_stars = if stars.iter().any(Option::is_some) { stars } else { Vec::new() };
        self.menu_tabs = tabs;
        self.menu_replies = replies;
        // the row picked first: the marked one, else the first that is not Back
        self.selected_menu_index = match (sel, back) {
            (Some(s), _) => s,
            (None, Some(0)) if items.len() > 1 => 1,
            _ => 0,
        };
        self.menu_back = back;
        self.menu_items = items;
        // a marked row further down: the list opens scrolled to it (a row above it showing)
        self.menu_scroll_offset = if sel.is_some() { self.selected_menu_index.saturating_sub(1) } else { 0 };
        self.next_button = false;
        self.state = NpcDialogState::WaitingForMenu;
    }

    pub fn wait_for_number_input(&mut self, npc_id: u32) {
        self.begin(npc_id);
        self.npc_id = npc_id;
        self.state = NpcDialogState::WaitingForNumberInput;
    }

    pub fn wait_for_string_input(&mut self, npc_id: u32) {
        self.begin(npc_id);
        self.npc_id = npc_id;
        self.state = NpcDialogState::WaitingForStringInput;
    }

    pub fn show_deal_type(&mut self, npc_id: u32) {
        self.begin(npc_id);
        self.npc_id = npc_id;
        self.state = NpcDialogState::WaitingForDealType;
    }

    pub fn advance_next(&mut self) {
        self.advance_next_at(Instant::now());
    }

    fn advance_next_at(&mut self, now: Instant) {
        self.clear_text_on_next = true;
        self.next_button = false;
        self.close_button = false;
        self.state = NpcDialogState::DisplayingText;
        self.next_sent_at = Some(now);
    }

    /// Gives the Next button back when the server never answered the last one (see [`UNANSWERED_NEXT`]).
    pub fn restore_unanswered_next(&mut self, now: Instant) {
        let unanswered = self
            .next_sent_at
            .is_some_and(|sent| now.duration_since(sent) >= UNANSWERED_NEXT);
        if unanswered && self.state == NpcDialogState::DisplayingText {
            self.next_sent_at = None;
            self.next_button = true;
            self.clear_text_on_next = false;
        }
    }

    pub fn close_menu(&mut self) {
        if !self.say_visible {
            self.close();
            return;
        }
        self.menu_items.clear();
        self.menu_tabs.clear();
        self.menu_replies.clear();
        self.menu_back = None;
        self.menu_stars.clear();
        self.selected_menu_index = 0;
        self.menu_scroll_offset = 0;
        self.state = NpcDialogState::DisplayingText;
    }

    /// d57: the player leaves a page that has only Next (B, Escape, ✕): kRO has no way out there (the script waits
    /// for the Next), so the Next goes out (the caller sends it) and what comes next is answered by
    /// [`Self::leave_reply`]. False (nothing to send) on any other page
    pub fn leave(&mut self) -> bool {
        if self.state == NpcDialogState::Idle || !self.next_button || self.close_button {
            return false;
        }
        self.advance_next();
        self.leaving = true;
        true
    }

    /// d57: while leaving, hidden (nothing to show until the server's next step)
    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// d57: the server's step after a leave's Next: a menu is cancelled, a Close is pressed (the dialog goes either
    /// way); another page, an input or a shop stops the leave and shows as usual (it may need the player)
    pub fn leave_reply(&mut self) -> Option<LeaveReply> {
        if !self.leaving {
            return None;
        }
        if self.state == NpcDialogState::WaitingForMenu {
            self.close();
            return Some(LeaveReply::CancelMenu);
        }
        if self.close_button {
            self.close();
            return Some(LeaveReply::Close);
        }
        if self.next_button
            || matches!(
                self.state,
                NpcDialogState::WaitingForNumberInput | NpcDialogState::WaitingForStringInput | NpcDialogState::WaitingForDealType
            )
        {
            self.leaving = false;
        }
        None
    }

    pub fn close(&mut self) {
        self.leaving = false;
        self.state = NpcDialogState::Idle;
        self.npc_id = 0;
        self.text.clear();
        self.next_button = false;
        self.close_button = false;
        self.menu_items.clear();
        self.menu_tabs.clear();
        self.menu_replies.clear();
        self.menu_back = None;
        self.menu_stars.clear();
        self.selected_menu_index = 0;
        self.menu_scroll_offset = 0;
        self.say_visible = false;
        self.clear_text_on_next = false;
        self.next_sent_at = None;
    }
}

#[cfg(test)]
mod tests {
    /// fx3 (rv3 W7): the warper's stars: the "#star#" rows not drawn, their answers the stars of the rows before
    #[test]
    fn a_favourite_star_rides_on_its_row() {
        let mut d = NpcDialogData::new();
        let items = ["#tab*#Towns (3)", "#fav*#Alberta", "#star#", "#sel##fav#Geffen", "#star#", "Izlude", "Cancel"];
        d.show_menu(7, items.iter().map(|s| s.to_string()).collect());
        assert_eq!(d.menu_items, ["Alberta", "Geffen", "Izlude"]);
        assert_eq!(d.selected_menu_index, 1, "the #sel# mark survives the fav mark");
        assert_eq!(d.menu_stars, [Some(MenuStar { on: true, reply: 3 }), Some(MenuStar { on: false, reply: 5 }), None]);
        assert_eq!((d.menu_choice(0), d.menu_choice(1), d.menu_choice(2)), (2, 4, 6));
        assert_eq!(d.cancel_choice(), 7);
        // a menu without stars has none
        d.show_menu(7, ["A", "B"].iter().map(|s| s.to_string()).collect());
        assert!(d.menu_stars.is_empty());
    }

    #[test]
    fn leaving_a_next_page_cancels_the_menu_after_it() {
        let mut d = NpcDialogData::new();
        d.open_text(7, "Adventuring alone?");
        d.wait_for_next(7);
        assert!(d.leave(), "a Next-only page can be left");
        assert!(d.is_leaving());
        assert_eq!(d.leave_reply(), None, "nothing yet from the server");
        d.show_menu(7, vec!["Hire a mercenary".into(), "Cancel".into()]);
        assert_eq!(d.leave_reply(), Some(LeaveReply::CancelMenu));
        assert!(!d.is_open() && !d.is_leaving());
    }

    #[test]
    fn leaving_presses_the_close_after_it_and_stops_at_another_page() {
        let mut d = NpcDialogData::new();
        d.open_text(7, "a");
        d.wait_for_next(7);
        assert!(d.leave());
        d.open_text(7, "the end");
        d.wait_for_close();
        assert_eq!(d.leave_reply(), Some(LeaveReply::Close));
        assert!(!d.is_open());

        d.open_text(8, "a");
        d.wait_for_next(8);
        assert!(d.leave());
        d.open_text(8, "b");
        d.wait_for_next(8);
        assert_eq!(d.leave_reply(), None);
        assert!(!d.is_leaving() && d.is_open() && d.next_button, "another page shows as usual");
    }

    #[test]
    fn only_a_next_only_page_is_left_that_way() {
        let mut d = NpcDialogData::new();
        assert!(!d.leave(), "no dialog");
        d.open_text(7, "a");
        d.wait_for_close();
        d.close_button = true;
        d.next_button = true;
        assert!(!d.leave(), "a page with Close closes with it");
        d.close();
        d.show_menu(7, vec!["x".into()]);
        assert!(!d.leave(), "a menu cancels itself");
    }

    #[test]
    fn tab_rows_leave_the_list_and_keep_their_answers() {
        let mut d = NpcDialogData::new();
        let items = ["#tab#Recent (2)", "#tab*#Towns (3)", "#tab#Fields (0)", "Alberta", "Geffen", "Cancel"];
        d.show_menu(1, items.iter().map(|s| s.to_string()).collect());
        // ux: the last row "Cancel" is the dialog's Cancel, not a row
        assert_eq!(d.menu_items, vec!["Alberta", "Geffen"]);
        assert_eq!(d.menu_tabs.len(), 3);
        assert_eq!(d.menu_tabs[1], MenuTab { label: "Towns (3)".into(), open: true, reply: 2 });
        assert_eq!(d.menu_choice(0), 4, "Alberta is the server's 4th row");
        assert_eq!(d.cancel_choice(), 6);
        d.close_menu();
        assert!(d.menu_tabs.is_empty());
    }

    #[test]
    fn a_back_row_is_drawn_as_a_row_and_answers_for_b_and_the_marked_row_is_picked_first() {
        let mut d = NpcDialogData::new();
        let items = ["#tab#Recent (2)", "#tab*#Dungeons (3)", "#back#Back to Dungeons", "Castle 1", "Castle 2", "Cancel"];
        d.show_menu(1, items.iter().map(|s| s.to_string()).collect());
        assert_eq!(d.menu_items, vec!["Back to Dungeons", "Castle 1", "Castle 2"]);
        assert_eq!(d.menu_back, Some(0));
        assert_eq!(d.back_choice(), Some(3));
        assert_eq!(d.selected_menu_index, 1, "the first floor, not Back");
        assert_eq!(d.menu_choice(1), 4);
        // the group list after a Back: the group it came from picked
        let items = ["#tab*#Dungeons (3)", "Clock Tower", "#sel#Glast Heim", "Payon Dungeon", "Cancel"];
        d.show_menu(1, items.iter().map(|s| s.to_string()).collect());
        assert_eq!(d.menu_items[1], "Glast Heim");
        assert_eq!(d.selected_menu_index, 1);
        assert_eq!(d.back_choice(), None);
        d.close_menu();
        assert_eq!(d.menu_back, None);
    }

    #[test]
    fn a_menu_without_tabs_answers_its_rows_as_before() {
        let mut d = NpcDialogData::new();
        d.show_menu(1, vec!["Yes".into(), "No".into()]);
        assert!(d.menu_tabs.is_empty());
        assert_eq!(d.menu_choice(1), 2);
    }

    use super::*;

    #[test]
    fn dialog_lifecycle() {
        let mut dialog = NpcDialogData::new();
        assert!(!dialog.is_open());

        dialog.open_text(100, "Hello adventurer!");
        assert!(dialog.is_open());
        assert_eq!(dialog.state, NpcDialogState::DisplayingText);
        assert_eq!(dialog.text, "Hello adventurer!");

        dialog.wait_for_next(100);
        assert!(dialog.next_button);

        dialog.advance_next();
        assert_eq!(dialog.state, NpcDialogState::DisplayingText);
        assert_eq!(dialog.text, "Hello adventurer!");
        assert!(!dialog.next_button);

        dialog.open_text(100, "Choose wisely.");
        assert_eq!(dialog.text, "Choose wisely.");

        dialog.show_menu(100, vec!["Buy".into(), "Sell".into(), "Cancel".into()]);
        assert_eq!(dialog.state, NpcDialogState::WaitingForMenu);
        assert_eq!(dialog.menu_items.len(), 2, "ux: the Cancel row is the dialog's Cancel");

        dialog.wait_for_close();
        assert!(dialog.close_button);

        dialog.close();
        assert!(!dialog.is_open());
        assert!(!dialog.close_button);
    }

    #[test]
    fn clear_empties_the_text_and_keeps_the_dialog() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "First page.");
        dialog.clear_text(200);
        assert_eq!(dialog.text, "First page.");
        dialog.clear_text(100);
        assert!(dialog.is_open());
        assert!(!dialog.has_text());
        dialog.open_text(100, "Second page.");
        assert_eq!(dialog.text, "Second page.");
    }

    #[test]
    fn an_unanswered_next_comes_back() {
        let start = Instant::now();
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Welcome to Izlude.");
        dialog.wait_for_next(100);
        dialog.advance_next_at(start);

        dialog.restore_unanswered_next(start + Duration::from_secs(1));
        assert!(!dialog.next_button);
        dialog.restore_unanswered_next(start + UNANSWERED_NEXT);
        assert!(dialog.next_button);
        // the text stays: nothing replaced it
        assert_eq!(dialog.text, "Welcome to Izlude.");
    }

    #[test]
    fn an_answered_next_stays_answered() {
        let start = Instant::now();
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Page one.");
        dialog.wait_for_next(100);
        dialog.advance_next_at(start);
        dialog.open_text(100, "Page two.");

        dialog.restore_unanswered_next(start + UNANSWERED_NEXT * 2);
        assert!(!dialog.next_button);
        assert_eq!(dialog.text, "Page two.");
    }

    #[test]
    fn another_npcs_text_starts_without_the_last_ones_buttons() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "[Young Man]");
        dialog.wait_for_next(100);

        dialog.open_text(200, "[Wise Bull Horn]");
        dialog.wait_for_close();

        assert!(!dialog.next_button);
        assert!(dialog.close_button);
        assert_eq!(
            (dialog.npc_id, dialog.text.as_str()),
            (200, "[Wise Bull Horn]")
        );
    }

    #[test]
    fn another_npcs_menu_starts_without_the_last_ones_text() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "[Young Man]");
        dialog.wait_for_close();

        dialog.show_menu(200, vec!["Yes".into(), "No".into()]);

        assert!(dialog.text.is_empty());
        assert!(!dialog.close_button);
        assert_eq!(dialog.npc_id, 200);
    }

    #[test]
    fn the_same_npc_after_its_close_starts_over() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Goodbye.");
        dialog.wait_for_close();

        dialog.open_text(100, "Hello again.");

        assert_eq!(dialog.text, "Hello again.");
        assert!(!dialog.close_button);
    }

    #[test]
    fn background_close_keeps_next_button_and_npc_id() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Take this quest?");
        dialog.wait_for_next(100);

        dialog.wait_for_close();

        assert!(dialog.next_button);
        assert!(dialog.close_button);
        assert_eq!(dialog.npc_id, 100);
    }

    #[test]
    fn menu_keeps_the_say_dialog_and_its_text() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Choose:");
        dialog.wait_for_next(100);
        dialog.advance_next();

        dialog.show_menu(100, vec!["Yes".into(), "No".into()]);
        assert_eq!(dialog.text, "Choose:");
        assert!(dialog.say_visible);
        assert!(!dialog.next_button);

        dialog.close_menu();
        assert!(dialog.menu_items.is_empty());
        assert_eq!(dialog.state, NpcDialogState::DisplayingText);
        assert_eq!(dialog.text, "Choose:");
        assert!(dialog.say_visible);

        dialog.open_text(100, "You chose.");
        assert_eq!(dialog.text, "You chose.");

        let mut bare = NpcDialogData::new();
        bare.show_menu(100, vec!["Yes".into()]);
        assert!(!bare.say_visible);
        bare.close_menu();
        assert!(!bare.is_open());
    }

    #[test]
    fn text_accumulates_within_same_npc() {
        let mut dialog = NpcDialogData::new();
        dialog.open_text(100, "Line 1");
        dialog.open_text(100, "Line 2");
        assert_eq!(dialog.text, "Line 1\nLine 2");
    }
}

#[cfg(test)]
mod ux_cancel_row_tests {
    use super::*;

    #[test]
    fn a_last_cancel_row_becomes_the_dialogs_cancel() {
        let mut d = NpcDialogData::new();
        d.show_menu(1, vec!["Appraise all".into(), "^777777Cancel^000000".into()]);
        assert_eq!(d.menu_items, vec!["Appraise all".to_string()]);
        assert_eq!(d.cancel_choice(), 2);
        // no such row: 255 as before, every row kept
        d.show_menu(1, vec!["Prontera".into(), "Izlude".into()]);
        assert_eq!(d.menu_items.len(), 2);
        assert_eq!(d.cancel_choice(), 255);
        // a lone Cancel stays a row
        d.show_menu(1, vec!["Cancel".into()]);
        assert_eq!(d.menu_items.len(), 1);
        assert!(is_cancel_row("I'll pass."));
        assert!(!is_cancel_row("Cancel the deal with the Kafra"));
    }
}
