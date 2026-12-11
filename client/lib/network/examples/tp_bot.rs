//! tp: a headless second player for two-player tests of the game against one server (the iOS simulator's embedded
//! rAthena, or a host one). It logs in on its own account, enters the map and then does what the other player says
//! in public chat, so a scripted game run (the sim's `chat tp trade` steps) and the bot stay in step without timing.
//!
//! cargo run -p nostalre-network --example tp_bot -- [--login 127.0.0.1:6900] [--user tpbot] [--pass tpbot]
//!     [--slot 0] [--partner NAME] [--seconds 600] [--wait-server 180]
//!     [--trade ITEM:COUNT,...] [--trade-zeny Z] [--vend ITEM:COUNT:PRICE,...] [--buy ITEM:COUNT:PRICE,...]
//!     [--buy-limit Z] [--party NAME] [--say TEXT]
//!
//! At start (a GM account: `@item` and `@cart`), the `--trade` and `--vend` items are made with `@item`, a cart is
//! put on (`@cart 1`) when there is a shop to open, and the bot says `--say` (default "TPBot ready").
//!
//! Commands, said by the partner (`--partner`, any player when not given) as "tp WORD":
//! - `tp come`: walks to the cell next to the speaker;
//! - `tp trade`: asks the speaker to trade; on a yes it offers `--trade` and `--trade-zeny`;
//! - `tp vend`: opens a shop from the cart with the `--vend` items (Vending, a merchant with a cart);
//! - `tp buy`: opens a buying store wanting the `--buy` items (a Shabby license 12548, one of each wanted item and
//!   `@zeny --buy-limit` are got at start; stand 3+ cells from any NPC);
//! - `tp close`: closes the shop or the buying store;
//! - `tp party`: makes the party `--party` (when not in one) and invites the speaker;
//! - `tp leave`: leaves the party;
//! - `tp lock`: locks the bot's offer now (otherwise it locks when the partner has locked);
//! - `tp cancel`: cancels the trade;
//! - `tp bye`: logs out (the bot also stops after `--seconds`).
//!
//! Answered by itself: a trade request (accepted, then the same offer), a party invitation (accepted). A trade is
//! locked once the partner locks, then confirmed ("Trade"): it completes when the partner confirms too.
//!
//! Every step and what the server answered is printed as "tp: ..." lines with the seconds since the start, for the
//! evidence logs. Exits 0 after `tp bye` or the time, 1 when it never reached the map.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use models::enums::skill_enums::SkillEnum;
use nostalre_game::event::GameEvent;
use nostalre_network::connection::Connection;
use nostalre_network::handler::dispatch_packet;
use nostalre_network::session::Session;
use nostalre_network::{
    build_char_enter_packet, build_login_packet, build_map_loaded_packet,
    build_request_move_packet, build_select_char_packet, build_zone_enter_packet, ip_u32_to_string,
    sender,
};

/// rAthena's trade answer (0x00e6 sent, 0x01f5 back): accepted
const TRADE_ACCEPTED: u8 = 3;
/// 0x00ec: the partner, not us, locked
const PARTNER: u8 = 1;
/// The zeny's index in 0x00e8
const ZENY_INDEX: u16 = 0;
/// Shabby Purchase Street Stall License: used from the bag it opens a buying store's setup (2 items) without the
/// skill (6377, the Bulk Buyer Shop License, is only ALL_BUYING_STORE's cost and does nothing used on its own: bs)
const BUYING_LICENSE: u32 = 12548;

struct Args {
    login: String,
    user: String,
    pass: String,
    slot: u8,
    partner: Option<String>,
    seconds: u64,
    wait_server: u64,
    trade: Vec<(u32, u32)>,
    trade_zeny: i32,
    vend: Vec<(u32, u32, i32)>,
    buy: Vec<(u32, u32, i32)>,
    buy_limit: i32,
    party: String,
    say: String,
}

fn list(value: &str) -> Vec<Vec<i64>> {
    value
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|entry| {
            entry
                .split(':')
                .map(|n| n.parse().unwrap_or_else(|_| panic!("a number in {entry}")))
                .collect()
        })
        .collect()
}

