use crate::game_state::{GameState, TOKEN_OF_SIEGFRIED};
use crate::ui::escape::{EscapeGame, modal_besides_menu, route_escape};
use crate::ui::windows::{Dispatch, REGISTRY, Windows};
use nostalre_game::boss_info::BossMark;
use nostalre_game::character::Character;
use nostalre_game::cursor::RenderEntry;
use nostalre_game::effect::casting_skill;
use nostalre_game::entity::{Entity, EntityCategory, EntityState};
use nostalre_game::event::GameEvent;
use nostalre_game::guild::Guild;
use nostalre_game::keybinding::HotkeyAction;
use nostalre_game::minimap_mark::{CrimsonMarks, MinimapMarks};
use nostalre_game::navigation::minimap_dots;
use nostalre_game::navigation::Navigation;
use nostalre_game::party::Party;
use nostalre_game::quest::QuestMarker;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui_component::game::basic_info_window::BASIC_INFO_WINDOW_ID;
use nostalre_ui_component::game::drop_quantity_dialog::DropQuantityDialog;
use nostalre_ui_component::game::hotkey_bar::{DOCK_W, HOTKEY_BAR_WINDOW_ID};
use nostalre_ui_component::game::inventory_window::INV_WINDOW_ID;
use nostalre_ui_component::game::levelup_notification_window::LevelUpClick;
use nostalre_ui_component::game::minimap_window::{MarkerType, MinimapMarker, quest_marker_color};
use nostalre_ui_component::game::refine_window::REFINE_WINDOW_ID;
use nostalre_ui_component::hud::{CastInfo, Place, TargetInfo, Unit};
use nostalre_ui_component::{BuildCtx, InGameWindow, Window};
use std::collections::HashMap;

/// Room between the frameless chat and the HUD's bottom centre
const CHAT_GAP: f32 = 24.0;
/// Below this a narrow screen's chat would be no use: it may reach under the bottom centre instead
const MIN_FRAMELESS_CHAT_W: f32 = 300.0;

/// iOS: how much larger than the rest of the UI the NPC dialogs and the account windows are drawn, at most (each is
/// fitted to the screen)
pub(crate) const IOS_DIALOG_MAGNIFY: f32 = 1.8;

/// iOS HUD: how long a chat line shows over the world while the chat is closed
const IOS_CHAT_FADE_SECS: f32 = 6.0;

