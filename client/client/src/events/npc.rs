use crate::App;
use nostalre_game::event::{BarterItem, MarketItem};
use nostalre_game::npc_shop::ShopKind;
use nostalre_network::{
    build_barter_close_packet, build_market_close_packet, build_npc_trade_quit_packet,
};

impl App {
    pub(super) fn handle_npc_shop_buy_list(
        &mut self,
        npc_id: u32,
        items: Vec<(u32, i32, i32, u8)>,
    ) {
        // fx2 (rv2 F31/F34): the glass shop asks for a list again (its Buy | Sell tabs, after a deal) when the NPC's
        // dialog is long gone: the shop's own NPC first
        let fallback_npc_id = self.shop_npc_or_dialog();
        let icon_paths = self.windows.npc_shop.shop.apply_buy_list(
            npc_id,
            fallback_npc_id,
            items,
            &self.game.data_table,
        );
        self.npc_shop_shown(icon_paths);
        self.windows.npc_shop.list_arrived();
    }

    /// fx2: the NPC a shop list belongs to when the packet names none: the open shop's, else the dialog's
    fn shop_npc_or_dialog(&self) -> u32 {
        let shop = self.windows.npc_shop.shop.npc_id;
        let dialog = self.windows.npc_dialog.dialog.npc_id;
        if shop != 0 {
            shop
        } else if dialog != 0 {
            dialog
        } else {
            self.windows.npc_shop.deal_npc
        }
    }

    /// fx2 (rv2 F34): the glass shop's deal answered: on success a toast ("Sold 30 items · +150 z"), the sheet's own
    /// line, and the server asked for the list again (it forgets the shop after each deal), so the sheet stays open
    /// to buy or sell on; a refusal says why and closes it as before. False when no such deal was waiting
    fn deal_answered(&mut self, ok: bool) -> bool {
        let Some(deal) = self.windows.npc_shop.take_pending_deal() else {
            return false;
        };
        if !ok {
            return false;
        }
        let (title, line) = deal.toast();
        tracing::info!("shop: {title} {line}; asking for the list again");
        // fy2 (rv4 M4, S2): the glass sheet's own line says it (in green, under Basket): no toast on top of the sheet
        if !self.windows.npc_shop.touch_layout() {
            self.windows.hud.toasts.note(title, &line);
        }
        self.windows.npc_shop.deal_done(format!("{title} {line}"));
        self.channel.send_packet(nostalre_network::build_npc_deal_type_packet(deal.npc_id, deal.deal_type(), self.active_packetver));
        true
    }

    /// A market's or a barter's list names no NPC: the one the dialog was with
    pub(super) fn handle_npc_market_list(&mut self, items: &[MarketItem]) {
        let npc_id = self.windows.npc_dialog.dialog.npc_id;
        let icon_paths =
            self.windows
                .npc_shop
                .shop
                .apply_market_list(npc_id, items, &self.game.data_table);
        self.npc_shop_shown(icon_paths);
    }

    pub(super) fn handle_npc_barter_list(&mut self, extended: bool, items: Vec<BarterItem>) {
        let npc_id = self.windows.npc_dialog.dialog.npc_id;
        let icon_paths = self.windows.npc_shop.shop.apply_barter_list(
            npc_id,
            extended,
            items,
            &self.game.data_table,
        );
        self.npc_shop_shown(icon_paths);
    }

    /// A shop's list took over from the NPC's dialog
    fn npc_shop_shown(&mut self, icon_paths: Vec<String>) {
        self.windows.npc_dialog.dialog.close();
        self.preload_item_icons(icon_paths);
    }

    /// Tells the server the shop window is gone, the way its kind needs, and closes it: a market or a barter by its
    /// close request (until then the server holds the player), a buy or sell shop by 0x09d4
    pub(crate) fn close_npc_shop(&mut self) {
        let shop = &self.windows.npc_shop.shop;
        let pv = self.active_packetver;
        let packet = match (shop.kind, shop.mode) {
            (ShopKind::Market, _) => Some(build_market_close_packet(pv)),
            (ShopKind::Barter { extended }, _) => Some(build_barter_close_packet(extended, pv)),
            (ShopKind::Plain, Some(_)) => Some(build_npc_trade_quit_packet(pv)),
            (ShopKind::Plain, None) => None,
        };
        if let Some(packet) = packet {
            self.channel.send_packet(packet);
        }
        self.windows.npc_shop.close();
    }

    pub(super) fn handle_npc_shop_sell_list(&mut self, npc_id: u32, items: Vec<(i16, i32, i32)>) {
        // fx2 (rv2 F31/F34): the glass shop asks for a list again (its Buy | Sell tabs, after a deal) when the NPC's
        // dialog is long gone: the shop's own NPC first
        let fallback_npc_id = self.shop_npc_or_dialog();
        let icon_paths = self.windows.npc_shop.shop.apply_sell_list(
            npc_id,
            fallback_npc_id,
            items,
            &self.game.character.inventory,
        );
        self.npc_shop_shown(icon_paths);
        self.windows.npc_shop.list_arrived();
    }

    /// 0x00ca answers a plain shop (which then closes) and a barter (which stays open)
    pub(super) fn handle_npc_shop_buy_result(&mut self, result: u8) {
        if self.deal_answered(result == 0) {
            return;
        }
        let shop = &mut self.windows.npc_shop.shop;
        let line = if shop.is_barter() {
            shop.apply_barter_result(result)
        } else {
            shop.apply_buy_result(result)
        };
        if let Some(line) = line {
            self.add_msg_line(line, &[]);
        }
    }

    pub(super) fn handle_npc_shop_sell_result(&mut self, result: u8) {
        if self.deal_answered(result == 0) {
            return;
        }
        if let Some(line) = self.windows.npc_shop.shop.apply_sell_result(result) {
            self.add_msg_line(line, &[]);
        }
    }
}
