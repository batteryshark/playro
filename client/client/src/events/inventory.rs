use crate::App;
use models::enums::EnumWithNumberValue;
use models::enums::effect_id::EffectId;
use models::enums::item::ItemType;
use nostalre_game::display_name::format_equipment_display_name;
use nostalre_game::entity::Entity;
use nostalre_game::inventory::{EquipmentItemData, NormalItemData};
use nostalre_game::item::Item;
use nostalre_ui_component::Window as UiWindow;
use nostalre_ui_component::game::card_insert_dialog::{CardInsertDialog, EligibleItem};
use nostalre_ui_component::game::chat_window::ChatChannel;
use nostalre_ui_component::helper::colors::{CYAN, RED};

const BIND_ON_EQUIP_COLOR: [f32; 4] = [1.0, 1.0, 0.431, 1.0];

const MSI_ITEM_COMPOUNDING_SUCCEESS: u16 = 0x1ed;
const MSI_ITEM_COMPOUNDING_FAIL: u16 = 0x1ee;
/// "Please try again in 10 seconds.": what kRO's exe says to a refused unequip-all (0x0bae's handler 0x7f8810)
const MSG_UNEQUIP_ALL_REFUSED: u16 = 0xf74;

const MSI_CANT_GET_ITEM_BECAUSE_WEIGHT: u16 = 0x34;
const MSI_CANT_GET_ITEM: u16 = 0x35;
const MSI_CANT_GET_ITEM_BECAUSE_COUNT: u16 = 0xdc;
const MSI_CANT_GET_ITEM_OVERCOUNT_ONEITEM: u16 = 0x117;

fn pickup_failure_notice(result: u8) -> Option<(u16, [f32; 4])> {
    match result {
        1 | 6 => Some((MSI_CANT_GET_ITEM, RED)),
        2 => Some((MSI_CANT_GET_ITEM_BECAUSE_WEIGHT, RED)),
        4 => Some((MSI_CANT_GET_ITEM_BECAUSE_COUNT, RED)),
        5 => Some((MSI_CANT_GET_ITEM_OVERCOUNT_ONEITEM, RED)),
        _ => None,
    }
}

impl App {
    pub(crate) fn item_is_book(&self, item_id: u32) -> bool {
        self.grf
            .as_ref()
            .map(|g| g.file_exists(&nostalre_resources::table::book(item_id)))
            .unwrap_or(false)
    }

    pub(super) fn handle_inventory_normal_items(&mut self, items: Vec<NormalItemData>) {
        let icon_paths = self
            .game
            .character
            .inventory
            .apply_normal_items(items, &self.game.data_table);
        self.preload_item_icons(icon_paths);
    }

    pub(super) fn handle_inventory_equipment_items(&mut self, items: Vec<EquipmentItemData>) {
        let icon_paths = self
            .game
            .character
            .inventory
            .apply_equipment_items(items, &self.game.data_table);
        self.preload_item_icons(icon_paths);
        self.refresh_player_hand_look();
    }

    /// The server sends the weapon look before the equipment list, so an off-hand
    /// weapon can only be told apart from a shield once the list has landed.
    fn refresh_player_hand_look(&mut self) {
        let Some(player_id) = self.game.world.entities.player_id() else {
            return;
        };
        let (weapon, shield) = self.game.character.resolve_hand_look();
        let weapon_look = self.game.character.hand_look.0;
        let changed = match self.game.world.entities.get_mut(player_id) {
            Some(entity)
                if entity.weapon != weapon
                    || entity.weapon_look != weapon_look
                    || entity.shield != shield =>
            {
                entity.weapon = weapon;
                entity.weapon_look = weapon_look;
                entity.shield = shield;
                true
            }
            _ => false,
        };
        if changed {
            self.reload_player_sprite(player_id);
        }
    }

    pub(super) fn handle_cart_normal_items(&mut self, items: Vec<NormalItemData>) {
        let icon_paths = self
            .game
            .character
            .cart
            .apply_normal_items(items, &self.game.data_table);
        self.preload_item_icons(icon_paths);
    }