pub fn build_in_game_ui(
    game: &mut GameState,
    windows: &mut Windows,
    ui: &mut UiFrame,
    texture_size_fn: &dyn Fn(&str) -> Option<(u32, u32)>,
    _render_list: &[RenderEntry],
) -> Vec<GameEvent> {
    let mut events = Vec::new();

    windows.npc_shop.setup_modal(ui);

    // The server never sends our own HP via party, and same-map members' HP only
    // arrives on change — so refresh rows from live state before `ctx` borrows
    // the party immutably.
    sync_party_live_state(game);
    if windows.hud.is_modern() {
        // fx1 (rv1 D1): a boss coming into sight: its name as a banner, once (whatever is targeted)
        let me = game.world.entities.player().map(|p| p.movement.cell_position());
        if let Some(me) = me {
            let boss = game.world.entities.iter().find(|e| {
                (e.is_boss || nostalre_game::combat_feel::is_boss_mob(e.job))
                    && e.entity_type == nostalre_game::entity::EntityType::Monster
                    && e.is_alive()
                    && !windows.hud.toasts.bosses_seen.contains(&e.id)
                    && {
                    let (x, y) = e.movement.cell_position();
                    x.abs_diff(me.0).max(y.abs_diff(me.1)) <= 14
                }
            });
            if let Some(b) = boss {
                let name = b.name.clone().unwrap_or_else(|| "Boss".to_string());
                windows.hud.toasts.boss_arrived(b.id, &name);
            }
        }
        // fx1 (rv1 B2): the skill waiting for its target, and the slot holding it (lit gold by the touch HUD)
        windows.hud.input.touch_slots.armed = armed_view(game, &windows.hud.input.touch_slots);
        let input = &mut windows.hud.input;
        input.player_cast = player_cast(game);
        input.target = hud_target(game, windows.hud.focus_target);
        // d38b: what the target box shows: each change counted (the per-second frame line's box=), traced with
        // NOSTALRE_TRACE: the flicker hunt
        {
            static LAST: std::sync::Mutex<Option<(u32, bool, bool, bool)>> = std::sync::Mutex::new(None);
            let now = input.target.as_ref().map(|t| (t.id, t.hp_numbers.is_some(), t.matchup.is_some(), t.unit.hp.is_some()));
            if let Ok(mut last) = LAST.lock()
                && *last != now
            {
                BOX_CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if let Ok(mut recent) = BOX_RECENT.lock() {
                    if recent.len() >= 8 {
                        recent.remove(0);
                    }
                    let from = match now.map(|n| n.0) {
                        None => "none",
                        Some(id) if windows.hud.focus_target == Some(id) => "soft",
                        Some(id) if game.combat.attack_target_id == Some(id) => "attack",
                        Some(_) => "last",
                    };
                    recent.push(format!("{}:{from}{}", now.map_or(0, |n| n.0 % 10000), now.map_or("", |n| if n.2 { "+m" } else { "" })));
                }
                if crate::script::trace() {
                    tracing::info!("trace: target box {:?} (attack {:?}, last {:?}, focus {:?})", now, game.combat.attack_target_id, game.combat.last_attacked_enemy, windows.hud.focus_target);
                }
                *last = now;
            }
        }
        input.attackers = attackers(game);
        let clock = &game.session.server_time;
        input.ping_ms = clock.is_synced().then(|| clock.rtt());
        input.place = place(game);
        input.chat = windows.chat_window.bounds();
        // d29: the chat's line being typed: the quest tracker gives way to its input
        input.chat_typing = windows.chat_window.is_active();
    }
    // iOS HUD: the status card's portrait is the player's own head once their sprite is loaded (d13)
    windows.hud.live_portrait = windows.hud.mobile
        && game
            .world
            .entities
            .player_id()
            .is_some_and(|id| game.sprite_caches.sprites.contains_key(&id));
    windows.chat_window.frameless = windows.hud.is_modern();
    // iOS: no Enter without a keyboard, a tap on the chat opens its line (and the on-screen keyboard)
    windows.chat_window.tap_to_type = nostalre_resources::platform::handheld();
    // iOS HUD: the chat in its place right of the rail; closed, its newest lines alone, fading after 6 s
    windows.chat_window.idle_fade = windows.hud.mobile.then_some(IOS_CHAT_FADE_SECS);
    // d23: controller mode: the lines at the bottom left on a dark-glass backing (touch keeps d17's look)
    // fx1 (rv1 C1): by touch too (green text straight on grass was unreadable)
    windows.chat_window.backing = windows.hud.mobile;
    windows.minimap_window.square = windows.hud.mobile;
    // kbm: mouse & keyboard mode: the handheld HUD without its touch controls, the key bar along the bottom
    windows.hud.kbm = ui.ctx.kbm && !ui.ctx.pad_labels;
    windows.chat_window.bottom_reserve = if windows.hud.shows_touch(ui.ctx.pad_labels) {
        nostalre_ui_component::hud::TOUCH_LEFT_COLUMN_H
    } else {
        0.0
    };
    windows.chat_window.max_width = windows.hud.is_modern().then(|| {
        ((ui.ctx.screen_width - DOCK_W) / 2.0 - CHAT_GAP)
            .floor()
            .max(MIN_FRAMELESS_CHAT_W)
    });

    let local_aid = game
        .session
        .login_session
        .as_ref()
        .map(|s| s.account_id)
        .unwrap_or(0);
    let local_gid = local_aid;
    let job_class = game.world.entities.player_job();

    let mut ctx = BuildCtx {
        character: &mut game.character,
        data: &game.data_table,
        party: game.party.as_ref(),
        friends: &game.friends,
        guild: game.guild.as_ref(),
        quest_log: &game.quest_log,
        homunculus: game.companions.homunculus.as_ref(),
        mercenary: game.companions.mercenary.as_ref(),
        pet: &game.companions.pet,
        companion_ai: &mut game.companions.companion_ai,
        job_class,
        local_aid,
        local_gid,
    };

    if windows.world_map_window.is_open() {
        windows.world_map_window.current_map = game.session.current_map.clone();
        if let Some(coords) = &game.session.map_coords {
            windows.world_map_window.map_width = coords.gat_width();
            windows.world_map_window.map_height = coords.gat_height();
        }
        if let Some(player) = game.world.entities.player() {
            windows.world_map_window.player_position = Some(player.movement.position());
            windows.world_map_window.player_direction = player.direction;
        }
        // mE: the current map's quest marks
        windows.world_map_window.quest_marks = game.minimap_marks.iter().map(|m| (m.x, m.y, m.rgb())).collect();
        // wl: the quest pin (the tracked quest's next step, the NPC's navigation guide first) is set by
        // App::world_map_route from the tracker's goal
        // "Route here" (route_request): App::world_map_route walks it (d56a)
    }

    // Snapshot before the Escape router, which can dismiss the dialog itself.
    let had_disconnect_dialog =
        game.session.disconnect_dialog_shown && windows.confirm_dialog.state.is_some();

    events.extend(route_escape(
        ui,
        windows,
        EscapeGame {
            pending_casts: &mut game.pending_casts,
            capture_targeting: &mut game.companions.capture_targeting,
            pet_roulette: &mut game.companions.pet_roulette,
            combat: &mut game.combat,
        },
        &mut ctx,
    ));

    let other_modal = modal_besides_menu(windows, &ctx);
    if other_modal || windows.menu.owns_keyboard(&ctx) {
        ui.block_keyboard();
    }

    // a dialog the server opens (an NPC, an invitation, death) comes before the menu, which reads raw keys
    if !windows.hud.is_modern() || other_modal {
        windows.menu.close();
    }
    if windows.menu.is_open() && windows.chat_window.is_active() {
        windows.chat_window.cancel_input();
    }
    // the menu covers the HUD and the windows it places
    let menu_open = windows.menu.is_open();
    // fy2 (rv4 S1): a full sheet (the shop, storage, a menu-sized window) drawn last frame covers the HUD as the menu
    // does: nothing of it peeks around the sheet (the toasts stay); the shop holds the HUD's controls anyway
    let sheet_cover = nostalre_ui_component::glass_sheet::take_cover()
        && nostalre_resources::platform::handheld()
        && !windows.system_menu.dead;
    let hud_off = menu_open || sheet_cover;
    // Under every window: an open one covers the HUD
    if !windows.hud.is_modern() || hud_off {
        windows.hud.hidden();
    } else if windows.hud.shows_touch(ui.ctx.pad_labels) {
        let base = windows.hud.input.touch_slots.slot(0);
        for (i, face) in windows.hud.input.touch_slots.faces.iter_mut().enumerate() {
            windows
                .hotkey_bar
                .refresh_face(base + i, ctx.character, face);
            if let Some(face) = face {
                face.combo = windows.hotkey_bar.combo_mark(base + i, ctx.character, ui.elapsed_secs);
                (face.cooldown, face.refused) = windows.hotkey_bar.delay_marks(base + i, ctx.character, ui.elapsed_secs);
            }
        }
    }
    // d18: the controller's HUD shows every set's four (X, Y, B, RT) and (cl) every set's D-pad four (slots 5-8)
    if let Some(pad) = &mut windows.hud.input.pad
        && !menu_open
    {
        use nostalre_game::hotkey::PAD_SET_SLOTS;
        for (set, faces) in pad.faces.iter_mut().enumerate() {
            for (i, face) in faces.iter_mut().enumerate() {
                windows.hotkey_bar.refresh_face(PAD_SET_SLOTS * set + i, ctx.character, face);
                if let Some(face) = face {
                    face.combo = windows.hotkey_bar.combo_mark(PAD_SET_SLOTS * set + i, ctx.character, ui.elapsed_secs);
                (face.cooldown, face.refused) = windows.hotkey_bar.delay_marks(PAD_SET_SLOTS * set + i, ctx.character, ui.elapsed_secs);
                }
            }
        }
        // cl: each set's D-pad four (its slots 5-8): the D-pad follows the set
        for (set, dpad) in pad.dpad.iter_mut().enumerate() {
            for (i, face) in dpad.iter_mut().enumerate() {
                let slot = PAD_SET_SLOTS * set + 4 + i;
                windows.hotkey_bar.refresh_face(slot, ctx.character, face);
                if let Some(face) = face {
                    face.combo = windows.hotkey_bar.combo_mark(slot, ctx.character, ui.elapsed_secs);
                    (face.cooldown, face.refused) = windows.hotkey_bar.delay_marks(slot, ctx.character, ui.elapsed_secs);
                }
            }
        }
    }
    // kbm: the key bar's nine (its set's first nine, F1 to F9)
    if windows.hud.kbm && windows.hud.mobile && !menu_open {
        use nostalre_ui_component::hud::pad_bar::KeyBar;
        let set = windows.hud.key_bar.set;
        for (i, face) in windows.hud.key_bar.faces.iter_mut().enumerate() {
            let slot = KeyBar::slot(set, i);
            windows.hotkey_bar.refresh_face(slot, ctx.character, face);
            if let Some(face) = face {
                face.combo = windows.hotkey_bar.combo_mark(slot, ctx.character, ui.elapsed_secs);
                (face.cooldown, face.refused) = windows.hotkey_bar.delay_marks(slot, ctx.character, ui.elapsed_secs);
            }
        }
    }
    // pI: the portrait deck's two rows: the set's twelve slots
    if windows.hud.portrait && !menu_open {
        use nostalre_game::hotkey::PAD_SET_SLOTS;
        let base = PAD_SET_SLOTS * windows.hud.input.touch_slots.set as usize;
        for (i, face) in windows.hud.input.deck_faces.iter_mut().enumerate() {
            windows.hotkey_bar.refresh_face(base + i, ctx.character, face);
            if let Some(face) = face {
                face.combo = windows.hotkey_bar.combo_mark(base + i, ctx.character, ui.elapsed_secs);
                (face.cooldown, face.refused) = windows.hotkey_bar.delay_marks(base + i, ctx.character, ui.elapsed_secs);
            }
        }
    }
    // d17: an NPC conversation (dialog, deal popup, number/text prompt, shop) holds the HUD's window-opening
    // controls and hides the level-up pills until it ends
    let talking = windows.npc_dialog.dialog.is_open() || windows.npc_shop.shop.mode.is_some();
    // fx1 (rv1 I3): dead, the controls under the death dialog wait too (drawn faint, no taps)
    windows.hud.input.talking = talking || windows.system_menu.dead;
    windows.hud.input.modal = windows.system_menu.dead;
    windows.hud.input.npc_dialog = windows.npc_dialog.dialog.is_open();
    windows.hud.input.map_marks.clear();
    windows.hud.input.map_marks.extend(game.minimap_marks.iter().map(|m| m.rgb()));
    let placement = (windows.hud.is_modern() && !hud_off).then(|| {
        let rows = ctx.character.hotkeys.visible_rows() as usize;
        windows.hud.build(ui, &ctx, rows)
    });
    windows.hotkey_bar.dock = placement.map(|p| p.hotkeys);
    // pI: portrait: the windows open over the game's part (the deck stays under it); the menu takes the whole screen
    let full_h = ui.ctx.screen_height;
    let portrait_h = (windows.hud.portrait && windows.hud.scene_region().is_some())
        .then(|| nostalre_ui_component::hud::deck::game_height(ui.ctx.screen_width, full_h));
    if let Some(gh) = portrait_h {
        ui.ctx.screen_height = gh;
    }
    // pI-3: the glass sheets over the game's part keep only a little margin at their sides
    nostalre_ui_component::glass_sheet::set_upright(portrait_h.is_some());
    // fx2 (rv2 F11): upright a full sheet (storage, rules, party, mail...) covers the deck as the menu and the shop do
    nostalre_ui_component::glass_sheet::set_full_height(full_h);
    if let Some(button) = placement.and_then(|p| p.deck_button) {
        use nostalre_ui_component::hud::DeckButton;
        tracing::info!("deck: {button:?} tapped");
        match button {
            DeckButton::Items => windows.menu.open_on(HotkeyAction::ToggleInventory),
            DeckButton::Equip => windows.menu.open_on(HotkeyAction::ToggleEquipment),
            DeckButton::Skills => windows.menu.open_on(HotkeyAction::ToggleSkillTree),
            DeckButton::Map => windows.world_map_window.toggle(),
            DeckButton::Chat => windows.chat_window.open_input(),
            // ta: the menu's Quests tab
            DeckButton::Quests => {
                windows.menu.toggle_for(HotkeyAction::ToggleQuest);
            }
            DeckButton::Menu => windows.menu.open(),
        }
        ui.ctx.mouse_clicked = false;
    }
    if let Some(area) = placement.and_then(|p| p.chat_area) {
        windows.chat_window.place = Some(area);
    }
    if let Some(button) = placement.and_then(|p| p.rail) {
        use nostalre_ui_component::hud::RailButton;
        if crate::script::trace() {
            tracing::info!("trace: HUD rail {button:?} tapped");
        }
        match button {
            RailButton::Settings => windows.menu.open_settings(),
            RailButton::Character => windows.menu.open_on(HotkeyAction::ToggleStatus),
            RailButton::Inventory => windows.menu.open_on(HotkeyAction::ToggleInventory),
            RailButton::Skills => windows.menu.open_on(HotkeyAction::ToggleSkillTree),
            // ta: the menu's Quests tab
            RailButton::Quest => {
                windows.menu.toggle_for(HotkeyAction::ToggleQuest);
            }
            RailButton::Emotes => events.push(GameEvent::ToggleEmotionWindow),
            // d60j: the HUD opened the quick menu's wheel itself (console.rs touch_wheel_frame takes it)
            RailButton::More => {}
        }
        ui.ctx.mouse_clicked = false;
    }
    if placement.is_some_and(|p| p.chat_tapped) {
        if crate::script::trace() {
            tracing::info!("trace: HUD chat button tapped");
        }
        windows.chat_window.open_input();
    }
    windows.minimap_window.round = placement.map(|p| p.minimap);
    // d60h: the camera's compass on the touch HUD's map while the view is off its start; its tap resets the view
    windows.minimap_window.compass =
        windows.hud.input.touch_slots.camera_turn.filter(|_| placement.is_some() && !ui.ctx.pad_labels);
    // d19: controller mode's see-through map
    windows.minimap_window.see_through = windows.hud.map_clear && windows.hud.input.pad.is_some();
    // iOS HUD: the map collapsed to its medallion is not drawn; the level-up buttons in their place by the HUD
    let map_collapsed = placement.is_some_and(|p| p.map_collapsed);
    if let Some(area) = placement.and_then(|p| p.levelup_area) {
        windows.levelup_notification.area = Some(area);
    }
    // hg: the iOS HUD's level-up pills are the HUD's, drawn with it under the windows (a World Map opened over
    // "+ Stat points" covers it, as rt's travel strip); kRO's squares stay over the windows, below
    let pills_with_hud = nostalre_resources::platform::handheld() && windows.levelup_notification.area.is_some();
    if pills_with_hud {
        level_up_buttons(windows, ui, &mut ctx, menu_open, talking);
    }
    // ta: the pills' width for the HUD's next frame (its target plate starts after them)
    windows.hud.input.levelup_w = if pills_with_hud { windows.levelup_notification.drawn_w } else { 0.0 };
    if placement.is_some_and(|p| p.items_tapped) {
        // iOS: the menu's Items screen in one tap
        windows.menu.open_on(nostalre_game::keybinding::HotkeyAction::ToggleInventory);
        ui.ctx.mouse_clicked = false;
    } else if placement.is_some_and(|p| p.menu_tapped) {
        windows.menu.open();
        // the tap is the menu line's: the menu drawn this frame does not take it too
        ui.ctx.mouse_clicked = false;
    }

    let z_order = ui.get_z_order();
    ui.compute_hovered_window(&z_order);
    for &win_id in &z_order {
        dispatch_window_ios(windows, win_id, ui, &mut ctx, &mut events);
    }
    for &(win_id, _) in REGISTRY {
        if !z_order.contains(&win_id) {
            dispatch_window_ios(windows, win_id, ui, &mut ctx, &mut events);
        }
    }

    storage_moves(windows, ctx.character, &mut events);

    windows.hotkey_bar.chat_is_active = windows.chat_window.is_active();
    windows.hotkey_bar.companion_skills.clear();
    if let Some(m) = ctx.mercenary {
        windows
            .hotkey_bar
            .companion_skills
            .extend(m.skills.iter().cloned());
    }
    if let Some(h) = ctx.homunculus {
        windows
            .hotkey_bar
            .companion_skills
            .extend(h.skills.iter().cloned());
    }
    // the iOS HUD has no skill rows: the arc round Attack holds the hotbar's slots
    if !menu_open && !windows.hud.mobile {
        events.extend(windows.hotkey_bar.build(ui, &mut ctx));
    } else if !menu_open && windows.hud.kbm {
        // kbm: mouse & keyboard: F1 to F9 (d60x: and 1 to 9) fire the key bar's slots (F12 its next set), a slot clicked on it too
        events.extend(windows.hotkey_bar.key_bar_keys(
            ui,
            ctx.character,
            ctx.data.skill_use_level.as_ref(),
            &mut windows.hud.key_bar,
            windows.chat_window.is_active() || windows.menu.is_editing_text(),
        ));
    }

    if let Some(player) = game.world.entities.player() {
        windows.minimap_window.player_position = Some(player.movement.position());
        windows.minimap_window.player_direction = player.direction;
    }
    if let Some(coords) = &game.session.map_coords {
        windows.minimap_window.map_width = coords.gat_width();
        windows.minimap_window.map_height = coords.gat_height();
    }
    windows.minimap_window.map_name = game.session.current_map.clone();
    game.minimap_marks.prune(ui.elapsed_secs);
    if let (Some(nav), Some(map), Some(player)) = (
        &game.navigation,
        game.session.current_map.as_deref(),
        game.world.entities.player(),
    ) && nav.reached(map, player.movement.cell_position())
    {
        game.navigation = None;
    }
    windows.minimap_window.entity_markers = collect_minimap_markers(
        ctx.party,
        ctx.guild,
        ServerMarks {
            quest_markers: &game.quest_markers,
            marks: &game.minimap_marks,
            crimson_marks: &game.crimson_marks,
            boss_mark: game.boss_mark.as_ref(),
            navigation: game.navigation.as_ref(),
        },
        game.session.current_map.as_deref(),
        ctx.local_aid,
    );
    // mw: the map's real warps under every other mark, and kRO's painted dots that have none covered
    let map_key = game.session.current_map.as_deref().map(nostalre_game::map_key);
    windows.minimap_window.dot_covers = map_key.as_deref().map(minimap_dots::covers).unwrap_or_default();
    if let Some(map) = map_key.as_deref() {
        let warps = warp_markers(map);
        windows.minimap_window.entity_markers.splice(0..0, warps);
    }
    // s111: the glass storage covers the screen's middle: the minimap (built after the windows) would sit on it
    let storage_glass = (ctx.character.storage.is_open()
        && nostalre_ui_component::game::storage_window::StorageWindow::glass_look())
        // pB2: the glass refine too
        || (ctx.character.refine.is_open()
            && nostalre_ui_component::game::refine_window::RefineWindow::glass_look());
    // pE: any other glass sheet (glass_sheet.rs) drawn this frame
    let sheet_up = nostalre_ui_component::glass_sheet::take_sheet_drawn();
    // mE: nor under the world map's sheet
    if !menu_open && !map_collapsed && !storage_glass && !sheet_up && !windows.world_map_window.is_open() {
        // fx1 (rv1 A5): by touch a tap on the map opens the World Map (the controller's map takes no finger)
        windows.minimap_window.tap_opens = windows.hud.mobile && !ui.ctx.pad_labels;
        events.extend(windows.minimap_window.build(ui, &mut ctx));
        game.crimson_marks.count_draw();
        if std::mem::take(&mut windows.minimap_window.tapped) {
            if crate::script::trace() {
                tracing::info!("trace: minimap tapped: the World Map");
            }
            windows.world_map_window.toggle();
        }
    }
    // iOS: the quest sheet over the HUD and its minimap, as the shop and the menu are
    if nostalre_resources::platform::handheld() && windows.quest_window.embed.is_none() {
        events.extend(InGameWindow::build(&mut windows.quest_window, ui, &mut ctx));
    }

    if !windows.hud.is_modern() {
        events.extend(windows.status_icon_bar.build(ui, &mut ctx));
    }

    if windows.menu.is_open() {
        windows.menu.place = windows.hud.input.place.clone();
        windows.menu.home_quest = windows.quest_window.tracked_line(ctx.data);
        ui.ctx.screen_height = full_h;
        let mut menu_events = windows.menu.build(ui, &mut ctx);
        if let Some(gh) = portrait_h {
            ui.ctx.screen_height = gh;
        }
        // one drop at a time, as the inventory's: the next waits for the server's answer
        let drops = |e: &GameEvent| matches!(e, GameEvent::RequestDropItem { .. });
        if game.combat.waiting_item_throw_ack {
            menu_events.retain(|e| !drops(e));
        } else if menu_events.iter().any(drops) {
            game.combat.waiting_item_throw_ack = true;
        }
        storage_moves(windows, ctx.character, &mut menu_events);
        events.extend(menu_events);
    }
    // ta: the menu's Quests and Journal tabs: their windows drawn in its content, over it (closed when it leaves them)
    {
        use nostalre_ui_component::menu::Embedded;
        let at = windows.menu.embedded();
        let quests = at.filter(|(w, _)| *w == Embedded::Quests).map(|(_, r)| r);
        let journal = at.filter(|(w, _)| *w == Embedded::Journal).map(|(_, r)| r);
        windows.quest_window.embed_in(quests);
        windows.journal_window.embed_in(journal);
        if at.is_some() {
            ui.ctx.screen_height = full_h;
            if quests.is_some() {
                events.extend(InGameWindow::build(&mut windows.quest_window, ui, &mut ctx));
            } else {
                events.extend(InGameWindow::build(&mut windows.journal_window, ui, &mut ctx));
            }
            if let Some(gh) = portrait_h {
                ui.ctx.screen_height = gh;
            }
        }
    }
    // iOS: NPC talk (its text, Next/Close, choices, prompts, the deal popup) in the glass look, at the HUD's
    // scale and large enough to read and tap: docked at the bottom between the HUD's stick and its buttons
    if nostalre_resources::platform::handheld() {
        windows.npc_dialog.dock = windows.hud.bottom_lane(ui);
        windows.npc_dialog.dock_top = windows.hud.top_lane(ui);
        // fx2 (rv2 F57): upright, the whole screen's height (its menus reach down over the deck's top)
        windows.npc_dialog.upright_full_h = portrait_h.map(|_| full_h);
    }
    events.extend(windows.npc_dialog.build(ui, &mut ctx));
    // iOS: the shop (item list, basket, amount popup) in the glass look too; a barter keeps kRO's windows,
    // magnified
    if nostalre_resources::platform::handheld()
        && !windows.npc_shop.touch_layout()
        && !crate::script::flag("NOSTALRE_NO_MAGNIFY")
    {
        use nostalre_ui_component::game::npc_shop::{INPUT_WIN_ID, OUTPUT_WIN_ID, QTY_POPUP_WIN_ID};
        let fallback = nostalre_ui::rect::Rect::new(100.0, 100.0, 570.0, 330.0);
        let ids = [INPUT_WIN_ID, OUTPUT_WIN_ID, QTY_POPUP_WIN_ID];
        let shop_events = ui.magnified(&ids, fallback, IOS_DIALOG_MAGNIFY, |ui| windows.npc_shop.build(ui, &mut ctx));
        events.extend(shop_events);
    } else {
        // pS: upright the glass shop takes the whole screen (the deck waits under it: the shop is modal), so the
        // list, the picked item's details and the basket fit under one another
        let whole = portrait_h.is_some() && windows.npc_shop.touch_layout() && windows.npc_shop.shop.is_open();
        if whole {
            ui.ctx.screen_height = full_h;
        }
        events.extend(windows.npc_shop.build(ui, &mut ctx));
        if let (true, Some(gh)) = (whole, portrait_h) {
            ui.ctx.screen_height = gh;
        }
    }
    // d46: the warp list (Teleport, Warp Portal) and the item lists (Auto Spell, egg, identify, refine, repair,
    // arrows, Change Material...) drawn larger on the phone, as the shop is
    let phone = nostalre_resources::platform::handheld() && !crate::script::flag("NOSTALRE_NO_MAGNIFY") && !crate::tv::active();
    if phone {
        use nostalre_ui_component::game::item_list_selection_window::ITEM_LIST_SELECTION_WINDOW_ID;
        use nostalre_ui_component::game::warp_list_window::WARP_LIST_WINDOW_ID;
        let fallback = nostalre_ui::rect::Rect::new(200.0, 100.0, 300.0, 300.0);
        events.extend(ui.magnified(&[WARP_LIST_WINDOW_ID], fallback, IOS_DIALOG_MAGNIFY, |ui| windows.warp_list_window.build(ui)));
        if windows.item_list_selection_window.is_glass() {
            // mC: the glass list is at the HUD's scale
            events.extend(windows.item_list_selection_window.build(ui));
        } else {
            events.extend(ui.magnified(&[ITEM_LIST_SELECTION_WINDOW_ID], fallback, IOS_DIALOG_MAGNIFY, |ui| {
                windows.item_list_selection_window.build(ui)
            }));
        }
    } else {
        events.extend(windows.warp_list_window.build(ui));
        events.extend(windows.item_list_selection_window.build(ui));
    }
    windows.system_menu.can_resurrect = windows.system_menu.dead
        && !game.session.map_properties.enable_pk()
        && !game.session.map_properties.is_siege()
        && ctx
            .character
            .inventory
            .all_items()
            .iter()
            .any(|item| TOKEN_OF_SIEGFRIED.contains(&item.item_id) && item.count > 0);
    // s111: the death dialog: a Yggdrasil Leaf (610) in the bag (said: it is not for yourself), Quit where the host can
    // close the game
    windows.system_menu.has_leaf = windows.system_menu.dead
        && ctx.character.inventory.all_items().iter().any(|item| item.item_id == 610 && item.count > 0);
    windows.system_menu.can_quit = crate::exit_hook().is_some() || !nostalre_resources::platform::handheld();
    // fx1 (rv1 I1): someone who could raise the player: a party member besides them on this map
    windows.system_menu.ally_nearby = windows.system_menu.dead && ally_on_map(ctx.party, ctx.local_aid, game.session.current_map.as_deref());
    // fx1 (rv1 I2): what the death cost, said on the dialog
    if windows.system_menu.dead {
        windows.system_menu.exp_lost = exp_loss_line(&game.death_exp_loss);
    } else {
        game.death_exp_loss.clear();
        windows.system_menu.exp_lost = None;
    }
    // d46: the death menu (Return to save point, Resurrect) larger on the phone; s111: the glass dialog is at the HUD's
    // scale already
    if phone && windows.system_menu.dead && !nostalre_ui_component::game::system_menu::SystemMenu::glass_look() {
        let fallback = nostalre_ui::rect::Rect::new(200.0, 100.0, 300.0, 300.0);
        events.extend(ui.magnified(&[nostalre_ui_component::game::system_menu::WINDOW_ID], fallback, IOS_DIALOG_MAGNIFY, |ui| {
            windows.system_menu.build(ui, &mut ctx)
        }));
    } else {
        events.extend(windows.system_menu.build(ui, &mut ctx));
    }
    // dd: the death dialog's notes (lockout, hold) into the client's log
    for line in windows.system_menu.log.drain(..) {
        tracing::info!("{line}");
    }
    events.extend(windows.item_info_window.build(ui, &mut ctx));
    events.extend(InGameWindow::build(
        &mut windows.item_pickup_notification,
        ui,
        &mut ctx,
    ));

    windows.confirm_dialog.build(ui);
    if had_disconnect_dialog && windows.confirm_dialog.state.is_none() {
        game.session.pending_disconnect_exit = true;
        game.session.disconnect_dialog_shown = false;
    }

    if let Some(result) = windows.confirm_dialog.take_result()
        && let Some(event) = game.pending_confirms.dispatch(result)
    {
        events.push(event);
    }

    events.extend(windows.context_menu.build(ui));

    events.extend(windows.map_missing_window.build(ui));

    // the level-up icons (kRO's squares) over the windows; the iOS HUD's pills were drawn with the HUD (hg)
    if !pills_with_hud {
        level_up_buttons(windows, ui, &mut ctx, menu_open, talking);
    }

    // pH: the slot picker (a long press on an empty hotbar slot), over the windows; the menu closes it
    if menu_open {
        windows.hud.slot_picker.close();
    }
    events.extend(windows.hud.slot_picker.build(ui, &mut ctx));
    // fy3 (rv4 M1): the toasts and the focus ring over every window keep still while a sheet eases in or out
    ui.motion_cut();
    // pB2: the feedback toasts (level up, quest done, stored, saved) over every window, never taking a tap
    windows.hud.toasts(ui, &ctx);
    // d20: the controller's focus in a window, over everything the windows drew
    if let Some(r) = ui.ctx.pad_focus {
        nostalre_ui_component::glass::focus_outline(ui, r);
    }
    if let Some(cancelled) = ui.draw_drag_icon() {
        if cancelled.source_id == HOTKEY_BAR_WINDOW_ID {
            // the bar is not drawn under the menu: a drag from it that ends there is not a drop off the bar
            if !windows.menu.is_open()
                && ctx.character.hotkeys.get_slot(cancelled.item_index)
                    != nostalre_game::hotkey::HotkeySlotContent::Empty
            {
                ctx.character.hotkeys.clear_slot(cancelled.item_index);
                events.push(GameEvent::RequestHotkeyChange {
                    index: cancelled.item_index as u16,
                    is_skill: false,
                    id: 0,
                    count: 0,
                });
            }
        } else if cancelled.source_id == REFINE_WINDOW_ID {
            // the item dragged out of the refine window goes back to the inventory
            ctx.character.refine.clear_item();
        } else if cancelled.source_id == INV_WINDOW_ID && ui.hovered_window().is_none() {
            if game.combat.waiting_item_throw_ack {
            } else if windows.equipment_window.is_visible() {
                windows
                    .chat_window
                    .add_system("Please close the Equipment window.".to_string());
            } else if let Some(item) = ctx
                .character
                .inventory
                .get_item(cancelled.item_index as u16)
            {
                if item.count > 1 {
                    let mut dialog = DropQuantityDialog::new(item.index, item.count, &item.name);
                    dialog.has_grf_textures = windows.drop_dialog_has_grf_textures;
                    if dialog.has_grf_textures {
                        dialog.set_texture_sizes(texture_size_fn);
                    }
                    windows.drop_quantity_dialog = Some(dialog);
                } else {
                    events.push(GameEvent::RequestDropItem {
                        index: item.index,
                        count: 1,
                    });
                    game.combat.waiting_item_throw_ack = true;
                }
            }
        }
    }

    if run_transient_dialog(
        &mut windows.drop_quantity_dialog,
        ui,
        &mut ctx,
        &mut events,
        |e| matches!(e, GameEvent::RequestDropItem { .. }),
    ) {
        game.combat.waiting_item_throw_ack = true;
    }

    if let Some(dialog) = &mut windows.guild_expel_dialog {
        dialog.has_grf_textures = windows.drop_dialog_has_grf_textures;
        if dialog.has_grf_textures {
            dialog.set_texture_sizes(texture_size_fn);
        }
    }
    run_transient_dialog(
        &mut windows.guild_expel_dialog,
        ui,
        &mut ctx,
        &mut events,
        |e| matches!(e, GameEvent::ConfirmedGuildExpel { .. }),
    );

    if let Some(dialog) = &mut windows.skill_talkbox_dialog {
        dialog.has_grf_textures = windows.drop_dialog_has_grf_textures;
        if dialog.has_grf_textures {
            dialog.set_texture_sizes(texture_size_fn);
        }
    }
    run_transient_dialog(
        &mut windows.skill_talkbox_dialog,
        ui,
        &mut ctx,
        &mut events,
        |e| matches!(e, GameEvent::ConfirmedSkillTalkbox { .. }),
    );

    run_transient_dialog(
        &mut windows.card_insert_dialog,
        ui,
        &mut ctx,
        &mut events,
        |e| matches!(e, GameEvent::RequestCardInsert { .. }),
    );

    drop(ctx);
    // fx3 (rv3 F1): the tip card waits under anything over the game (a dialog, the map, a question, the menu)
    let tip_place = TipPlace {
        held: menu_open
            || windows.npc_dialog.dialog.is_open()
            || windows.npc_shop.shop.mode.is_some()
            || windows.world_map_window.is_open()
            || windows.confirm_dialog.state.is_some()
            || windows.system_menu.dead,
        lane: windows.hud.bottom_lane(ui),
        portrait: portrait_h.is_some(),
        bar_top: windows.hud.pad_bar_top(ui),
    };
    update_broadcast_overlays(game, ui, tip_place);
    ui.ctx.screen_height = full_h;

    if ui.hovered_window().is_some() {
        ui.ctx.scroll_delta = 0.0;
    }

    events
}

