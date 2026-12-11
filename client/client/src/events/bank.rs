//! bw (d57n): the bank (ZC_UI_OPEN type 0: the Rockridge Bank Clerk's `openbank`) and the memorial dungeon's
//! Destroy (0x02cf). The bank's packets are lib/network/src/bank.rs; the window lib/ui-component/src/game/bank_window.rs.

use crate::App;
use nostalre_game::bank::{BankNews, Move, refusal};
use nostalre_game::instance::is_instance_map;
use nostalre_ui_component::game::instance_card::InstanceView;
use nostalre_ui_component::helper::format::format_thousands;

impl App {
    fn account_id(&self) -> u32 {
        self.game.session.login_session.as_ref().map_or(0, |s| s.account_id)
    }

    /// ZC_UI_OPEN type 0: ask to open (the server sets its banking state and answers 0x09b7; a server with
    /// `feature.banking` off says so in the chat instead)
    pub(crate) fn bank_ui_open(&mut self) {
        tracing::info!("bank: open asked");
        self.channel.send_packet(nostalre_network::bank::open_request(self.account_id()));
    }

    pub(crate) fn bank_news(&mut self, news: BankNews) {
        tracing::info!("bank: {news:?}");
        let w = &mut self.windows.bank_window;
        match news {
            BankNews::Opened => {
                if self.windows.menu.is_open() {
                    self.windows.menu.close();
                }
                self.windows.bank_window.open();
                self.channel.send_packet(nostalre_network::bank::check_request(self.account_id()));
            }
            BankNews::Closed => {}
            BankNews::Balance { money } => w.answered(money, None),
            BankNews::Deposited { reason, money, zeny } | BankNews::Withdrawn { reason, money, zeny } => {
                let mv = if matches!(news, BankNews::Deposited { .. }) { Move::Deposit } else { Move::Withdraw };
                let words = match refusal(mv, reason) {
                    None => {
                        let before = w.balance.unwrap_or(money);
                        let moved = (money - before).abs();
                        let past = if mv == Move::Deposit { "Deposited" } else { "Withdrew" };
                        tracing::info!("bank: {past} {moved} (bank {money}, on hand {zeny})");
                        (format!("{past} {} z", format_thousands(moved)), true)
                    }
                    Some(why) => {
                        tracing::info!("bank: {} refused ({reason}): {why}", mv.verb());
                        self.windows.hud.toasts.refused(&format!("Can't {}", mv.verb().to_lowercase()), why, None);
                        (why.to_string(), false)
                    }
                };
                self.windows.bank_window.answered(money, Some(words));
            }
        }
    }

    pub(crate) fn request_bank_move(&mut self, mv: Move, zeny: i32) {
        tracing::info!("bank: {} {zeny} asked", mv.verb());
        self.channel.send_packet(nostalre_network::bank::move_request(self.account_id(), mv, zeny));
    }

    pub(crate) fn request_bank_close(&mut self) {
        tracing::info!("bank: closed");
        self.channel.send_packet(nostalre_network::bank::close_request(self.account_id()));
    }

    /// The memorial dungeon's card: opened from its strip or the menu
    pub(crate) fn open_instance_card(&mut self) {
        if !self.instance.is_active() {
            return;
        }
        tracing::info!("instance card opened");
        if self.windows.menu.is_open() {
            self.windows.menu.close();
        }
        self.feed_instance_card();
        self.windows.instance_card.open();
    }

    /// Once a frame: the card's view from the instance (None: gone, the card closes)
    pub(crate) fn feed_instance_card(&mut self) {
        let inside = self.game.session.current_map.as_deref().is_some_and(is_instance_map);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
        self.windows.instance_card.view = self.instance.strip(now, inside).map(|(name, step)| InstanceView {
            name,
            step,
            inside,
            open: self.instance.phase == Some(nostalre_game::instance::Phase::Open),
        });
        // the menu's Dungeon tile while there is one
        self.windows.menu.dungeon_tile = self.instance.is_active();
    }

    pub(crate) fn request_instance_destroy(&mut self) {
        tracing::info!("instance: destroy asked ({})", self.instance.name);
        self.channel.send_packet(nostalre_network::bank::instance_destroy_request());
    }
}