    pub(super) fn handle_cart_equipment_items(&mut self, items: Vec<EquipmentItemData>) {
        let icon_paths = self
            .game
            .character
            .cart
            .apply_equipment_items(items, &self.game.data_table);
        self.preload_item_icons(icon_paths);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_cart_item_added(
        &mut self,
        index: u16,
        item_id: u32,
        count: i16,
        item_type: u8,
        is_identified: bool,
        is_damaged: bool,
        refining_level: u8,
        slot: [u32; 4],
    ) {
        let resolved_type = if item_type != 0 {
            ItemType::from_value(item_type as usize)
        } else {
            self.game
                .character
                .inventory
                .all_items()
                .iter()
                .find(|i| i.item_id == item_id)
                .map(|i| i.item_type)
                .unwrap_or(ItemType::from_value(item_type as usize))
        };
        let name = self.item_name_for(item_id, is_identified);
        // pB2: a toast ("Added to cart  Red Potion × 3")
        self.windows.hud.toasts.carted(&name, count.max(0) as u32);
        let resource_name = self.game.data_table.item_resource.as_ref().and_then(|t| {
            t.get_resource_name_for(item_id, is_identified)
                .map(|s| s.to_string())
        });
        self.game.character.cart.add_item(Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: resolved_type,
            count,
            is_identified,
            is_damaged,
            refining_level,
            slot,
            location: 0,
            wear_state: 0,
            name,
            resource_name,
        });
        let icon_path = self
            .game
            .character
            .cart
            .get_item(index)
            .and_then(|item| item.icon_path());
        if let Some(path) = icon_path {
            self.preload_item_icons(vec![path]);
        }
    }

    pub(super) fn handle_cart_item_removed(&mut self, index: u16, count: i16) {
        self.game.character.cart.subtract_item_count(index, count);
    }

    pub(super) fn handle_cart_count_info(
        &mut self,
        cur_weight: i32,
        max_weight: i32,
        cur_count: i16,
        max_count: i16,
    ) {
        self.game
            .character
            .cart
            .set_count_info(cur_weight, max_weight, cur_count, max_count);
    }

