use crate::helper::format::truncate_to_width;
use crate::helper::window_chrome::fill;
use crate::helper::window_chrome::{
    FOOTER_TEX, SYS_BASE_OFF_TEX, SYS_BASE_ON_TEX, TITLEBAR_TEX, draw_container, draw_footer,
    draw_sys_button, draw_titlebar, text_color,
};
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::character::job_class_name;
use nostalre_game::event::GameEvent;
use nostalre_game::friends::Friend;
use nostalre_game::party::{Party, PartyMember};
use nostalre_ui::draw::{self, DrawCall, TextureRef};
use nostalre_ui::frame::{ButtonTextures, UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const PARTY_FRIENDS_WINDOW_ID: WidgetId = WidgetId(2000);
const CLOSE_BTN_ID: WidgetId = WidgetId(2001);
const TAB_FRIEND_BTN_ID: WidgetId = WidgetId(2002);
const TAB_PARTY_BTN_ID: WidgetId = WidgetId(2003);
const NAV_CHAT_ID: WidgetId = WidgetId(2010);
const NAV_SETUP_ID: WidgetId = WidgetId(2011);
const NAV_REMOVE_ID: WidgetId = WidgetId(2012);
const NAV_CREATE_ID: WidgetId = WidgetId(2013);
const NAV_INVITE_ID: WidgetId = WidgetId(2014);
const NAV_LEAVE_ID: WidgetId = WidgetId(2015);
const NAV_LEADER_ID: WidgetId = WidgetId(2016);
const NAV_ADD_ID: WidgetId = WidgetId(2017);
const ROW_BASE_ID: u32 = 2030;
// pE (handheld): the glass sheet's widgets
const G_CLOSE_ID: WidgetId = WidgetId(8000);
const G_TAB_PARTY_ID: WidgetId = WidgetId(8001);
const G_TAB_FRIENDS_ID: WidgetId = WidgetId(8002);
const G_SCROLL: (WidgetId, WidgetId) = (WidgetId(8003), WidgetId(8004));
const G_ACTION_BASE: u32 = 8005; // 8005..8009
const G_ROW_BASE: u32 = 8010; // 8010..8029
const G_ROWS_MAX: usize = 20;
// mB: the party's settings (how EXP is shared), beside the tabs
const G_SETUP_ID: WidgetId = WidgetId(8030);

const CLOSE_OFF_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_OFF;
const CLOSE_ON_TEX: &str = nostalre_resources::ui::basic::SYS_CLOSE_ON;
const GRP_ONLINE_TEX: &str = nostalre_resources::ui::basic::GRP_ONLINE;
const GRP_LEADER_TEX: &str = nostalre_resources::ui::basic::GRP_LEADER;
const RADIO_ON_TEX: &str = nostalre_resources::ui::RADIOBTN_ON;
const RADIO_OFF_TEX: &str = nostalre_resources::ui::RADIOBTN_OFF;

const MESBTN_CHAT: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_02);
const MESBTN_SETUP: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_04);
const MESBTN_REMOVE: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_05);
const MESBTN_CREATE: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_08);
const MESBTN_LEAVE: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_09);
const MESBTN_INVITE: ButtonTextures = nav_tex_const(nostalre_resources::ui::basic::MESBTN_010);

const fn nav_tex_const(base: &'static str) -> ButtonTextures {
    ButtonTextures {
        normal: base,
        hover: base,
        pressed: base,
    }
}

const WIN_W: f32 = 240.0;
const TITLE_H: f32 = 17.0;
const CONTENT_H: f32 = 120.0;
const NAV_H: f32 = 20.0;
const FOOTER_H: f32 = 21.0;
const CLOSE_BTN_SIZE: f32 = 11.0;
const ROW_H: f32 = 24.0;
const ICON_SIZE: f32 = 16.0;
const HP_BAR_W: f32 = 60.0;
const HP_BAR_H: f32 = 5.0;
const NAV_BTN_W: f32 = 26.0;

const MEMBER_COLOR: [f32; 4] = [0.0, 0.482, 0.482, 1.0];
const LEADER_COLOR: [f32; 4] = [0.031, 0.192, 0.482, 1.0];
const FRIEND_COLOR: [f32; 4] = [0.063, 0.145, 0.314, 1.0];
const SELECTION_COLOR: [f32; 4] = [0.451, 0.612, 0.937, 1.0];
const OFFLINE_COLOR: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
const DEAD_COLOR: [f32; 4] = [0.6, 0.1, 0.1, 1.0];

pub struct PartyFriendsWindow {
    pub open: bool,
    pub has_grf_textures: bool,
    friend_tab: bool,
    selected: Option<usize>,
    /// pE (handheld): the glass list's first row shown
    glass_offset: usize,
}

