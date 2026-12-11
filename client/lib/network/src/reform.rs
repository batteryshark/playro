//! rf (d57m): the item reform and enchant windows' requests and answers (rAthena clif.cpp at 20250716). The openings
//! (0x0b8f, 0x0b9a type 10) and the closes (0x0b90, 0x0ba0) are nl's ([`crate::server_window`]); the packet crate has
//! none of the answers, so the connection frames them by hand into [`PacketReform`].
//!
//! - CZ_ITEM_REFORM 0x0b91: <box id>.L <index>.W
//! - ZC_ITEM_REFORM_ACK 0x0b92: <index>.W <result>.B (0 done; the server sends it only then)
//! - CZ_REQUEST_RANDOM_ENCHANT 0x0b9b: <table>.Q <index>.W
//! - CZ_REQUEST_PERFECT_ENCHANT 0x0b9c: <table>.Q <index>.W <enchant>.L
//! - CZ_REQUEST_UPGRADE_ENCHANT 0x0b9d: <table>.Q <index>.W <slot>.W
//! - CZ_REQUEST_RESET_ENCHANT 0x0b9e: <table>.Q <index>.W
//! - ZC_RESPONSE_ENCHANT 0x0b9f: <msg>.L <enchant>.L (MSI_ENCHANT_SUCCESS 3857 / MSI_ENCHANT_FAILED 3858)
//!
//! Grade enchant (ZC_UI_OPEN type 8; close 0x0b5c):
//! - CZ_GRADE_ENCHANT_SELECT_EQUIPMENT 0x0b59: <index>.W
//! - ZC_GRADE_ENCHANT_MATERIAL_LIST 0x0b5a: <len>.W <index>.W <chance>.L <blessing item>.L <amount>.L <max>.L
//!   <bonus>.L <protect item>.L <protect amount>.L { <item>.L <amount>.L <zeny>.L <downgrade>.L <breakable>.B }*
//! - CZ_GRADE_ENCHANT_REQUEST 0x0b5b: <index>.W <option>.L <blessing>.B <steps>.L <protect>.B
//! - ZC_GRADE_ENCHANT_ACK 0x0b5d: <index>.W <grade>.W <result>.L
//! - ZC_GRADE_ENCHANT_BROADCAST_RESULT 0x0b5e: <name>.24B <item>.L <grade>.W <status>.B (to everyone; read, unused)

use std::any::Any;

use nostalre_game::enchant::Action;
use nostalre_game::event::GameEvent;
use packets::packets::Packet;

pub const REFORM_REQUEST: u16 = 0x0b91;
pub const REFORM_RESULT: u16 = 0x0b92;
pub const ENCHANT_RANDOM: u16 = 0x0b9b;
pub const ENCHANT_PERFECT: u16 = 0x0b9c;
pub const ENCHANT_UPGRADE: u16 = 0x0b9d;
pub const ENCHANT_RESET: u16 = 0x0b9e;
pub const ENCHANT_RESULT: u16 = 0x0b9f;

/// rAthena's MSI_ENCHANT_SUCCESS (the other answer is MSI_ENCHANT_FAILED, 3858)
pub const MSI_ENCHANT_SUCCESS: u32 = 3857;

pub const GRADE_SELECT: u16 = 0x0b59;
pub const GRADE_MATERIALS: u16 = 0x0b5a;
pub const GRADE_REQUEST: u16 = 0x0b5b;
pub const GRADE_RESULT: u16 = 0x0b5d;
pub const GRADE_BROADCAST: u16 = 0x0b5e;

/// The answers framed by hand
pub const IDS: [u16; 5] = [REFORM_RESULT, ENCHANT_RESULT, GRADE_MATERIALS, GRADE_RESULT, GRADE_BROADCAST];

/// CZ_GRADE_ENCHANT_SELECT_EQUIPMENT: what the bag item `index` takes
pub fn grade_select(index: u16) -> Vec<u8> {
    let mut raw = GRADE_SELECT.to_le_bytes().to_vec();
    raw.extend(index.to_le_bytes());
    raw
}

/// CZ_GRADE_ENCHANT_REQUEST: enhance the bag item `index` with option `option` and `steps` blessing steps
pub fn grade_request(index: u16, option: u32, steps: u32) -> Vec<u8> {
    let mut raw = GRADE_REQUEST.to_le_bytes().to_vec();
    raw.extend(index.to_le_bytes());
    raw.extend(option.to_le_bytes());
    raw.push(u8::from(steps > 0));
    raw.extend(steps.to_le_bytes());
    raw.push(0);
    raw
}