    pub(super) fn handle_cart_off(&mut self) {
        self.game.character.cart.clear();
        self.game.character.cart.close();
        self.game.character.cart_design = None;
        if let Some(player_gid) = self.game.world.entities.player_id() {
            if let Some(player) = self.game.world.entities.get_mut(player_gid) {
                player.cart_type = None;
            }
            self.despawn_cart_visual(player_gid);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_inventory_item_pickup(
        &mut self,
        index: u16,
        item_id: u32,
        count: u16,
        item_type: u8,
        is_identified: bool,
        is_damaged: bool,
        refining_level: u8,
        grade: u8,
        options: [nostalre_game::item::ItemOption; 5],
        slot: [u32; 4],
        location: u32,
        result: u8,
    ) {
        if result != 0 {
            if let Some((msg_id, color)) = pickup_failure_notice(result) {
                self.add_msg_string_line(msg_id, &[], color);
            }
            return;
        }
        if let Some(player_gid) = self.game.world.entities.player_id() {
            self.effect_queue.spawn_on(EffectId::GetItem, player_gid);
        }
        // nm: a stack the bag did not have, not moved in by the player from the storage or the cart: New
        let had_stack = self.game.character.inventory.get_item(index).is_some_and(|i| i.count > 0);
        let fresh = nostalre_game::new_items::arrives_new(
            had_stack,
            self.game.character.storage.is_open(),
            self.game.character.cart.is_open(),
        );
        let name = self.item_name_for(item_id, is_identified);
        let resource_name = self.game.data_table.item_resource.as_ref().and_then(|t| {
            t.get_resource_name_for(item_id, is_identified)
                .map(|s| s.to_string())
        });
        self.game.character.inventory.add_item(Item {
            grade,
            options,
            index,
            item_id,
            item_type: ItemType::from_value(item_type as usize),
            count: count as i16,
            is_identified,
            is_damaged,
            refining_level,
            slot,
            location,
            wear_state: 0,
            name: name.clone(),
            resource_name,
        });
        if fresh
            && let Some(item) = self.game.character.inventory.get_item(index)
            && self.game.character.bag.new_items.mark(item)
        {
            tracing::info!("new items: {item_id} x{count} at {index} marked new");
            self.keep_new_items();
        }
        let icon_path = self
            .game
            .character
            .inventory
            .get_item(index)
            .and_then(|item| item.icon_path());
        let formatted_name = self
            .game
            .character
            .inventory
            .get_item(index)
            .map(|item| {
                format_equipment_display_name(
                    item,
                    self.game.data_table.item_slot_count.as_ref(),
                    self.game.data_table.card_name.as_ref(),
                    &self.game.character.char_names,
                )
            })
            .unwrap_or(name);
        // ux: the handheld HUD's pickup feed says it; the chat line only without it ("×", not "x")
        if !(nostalre_resources::platform::handheld() && self.windows.hud.is_modern()) {
            self.windows.chat_window.add_system(format!("Picked up {formatted_name} × {count}"));
        }
        self.pad_rumble(crate::input::pad::PadHaptic::Pickup);
        if let Some(path) = &icon_path {
            self.preload_item_icons(vec![path.clone()]);
        }
        // d28: the handheld HUD's pickup feed (at the left, by rarity) instead of the old notice
        if nostalre_resources::platform::handheld() && self.windows.hud.is_modern() {
            let rarity = nostalre_ui_component::hud::loot::Rarity::of(ItemType::from_value(item_type as usize));
            self.windows.hud.loot_feed.push(formatted_name.clone(), count, icon_path, rarity);
            // mH-2: a tap on the line opens the item's sheet (equipment: compared with what is worn)
            // sg: its item id for the line's Junk pill (View + L3), junk already or not
            let junk = self.game.character.inventory.get_item(index).is_some_and(|i| nostalre_game::junk::junk_why(i, &self.game.character.bag).is_some());
            self.windows.hud.loot_feed.link(&formatted_name, index, item_id, junk);
            return;
        }
        self.windows
            .item_pickup_notification
            .show(formatted_name, count, icon_path);
    }

    pub(super) fn handle_bind_on_equip_notice(&mut self, index: u16) {
        let Some(name) = self.game.character.inventory.get_item(index).map(|item| {
            format_equipment_display_name(
                item,
                self.game.data_table.item_slot_count.as_ref(),
                self.game.data_table.card_name.as_ref(),
                &self.game.character.char_names,
            )
        }) else {
            return;
        };
        self.windows.chat_window.add_message(
            format!("{name} becomes bound to your account once equipped."),
            BIND_ON_EQUIP_COLOR,
            ChatChannel::System,
        );
    }

    pub(super) fn handle_inventory_equip_result(
        &mut self,
        index: u16,
        wear_location: u32,
        view_id: u16,
        success: bool,
    ) {
        tracing::debug!(
            "EquipResult: idx={} wear_loc={} view_id={} success={}",
            index,
            wear_location,
            view_id,
            success,
        );
        if success {
            self.game
                .character
                .inventory
                .update_wear_state(index, wear_location);
            // nm: a piece put on is seen
            if let Some(item) = self.game.character.inventory.get_item(index).cloned()
                && self.game.character.bag.new_items.clear(&item)
            {
                self.keep_new_items();
            }
            let item_type = self
                .game
                .character
                .inventory
                .get_item(index)
                .map(|i| i.item_type);
            if view_id != 0
                && let Some(sprite_type) =
                    Entity::wear_location_to_sprite_type_for(wear_location, item_type)
                && let Some(player_id) = self.game.world.entities.player_id()
            {
                if let Some(entity) = self.game.world.entities.get_mut(player_id) {
                    entity.apply_sprite_change(sprite_type, view_id);
                }
                self.reload_player_sprite(player_id);
            }
        } else {
            self.windows
                .chat_window
                .add_error("You cannot equip this item.".to_string());
        }
    }

    /// kRO's exe says a refused unequip-all in red and nothing on success (0x7f8810)
    pub(super) fn handle_unequip_all_answered(&mut self, refused: bool) {
        self.windows.equipment_window.unequip_all_answered();
        if refused {
            self.add_msg_string_line(MSG_UNEQUIP_ALL_REFUSED, &[], RED);
        }
    }

    pub(super) fn handle_inventory_unequip_result(
        &mut self,
        index: u16,
        wear_location: u32,
        success: bool,
    ) {
        tracing::debug!(
            "UnequipResult: idx={} wear_loc={} success={}",
            index,
            wear_location,
            success,
        );
        if success {
            let item_type = self
                .game
                .character
                .inventory
                .get_item(index)
                .map(|i| i.item_type);
            self.game.character.inventory.clear_wear_state(index);
            if let Some(sprite_type) =
                Entity::wear_location_to_sprite_type_for(wear_location, item_type)
                && let Some(player_id) = self.game.world.entities.player_id()
            {
                if let Some(entity) = self.game.world.entities.get_mut(player_id) {
                    entity.apply_sprite_change(sprite_type, 0);
                }
                self.reload_player_sprite(player_id);
            }
        }
    }

    pub(super) fn handle_card_insert_item_list(&mut self, equip_indices: Vec<u16>) {
        let card_index = match self
            .game
            .pending_casts
            .pending_card_composition_index
            .take()
        {
            Some(idx) => idx,
            None => return,
        };
        if equip_indices.is_empty() {
            // d46: said (the press did nothing)
            self.notice_line("Nothing in your bag has a free slot this card fits.");
            return;
        }
        let slot_count_table = self.game.data_table.item_slot_count.as_ref();
        let card_name_table = self.game.data_table.card_name.as_ref();
        let producers = &self.game.character.char_names;
        let eligible: Vec<EligibleItem> = equip_indices
            .iter()
            .filter_map(|&idx| {
                let item = self.game.character.inventory.get_item(idx)?;
                let name = format_equipment_display_name(
                    item,
                    slot_count_table,
                    card_name_table,
                    producers,
                );
                Some(EligibleItem {
                    inventory_index: idx,
                    display_name: name,
                    icon_path: item.icon_path(),
                })
            })
            .collect();
        let card_name = self
            .game
            .character
            .inventory
            .get_item(card_index)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        // le (d57): on a handheld the glass item list (touch-sized rows, the controller's D-pad and A), as every other
        // item list since mC-3; the old kRO window was desktop-sized there and its art fell back to plain boxes
        if nostalre_ui_component::glass_sheet::glass_look() {
            use nostalre_ui_component::game::item_list_selection_window::{ListContext, ListRow};
            let rows = eligible
                .into_iter()
                .map(|e| ListRow { name: e.display_name, icon: e.icon_path, index: e.inventory_index as i16, ..Default::default() })
                .collect::<Vec<_>>();
            let icons: Vec<String> = rows.iter().filter_map(|r| r.icon.clone()).collect();
            tracing::info!("card insert: {} ({} pieces fit) as the glass list", card_name, rows.len());
            self.windows.item_list_selection_window.open(format!("Insert {card_name}"), ListContext::CardInsert { card_index }, rows);
            self.preload_item_icons(icons);
            return;
        }
        let mut dialog = CardInsertDialog::new();
        dialog.open(card_index, card_name, eligible);
        dialog.has_grf_textures = self.windows.card_insert_dialog_has_grf_textures;
        if dialog.has_grf_textures
            && let Some(renderer) = &self.renderer
        {
            dialog.set_texture_sizes(&|name| renderer.texture_cache.texture_size(name));
        }
        let tex_paths = dialog.pending_texture_paths();
        self.windows.card_insert_dialog = Some(dialog);
        self.preload_item_icons(tex_paths);
    }

    pub(super) fn handle_card_insert_result(
        &mut self,
        equip_index: u16,
        card_index: u16,
        result: u8,
    ) {
        self.windows.card_insert_dialog = None;
        self.game.pending_casts.pending_card_composition_index = None;
        if result == 0 {
            let card_item_id = self
                .game
                .character
                .inventory
                .get_item(card_index)
                .map(|c| c.item_id)
                .unwrap_or(0);
            self.game
                .character
                .inventory
                .subtract_item_count(card_index, 1);
            if card_item_id != 0 {
                self.game
                    .character
                    .inventory
                    .insert_card(equip_index, card_item_id);
            }
            self.add_msg_string_line(MSI_ITEM_COMPOUNDING_SUCCEESS, &[], CYAN);
        } else {
            self.add_msg_string_line(MSI_ITEM_COMPOUNDING_FAIL, &[], RED);
        }
    }

    /// sg: a controller's View + L3: the newest pickup line (not a card, not junk yet) marked junk
    pub(crate) fn mark_newest_pickup_junk(&mut self) {
        match self.windows.hud.loot_feed.mark_newest_junk() {
            Some(item_id) => {
                tracing::info!("loot feed (View+L3): item {item_id} marked junk");
                self.pending_events.push(nostalre_game::event::GameEvent::JunkToggled { item_id });
            }
            None => tracing::info!("loot feed (View+L3): no pickup to mark junk"),
        }
    }

    /// le: a controller's way to a pickup's sheet (View + R3; Select + R3 on the desktop pad scheme): the newest
    /// equipment or card line of the pickup feed opens as a tap on it does (the sheet compares with what is worn)
    pub(crate) fn open_newest_pickup(&mut self, how: &str) {
        match self.windows.hud.loot_feed.open_newest() {
            Some(index) => {
                tracing::info!("loot feed ({how}): sheet of bag item {index}");
                self.pending_events.push(nostalre_game::event::GameEvent::ShowItemInfo { index });
            }
            None => tracing::info!("loot feed ({how}): no equipment or card pickup showing"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_failure_notice_names_the_reason_the_item_was_refused() {
        assert_eq!(pickup_failure_notice(1), Some((0x35, RED)));
        assert_eq!(pickup_failure_notice(6), Some((0x35, RED)));
        assert_eq!(pickup_failure_notice(2), Some((0x34, RED)));
        assert_eq!(pickup_failure_notice(4), Some((0xdc, RED)));
        assert_eq!(pickup_failure_notice(5), Some((0x117, RED)));

        assert_eq!(pickup_failure_notice(0), None);
        assert_eq!(pickup_failure_notice(3), None);
        assert_eq!(pickup_failure_notice(7), None);
    }
}