impl Default for PartyFriendsWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl PartyFriendsWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            has_grf_textures: false,
            friend_tab: false,
            selected: None,
            glass_offset: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open_party_tab(&mut self) {
        if self.open && !self.friend_tab {
            self.open = false;
        } else {
            self.open = true;
            self.friend_tab = false;
            self.selected = None;
        }
    }

    pub fn open_friend_tab(&mut self) {
        if self.open && self.friend_tab {
            self.open = false;
        } else {
            self.open = true;
            self.friend_tab = true;
            self.selected = None;
        }
    }

    fn is_leader(&self, party: Option<&Party>, local_aid: u32) -> bool {
        party
            .and_then(|p| p.leader_aid())
            .map(|aid| aid == local_aid)
            .unwrap_or(false)
    }

    fn draw_icon(ui: &mut UiFrame, x: f32, y: f32, tex: &'static str, grf: bool) {
        if grf {
            let (v, i) = draw::quad_vertices(x, y, ICON_SIZE, ICON_SIZE, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(tex.into()),
            });
        }
    }

    fn nav_button(
        ui: &mut UiFrame,
        id: WidgetId,
        x: f32,
        y: f32,
        textures: &ButtonTextures,
        label: &str,
        tooltip: &str,
    ) -> bool {
        let rect = Rect::new(x, y, NAV_BTN_W, NAV_H);
        let resp = ui.button(id, rect, textures, label);
        if resp.hovered() {
            ui.any_interactive_hovered = true;
            ui.tooltip(ui.ctx.mouse_x, ui.ctx.mouse_y, tooltip);
        }
        resp.clicked()
    }
}

impl Window for PartyFriendsWindow {
    fn has_grf_textures(&self) -> bool {
        self.has_grf_textures
    }
    fn set_has_grf_textures(&mut self, value: bool) {
        self.has_grf_textures = value;
    }
    fn window_size(&self) -> (f32, f32) {
        (WIN_W, TITLE_H + CONTENT_H + NAV_H + FOOTER_H)
    }

    fn grf_texture_paths() -> Vec<&'static str> {
        vec![
            TITLEBAR_TEX,
            FOOTER_TEX,
            SYS_BASE_OFF_TEX,
            SYS_BASE_ON_TEX,
            CLOSE_OFF_TEX,
            CLOSE_ON_TEX,
            GRP_ONLINE_TEX,
            GRP_LEADER_TEX,
            RADIO_ON_TEX,
            RADIO_OFF_TEX,
            MESBTN_CHAT.normal,
            MESBTN_SETUP.normal,
            MESBTN_REMOVE.normal,
            MESBTN_CREATE.normal,
            MESBTN_LEAVE.normal,
            MESBTN_INVITE.normal,
        ]
    }
}

impl InGameWindow for PartyFriendsWindow {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.open
    }

    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        self.open = false;
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.open {
            return Vec::new();
        }
        if crate::glass_sheet::glass_look() {
            return self.build_glass(ui, ctx);
        }
        let party = ctx.party;
        let friends = &ctx.friends.friends;
        let local_aid = ctx.local_aid;

        let prev_grf = ui.has_grf_textures;
        ui.has_grf_textures = self.has_grf_textures;
        let grf = self.has_grf_textures;
        let tc = text_color(grf);
        let mut events = Vec::new();

        let win_h = TITLE_H + CONTENT_H + NAV_H + FOOTER_H;
        let win = ui.window_at(PARTY_FRIENDS_WINDOW_ID, WIN_W, win_h, TITLE_H, 60.0, 60.0);
        let x = win.x;
        let y = win.y;
        ui.interact(PARTY_FRIENDS_WINDOW_ID, Rect::new(x, y, WIN_W, win_h));

        // Titlebar
        draw_titlebar(ui, x, y, WIN_W, TITLE_H, grf);
        let title = if self.friend_tab {
            format!("Friends ({})", friends.len())
        } else {
            match party {
                Some(p) if !p.name.is_empty() => format!("Party  {}", p.name),
                _ => "Party".to_string(),
            }
        };
        ui.text(x + 17.0, y + TITLE_H - 3.0, &title, tc);

        let close_rect = Rect::new(
            x + WIN_W - CLOSE_BTN_SIZE - 3.0,
            y + (TITLE_H - CLOSE_BTN_SIZE) / 2.0,
            CLOSE_BTN_SIZE,
            CLOSE_BTN_SIZE,
        );
        let close_resp = ui.interact(CLOSE_BTN_ID, close_rect);
        if close_resp.hovered() {
            ui.any_interactive_hovered = true;
        }
        draw_sys_button(
            ui,
            close_rect,
            (CLOSE_BTN_SIZE, CLOSE_BTN_SIZE),
            close_resp.hovered(),
            grf,
            CLOSE_ON_TEX,
            CLOSE_OFF_TEX,
            Some('x'),
        );
        if close_resp.clicked() {
            self.open = false;
            ui.has_grf_textures = prev_grf;
            return events;
        }

        // Content (white list area)
        let content_y = y + TITLE_H;
        draw_container(ui, x, content_y, WIN_W, CONTENT_H, grf);

        if self.friend_tab {
            self.build_friend_list(ui, friends, x, content_y);
        } else {
            self.build_party_list(ui, party, x, content_y, tc);
        }

        // Navigation bar
        let nav_y = content_y + CONTENT_H;
        draw_footer(ui, x, nav_y, WIN_W, NAV_H, grf);
        events.extend(self.build_nav_bar(ui, party, friends, local_aid, x, nav_y));

        // Footer: tab switch
        let footer_y = nav_y + NAV_H;
        draw_footer(ui, x, footer_y, WIN_W, FOOTER_H, grf);
        self.build_tab_switch(ui, x, footer_y, tc);

        ui.has_grf_textures = prev_grf;
        events
    }
}

