//! bw (d57n): the bank's requests and answers (rAthena clif.cpp / packets.hpp at 20250716; the packet crate has
//! none of them, so the connection frames the answers by hand into [`PacketBank`]):
//! - CZ_REQ_OPEN_BANKING 0x09b6 `aid.L` -> ZC_ACK_OPEN_BANKING 0x09b7 `unknown.W`
//! - CZ_REQ_CLOSE_BANKING 0x09b8 `aid.L` -> ZC_ACK_CLOSE_BANKING 0x09b9 `unknown.W`
//! - CZ_REQ_BANKING_CHECK 0x09ab `aid.L` -> ZC_BANKING_CHECK 0x09a6 `money.Q reason.W`
//! - CZ_REQ_BANKING_DEPOSIT 0x09a7 `aid.L zeny.L` -> ZC_ACK_BANKING_DEPOSIT 0x09a8 `reason.W money.Q zeny.L`
//! - CZ_REQ_BANKING_WITHDRAW 0x09a9 `aid.L zeny.L` -> ZC_ACK_BANKING_WITHDRAW 0x09aa `reason.W money.Q zeny.L`
//!
//! And the memorial dungeon's Destroy: CZ_MEMORIALDUNGEON_COMMAND 0x02cf `command.L` (3: destroy; rAthena takes it
//! only off the instance's maps, from its owner or the party's leader, for a Destroyable instance).

use std::any::Any;

use nostalre_game::bank::{BankNews, Move};
use nostalre_game::event::GameEvent;
use packets::packets::Packet;

pub const OPEN: u16 = 0x09b6;
pub const OPENED: u16 = 0x09b7;
pub const CLOSE: u16 = 0x09b8;
pub const CLOSED: u16 = 0x09b9;
pub const CHECK: u16 = 0x09ab;
pub const BALANCE: u16 = 0x09a6;
pub const DEPOSIT: u16 = 0x09a7;
pub const DEPOSITED: u16 = 0x09a8;
pub const WITHDRAW: u16 = 0x09a9;
pub const WITHDRAWN: u16 = 0x09aa;
pub const MEMORIAL_COMMAND: u16 = 0x02cf;
/// rAthena's COMMAND_MEMORIALDUNGEON_DESTROY_FORCE
pub const DESTROY_FORCE: u32 = 3;

/// The answers framed by hand
pub fn is_bank(id: u16) -> bool {
    matches!(id, OPENED | CLOSED | BALANCE | DEPOSITED | WITHDRAWN)
}

fn with_aid(id: u16, aid: u32) -> Vec<u8> {
    let mut raw = id.to_le_bytes().to_vec();
    raw.extend(aid.to_le_bytes());
    raw
}

pub fn open_request(aid: u32) -> Vec<u8> {
    with_aid(OPEN, aid)
}

pub fn close_request(aid: u32) -> Vec<u8> {
    with_aid(CLOSE, aid)
}

pub fn check_request(aid: u32) -> Vec<u8> {
    with_aid(CHECK, aid)
}

/// A deposit or withdrawal of `zeny`
pub fn move_request(aid: u32, mv: Move, zeny: i32) -> Vec<u8> {
    let mut raw = with_aid(if mv == Move::Deposit { DEPOSIT } else { WITHDRAW }, aid);
    raw.extend(zeny.to_le_bytes());
    raw
}

/// The memorial dungeon's Destroy
pub fn instance_destroy_request() -> Vec<u8> {
    let mut raw = MEMORIAL_COMMAND.to_le_bytes().to_vec();
    raw.extend(DESTROY_FORCE.to_le_bytes());
    raw
}

fn i64_at(raw: &[u8], at: usize) -> Option<i64> {
    raw.get(at..at + 8).and_then(|b| b.try_into().ok()).map(i64::from_le_bytes)
}