/// Builds a transient dialog held in `slot`, clears the slot when the dialog
/// emits its confirm event or a `DialogClosed`, and appends its events (minus
/// `DialogClosed`) to `events`. Returns whether the confirm event fired, so the
/// caller can run any follow-up side effect. A no-op when the slot is empty.
fn run_transient_dialog<D: InGameWindow>(
    slot: &mut Option<D>,
    ui: &mut UiFrame,
    ctx: &mut BuildCtx,
    events: &mut Vec<GameEvent>,
    is_confirm: impl Fn(&GameEvent) -> bool,
) -> bool {
    let Some(dialog) = slot.as_mut() else {
        return false;
    };
    let dialog_events = InGameWindow::build(dialog, ui, ctx);
    let confirmed = dialog_events.iter().any(&is_confirm);
    if confirmed
        || dialog_events
            .iter()
            .any(|e| matches!(e, GameEvent::DialogClosed))
    {
        *slot = None;
    }
    events.extend(
        dialog_events
            .into_iter()
            .filter(|e| !matches!(e, GameEvent::DialogClosed)),
    );
    confirmed
}

const BOSS_MARK_COLOR: [f32; 3] = [1.0, 0.2, 0.2];
/// A Crimson Marker's square: kRO's minimap draws it in 0xffff0000 (0x76d3a0)
const CRIMSON_MARK_COLOR: [f32; 3] = [1.0, 0.0, 0.0];