impl PartyFriendsWindow {
    /// pE (handheld): the party and the friends as a glass sheet: Party / Friends tabs, the members as large rows
    /// (name, level and job, map, HP), the actions for the picked one at the foot (the leader's Invite, Kick, Make
    /// leader; Whisper; Leave or Disband; Create when in none). The same requests as kRO's buttons
    fn build_glass(&mut self, ui: &mut UiFrame, ctx: &mut BuildCtx) -> Vec<GameEvent> {
        use crate::glass;
        use crate::glass_sheet::{self, Sheet};
        use crate::pad_glyph::PadGlyph as G;
        let mut events = Vec::new();
        let party = ctx.party;
        let friends = &ctx.friends.friends;
        let local_aid = ctx.local_aid;
        // fx2 (rv2 F42): one title for the window, the counts on the tabs ("Friends (0)" replaced "Party" as the title)
        let members_n = party.map_or(0, |p| p.members.len());
        let (party_tab, friends_tab) = tab_labels(members_n, friends.len());
        let s: Sheet = glass_sheet::open(ui, PARTY_FRIENDS_WINDOW_ID, "Party and friends", (900.0, 580.0));
        let c = s.content;
        let touch = s.touch;

        // the tabs; fx2 (rv2 F42): with a controller LB / RB turn them and they are no targets, so the first focus is
        // the content's first row or action, not the open tab
        let tw = 170.0_f32.min((c.w - 10.0) / 2.0).floor();
        let (pr, fr) = (Rect::new(c.x, c.y, tw, touch), Rect::new(c.x + tw + 10.0, c.y, tw, touch));
        if s.pad_mode {
            glass::tab_face(ui, pr, &party_tab, !self.friend_tab, 1.0);
            glass::tab_face(ui, fr, &friends_tab, self.friend_tab, 1.0);
        } else {
            if glass::tab(ui, G_TAB_PARTY_ID, pr, &party_tab, !self.friend_tab) && self.friend_tab {
                self.friend_tab = false;
                self.selected = None;
            }
            if glass::tab(ui, G_TAB_FRIENDS_ID, fr, &friends_tab, self.friend_tab) && !self.friend_tab {
                self.friend_tab = true;
                self.selected = None;
            }
        }
        // mB: LB / RB turn the tabs with a controller
        glass_sheet::offer_shoulder_tabs(ui, PARTY_FRIENDS_WINDOW_ID);
        if glass_sheet::shoulder_step(ui, PARTY_FRIENDS_WINDOW_ID) != 0 {
            self.friend_tab = !self.friend_tab;
            self.selected = None;
        }
        let members: &[PartyMember] = party.map(|p| p.members.as_slice()).unwrap_or(&[]);
        let is_leader = self.is_leader(party, local_aid);
        if !self.friend_tab && !members.is_empty() {
            // mB: the party's settings (kRO's Setup: how EXP is shared, the item rules), the leader's to change
            let sw = (glass::measure_bold(ui, "Settings", 1.0) + 40.0).ceil().max(130.0);
            let sr = Rect::new(c.x + c.w - sw, c.y, sw, touch);
            if glass::button_scaled(ui, G_SETUP_ID, sr, "Settings", glass::Kind::Secondary, true, 1.0) {
                events.push(GameEvent::ShowPartyHelper { mode: 2 });
            }
            let online = members.iter().filter(|m| m.online).count();
            let name = party.map(|p| p.name.as_str()).filter(|n| !n.is_empty()).map(|n| format!("{n} · ")).unwrap_or_default();
            let note = format!("{name}{online} of {} online{}", members.len(), if is_leader { " · you lead" } else { "" });
            let room = sr.x - 16.0 - (c.x + 2.0 * tw + 20.0);
            if room > 60.0 {
                let note = glass::fit(ui, &note, room, 1.0);
                glass::text_right(ui, sr.x - 16.0, glass::baseline_in(ui, Rect::new(c.x, c.y, c.w, touch), 1.0), &note, glass::INK_SOFT, 1.0);
            }
        }

        // the list
        let list = Rect::new(c.x, c.y + touch + glass_sheet::GAP, c.w, c.h - touch - glass_sheet::GAP);
        glass::face(ui, glass::inset(list, -4.0), 14.0);
        let total = if self.friend_tab { friends.len() } else { members.len() };
        if self.selected.is_some_and(|i| i >= total) {
            self.selected = None;
        }
        let lh = glass::line(ui, 1.0);
        let row_h = (2.0 * lh + 18.0).max(touch).ceil();
        let mut offset = self.glass_offset;
        let shown = glass_sheet::rows(ui, G_SCROLL, G_ROW_BASE, G_ROWS_MAX, glass::inset(list, 6.0), row_h, &mut offset, total, self.selected);
        self.glass_offset = offset;
        for (i, r, tapped, _, _) in shown {
            let picked = self.selected == Some(i);
            glass::row(ui, r, picked);
            if tapped {
                self.selected = Some(i);
            }
            let dot = Rect::new(r.x + 14.0, r.y + (r.h - 12.0) / 2.0, 12.0, 12.0);
            if self.friend_tab {
                let f = &friends[i];
                glass::push(ui, glass::rounded(dot, 6.0, if f.online { glass::GOOD } else { glass::INK_FAINT }));
                glass::text_bold(ui, r.x + 36.0, glass::baseline_in(ui, r, glass::BODY), &f.name, if f.online { glass::INK } else { glass::INK_FAINT }, glass::BODY);
                glass::text_right(ui, r.x + r.w - 14.0, glass::baseline_in(ui, r, 1.0), if f.online { "Online" } else { "Offline" }, glass::INK_SOFT, 1.0);
                continue;
            }
            let m = &members[i];
            let ink = if !m.online { glass::INK_FAINT } else if m.dead { glass::WARN } else { glass::INK };
            glass::push(ui, glass::rounded(dot, 6.0, if m.online { glass::GOOD } else { glass::INK_FAINT }));
            let top = r.y + (r.h - 2.0 * lh - 4.0) / 2.0;
            let meter_w = (r.w * 0.28).min(220.0).floor();
            let name_room = r.w - 36.0 - meter_w - 30.0;
            let mut name = m.name.clone();
            if m.aid == local_aid {
                name.push_str(" (you)");
            }
            let name = glass::fit_bold(ui, &name, name_room - if m.leader { 70.0 } else { 0.0 }, 1.0);
            glass::text_bold(ui, r.x + 36.0, glass::baseline(ui, top, 1.0), &name, ink, 1.0);
            if m.leader {
                let x = r.x + 36.0 + glass::measure_bold(ui, &name, 1.0) + 10.0;
                glass::text_bold(ui, x, glass::baseline(ui, top, 0.85), "Leader", glass::GOLD, 0.85);
            }
            let map = m.map.trim_end_matches(".gat").trim_end_matches(".rsw");
            // ux: the place's name, not its map id
            let map = crate::hud::place_name(ctx.data, map);
            let detail = if m.base_level > 0 {
                format!("Lv {} {} · {map}", m.base_level, job_class_name(m.class))
            } else {
                map.to_string()
            };
            let detail = glass::fit(ui, &detail, name_room, 1.0);
            glass::text(ui, r.x + 36.0, glass::baseline(ui, top + lh + 4.0, 1.0), &detail, glass::INK_SOFT, 1.0);
            let mx = r.x + r.w - 14.0 - meter_w;
            if !m.online {
                glass::text_right(ui, r.x + r.w - 14.0, glass::baseline_in(ui, r, 1.0), "Offline", glass::INK_FAINT, 1.0);
            } else if m.dead {
                glass::text_right(ui, r.x + r.w - 14.0, glass::baseline_in(ui, r, 1.0), "Dead", glass::WARN, 1.0);
            } else if let (Some(hp), Some(max_hp)) = (m.hp, m.max_hp)
                && max_hp > 0
            {
                glass::text_right(ui, r.x + r.w - 14.0, glass::baseline(ui, top, 0.9), &format!("HP {hp} / {max_hp}"), glass::INK_SOFT, 0.9);
                glass_sheet::meter(ui, Rect::new(mx, top + lh + 8.0, meter_w, 8.0), hp as f32 / max_hp as f32, true);
            }
        }
        // fx2 (rv2 F16): the empty state says what the tab is for and carries its one action (the foot is then empty)
        if total == 0 {
            let (icon, title, help, action) = if self.friend_tab {
                (glass_sheet::icons::FRIENDS, "No friends yet", "Friends show here with whether they are online, and you can whisper them from the list.", "Add a friend")
            } else {
                (glass_sheet::icons::PARTY, "Not in a party", "A party shares experience and loot and shows its members' HP on your screen.", "Create party")
            };
            if glass_sheet::empty_state(ui, glass::inset(list, 6.0), Some(icon), title, help, Some((WidgetId(G_ACTION_BASE), action))) {
                events.push(GameEvent::ShowPartyHelper { mode: if self.friend_tab { 3 } else { 0 } });
            }
        }

        // the actions
        let picked_other = !self.friend_tab && self.selected_member_kick(party, local_aid).is_some();
        type Act = fn(&PartyFriendsWindow, Option<&Party>, &[Friend], u32) -> Option<GameEvent>;
        let mut acts: Vec<(&str, bool, bool, Act)> = Vec::new();
        if total == 0 {
            // fx2 (rv2 F16): the empty state's button is the action
        } else if self.friend_tab {
            acts.push(("Add", false, true, |_, _, _, _| Some(GameEvent::ShowPartyHelper { mode: 3 })));
            let picked = self.selected.is_some();
            acts.push(("Remove", false, picked, |w, _, f, _| w.selected_friend_ids(f).map(|(aid, gid)| GameEvent::RequestDeleteFriend { aid, gid })));
            acts.push(("Whisper", true, picked, |w, _, f, _| w.selected_friend_name(f).map(|name| GameEvent::RequestWhisper { name })));
        } else {
            acts.push((if is_leader { "Disband" } else { "Leave" }, false, true, |_, _, _, _| Some(GameEvent::RequestLeaveParty)));
            if is_leader {
                acts.push(("Make leader", false, picked_other, |w, p, _, me| w.selected_member_kick(p, me).map(|(aid, _)| GameEvent::RequestChangePartyLeader { aid })));
                acts.push(("Kick", false, picked_other, |w, p, _, me| w.selected_member_kick(p, me).map(|(aid, name)| GameEvent::RequestExpelMember { aid, name })));
            }
            acts.push(("Whisper", false, picked_other, |w, p, _, _| w.selected_member_name(p).map(|name| GameEvent::RequestWhisper { name })));
            if is_leader {
                acts.push(("Invite", true, true, |_, _, _, _| Some(GameEvent::ShowPartyHelper { mode: 1 })));
            }
        }
        let labels: Vec<(WidgetId, &str, bool, bool)> =
            acts.iter().enumerate().map(|(k, (l, p, e, _))| (WidgetId(G_ACTION_BASE + k as u32), *l, *p, *e)).collect();
        let (tapped, start) = s.actions(ui, &labels);
        if let Some(k) = tapped
            && let Some(e) = (acts[k].3)(self, party, friends, local_aid)
        {
            events.push(e);
        }
        let touch_hint = match (self.friend_tab, self.selected.is_some()) {
            (false, _) if members.is_empty() => "",
            (_, false) => "",
            (_, true) => "",
        };
        let a_verb = if total == 0 { if self.friend_tab { "Add a friend" } else { "Create party" } } else { "Pick" };
        s.hints(ui, start, &[(&[G::A], a_verb), (&[G::LB, G::RB], "Tabs")], touch_hint);

        if s.close(ui, G_CLOSE_ID) {
            self.open = false;
        }
        events
    }

