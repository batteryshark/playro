//! nl: windows the server opens that this client has no window for (rAthena clif.cpp at 20250716).
//!
//! Each of them puts the character in a state rAthena's `pc_cant_act2` counts as busy (`laphine_synthesis`,
//! `laphine_upgrade`, `item_reform`, `item_enchant_index`, `enchantgrade_open`): until the client sends the window's
//! close packet the server answers every NPC click with "busy" (MSI_BUSY) and refuses item use, trade, storage and the
//! rest, and only a map change (`pc_setpos`) clears it. A playtest (d57k): a "World Cup Hat of Honor Combination Scroll"
//! (23824, Glory Soccer Ball Hat SynthesisBox, `laphine_synthesis()`) used from the bag, and no NPC would answer until
//! he walked through a portal. The packet crate has none of these, so the connection frames them by hand (as RODEX's)
//! into [`PacketServerWindow`]; the client closes the window at once (its close packet, [`ServerWindow::close_packet`])
//! and says why. The items are `DelayConsume`: nothing is used up until the window's own request, so closing it costs
//! nothing.
//!
//! lx (d57m): the two Laphine windows (synthesis, upgrade) are shown now (lib/network/src/laphine.rs, the client's
//! events/laphine.rs); the client closes the other three at once still, and MSI_BUSY's closes skip a shown one.
//! rf (d57m): item reform and the enchant window are shown too (lib/network/src/reform.rs, the client's
//! events/reform.rs), and grade enchant (ZC_UI_OPEN type 8); none is closed at once now but a box or table the
//! bundled db lacks.

use std::any::Any;

use nostalre_game::event::ServerWindow;
use packets::packets::Packet;

/// ZC_RANDOM_COMBINE_ITEM_UI_OPEN <item id>.L: a Laphine synthesis box (`laphine_synthesis`)
pub const SYNTHESIS_OPEN: u16 = 0x0a4e;
/// ZC_RANDOM_UPGRADE_ITEM_UI_OPEN <item id>.L: a Laphine upgrade box (`laphine_upgrade`)
pub const UPGRADE_OPEN: u16 = 0x0ab4;
/// ZC_OPEN_REFORM_UI <item id>.L: an item reform (`item_reform`)
pub const REFORM_OPEN: u16 = 0x0b8f;
/// ZC_UI_OPEN_V3 <type>.B <data>.Q: the enchant window (`item_enchant`, type OUT_UI_ENCHANT 10)
pub const UI_OPEN_V3: u16 = 0x0b9a;

/// Every window opening framed by hand
pub const IDS: [u16; 4] = [SYNTHESIS_OPEN, UPGRADE_OPEN, REFORM_OPEN, UI_OPEN_V3];

pub fn is_server_window(id: u16) -> bool {
    IDS.contains(&id)
}

/// rAthena's `OUT_UI_ENCHANTGRADE` in ZC_UI_OPEN (0x0ae2): the grade enchant window (`enchantgradeui`)
pub const UI_ENCHANTGRADE: u8 = 8;
/// rAthena's `OUT_UI_ENCHANT` in ZC_UI_OPEN_V3
pub const UI_ENCHANT: u8 = 10;

/// The close request (2 bytes, the id alone) that clears the server's state for `window`
pub fn close_packet(window: ServerWindow) -> Vec<u8> {
    let id: u16 = match window {
        // CZ_RANDOM_COMBINE_ITEM_UI_CLOSE (clif_parse_laphine_synthesis_close)
        ServerWindow::LaphineSynthesis => 0x0a70,
        // CZ_RANDOM_UPGRADE_ITEM_UI_CLOSE (clif_parse_laphine_upgrade_close)
        ServerWindow::LaphineUpgrade => 0x0ab5,
        // CZ_CLOSE_REFORM_UI (clif_parse_item_reform_close)
        ServerWindow::ItemReform => 0x0b90,
        // CZ_CLOSE_UI_ENCHANT (clif_parse_enchantwindow_close)
        ServerWindow::Enchant => 0x0ba0,
        // CZ_GRADE_ENCHANT_CLOSE_UI (clif_parse_enchantgrade_close)
        ServerWindow::GradeEnchant => 0x0b5c,
    };
    id.to_le_bytes().to_vec()
}

