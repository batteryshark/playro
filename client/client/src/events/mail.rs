//! mC: the mailbox over RODEX (lib/network/src/rodex.rs): the server's answers into `character.mail`, the window's
//! requests onto the wire.
use crate::App;
use nostalre_game::event::GameEvent;
use nostalre_game::mail::{ComposeItem, MailEntry, MailboxMode, OpenedMail};
use nostalre_network::{
    build_rodex_add_item_packet, build_rodex_begin_write_packet, build_rodex_cancel_write_packet,
    build_rodex_check_name_packet, build_rodex_delete_packet, build_rodex_list_packet,
    build_rodex_read_packet, build_rodex_remove_item_packet, build_rodex_send_packet,
    build_rodex_take_packet,
};

impl App {
    /// The mailbox opens (the menu's Mail, @mail) or closes; opening asks for the list
    pub(super) fn handle_mail_window(&mut self, open: bool) {
        let mail = &mut self.game.character.mail;
        if open {
            let writing = mail.compose.writing;
            mail.clear();
            mail.window_open = true;
            mail.mode = MailboxMode::Inbox;
            if writing {
                self.channel
                    .send_packet(build_rodex_cancel_write_packet(self.active_packetver));
            }
            tracing::info!("mail: open, asking for the list");
            self.channel
                .send_packet(build_rodex_list_packet(self.active_packetver));
        } else {
            if mail.compose.writing {
                self.channel
                    .send_packet(build_rodex_cancel_write_packet(self.active_packetver));
            }
            mail.clear();
        }
    }

    pub(super) fn handle_mail_inbox_received(&mut self, entries: Vec<MailEntry>) {
        tracing::info!("mail: {} in the list", entries.len());
        let mail = &mut self.game.character.mail;
        if let Some(o) = &mut mail.opened {
            match entries.iter().find(|m| m.mail_id == o.mail_id) {
                Some(m) => {
                    o.title = m.title.clone();
                    o.sender = m.sender.clone();
                }
                None => {
                    mail.opened = None;
                    mail.read_open = false;
                }
            }
        }
        mail.inbox = entries;
        mail.clamp_page();
    }

    pub(super) fn handle_mail_opened(&mut self, mut opened: OpenedMail) {
        let icons: Vec<String> = opened
            .items
            .iter()
            .filter_map(|it| self.mail_item_icon(it.nameid, it.identified))
            .collect();
        if !icons.is_empty() {
            self.preload_item_icons(icons);
        }
        let state = &mut self.game.character.mail;
        if let Some(m) = state.inbox.iter_mut().find(|m| m.mail_id == opened.mail_id) {
            opened.title = m.title.clone();
            opened.sender = m.sender.clone();
            m.read = true;
        }
        tracing::info!(
            "mail: opened {} from {} ({} z, {} items)",
            opened.mail_id,
            opened.sender,
            opened.zeny,
            opened.items.len()
        );
        state.opened = Some(opened);
        state.read_open = true;
    }

    pub(super) fn handle_mail_deleted(&mut self, mail_id: u64) {
        tracing::info!("mail: deleted {mail_id}");
        let mail = &mut self.game.character.mail;
        mail.inbox.retain(|m| m.mail_id != mail_id);
        mail.clamp_page();
        if mail.opened.as_ref().is_some_and(|o| o.mail_id == mail_id) {
            mail.opened = None;
            mail.read_open = false;
        }
    }

    pub(super) fn handle_mail_take_ack(&mut self, mail_id: u64, zeny: bool, result: u8) {
        tracing::info!("mail: took the {} of {mail_id}: result {result}", if zeny { "zeny" } else { "items" });
        if result == 0 {
            if let Some(o) = &mut self.game.character.mail.opened
                && o.mail_id == mail_id
            {
                if zeny {
                    o.zeny = 0;
                } else {
                    o.items.clear();
                }
            }
            return;
        }
        let why = match (zeny, result) {
            (true, _) => "Cannot take the zeny: you would carry more than the limit.",
            (false, 2) => "Cannot take the items: not enough room or too heavy.",
            _ => "Cannot take the items.",
        };
        self.windows.chat_window.add_error(why.to_string());
    }

    pub(super) fn handle_mail_add_item_ack(&mut self, index: u16, amount: u16, result: u8) {
        tracing::info!("mail: attach {index} x{amount}: result {result}");
        let mail = &mut self.game.character.mail;
        let pending = mail.compose.pending_item.take();
        if result == 0 {
            let base = pending.filter(|p| p.inv_index == index);
            match mail.compose.items.iter_mut().find(|a| a.inv_index == index) {
                Some(a) => a.amount = u32::from(amount),
                None => {
                    let item = self.game.character.inventory.get_item(index);
                    let attach = base.unwrap_or(ComposeItem {
                        inv_index: index,
                        item_id: item.map_or(0, |i| i.item_id),
                        amount: 0,
                        identified: item.is_some_and(|i| i.is_identified),
                    });
                    mail.compose.items.push(ComposeItem {
                        amount: u32::from(amount),
                        ..attach
                    });
                }
            }
            return;
        }
        let why = match result {
            1 => "Too heavy: a letter carries up to 2,000 weight.",
            3 => "A letter carries five items at most.",
            4 => "This item cannot be sent.",
            _ => "This item cannot be attached.",
        };
        self.windows.chat_window.add_error(why.to_string());
    }