    fn build_party_list(
        &mut self,
        ui: &mut UiFrame,
        party: Option<&Party>,
        x: f32,
        content_y: f32,
        tc: [f32; 4],
    ) {
        let members: &[PartyMember] = party.map(|p| p.members.as_slice()).unwrap_or(&[]);
        if members.is_empty() {
            ui.text(x + 8.0, content_y + 18.0, "Not in a party", OFFLINE_COLOR);
            return;
        }
        let grf = self.has_grf_textures;
        for (idx, m) in members.iter().enumerate() {
            let row_y = content_y + 4.0 + idx as f32 * ROW_H;
            if row_y + ROW_H > content_y + CONTENT_H {
                break;
            }
            let row_rect = Rect::new(x + 2.0, row_y, WIN_W - 4.0, ROW_H - 2.0);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + idx as u32), row_rect);
            if resp.clicked() {
                self.selected = Some(idx);
            }
            if self.selected == Some(idx) {
                fill(
                    ui,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    SELECTION_COLOR,
                );
            }

            let icon = if m.leader {
                GRP_LEADER_TEX
            } else {
                GRP_ONLINE_TEX
            };
            if m.online {
                Self::draw_icon(ui, x + 3.0, row_y, icon, grf);
            }

            let name_color = if !m.online {
                OFFLINE_COLOR
            } else if m.dead {
                DEAD_COLOR
            } else if m.leader {
                LEADER_COLOR
            } else {
                MEMBER_COLOR
            };
            // the name gives way to "Lv N Job" on the right
            let mut name_right = x + WIN_W - 8.0;
            if m.base_level > 0 {
                let job = format!("Lv {} {}", m.base_level, job_class_name(m.class));
                ui.text_right(name_right, row_y + 11.0, &job, OFFLINE_COLOR);
                name_right -= ui.atlas.measure_text(&job) + 6.0;
            }
            let name = truncate_to_width(&m.name, name_right - (x + 22.0), ui.atlas);
            ui.text(x + 22.0, row_y + 11.0, &name, name_color);
            let map = m.map.trim_end_matches(".gat").trim_end_matches(".rsw");
            ui.text_right(
                x + WIN_W - 8.0,
                row_y + 21.0,
                &format!("({map})"),
                OFFLINE_COLOR,
            );

