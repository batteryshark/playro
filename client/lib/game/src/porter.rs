//! pk (d57l, docs/modern/pk.md in the PlayRO repo): the two bells of PlayRO's Kafra Porter Office
//! (ios/server-data/npc/custom/playro/kafra_porter.txt). The **Kafra Storage Bell** (kRO's 23648) opens the Kafra
//! storage anywhere, out of combat: the client's menu tile uses the item, the server says why when it refuses. The
//! **Tool Dealer Bell** (23647) sends a porter to town with the bag's junk: the client picks the load (its own junk
//! marks, through the sell guard below), whispers it to `NPC:PRS_Porter`, and the server takes the items, waits the
//! trip and pays what an NPC would.
//!
//! The wire (server_rules.txt's `PRS|` lines, taken out of the chat):
//! ```text
//! -> NPC:PRS_Porter  state | load#<n>#<index:amount,...> (n from 1) | go#<chunks>
//! <- PRS|p|s|<away 0/1>|<seconds left>|<zeny>|<items>|<trip seconds>
//! <- PRS|p|b|<zeny>|<items>            the porter is back, paid
//! <- PRS|p|x|<why>                     refused
//! <- PRS|p|u                           the Tool Dealer Bell rung from the bag: send the porter
//! <- PRS|k|x|<why>                     the storage bell refused
//! -> NPC:PRS_Bank    open               (kb) the bank by the storage bell
//! <- PRS|k|b|<why>                     (kb) the bell's bank refused
//! ```
use crate::item::Item;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// kRO's Kafra Storage Bell (Ragnarok Zero; unscripted in stock rAthena, PlayRO's item db import gives it its use)
pub const STORAGE_BELL: u32 = 23648;
/// kRO's Tool Dealer Bell: the porter
pub const PORTER_BELL: u32 = 23647;
/// The porter's whisper target
pub const PORTER_NPC: &str = "NPC:PRS_Porter";
/// kb: the bank by the Storage Bell (kafra_bank.txt): `open`
pub const BANK_NPC: &str = "NPC:PRS_Bank";
/// The mods (docs/SERVER-MODS.md); each has a rule of its own name (`portable_storage`, `porter`)
pub use crate::server_caps::{KAFRA_BANK, PORTABLE_STORAGE, PORTER};
/// A whisper's list part at most this long (the chat line's limit is far above)
const CHUNK: usize = 90;

/// The bag stacks the porter may take: sg's junk set (`junk::junk_set`: the player's marks and junk rules, already
/// through sg's sell guard), by bag index
pub fn junk_stacks(c: &crate::character::Character) -> HashSet<u16> {
    crate::junk::junk_set(c).into_iter().map(|l| l.index).collect()
}

/// What an NPC pays for one, with the seller's own Overcharge (rAthena pc_modifysellvalue; min_shop_sell 0)
pub fn sell_each(sell: u32, overcharge: u8) -> u32 {
    let rate = if overcharge > 0 { 5 + u32::from(overcharge) * 2 - u32::from(overcharge == 10) } else { 0 };
    if rate == 0 { sell } else { (f64::from(sell) * f64::from(100 + rate) / 100.0) as u32 }
}

/// One stack the porter takes
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Load {
    /// The wire's inventory index
    pub index: u16,
    pub item_id: u32,
    pub count: i16,
    /// Zeny for the whole stack
    pub zeny: u64,
}

/// The stacks of `take` (bag indices) the porter carries: on top of sg's guard, never a worn, refined or carded item
/// (a smith's or brewer's name is no card), a card, a bell, nor what an NPC pays nothing for or won't buy
/// (`NoSell`). `price` gives an item's sell price and NoSell.
pub fn porter_load(items: &[Item], take: &HashSet<u16>, price: impl Fn(u32) -> Option<(u32, bool)>, overcharge: u8) -> Vec<Load> {
    items
        .iter()
        .filter(|i| take.contains(&i.index) && i.count > 0)
        .filter(|i| !i.is_equipped() && i.refining_level == 0 && !i.is_card())
        .filter(|i| i.item_id != STORAGE_BELL && i.item_id != PORTER_BELL)
        .filter(|i| i.producer_char_id().is_some() || i.slot.iter().all(|&c| c == 0))
        .filter_map(|i| {
            let (sell, no_sell) = price(i.item_id)?;
            (sell > 0 && !no_sell).then(|| Load {
                index: i.index,
                item_id: i.item_id,
                count: i.count,
                zeny: u64::from(sell_each(sell, overcharge)) * i.count.max(0) as u64,
            })
        })
        .collect()
}

