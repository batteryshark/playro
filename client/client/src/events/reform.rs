//! rf (d57m): the item reform and enchant windows (lib/ui-component/src/game/reform_window.rs, enchant_window.rs)
//! opened from the server's 0x0b8f / 0x0b9a type 10, their requests (lib/network/src/reform.rs) and answers. A box or
//! table the bundled db doesn't know is closed at once, as nl does for the windows the client has none of.

use crate::App;
use nostalre_game::enchant::{self, EnchantDb};
use nostalre_game::event::ServerWindow;
use nostalre_game::item_db::ItemDb;
use nostalre_game::laphine::{self, AegisIds};
use nostalre_game::reform::ReformDb;
use nostalre_ui_component::game::enchant_window::EnchantView;
use nostalre_ui_component::game::laphine_window::option_lines;
use nostalre_ui_component::game::reform_window::{ReformTarget, ReformView};

impl App {
    /// 0x0b8f: the reform's window, or nl's close-at-once when the db doesn't have it
    pub(crate) fn open_reform(&mut self, data: u64) {
        let box_id = u32::try_from(data).unwrap_or(0);
        let view = ItemDb::get().and_then(|db| {
            let aegis = db.item(box_id)?.aegis.clone();
            let reform = ReformDb::get().reform(&aegis)?.clone();
            let ids = AegisIds::new(db);
            let targets: Vec<ReformTarget> = reform
                .bases
                .iter()
                .filter_map(|b| {
                    Some(ReformTarget {
                        base_id: ids.id(&b.base)?,
                        result_id: ids.id(&b.result)?,
                        materials: b.materials.iter().filter_map(|(m, n)| Some((ids.id(m)?, *n))).collect(),
                        options: b.option_group.as_deref().and_then(laphine::option_group).map(|g| option_lines(&g)).unwrap_or_default(),
                        base: Some(b.clone()),
                    })
                })
                .collect();
            Some(targets)
        });
        let Some(targets) = view.filter(|t| !t.is_empty()) else {
            tracing::info!("reform: no reform for {box_id} in the server db");
            self.close_server_window(ServerWindow::ItemReform, data);
            return;
        };
        let mut target_names: Vec<String> = targets.iter().map(|t| self.item_name(t.base_id)).collect();
        target_names.dedup();
        let mut icons: Vec<String> = targets.iter().flat_map(|t| t.materials.iter().map(|m| m.0).chain([t.result_id])).filter_map(|id| self.game.data_table.item_icon_path(id)).collect();
        icons.extend(self.game.data_table.item_icon_path(box_id));
        self.preload_item_icons(icons);
        let name = self.item_name(box_id);
        tracing::info!("reform window opened for {box_id} ({name}): {} base items", targets.len());
        self.windows.reform_window.open(box_id, name, ReformView { targets, target_names });
    }

    /// 0x0b9a type 10: the enchant window for table `data`, or nl's close-at-once when the db doesn't have it
    pub(crate) fn open_enchant(&mut self, data: u64) {
        let view = ItemDb::get().and_then(|db| {
            let table = EnchantDb::get().table(data)?.clone();
            let ids = AegisIds::new(db);
            let targets: Vec<(u32, u8)> = table.targets.iter().filter_map(|a| ids.id(a)).map(|id| (id, db.item(id).map_or(0, |e| e.slots))).collect();
            // every name the table uses (enchants and materials) to its id
            let mut names: Vec<&str> = table.targets.iter().map(String::as_str).collect();
            if let Some(r) = &table.reset {
                names.extend(r.cost.materials.iter().map(|(m, _)| m.as_str()));
            }
            for s in &table.slots {
                names.extend(s.cost.materials.iter().map(|(m, _)| m.as_str()));
                names.extend(s.enchants.iter().flat_map(|(_, l)| l.iter().map(|(a, _)| a.as_str())));
                for p in &s.perfect {
                    names.push(&p.item);
                    names.extend(p.cost.materials.iter().map(|(m, _)| m.as_str()));
                }
                for u in &s.upgrades {
                    names.extend([u.from.as_str(), u.to.as_str()]);
                    names.extend(u.cost.materials.iter().map(|(m, _)| m.as_str()));
                }
            }
            let ids = names.into_iter().filter_map(|a| Some((a.to_lowercase(), ids.id(a)?))).collect();
            Some(EnchantView { table, targets, target_names: Vec::new(), ids })
        });
        let Some(mut view) = view.filter(|v| !v.targets.is_empty()) else {
            tracing::info!("enchant: no table {data} in the server db");
            self.close_server_window(ServerWindow::Enchant, data);
            return;
        };
        view.target_names = view.targets.iter().map(|(id, _)| self.item_name(*id)).collect();
        view.target_names.dedup();
        let icons: Vec<String> = view.ids.values().filter_map(|&id| self.game.data_table.item_icon_path(id)).collect();
        self.preload_item_icons(icons);
        tracing::info!("enchant window opened for table {data}: {} targets", view.targets.len());
        self.windows.enchant_window.open(view);
    }