            if m.online {
                let bar_x = x + 22.0;
                let bar_y = row_y + 14.0;
                fill(
                    ui,
                    bar_x,
                    bar_y,
                    HP_BAR_W,
                    HP_BAR_H,
                    [0.15, 0.15, 0.15, 0.9],
                );
                if m.dead {
                    ui.text(
                        bar_x + HP_BAR_W + 6.0,
                        bar_y + HP_BAR_H + 2.0,
                        "Dead",
                        DEAD_COLOR,
                    );
                } else if let (Some(hp), Some(max_hp)) = (m.hp, m.max_hp)
                    && max_hp > 0
                {
                    let pct = (hp as f32 / max_hp as f32).clamp(0.0, 1.0);
                    let bar_color = if pct < 0.25 {
                        [0.8, 0.2, 0.2, 1.0]
                    } else {
                        [0.2, 0.6, 0.3, 1.0]
                    };
                    fill(ui, bar_x, bar_y, HP_BAR_W * pct, HP_BAR_H, bar_color);
                    ui.text(
                        bar_x + HP_BAR_W + 6.0,
                        bar_y + HP_BAR_H + 2.0,
                        &format!("{hp}/{max_hp}"),
                        tc,
                    );
                }
            }
        }
    }

    fn build_friend_list(&mut self, ui: &mut UiFrame, friends: &[Friend], x: f32, content_y: f32) {
        if friends.is_empty() {
            ui.text(x + 8.0, content_y + 18.0, "No friends", OFFLINE_COLOR);
            return;
        }
        let grf = self.has_grf_textures;
        for (idx, f) in friends.iter().enumerate() {
            let row_y = content_y + 4.0 + idx as f32 * 18.0;
            if row_y + 18.0 > content_y + CONTENT_H {
                break;
            }
            let row_rect = Rect::new(x + 2.0, row_y, WIN_W - 4.0, 16.0);
            let resp = ui.interact(WidgetId(ROW_BASE_ID + idx as u32), row_rect);
            if resp.clicked() {
                self.selected = Some(idx);
            }
            if self.selected == Some(idx) {
                fill(
                    ui,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    SELECTION_COLOR,
                );
            }
            if f.online {
                Self::draw_icon(ui, x + 3.0, row_y, GRP_ONLINE_TEX, grf);
            }
            let color = if f.online {
                FRIEND_COLOR
            } else {
                OFFLINE_COLOR
            };
            ui.text(x + 22.0, row_y + 12.0, &f.name, color);
        }
    }

    fn build_nav_bar(
        &mut self,
        ui: &mut UiFrame,
        party: Option<&Party>,
        friends: &[Friend],
        local_aid: u32,
        x: f32,
        nav_y: f32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mut bx = x + 3.0;
        if self.friend_tab {
            if Self::nav_button(
                ui,
                NAV_ADD_ID,
                bx,
                nav_y,
                &MESBTN_CREATE,
                "Add",
                "Add Friend",
            ) {
                events.push(GameEvent::ShowPartyHelper { mode: 3 });
            }
            bx += NAV_BTN_W;
            if Self::nav_button(ui, NAV_CHAT_ID, bx, nav_y, &MESBTN_CHAT, "Chat", "1:1 Chat") {
                if let Some(name) = self.selected_friend_name(friends) {
                    events.push(GameEvent::RequestWhisper { name });
                }
            }
            bx += NAV_BTN_W;
            if Self::nav_button(
                ui,
                NAV_REMOVE_ID,
                bx,
                nav_y,
                &MESBTN_REMOVE,
                "Del",
                "Delete",
            ) {
                if let Some((aid, gid)) = self.selected_friend_ids(friends) {
                    events.push(GameEvent::RequestDeleteFriend { aid, gid });
                }
            }
            return events;
        }

        let has_party = party.map(|p| !p.members.is_empty()).unwrap_or(false);
        let is_leader = self.is_leader(party, local_aid);
        if !has_party {
            if Self::nav_button(
                ui,
                NAV_CREATE_ID,
                bx,
                nav_y,
                &MESBTN_CREATE,
                "New",
                "Create Party",
            ) {
                events.push(GameEvent::ShowPartyHelper { mode: 0 });
            }
            return events;
        }
        if is_leader
            && Self::nav_button(
                ui,
                NAV_INVITE_ID,
                bx,
                nav_y,
                &MESBTN_INVITE,
                "Inv",
                "Party Invitation",
            )
        {
            events.push(GameEvent::ShowPartyHelper { mode: 1 });
        }
        bx += NAV_BTN_W;
        if is_leader
            && Self::nav_button(
                ui,
                NAV_SETUP_ID,
                bx,
                nav_y,
                &MESBTN_SETUP,
                "Set",
                "Party Setup",
            )
        {
            events.push(GameEvent::ShowPartyHelper { mode: 2 });
        }
        bx += NAV_BTN_W;
        if Self::nav_button(ui, NAV_CHAT_ID, bx, nav_y, &MESBTN_CHAT, "Chat", "1:1 Chat") {
            if let Some(name) = self.selected_member_name(party) {
                events.push(GameEvent::RequestWhisper { name });
            }
        }
        bx += NAV_BTN_W;
        if is_leader
            && Self::nav_button(
                ui,
                NAV_REMOVE_ID,
                bx,
                nav_y,
                &MESBTN_REMOVE,
                "Kick",
                "Expel from party",
            )
        {
            if let Some((aid, name)) = self.selected_member_kick(party, local_aid) {
                events.push(GameEvent::RequestExpelMember { aid, name });
            }
        }
        bx += NAV_BTN_W;
        if is_leader
            && Self::nav_button(
                ui,
                NAV_LEADER_ID,
                bx,
                nav_y,
                &MESBTN_SETUP,
                "Lead",
                "Delegate leader",
            )
        {
            if let Some((aid, _)) = self.selected_member_kick(party, local_aid) {
                events.push(GameEvent::RequestChangePartyLeader { aid });
            }
        }
        bx += NAV_BTN_W;
        let leave_label = if is_leader { "End" } else { "Out" };
        let leave_tip = if is_leader {
            "Disband party"
        } else {
            "Leave Party"
        };
        if Self::nav_button(
            ui,
            NAV_LEAVE_ID,
            bx,
            nav_y,
            &MESBTN_LEAVE,
            leave_label,
            leave_tip,
        ) {
            events.push(GameEvent::RequestLeaveParty);
        }
        events
    }

    fn build_tab_switch(&mut self, ui: &mut UiFrame, x: f32, footer_y: f32, tc: [f32; 4]) {
        let grf = self.has_grf_textures;
        let by = footer_y + 3.0;
        // Friends radio
        let friend_rect = Rect::new(x + 6.0, by, 60.0, 15.0);
        Self::draw_radio(ui, friend_rect.x, friend_rect.y, self.friend_tab, grf);
        ui.text(friend_rect.x + 16.0, by + 11.0, "Friends", tc);
        let fresp = ui.interact(TAB_FRIEND_BTN_ID, friend_rect);
        if fresp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if fresp.clicked() {
            self.friend_tab = true;
            self.selected = None;
        }
        // Party radio
        let party_rect = Rect::new(x + 76.0, by, 60.0, 15.0);
        Self::draw_radio(ui, party_rect.x, party_rect.y, !self.friend_tab, grf);
        ui.text(party_rect.x + 16.0, by + 11.0, "Party", tc);
        let presp = ui.interact(TAB_PARTY_BTN_ID, party_rect);
        if presp.hovered() {
            ui.any_interactive_hovered = true;
        }
        if presp.clicked() {
            self.friend_tab = false;
            self.selected = None;
        }
    }

    fn draw_radio(ui: &mut UiFrame, x: f32, y: f32, on: bool, grf: bool) {
        if grf {
            let tex = if on { RADIO_ON_TEX } else { RADIO_OFF_TEX };
            let (v, i) = draw::quad_vertices(x, y, 12.0, 12.0, [1.0; 4]);
            ui.draw_calls.push(DrawCall {
                vertices: v.into(),
                indices: i.into(),
                texture: TextureRef::Named(tex.into()),
            });
        } else {
            let c = if on {
                [0.3, 0.6, 0.9, 1.0]
            } else {
                [0.3, 0.3, 0.35, 1.0]
            };
            fill(ui, x, y + 2.0, 10.0, 10.0, c);
        }
    }

    fn selected_member<'p>(&self, party: Option<&'p Party>) -> Option<&'p PartyMember> {
        let idx = self.selected?;
        party?.members.get(idx)
    }

    fn selected_member_name(&self, party: Option<&Party>) -> Option<String> {
        self.selected_member(party).map(|m| m.name.clone())
    }

    fn selected_member_kick(&self, party: Option<&Party>, local_aid: u32) -> Option<(u32, String)> {
        let m = self.selected_member(party)?;
        if m.aid == local_aid {
            return None;
        }
        Some((m.aid, m.name.clone()))
    }

    fn selected_friend<'f>(&self, friends: &'f [Friend]) -> Option<&'f Friend> {
        friends.get(self.selected?)
    }

    fn selected_friend_name(&self, friends: &[Friend]) -> Option<String> {
        self.selected_friend(friends).map(|f| f.name.clone())
    }

    fn selected_friend_ids(&self, friends: &[Friend]) -> Option<(u32, u32)> {
        self.selected_friend(friends).map(|f| (f.aid, f.gid))
    }
}