/// ZC_GRADE_ENCHANT_MATERIAL_LIST read
pub fn grade_materials(raw: &[u8]) -> Option<nostalre_game::enchant::GradeMaterials> {
    use nostalre_game::enchant::{GradeMaterials, GradeOption};
    let u32_at = |at: usize| raw.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let index = i16::from_le_bytes(raw.get(4..6)?.try_into().ok()?);
    let mut m = GradeMaterials {
        index: u16::try_from(index).ok(),
        chance: u32_at(6)?,
        blessing_item: u32_at(10)?,
        blessing_amount: u32_at(14)?,
        blessing_max: u32_at(18)?,
        blessing_bonus: u32_at(22)?,
        options: Vec::new(),
    };
    let mut at = 34;
    while at + 17 <= raw.len() {
        m.options.push(GradeOption {
            item_id: u32_at(at)?,
            amount: u32_at(at + 4)?,
            zeny: u32_at(at + 8)?,
            downgrade: u32_at(at + 12)? != 0,
            breakable: raw[at + 16] != 0,
        });
        at += 17;
    }
    Some(m)
}

pub fn is_reform(id: u16) -> bool {
    IDS.contains(&id)
}

/// CZ_ITEM_REFORM: reform the bag item `index` with `box_id` (the box or the NPC's reform item)
pub fn reform_request(box_id: u32, index: u16) -> Vec<u8> {
    let mut raw = REFORM_REQUEST.to_le_bytes().to_vec();
    raw.extend(box_id.to_le_bytes());
    raw.extend(index.to_le_bytes());
    raw
}

/// The enchant window's request for the bag item `index` with the table `table`
pub fn enchant_request(table: u64, index: u16, action: Action) -> Vec<u8> {
    let id = match action {
        Action::Random => ENCHANT_RANDOM,
        Action::Perfect(_) => ENCHANT_PERFECT,
        Action::Upgrade(_) => ENCHANT_UPGRADE,
        Action::Reset => ENCHANT_RESET,
    };
    let mut raw = id.to_le_bytes().to_vec();
    raw.extend(table.to_le_bytes());
    raw.extend(index.to_le_bytes());
    match action {
        Action::Perfect(item) => raw.extend(item.to_le_bytes()),
        Action::Upgrade(slot) => raw.extend(u16::from(slot).to_le_bytes()),
        Action::Random | Action::Reset => {}
    }
    raw
}

