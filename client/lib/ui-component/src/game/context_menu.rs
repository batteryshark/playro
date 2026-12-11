use crate::helper::window_chrome::text_color;
use nostalre_game::event::GameEvent;
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

const MENU_BASE_ID: u32 = 4700;
const ITEM_W: f32 = 120.0;
const ITEM_H: f32 = 18.0;

#[derive(Clone)]
pub enum ContextMenuAction {
    InviteToParty {
        target_aid: u32,
    },
    RequestTrade {
        target_aid: u32,
    },
    AdoptBaby {
        target_aid: u32,
    },
    Whisper {
        name: String,
    },
    ChangeGuildPosition {
        aid: u32,
        gid: u32,
        position_id: i32,
    },
    ExpelFromGuild {
        aid: u32,
        gid: u32,
        name: String,
    },
    GuildLeave,
    GuildInvite {
        target_aid: u32,
    },
    GuildAlly {
        target_aid: u32,
    },
    GuildHostile {
        target_aid: u32,
    },
    CompanionShowInfo {
        is_mercenary: bool,
    },
    CompanionFeed,
    CompanionStandby {
        is_mercenary: bool,
    },
    CompanionPatrol {
        is_mercenary: bool,
    },
    CompanionAiConfig,
    KickFromChatRoom {
        name: String,
    },
    ChangeChatOwner {
        name: String,
    },
    PetShowInfo,
    PetFeed,
    PetCommand {
        csub: i8,
    },
    GiveMannerPoint {
        target_aid: u32,
        positive: bool,
    },
    AccountName {
        aid: u32,
    },
}

pub struct ContextMenuItem {
    pub label: String,
    pub action: ContextMenuAction,
}

#[derive(Default)]
pub struct ContextMenu {
    open: bool,
    x: f32,
    y: f32,
    items: Vec<ContextMenuItem>,
    /// tp: the menu's heading on a handheld (the player's name)
    title: Option<String>,
    /// tp: not built since it opened: the tap that opened it (a handheld's press and release in one frame) does
    /// not close it again
    fresh: bool,
    /// d57: a controller's row (Up / Down move it, A picks it, B closes the menu); set while a controller plays
    pad_row: Option<usize>,
}