    /// ZC_UI_OPEN type 8: the grade enchant window over the item db's gradable items
    pub(crate) fn open_grade_enchant(&mut self) {
        let gradable: std::collections::HashSet<u32> = ItemDb::get().map(|db| db.all().filter(|e| e.gradable).map(|e| e.id).collect()).unwrap_or_default();
        if gradable.is_empty() {
            tracing::info!("grade enchant: no gradable items in the server db");
            self.close_server_window(ServerWindow::GradeEnchant, 0);
            return;
        }
        tracing::info!("grade enchant window opened ({} gradable items)", gradable.len());
        self.windows.grade_window.open(gradable);
    }

    /// 0x0b5d: the item's grade now (on success its refine is 0; a broken one was deleted before)
    pub(crate) fn handle_grade_result(&mut self, index: u16, grade: u8, result: enchant::GradeResult) {
        tracing::info!("grade enchant result for {index}: {result:?}, grade {grade}");
        let mut name = String::new();
        self.game.character.inventory.update_item(index, |item| {
            item.grade = grade;
            if result == enchant::GradeResult::Up {
                item.refining_level = 0;
            }
            name = item.name.clone();
        });
        let (line, good) = match result {
            enchant::GradeResult::Up => (format!("{name} is grade {} now", enchant::grade_letter(grade)), true),
            enchant::GradeResult::Broken => ("It failed and the item broke.".to_string(), false),
            enchant::GradeResult::RefineDown => ("It failed; the refine dropped.".to_string(), false),
            _ => ("It failed. The cost is paid.".to_string(), false),
        };
        if good {
            self.windows.hud.toasts.note("Grade up", &line);
            self.windows.chat_window.add_system(format!("Grade enchant: {line}"));
        } else {
            self.windows.hud.toasts.refused("Grade enchant", &line, None);
            self.windows.chat_window.add_error(format!("Grade enchant: {line}"));
        }
        self.windows.grade_window.answered(line, good);
    }

    pub(crate) fn request_item_reform(&mut self, box_id: u32, index: u16) {
        tracing::info!("reform {box_id}: item {index}");
        self.channel.send_packet(nostalre_network::reform::reform_request(box_id, index));
    }

    pub(crate) fn request_enchant(&mut self, table: u64, index: u16, action: enchant::Action) {
        tracing::info!("enchant table {table}: item {index}, {action:?}");
        self.channel.send_packet(nostalre_network::reform::enchant_request(table, index, action));
    }

    /// 0x0b92 (sent only for a reform done; the bag item `index` is the new one, its 0x0a37 came before). The server
    /// ends the window's state with it, so the window closes
    pub(crate) fn handle_item_reform_result(&mut self, index: u16, result: u8) {
        let what = self
            .game
            .character
            .inventory
            .all_items()
            .iter()
            .find(|i| i.index == index)
            .map(|i| if i.refining_level > 0 { format!("+{} {}", i.refining_level, i.name) } else { i.name.clone() });
        tracing::info!("reform result {result} for item {index}: {what:?}");
        let w = &mut self.windows.reform_window;
        if result != 0 {
            w.waiting = false;
            w.result = Some(("Not reformed.".to_string(), false));
            self.windows.hud.toasts.refused("Not reformed", "The server refused it.", None);
            return;
        }
        let what = what.unwrap_or_else(|| "Done".to_string());
        w.close();
        self.windows.hud.toasts.note("Reformed", &what);
        self.windows.chat_window.add_system(format!("Reform: {what}"));
    }

    /// 0x0b9f: the item changed as the server changed it (no update comes), the answer shown in the window
    pub(crate) fn handle_enchant_result(&mut self, success: bool, enchant: u32) {
        let w = &mut self.windows.enchant_window;
        let sent = w.sent.take();
        let card_slots = sent.map_or(0, |(index, _)| {
            let id = self.game.character.inventory.all_items().iter().find(|i| i.index == index).map_or(0, |i| i.item_id);
            w.card_slots(id)
        });
        tracing::info!("enchant result: success {success}, enchant {enchant}, for {sent:?}");
        if !success {
            self.windows.enchant_window.answered("It didn't take. The cost is paid.".to_string(), false);
            self.windows.hud.toasts.refused("Enchant failed", "The cost is paid.", None);
            self.windows.chat_window.add_error("Enchant failed; the cost is paid.".to_string());
            return;
        }
        if let Some((index, done)) = sent {
            self.game.character.inventory.update_item(index, |item| enchant::apply(item, done, enchant, card_slots));
        }
        let what = match sent.map(|(_, d)| d) {
            Some(enchant::Done::Reset) => "Enchants removed".to_string(),
            Some(enchant::Done::Upgrade { .. }) => format!("Upgraded to {}", self.item_name(enchant)),
            _ => format!("Enchanted: {}", self.item_name(enchant)),
        };
        self.windows.enchant_window.answered(what.clone(), true);
        self.windows.hud.toasts.note("Enchant", &what);
        self.windows.chat_window.add_system(format!("Enchant: {what}"));
    }
}
