//! lx (d57m): the Laphine synthesis and upgrade requests and answers (rAthena clif.cpp at 20250716). The openings
//! (0x0a4e, 0x0ab4) and the closes (0x0a70, 0x0ab5) are nl's ([`crate::server_window`]); the packet crate has none of
//! the answers, so the connection frames them by hand into [`PacketLaphine`].
//!
//! - CZ_REQ_RANDOM_COMBINE_ITEM 0x0a4f: <len>.W <box id>.L { <index>.W <count>.W }*: exactly the recipe's
//!   RequiredRequirementsCount stacks, each its requirement's amount.
//! - ZC_ACK_RANDOM_COMBINE_ITEM 0x0a50: <result>.W (0 made, 5 an amount wrong, 7 an item not taken).
//! - CZ_REQ_RANDOM_UPGRADE_ITEM 0x0ab6: <box id>.L <index>.W.
//! - ZC_ACK_RANDOM_UPGRADE_ITEM 0x0ab7: <failed>.W.
//! - ZC_CHANGE_ITEM_OPTION 0x0b43: <index>.W <damaged>.B <cards>.4L <options>.5x(W W B) <refine>.B <grade>.B: the
//!   upgraded item as it is now (after the server's delete and add of it).

use std::any::Any;

use nostalre_game::event::GameEvent;
use nostalre_game::item::{ItemOption, item_options};
use packets::packets::Packet;

pub const SYNTHESIS_REQUEST: u16 = 0x0a4f;
pub const SYNTHESIS_RESULT: u16 = 0x0a50;
pub const UPGRADE_REQUEST: u16 = 0x0ab6;
pub const UPGRADE_RESULT: u16 = 0x0ab7;
pub const CHANGE_ITEM_OPTION: u16 = 0x0b43;

/// The answers framed by hand
pub const IDS: [u16; 3] = [SYNTHESIS_RESULT, UPGRADE_RESULT, CHANGE_ITEM_OPTION];

pub fn is_laphine(id: u16) -> bool {
    IDS.contains(&id)
}

/// CZ_REQ_RANDOM_COMBINE_ITEM for the box `box_id` and the bag stacks `items` ((index, count))
pub fn synthesis_request(box_id: u32, items: &[(u16, u16)]) -> Vec<u8> {
    let len = 8 + 4 * items.len();
    let mut raw = Vec::with_capacity(len);
    raw.extend(SYNTHESIS_REQUEST.to_le_bytes());
    raw.extend((len as u16).to_le_bytes());
    raw.extend(box_id.to_le_bytes());
    for (index, count) in items {
        raw.extend(index.to_le_bytes());
        raw.extend(count.to_le_bytes());
    }
    raw
}

/// CZ_REQ_RANDOM_UPGRADE_ITEM for the box `box_id` and the bag item `index`
pub fn upgrade_request(box_id: u32, index: u16) -> Vec<u8> {
    let mut raw = UPGRADE_REQUEST.to_le_bytes().to_vec();
    raw.extend(box_id.to_le_bytes());
    raw.extend(index.to_le_bytes());
    raw
}

/// The events of an answer
pub fn events(p: &PacketLaphine) -> Vec<GameEvent> {
    let raw = &p.raw;
    let u16_at = |at: usize| raw.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    match p.id {
        SYNTHESIS_RESULT => u16_at(2).map(|r| GameEvent::LaphineSynthesisResult { result: r as i16 }).into_iter().collect(),
        UPGRADE_RESULT => u16_at(2).map(|r| GameEvent::LaphineUpgradeResult { failed: r != 0 }).into_iter().collect(),
        CHANGE_ITEM_OPTION if raw.len() >= 48 => {
            let slot = std::array::from_fn(|i| u32::from_le_bytes(raw[5 + 4 * i..9 + 4 * i].try_into().unwrap()));
            let options: [ItemOption; 5] = item_options(raw[21..46].try_into().unwrap());
            vec![GameEvent::ItemOptionsChanged {
                index: u16_at(2).unwrap_or(0),
                damaged: raw[4] != 0,
                slot,
                options,
                refine: raw[46],
                grade: raw[47],
            }]
        }
        _ => Vec::new(),
    }
}