/// An NPC's navigation guide's cell (0x08e2): ours, kRO draws its guide in a window of its own
const NAVIGATION_MARK_COLOR: [f32; 3] = [0.2, 0.9, 1.0];

/// The marks the server puts on the minimap: quest markers, its mark channel (`ZC_COMPASS` viewpoints), the units
/// a Crimson Marker marks, the Convex Mirror's MVP and an NPC's navigation guide
struct ServerMarks<'a> {
    quest_markers: &'a HashMap<u32, QuestMarker>,
    marks: &'a MinimapMarks,
    crimson_marks: &'a CrimsonMarks,
    boss_mark: Option<&'a BossMark>,
    navigation: Option<&'a Navigation>,
}

/// mw: the minimap's own mark for each warp the server has on `map` (world.txt, its mod on): kRO paints exits into
/// the image, but not always where the server has them
/// fx1 (rv1 I2): "Lost 12 base EXP · 9 job EXP", or nothing when the death cost none
pub(crate) fn exp_loss_line(loss: &[(u64, bool)]) -> Option<String> {
    let sum = |base: bool| loss.iter().filter(|l| l.1 == base).map(|l| l.0).sum::<u64>();
    let parts: Vec<String> = [(sum(true), "base"), (sum(false), "job")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, k)| format!("{n} {k} EXP"))
        .collect();
    (!parts.is_empty()).then(|| format!("Lost {}", parts.join(" · ")))
}

