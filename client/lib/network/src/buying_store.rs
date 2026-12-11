//! bs: the buying store (rAthena src/map/buyingstore.cpp, clif.cpp "Buying Store System") at 20250716. The packet
//! crate's buying store structs predate 4-byte item ids, so the connection frames the server's answers by hand
//! (as RODEX's, rodex.rs) into [`PacketBuyingStore`], and [`events`] reads them by the server's structs
//! (lib/network/data/rathena-20250716-layout.tsv, packets_struct.hpp). The requests are in sender.rs
//! (`build_buying_store_*`), shared with the headless probe (examples/session_probe).

use std::any::Any;

use nostalre_game::event::{BuyingStoreItem, GameEvent};
use packets::packets::Packet;

/// ZC_OPEN_BUYING_STORE <slots>.B: the setup opens
pub const OPEN: u16 = 0x0810;
/// ZC_FAILED_OPEN_BUYING_STORE_TO_BUYER <result>.W <total weight>.L
pub const OPEN_FAILED: u16 = 0x0812;
/// ZC_MYITEMLIST_BUYING_STORE <len>.W <account id>.L <zeny limit>.L { <price>.L <amount>.W <type>.B <item id>.L }*
pub const MY_LIST: u16 = 0x0813;
/// ZC_BUYING_STORE_ENTRY <account id>.L <store name>.80B: a buyer's sign
pub const ENTRY: u16 = 0x0814;
/// ZC_DISAPPEAR_BUYING_STORE_ENTRY <account id>.L
pub const DISAPPEAR: u16 = 0x0816;
/// ZC_ACK_ITEMLIST_BUYING_STORE <len>.W <account id>.L <store id>.L <zeny limit>.L { <price>.L <amount>.W <type>.B
/// <item id>.L }*
pub const LIST: u16 = 0x0818;
/// ZC_FAILED_TRADE_BUYING_STORE_TO_BUYER <result>.W: the buyer's store closed itself
pub const BUYER_CLOSED: u16 = 0x081a;
/// ZC_ITEM_DELETE_BUYING_STORE <index>.W <amount>.W <price>.L: a sale's items leave the seller's bag
pub const SOLD: u16 = 0x081c;
/// ZC_FAILED_TRADE_BUYING_STORE_TO_SELLER <result>.W <item id>.L
pub const SELL_FAILED: u16 = 0x0824;
/// ZC_UPDATE_ITEM_FROM_BUYING_STORE2 <item id>.L <amount>.W <zeny>.L <zeny limit>.L <char id>.L <time>.L
pub const BOUGHT: u16 = 0x09e6;

/// Every buying store answer framed by hand
pub const IDS: [u16; 10] = [
    OPEN,
    OPEN_FAILED,
    MY_LIST,
    ENTRY,
    DISAPPEAR,
    LIST,
    BUYER_CLOSED,
    SOLD,
    SELL_FAILED,
    BOUGHT,
];

/// One wanted item in 0x0813 / 0x0818: price.L amount.W itemType.B itemId.L
const ITEM_LEN: usize = 11;
const MY_LIST_HEAD: usize = 12;
const LIST_HEAD: usize = 16;
/// The server's MESSAGE_SIZE: a store's name, NUL included
pub const NAME_LEN: usize = 80;
/// rAthena's MAX_BUYINGSTORE_SLOTS
pub const MAX_SLOTS: usize = 5;
/// rAthena's BUYINGSTORE_MAX_PRICE and BUYINGSTORE_MAX_AMOUNT (what a bag may hold of one item, bought included)
pub const MAX_PRICE: u32 = 99_990_000;
pub const MAX_AMOUNT: u16 = 9_999;

pub fn is_buying_store(id: u16) -> bool {
    IDS.contains(&id)
}

/// A buying store answer as it came (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketBuyingStore {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketBuyingStore {
    /// `buffer` holds one whole packet whose id [`is_buying_store`]
    pub fn from(buffer: &[u8]) -> Self {
        Self {
            id: u16::from_le_bytes([buffer[0], buffer[1]]),
            raw: buffer.to_vec(),
        }
    }
}