fn u16_at(raw: &[u8], at: usize) -> Option<u16> {
    raw.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn i32_at(raw: &[u8], at: usize) -> Option<i32> {
    raw.get(at..at + 4).and_then(|b| b.try_into().ok()).map(i32::from_le_bytes)
}

/// The bank's news in an answer
pub fn news(raw: &[u8]) -> Option<BankNews> {
    let id = u16_at(raw, 0)?;
    Some(match id {
        OPENED => BankNews::Opened,
        CLOSED => BankNews::Closed,
        BALANCE => BankNews::Balance { money: i64_at(raw, 2)? },
        DEPOSITED => BankNews::Deposited { reason: u16_at(raw, 2)?, money: i64_at(raw, 4)?, zeny: i32_at(raw, 12)? },
        WITHDRAWN => BankNews::Withdrawn { reason: u16_at(raw, 2)?, money: i64_at(raw, 4)?, zeny: i32_at(raw, 12)? },
        _ => return None,
    })
}

pub fn events(p: &PacketBank) -> Vec<GameEvent> {
    news(&p.raw).map(GameEvent::Bank).into_iter().collect()
}

/// An answer framed by hand (its bytes)
#[derive(Debug, Clone)]
pub struct PacketBank {
    pub raw: Vec<u8>,
}

impl PacketBank {
    pub fn from(buffer: &[u8]) -> Self {
        Self { raw: buffer.to_vec() }
    }
}

impl Packet for PacketBank {
    fn id(&self, _packetver: u32) -> &str {
        "0x09a6"
    }
    fn name(&self) -> &str {
        "PacketBank"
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
        format!(r#"{{"len":{}}}"#, self.raw.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::handler::dispatch_packet;
    use crate::rathena_table::{WireLen, table};

    #[test]
    fn requests_match_the_servers_table() {
        for (handler, id, raw) in [
            ("clif_parse_BankOpen", OPEN, open_request(2_000_000)),
            ("clif_parse_BankClose", CLOSE, close_request(2_000_000)),
            ("clif_parse_BankCheck", CHECK, check_request(2_000_000)),
            ("clif_parse_BankDeposit", DEPOSIT, move_request(2_000_000, Move::Deposit, 1000)),
            ("clif_parse_BankWithdraw", WITHDRAW, move_request(2_000_000, Move::Withdraw, 1000)),
            ("clif_parse_MemorialDungeonCommand", MEMORIAL_COMMAND, instance_destroy_request()),
        ] {
            let (tid, parsed) = table().parsed_by_handler(handler).expect(handler);
            assert_eq!((tid, parsed.len), (id, WireLen::Fixed(raw.len())), "{handler}");
        }
        assert_eq!(move_request(2_000_000, Move::Deposit, 1000), vec![0xa7, 0x09, 0x80, 0x84, 0x1e, 0x00, 0xe8, 0x03, 0, 0]);
        assert_eq!(instance_destroy_request(), vec![0xcf, 0x02, 3, 0, 0, 0]);
        for id in [OPENED, CLOSED, BALANCE, DEPOSITED, WITHDRAWN] {
            assert!(table().sent_len(id).is_some(), "{id:#06x}");
        }
    }

    #[test]
    fn answers_are_framed_and_read() {
        let mut buf = vec![0xb7, 0x09, 0, 0];
        buf.extend([0xa6, 0x09]);
        buf.extend(5_000i64.to_le_bytes());
        buf.extend([0, 0]);
        buf.extend([0xa8, 0x09, 0, 0]);
        buf.extend(6_000i64.to_le_bytes());
        buf.extend(3_321i32.to_le_bytes());
        buf.extend([0xaa, 0x09, 1, 0]);
        buf.extend(6_000i64.to_le_bytes());
        buf.extend(3_321i32.to_le_bytes());
        buf.extend([0xb9, 0x09, 0, 0]);
        let packets = Connection::drain_for_test(&mut buf, 20250716);
        assert_eq!(packets.len(), 5);
        let news: Vec<GameEvent> = packets.iter().flat_map(|p| dispatch_packet(&**p)).collect();
        assert!(matches!(news[0], GameEvent::Bank(BankNews::Opened)));
        assert!(matches!(news[1], GameEvent::Bank(BankNews::Balance { money: 5_000 })));
        assert!(matches!(news[2], GameEvent::Bank(BankNews::Deposited { reason: 0, money: 6_000, zeny: 3_321 })));
        assert!(matches!(news[3], GameEvent::Bank(BankNews::Withdrawn { reason: 1, money: 6_000, zeny: 3_321 })));
        assert!(matches!(news[4], GameEvent::Bank(BankNews::Closed)));
    }
}