/// fx2 (rv2 F42): the tabs' labels with their counts ("Party (3)", "Friends (0)"); a party of none is "Party"
fn tab_labels(members: usize, friends: usize) -> (String, String) {
    let party = if members == 0 { "Party".to_string() } else { format!("Party ({members})") };
    (party, format!("Friends ({friends})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_game::character::Character;
    use nostalre_game::data_table::DataTable;
    use nostalre_ui::state::StateCache;

    #[allow(dead_code)]
    fn tframe<R>(state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>, build: impl FnOnce(&mut nostalre_ui::frame::UiFrame) -> R) -> R {
        let mut ctx = nostalre_ui::context::UiContext::new(size.0, size.1);
        ctx.pad_targets = true;
        ctx.points_per_unit = 1.0;
        if let Some((x, y)) = tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
        }
        let out = {
            let mut ui = nostalre_ui::test_support::test_frame(&mut ctx, state);
            build(&mut ui)
        };
        nostalre_ui::frame::finish_pad_targets(state);
        out
    }

    fn centre_of(state: &StateCache, id: u32) -> (f32, f32) {
        let t = nostalre_ui::frame::pad_targets_of(state).into_iter().find(|t| t.id == id).unwrap_or_else(|| panic!("no target {id}"));
        (t.rect.x + t.rect.w / 2.0, t.rect.y + t.rect.h / 2.0)
    }

    fn ids(state: &StateCache) -> Vec<u32> {
        nostalre_ui::frame::pad_targets_of(state).into_iter().map(|t| t.id).collect()
    }

    fn all_touch_sized(state: &StateCache, size: (f32, f32)) {
        for t in nostalre_ui::frame::pad_targets_of(state) {
            assert!(t.rect.w >= 44.0 && t.rect.h >= 44.0, "{size:?}: target {} is {:?}", t.id, t.rect);
            assert!(t.rect.x >= 0.0 && t.rect.y >= 0.0 && t.rect.x + t.rect.w <= size.0 && t.rect.y + t.rect.h <= size.1, "{size:?}: {} off screen {:?}", t.id, t.rect);
        }
    }

    const SIZES: [(f32, f32); 2] = [(1311.0, 603.0), (603.0, 655.0)];

    fn party() -> Party {
        let m = |aid: u32, name: &str, leader: bool| PartyMember { aid, name: name.into(), leader, online: true, base_level: 99, map: "prontera.gat".into(), ..Default::default() };
        Party { name: "Heroes".into(), members: vec![m(1, "Me", true), m(2, "Bob", false)], exp_share: false, item_pickup_rule: 0, item_division_rule: 0 }
    }

    fn build(w: &mut PartyFriendsWindow, state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>, party: &Party, keys: &[nostalre_ui::context::PhysicalKeyCode]) -> Vec<GameEvent> {
        build_with(w, state, size, tap, party, keys, false)
    }

    fn build_with(w: &mut PartyFriendsWindow, state: &mut StateCache, size: (f32, f32), tap: Option<(f32, f32)>, party: &Party, keys: &[nostalre_ui::context::PhysicalKeyCode], pad: bool) -> Vec<GameEvent> {
        let mut c = Character::new();
        let data = DataTable::new();
        let mut ctx = nostalre_ui::context::UiContext::new(size.0, size.1);
        ctx.pad_targets = true;
        ctx.points_per_unit = 1.0;
        ctx.pressed_codes.extend_from_slice(keys);
        ctx.pad_labels = pad;
        if let Some((x, y)) = tap {
            ctx.mouse_x = x;
            ctx.mouse_y = y;
            ctx.mouse_clicked = true;
        }
        let events = {
            let mut ui = nostalre_ui::test_support::test_frame(&mut ctx, state);
            let mut b = crate::BuildCtx::test(&mut c, &data);
            b.party = Some(party);
            b.local_aid = 1;
            w.build_glass(&mut ui, &mut b)
        };
        nostalre_ui::frame::finish_pad_targets(state);
        events
    }

    #[test]
    fn settings_opens_the_party_setup_and_shoulders_turn_the_tabs() {
        let p = party();
        for size in SIZES {
            let mut w = PartyFriendsWindow::new();
            w.open_party_tab();
            let mut state = StateCache::new();
            build(&mut w, &mut state, size, None, &p, &[]);
            all_touch_sized(&state, size);
            let at = centre_of(&state, G_SETUP_ID.0);
            let events = build(&mut w, &mut state, size, Some(at), &p, &[]);
            assert!(matches!(events.as_slice(), [GameEvent::ShowPartyHelper { mode: 2 }]), "{events:?}");
            use nostalre_ui::context::PhysicalKeyCode as K;
            build(&mut w, &mut state, size, None, &p, &[K::BracketRight]);
            assert!(w.friend_tab);
            assert!(!ids(&state).contains(&G_SETUP_ID.0) || w.friend_tab);
            build(&mut w, &mut state, size, None, &p, &[K::BracketLeft]);
            assert!(!w.friend_tab);
        }
    }

    /// fx2 (rv2 F16, F42): no party: the empty state's button creates one (the foot has no other action); the tabs
    /// carry the counts; with a controller the tabs are no targets, so the first focus is the button
    #[test]
    fn no_party_shows_an_empty_state_whose_button_creates_one() {
        assert_eq!(tab_labels(0, 0), ("Party".to_string(), "Friends (0)".to_string()));
        assert_eq!(tab_labels(3, 2), ("Party (3)".to_string(), "Friends (2)".to_string()));
        let none = Party { name: String::new(), members: vec![], exp_share: false, item_pickup_rule: 0, item_division_rule: 0 };
        for size in SIZES {
            let mut w = PartyFriendsWindow::new();
            w.open_party_tab();
            let mut state = StateCache::new();
            build(&mut w, &mut state, size, None, &none, &[]);
            let at = centre_of(&state, G_ACTION_BASE);
            let events = build(&mut w, &mut state, size, Some(at), &none, &[]);
            assert!(matches!(events.as_slice(), [GameEvent::ShowPartyHelper { mode: 0 }]), "{events:?}");
            assert!(!ids(&state).contains(&(G_ACTION_BASE + 1)));
            let mut state = StateCache::new();
            build_with(&mut w, &mut state, size, None, &none, &[], true);
            let ids = ids(&state);
            assert!(!ids.contains(&G_TAB_PARTY_ID.0) && !ids.contains(&G_TAB_FRIENDS_ID.0), "{ids:?}");
            assert!(ids.contains(&G_ACTION_BASE));
        }
    }
}
