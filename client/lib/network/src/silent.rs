//! sx (d57m): the windows the server opened silently (docs/MISSING-WINDOWS-AUDIT.md track 3), rAthena clif.cpp at
//! 20250716:
//! - CZ_REQ_ACH_REWARD 0x0a25 `id.L`: claim an achievement's reward; ZC_REQ_ACH_REWARD_ACK 0x0a26 `result.B id.L`
//!   (the crate's struct) answers it (1 paid). A title's claim answers with the whole list (0x0a23) instead.
//! - CZ_PET_EVOLUTION 0x09fb `len.W egg.L`: evolve the pet into the one hatched from `egg`; ZC_PET_EVOLUTION_RESULT
//!   0x09fc `result.L`, framed here (the packet crate has no struct for it).
//! - The memorial dungeon's 0x02cb / 0x02cc / 0x02cd / 0x02ce (the crate's structs; the name read from the bytes).

use std::any::Any;

use nostalre_game::event::GameEvent;
use nostalre_game::instance::InstanceNews;
use packets::packets::Packet;

pub const CLAIM_REQUEST: u16 = 0x0a25;
pub const PET_EVOLUTION_REQUEST: u16 = 0x09fb;
pub const PET_EVOLUTION_RESULT: u16 = 0x09fc;

/// The answers framed by hand
pub fn is_silent(id: u16) -> bool {
    id == PET_EVOLUTION_RESULT
}

/// CZ_REQ_ACH_REWARD for `achievement_id`
pub fn claim_request(achievement_id: u32) -> Vec<u8> {
    let mut raw = CLAIM_REQUEST.to_le_bytes().to_vec();
    raw.extend(achievement_id.to_le_bytes());
    raw
}

/// CZ_PET_EVOLUTION toward the pet whose egg is `egg_id`
pub fn pet_evolution_request(egg_id: u32) -> Vec<u8> {
    let mut raw = PET_EVOLUTION_REQUEST.to_le_bytes().to_vec();
    raw.extend(8u16.to_le_bytes());
    raw.extend(egg_id.to_le_bytes());
    raw
}

fn u16_at(raw: &[u8], at: usize) -> Option<u16> {
    raw.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(raw: &[u8], at: usize) -> Option<u32> {
    raw.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The instance's name: 61 bytes from offset 2, up to the first 0
fn name_at(raw: &[u8]) -> String {
    let bytes = raw.get(2..63).unwrap_or_default();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

/// A memorial dungeon packet's news (`id` its packet id, `raw` its bytes)
pub fn instance_news(id: u16, raw: &[u8]) -> Option<InstanceNews> {
    Some(match id {
        0x02cb => InstanceNews::Queued { name: name_at(raw), place: u16_at(raw, 63)? },
        0x02cc => InstanceNews::QueueMoved { place: u16_at(raw, 2)? },
        0x02cd => InstanceNews::Info { name: name_at(raw), destroy_at: u32_at(raw, 63)?, idle_until: u32_at(raw, 67)? },
        0x02ce => InstanceNews::Notify { kind: u32_at(raw, 2)?, limit: u32_at(raw, 6)? },
        _ => return None,
    })
}

/// The events of a packet framed here
pub fn events(p: &PacketSilent) -> Vec<GameEvent> {
    match p.id {
        PET_EVOLUTION_RESULT => u32_at(&p.raw, 2).map(|result| GameEvent::PetEvolutionResult { result }).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// An answer framed by hand (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketSilent {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketSilent {
    pub fn from(buffer: &[u8]) -> Self {
        Self { id: u16::from_le_bytes([buffer[0], buffer[1]]), raw: buffer.to_vec() }
    }
}

impl Packet for PacketSilent {
    fn id(&self, _packetver: u32) -> &str {
        "0xfc09"
    }
    fn name(&self) -> &str {
        "PacketSilent"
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
    use crate::handler::dispatch_packet;
    use crate::rathena_table::{WireLen, table};

    #[test]
    fn requests_match_the_servers_table() {
        // rAthena's handler table at 20250716: 0x0a25 6 bytes, 0x09fb variable (its egg at 4)
        let (id, parsed) = table().parsed_by_handler("clif_parse_AchievementCheckReward").expect("handler");
        assert_eq!((id, parsed.len), (CLAIM_REQUEST, WireLen::Fixed(6)));
        assert_eq!(claim_request(200_005), vec![0x25, 0x0a, 0x45, 0x0d, 0x03, 0x00]);
        let (id, parsed) = table().parsed_by_handler("clif_parse_pet_evolution").expect("handler");
        assert_eq!((id, parsed.len), (PET_EVOLUTION_REQUEST, WireLen::Variable));
        assert_eq!(pet_evolution_request(9086), vec![0xfb, 0x09, 8, 0, 0x7e, 0x23, 0, 0]);
        assert_eq!(table().sent_len(PET_EVOLUTION_RESULT), Some(WireLen::Fixed(6)));
    }

    #[test]
    fn answers_are_framed_and_read() {
        // the result, 6 bytes, then a claim's answer (the crate's)
        let mut buf = vec![0xfc, 0x09, 6, 0, 0, 0];
        buf.extend([0x26, 0x0a, 1]);
        buf.extend(200_005u32.to_le_bytes());
        let packets = Connection::drain_for_test(&mut buf, 20250716);
        assert_eq!(packets.len(), 2);
        assert!(matches!(dispatch_packet(&*packets[0])[..], [GameEvent::PetEvolutionResult { result: 6 }]));
        assert!(matches!(
            dispatch_packet(&*packets[1])[..],
            [GameEvent::AchievementClaimAnswered { achievement_id: 200_005, ok: true }]
        ));
    }

    #[test]
    fn memorial_dungeon_packets_become_news() {
        let mut info = vec![0xcd, 0x02];
        let mut name = b"Endless Tower".to_vec();
        name.resize(61, 0);
        info.extend(&name);
        info.extend(1_000_000u32.to_le_bytes());
        info.extend(1_000_300u32.to_le_bytes());
        let mut queued = vec![0xcb, 0x02];
        queued.extend(&name);
        queued.extend(1u16.to_le_bytes());
        let mut buf = queued.clone();
        buf.extend([0xcc, 0x02, 0xff, 0xff]);
        buf.extend(&info);
        buf.extend([0xce, 0x02, 1, 0, 0, 0, 0, 0, 0, 0]);
        let packets = Connection::drain_for_test(&mut buf, 20250716);
        let news: Vec<GameEvent> = packets.iter().flat_map(|p| dispatch_packet(&**p)).collect();
        assert_eq!(news.len(), 4, "{news:?}");
        assert!(matches!(&news[0], GameEvent::Instance(InstanceNews::Queued { name, place: 1 }) if name == "Endless Tower"));
        assert!(matches!(&news[1], GameEvent::Instance(InstanceNews::QueueMoved { place: 0xffff })));
        assert!(matches!(&news[2], GameEvent::Instance(InstanceNews::Info { name, destroy_at: 1_000_000, idle_until: 1_000_300 }) if name == "Endless Tower"));
        assert!(matches!(&news[3], GameEvent::Instance(InstanceNews::Notify { kind: 1, limit: 0 })));
    }
}
