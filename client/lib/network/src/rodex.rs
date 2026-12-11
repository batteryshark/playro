//! mC: RODEX, the mail rAthena speaks at 20250716 (it replaced kRO's 0x0240-0x0274 mail; src/map/clif.cpp
//! "MAIL SYSTEM"). The packet crate has none of its answers, so the connection frames them by hand (as
//! `PacketZcHpInfo`) into [`PacketRodex`], and [`events`] reads them by the server's structs
//! (lib/network/data/rathena-20250716-layout.tsv; ZC_ACK_READ_RODEX_SUB by packets_struct.hpp). The requests are
//! in sender.rs (`build_rodex_*`).

use std::any::Any;

use nostalre_game::event::GameEvent;
use nostalre_game::mail::{MailEntry, MailItem, OpenedMail};
use packets::packets::Packet;

/// ZC_ACK_WRITE_MAIL (rodexwriteresult) <result>.B
pub const WRITE_RESULT: u16 = 0x09ed;
/// ZC_ACK_ZENY_FROM_MAIL <mail id>.Q <box>.B <result>.B
pub const TAKE_ZENY: u16 = 0x09f2;
/// ZC_ACK_ITEM_FROM_MAIL <mail id>.Q <box>.B <result>.B
pub const TAKE_ITEM: u16 = 0x09f4;
/// ZC_ACK_DELETE_MAIL <box>.B <mail id>.Q
pub const DELETE: u16 = 0x09f6;
/// ZC_ACK_REMOVE_ITEM_MAIL <result>.B <index>.W <count>.W <weight>.W
pub const REMOVE_ITEM: u16 = 0x0a07;
/// ZC_ACK_OPEN_WRITE_MAIL <receiver>.24B <result>.B
pub const OPEN_WRITE: u16 = 0x0a12;
/// ZC_CHECKNAME <char id>.L <class>.W <base level>.W <name>.24B
pub const CHECK_NAME: u16 = 0x0a51;
/// ZC_ACK_MAIL_LIST3 <len>.W <unknown>.B { <box>.B <mail id>.Q <read>.B <kind>.B <sender>.24B <expires>.L
/// <title length>.W <title>.?B }*
pub const LIST: u16 = 0x0ac2;
/// ZC_ACK_ADD_ITEM_RODEX (64 bytes: result, index, count, item id, type, ..., weight, favorite, location, refine)
pub const ADD_ITEM: u16 = 0x0b3f;
/// ZC_ACK_READ_RODEX <len>.W <box>.B <mail id>.Q <text length>.W <zeny>.Q <item count>.B <text>.?B
/// { ZC_ACK_READ_RODEX_SUB }*
pub const READ: u16 = 0x0b63;

/// Every RODEX answer framed by hand
pub const IDS: [u16; 10] = [
    WRITE_RESULT,
    TAKE_ZENY,
    TAKE_ITEM,
    DELETE,
    REMOVE_ITEM,
    OPEN_WRITE,
    CHECK_NAME,
    LIST,
    ADD_ITEM,
    READ,
];

/// ZC_ACK_READ_RODEX_SUB at 20250716: count.W ITID.L identified.B damaged.B cards 4x.L location.L type.B
/// viewSprite.W bindOnEquip.W options 5x(W W B) refine.B grade.B
const READ_ITEM_LEN: usize = 60;
const LIST_ENTRY_HEAD: usize = 41;

pub fn is_rodex(id: u16) -> bool {
    IDS.contains(&id)
}

/// A RODEX answer as it came (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketRodex {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketRodex {
    /// `buffer` holds one whole packet whose id [`is_rodex`]
    pub fn from(buffer: &[u8]) -> Self {
        Self {
            id: u16::from_le_bytes([buffer[0], buffer[1]]),
            raw: buffer.to_vec(),
        }
    }
}