/// A Laphine answer as it came (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketLaphine {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketLaphine {
    /// `buffer` holds one whole packet whose id [`is_laphine`]
    pub fn from(buffer: &[u8]) -> Self {
        Self { id: u16::from_le_bytes([buffer[0], buffer[1]]), raw: buffer.to_vec() }
    }
}

impl Packet for PacketLaphine {
    fn id(&self, _packetver: u32) -> &str {
        match self.id {
            SYNTHESIS_RESULT => "0x500a",
            UPGRADE_RESULT => "0xb70a",
            _ => "0x430b",
        }
    }
    fn name(&self) -> &str {
        "PacketLaphine"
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::rathena_table::{WireLen, table};

    #[test]
    fn the_world_cup_combine_is_the_servers_layout() {
        // 23824 with 10 Zelunium (bag index 3) and 50 Shining Spear Blade (index 4)
        let raw = synthesis_request(23824, &[(3, 10), (4, 50)]);
        assert_eq!(raw.len(), 16);
        assert_eq!(&raw[..8], &[0x4f, 0x0a, 16, 0, 0x10, 0x5d, 0, 0]);
        assert_eq!(&raw[8..], &[3, 0, 10, 0, 4, 0, 50, 0]);
        let (id, parsed) = table().parsed_by_handler("clif_parse_laphine_synthesis").expect("handler");
        assert_eq!(id, SYNTHESIS_REQUEST);
        assert_eq!(parsed.len, WireLen::Variable);
    }

    #[test]
    fn the_upgrade_request_is_the_servers_length() {
        let raw = upgrade_request(9523, 7);
        assert_eq!(raw, vec![0xb6, 0x0a, 0x33, 0x25, 0, 0, 7, 0]);
        let (id, parsed) = table().parsed_by_handler("clif_parse_laphine_upgrade").expect("handler");
        assert_eq!(id, UPGRADE_REQUEST);
        assert_eq!(parsed.len, WireLen::Fixed(raw.len()));
    }

    #[test]
    fn every_answer_is_framed_by_the_servers_length() {
        for id in IDS {
            let len = match table().sent_len(id) {
                Some(WireLen::Fixed(len)) => len,
                other => panic!("0x{id:04x}: {other:?}"),
            };
            let mut raw = vec![0u8; len];
            raw[..2].copy_from_slice(&id.to_le_bytes());
            let mut buffer = raw.clone();
            buffer.extend(raw);
            let packets = Connection::drain_for_test(&mut buffer, 20250716);
            assert_eq!(packets.len(), 2, "0x{id:04x}");
            assert!(packets[0].as_any().downcast_ref::<PacketLaphine>().is_some(), "0x{id:04x}");
        }
    }

    #[test]
    fn the_answers_read() {
        let p = |raw: Vec<u8>| PacketLaphine::from(&raw);
        let ev = events(&p(vec![0x50, 0x0a, 7, 0]));
        assert!(matches!(ev[..], [GameEvent::LaphineSynthesisResult { result: 7 }]));
        let ev = events(&p(vec![0x50, 0x0a, 0, 0]));
        assert!(matches!(ev[..], [GameEvent::LaphineSynthesisResult { result: 0 }]));
        let ev = events(&p(vec![0xb7, 0x0a, 1, 0]));
        assert!(matches!(ev[..], [GameEvent::LaphineUpgradeResult { failed: true }]));
        // 0x0b43: index 9, a card 4001 in slot 1, option 1 (Max HP) +50 in the first place, +7, grade 0
        let mut raw = vec![0x43, 0x0b, 9, 0, 0];
        raw.extend(4001u32.to_le_bytes());
        raw.extend([0u8; 12]);
        raw.extend([1, 0, 50, 0, 0]);
        raw.extend([0u8; 20]);
        raw.extend([7, 0]);
        assert_eq!(raw.len(), 48);
        match &events(&p(raw))[..] {
            [GameEvent::ItemOptionsChanged { index: 9, damaged: false, slot, options, refine: 7, grade: 0 }] => {
                assert_eq!(slot, &[4001, 0, 0, 0]);
                assert_eq!(options[0], ItemOption { id: 1, value: 50, param: 0 });
                assert_eq!(options[1], ItemOption::default());
            }
            other => panic!("{other:?}"),
        }
    }
}