/// The events of an answer
pub fn events(p: &PacketReform) -> Vec<GameEvent> {
    let raw = &p.raw;
    let u16_at = |at: usize| raw.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| raw.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    match p.id {
        REFORM_RESULT => match (u16_at(2), raw.get(4)) {
            (Some(index), Some(&result)) => vec![GameEvent::ItemReformResult { index, result }],
            _ => Vec::new(),
        },
        ENCHANT_RESULT => match (u32_at(2), u32_at(6)) {
            (Some(msg), Some(enchant)) => vec![GameEvent::EnchantResult { success: msg == MSI_ENCHANT_SUCCESS, enchant }],
            _ => Vec::new(),
        },
        GRADE_MATERIALS => grade_materials(raw).map(|materials| GameEvent::GradeEnchantMaterials { materials }).into_iter().collect(),
        GRADE_RESULT => match (u16_at(2), u16_at(4), u32_at(6)) {
            (Some(index), Some(grade), Some(result)) => vec![GameEvent::GradeEnchantResult {
                index,
                grade: grade as u8,
                result: nostalre_game::enchant::GradeResult::from_wire(result),
            }],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A reform or enchant answer as it came (id and bytes)
#[derive(Debug, Clone)]
pub struct PacketReform {
    pub id: u16,
    pub raw: Vec<u8>,
}

impl PacketReform {
    /// `buffer` holds one whole packet whose id [`is_reform`]
    pub fn from(buffer: &[u8]) -> Self {
        Self { id: u16::from_le_bytes([buffer[0], buffer[1]]), raw: buffer.to_vec() }
    }
}

impl Packet for PacketReform {
    fn id(&self, _packetver: u32) -> &str {
        match self.id {
            REFORM_RESULT => "0x920b",
            ENCHANT_RESULT => "0x9f0b",
            GRADE_MATERIALS => "0x5a0b",
            GRADE_RESULT => "0x5d0b",
            _ => "0x5e0b",
        }
    }
    fn name(&self) -> &str {
        "PacketReform"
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
    fn the_reform_request_is_the_servers_layout() {
        // the Thanos Upgrade Box (100817) on bag item 7
        let raw = reform_request(100817, 7);
        assert_eq!(raw, vec![0x91, 0x0b, 0xd1, 0x89, 0x01, 0x00, 7, 0]);
        let (id, parsed) = table().parsed_by_handler("clif_parse_item_reform_start").expect("handler");
        assert_eq!(id, REFORM_REQUEST);
        assert_eq!(parsed.len, WireLen::Fixed(raw.len()));
    }

    #[test]
    fn every_enchant_request_is_the_servers_layout() {
        let cases = [
            (Action::Random, "clif_parse_enchantwindow_general"),
            (Action::Perfect(310000), "clif_parse_enchantwindow_perfect"),
            (Action::Upgrade(3), "clif_parse_enchantwindow_upgrade"),
            (Action::Reset, "clif_parse_enchantwindow_reset"),
        ];
        for (action, handler) in cases {
            let raw = enchant_request(33, 9, action);
            let (id, parsed) = table().parsed_by_handler(handler).unwrap_or_else(|| panic!("{handler}"));
            assert_eq!(raw[..2], id.to_le_bytes(), "{handler}");
            assert_eq!(parsed.len, WireLen::Fixed(raw.len()), "{handler}");
            assert_eq!(&raw[2..12], &[33, 0, 0, 0, 0, 0, 0, 0, 9, 0], "{handler}");
        }
        assert_eq!(&enchant_request(33, 9, Action::Perfect(310000))[12..], &310000u32.to_le_bytes());
        assert_eq!(&enchant_request(33, 9, Action::Upgrade(3))[12..], &[3, 0]);
    }

    /// A material list as the server sends it: Glacier Helm (bag 6), 30%, a blessing of 3 dust a step (10 steps, +1%),
    /// one Topaz (may break) and five Topaz
    fn grade_list() -> Vec<u8> {
        let mut raw = vec![0x5a, 0x0b, 0, 0, 6, 0];
        for v in [30u32, 1000700, 3, 10, 1, 0, 0] {
            raw.extend(v.to_le_bytes());
        }
        for (item, amount, zeny, down, brk) in [(1000800u32, 1u32, 175000u32, 0u32, 1u8), (1000800, 5, 875000, 0, 0)] {
            for v in [item, amount, zeny, down] {
                raw.extend(v.to_le_bytes());
            }
            raw.push(brk);
        }
        let len = raw.len() as u16;
        raw[2..4].copy_from_slice(&len.to_le_bytes());
        raw
    }

    #[test]
    fn grade_enchant_is_the_servers_layout() {
        let sel = grade_select(6);
        let (id, parsed) = table().parsed_by_handler("clif_parse_enchantgrade_add").expect("handler");
        assert_eq!((sel[..2].to_vec(), parsed.len), (id.to_le_bytes().to_vec(), WireLen::Fixed(sel.len())));
        let req = grade_request(6, 1, 3);
        let (id, parsed) = table().parsed_by_handler("clif_parse_enchantgrade_start").expect("handler");
        assert_eq!((req[..2].to_vec(), parsed.len), (id.to_le_bytes().to_vec(), WireLen::Fixed(req.len())));
        assert_eq!(&req[2..], &[6, 0, 1, 0, 0, 0, 1, 3, 0, 0, 0, 0]);
        let mut buffer = grade_list();
        buffer.extend(grade_list());
        let packets = Connection::drain_for_test(&mut buffer, 20250716);
        assert_eq!(packets.len(), 2);
        let p = packets[0].as_any().downcast_ref::<PacketReform>().expect("framed");
        match &events(p)[..] {
            [GameEvent::GradeEnchantMaterials { materials }] => {
                assert_eq!((materials.index, materials.chance, materials.blessing_amount), (Some(6), 30, 3));
                assert_eq!(materials.options.len(), 2);
                assert!(materials.options[0].breakable && !materials.options[1].breakable);
                assert_eq!(materials.options[1].amount, 5);
            }
            other => panic!("{other:?}"),
        }
        // "can't be graded": index -1
        let mut none = grade_list();
        none[4..6].copy_from_slice(&(-1i16).to_le_bytes());
        assert_eq!(grade_materials(&none).unwrap().index, None);
        let ack = [0x5d, 0x0b, 6, 0, 1, 0, 0, 0, 0, 0];
        assert!(matches!(events(&PacketReform::from(&ack))[..], [GameEvent::GradeEnchantResult { index: 6, grade: 1, result: nostalre_game::enchant::GradeResult::Up }]));
    }

    #[test]
    fn every_answer_is_framed_by_the_servers_length() {
        for id in IDS {
            let len = match table().sent_len(id) {
                Some(WireLen::Fixed(len)) => len,
                Some(WireLen::Variable) => continue,
                other => panic!("0x{id:04x}: {other:?}"),
            };
            let mut raw = vec![0u8; len];
            raw[..2].copy_from_slice(&id.to_le_bytes());
            let mut buffer = raw.clone();
            buffer.extend(raw);
            let packets = Connection::drain_for_test(&mut buffer, 20250716);
            assert_eq!(packets.len(), 2, "0x{id:04x}");
            assert!(packets[0].as_any().downcast_ref::<PacketReform>().is_some(), "0x{id:04x}");
        }
    }

    #[test]
    fn the_answers_read() {
        let p = |raw: Vec<u8>| PacketReform::from(&raw);
        assert!(matches!(events(&p(vec![0x92, 0x0b, 9, 0, 0]))[..], [GameEvent::ItemReformResult { index: 9, result: 0 }]));
        let mut ok = vec![0x9f, 0x0b];
        ok.extend(MSI_ENCHANT_SUCCESS.to_le_bytes());
        ok.extend(4706u32.to_le_bytes());
        assert!(matches!(events(&p(ok))[..], [GameEvent::EnchantResult { success: true, enchant: 4706 }]));
        let mut bad = vec![0x9f, 0x0b];
        bad.extend(3858u32.to_le_bytes());
        bad.extend(0u32.to_le_bytes());
        assert!(matches!(events(&p(bad))[..], [GameEvent::EnchantResult { success: false, enchant: 0 }]));
    }
}
