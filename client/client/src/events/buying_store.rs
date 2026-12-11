//! bs: the buying store's answers and requests (lib/network/src/buying_store.rs, sender.rs `build_buying_store_*`;
//! the sheets in lib/ui-component/src/game/buying_store_window.rs)

use crate::App;
use nostalre_game::entity::EntityState;
use nostalre_game::event::BuyingStoreItem;
use nostalre_network::buying_store::{buyer_closed_text, open_failed_text, sell_failed_text};
use nostalre_network::sender;
use nostalre_ui_component::game::buying_store_window::StoreRow;
use nostalre_ui_component::helper::format::format_thousands;

impl App {
    fn store_rows(&mut self, items: Vec<BuyingStoreItem>) -> Vec<StoreRow> {
        let rows: Vec<StoreRow> = items
            .into_iter()
            .map(|item| {
                let (name, icon) = self.resolve_name_icon(item.item_id, true);
                StoreRow { item, name, icon }
            })
            .collect();
        self.preload_item_icons(rows.iter().filter_map(|r| r.icon.clone()).collect());
        rows
    }

    /// 0x0810: the setup (ALL_BUYING_STORE with a license, or a license item)
    pub(crate) fn handle_open_buying_store_setup(&mut self, slots: u8) {
        self.windows.buying_store_setup_window.open(usize::from(slots));
    }

    pub(crate) fn request_open_buying_store(&mut self, name: String, zeny_limit: u32, items: Vec<(u32, u16, u32)>) {
        self.channel
            .send_packet(sender::build_buying_store_open_packet(&name, zeny_limit, &items, self.active_packetver));
        self.game.pending_casts.pending_buying_store_name = Some(name);
    }

    pub(crate) fn request_cancel_buying_store_setup(&mut self) {
        self.channel
            .send_packet(sender::build_buying_store_cancel_packet(self.active_packetver));
    }

    pub(crate) fn handle_buying_store_open_failed(&mut self, result: u16, weight: u32) {
        self.game.pending_casts.pending_buying_store_name = None;
        self.windows.chat_window.add_system(open_failed_text(result, weight));
    }

    /// 0x0813: our store is open. The sign is ours to put up: rAthena sends 0x0814 to everyone else
    pub(crate) fn handle_buying_store_own_list(&mut self, zeny_limit: u32, items: Vec<BuyingStoreItem>) {
        let name = self.game.pending_casts.pending_buying_store_name.take().unwrap_or_default();
        self.windows
            .chat_window
            .add_system(format!("Your buying store is open ({} items, up to {} z).", items.len(), format_thousands(i64::from(zeny_limit))));
        let rows = self.store_rows(items);
        self.windows.buying_store_setup_window.close();
        self.windows.my_buying_store_window.open(name.clone(), zeny_limit, rows);
        tracing::info!("buying store: open, \"{name}\", limit {zeny_limit}");
        if let Some(pid) = self.game.world.entities.player_id()
            && let Some(entity) = self.game.world.entities.get_mut(pid)
        {
            entity.vending_board = Some(name);
            entity.buying_store = true;
        }
    }

    pub(crate) fn handle_buying_store_board_shown(&mut self, aid: u32, name: String) {
        tracing::info!("buying store: sign of {aid}, \"{name}\"");
        if let Some(entity) = self.game.world.entities.get_mut(aid) {
            entity.vending_board = Some(name);
            entity.buying_store = true;
        }
    }

    pub(crate) fn handle_buying_store_board_hidden(&mut self, aid: u32) {
        self.windows.buying_store_sell_window.close_for_buyer(aid);
        if let Some(entity) = self.game.world.entities.get_mut(aid)
            && entity.buying_store
        {
            entity.vending_board = None;
            entity.buying_store = false;
            if entity.state() == EntityState::Sitting {
                entity.set_state(EntityState::Standing);
            }
        }
    }

    /// Our sign down and our sheet closed (we closed it, or the server did)
    fn take_down_own_buying_store(&mut self) {
        self.windows.my_buying_store_window.close();
        if let Some(pid) = self.game.world.entities.player_id()
            && let Some(entity) = self.game.world.entities.get_mut(pid)
            && entity.buying_store
        {
            entity.vending_board = None;
            entity.buying_store = false;
        }
    }

    pub(crate) fn close_own_buying_store(&mut self) {
        self.channel
            .send_packet(sender::build_buying_store_close_packet(self.active_packetver));
        self.take_down_own_buying_store();
        self.windows.chat_window.add_system("Your buying store is closed.".to_string());
        tracing::info!("buying store: closed");
    }

    /// Our own sign tapped: the store's sheet again
    pub(crate) fn show_own_buying_store(&mut self) {
        self.windows.my_buying_store_window.show();
    }

    pub(crate) fn request_buying_store_list(&mut self, aid: u32) {
        self.channel
            .send_packet(sender::build_buying_store_click_packet(aid, self.active_packetver));
    }

    pub(crate) fn handle_buying_store_list(&mut self, aid: u32, store_id: u32, zeny_limit: u32, items: Vec<BuyingStoreItem>) {
        let rows = self.store_rows(items);
        let title = self
            .game
            .world
            .entities
            .get(aid)
            .and_then(|e| e.vending_board.clone())
            .unwrap_or_default();
        tracing::info!("buying store: list of {aid} (store {store_id}), {} items, limit {zeny_limit}", rows.len());
        self.windows
            .buying_store_sell_window
            .open(aid, store_id, title, zeny_limit, rows);
    }

    pub(crate) fn request_sell_to_buying_store(&mut self, aid: u32, store_id: u32, items: Vec<(u16, u32, u16)>) {
        self.channel.send_packet(sender::build_buying_store_sell_packet(
            aid,
            store_id,
            &items,
            self.active_packetver,
        ));
    }

    /// 0x081a: our store closed itself
    pub(crate) fn handle_buying_store_closed_by_server(&mut self, result: u16) {
        self.take_down_own_buying_store();
        self.windows.chat_window.add_system(buyer_closed_text(result).to_string());
    }

    /// 0x09e6: a seller sold to our store
    pub(crate) fn handle_buying_store_bought(&mut self, item_id: u32, amount: u16, zeny: u32, zeny_limit: u32) {
        let name = self
            .windows
            .my_buying_store_window
            .record_purchase(item_id, amount, zeny_limit)
            .unwrap_or_else(|| self.item_name_for(item_id, true));
        self.windows.chat_window.add_system(format!(
            "Bought {name} ({amount}) for {} z.",
            format_thousands(i64::from(zeny))
        ));
    }

    /// 0x081c: we sold to a buyer (the bag's line still there to name it)
    pub(crate) fn handle_buying_store_sold(&mut self, index: u16, amount: u16, price: u32) {
        let item = self.game.character.inventory.get_item(index).map(|i| (i.item_id, i.name.clone()));
        let name = item.as_ref().map_or_else(|| "An item".to_string(), |(_, n)| n.clone());
        if let Some((item_id, _)) = item {
            self.windows.buying_store_sell_window.record_sale(item_id, amount);
        }
        self.windows.chat_window.add_system(format!(
            "{name} ({amount}) were sold at {} z.",
            format_thousands(i64::from(price))
        ));
    }

    pub(crate) fn handle_buying_store_sell_failed(&mut self, result: u16, item_id: u32) {
        let name = self.item_name_for(item_id, true);
        self.windows.chat_window.add_system(sell_failed_text(result, &name));
    }
}