/// fx1 (rv1 I1): another party member on the player's map (someone could raise them)
fn ally_on_map(party: Option<&Party>, me: u32, map: Option<&str>) -> bool {
    let (Some(party), Some(map)) = (party, map) else {
        return false;
    };
    let key = nostalre_game::map_key(map);
    party.members.iter().any(|m| m.aid != me && m.online && nostalre_game::map_key(&m.map) == key)
}

/// fx1 (rv1 B2): a skill waiting for its target: its name, and which of the set's slots holds it
fn armed_view(game: &GameState, slots: &nostalre_ui_component::hud::TouchSlots) -> Option<(String, Option<usize>)> {
    let pending = game.pending_casts.pending_skill_target?;
    let skill = pending.skill();
    let name = game.data_table.skill_name_for(skill).to_string();
    let at = slots.faces.iter().position(|f| {
        f.as_ref().is_some_and(|f| matches!(f.content, nostalre_game::hotkey::HotkeySlotContent::Skill { skill: s, .. } if s == skill))
    });
    Some((name, at))
}

fn warp_markers(map: &str) -> Vec<MinimapMarker> {
    minimap_dots::warp_marks(map)
        .into_iter()
        .map(|(x, y)| MinimapMarker { x: f32::from(x), y: f32::from(y), marker_type: MarkerType::Warp, name: None })
        .collect()
}

/// What the minimap marks: party members and same-map guild members, and the server's marks. NPCs are absent, as
/// in the original; warps are added by [`warp_markers`] (mw).
fn collect_minimap_markers(
    party: Option<&Party>,
    guild: Option<&Guild>,
    server: ServerMarks,
    current_map: Option<&str>,
    local_aid: u32,
) -> Vec<MinimapMarker> {
    let ServerMarks {
        quest_markers,
        marks,
        crimson_marks,
        boss_mark,
        navigation,
    } = server;
    let mut markers = Vec::new();
    let current_map = current_map.map(nostalre_game::map_key);
    if let Some(party) = party {
        for member in &party.members {
            if member.aid == local_aid
                || !member.online
                || !member.has_live_position
                || current_map.as_deref() != Some(nostalre_game::map_key(&member.map).as_str())
            {
                continue;
            }
            markers.push(MinimapMarker {
                x: member.x as f32,
                y: member.y as f32,
                marker_type: MarkerType::PartyMember {
                    leader: member.leader,
                },
                name: Some(member.name.clone()),
            });
        }
    }
    if let Some(guild) = guild {
        for member in &guild.members {
            if member.aid == local_aid || !member.has_live_position {
                continue;
            }
            markers.push(MinimapMarker {
                x: member.x as f32,
                y: member.y as f32,
                marker_type: MarkerType::GuildMember,
                name: None,
            });
        }
    }
    // kRO's minimap takes the markers with a colour (0x7d03e0)
    for marker in quest_markers.values().filter(|marker| marker.color != 0) {
        markers.push(MinimapMarker {
            x: marker.x as f32,
            y: marker.y as f32,
            marker_type: MarkerType::QuestMark(quest_marker_color(marker.color)),
            name: None,
        });
    }
    for mark in marks.iter() {
        markers.push(MinimapMarker {
            x: mark.x as f32,
            y: mark.y as f32,
            marker_type: MarkerType::Mark(mark.rgb()),
            name: None,
        });
    }
    if let Some((x, y)) = navigation
        .zip(current_map.as_deref())
        .and_then(|(nav, map)| nav.cell_on(map))
    {
        markers.push(MinimapMarker {
            x: f32::from(x),
            y: f32::from(y),
            marker_type: MarkerType::Mark(NAVIGATION_MARK_COLOR),
            name: None,
        });
    }
    for mark in crimson_marks.iter().filter(|m| m.shown()) {
        markers.push(MinimapMarker {
            x: f32::from(mark.x),
            y: f32::from(mark.y),
            marker_type: MarkerType::Square(CRIMSON_MARK_COLOR),
            name: None,
        });
    }
    if let Some(boss) = boss_mark {
        markers.push(MinimapMarker {
            x: boss.x as f32,
            y: boss.y as f32,
            marker_type: MarkerType::Mark(BOSS_MARK_COLOR),
            name: Some(boss.name.clone()),
        });
    }
    markers
}

fn sync_party_live_state(game: &mut GameState) {
    let local_aid = game
        .session
        .login_session
        .as_ref()
        .map(|s| s.account_id)
        .unwrap_or(0);
    if let Some(party) = &mut game.party {
        for m in &mut party.members {
            if m.aid == local_aid {
                m.hp = Some(game.character.hp);
                m.max_hp = Some(game.character.max_hp);
                if let Some(p) = game.world.entities.player() {
                    (m.x, m.y) = p.movement.cell_position();
                }
            } else if let Some(e) = game
                .world
                .entities
                .get(game.world.entities.resolve_key(m.aid))
            {
                if let (Some(hp), Some(max_hp)) = (e.hp, e.max_hp) {
                    m.hp = Some(hp);
                    m.max_hp = Some(max_hp);
                }
                (m.x, m.y) = e.movement.cell_position();
                // On-screen beats waiting for the next position packet; a member
                // who is on our map but out of view keeps the packet's answer.
                m.has_live_position = true;
            }
        }
    }
}

/// Storage moves the windows asked for, as the storage window starts them (asking how many of a stack)
fn storage_moves(windows: &mut Windows, character: &mut Character, events: &mut Vec<GameEvent>) {
    let moves: Vec<(bool, u16)> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::RequestDepositItem { index } => Some((true, *index)),
            GameEvent::RequestWithdrawItem { index } => Some((false, *index)),
            _ => None,
        })
        .collect();
    if moves.is_empty() {
        return;
    }
    events.retain(|e| {
        !matches!(
            e,
            GameEvent::RequestDepositItem { .. } | GameEvent::RequestWithdrawItem { .. }
        )
    });
    for (deposit, index) in moves {
        let started = if deposit {
            windows.storage_window.begin_deposit_body(character, index)
        } else {
            windows.storage_window.begin_withdraw(character, index)
        };
        events.extend(started);
    }
}

/// fx3 (rv3 F1): where the tip card may go this frame
struct TipPlace {
    /// Something is over the game: the card waits (its clock stopped)
    held: bool,
    /// The touch HUD's free lane along the bottom (between the stick and the buttons)
    lane: Option<(f32, f32)>,
    /// Upright: the screen's height is the game's part (the deck under it)
    portrait: bool,
    /// The controller bar's top: the card ends above it (it lay over the hotbar on Windows)
    bar_top: Option<f32>,
}