impl ContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_at(&mut self, x: f32, y: f32, items: Vec<ContextMenuItem>) {
        if items.is_empty() {
            return;
        }
        self.open = true;
        self.x = x;
        self.y = y;
        self.items = items;
        self.title = None;
        self.fresh = true;
        self.pad_row = None;
    }

    /// tp: [`Self::open_at`] with a heading (a handheld's glass menu shows it: whose menu it is)
    pub fn open_titled(&mut self, x: f32, y: f32, title: &str, items: Vec<ContextMenuItem>) {
        self.open_at(x, y, items);
        if self.open && !title.is_empty() {
            self.title = Some(title.to_string());
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.items.clear();
        self.title = None;
        self.pad_row = None;
    }

    /// d57: a controller's keys (the console sends Up / Down, Enter for A, Escape for B): the row kept, the row
    /// picked (A), or the menu closed (B)
    fn pad_keys(&mut self, ui: &UiFrame) -> Option<ContextMenuAction> {
        if !ui.ctx.pad_labels || self.items.is_empty() {
            self.pad_row = None;
            return None;
        }
        let n = self.items.len();
        let mut row = self.pad_row.unwrap_or(0).min(n - 1);
        if ui.ctx.key_down {
            row = (row + 1) % n;
        }
        if ui.ctx.key_up {
            row = (row + n - 1) % n;
        }
        self.pad_row = Some(row);
        if ui.ctx.key_escape {
            self.close();
            return None;
        }
        ui.ctx.key_enter.then(|| self.items[row].action.clone())
    }

    /// tp: on a handheld the menu is a glass panel with rows a touch target tall (kRO's 18-pixel rows were
    /// too small for a finger), kept on the screen; the rows keep the ids 4700 + row
    fn build_glass(&mut self, ui: &mut UiFrame) -> (Option<ContextMenuAction>, bool) {
        use crate::glass;
        let touch = ui.touch_min().max(44.0).ceil();
        let pad = 10.0;
        let title_h = if self.title.is_some() { (glass::line(ui, 1.0) + 14.0).ceil() } else { 0.0 };
        let widest = self
            .items
            .iter()
            .map(|i| glass::measure_bold(ui, &i.label, glass::BODY))
            .chain(self.title.iter().map(|t| glass::measure(ui, t, 1.0)))
            .fold(0.0f32, f32::max);
        let w = (widest + 2.0 * pad + 40.0).max(240.0).ceil();
        let h = title_h + self.items.len() as f32 * (touch + 6.0) + 2.0 * pad - 6.0;
        let (sw, sh) = (ui.ctx.screen_width, ui.ctx.screen_height);
        let x = self.x.min(sw - w - 8.0).max(8.0);
        let y = (self.y - title_h - touch / 2.0).min(sh - h - 8.0).max(8.0);
        let panel = Rect::new(x, y, w, h);
        ui.begin_popup_layer(panel);
        glass::panel(ui, panel, 16.0, 1.0);
        if let Some(title) = &self.title {
            let t = glass::fit(ui, title, w - 2.0 * pad, 1.0);
            glass::text(ui, x + pad + 6.0, glass::baseline(ui, y + pad, 1.0), &t, glass::INK_SOFT, 1.0);
        }
        let mut clicked = None;
        let mut any_hovered = false;
        for (idx, item) in self.items.iter().enumerate() {
            let r = Rect::new(x + pad, y + pad + title_h + idx as f32 * (touch + 6.0), w - 2.0 * pad, touch);
            let resp = ui.interact(WidgetId(MENU_BASE_ID + idx as u32), r);
            any_hovered |= resp.hovered();
            glass::row(ui, r, resp.hovered() && ui.ctx.mouse_down);
            glass::text_bold(ui, r.x + 14.0, glass::baseline_in(ui, r, glass::BODY), &item.label, glass::INK, glass::BODY);
            if self.pad_row == Some(idx) {
                glass::focus_outline(ui, r);
            }
            if resp.clicked() {
                clicked = Some(item.action.clone());
            }
        }
        if any_hovered {
            ui.any_interactive_hovered = true;
        }
        ui.end_popup_layer();
        (clicked, any_hovered)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        let mut events = Vec::new();
        let fresh = std::mem::take(&mut self.fresh);
        // d57: by controller (the player menu from A on a player): the keys, before the rows are drawn
        let picked = self.pad_keys(ui);
        if !self.open {
            return events;
        }
        let (clicked_item, any_hovered) = if crate::glass_sheet::glass_look() {
            self.build_glass(ui)
        } else {
            self.build_kro(ui)
        };
        self.act(picked.or(clicked_item), any_hovered, fresh, ui, &mut events);
        events
    }

    /// kRO's menu: 120 x 18 rows at the pointer
    fn build_kro(&mut self, ui: &mut UiFrame) -> (Option<ContextMenuAction>, bool) {
        let tc = text_color(false);
        let menu_h = self.items.len() as f32 * ITEM_H;
        let panel = Rect::new(self.x, self.y, ITEM_W, menu_h);

        ui.begin_popup_layer(panel);
        crate::helper::fallback::panel(ui, panel.x, panel.y, panel.w, panel.h);

        let mut clicked_item = None;
        let mut any_hovered = false;
        for (idx, item) in self.items.iter().enumerate() {
            let iy = self.y + idx as f32 * ITEM_H;
            let rect = Rect::new(self.x, iy, ITEM_W, ITEM_H);
            let resp = ui.interact(WidgetId(MENU_BASE_ID + idx as u32), rect);
            if resp.hovered() {
                any_hovered = true;
                ui.any_interactive_hovered = true;
                let (v, i) =
                    draw::quad_vertices(rect.x, rect.y, rect.w, rect.h, [0.72, 0.79, 0.93, 1.0]);
                ui.draw_calls.push(DrawCall {
                    vertices: v.into(),
                    indices: i.into(),
                    texture: TextureRef::White,
                });
            }
            ui.text(rect.x + 6.0, rect.y + 13.0, &item.label, tc);
            if resp.clicked() {
                clicked_item = Some(item.action.clone());
            }
        }

        ui.end_popup_layer();
        (clicked_item, any_hovered)
    }

    /// What a row's tap asks for; a press elsewhere closes the menu (not the press that opened it)
    fn act(
        &mut self,
        clicked_item: Option<ContextMenuAction>,
        any_hovered: bool,
        fresh: bool,
        ui: &mut UiFrame,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(action) = clicked_item {
            match action {
                ContextMenuAction::InviteToParty { target_aid } => {
                    events.push(GameEvent::RequestPartyInvite { target_aid });
                }
                ContextMenuAction::RequestTrade { target_aid } => {
                    events.push(GameEvent::RequestExchangeItem { target_aid });
                }
                ContextMenuAction::AdoptBaby { target_aid } => {
                    events.push(GameEvent::RequestAdoption { target_aid });
                }
                ContextMenuAction::Whisper { name } => {
                    events.push(GameEvent::RequestWhisper { name });
                }
                ContextMenuAction::ChangeGuildPosition {
                    aid,
                    gid,
                    position_id,
                } => {
                    events.push(GameEvent::RequestChangeMemberPosition {
                        aid,
                        gid,
                        position_id,
                    });
                }
                ContextMenuAction::ExpelFromGuild { aid, gid, name } => {
                    events.push(GameEvent::RequestGuildExpel { aid, gid, name });
                }
                ContextMenuAction::GuildLeave => {
                    events.push(GameEvent::RequestGuildLeave);
                }
                ContextMenuAction::GuildInvite { target_aid } => {
                    events.push(GameEvent::RequestGuildInvite { target_aid });
                }
                ContextMenuAction::GuildAlly { target_aid } => {
                    events.push(GameEvent::RequestGuildAlly { target_aid });
                }
                ContextMenuAction::GuildHostile { target_aid } => {
                    events.push(GameEvent::RequestGuildHostile { target_aid });
                }
                ContextMenuAction::CompanionShowInfo { is_mercenary } => {
                    events.push(if is_mercenary {
                        GameEvent::ToggleMercenaryWindow
                    } else {
                        GameEvent::ToggleHomunculusWindow
                    });
                }
                ContextMenuAction::CompanionFeed => {
                    events.push(GameEvent::RequestHomunMenu { command: 1 });
                }
                ContextMenuAction::CompanionStandby { is_mercenary } => {
                    events.push(GameEvent::ToggleCompanionStandby { is_mercenary });
                }
                ContextMenuAction::CompanionPatrol { is_mercenary } => {
                    events.push(GameEvent::ToggleCompanionPatrol { is_mercenary });
                }
                ContextMenuAction::CompanionAiConfig => {
                    events.push(GameEvent::ToggleCompanionAiConfig);
                }
                ContextMenuAction::KickFromChatRoom { name } => {
                    events.push(GameEvent::RequestKickChatMember { name });
                }
                ContextMenuAction::ChangeChatOwner { name } => {
                    events.push(GameEvent::RequestChangeChatOwner { name });
                }
                ContextMenuAction::PetShowInfo => {
                    events.push(GameEvent::RequestPetCommand { csub: 0 });
                }
                ContextMenuAction::PetFeed => {
                    events.push(GameEvent::RequestPetFeed);
                }
                ContextMenuAction::PetCommand { csub } => {
                    events.push(GameEvent::RequestPetCommand { csub });
                }
                ContextMenuAction::GiveMannerPoint {
                    target_aid,
                    positive,
                } => {
                    events.push(GameEvent::RequestMannerPoint {
                        target_aid,
                        positive,
                    });
                }
                ContextMenuAction::AccountName { aid } => {
                    events.push(GameEvent::RequestAccountName { aid });
                }
            }
            self.close();
        } else if ui.ctx.mouse_pressed && !any_hovered && !(fresh && crate::glass_sheet::glass_look()) {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    #[test]
    fn a_controller_walks_the_rows_and_picks_with_a() {
        let mut state = StateCache::new();
        let mut menu = ContextMenu::new();
        let items = || {
            vec![
                ContextMenuItem { label: "Deal".into(), action: ContextMenuAction::RequestTrade { target_aid: 7 } },
                ContextMenuItem { label: "Invite to Party".into(), action: ContextMenuAction::InviteToParty { target_aid: 7 } },
            ]
        };
        menu.open_titled(100.0, 100.0, "TPBot", items());
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pad_labels = true;
        ctx.key_down = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(menu.build(&mut ui).is_empty());
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pad_labels = true;
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        let events = menu.build(&mut ui);
        assert!(matches!(events.as_slice(), [GameEvent::RequestPartyInvite { target_aid: 7 }]), "{events:?}");
        assert!(!menu.is_open());
        // B closes it, nothing sent
        menu.open_titled(100.0, 100.0, "TPBot", items());
        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.pad_labels = true;
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert!(menu.build(&mut ui).is_empty());
        assert!(!menu.is_open());
    }

    #[test]
    fn a_press_the_world_consumed_still_closes_the_menu() {
        let mut state = StateCache::new();
        let mut menu = ContextMenu::new();
        menu.open_at(
            100.0,
            100.0,
            vec![ContextMenuItem {
                label: "Whisper".to_string(),
                action: ContextMenuAction::Whisper {
                    name: "someone".to_string(),
                },
            }],
        );

        let mut ctx = UiContext::new(800.0, 600.0);
        ctx.mouse_x = 400.0;
        ctx.mouse_y = 400.0;
        ctx.mouse_pressed = true;
        ctx.mouse_clicked = false;
        let mut ui = test_frame(&mut ctx, &mut state);
        menu.build(&mut ui);

        assert!(!menu.is_open());
    }
}