/// The whispers that send `load`: its chunks, then `go`
pub fn requests(load: &[Load]) -> Vec<String> {
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for l in load {
        let part = format!("{}:{}", l.index, l.count);
        if !cur.is_empty() && cur.len() + 1 + part.len() > CHUNK {
            chunks.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(',');
        }
        cur.push_str(&part);
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    let n = chunks.len();
    let mut out: Vec<String> = chunks.into_iter().enumerate().map(|(i, c)| format!("load#{}#{c}", i + 1)).collect();
    if n > 0 {
        out.push(format!("go#{n}"));
    }
    out
}

/// A porter or storage-bell line
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    State { away: bool, left: u32, zeny: u64, items: u32, trip: u32 },
    Back { zeny: u64, items: u32 },
    Refused(String),
    /// The Tool Dealer Bell rung from the bag
    Rung,
    StorageRefused(String),
    /// kb: the bell's Bank refused (`PRS|k|b|<why>`)
    BankRefused(String),
}

/// `PRS|p|..` / `PRS|k|..`; None for any other line
pub fn parse(line: &str) -> Option<Line> {
    let rest = line.strip_prefix("PRS|")?;
    let mut f = rest.splitn(3, '|');
    let (kind, tag) = (f.next()?, f.next()?);
    let tail = f.next().unwrap_or("");
    let num = |s: Option<&str>| s.and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
    match (kind, tag) {
        ("p", "s") => {
            let mut v = tail.split('|');
            let away = num(v.next()) != 0;
            let left = num(v.next()) as u32;
            let zeny = num(v.next());
            let items = num(v.next()) as u32;
            let trip = num(v.next()) as u32;
            Some(Line::State { away, left, zeny, items, trip })
        }
        ("p", "b") => {
            let mut v = tail.split('|');
            Some(Line::Back { zeny: num(v.next()), items: num(v.next()) as u32 })
        }
        ("p", "x") => Some(Line::Refused(tail.to_string())),
        ("p", "u") => Some(Line::Rung),
        ("k", "x") => Some(Line::StorageRefused(tail.to_string())),
        ("k", "b") => Some(Line::BankRefused(tail.to_string())),
        _ => None,
    }
}

/// The porter as the client knows it
#[derive(Debug, Clone, Default)]
pub struct Porter {
    /// When the porter is due back (None: at hand)
    pub back_at: Option<Instant>,
    pub zeny: u64,
    pub items: u32,
    /// The server's trip in seconds (0: not told yet)
    pub trip: u32,
    /// A send is on its way (the server's answer not in yet)
    pub sending: bool,
}

impl Porter {
    /// Takes a state or back line
    pub fn apply(&mut self, line: &Line, now: Instant) {
        match line {
            Line::State { away, left, zeny, items, trip } => {
                self.back_at = away.then(|| now + Duration::from_secs(u64::from(*left)));
                self.zeny = *zeny;
                self.items = *items;
                if *trip > 0 {
                    self.trip = *trip;
                }
                self.sending = false;
            }
            Line::Back { .. } => {
                self.back_at = None;
                self.zeny = 0;
                self.items = 0;
                self.sending = false;
            }
            Line::Refused(_) => self.sending = false,
            _ => {}
        }
    }

    /// Seconds until the porter is back (None: at hand)
    pub fn left(&self, now: Instant) -> Option<u64> {
        self.back_at.map(|at| at.saturating_duration_since(now).as_secs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::ItemType;

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            index,
            item_id,
            item_type: ItemType::Etc,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            grade: 0,
            options: Default::default(),
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: format!("#{item_id}"),
            resource_name: None,
        }
    }

    fn price(id: u32) -> Option<(u32, bool)> {
        match id {
            909 => Some((3, false)),  // Jellopy
            1201 => Some((25, false)), // Knife
            7000 => Some((0, false)),
            7001 => Some((10, true)), // NoSell
            STORAGE_BELL | PORTER_BELL => Some((1, false)),
            _ => None,
        }
    }