const TIP_CARD_ID: nostalre_ui::frame::WidgetId = nostalre_ui::frame::WidgetId(0x7f3_0001);

/// fx3 (rv3 F1): the tip card: a glass pill in the lower part of the game, a gold "Tip" tag, the tip at body size
/// (two lines at most); a tap puts it away
fn draw_tip_card(game: &mut GameState, ui: &mut UiFrame, place: &TipPlace) {
    use nostalre_ui_component::glass as g;
    let Some((text, alpha)) = game.broadcast.tip.current() else {
        return;
    };
    let text = text.to_string();
    let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let (lx0, lx1) = match place.lane.filter(|_| place.bar_top.is_none()) {
        Some((a, b)) if b - a > 240.0 => (a, b),
        _ => (12.0, sw - 12.0),
    };
    let scale = g::BODY;
    let tag_scale = 0.95;
    let tag = "Tip";
    let (pad, gap) = (16.0, 10.0);
    let tag_w = (g::measure_bold(ui, tag, tag_scale) + 16.0).ceil();
    let max_w = (lx1 - lx0).min(640.0);
    let text_room = max_w - 2.0 * pad - tag_w - gap;
    let mut lines = g::wrap(ui, &text, text_room.max(80.0), scale);
    lines.truncate(3);
    let widest = lines.iter().map(|l| g::measure(ui, l, scale)).fold(0.0f32, f32::max);
    let lh = g::line(ui, scale);
    let w = (2.0 * pad + tag_w + gap + widest).ceil();
    let h = (lines.len() as f32 * lh + 22.0).ceil();
    // landscape touch: above the EXP bar in the lane; upright: just above the deck; else the lower middle
    // (upright: clear of Chat's one-time "Hold for quick menu" pill just over the deck)
    // the controller's bar first (playtest: with a controller the card lay over the hotbar; the touch lane is no lane
    // while the bar shows)
    let bottom = if let Some(t) = place.bar_top {
        t - 8.0
    } else if place.portrait {
        sh - 58.0
    } else if place.lane.is_some() {
        sh - 64.0
    } else {
        sh * 0.80
    };
    let x = ((lx0 + lx1 - w) / 2.0).floor();
    let rise = (1.0 - alpha) * 10.0;
    let r = nostalre_ui::rect::Rect::new(x, (bottom - h + rise).floor(), w, h);
    g::panel(ui, r, 14.0f32.min(h / 2.0), alpha);
    let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    let tag_h = (g::line(ui, tag_scale) + 6.0).ceil();
    let tag_r = nostalre_ui::rect::Rect::new(r.x + pad, r.y + 11.0 + (lh - tag_h) / 2.0, tag_w, tag_h);
    g::push(ui, g::rounded_grad(tag_r, tag_h / 2.0, fade(g::GOLD_LIGHT), fade(g::GOLD)));
    g::text_centered(ui, tag_r.x + tag_r.w / 2.0, g::baseline_in(ui, tag_r, tag_scale), tag, fade(g::INK), tag_scale);
    let tx = tag_r.x + tag_w + gap;
    for (i, l) in lines.iter().enumerate() {
        let top = r.y + 11.0 + i as f32 * lh;
        g::text(ui, tx, g::baseline(ui, top, scale), l, fade(g::INK), scale);
    }
    if !ui.ctx.pad_labels && ui.interact(TIP_CARD_ID, r).clicked() && !ui.window_over(ui.ctx.mouse_x, ui.ctx.mouse_y) {
        tracing::info!("tip card: put away");
        game.broadcast.tip.dismiss();
    }
}

fn update_broadcast_overlays(game: &mut GameState, ui: &mut UiFrame, tip: TipPlace) {
    let now = ui.elapsed_secs;
    let dt = game
        .broadcast
        .broadcast_last_elapsed
        .map_or(0.0, |last| (now - last).clamp(0.0, 0.1));
    game.broadcast.broadcast_last_elapsed = Some(now);

    game.broadcast.poptip.tick(dt);
    game.broadcast.notice.tick(dt);
    let sheet = nostalre_ui_component::glass::sheet_on_screen(ui).is_some();
    game.broadcast.tip.tick(dt, tip.held || sheet);
    if !tip.held && !sheet {
        draw_tip_card(game, ui, &tip);
    }
    // fe: under a glass sheet (the menu, a shop...) the notices wait: drawn over everything, a red tip lay across the
    // menu's tabs. They are in the chat too
    if nostalre_ui_component::glass::sheet_on_screen(ui).is_some() {
        return;
    }
    draw_broadcast_poptip(game, ui);
    draw_notice_window(game, ui);
    update_map_title(game, ui, dt);
    update_broadcast_banner(game, ui, dt);
}

/// The map's title on entering it, laid out as kRO's 0x9285e0/0x929ab0 lay it: the banner (every
/// `display_mapname` image is 500 by 190) scaled to a fifth of the screen's height, centred, its top at 0.12 of
/// the height; the subtitle 16 and the main title 44 of the banner's pixels high, centred, their tops at 72 and 95;
/// white, the whole faded as the banner fades
fn update_map_title(game: &mut GameState, ui: &mut UiFrame, dt: f32) {
    const BANNER: (f32, f32) = (500.0, 190.0);
    const SUB: (f32, f32) = (16.0, 72.0);
    const MAIN: (f32, f32) = (44.0, 95.0);
    let Some(banner) = &mut game.session.map_title else {
        return;
    };
    if !banner.tick(dt) {
        game.session.map_title = None;
        return;
    }
    let (screen_w, screen_h) = (ui.ctx.screen_width, ui.ctx.screen_height);
    let height = screen_h * 0.2;
    let scale = height / BANNER.1;
    let width = BANNER.0 * scale;
    let top = screen_h * 0.12;
    let alpha = banner.alpha();
    let (v, i) = nostalre_ui::draw::quad_vertices(
        (screen_w - width) / 2.0,
        top,
        width,
        height,
        [1.0, 1.0, 1.0, alpha],
    );
    ui.draw_calls.push(nostalre_ui::draw::DrawCall {
        vertices: v.into(),
        indices: i.into(),
        texture: nostalre_ui::draw::TextureRef::Named(banner.title.background.clone().into()),
    });
    for (text, (size, y)) in [
        (&banner.title.sub_title, SUB),
        (&banner.title.main_title, MAIN),
    ] {
        let text_scale = size * scale / ui.atlas.line_height;
        let text_w = ui.atlas.measure_text(text) * text_scale;
        let baseline = top + y * scale + ui.atlas.ascent * text_scale;
        let (v, i) = nostalre_ui::draw::text_vertices_scaled(
            text,
            (screen_w - text_w) / 2.0,
            baseline,
            [1.0, 1.0, 1.0, alpha],
            ui.atlas,
            text_scale,
        );
        if !v.is_empty() {
            ui.draw_calls.push(nostalre_ui::draw::DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: nostalre_ui::draw::TextureRef::FontAtlas,
            });
        }
    }
}

/// kRO's notice window as the 2025 rig shows it (2026-10-19): centred, its top 51 pixels down (0x7b7ef0 moves it
/// to y 0x33), a dark see-through box with a grey border, the line in its colour
fn draw_notice_window(game: &GameState, ui: &mut UiFrame) {
    const TOP: f32 = 51.0;
    const PAD_X: f32 = 8.0;
    const PAD_Y: f32 = 3.0;
    const FILL: [f32; 4] = [0.0, 0.0, 0.0, 0.5];
    const BORDER: [f32; 4] = [90.0 / 255.0, 90.0 / 255.0, 90.0 / 255.0, 1.0];
    let Some((text, color)) = game.broadcast.notice.current() else {
        return;
    };
    let width = ui.atlas.measure_text(text) + PAD_X * 2.0;
    let height = ui.atlas.line_height + PAD_Y * 2.0;
    let x = ui.ctx.screen_width * 0.5 - width * 0.5;
    let quads = [
        (x, TOP, width, height, FILL),
        (x, TOP, width, 1.0, BORDER),
        (x, TOP + height - 1.0, width, 1.0, BORDER),
        (x, TOP, 1.0, height, BORDER),
        (x + width - 1.0, TOP, 1.0, height, BORDER),
    ];
    for (qx, qy, qw, qh, qc) in quads {
        let (v, i) = nostalre_ui::draw::quad_vertices(qx, qy, qw, qh, qc);
        ui.draw_calls.push(nostalre_ui::draw::DrawCall {
            vertices: v.into(),
            indices: i.into(),
            texture: nostalre_ui::draw::TextureRef::White,
        });
    }
    ui.text(x + PAD_X, TOP + PAD_Y + ui.atlas.ascent, text, color);
}