    pub(super) fn handle_mail_remove_item_ack(&mut self, index: u16, amount: u16, ok: bool) {
        tracing::info!("mail: detach {index} x{amount}: ok {ok}");
        if !ok {
            return;
        }
        let items = &mut self.game.character.mail.compose.items;
        if let Some(a) = items.iter_mut().find(|a| a.inv_index == index) {
            a.amount = a.amount.saturating_sub(u32::from(amount));
        }
        items.retain(|a| a.amount > 0);
    }

    pub(super) fn handle_mail_send_ack(&mut self, result: u8) {
        tracing::info!("mail: send result {result}");
        let mail = &mut self.game.character.mail;
        mail.send_pending = false;
        if result == 0 {
            // the server keeps the player "writing" (no walking) until told the letter is done
            mail.switch_to_inbox();
            self.channel
                .send_packet(build_rodex_cancel_write_packet(self.active_packetver));
            self.windows
                .chat_window
                .add_system("Mail sent.".to_string());
            self.channel
                .send_packet(build_rodex_list_packet(self.active_packetver));
            return;
        }
        let why = match result {
            2 => "You have sent as many letters as you can today.",
            3 => "An attachment could not be sent.",
            4 => "There is no character by that name.",
            5 => "That character does not take your mail.",
            _ => "The mail could not be sent: check the name, and the zeny for the postage.",
        };
        self.windows.chat_window.add_error(why.to_string());
        // the server took the attachments off on a failed send (the letter stays open, the text with it)
        let mail = &mut self.game.character.mail;
        mail.compose.items.clear();
        mail.compose.pending_item = None;
    }

    pub(super) fn handle_mail_unread(&mut self, unread: bool) {
        let mail = &mut self.game.character.mail;
        let was = mail.unread;
        mail.unread = unread;
        if unread && !was {
            self.windows
                .chat_window
                .add_system("You've got mail.".to_string());
        }
        // only when mail newly waits: a list the server sends answers with the icon again (a list each time would
        // loop)
        if unread && !was && mail.window_open && mail.mode == MailboxMode::Inbox {
            self.channel
                .send_packet(build_rodex_list_packet(self.active_packetver));
        }
    }

    pub(super) fn handle_mail_write_opened(&mut self, ok: bool) {
        tracing::info!("mail: writing {ok}");
        let mail = &mut self.game.character.mail;
        mail.compose.writing = ok;
        if !ok && mail.mode == MailboxMode::Compose {
            mail.switch_to_inbox();
            self.windows.chat_window.add_error(
                "You cannot write a letter now: close storage or the trade first.".to_string(),
            );
        }
    }

    pub(super) fn handle_mail_receiver(&mut self, char_id: u32, class: u16, level: u16, name: String) {
        tracing::info!("mail: receiver {name}: char {char_id}");
        let compose = &mut self.game.character.mail.compose;
        if char_id == 0 {
            compose.receiver = None;
            compose.receiver_unknown = Some(name);
        } else {
            compose.receiver_unknown = None;
            compose.receiver = Some((name, level, class));
        }
    }

    /// The window's mail requests onto the wire; false when `event` is not one
    pub(super) fn send_mail_request(&mut self, event: &GameEvent) -> bool {
        let pv = self.active_packetver;
        let packet = match event {
            GameEvent::RequestMailList => build_rodex_list_packet(pv),
            GameEvent::RequestMailOpen { mail_id, open_type } => {
                build_rodex_read_packet(*open_type, *mail_id, pv)
            }
            GameEvent::RequestMailDelete { mail_id, open_type } => {
                build_rodex_delete_packet(*open_type, *mail_id, pv)
            }
            GameEvent::RequestMailTake {
                mail_id,
                open_type,
                zeny,
            } => build_rodex_take_packet(*zeny, *open_type, *mail_id, pv),
            GameEvent::RequestMailBeginWrite { to } => build_rodex_begin_write_packet(to, pv),
            GameEvent::RequestMailCancelWrite => {
                self.game.character.mail.compose.writing = false;
                build_rodex_cancel_write_packet(pv)
            }
            GameEvent::RequestMailCheckName { name } => build_rodex_check_name_packet(name, pv),
            GameEvent::RequestMailAddItem { index, amount } => {
                build_rodex_add_item_packet(*index, *amount, pv)
            }
            GameEvent::RequestMailRemoveItem { index, amount } => {
                build_rodex_remove_item_packet(*index, *amount, pv)
            }
            GameEvent::RequestMailSend {
                to,
                title,
                body,
                zeny,
            } => {
                tracing::info!("mail: sending to {to}: {title} ({zeny} z)");
                let from = self.game.character.name.clone();
                build_rodex_send_packet(to, &from, title, body, *zeny, pv)
            }
            _ => return false,
        };
        self.channel.send_packet(packet);
        true
    }

    fn mail_item_icon(&self, nameid: u32, identified: bool) -> Option<String> {
        self.game
            .data_table
            .item_resource
            .as_ref()
            .and_then(|t| t.get_resource_name_for(nameid, identified))
            .map(|name| nostalre_resources::ui::item::icon(name))
    }
}