    #[test]
    fn the_guard_keeps_worn_refined_carded_unsellable_and_the_bells() {
        let mut worn = item(10, 1201, 1);
        worn.wear_state = 2;
        let mut refined = item(11, 1201, 1);
        refined.refining_level = 4;
        let mut carded = item(12, 1201, 1);
        carded.slot = [4001, 0, 0, 0];
        let mut forged = item(13, 1201, 1);
        forged.slot = [0x00ff, 0, 7, 0];
        let plain = item(14, 1201, 1);
        let bag = [item(2, 909, 40), worn, refined, carded, forged, plain, item(3, 7000, 5), item(4, 7001, 5), item(5, PORTER_BELL, 1), item(6, 512, 3)];
        let take: HashSet<u16> = bag.iter().map(|i| i.index).collect();
        let load = porter_load(&bag, &take, price, 0);
        let got: Vec<(u16, i16, u64)> = load.iter().map(|l| (l.index, l.count, l.zeny)).collect();
        // Jellopy, the forged (a name, no card) and the plain Knife; 512 has no price known
        assert_eq!(got, vec![(2, 40, 120), (13, 1, 25), (14, 1, 25)]);
    }

    #[test]
    fn only_the_junk_stacks_go_and_overcharge_counts_as_at_a_shop() {
        let junk: HashSet<u16> = [2].into_iter().collect();
        // Overcharge 10: +24% (pc_modifysellvalue), 1: +7%
        assert_eq!(sell_each(100, 10), 124);
        assert_eq!(sell_each(100, 1), 107);
        assert_eq!(sell_each(3, 0), 3);
        let bag = [item(2, 909, 10), item(3, 909, 7)];
        let load = porter_load(&bag, &junk, price, 10);
        assert_eq!((load.len(), load[0].index, load[0].zeny), (1, 2, 30));
    }

    #[test]
    fn a_long_load_goes_in_numbered_chunks_then_go() {
        let load: Vec<Load> = (0..30u16).map(|i| Load { index: 100 + i, item_id: 909, count: 1000, zeny: 0 }).collect();
        let r = requests(&load);
        assert!(r.len() >= 3);
        assert_eq!(r.last().unwrap(), &format!("go#{}", r.len() - 1));
        assert!(r[0].starts_with("load#1#100:1000,101:1000"));
        assert!(r.iter().all(|w| w.len() <= CHUNK + 10));
        let all: Vec<&str> = r[..r.len() - 1].iter().flat_map(|w| w.splitn(3, '#').nth(2).unwrap().split(',')).collect();
        assert_eq!(all.len(), 30);
        assert!(requests(&[]).is_empty());
    }

    #[test]
    fn the_lines_parse_and_the_state_follows() {
        let now = Instant::now();
        let mut p = Porter { sending: true, ..Porter::default() };
        let s = parse("PRS|p|s|1|40|1234|57|45").unwrap();
        assert_eq!(s, Line::State { away: true, left: 40, zeny: 1234, items: 57, trip: 45 });
        p.apply(&s, now);
        assert_eq!(p.left(now), Some(40));
        assert!(!p.sending);
        assert_eq!((p.zeny, p.items, p.trip), (1234, 57, 45));
        let b = parse("PRS|p|b|1234|57").unwrap();
        assert_eq!(b, Line::Back { zeny: 1234, items: 57 });
        p.apply(&b, now);
        assert_eq!(p.left(now), None);
        assert_eq!(parse("PRS|p|x|Nothing the porter can sell"), Some(Line::Refused("Nothing the porter can sell".into())));
        assert_eq!(parse("PRS|p|u"), Some(Line::Rung));
        assert_eq!(
            parse("PRS|k|x|In combat: Poring is after you"),
            Some(Line::StorageRefused("In combat: Poring is after you".into()))
        );
        assert_eq!(parse("PRS|k|b|Not on a PvP or WoE map"), Some(Line::BankRefused("Not on a PvP or WoE map".into())));
        assert_eq!(parse("PRS|r|porter=1"), None);
        assert_eq!(parse("hello"), None);
    }
}