fn draw_broadcast_poptip(game: &mut GameState, ui: &mut UiFrame) {
    const BASE_Y: f32 = 90.0;
    if game.broadcast.poptip.is_empty() {
        return;
    }
    let center_x = ui.ctx.screen_width * 0.5;
    let line_h = ui.atlas.line_height + 4.0;
    const PAD: f32 = 4.0;
    for (index, (text, alpha)) in game.broadcast.poptip.iter().enumerate() {
        let width = ui.atlas.measure_text(text);
        let x = center_x - width * 0.5;
        let y = BASE_Y - index as f32 * line_h;

        let box_w = width + PAD * 2.0;
        let box_h = ui.atlas.line_height + PAD * 2.0;
        let box_x = x - PAD;
        let box_y = y - ui.atlas.line_height * 0.5 - PAD;
        let (bg_v, bg_i) = nostalre_ui::draw::quad_vertices(
            box_x,
            box_y,
            box_w,
            box_h,
            [0.0, 0.0, 0.0, 0.8 * alpha],
        );
        ui.draw_calls.push(nostalre_ui::draw::DrawCall {
            vertices: bg_v.into(),
            indices: bg_i.into(),
            texture: nostalre_ui::draw::TextureRef::White,
        });

        ui.text(x, y, text, [1.0, 1.0, 1.0, alpha]);
    }
}

fn update_broadcast_banner(game: &mut GameState, ui: &mut UiFrame, dt: f32) {
    const BAR_Y: f32 = 40.0;
    const BAR_H: f32 = 24.0;
    const BG_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 0.7];
    const TEXT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

    if !game.broadcast.banner.visible() {
        return;
    }
    game.broadcast.banner.tick(dt);

    let Some(render) = game.broadcast.banner.render() else {
        return;
    };
    let text_width = ui.atlas.measure_text(render.text);
    if game.broadcast.banner.current_scrolled_off(text_width) {
        game.broadcast.banner.advance();
        return;
    }

    let center_x = ui.ctx.screen_width * 0.5;
    let bar_left = center_x - render.half_width;
    let bar_right = center_x + render.half_width;

    let (bg_v, bg_i) =
        nostalre_ui::draw::quad_vertices(bar_left, BAR_Y, render.half_width * 2.0, BAR_H, BG_COLOR);
    ui.draw_calls.push(nostalre_ui::draw::DrawCall {
        vertices: bg_v.into(),
        indices: bg_i.into(),
        texture: nostalre_ui::draw::TextureRef::White,
    });

    let text_x = bar_left + render.text_offset_x;
    let baseline_y = BAR_Y + (BAR_H + ui.atlas.ascent) * 0.5;
    let (tv, ti) = nostalre_ui::draw::text_vertices_clipped(
        render.text,
        text_x,
        baseline_y,
        TEXT_COLOR,
        ui.atlas,
        bar_left,
        bar_right,
    );
    if !tv.is_empty() {
        ui.draw_calls.push(nostalre_ui::draw::DrawCall {
            vertices: tv.into(),
            indices: ti.into(),
            texture: nostalre_ui::draw::TextureRef::FontAtlas,
        });
    }
}

/// An entity's cast for a HUD bar, none for the skills whose overhead bar is hidden too
fn cast_of(game: &GameState, entity: &Entity) -> Option<CastInfo> {
    entity.cast_progress()?;
    let skill = entity.active_skill?;
    if casting_skill(skill).hide_cast_bar {
        return None;
    }
    Some(CastInfo {
        name: game.data_table.skill_name_for(skill).to_string(),
        remaining: entity.cast_remaining,
        total: entity.cast_total_duration,
    })
}

fn player_cast(game: &GameState) -> Option<CastInfo> {
    cast_of(game, game.world.entities.player()?)
}

/// HP as the server last told it: 0x0977's numbers, else what the name packet carried
fn unit_hp(entity: &Entity) -> Option<f32> {
    entity.hp_percentage().or_else(|| {
        let info = entity.mob_info.as_ref()?;
        match (info.hp, info.max_hp, info.hp_percent) {
            (Some(hp), Some(max), _) if max > 0 => Some(hp as f32 / max as f32),
            (_, _, Some(percent)) => Some(f32::from(percent) / 100.0),
            _ => None,
        }
    })
}

fn unit_of(entity: &Entity) -> Unit {
    Unit {
        name: entity.name.clone().unwrap_or_default(),
        hp: unit_hp(entity),
    }
}

/// Alive: a dead unit lingers while it fades out, keeping its last target, and its HP reaches 0
/// before the vanish that kills it does
fn is_alive(entity: &Entity) -> bool {
    !entity.pending_death
        && entity.state() != EntityState::Dead
        && !entity.is_fading()
        && entity.hp != Some(0)
}

/// The player as a target's target: HP from the character, which the server keeps current
fn player_unit(game: &GameState) -> Unit {
    let c = &game.character;
    Unit {
        name: c.name.clone(),
        hp: (c.max_hp > 0).then(|| c.hp as f32 / c.max_hp as f32),
    }
}

fn is_combatant(entity: &Entity) -> bool {
    is_alive(entity)
        && matches!(
            entity.category(),
            EntityCategory::Monster | EntityCategory::Player
        )
}

/// What is being attacked, else the last enemy attacked while it is still in sight
/// (`docs/nostalre-hud.md`, "The target")
/// d27c: a monster's HP as the server's numbers: the last HP packet (ZC_HP_INFO, sent once it is hurt), else the
/// matchup's answer (asked of the map server when it was targeted, before any hurt); none otherwise
pub(crate) fn hp_numbers(game: &GameState, entity: &Entity) -> Option<(u32, u32)> {
    if entity.category() != EntityCategory::Monster {
        return None;
    }
    if let (Some(hp), Some(max)) = (entity.hp, entity.max_hp)
        && max > 0
    {
        return Some((hp, max));
    }
    game.character
        .matchup
        .last(entity.id)
        .filter(|m| m.status == 0 && m.max_hp > 0)
        .map(|m| (m.hp.max(0) as u32, m.max_hp as u32))
}

/// d38b: changes of what the target box shows since the last per-second frame line
pub(crate) static BOX_CHANGES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// d38b: the box's last changes (id's last 4 digits : which source; +m with the matchup row)
pub(crate) static BOX_RECENT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn hud_target(game: &GameState, focus: Option<u32>) -> Option<TargetInfo> {
    let entities = &game.world.entities;
    // d27b: the controller's soft-locked monster first (the top frame names what A would hit)
    let entity = [
        focus,
        game.combat.attack_target_id,
        game.combat.last_attacked_enemy,
    ]
    .into_iter()
    .flatten()
    .filter_map(|id| entities.get(id))
    .find(|e| is_combatant(e))?;
    let level = entity
        .mob_info
        .as_ref()
        .and_then(|m| m.level)
        .or_else(|| u16::try_from(entity.base_level).ok().filter(|&l| l > 0));
    let player_id = entities.player().map(|p| p.id);
    let aim = entity
        .target_gid
        .or(entity.cast_target_gid)
        .and_then(|gid| {
            if Some(gid) == player_id {
                Some(player_unit(game))
            } else {
                entities.get(gid).map(unit_of)
            }
        });
    Some(TargetInfo {
        id: entity.id,
        unit: unit_of(entity),
        level,
        // fx1 (rv1 D1): the server's flag, else its mob_db (Class: Boss, MVP): the flag alone is seldom set
        boss: entity.is_boss || nostalre_game::combat_feel::is_boss_mob(entity.job),
        cast: cast_of(game, entity),
        target: aim,
        hp_numbers: hp_numbers(game, entity),
        // d27: a monster's matchup, the map server's last answer
        matchup: (entity.category() == EntityCategory::Monster)
            .then(|| game.character.matchup.last(entity.id))
            .flatten()
            .filter(|m| m.status == 0)
            .map(|m| nostalre_ui_component::hud::MatchupView::of(&m)),
    })
}

fn place(game: &GameState) -> Option<Place> {
    let map = game.session.current_map.clone()?;
    let (x, y) = game.world.entities.player()?.movement.cell_position();
    Some(Place { map, x, y })
}

/// Monsters whose last attack went at the player
fn attackers(game: &GameState) -> Vec<Unit> {
    let entities = &game.world.entities;
    let Some(player) = entities.player() else {
        return Vec::new();
    };
    entities
        .iter()
        .filter(|e| {
            e.category() == EntityCategory::Monster
                && is_alive(e)
                && e.target_gid == Some(player.id)
        })
        .map(unit_of)
        .collect()
}

