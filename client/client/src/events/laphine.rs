//! lx (d57m): the Laphine synthesis and upgrade windows (lib/ui-component/src/game/laphine_window.rs) opened from the
//! server's 0x0a4e / 0x0ab4, their requests (lib/network/src/laphine.rs) and answers. A box the bundled db doesn't
//! know is closed at once, as nl does for the windows the client has none of.

use crate::App;
use nostalre_game::event::ServerWindow;
use nostalre_game::item::ItemOption;
use nostalre_game::item_db::ItemDb;
use nostalre_game::laphine::{self, AegisIds, LaphineDb, Need};
use nostalre_ui_component::game::laphine_window::{SynthesisView, UpgradeView, gives_lines, option_lines};
use std::collections::HashMap;

/// The bag's counts by item id (what a synthesis gave is the difference)
fn bag_counts(items: &[nostalre_game::item::Item]) -> HashMap<u32, i32> {
    let mut out = HashMap::new();
    for i in items {
        *out.entry(i.item_id).or_insert(0) += i32::from(i.count);
    }
    out
}

impl App {
    /// 0x0a4e / 0x0ab4: the box's window, or nl's close-at-once when the db doesn't have the box
    pub(crate) fn open_laphine(&mut self, window: ServerWindow, data: u64) {
        let box_id = u32::try_from(data).unwrap_or(0);
        let opened = match (ItemDb::get(), window) {
            (Some(db), ServerWindow::LaphineSynthesis) => self.open_synthesis(db, box_id),
            (Some(db), ServerWindow::LaphineUpgrade) => self.open_upgrade(db, box_id),
            _ => false,
        };
        if opened {
            tracing::info!("laphine {window:?} window opened for {box_id}");
            self.windows.laphine_window.before = None;
        } else {
            tracing::info!("laphine {window:?}: no recipe for {box_id} in the server db");
            self.close_server_window(window, data);
        }
    }

    fn open_synthesis(&mut self, db: &ItemDb, box_id: u32) -> bool {
        let Some(aegis) = db.item(box_id).map(|e| e.aegis.clone()) else { return false };
        let Some(recipe) = LaphineDb::get().synthesis(&aegis).cloned() else { return false };
        let ids = AegisIds::new(db);
        let needs: Vec<Need> = recipe
            .requirements
            .iter()
            .filter_map(|r| ids.id(&r.aegis).map(|item_id| Need { item_id, amount: r.amount }))
            .collect();
        let groups = laphine::reward_group(&recipe.reward_group);
        let gives = gives_lines(&groups, |a| ids.id(a).map_or_else(|| a.replace('_', " "), |id| self.item_name(id)));
        let mut icons: Vec<String> = needs.iter().filter_map(|n| self.game.data_table.item_icon_path(n.item_id)).collect();
        icons.extend(self.game.data_table.item_icon_path(box_id));
        self.preload_item_icons(icons);
        let view = SynthesisView {
            needs,
            required: usize::from(recipe.required),
            min_refine: recipe.min_refine,
            max_refine: recipe.max_refine,
            gives,
        };
        let name = self.item_name(box_id);
        self.windows.laphine_window.open_synthesis(box_id, name, view);
        true
    }

    fn open_upgrade(&mut self, db: &ItemDb, box_id: u32) -> bool {
        let Some(aegis) = db.item(box_id).map(|e| e.aegis.clone()) else { return false };
        let Some(upgrade) = LaphineDb::get().upgrade(&aegis).cloned() else { return false };
        let ids = AegisIds::new(db);
        let target_ids: Vec<u32> = upgrade.targets.iter().filter_map(|t| ids.id(t)).collect();
        let mut target_names: Vec<String> = target_ids.iter().map(|&id| self.item_name(id)).collect();
        target_names.dedup();
        let options = upgrade.option_group.as_deref().and_then(laphine::option_group).map(|g| option_lines(&g)).unwrap_or_default();
        self.preload_item_icons(self.game.data_table.item_icon_path(box_id).into_iter().collect());
        let name = self.item_name(box_id);
        self.windows.laphine_window.open_upgrade(box_id, name, UpgradeView { upgrade, target_ids, target_names, options });
        true
    }

    pub(crate) fn request_laphine_synthesis(&mut self, box_id: u32, items: Vec<(u16, u16)>) {
        tracing::info!("laphine synthesis {box_id}: {items:?}");
        self.windows.laphine_window.before = Some(bag_counts(self.game.character.inventory.all_items()));
        self.channel.send_packet(nostalre_network::laphine::synthesis_request(box_id, &items));
    }