/// The window an opening packet asks for and its data (the item id, or the enchant window's lua index); `None` for
/// a ZC_UI_OPEN_V3 of another type
pub fn window_of(raw: &[u8]) -> Option<(ServerWindow, u64)> {
    let id = u16::from_le_bytes([*raw.first()?, *raw.get(1)?]);
    let u32_at = |at: usize| -> Option<u64> {
        Some(u64::from(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?)))
    };
    match id {
        SYNTHESIS_OPEN => Some((ServerWindow::LaphineSynthesis, u32_at(2)?)),
        UPGRADE_OPEN => Some((ServerWindow::LaphineUpgrade, u32_at(2)?)),
        REFORM_OPEN => Some((ServerWindow::ItemReform, u32_at(2)?)),
        UI_OPEN_V3 if *raw.get(2)? == UI_ENCHANT => {
            Some((ServerWindow::Enchant, u64::from_le_bytes(raw.get(3..11)?.try_into().ok()?)))
        }
        _ => None,
    }
}

/// A window opening as it came (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketServerWindow {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketServerWindow {
    /// `buffer` holds one whole packet whose id [`is_server_window`]
    pub fn from(buffer: &[u8]) -> Self {
        Self {
            id: u16::from_le_bytes([buffer[0], buffer[1]]),
            raw: buffer.to_vec(),
        }
    }
}

impl Packet for PacketServerWindow {
    fn id(&self, _packetver: u32) -> &str {
        match self.id {
            SYNTHESIS_OPEN => "0x4e0a",
            UPGRADE_OPEN => "0xb40a",
            REFORM_OPEN => "0x8f0b",
            _ => "0x9a0b",
        }
    }
    fn name(&self) -> &str {
        "PacketServerWindow"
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

    /// The World Cup scroll's opening as the map server sends it: 0x0a4e, item 23824
    fn synthesis_open(item: u32) -> Vec<u8> {
        let mut raw = SYNTHESIS_OPEN.to_le_bytes().to_vec();
        raw.extend(item.to_le_bytes());
        raw
    }

    #[test]
    fn the_world_cup_scrolls_window_is_framed_and_read() {
        let mut buffer = synthesis_open(23824);
        let packets = Connection::drain_for_test(&mut buffer, 20250716);
        assert!(buffer.is_empty());
        assert_eq!(packets.len(), 1);
        let p = packets[0].as_any().downcast_ref::<PacketServerWindow>().expect("framed by hand");
        assert_eq!(window_of(&p.raw), Some((ServerWindow::LaphineSynthesis, 23824)));
    }

    #[test]
    fn every_opening_is_framed_by_the_servers_length() {
        for id in IDS {
            let len = match table().sent_len(id) {
                Some(WireLen::Fixed(len)) => len,
                other => panic!("0x{id:04x}: {other:?}"),
            };
            let mut raw = vec![0u8; len];
            raw[..2].copy_from_slice(&id.to_le_bytes());
            if id == UI_OPEN_V3 {
                raw[2] = UI_ENCHANT;
            }
            assert!(window_of(&raw).is_some(), "0x{id:04x}");
            let mut buffer = raw.clone();
            buffer.extend(raw);
            assert_eq!(Connection::drain_for_test(&mut buffer, 20250716).len(), 2, "0x{id:04x}");
        }
    }

    #[test]
    fn an_other_ui_open_v3_is_not_a_window_to_close() {
        let mut raw = vec![0u8; 11];
        raw[..2].copy_from_slice(&UI_OPEN_V3.to_le_bytes());
        raw[2] = 3;
        assert_eq!(window_of(&raw), None);
    }

    #[test]
    fn every_close_is_the_servers_close_request() {
        let names = [
            (ServerWindow::LaphineSynthesis, "clif_parse_laphine_synthesis_close"),
            (ServerWindow::LaphineUpgrade, "clif_parse_laphine_upgrade_close"),
            (ServerWindow::ItemReform, "clif_parse_item_reform_close"),
            (ServerWindow::Enchant, "clif_parse_enchantwindow_close"),
            (ServerWindow::GradeEnchant, "clif_parse_enchantgrade_close"),
        ];
        for (window, handler) in names {
            let raw = close_packet(window);
            let (id, parsed) = table().parsed_by_handler(handler).unwrap_or_else(|| panic!("{handler}"));
            assert_eq!(raw[..2], id.to_le_bytes(), "{window:?}");
            assert_eq!(parsed.len, WireLen::Fixed(raw.len()), "{window:?}");
        }
    }
}
