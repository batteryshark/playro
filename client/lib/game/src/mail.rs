//! mC: the mailbox as RODEX has it (the server speaks RODEX at 20250716): mails with 64-bit ids in three boxes
//! (normal, account, returned), each with zeny and up to five items attached; a letter is written with its
//! attachments put on the server's pending mail one by one, and sent with the zeny in the send request.

pub const MAIL_TO_MAX: usize = 23;
pub const MAIL_TITLE_MAX: usize = 39;
/// rAthena's MAIL_BODY_LENGTH is 200 at RODEX: 199 characters and the NUL
pub const MAIL_BODY_MAX: usize = 199;
/// rAthena's MAIL_MAX_ITEM at RODEX
pub const MAIL_ITEMS_MAX: usize = 5;
/// Old kRO mailbox: rows per page (the desktop window)
pub const MAIL_ROWS_PER_PAGE: usize = 7;

/// RODEX's `mail_inbox_type`: which box a mail sits in (requests about a mail name its box)
pub const MAIL_BOX_NORMAL: u8 = 0;
pub const MAIL_BOX_ACCOUNT: u8 = 1;
pub const MAIL_BOX_RETURNED: u8 = 2;

/// RODEX's mail kinds in the list (`mail_type` bits)
pub const MAIL_KIND_ZENY: u8 = 0x2;
pub const MAIL_KIND_ITEM: u8 = 0x4;
pub const MAIL_KIND_NPC: u8 = 0x8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxMode {
    Inbox,
    Compose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailEntry {
    pub mail_id: u64,
    /// the box (MAIL_BOX_*)
    pub open_type: u8,
    pub title: String,
    pub read: bool,
    pub sender: String,
    /// MAIL_KIND_* bits: zeny, items, from an NPC
    pub kind: u8,
    /// seconds until the server returns or deletes it
    pub expires_in: u32,
}

impl MailEntry {
    pub fn has_zeny(&self) -> bool {
        self.kind & MAIL_KIND_ZENY != 0
    }
    pub fn has_items(&self) -> bool {
        self.kind & MAIL_KIND_ITEM != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailItem {
    pub nameid: u32,
    pub amount: u32,
    pub item_type: u16,
    pub identified: bool,
    pub damaged: bool,
    pub refine: u8,
    pub cards: [u32; 4],
}

impl MailItem {
    pub fn to_item(&self, name: String, resource_name: Option<String>) -> crate::item::Item {
        use models::enums::EnumWithNumberValue;
        use models::enums::item::ItemType;
        crate::item::Item {
            grade: 0,
            options: Default::default(),
            index: 0,
            item_id: self.nameid,
            item_type: ItemType::from_value(self.item_type as usize),
            count: self.amount.min(i16::MAX as u32) as i16,
            is_identified: self.identified,
            is_damaged: self.damaged,
            refining_level: self.refine,
            slot: self.cards,
            location: 0,
            wear_state: 0,
            name,
            resource_name,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedMail {
    pub mail_id: u64,
    pub open_type: u8,
    pub title: String,
    pub sender: String,
    pub zeny: u64,
    pub items: Vec<MailItem>,
    pub body: String,
}

impl OpenedMail {
    pub fn has_attachment(&self) -> bool {
        self.zeny > 0 || !self.items.is_empty()
    }
}

/// An item on the letter being written (the server's pending mail holds it; the bag still shows it)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposeItem {
    pub inv_index: u16,
    pub item_id: u32,
    pub amount: u32,
    pub identified: bool,
}

/// The letter being written: what the server took onto its pending mail. To / Title / Text live in the window's
/// own inputs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComposeState {
    /// the server answered the begin-write request (it refuses while storage or a trade is open)
    pub writing: bool,
    /// the begin-write request went out (once per letter)
    pub begun: bool,
    pub items: Vec<ComposeItem>,
    /// asked to be attached, not answered yet
    pub pending_item: Option<ComposeItem>,
    /// the recipient the server found for the name typed: (name, base level, class); None when not asked / unknown
    pub receiver: Option<(String, u16, u16)>,
    /// a name the server did not find
    pub receiver_unknown: Option<String>,
}

impl ComposeState {
    /// The attachment taking this bag slot, if any
    pub fn item_at(&self, inv_index: u16) -> Option<&ComposeItem> {
        self.items.iter().find(|a| a.inv_index == inv_index)
    }
}

pub struct MailState {
    pub window_open: bool,
    pub mode: MailboxMode,
    pub inbox: Vec<MailEntry>,
    pub page: usize,
    pub opened: Option<OpenedMail>,
    pub read_open: bool,
    pub compose: ComposeState,
    pub compose_prefill: Option<(String, String)>,
    pub send_pending: bool,
    /// the server says there is unread mail (RODEX's mail icon)
    pub unread: bool,
}

impl Default for MailState {
    fn default() -> Self {
        Self::new()
    }
}

impl MailState {
    pub fn new() -> Self {
        Self {
            window_open: false,
            mode: MailboxMode::Inbox,
            inbox: Vec::new(),
            page: 0,
            opened: None,
            read_open: false,
            compose: ComposeState::default(),
            compose_prefill: None,
            send_pending: false,
            unread: false,
        }
    }

    /// The window closed: everything but the unread flag goes
    pub fn clear(&mut self) {
        let unread = self.unread;
        *self = Self::new();
        self.unread = unread;
    }

    pub fn page_count(&self) -> usize {
        self.inbox.len().div_ceil(MAIL_ROWS_PER_PAGE).max(1)
    }

    pub fn clamp_page(&mut self) {
        let last = self.page_count().saturating_sub(1);
        if self.page > last {
            self.page = last;
        }
    }

    /// Back to the inbox: the letter is dropped (the window sends the cancel; the server keeps nothing pending)
    pub fn switch_to_inbox(&mut self) {
        self.mode = MailboxMode::Inbox;
        self.compose = ComposeState::default();
        self.compose_prefill = None;
        self.send_pending = false;
    }

    /// The box a mail id is in (requests name it), normal when not listed
    pub fn open_type_of(&self, mail_id: u64) -> u8 {
        self.inbox
            .iter()
            .find(|m| m.mail_id == mail_id)
            .map_or(MAIL_BOX_NORMAL, |m| m.open_type)
    }
}

/// "in 14 days", "in 5 hours" for the seconds before a mail expires; empty past a year (the server's "never")
pub fn format_expiry(seconds: u32) -> String {
    const DAY: u32 = 86_400;
    if seconds == 0 || seconds >= 300 * DAY {
        return String::new();
    }
    if seconds >= 2 * DAY {
        format!("{} days left", seconds / DAY)
    } else if seconds >= 2 * 3600 {
        format!("{} hours left", seconds / 3600)
    } else {
        "Expires soon".to_string()
    }
}

/// Old kRO list's date (the desktop window): `DD/MM/YY HH:MM` UTC of a unix time
pub fn format_mail_date(time: u32) -> String {
    if time == 0 {
        return String::new();
    }
    let days = (time / 86_400) as i64;
    // Howard Hinnant's days-from-civil, inverted.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    let secs = time % 86_400;
    let hour = secs / 3600;
    let minute = (secs % 3600) / 60;
    format!(
        "{:02}/{:02}/{:02} {:02}:{:02}",
        day,
        month,
        year.rem_euclid(100),
        hour,
        minute
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_date_formats_known_timestamp() {
        // 2021-03-14 UTC
        assert_eq!(format_mail_date(1_615_680_000), "14/03/21 00:00");
        assert_eq!(format_mail_date(0), "");
    }

    #[test]
    fn expiry_reads_in_days_or_hours_and_hides_the_servers_year() {
        assert_eq!(format_expiry(15 * 86_400), "15 days left");
        assert_eq!(format_expiry(5 * 3600), "5 hours left");
        assert_eq!(format_expiry(365 * 86_400), "");
    }

    #[test]
    fn switch_to_inbox_drops_the_letter() {
        let mut mail = MailState::new();
        mail.mode = MailboxMode::Compose;
        mail.compose.writing = true;
        mail.compose.items.push(ComposeItem {
            inv_index: 3,
            item_id: 501,
            amount: 2,
            identified: true,
        });
        mail.send_pending = true;
        mail.switch_to_inbox();
        assert_eq!(mail.mode, MailboxMode::Inbox);
        assert_eq!(mail.compose, ComposeState::default());
        assert!(!mail.send_pending);
    }

    #[test]
    fn clearing_keeps_the_unread_flag() {
        let mut mail = MailState::new();
        mail.unread = true;
        mail.window_open = true;
        mail.clear();
        assert!(mail.unread && !mail.window_open);
    }
}