/// iOS: the NPC service windows (Kafra storage, refine, stylist) drawn larger, as the NPC talk and the shops
fn dispatch_window_ios(
    windows: &mut Windows,
    win_id: WidgetId,
    ui: &mut UiFrame,
    ctx: &mut BuildCtx,
    events: &mut Vec<GameEvent>,
) {
    use nostalre_ui_component::game::{
        refine_window::REFINE_WINDOW_ID, storage_window::STORAGE_WINDOW_ID,
        stylist_window::STYLIST_WINDOW_ID,
    };
    use nostalre_ui_component::game::quest_window::{QUEST_DETAIL_WINDOW_ID, QUEST_WINDOW_ID};
    // the quest list is a glass sheet at the HUD's scale on iOS (quest_window.rs `build_touch`): not magnified, and
    // built after the minimap (`build_in_game_ui`), which it covers
    if nostalre_resources::platform::handheld() && win_id == QUEST_WINDOW_ID {
        return;
    }
    // ta: the Journal in the menu's frame is built after the menu (`build_in_game_ui`), over it
    if win_id == nostalre_ui_component::game::journal_window::JOURNAL_WINDOW_ID && windows.journal_window.embed.is_some() {
        return;
    }
    let magnify = nostalre_resources::platform::handheld()
        && !crate::script::flag("NOSTALRE_NO_MAGNIFY")
        // d22: not on the TV (its scale is for a room's distance already)
        && !crate::tv::active()
        // s111: the storage is a glass sheet at the HUD's scale (storage_glass.rs): not magnified
        && !(win_id == STORAGE_WINDOW_ID
            && nostalre_ui_component::game::storage_window::StorageWindow::glass_look())
        // pB2: the refine too (refine_window.rs `build_glass`)
        && !(win_id == REFINE_WINDOW_ID
            && nostalre_ui_component::game::refine_window::RefineWindow::glass_look())
        // pE: the windows restyled as glass sheets (glass_sheet.rs `is_glass`)
        && !nostalre_ui_component::glass_sheet::is_glass(win_id)
        && [
            STORAGE_WINDOW_ID,
            REFINE_WINDOW_ID,
            STYLIST_WINDOW_ID,
            // d45: the cart and the companions' windows, opened from the menu on the phone
            nostalre_ui_component::game::cart_window::CART_WINDOW_ID,
            nostalre_ui_component::game::homun_window::HOMUN_WINDOW_ID,
            nostalre_ui_component::game::homun_skill_window::HOMUN_SKILL_WINDOW_ID,
            nostalre_ui_component::game::pet_window::PET_WINDOW_ID,
            nostalre_ui_component::game::mercenary_window::MERCENARY_WINDOW_ID,
            nostalre_ui_component::game::mercenary_skill_window::MERCENARY_SKILL_WINDOW_ID,
            // d46: forging and vending, the card list, the cart picker
            nostalre_ui_component::game::make_item_window::MAKE_ITEM_WINDOW_ID,
            nostalre_ui_component::game::vending_setup_window::VENDING_SETUP_WINDOW_ID,
            nostalre_ui_component::game::card_insert_dialog::CARD_INSERT_WINDOW_ID,
            nostalre_ui_component::game::cart_select_window::CART_SELECT_WINDOW_ID,
            // kRO's quest detail window, should one open: larger, as the others
            QUEST_DETAIL_WINDOW_ID,
        ]
        .contains(&win_id);
    if magnify {
        let fallback = nostalre_ui::rect::Rect::new(200.0, 100.0, 300.0, 300.0);
        ui.magnified(&[win_id], fallback, IOS_DIALOG_MAGNIFY, |ui| {
            dispatch_window(windows, win_id, ui, ctx, events)
        });
    } else {
        dispatch_window(windows, win_id, ui, ctx, events);
    }
}

fn dispatch_window(
    windows: &mut Windows,
    win_id: WidgetId,
    ui: &mut UiFrame,
    ctx: &mut BuildCtx,
    events: &mut Vec<GameEvent>,
) {
    let Some((_, dispatch)) = REGISTRY.iter().find(|(id, _)| *id == win_id) else {
        return;
    };
    // The frameless HUD shows what basic info holds
    if win_id == BASIC_INFO_WINDOW_ID && windows.hud.is_modern() {
        return;
    }
    match dispatch {
        Dispatch::Trait(acc) => events.extend(acc(windows).build(ui, ctx)),
        Dispatch::VendingAvailable => {
            events.extend(windows.vending_setup_window.build_available(ui, ctx))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::minimap_mark::MarkAction;
    use nostalre_game::navigation::{NavServices, NavTarget};

    #[test]
    fn the_death_line_says_what_was_lost() {
        assert_eq!(exp_loss_line(&[]), None);
        assert_eq!(exp_loss_line(&[(9, false)]).as_deref(), Some("Lost 9 job EXP"));
        assert_eq!(exp_loss_line(&[(12, true), (9, false), (3, true)]).as_deref(), Some("Lost 15 base EXP · 9 job EXP"));
    }
    use nostalre_game::party::PartyMember;

    fn member(aid: u32, name: &str, map: &str, leader: bool, live: bool) -> PartyMember {
        PartyMember {
            aid,
            name: name.to_string(),
            map: map.to_string(),
            leader,
            online: true,
            hp: None,
            max_hp: None,
            x: 100,
            y: 120,
            has_live_position: live,
            ..Default::default()
        }
    }

    #[test]
    fn only_same_map_party_members_guilds_and_server_marks_are_marked() {
        let mut party = Party::new("Adventurers".to_string());
        party.members = vec![
            member(1, "Me", "prontera.gat", false, true),
            member(2, "Leader", "prontera.gat", true, true),
            member(3, "Lidia", "prontera.gat", false, true),
            // Left our map: the server cleared their position.
            member(4, "Garm", "prontera.gat", false, false),
            member(5, "Sohee", "payon.gat", false, true),
        ];
        let mut offline = member(6, "Afk", "prontera.gat", false, true);
        offline.online = false;
        party.members.push(offline);

        let mut marks = MinimapMarks::default();
        marks.apply(0, MarkAction::Show, 134, 221, 0xFF0000, 0.0);

        let mut quest_markers = HashMap::new();
        quest_markers.insert(
            900,
            QuestMarker {
                x: 50,
                y: 60,
                effect: 1,
                color: 2,
            },
        );

        let boss = BossMark {
            x: 100,
            y: 100,
            name: "Baphomet".to_string(),
        };
        let mut crimson = CrimsonMarks::default();
        crimson.apply(77, 30, 40);
        // Ended early: rAthena's -1, -1, kept by its count but not drawn
        crimson.apply(78, -1, -1);
        let navigation = Navigation {
            map: "prontera".into(),
            target: NavTarget::Cell { x: 150, y: 180 },
            services: NavServices::default(),
            hide_window: true,
        };
        let markers = collect_minimap_markers(
            Some(&party),
            None,
            ServerMarks {
                quest_markers: &quest_markers,
                marks: &marks,
                crimson_marks: &crimson,
                boss_mark: Some(&boss),
                navigation: Some(&navigation),
            },
            Some("prontera"),
            1,
        );

        let party_names: Vec<(&str, bool)> = markers
            .iter()
            .filter_map(|m| match (m.marker_type, &m.name) {
                (MarkerType::PartyMember { leader }, Some(name)) => Some((name.as_str(), leader)),
                _ => None,
            })
            .collect();
        assert_eq!(party_names, vec![("Leader", true), ("Lidia", false)]);

        let mark_colors: Vec<[f32; 3]> = markers
            .iter()
            .filter_map(|m| match m.marker_type {
                MarkerType::Mark(c) | MarkerType::QuestMark(c) => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(
            mark_colors,
            vec![
                quest_marker_color(2),
                [1.0, 0.0, 0.0],
                NAVIGATION_MARK_COLOR,
                BOSS_MARK_COLOR
            ],
            "quest marker, the viewpoint mark, the navigation guide's cell and the MVP, all on the mark channel"
        );
        let squares: Vec<(f32, f32)> = markers
            .iter()
            .filter(|m| matches!(m.marker_type, MarkerType::Square(c) if c == CRIMSON_MARK_COLOR))
            .map(|m| (m.x, m.y))
            .collect();
        assert_eq!(squares, vec![(30.0, 40.0)], "the shown Crimson Marker only");
        assert_eq!(markers.len(), 7, "no NPC or portal markers");
    }

    #[test]
    fn the_minimap_marks_the_warps_kro_does_not_paint() {
        // mw: both of Geffen B3's warps (the way up, the stairs to B4 restored) are painted by kRO: no second mark
        assert!(warp_markers("gef_dun02").is_empty());
        // Prontera's doors are not painted: marked
        let marks = warp_markers("prontera");
        assert!(marks.len() > 10 && marks.iter().all(|m| m.marker_type == MarkerType::Warp));
    }
}

/// The level-up buttons (iOS HUD: "+ Stat points" / "+ Skill points" pills; kRO's squares otherwise) and what a tap
/// on one opens. The pills wait under the menu (it covers the HUD) and show again when it closes; d20: a pill only
/// while its points buy something; d19: in controller mode they give way to the HUD's small badges
fn level_up_buttons(windows: &mut Windows, ui: &mut UiFrame, ctx: &mut BuildCtx, menu_open: bool, talking: bool) {
    windows.levelup_notification.stat_spendable = ctx.character.can_raise_a_stat();
    windows.levelup_notification.skill_spendable = ctx.character.can_learn_a_skill();
    windows.levelup_notification.stat_points = ctx.character.status_point;
    windows.levelup_notification.skill_points = ctx.character.skill_point;
    // fy1 (rv4 H4): not over the quick menu ring (upright "+31 Stats" covered its Sit)
    let wheel_up = windows.hud.input.touch_wheel.is_some() || windows.hud.input.pad.as_ref().is_some_and(|p| p.wheel.is_some());
    let levelup = if (menu_open || talking || wheel_up || (windows.hud.input.pad.is_some() && !windows.hud.portrait)) && windows.hud.mobile {
        LevelUpClick::None
    } else {
        windows.levelup_notification.build(ui)
    };
    match levelup {
        LevelUpClick::Base if windows.hud.is_modern() => windows.menu.open_on(HotkeyAction::ToggleStatus),
        LevelUpClick::Job if windows.hud.is_modern() => windows.menu.open_on(HotkeyAction::ToggleSkillTree),
        LevelUpClick::Base => windows.status_window.open(),
        LevelUpClick::Job => ctx.character.skills.open(),
        LevelUpClick::None => {}
    }
    // wz: the tap is the pill's: the menu drawn this frame does not take it too (playtest: "+ Stats" opened
    // Equipment, its tab under the finger)
    if levelup != LevelUpClick::None {
        ui.ctx.mouse_clicked = false;
    }
}