impl Packet for PacketRodex {
    fn id(&self, _packetver: u32) -> &str {
        match self.id {
            WRITE_RESULT => "0xed09",
            TAKE_ZENY => "0xf209",
            TAKE_ITEM => "0xf409",
            DELETE => "0xf609",
            REMOVE_ITEM => "0x070a",
            OPEN_WRITE => "0x120a",
            CHECK_NAME => "0x510a",
            LIST => "0xc20a",
            ADD_ITEM => "0x3f0b",
            _ => "0x630b",
        }
    }
    fn name(&self) -> &str {
        "PacketRodex"
    }
    fn base_len(&self, _packetver: u32) -> usize {
        self.raw.len()
    }
    fn display(&self) {
        println!("{self:?}");
    }
    fn debug(&self) {
        println!("{self:?}");
    }
    fn pretty_debug(&self) {
        println!("{self:#?}");
    }
    fn fill_raw(&mut self) {}
    fn fill_raw_with_packetver(&mut self, _packetver: Option<u32>) {}
    fn raw(&self) -> &Vec<u8> {
        &self.raw
    }
    fn raw_mut(&mut self) -> &mut Vec<u8> {
        &mut self.raw
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn layout(&self, _packetver: u32) -> Vec<(String, usize, usize)> {
        vec![("packet_id".to_string(), 0, 2)]
    }
    fn to_json(&self, _packetver: u32) -> String {
        format!(r#"{{"id":{},"len":{}}}"#, self.id, self.raw.len())
    }
}

struct Reader<'a> {
    raw: &'a [u8],
}

impl Reader<'_> {
    fn u8(&self, at: usize) -> u8 {
        self.raw.get(at).copied().unwrap_or(0)
    }
    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.u8(at), self.u8(at + 1)])
    }
    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.u8(at), self.u8(at + 1), self.u8(at + 2), self.u8(at + 3)])
    }
    fn u64(&self, at: usize) -> u64 {
        u64::from(self.u32(at)) | (u64::from(self.u32(at + 4)) << 32)
    }
    /// Text cut at its first NUL (or `len`), decoded as kRO's EUC-KR
    fn text(&self, at: usize, len: usize) -> String {
        let end = (at + len).min(self.raw.len());
        let bytes = self.raw.get(at.min(end)..end).unwrap_or(&[]);
        let cut = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        encoding_rs::EUC_KR.decode(&bytes[..cut]).0.into_owned()
    }
}

/// The events a RODEX answer makes
pub fn events(p: &PacketRodex) -> Vec<GameEvent> {
    let r = Reader { raw: &p.raw };
    match p.id {
        WRITE_RESULT => vec![GameEvent::MailSendAck { result: r.u8(2) }],
        TAKE_ZENY | TAKE_ITEM => vec![GameEvent::MailTakeAck {
            mail_id: r.u64(2),
            zeny: p.id == TAKE_ZENY,
            result: r.u8(11),
        }],
        DELETE => vec![GameEvent::MailDeleted { mail_id: r.u64(3) }],
        REMOVE_ITEM => vec![GameEvent::MailRemoveItemAck {
            ok: r.u8(2) != 0,
            index: r.u16(3),
            amount: r.u16(5),
        }],
        OPEN_WRITE => vec![GameEvent::MailWriteOpened { ok: r.u8(26) != 0 }],
        CHECK_NAME => vec![GameEvent::MailReceiverChecked {
            char_id: r.u32(2),
            class: r.u16(6),
            base_level: r.u16(8),
            name: r.text(10, 24),
        }],
        LIST => vec![GameEvent::MailInboxReceived { entries: list(&r) }],
        ADD_ITEM => vec![GameEvent::MailAddItemAck {
            result: r.u8(2),
            index: r.u16(3),
            amount: r.u16(5),
        }],
        READ => vec![GameEvent::MailOpened { mail: read(&r) }],
        _ => Vec::new(),
    }
}

/// ZC_ACK_MAIL_LIST3: newest first, as the server sends them
fn list(r: &Reader) -> Vec<MailEntry> {
    let len = (r.u16(2) as usize).min(r.raw.len());
    let mut at = 5;
    let mut entries = Vec::new();
    while at + LIST_ENTRY_HEAD <= len {
        let title_len = r.u16(at + 39) as usize;
        entries.push(MailEntry {
            open_type: r.u8(at),
            mail_id: r.u64(at + 1),
            read: r.u8(at + 9) != 0,
            kind: r.u8(at + 10),
            sender: r.text(at + 11, 24),
            expires_in: r.u32(at + 35),
            title: r.text(at + LIST_ENTRY_HEAD, title_len),
        });
        at += LIST_ENTRY_HEAD + title_len;
    }
    entries
}