    pub(crate) fn request_laphine_upgrade(&mut self, box_id: u32, index: u16) {
        tracing::info!("laphine upgrade {box_id}: item {index}");
        self.channel.send_packet(nostalre_network::laphine::upgrade_request(box_id, index));
    }

    pub(crate) fn request_laphine_close(&mut self, window: ServerWindow) {
        tracing::info!("server window {window:?} closed");
        self.channel.send_packet(nostalre_network::server_window::close_packet(window));
    }

    /// After an answer: the window stays for the next box while the bag has one, else it closes (and tells the server)
    fn laphine_next(&mut self) {
        let w = &mut self.windows.laphine_window;
        let box_id = w.box_id();
        if self.game.character.inventory.count_of(box_id) > 0 {
            w.again();
        } else if let Some(window) = w.window() {
            w.close();
            self.request_laphine_close(window);
        }
    }

    /// 0x0a50
    pub(crate) fn handle_laphine_synthesis_result(&mut self, result: i16) {
        let before = self.windows.laphine_window.before.take();
        if result != 0 {
            let detail = match result {
                5 => "The amounts don't match the recipe.",
                _ => "The recipe doesn't take those items.",
            };
            tracing::info!("laphine synthesis refused ({result})");
            self.windows.hud.toasts.refused("Not combined", detail, None);
            self.windows.chat_window.add_error(format!("Synthesis failed: {detail}"));
            self.windows.laphine_window.waiting = false;
            self.windows.laphine_window.result = Some((detail.to_string(), false));
            return;
        }
        // what the bag gained (the reward's items arrive before the answer)
        let now = bag_counts(self.game.character.inventory.all_items());
        let mut gained: Vec<(u32, i32)> = before
            .map(|b| now.iter().filter_map(|(id, n)| (n - b.get(id).copied().unwrap_or(0) > 0).then(|| (*id, n - b.get(id).copied().unwrap_or(0)))).collect())
            .unwrap_or_default();
        gained.sort_unstable();
        let names: Vec<String> = gained
            .iter()
            .map(|&(id, n)| if n > 1 { format!("{} ×{n}", self.item_name(id)) } else { self.item_name(id) })
            .collect();
        let what = if names.is_empty() { "Done".to_string() } else { names.join(", ") };
        tracing::info!("laphine synthesis made: {what}");
        self.windows.hud.toasts.note("Combined", &what);
        self.windows.chat_window.add_system(format!("Synthesis: {what}"));
        self.laphine_next();
        self.windows.laphine_window.result = Some((format!("Made {what}"), true));
    }

    /// 0x0ab7
    pub(crate) fn handle_laphine_upgrade_result(&mut self, failed: bool) {
        if failed {
            tracing::info!("laphine upgrade refused");
            self.windows.hud.toasts.refused("Not upgraded", "The box can't take that item.", None);
            self.windows.chat_window.add_error("Upgrade failed: the box can't take that item.".to_string());
            self.windows.laphine_window.waiting = false;
            self.windows.laphine_window.result = Some(("The box can't take that item.".to_string(), false));
            return;
        }
        let what = self.windows.laphine_window.upgraded.take().unwrap_or_else(|| "Done".to_string());
        tracing::info!("laphine upgrade: {what}");
        self.windows.hud.toasts.note("Upgraded", &what);
        self.windows.chat_window.add_system(format!("Upgrade: {what}"));
        self.laphine_next();
        self.windows.laphine_window.result = Some((format!("Upgraded: {what}"), true));
    }

    /// 0x0b43: the item as it is now (after an upgrade)
    pub(crate) fn handle_item_options_changed(
        &mut self,
        index: u16,
        damaged: bool,
        slot: [u32; 4],
        options: [ItemOption; 5],
        refine: u8,
        grade: u8,
    ) {
        let mut what = String::new();
        let found = self.game.character.inventory.update_item(index, |item| {
            item.is_damaged = damaged;
            item.slot = slot;
            item.options = options;
            item.refining_level = refine;
            item.grade = grade;
            let opts = options.iter().filter(|o| o.id != 0).count();
            what = if refine > 0 { format!("+{refine} {}", item.name) } else { item.name.clone() };
            if opts > 0 {
                what.push_str(&format!(", {opts} random option{}", if opts == 1 { "" } else { "s" }));
            }
        });
        tracing::info!("item options for {index} (in the bag: {found}): refine {refine}, options {options:?}");
        if !found {
            return;
        }
        self.windows.laphine_window.upgraded = Some(what);
    }
}