fn args() -> Args {
    let mut a = Args {
        login: "127.0.0.1:6900".into(),
        user: "tpbot".into(),
        pass: "tpbot".into(),
        slot: 0,
        partner: None,
        seconds: 600,
        wait_server: 180,
        trade: Vec::new(),
        trade_zeny: 0,
        vend: Vec::new(),
        buy: Vec::new(),
        buy_limit: 0,
        party: "TPParty".into(),
        say: "TPBot ready".into(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--login" => a.login = value(),
            "--user" => a.user = value(),
            "--pass" => a.pass = value(),
            "--slot" => a.slot = value().parse().expect("slot"),
            "--partner" => a.partner = Some(value()),
            "--seconds" => a.seconds = value().parse().expect("seconds"),
            "--wait-server" => a.wait_server = value().parse().expect("seconds"),
            "--trade" => {
                a.trade = list(&value())
                    .iter()
                    .map(|v| (v[0] as u32, v[1] as u32))
                    .collect()
            }
            "--trade-zeny" => a.trade_zeny = value().parse().expect("zeny"),
            "--vend" => {
                a.vend = list(&value())
                    .iter()
                    .map(|v| (v[0] as u32, v[1] as u32, v[2] as i32))
                    .collect()
            }
            "--buy" => {
                a.buy = list(&value())
                    .iter()
                    .map(|v| (v[0] as u32, v[1] as u32, v[2] as i32))
                    .collect()
            }
            "--buy-limit" => a.buy_limit = value().parse().expect("zeny"),
            "--party" => a.party = value(),
            "--say" => a.say = value(),
            other => panic!("unknown argument {other}"),
        }
    }
    a
}

/// The trade under way
#[derive(Default)]
struct Trade {
    active: bool,
    filled: bool,
    locked: bool,
    partner_locked: bool,
    confirmed: bool,
}

struct Bot {
    conn: Connection,
    pv: u32,
    closed: bool,
    last_sent: Instant,
    started: Instant,
    name: String,
    aid: u32,
    /// Players in sight: account id -> (name when known, cell)
    players: BTreeMap<u32, (String, (u16, u16))>,
    /// Inventory indices of items made at the start, by item id
    bag: BTreeMap<u32, u16>,
    /// Cart indices, by item id
    cart: BTreeMap<u32, u16>,
    trade: Trade,
    in_party: bool,
    vending: bool,
    zeny: i64,
    quit: bool,
}

impl Bot {
    fn log(&self, text: &str) {
        println!("[{:7.2}] tp: {text}", self.started.elapsed().as_secs_f32());
    }

    async fn send(&mut self, data: Vec<u8>) {
        if self.closed {
            return;
        }
        if let Err(e) = self.conn.send_packet(&data, self.pv).await {
            self.log(&format!("send failed: {e:?}"));
            self.closed = true;
        }
        self.last_sent = Instant::now();
    }

    async fn say(&mut self, text: &str) {
        let line = format!("{} : {text}", self.name);
        self.send(sender::build_chat_packet(&line, self.pv)).await;
    }