/// ZC_ACK_READ_RODEX: the text, the zeny and the items (title and sender come from the list)
fn read(r: &Reader) -> OpenedMail {
    let text_len = r.u16(13) as usize;
    let count = r.u8(23) as usize;
    let mut at = 24 + text_len;
    let mut items = Vec::new();
    for _ in 0..count {
        if at + READ_ITEM_LEN > r.raw.len() {
            break;
        }
        items.push(MailItem {
            amount: u32::from(r.u16(at)),
            nameid: r.u32(at + 2),
            identified: r.u8(at + 6) != 0,
            damaged: r.u8(at + 7) != 0,
            cards: [r.u32(at + 8), r.u32(at + 12), r.u32(at + 16), r.u32(at + 20)],
            item_type: u16::from(r.u8(at + 28)),
            refine: r.u8(at + 58),
        });
        at += READ_ITEM_LEN;
    }
    OpenedMail {
        open_type: r.u8(4),
        mail_id: r.u64(5),
        zeny: r.u64(15),
        body: r.text(24, text_len),
        items,
        title: String::new(),
        sender: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rathena_table::{WireLen, table};

    /// Every hand-framed id is one the server sends at this version, at the length these readers assume
    #[test]
    fn the_rodex_answers_are_the_servers() {
        let t = table();
        for id in IDS {
            assert!(t.sent_len(id).is_some(), "0x{id:04x} not sent by the server");
        }
        assert_eq!(t.sent_len(WRITE_RESULT), Some(WireLen::Fixed(3)));
        assert_eq!(t.sent_len(TAKE_ZENY), Some(WireLen::Fixed(12)));
        assert_eq!(t.sent_len(DELETE), Some(WireLen::Fixed(11)));
        assert_eq!(t.sent_len(REMOVE_ITEM), Some(WireLen::Fixed(9)));
        assert_eq!(t.sent_len(OPEN_WRITE), Some(WireLen::Fixed(27)));
        assert_eq!(t.sent_len(CHECK_NAME), Some(WireLen::Fixed(34)));
        assert_eq!(t.sent_len(ADD_ITEM), Some(WireLen::Fixed(64)));
        assert_eq!(t.sent_len(LIST), Some(WireLen::Variable));
        assert_eq!(t.sent_len(READ), Some(WireLen::Variable));
        // the fields read at the offsets the server's structs put them
        let at = |id: u16, name: &str| {
            t.layout(id, true)
                .and_then(|f| f.iter().find(|f| f.name == name).map(|f| f.offset))
        };
        assert_eq!(at(ADD_ITEM, "index"), Some(3));
        assert_eq!(at(ADD_ITEM, "count"), Some(5));
        assert_eq!(at(READ, "MailID"), Some(5));
        assert_eq!(at(READ, "TextcontentsLength"), Some(13));
        assert_eq!(at(READ, "zeny"), Some(15));
        assert_eq!(at(READ, "ItemCnt"), Some(23));
        assert_eq!(at(READ, "Textcontent"), Some(24));
        assert_eq!(at(CHECK_NAME, "Name"), Some(10));
        assert_eq!(at(DELETE, "MailID"), Some(3));
        assert_eq!(at(TAKE_ITEM, "result"), Some(11));
    }

    fn entry(open_type: u8, id: u64, read: bool, kind: u8, sender: &str, title: &str) -> Vec<u8> {
        let mut e = vec![open_type];
        e.extend(id.to_le_bytes());
        e.push(u8::from(read));
        e.push(kind);
        let mut name = [0u8; 24];
        name[..sender.len()].copy_from_slice(sender.as_bytes());
        e.extend(name);
        e.extend((15u32 * 86_400).to_le_bytes());
        e.extend(((title.len() + 1) as u16).to_le_bytes());
        e.extend(title.as_bytes());
        e.push(0);
        e
    }

    #[test]
    fn a_mail_list_reads_every_entry() {
        let mut raw = vec![0xc2, 0x0a, 0, 0, 1];
        raw.extend(entry(0, 7, false, 0x6, "Alt", "Potions"));
        raw.extend(entry(0, 3, true, 0, "Main", "Hi"));
        let len = raw.len() as u16;
        raw[2..4].copy_from_slice(&len.to_le_bytes());
        let events = events(&PacketRodex::from(&raw));
        let [GameEvent::MailInboxReceived { entries }] = events.as_slice() else {
            panic!("{events:?}")
        };
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].mail_id, 7);
        assert_eq!(entries[0].sender, "Alt");
        assert_eq!(entries[0].title, "Potions");
        assert!(!entries[0].read && entries[0].has_zeny() && entries[0].has_items());
        assert_eq!(entries[1].title, "Hi");
        assert!(entries[1].read);
    }

    #[test]
    fn a_read_mail_carries_text_zeny_and_items() {
        let text = b"Take these\0";
        let mut raw = vec![0x63, 0x0b, 0, 0, 0];
        raw.extend(9u64.to_le_bytes());
        raw.extend((text.len() as u16).to_le_bytes());
        raw.extend(5000u64.to_le_bytes());
        raw.push(1);
        raw.extend(text);
        let mut item = vec![0u8; READ_ITEM_LEN];
        item[0..2].copy_from_slice(&12u16.to_le_bytes());
        item[2..6].copy_from_slice(&501u32.to_le_bytes());
        item[6] = 1;
        item[28] = 0;
        raw.extend(item);
        let len = raw.len() as u16;
        raw[2..4].copy_from_slice(&len.to_le_bytes());
        let events = events(&PacketRodex::from(&raw));
        let [GameEvent::MailOpened { mail }] = events.as_slice() else {
            panic!("{events:?}")
        };
        assert_eq!(mail.mail_id, 9);
        assert_eq!(mail.zeny, 5000);
        assert_eq!(mail.body, "Take these");
        assert_eq!(mail.items.len(), 1);
        assert_eq!((mail.items[0].nameid, mail.items[0].amount), (501, 12));
        assert!(mail.items[0].identified);
    }
}