impl Packet for PacketBuyingStore {
    fn id(&self, _packetver: u32) -> &str {
        match self.id {
            OPEN => "0x1008",
            OPEN_FAILED => "0x1208",
            MY_LIST => "0x1308",
            ENTRY => "0x1408",
            DISAPPEAR => "0x1608",
            LIST => "0x1808",
            BUYER_CLOSED => "0x1a08",
            SOLD => "0x1c08",
            SELL_FAILED => "0x2408",
            _ => "0xe609",
        }
    }
    fn name(&self) -> &str {
        "PacketBuyingStore"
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
    /// Text cut at its first NUL (or `len`), decoded as kRO's EUC-KR
    fn text(&self, at: usize, len: usize) -> String {
        let end = (at + len).min(self.raw.len());
        let bytes = self.raw.get(at.min(end)..end).unwrap_or(&[]);
        let cut = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        encoding_rs::EUC_KR.decode(&bytes[..cut]).0.into_owned()
    }
    /// The wanted items from `at` to the packet's declared end
    fn items(&self, at: usize) -> Vec<BuyingStoreItem> {
        let len = (self.u16(2) as usize).min(self.raw.len());
        let mut items = Vec::new();
        let mut at = at;
        while at + ITEM_LEN <= len {
            items.push(BuyingStoreItem {
                price: self.u32(at),
                amount: self.u16(at + 4),
                item_type: self.u8(at + 6),
                item_id: self.u32(at + 7),
            });
            at += ITEM_LEN;
        }
        items
    }
}

/// The events a buying store answer makes
pub fn events(p: &PacketBuyingStore) -> Vec<GameEvent> {
    let r = Reader { raw: &p.raw };
    match p.id {
        OPEN => vec![GameEvent::OpenBuyingStoreSetup { slots: r.u8(2) }],
        OPEN_FAILED => vec![GameEvent::BuyingStoreOpenFailed {
            result: r.u16(2),
            weight: r.u32(4),
        }],
        MY_LIST => vec![GameEvent::BuyingStoreOwnList {
            aid: r.u32(4),
            zeny_limit: r.u32(8),
            items: r.items(MY_LIST_HEAD),
        }],
        ENTRY => vec![GameEvent::BuyingStoreBoardShown {
            aid: r.u32(2),
            name: r.text(6, NAME_LEN),
        }],
        DISAPPEAR => vec![GameEvent::BuyingStoreBoardHidden { aid: r.u32(2) }],
        LIST => vec![GameEvent::BuyingStoreList {
            aid: r.u32(4),
            store_id: r.u32(8),
            zeny_limit: r.u32(12),
            items: r.items(LIST_HEAD),
        }],
        BUYER_CLOSED => vec![GameEvent::BuyingStoreClosedByServer { result: r.u16(2) }],
        // rAthena takes the items out of the seller's bag without its usual delete (pc_delitem's flag 1): the
        // client does, from this
        // (the sale first: its line is still in the bag to name it)
        SOLD => vec![
            GameEvent::BuyingStoreSold {
                index: r.u16(2),
                amount: r.u16(4),
                price: r.u32(6),
            },
            GameEvent::InventoryItemRemoved {
                index: r.u16(2),
                count: r.u16(4) as i16,
            },
        ],
        SELL_FAILED => vec![GameEvent::BuyingStoreSellFailed {
            result: r.u16(2),
            item_id: r.u32(4),
        }],
        BOUGHT => vec![GameEvent::BuyingStoreBought {
            item_id: r.u32(2),
            amount: r.u16(6),
            zeny: r.u32(8),
            zeny_limit: r.u32(12),
            seller_char_id: r.u32(16),
        }],
        _ => Vec::new(),
    }
}

/// What a 0x0812 refusal says
pub fn open_failed_text(result: u16, weight: u32) -> String {
    match result {
        2 => format!(
            "The items you want to buy would be too heavy ({} over your limit).",
            weight / 10
        ),
        8 => "There is nothing to buy.".to_string(),
        _ => "Failed to open the buying store: you need the zeny for the limit and one of each item you want to buy.".to_string(),
    }
}

/// What a 0x0824 refusal says
pub fn sell_failed_text(result: u16, item: &str) -> String {
    match result {
        6 => format!("The buyer does not want that many {item}."),
        7 => "The buyer does not have the zeny for that.".to_string(),
        _ => "The deal has failed.".to_string(),
    }
}

/// What a 0x081a closing says
pub fn buyer_closed_text(result: u16) -> &'static str {
    match result {
        3 => "Your buying store spent its zeny limit and closed.",
        4 => "Your buying store bought everything it wanted and closed.",
        _ => "Your buying store closed.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rathena_table::{WireLen, table};

    /// Every hand-framed id is one the server sends at this version, at the length these readers assume, with the
    /// fields where the server's structs put them
    #[test]
    fn the_buying_store_answers_are_the_servers() {
        let t = table();
        for id in IDS {
            assert!(t.sent_len(id).is_some(), "0x{id:04x} not sent by the server");
        }
        assert_eq!(t.sent_len(OPEN), Some(WireLen::Fixed(3)));
        assert_eq!(t.sent_len(OPEN_FAILED), Some(WireLen::Fixed(8)));
        assert_eq!(t.sent_len(MY_LIST), Some(WireLen::Variable));
        assert_eq!(t.sent_len(ENTRY), Some(WireLen::Fixed(6 + NAME_LEN)));
        assert_eq!(t.sent_len(DISAPPEAR), Some(WireLen::Fixed(6)));
        assert_eq!(t.sent_len(LIST), Some(WireLen::Variable));
        assert_eq!(t.sent_len(BUYER_CLOSED), Some(WireLen::Fixed(4)));
        assert_eq!(t.sent_len(SOLD), Some(WireLen::Fixed(10)));
        assert_eq!(t.sent_len(SELL_FAILED), Some(WireLen::Fixed(8)));
        assert_eq!(t.sent_len(BOUGHT), Some(WireLen::Fixed(24)));
        let at = |id: u16, name: &str| {
            t.layout(id, true)
                .and_then(|f| f.iter().find(|f| f.name == name).map(|f| (f.offset, f.size)))
        };
        assert_eq!(at(MY_LIST, "AID"), Some((4, 4)));
        assert_eq!(at(MY_LIST, "zenyLimit"), Some((8, 4)));
        assert_eq!(at(MY_LIST, "items[].price"), Some((MY_LIST_HEAD, 4)));
        assert_eq!(at(MY_LIST, "items[].amount"), Some((MY_LIST_HEAD + 4, 2)));
        assert_eq!(at(MY_LIST, "items[].itemType"), Some((MY_LIST_HEAD + 6, 1)));
        assert_eq!(at(MY_LIST, "items[].itemId"), Some((MY_LIST_HEAD + 7, 4)));
        assert_eq!(at(LIST, "storeId"), Some((8, 4)));
        assert_eq!(at(LIST, "zenyLimit"), Some((12, 4)));
        assert_eq!(at(LIST, "items[].price"), Some((LIST_HEAD, 4)));
        assert_eq!(at(LIST, "items[].itemId"), Some((LIST_HEAD + 7, 4)));
        assert_eq!(at(ENTRY, "makerAID"), Some((2, 4)));
        assert_eq!(at(ENTRY, "storeName"), Some((6, NAME_LEN)));
        assert_eq!(at(SELL_FAILED, "itemId"), Some((4, 4)));
        assert_eq!(at(BOUGHT, "itemId"), Some((2, 4)));
        assert_eq!(at(BOUGHT, "amount"), Some((6, 2)));
        assert_eq!(at(BOUGHT, "zeny"), Some((8, 4)));
        assert_eq!(at(BOUGHT, "zenyLimit"), Some((12, 4)));
        assert_eq!(at(BOUGHT, "charId"), Some((16, 4)));
    }

    fn list_packet(id: u16, head: &[u8], items: &[(u32, u16, u8, u32)]) -> Vec<u8> {
        let mut raw = id.to_le_bytes().to_vec();
        raw.extend([0, 0]);
        raw.extend(head);
        for (price, amount, kind, item) in items {
            raw.extend(price.to_le_bytes());
            raw.extend(amount.to_le_bytes());
            raw.push(*kind);
            raw.extend(item.to_le_bytes());
        }
        let len = raw.len() as u16;
        raw[2..4].copy_from_slice(&len.to_le_bytes());
        raw
    }

    #[test]
    fn our_store_and_a_buyers_list_read_every_item() {
        let mut head = 2000000u32.to_le_bytes().to_vec();
        head.extend(5000u32.to_le_bytes());
        let raw = list_packet(MY_LIST, &head, &[(20, 10, 3, 909), (150, 2, 0, 501)]);
        let got = events_of(&raw);
        let [GameEvent::BuyingStoreOwnList { aid, zeny_limit, items }] = got.as_slice() else {
            panic!("{got:?}")
        };
        assert_eq!((*aid, *zeny_limit), (2000000, 5000));
        assert_eq!(
            items,
            &[
                BuyingStoreItem { item_id: 909, amount: 10, price: 20, item_type: 3 },
                BuyingStoreItem { item_id: 501, amount: 2, price: 150, item_type: 0 },
            ]
        );

        let mut head = 2000001u32.to_le_bytes().to_vec();
        head.extend(7u32.to_le_bytes());
        head.extend(900u32.to_le_bytes());
        let raw = list_packet(LIST, &head, &[(30, 4, 3, 909)]);
        let got = events_of(&raw);
        let [GameEvent::BuyingStoreList { aid, store_id, zeny_limit, items }] = got.as_slice() else {
            panic!("{got:?}")
        };
        assert_eq!((*aid, *store_id, *zeny_limit), (2000001, 7, 900));
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].item_id, items[0].amount, items[0].price), (909, 4, 30));
    }

    #[test]
    fn a_sign_comes_and_goes() {
        let mut raw = ENTRY.to_le_bytes().to_vec();
        raw.extend(2000001u32.to_le_bytes());
        let mut name = [0u8; NAME_LEN];
        name[..13].copy_from_slice(b"Buying jelly!");
        raw.extend(name);
        let got = events_of(&raw);
        assert!(
            matches!(got.as_slice(), [GameEvent::BuyingStoreBoardShown { aid: 2000001, name }] if name == "Buying jelly!"),
            "{got:?}"
        );
        let mut raw = DISAPPEAR.to_le_bytes().to_vec();
        raw.extend(2000001u32.to_le_bytes());
        assert!(matches!(
            events_of(&raw).as_slice(),
            [GameEvent::BuyingStoreBoardHidden { aid: 2000001 }]
        ));
    }

    fn events_of(raw: &[u8]) -> Vec<GameEvent> {
        events(&PacketBuyingStore::from(raw))
    }

    #[test]
    fn the_small_answers_read_their_fields() {
        assert!(matches!(events_of(&[0x10, 0x08, 5]).as_slice(), [GameEvent::OpenBuyingStoreSetup { slots: 5 }]));
        let mut raw = OPEN_FAILED.to_le_bytes().to_vec();
        raw.extend(2u16.to_le_bytes());
        raw.extend(12345u32.to_le_bytes());
        assert!(matches!(
            events_of(&raw).as_slice(),
            [GameEvent::BuyingStoreOpenFailed { result: 2, weight: 12345 }]
        ));
        assert!(matches!(
            events_of(&[0x1a, 0x08, 4, 0]).as_slice(),
            [GameEvent::BuyingStoreClosedByServer { result: 4 }]
        ));
        // a sale: the bag's line goes, and the sale is said
        let mut raw = SOLD.to_le_bytes().to_vec();
        raw.extend(7u16.to_le_bytes());
        raw.extend(3u16.to_le_bytes());
        raw.extend(20u32.to_le_bytes());
        assert!(matches!(
            events_of(&raw).as_slice(),
            [
                GameEvent::BuyingStoreSold { index: 7, amount: 3, price: 20 },
                GameEvent::InventoryItemRemoved { index: 7, count: 3 }
            ]
        ));
        let mut raw = SELL_FAILED.to_le_bytes().to_vec();
        raw.extend(6u16.to_le_bytes());
        raw.extend(909u32.to_le_bytes());
        assert!(matches!(
            events_of(&raw).as_slice(),
            [GameEvent::BuyingStoreSellFailed { result: 6, item_id: 909 }]
        ));
        let mut raw = BOUGHT.to_le_bytes().to_vec();
        for v in [909u32] {
            raw.extend(v.to_le_bytes());
        }
        raw.extend(3u16.to_le_bytes());
        for v in [60u32, 940, 150001, 1_700_000_000] {
            raw.extend(v.to_le_bytes());
        }
        assert_eq!(raw.len(), 24);
        assert!(matches!(
            events_of(&raw).as_slice(),
            [GameEvent::BuyingStoreBought { item_id: 909, amount: 3, zeny: 60, zeny_limit: 940, seller_char_id: 150001 }]
        ));
    }

    /// The connection hands these ids to this module, not to the packet crate (whose structs have 2-byte item ids)
    #[test]
    fn the_connection_frames_them_by_hand() {
        let mut stream = vec![0x10, 0x08, 5];
        let mut raw = DISAPPEAR.to_le_bytes().to_vec();
        raw.extend(2000001u32.to_le_bytes());
        stream.extend(&raw);
        let packets = crate::connection::Connection::drain_for_test(&mut stream, crate::rathena_table::PACKETVER);
        assert_eq!(packets.len(), 2);
        for p in &packets {
            assert_eq!(p.name(), "PacketBuyingStore");
        }
        assert!(stream.is_empty());
    }
}