    /// Reads packets for up to `within`; every event goes through `want` (the first it picks is returned).
    async fn read<T>(
        &mut self,
        within: Duration,
        mut want: impl FnMut(&GameEvent) -> Option<T>,
    ) -> (Vec<GameEvent>, Option<T>) {
        let mut all = Vec::new();
        let deadline = Instant::now() + within;
        loop {
            if self.closed {
                return (all, None);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return (all, None);
            }
            let Ok(read) = tokio::time::timeout(left, self.conn.recv_packets(self.pv)).await else {
                return (all, None);
            };
            let packets = match read {
                Ok(p) => p,
                Err(e) => {
                    self.log(&format!("connection ended: {e:?}"));
                    self.closed = true;
                    return (all, None);
                }
            };
            let mut found = None;
            for packet in &packets {
                let events = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    dispatch_packet(packet.as_ref())
                }))
                .unwrap_or_default();
                for e in events {
                    if std::env::var("TP_DEBUG").is_ok_and(|v| v == "1") {
                        println!("[{:7.2}] tp: debug {e:?}", self.started.elapsed().as_secs_f32());
                    }
                    if found.is_none() {
                        found = want(&e);
                    }
                    all.push(e);
                }
            }
            if found.is_some() {
                return (all, found);
            }
        }
    }

    /// Sends `packet`, then reads (noting every event) until `want` picks one or `secs` pass
    async fn request<T>(
        &mut self,
        packet: Vec<u8>,
        secs: u64,
        what: &str,
        want: impl FnMut(&GameEvent) -> Option<T>,
    ) -> Option<T> {
        self.send(packet).await;
        let (events, found) = self.read(Duration::from_secs(secs), want).await;
        for e in &events {
            self.note(e);
        }
        if found.is_none() {
            self.log(&format!("no {what}"));
        }
        found
    }

    /// `@item ITEM COUNT`: the inventory index it lands on
    async fn make_item(&mut self, item: u32, count: u32) -> Option<u16> {
        let gm = sender::build_chat_packet(&format!("{} : @item {item} {count}", self.name), self.pv);
        let index = self
            .request(gm, 5, &format!("item {item}"), |e| match e {
                GameEvent::InventoryItemPickup { index, item_id, .. } if *item_id == item => {
                    Some(*index)
                }
                _ => None,
            })
            .await?;
        self.bag.insert(item, index);
        Some(index)
    }

    /// Keeps what the commands need (players in sight, the trade's state) and prints what matters
    fn note(&mut self, e: &GameEvent) {
        match e {
            GameEvent::EntitySpawned { gid, x, y, job, .. } if *job < 1000 || *job >= 4000 => {
                let entry = self.players.entry(*gid).or_default();
                entry.1 = (*x, *y);
            }
            GameEvent::EntityMoved {
                gid, dest_x, dest_y, ..
            } => {
                if let Some(p) = self.players.get_mut(gid) {
                    p.1 = (*dest_x, *dest_y);
                }
            }
            GameEvent::EntityNameReceived { gid, name, .. } => {
                if let Some(p) = self.players.get_mut(gid) {
                    p.0 = name.clone();
                }
            }
            GameEvent::ExchangeItemAdded { item_id, count, .. } => {
                let what = if *item_id == 0 {
                    format!("{count} zeny")
                } else {
                    format!("item {item_id} x{count}")
                };
                self.log(&format!("trade: the partner offers {what}"));
            }
            GameEvent::ExchangeAddResult { index, result } => {
                self.log(&format!("trade: our index {index} added, result {result}"));
            }
            GameEvent::ExchangeConcluded { who } => {
                if *who == PARTNER {
                    self.trade.partner_locked = true;
                    self.log("trade: the partner locked the offer");
                } else {
                    self.trade.locked = true;
                    self.log("trade: our offer locked");
                }
            }
            GameEvent::ExchangeCanceled => {
                self.log("trade: cancelled");
                self.trade = Trade::default();
            }
            GameEvent::ExchangeCompleted { result } => {
                self.log(&format!("trade: completed, result {result}"));
                self.trade = Trade::default();
            }
            GameEvent::PartyCreateResult { result } => {
                self.log(&format!("party: created, result {result}"));
                self.in_party |= *result == 0;
            }
            GameEvent::PartyMemberList { name, members } => {
                let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
                self.log(&format!("party: {name}: {names:?}"));
                self.in_party = members.iter().any(|m| m.aid == self.aid);
            }
            GameEvent::PartyMemberAdded { name, .. } => {
                self.log(&format!("party: {name} joined"));
            }
            GameEvent::PartyInviteResult { name, answer } => {
                self.log(&format!("party: invite to {name}, answer {answer}"));
            }
            GameEvent::OpenVendingSetup { max_items } => {
                self.log(&format!("vending: setup, {max_items} items at most"));
            }
            GameEvent::VendingOpenResult { result } => {
                self.log(&format!("vending: open result {result}"));
            }
            GameEvent::VendingOwnStock { items } => {
                self.vending = true;
                let stock: Vec<String> = items
                    .iter()
                    .map(|i| format!("{} x{} at {}z", i.item_id, i.amount, i.price))
                    .collect();
                self.log(&format!("vending: shop open: {stock:?}"));
            }
            GameEvent::VendingStockDecrement { index, count } => {
                self.log(&format!("vending: sold {count} of cart index {index}"));
            }
            GameEvent::BuyingStoreBought {
                item_id,
                amount,
                zeny,
                zeny_limit,
                ..
            } => {
                self.log(&format!(
                    "buying store: bought item {item_id} x{amount} for {zeny}z, {zeny_limit}z left"
                ));
            }
            GameEvent::BuyingStoreClosedByServer { result } => {
                self.vending = false;
                self.log(&format!("buying store: closed by the server ({result})"));
            }
            GameEvent::ParameterChanged { var_id: 20, value } => {
                // SP_ZENY
                self.zeny = *value as i64;
                self.log(&format!("zeny now {value}"));
            }
            GameEvent::ChatMessage { message, .. } => {
                self.log(&format!("heard \"{message}\""));
            }
            GameEvent::WhisperReceived { .. } => self.log(&format!("{e:?}")),
            _ => {
                let text = format!("{e:?}");
                if text.starts_with("Party") && !text.starts_with("PartyMemberHp") {
                    self.log(&format!("event {text}"));
                }
            }
        }
    }

    /// The command in a chat line from the partner ("Name : tp WORD"): the speaker's account and the word
    fn command(&self, gid: u32, message: &str, partner: Option<&str>) -> Option<(u32, String)> {
        let (who, text) = message.split_once(" : ")?;
        if who == self.name || partner.is_some_and(|p| p != who) {
            return None;
        }
        let word = text.trim().strip_prefix("tp ")?;
        Some((gid, word.trim().to_string()))
    }

    async fn fill_trade(&mut self, a: &Args) {
        if self.trade.filled {
            return;
        }
        self.trade.filled = true;
        for (item, count) in a.trade.clone() {
            let Some(index) = self.bag.get(&item).copied() else {
                self.log(&format!("trade: no item {item} in the bag"));
                continue;
            };
            self.send(sender::build_add_exchange_item_packet(index, count as i32, self.pv))
                .await;
            self.log(&format!("trade: offering item {item} x{count} (index {index})"));
            self.pump(Duration::from_millis(400)).await;
        }
        if a.trade_zeny > 0 {
            self.send(sender::build_add_exchange_item_packet(ZENY_INDEX, a.trade_zeny, self.pv))
                .await;
            self.log(&format!("trade: offering {} zeny", a.trade_zeny));
            self.pump(Duration::from_millis(400)).await;
        }
    }

    async fn lock_and_confirm(&mut self) {
        if !self.trade.locked {
            self.send(sender::build_conclude_exchange_item_packet(self.pv)).await;
            self.log("trade: locking our offer");
            self.pump(Duration::from_millis(600)).await;
        }
        if self.trade.locked && self.trade.partner_locked && !self.trade.confirmed {
            self.trade.confirmed = true;
            self.send(sender::build_exec_exchange_item_packet(self.pv)).await;
            self.log("trade: pressed Trade (waits for the partner's)");
        }
    }

    /// One read of the server, every event noted and the automatic answers sent
    async fn pump(&mut self, within: Duration) -> Vec<GameEvent> {
        let (events, _) = self.read(within, |_| None::<()>).await;
        for e in &events {
            self.note(e);
        }
        events
    }

    async fn walk_next_to(&mut self, aid: u32) {
        let Some((_, (x, y))) = self.players.get(&aid).cloned() else {
            self.log("come: the speaker is not in sight");
            return;
        };
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
            let (tx, ty) = ((x as i32 + dx) as u16, (y as i32 + dy) as u16);
            let walked = self
                .request(build_request_move_packet(tx, ty, self.pv), 3, "walk answer", |e| {
                    matches!(e, GameEvent::PlayerMoved { .. }).then_some(())
                })
                .await;
            if walked.is_some() {
                self.log(&format!("come: walking to {tx},{ty} beside {x},{y}"));
                return;
            }
        }
    }

    async fn open_shop(&mut self, a: &Args) {
        let mut stock = Vec::new();
        for (item, count, price) in a.vend.clone() {
            let Some(index) = self.bag.get(&item).copied() else {
                continue;
            };
            let to_cart = sender::build_move_item_body_to_cart_packet(index, count as i16, self.pv);
            let cart_index = self
                .request(to_cart, 5, "cart item", |e| match e {
                    GameEvent::CartItemAdded { index, item_id, .. } if *item_id == item => {
                        Some(*index)
                    }
                    _ => None,
                })
                .await;
            if let Some(ci) = cart_index {
                self.cart.insert(item, ci);
                stock.push((ci as i16, count as i16, price));
            }
        }
        let cast = sender::build_use_skill_packet(SkillEnum::McVending, 10, self.aid, self.pv);
        let setup = self
            .request(cast, 5, "vending setup", |e| match e {
                GameEvent::OpenVendingSetup { .. } => Some(Ok(())),
                GameEvent::SkillFailed { cause, .. } => Some(Err(*cause)),
                _ => None,
            })
            .await;
        match setup {
            Some(Ok(())) => {}
            Some(Err(cause)) => return self.log(&format!("vending: refused, cause {cause}")),
            None => return,
        }
        let open = sender::build_req_openstore2_packet("TPBot wares", &stock, self.pv);
        self.request(open, 5, "own stock", |e| {
            matches!(e, GameEvent::VendingOwnStock { .. }).then_some(())
        })
        .await;
    }

    /// The license used from the bag (0x0810, the setup), then the store asked for (0x0811) with the `--buy` items
    /// and `--buy-limit` (one of each wanted item, the zeny and the license were got at start). rAthena wants the
    /// store 3+ cells from any NPC and the wanted items flagged BuyingStore in the item db (Jellopy 909, Garlet 910)
    async fn open_buying_store(&mut self, a: &Args) {
        let Some(license) = self.bag.get(&BUYING_LICENSE).copied() else {
            return self.log("buying store: no license in the bag");
        };
        let use_license = sender::build_use_item_packet(license, self.aid, self.pv);
        let setup = self
            .request(use_license, 5, "buying store setup", |e| match e {
                GameEvent::OpenBuyingStoreSetup { slots } => Some(Ok(*slots)),
                GameEvent::SkillFailed { cause, .. } => Some(Err(*cause)),
                _ => None,
            })
            .await;
        match setup {
            Some(Ok(slots)) => self.log(&format!("buying store: setup, {slots} items at most")),
            Some(Err(cause)) => return self.log(&format!("buying store: refused, cause {cause}")),
            None => return,
        }
        let wants: Vec<(u32, u16, u32)> =
            a.buy.iter().map(|(i, c, p)| (*i, *c as u16, *p as u32)).collect();
        let open = sender::build_buying_store_open_packet("TPBot buys", a.buy_limit as u32, &wants, self.pv);
        let answer = self
            .request(open, 5, "buying store answer", |e| match e {
                GameEvent::BuyingStoreOwnList { zeny_limit, items, .. } => {
                    Some(format!("open, limit {zeny_limit}z, {} items", items.len()))
                }
                GameEvent::BuyingStoreOpenFailed { result, weight } => {
                    Some(format!("refused, result {result} (weight {weight})"))
                }
                _ => None,
            })
            .await;
        if let Some(answer) = answer {
            self.vending |= answer.starts_with("open");
            self.log(&format!("buying store: {answer}: wants {:?}", a.buy));
        }
    }

    async fn command_word(&mut self, a: &Args, speaker: u32, word: &str) {
        self.log(&format!("command \"{word}\" from account {speaker}"));
        match word {
            "come" => self.walk_next_to(speaker).await,
            "trade" => {
                self.trade = Trade::default();
                let ask = sender::build_req_exchange_item_packet(speaker, self.pv);
                let answer = self
                    .request(ask, 60, "trade answer", |e| match e {
                        GameEvent::ExchangeAckResult { result, .. } => Some(*result),
                        _ => None,
                    })
                    .await;
                self.log(&format!("trade: asked, answer {answer:?}"));
                if answer == Some(TRADE_ACCEPTED) {
                    self.trade.active = true;
                    self.fill_trade(a).await;
                }
            }
            "lock" => self.lock_and_confirm().await,
            "cancel" => {
                self.send(sender::build_cancel_exchange_item_packet(self.pv)).await;
            }
            "vend" => self.open_shop(a).await,
            "buy" => self.open_buying_store(a).await,
            "close" => {
                self.send(sender::build_req_closestore_packet(self.pv)).await;
                self.send(sender::build_buying_store_close_packet(self.pv)).await;
                self.vending = false;
                self.log("closed the shop / buying store");
            }
            "party" => {
                if !self.in_party {
                    let make = sender::build_make_party2_packet(&a.party, 1, 0, self.pv);
                    self.request(make, 5, "party made", |e| match e {
                        GameEvent::PartyCreateResult { result } => Some(*result),
                        _ => None,
                    })
                    .await;
                }
                let name = self
                    .players
                    .get(&speaker)
                    .map(|p| p.0.clone())
                    .filter(|n| !n.is_empty())
                    .or_else(|| a.partner.clone())
                    .unwrap_or_default();
                self.send(sender::build_party_invite_by_name_packet(&name, self.pv)).await;
                self.log(&format!("party: invited {name}"));
            }
            "leave" => {
                self.send(sender::build_leave_party_packet(self.pv)).await;
                self.in_party = false;
                self.log("party: left");
            }
            "bye" => self.quit = true,
            other => self.log(&format!("unknown command {other}")),
        }
    }

    /// The bot's life on the map: answers, commands, keep-alive
    async fn serve(&mut self, a: &Args) {
        let end = Instant::now() + Duration::from_secs(a.seconds);
        while !self.quit && !self.closed && Instant::now() < end {
            if self.last_sent.elapsed() >= Duration::from_secs(10) {
                let tick = self.started.elapsed().as_millis() as u32;
                self.send(sender::build_request_time_packet(tick, self.pv)).await;
            }
            let events = self.pump(Duration::from_millis(300)).await;
            for e in events {
                match e {
                    GameEvent::ChatMessage { gid, message } => {
                        if let Some((speaker, word)) =
                            self.command(gid, &message, a.partner.as_deref())
                        {
                            if let Some(name) = message.split_once(" : ").map(|(n, _)| n) {
                                let entry = self.players.entry(speaker).or_default();
                                entry.0 = name.to_string();
                            }
                            self.command_word(a, speaker, &word).await;
                        }
                    }
                    GameEvent::ExchangeRequested { name, gid, .. } => {
                        self.log(&format!("trade: {name} (account {gid}) asks to trade: accepting"));
                        self.trade = Trade {
                            active: true,
                            ..Trade::default()
                        };
                        self.send(sender::build_ack_exchange_item_packet(TRADE_ACCEPTED, self.pv))
                            .await;
                        self.pump(Duration::from_millis(500)).await;
                        self.fill_trade(a).await;
                    }
                    GameEvent::ExchangeConcluded { who: PARTNER } => {
                        self.lock_and_confirm().await;
                    }
                    GameEvent::ExchangeConcluded { .. } => {
                        if self.trade.partner_locked {
                            self.lock_and_confirm().await;
                        }
                    }
                    GameEvent::PartyInviteReceived {
                        party_grid,
                        party_name,
                    } => {
                        self.log(&format!("party: invited to {party_name}: accepting"));
                        self.send(sender::build_join_party_reply_packet(party_grid, true, self.pv))
                            .await;
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn connect(addr: &str, expect_aid: bool, wait: u64) -> Connection {
    let deadline = Instant::now() + Duration::from_secs(wait);
    loop {
        match Connection::connect(addr, expect_aid).await {
            Ok(c) => return c,
            Err(e) if Instant::now() < deadline => {
                let _ = e;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            Err(e) => {
                println!("tp: connect {addr}: {e}");
                std::process::exit(1);
            }
        }
    }
}

/// Logs in through the login and char servers and enters the map: the bot on the map, its name
async fn enter(a: &Args, started: Instant) -> Result<Bot, String> {
    let pv = nostalre_network::rathena_table::PACKETVER;
    let mut bot = Bot {
        conn: connect(&a.login, false, a.wait_server).await,
        pv,
        closed: false,
        last_sent: Instant::now(),
        started,
        name: String::new(),
        aid: 0,
        players: BTreeMap::new(),
        bag: BTreeMap::new(),
        cart: BTreeMap::new(),
        trade: Trade::default(),
        in_party: false,
        vending: false,
        zeny: 0,
        quit: false,
    };
    // the login server takes a moment after it listens before the account database is open: ask again
    let mut accepted = None;
    for _ in 0..30 {
        bot.send(build_login_packet(&a.user, &a.pass, pv)).await;
        let (_, found) = bot
            .read(Duration::from_secs(5), |e| match e {
                GameEvent::LoginAccepted {
                    account_id,
                    login_id1,
                    login_id2,
                    sex,
                    servers,
                    ..
                } => Some(Ok((*account_id, *login_id1, *login_id2, *sex, servers.clone()))),
                GameEvent::LoginRefused { error_code } => Some(Err(*error_code)),
                _ => None,
            })
            .await;
        match found {
            Some(Ok(v)) => {
                accepted = Some(v);
                break;
            }
            Some(Err(code)) => return Err(format!("login refused ({code})")),
            None => {
                bot.conn = connect(&a.login, false, a.wait_server).await;
                bot.closed = false;
            }
        }
    }
    let (account_id, id1, id2, sex, servers) = accepted.ok_or("no login reply")?;
    bot.aid = account_id;
    bot.log(&format!("login: account {account_id}"));
    let mut session = Session::new(pv);
    session.store_login(account_id, id1, id2, sex);
    let server = servers.first().ok_or("no char server")?;
    let addr = format!("{}:{}", ip_u32_to_string(server.ip), server.port);
    bot.conn = connect(&addr, true, 30).await;
    bot.send(build_char_enter_packet(&session)).await;
    let (_, chars) = bot
        .read(Duration::from_secs(10), |e| match e {
            GameEvent::CharacterListReceived { characters } => Some(characters.clone()),
            _ => None,
        })
        .await;
    let chars = chars.ok_or("no character list")?;
    let me = chars
        .iter()
        .find(|c| c.slot == a.slot as i8)
        .ok_or_else(|| format!("no character in slot {}", a.slot))?;
    bot.name = me.name.clone();
    bot.log(&format!(
        "character {} (class {}, lv {}) on {}",
        me.name, me.class, me.base_level, me.map
    ));
    bot.send(build_select_char_packet(a.slot, pv)).await;
    // short: without a map server yet the char server says nothing, and the whole login is tried again
    let (_, zone) = bot
        .read(Duration::from_secs(4), |e| match e {
            GameEvent::ZoneServerConnectInfo {
                char_id,
                map_name,
                ip,
                port,
            } => Some((*char_id, map_name.clone(), *ip, *port)),
            _ => None,
        })
        .await;
    let (char_id, map, ip, port) = zone.ok_or("no map server handoff")?;
    session.store_zone_info(char_id, map);
    bot.conn = connect(&format!("{}:{port}", ip_u32_to_string(ip)), true, 30).await;
    bot.send(build_zone_enter_packet(&session)).await;
    let (events, entered) = bot
        .read(Duration::from_secs(10), |e| match e {
            GameEvent::MapEntered { x, y, .. } => Some((*x, *y)),
            _ => None,
        })
        .await;
    for e in &events {
        bot.note(e);
    }
    let (x, y) = entered.ok_or("no map entry")?;
    bot.send(build_map_loaded_packet(pv)).await;
    bot.log(&format!("on the map at {x},{y}"));
    bot.pump(Duration::from_secs(1)).await;
    Ok(bot)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a = args();
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "error".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let started = Instant::now();
    // the in-app servers come up one after the other: the char server can list characters before the map server
    // has joined it (no handoff then), so the whole login is tried again until --wait-server runs out
    let give_up = started + Duration::from_secs(a.wait_server);
    let mut bot = loop {
        match enter(&a, started).await {
            Ok(bot) => break bot,
            Err(e) if Instant::now() < give_up => {
                println!("[{:7.2}] tp: {e}, trying again", started.elapsed().as_secs_f32());
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(e) => {
                println!("tp: FAILED: {e}");
                std::process::exit(1);
            }
        }
    };
    // the wares: made with @item, the shop's in a cart
    let mut wanted: Vec<(u32, u32)> = a.trade.clone();
    wanted.extend(a.vend.iter().map(|(i, c, _)| (*i, *c)));
    if !a.buy.is_empty() {
        wanted.push((BUYING_LICENSE, 1));
        // rAthena opens a buying store only for items carried, and a limit no more than the zeny carried
        wanted.extend(a.buy.iter().map(|(i, _, _)| (*i, 1)));
        let zeny = sender::build_chat_packet(&format!("{} : @zeny {}", bot.name, a.buy_limit), bot.pv);
        bot.send(zeny).await;
        bot.pump(Duration::from_secs(1)).await;
    }
    if !a.vend.is_empty() {
        let cart = sender::build_chat_packet(&format!("{} : @cart 1", bot.name), bot.pv);
        bot.send(cart).await;
        bot.pump(Duration::from_secs(1)).await;
    }
    for (item, count) in wanted {
        match bot.make_item(item, count).await {
            Some(index) => bot.log(&format!("item {item} x{count} at index {index}")),
            None => bot.log(&format!("item {item} not made")),
        }
    }
    let say = a.say.clone();
    bot.say(&say).await;
    bot.log("ready");
    bot.serve(&a).await;
    if bot.vending {
        bot.send(sender::build_req_closestore_packet(bot.pv)).await;
        bot.send(sender::build_buying_store_close_packet(bot.pv)).await;
    }
    bot.log(&format!("done (zeny {})", bot.zeny));
}
