//! rs: Play online, the Connect screen (character select's "Play online"): another person's rAthena server or a
//! PlayRO home server (docs/HOME-SERVER.md in the PlayRO repo). One glass sheet:
//!
//! - at the left the servers connected to before (the last used first) and "New server";
//! - at the right the address (host or host:port, rAthena's 6900 by default), the account and the password; Log in /
//!   New account (rAthena's own sign-up: the name sent with `_M` / `_F`, which a server allows with `new_account:
//!   yes`), Male / Female for a new account;
//! - Single player (back to the game on this device) and Log in / Create at the bottom; what went wrong over them.
//!
//! Touch: a tap on a row, a field (iOS's keyboard), a button. Keyboard: Tab the next field, Enter logs in, Escape
//! Single player, Up / Down the servers. Controller: the D-pad moves a focus ring over everything, A takes it (a field
//! brings the glass keyboard), Left / Right switch a pair, B Single player.
//!
//! The window only gathers; the client connects ([`RemoteAction`]) and says back how it went (`status`, `busy`).
use crate::glass::{self, Kind};
use nostalre_ui::frame::UiFrame;
use nostalre_ui::frame::WidgetId;
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

pub const REMOTE_WINDOW_ID: WidgetId = WidgetId(17340);
pub const ADDRESS_ID: WidgetId = WidgetId(17341);
pub const ACCOUNT_ID: WidgetId = WidgetId(17342);
pub const PASSWORD_ID: WidgetId = WidgetId(17343);
pub const LOGIN_TAB_ID: WidgetId = WidgetId(17344);
pub const NEW_TAB_ID: WidgetId = WidgetId(17345);
pub const MALE_ID: WidgetId = WidgetId(17346);
pub const FEMALE_ID: WidgetId = WidgetId(17347);
pub const CONNECT_ID: WidgetId = WidgetId(17348);
pub const LOCAL_ID: WidgetId = WidgetId(17349);
pub const FORGET_ID: WidgetId = WidgetId(17350);
pub const CLOSE_ID: WidgetId = WidgetId(17351);
/// The Remember password switch (only where the host has a secure store)
pub const REMEMBER_ID: WidgetId = WidgetId(17352);
/// The rows: `ROW_ID + i` (server i), `ROW_ID + ROWS_SHOWN` "New server"
pub const ROW_ID: WidgetId = WidgetId(17360);
const ROWS_SHOWN: usize = 8;

/// rAthena's NAME_LENGTH (24) less its NUL: the longest account name and password the login packet carries
const NAME_MAX: usize = 23;
/// An address: a DNS name and a port
const ADDRESS_MAX: usize = 64;

/// A server the player connected to before, as the list shows it
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: String,
    /// "host:port"
    pub address: String,
    pub account: String,
    /// rs: the password the host's secure store (Keychain) remembered for this account, if the player asked
    pub password: Option<String>,
}

/// Never the password (a log, a test's failure)
impl std::fmt::Debug for RemoteEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteEntry")
            .field("name", &self.name)
            .field("address", &self.address)
            .field("account", &self.account)
            .field("password", &self.password.as_ref().map(|_| "<remembered>"))
            .finish()
    }
}

/// What the player asked for
#[derive(Clone, PartialEq, Eq)]
pub enum RemoteAction {
    /// Log in (or, with `new_account` 'M' / 'F', make the account first, rAthena's `_M` / `_F`); `remember`: keep the
    /// password in the host's secure store once the login works (false: forget one kept)
    Connect { address: String, account: String, password: String, new_account: Option<char>, remember: bool },
    /// Back to the game on this device
    SinglePlayer,
    /// The remembered server at this index taken off the list
    Forget(usize),
}

/// Never the password
impl std::fmt::Debug for RemoteAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connect { address, account, new_account, remember, .. } => write!(
                f,
                "Connect {{ address: {address:?}, account: {account:?}, new_account: {new_account:?}, remember: {remember} }}"
            ),
            Self::SinglePlayer => write!(f, "SinglePlayer"),
            Self::Forget(i) => write!(f, "Forget({i})"),
        }
    }
}

/// The pad focus's stops, top to bottom
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Row(usize),
    NewServer,
    Address,
    Account,
    Password,
    Remember,
    Mode,
    Sex,
    Forget,
    Local,
    Connect,
}

pub struct RemoteWindow {
    pub servers: Vec<RemoteEntry>,
    /// The row picked: a remembered server, or None for "New server"
    picked: Option<usize>,
    pub address: TextInput,
    pub account: TextInput,
    pub password: TextInput,
    /// New account (the server's `_M` / `_F` sign-up) instead of Log in
    pub new_account: bool,
    pub female: bool,
    /// rs: Remember password (off by default; on for a server whose password the store already keeps)
    pub remember: bool,
    /// The host has a secure store (iOS, Mac: the Keychain): the switch is shown. Elsewhere it is not offered
    pub remember_available: bool,
    /// A line under the form: (text, an error)
    pub status: Option<(String, bool)>,
    /// Connecting or starting single player: the buttons wait
    pub busy: bool,
    /// fx3 (C2): the field whose refusal was said under it last frame (tests)
    refusal_under: Option<Stop>,
    /// The pad's focus (an index into this frame's stops)
    focus: usize,
    /// Single player is not here (a host without its own servers): the button is hidden
    pub local_available: bool,
    /// Set once: the field the window focuses on its first frame (the password when the account is known)
    first_frame: bool,
}

impl RemoteWindow {
    /// `servers` the remembered ones (the last used first); the first is picked
    pub fn new(servers: Vec<RemoteEntry>) -> Self {
        let mut w = Self {
            servers,
            picked: None,
            address: TextInput::new(ADDRESS_MAX, false),
            account: TextInput::new(NAME_MAX, false),
            password: TextInput::new(NAME_MAX, true),
            new_account: false,
            female: false,
            remember: false,
            remember_available: false,
            status: None,
            busy: false,
            refusal_under: None,
            focus: 0,
            local_available: true,
            first_frame: true,
        };
        if !w.servers.is_empty() {
            w.pick(Some(0));
        }
        w
    }

    /// The row picked: its address and account into the fields, the password emptied
    pub fn pick(&mut self, row: Option<usize>) {
        let row = row.filter(|&i| i < self.servers.len());
        self.picked = row;
        self.password.text.clear();
        self.remember = false;
        match row.map(|i| self.servers[i].clone()) {
            Some(s) => {
                self.address.text = s.address;
                self.account.text = s.account;
                if let Some(p) = s.password {
                    self.password.text = p;
                    self.remember = true;
                }
            }
            None => {
                self.address.text.clear();
                self.account.text.clear();
            }
        }
        self.address.move_cursor_to_end();
        self.account.move_cursor_to_end();
        self.password.move_cursor_to_end();
        self.status = None;
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// The longest account name: two characters fewer for a new one (the `_M` / `_F` the login carries)
    fn account_max(&self) -> usize {
        if self.new_account { NAME_MAX - 2 } else { NAME_MAX }
    }

    /// What Log in / Create would send now, or why not (a line for the player)
    pub fn request(&self) -> Result<RemoteAction, String> {
        let address = self.address.text.trim().to_string();
        let account = self.account.text.trim().to_string();
        if address.is_empty() {
            return Err("Enter the server's address.".into());
        }
        if account.is_empty() {
            return Err("Enter your account name.".into());
        }
        if self.password.text.is_empty() {
            return Err("Enter your password.".into());
        }
        if self.new_account {
            // rAthena (PACKETVER >= 20181114): 6 characters at least for both, unless the server lowered it
            if account.chars().count() > self.account_max() {
                return Err(format!("A new account's name has {} characters at most.", self.account_max()));
            }
            if account.ends_with("_M") || account.ends_with("_F") || account.ends_with("_m") || account.ends_with("_f") {
                return Err("Leave out the _M or _F at the end: pick Male or Female below.".into());
            }
        }
        Ok(RemoteAction::Connect {
            address,
            account,
            password: self.password.text.clone(),
            new_account: self.new_account.then_some(if self.female { 'F' } else { 'M' }),
            remember: self.remember && self.remember_available,
        })
    }

    /// fx3 (C2): the field a refusal is about (its border tinted)
    fn problem_field(&self) -> Option<Stop> {
        if self.address.text.trim().is_empty() {
            Some(Stop::Address)
        } else if self.account.text.trim().is_empty() {
            Some(Stop::Account)
        } else if self.password.text.is_empty() {
            Some(Stop::Password)
        } else if self.request().is_err() {
            // a new account's name rules
            Some(Stop::Account)
        } else {
            None
        }
    }

    fn stops(&self) -> Vec<Stop> {
        let mut s: Vec<Stop> = (0..self.servers.len().min(ROWS_SHOWN)).map(Stop::Row).collect();
        s.push(Stop::NewServer);
        s.extend([Stop::Address, Stop::Account, Stop::Password]);
        if self.remember_available {
            s.push(Stop::Remember);
        }
        s.push(Stop::Mode);
        if self.new_account {
            s.push(Stop::Sex);
        }
        if self.picked.is_some() {
            s.push(Stop::Forget);
        }
        if self.local_available {
            s.push(Stop::Local);
        }
        s.push(Stop::Connect);
        s
    }

    fn field_id(stop: Stop) -> Option<WidgetId> {
        match stop {
            Stop::Address => Some(ADDRESS_ID),
            Stop::Account => Some(ACCOUNT_ID),
            Stop::Password => Some(PASSWORD_ID),
            _ => None,
        }
    }

    /// The pad's focus on the field `id`'s stop (a tap or Tab moved the keyboard there)
    fn focus_on(&mut self, stop: Stop) {
        if let Some(i) = self.stops().iter().position(|s| *s == stop) {
            self.focus = i;
        }
    }

    pub fn build(&mut self, ui: &mut UiFrame) -> Option<RemoteAction> {
        let mut action = None;
        self.account.max_len = self.account_max();
        let stops = self.stops();
        self.focus = self.focus.min(stops.len() - 1);
        let field_focused = [ADDRESS_ID, ACCOUNT_ID, PASSWORD_ID].into_iter().find(|id| ui.focused() == Some(*id));
        if self.first_frame {
            self.first_frame = false;
            // the account known: straight to the password (touch: the keyboard comes up with the tap)
            let stop = if self.address.text.is_empty() {
                Stop::Address
            } else if self.account.text.is_empty() {
                Stop::Account
            } else {
                Stop::Password
            };
            self.focus_on(stop);
            if !ui.ctx.pad_labels && !nostalre_resources::platform::handheld() {
                if let Some(id) = Self::field_id(stop) {
                    ui.set_focus(id);
                }
            }
        }

        // keys: Tab the next field; Up / Down the focus (and the servers' rows); Enter takes the focused stop or
        // logs in from a field; Escape (B) Single player
        if ui.ctx.key_tab && !self.busy {
            let next = match field_focused {
                Some(id) if id == ADDRESS_ID => ACCOUNT_ID,
                Some(id) if id == ACCOUNT_ID => PASSWORD_ID,
                _ => ADDRESS_ID,
            };
            ui.set_focus(next);
            self.focus_on(match next {
                id if id == ADDRESS_ID => Stop::Address,
                id if id == ACCOUNT_ID => Stop::Account,
                _ => Stop::Password,
            });
        }
        let mut take = false;
        if !self.busy {
            if ui.ctx.key_up || ui.ctx.key_down {
                let n = self.stops().len();
                self.focus = if ui.ctx.key_up { (self.focus + n - 1) % n } else { (self.focus + 1) % n };
                if field_focused.is_some() {
                    ui.set_focus(REMOTE_WINDOW_ID);
                }
                if let Some(Stop::Row(i)) = self.stops().get(self.focus).copied() {
                    self.pick(Some(i));
                }
            }
            if ui.ctx.key_left || ui.ctx.key_right {
                match self.stops().get(self.focus).copied() {
                    Some(Stop::Remember) => self.remember = ui.ctx.key_right,
                    Some(Stop::Mode) => self.new_account = ui.ctx.key_right,
                    Some(Stop::Sex) => self.female = ui.ctx.key_right,
                    _ => {}
                }
            }
            if ui.ctx.key_enter {
                match field_focused {
                    // Return on iOS's keyboard: the next field, then Log in
                    Some(id) if id == ADDRESS_ID => {
                        ui.set_focus(ACCOUNT_ID);
                        self.focus_on(Stop::Account);
                    }
                    Some(id) if id == ACCOUNT_ID => {
                        ui.set_focus(PASSWORD_ID);
                        self.focus_on(Stop::Password);
                    }
                    Some(_) => action = self.connect(),
                    None => take = true,
                }
            }
            if ui.ctx.key_escape {
                if field_focused.is_some() {
                    ui.set_focus(REMOTE_WINDOW_ID);
                } else if self.local_available {
                    action = Some(RemoteAction::SinglePlayer);
                }
            }
        }
        let stops = self.stops();
        self.focus = self.focus.min(stops.len() - 1);
        let pad_stop = (ui.ctx.pad_labels && !self.busy).then(|| stops[self.focus]);
        if take && let Some(stop) = stops.get(self.focus).copied() {
            match stop {
                Stop::Row(i) => self.pick(Some(i)),
                Stop::NewServer => self.pick(None),
                Stop::Address | Stop::Account | Stop::Password => {
                    if let Some(id) = Self::field_id(stop) {
                        ui.set_focus(id);
                    }
                }
                Stop::Remember => self.remember = !self.remember,
                Stop::Mode => self.new_account = !self.new_account,
                Stop::Sex => self.female = !self.female,
                Stop::Forget => {
                    if let Some(i) = self.picked {
                        action = Some(RemoteAction::Forget(i));
                    }
                }
                Stop::Local => action = Some(RemoteAction::SinglePlayer),
                Stop::Connect => action = self.connect(),
            }
        }

        // the sheet
        super::glass_backdrop(ui);
        let mut l = super::glass_layout(ui, 1100.0);
        let upright = crate::menu::narrow_screen(ui.ctx.screen_width, ui.ctx.screen_height);
        if upright {
            let overhang = (l.touch * 0.25).ceil();
            let h = (ui.ctx.screen_height - 16.0 - 2.0 * overhang).min(1100.0).floor();
            let w = (ui.ctx.screen_width - 2.0 * crate::menu::sheet_side(l.touch, true)).floor();
            l.sheet = glass::centred(ui.ctx.screen_width / 2.0, ui.ctx.screen_height / 2.0, w, h);
        }
        ui.window_fixed(REMOTE_WINDOW_ID, l.sheet.w, l.sheet.h, l.sheet.x, l.sheet.y);
        let body = glass::sheet(ui, l.sheet, "Play online");
        let t = l.touch;
        let pad = 16.0;
        let gap = 14.0;
        let mut inner = Rect::new(body.x + pad, body.y + pad, body.w - 2.0 * pad, body.h - 2.0 * pad);
        // fx3 (C4): a controller's hint row along the foot, as every other pad screen has
        if ui.ctx.pad_labels {
            use crate::pad_glyph::PadGlyph;
            let mut hints: Vec<(&[PadGlyph], &str)> = vec![(&[PadGlyph::Up, PadGlyph::Down], "Move"), (&[PadGlyph::A], "Select")];
            if self.local_available {
                hints.push((&[PadGlyph::B], "Single player"));
            }
            let h = crate::glass_sheet::hint_bar_h(ui, inner.w, &hints, 2);
            crate::glass_sheet::hint_bar(ui, Rect::new(inner.x, inner.y + inner.h - h + 6.0, inner.w, h), &hints, 2);
            inner.h -= h;
        }
        let lh = glass::line(ui, 1.0);
        let lb = glass::line(ui, glass::BODY);
        let row_h = (lb + lh + 14.0).max(t).ceil();
        let (list, form) = if upright {
            let rows = (self.servers.len().min(3) + 1) as f32;
            let list_h = (rows * (row_h + 6.0) + lh + 6.0).min(inner.h * 0.38).floor();
            // fx3 (C5): the form as tall as it needs, centred in the room under the servers (it filled the rest
            // with its fields in the top third)
            let room = inner.h - list_h - gap;
            let fields = if self.new_account { 5.0 } else { 4.0 };
            let need = (14.0 + fields * (t + 10.0) + 4.0 * lh + 8.0 + t + 14.0).ceil().min(room);
            let fy = inner.y + list_h + gap + ((room - need) / 2.0).floor();
            (Rect::new(inner.x, inner.y, inner.w, list_h), Rect::new(inner.x, fy, inner.w, need))
        } else {
            let list_w = (inner.w * 0.36).clamp(240.0, 380.0).floor();
            (Rect::new(inner.x, inner.y, list_w, inner.h), Rect::new(inner.x + list_w + gap, inner.y, inner.w - list_w - gap, inner.h))
        };

        // the servers
        glass::text_bold(ui, list.x + 2.0, glass::baseline(ui, list.y, 1.0), "Servers", glass::INK_SOFT, 1.0);
        let mut y = list.y + lh + 6.0;
        let mut ring: Option<Rect> = None;
        let rows_fit = (((list.y + list.h - y) / (row_h + 6.0)).floor() as usize).max(1);
        let shown = self.servers.len().min(ROWS_SHOWN).min(rows_fit.saturating_sub(1));
        for i in 0..=shown {
            let new_row = i == shown;
            let r = Rect::new(list.x, y, list.w, row_h);
            let picked = if new_row { self.picked.is_none() } else { self.picked == Some(i) };
            let id = WidgetId(ROW_ID.0 + if new_row { ROWS_SHOWN as u32 } else { i as u32 });
            let resp = ui.interact(id, ui.touch_hit(r));
            glass::row(ui, r, picked || (resp.hovered() && ui.ctx.mouse_down));
            if resp.clicked() && !self.busy {
                self.pick(if new_row { None } else { Some(i) });
                self.focus_on(if new_row { Stop::NewServer } else { Stop::Row(i) });
            }
            let tx = r.x + 14.0;
            let tw = r.w - 28.0;
            if new_row {
                glass::text_bold(ui, tx, glass::baseline_in(ui, r, glass::BODY), "+  New server", if picked { glass::INK } else { glass::INK_SOFT }, glass::BODY);
                if pad_stop == Some(Stop::NewServer) {
                    ring = Some(r);
                }
            } else {
                let s = &self.servers[i];
                let ty = r.y + ((r.h - lb - lh) / 2.0).floor();
                let name = glass::fit_bold(ui, &s.name, tw, glass::BODY);
                glass::text_bold(ui, tx, glass::baseline(ui, ty, glass::BODY), &name, glass::INK, glass::BODY);
                let detail = if s.account.is_empty() { s.address.clone() } else { format!("{} · {}", s.account, s.address) };
                let detail = glass::fit(ui, &detail, tw, 1.0);
                glass::text(ui, tx, glass::baseline(ui, ty + lb, 1.0), &detail, glass::INK_SOFT, 1.0);
                if pad_stop == Some(Stop::Row(i)) {
                    ring = Some(r);
                }
            }
            y += row_h + 6.0;
        }

        // the form
        glass::face(ui, form, 16.0);
        let fx = form.x + 18.0;
        let fw = form.w - 36.0;
        let label_w = (glass::measure(ui, "Password", glass::BODY) + 20.0).ceil();
        let field_w = fw - label_w;
        let by = form.y + form.h - 14.0 - t;
        let mut y = form.y + 14.0;
        let step = (t + 10.0).min(((by - y - lh * 2.0 - 8.0) / 5.0).floor()).max(t * 0.8);
        let fh = (step - 10.0).max(t * 0.8).min(t);
        // the password field leaves room at its right for Remember (where offered)
        let remember_w = if self.remember_available { (52.0 + 10.0 + glass::measure(ui, "Remember", 1.0) + 16.0).ceil() } else { 0.0 };
        // fx3 (C2): the field a refusal is about, its border tinted
        let problem = matches!(self.status, Some((_, true))).then(|| self.problem_field()).flatten();
        let field_row = |ui: &mut UiFrame, y: f32, label: &str, id: WidgetId, input: &mut TextInput, hint: &str, field_w: f32| -> (Rect, bool) {
            glass::text(ui, fx + 2.0, glass::baseline_in(ui, Rect::new(fx, y, label_w, fh), glass::BODY), label, glass::INK_SOFT, glass::BODY);
            let r = Rect::new(fx + label_w, y, field_w, fh);
            if problem.and_then(Self::field_id) == Some(id) {
                glass::push(ui, glass::rounded(glass::inset(r, -2.5), (r.h * 0.3).min(12.0).floor() + 2.5, glass::WARN));
            }
            let resp = glass::field(ui, id, r, input);
            if input.text.is_empty() && ui.focused() != Some(id) {
                let hint = glass::fit(ui, hint, field_w - 28.0, 1.0);
                glass::text(ui, r.x + 14.0, glass::baseline_in(ui, r, 1.0), &hint, glass::INK_FAINT, 1.0);
            }
            (r, resp.clicked())
        };
        // fx3 (C2): a refusal about a field is said right under that field (the rows below move down a line)
        let refusal = match (&self.status, problem) {
            (Some((text, true)), Some(_)) => Some(text.clone()),
            _ => None,
        };
        self.refusal_under = refusal.as_ref().and(problem);
        let under = |ui: &mut UiFrame, r: Rect, stop: Stop, y: &mut f32| {
            if problem == Some(stop)
                && let Some(text) = &refusal
            {
                let text = glass::fit(ui, text, r.w - 8.0, 1.0);
                glass::text(ui, r.x + 6.0, glass::baseline(ui, r.y + r.h + 2.0, 1.0), &text, glass::WARN, 1.0);
                *y += lh;
            }
        };
        let (ar, at) = field_row(ui, y, "Address", ADDRESS_ID, &mut self.address, "Server address, e.g. play.example.net", field_w);
        under(ui, ar, Stop::Address, &mut y);
        y += step;
        let (cr, ct) = field_row(ui, y, "Account", ACCOUNT_ID, &mut self.account, "Your account on that server", field_w);
        under(ui, cr, Stop::Account, &mut y);
        y += step;
        let hint = if self.remember_available { "Saved only when Remember is on" } else { "Not saved on this device" };
        let (pr, pt) = field_row(ui, y, "Password", PASSWORD_ID, &mut self.password, hint, field_w - remember_w);
        // Remember password: a switch and its label beside the field (the Keychain: iOS and Mac only)
        let remember_r = Rect::new(fx + label_w + field_w - remember_w + 12.0, y, remember_w - 12.0, fh);
        if self.remember_available {
            let resp = ui.interact(REMEMBER_ID, remember_r);
            let sw = Rect::new(remember_r.x, (y + (fh - 30.0) / 2.0).floor(), 52.0, 30.0);
            glass::switch(ui, sw, self.remember);
            glass::text(ui, sw.x + sw.w + 10.0, glass::baseline_in(ui, remember_r, 1.0), "Remember", glass::INK, 1.0);
            if resp.clicked() && !self.busy {
                self.remember = !self.remember;
                self.focus_on(Stop::Remember);
            }
        }
        under(ui, pr, Stop::Password, &mut y);
        y += step;
        for (tapped, stop) in [(at, Stop::Address), (ct, Stop::Account), (pt, Stop::Password)] {
            if tapped {
                self.focus_on(stop);
            }
        }
        // Log in / New account; Male / Female for a new one
        let tw = ((field_w - 6.0) / 2.0).floor();
        let mode_r = Rect::new(fx + label_w, y, field_w, fh);
        // fx3 (C1): the mode as a flat segmented control (it was two blue buttons beside a second "Log in")
        let seg_h = (fh * 0.8).floor();
        let seg = Rect::new(mode_r.x, y + ((fh - seg_h) / 2.0).floor(), mode_r.w, seg_h);
        glass::push(ui, glass::rounded(seg, (seg_h / 2.0).floor(), glass::rgba(70, 92, 128, 0.14)));
        for (id, left, label, on) in [
            (LOGIN_TAB_ID, true, "I have an account", !self.new_account),
            (NEW_TAB_ID, false, "New account", self.new_account),
        ] {
            let half = ((seg.w - 6.0) / 2.0).floor();
            let r = Rect::new(if left { seg.x + 3.0 } else { seg.x + seg.w - 3.0 - half }, seg.y + 3.0, half, seg.h - 6.0);
            let resp = ui.interact(id, ui.touch_hit(r));
            if on {
                glass::push(ui, glass::rounded(Rect::new(r.x, r.y + 1.0, r.w, r.h), (r.h / 2.0).floor(), glass::SHADOW));
                glass::push(ui, glass::rounded(r, (r.h / 2.0).floor(), glass::rgba(255, 255, 255, 0.98)));
            }
            let label = glass::fit(ui, label, r.w - 12.0, 1.0);
            let lw = if on { glass::measure_bold(ui, &label, 1.0) } else { glass::measure(ui, &label, 1.0) };
            let lx = (r.x + (r.w - lw) / 2.0).floor();
            if on {
                glass::text_bold(ui, lx, glass::baseline_in(ui, r, 1.0), &label, glass::INK, 1.0);
            } else {
                glass::text(ui, lx, glass::baseline_in(ui, r, 1.0), &label, glass::INK_SOFT, 1.0);
            }
            if resp.clicked() && !self.busy {
                self.new_account = !left;
                self.focus_on(Stop::Mode);
            }
        }
        y += step;
        let sex_r = Rect::new(fx + label_w, y, field_w, fh);
        if self.new_account {
            glass::text(ui, fx + 2.0, glass::baseline_in(ui, Rect::new(fx, y, label_w, fh), glass::BODY), "Sex", glass::INK_SOFT, glass::BODY);
            if glass::tab(ui, MALE_ID, Rect::new(sex_r.x, y, tw, fh), "Male", !self.female) && !self.busy {
                self.female = false;
                self.focus_on(Stop::Sex);
            }
            if glass::tab(ui, FEMALE_ID, Rect::new(sex_r.x + tw + 6.0, y, tw, fh), "Female", self.female) && !self.busy {
                self.female = true;
                self.focus_on(Stop::Sex);
            }
            y += step;
        }
        // what happened (or what online changes), over the buttons
        let (line, color) = match &self.status {
            // fx3 (C2): said under its field already
            Some((text, true)) if refusal.is_none() => (text.clone(), glass::WARN),
            Some((text, false)) => (text.clone(), glass::INK),
            _ if self.new_account => (
                "Sign-ups must be open on that server. Name and password: 6 characters or more. Sex: your characters' on this account."
                    .to_string(),
                glass::INK_SOFT,
            ),
            _ => ("Your single-player save stays on this device.".to_string(), glass::INK_SOFT),
        };
        let room = ((by - 8.0 - y) / lh).floor().max(1.0) as usize;
        let mut ly = (by - 8.0 - room.min(3) as f32 * lh).max(y);
        for l in glass::wrap(ui, &line, fw, 1.0).into_iter().take(room.min(3)) {
            glass::text(ui, fx, glass::baseline(ui, ly, 1.0), &l, color, 1.0);
            ly += lh;
        }
        // Forget (a remembered server), Single player, Log in / Create
        let bw = (glass::measure_bold(ui, "Single player", glass::TITLE) + 40.0).max(t * 2.4).ceil().min((fw - 12.0) / 2.0);
        let connect_r = Rect::new(fx + fw - bw, by, bw, t);
        let local_r = Rect::new(connect_r.x - 12.0 - bw, by, bw, t);
        let label = if self.busy {
            "Wait…"
        } else if self.new_account {
            "Create"
        } else {
            "Log in"
        };
        if glass::button_enabled(ui, CONNECT_ID, connect_r, label, Kind::Primary, !self.busy) {
            action = self.connect();
            self.focus_on(Stop::Connect);
        }
        if self.local_available && glass::button_enabled(ui, LOCAL_ID, local_r, "Single player", Kind::Secondary, !self.busy) {
            action = Some(RemoteAction::SinglePlayer);
        }
        let forget_r = Rect::new(fx, by, (local_r.x - fx - 12.0).min(bw * 0.8).floor(), t);
        if let Some(i) = self.picked
            && forget_r.w >= t * 1.6
            && glass::button_scaled(ui, FORGET_ID, forget_r, "Forget", Kind::Secondary, !self.busy, 1.0)
        {
            action = Some(RemoteAction::Forget(i));
        }
        if let Some(stop) = pad_stop {
            let r = match stop {
                Stop::Address => Some(ar),
                Stop::Account => Some(cr),
                Stop::Password => Some(pr),
                Stop::Remember => Some(remember_r),
                Stop::Mode => Some(mode_r),
                Stop::Sex => Some(sex_r),
                Stop::Forget => Some(forget_r),
                Stop::Local => Some(local_r),
                Stop::Connect => Some(connect_r),
                Stop::Row(_) | Stop::NewServer => ring,
            };
            if let Some(r) = r {
                glass::focus_outline(ui, r);
            }
        }
        if let Some(RemoteAction::Connect { .. }) = &action {
            ui.set_focus(REMOTE_WINDOW_ID);
        }
        action
    }

    /// Log in / Create: the request, or the reason why not on the status line (no action)
    fn connect(&mut self) -> Option<RemoteAction> {
        match self.request() {
            Ok(a) => Some(a),
            Err(why) => {
                self.status = Some((why, true));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fx3 (C2): Log in with no address: the refusal is said under the address field, not on the status line
    #[test]
    fn a_refusal_is_said_under_its_field() {
        let mut w = RemoteWindow::new(vec![]);
        let mut state = StateCache::new();
        for (sw, sh) in [(1125.0, 603.0), (603.0, 1240.0)] {
            w.status = None;
            w.connect();
            let mut ctx = UiContext::new(sw, sh);
            let mut ui = test_frame(&mut ctx, &mut state);
            w.build(&mut ui);
            assert_eq!(w.refusal_under, Some(Stop::Address), "{sw}x{sh}");
        }
        w.address.text = "play.example.net".into();
        w.account.text = "player1".into();
        w.password.text = "secret1".into();
        w.status = Some(("Rejected from server".into(), true));
        let mut ctx = UiContext::new(1125.0, 603.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        w.build(&mut ui);
        assert_eq!(w.refusal_under, None, "a server's refusal stays on the status line");
    }

    /// fx3 (C2): a refusal names its field (tinted), in the player's words
    #[test]
    fn a_refusal_names_its_field() {
        let mut w = RemoteWindow::new(vec![]);
        assert_eq!(w.problem_field(), Some(Stop::Address));
        assert_eq!(w.request().unwrap_err(), "Enter the server's address.");
        w.address.text = "play.example.net".into();
        assert_eq!(w.problem_field(), Some(Stop::Account));
        w.account.text = "player1".into();
        assert_eq!(w.problem_field(), Some(Stop::Password));
        w.password.text = "secret1".into();
        assert_eq!(w.problem_field(), None);
        w.new_account = true;
        w.account.text = "mario_M".into();
        assert_eq!(w.problem_field(), Some(Stop::Account));
    }
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn entry(name: &str, address: &str, account: &str) -> RemoteEntry {
        RemoteEntry { name: name.into(), address: address.into(), account: account.into(), password: None }
    }

    #[test]
    fn the_last_server_is_picked_with_its_account_and_no_password() {
        let w = RemoteWindow::new(vec![entry("Home", "10.0.0.2:6900", "player1"), entry("Other", "ro.example:6900", "m2")]);
        assert_eq!(w.picked(), Some(0));
        assert_eq!(w.address.text, "10.0.0.2:6900");
        assert_eq!(w.account.text, "player1");
        assert!(w.password.text.is_empty());
        assert!(w.password.is_password, "the password field is masked");
    }

    #[test]
    fn a_request_needs_every_field_and_says_what_is_missing() {
        let mut w = RemoteWindow::new(vec![]);
        assert!(w.request().unwrap_err().contains("address"));
        w.address.text = "home:6900".into();
        assert!(w.request().unwrap_err().contains("account"));
        w.account.text = "player1".into();
        assert!(w.request().unwrap_err().contains("password"));
        w.password.text = "secret1".into();
        assert_eq!(
            w.request(),
            Ok(RemoteAction::Connect { address: "home:6900".into(), account: "player1".into(), password: "secret1".into(), new_account: None, remember: false })
        );
        w.new_account = true;
        w.female = true;
        assert!(matches!(w.request(), Ok(RemoteAction::Connect { new_account: Some('F'), .. })));
        w.account.text = "mario_F".into();
        assert!(w.request().unwrap_err().contains("_M"));
        w.account.text = "abcdefghijklmnopqrstuvw".into();
        assert!(w.request().unwrap_err().contains("21"), "a new account's name leaves room for _M");
    }

    #[test]
    fn enter_in_the_password_logs_in_and_escape_goes_back_to_single_player() {
        let mut w = RemoteWindow::new(vec![entry("Home", "10.0.0.2:6900", "player1")]);
        w.password.text = "secret1".into();
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        {
            let mut ui = test_frame(&mut ctx, &mut state);
            ui.set_focus(PASSWORD_ID);
            ui.ctx.key_enter = true;
            let a = w.build(&mut ui);
            assert!(matches!(a, Some(RemoteAction::Connect { ref address, .. }) if address == "10.0.0.2:6900"), "{a:?}");
        }
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_escape = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        ui.set_focus(REMOTE_WINDOW_ID);
        assert_eq!(w.build(&mut ui), Some(RemoteAction::SinglePlayer));
    }

    #[test]
    fn the_pad_walks_the_stops_and_takes_them() {
        let mut w = RemoteWindow::new(vec![entry("Home", "10.0.0.2:6900", "player1"), entry("Other", "ro.example:6900", "m2")]);
        let mut state = StateCache::new();
        // first frame: the focus on the password (the account is known)
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.pad_labels = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert_eq!(w.build(&mut ui), None);
        assert_eq!(w.stops()[w.focus], Stop::Password);
        // Down: Log in / New account; Right: New account
        for key in ["down", "right"] {
            let mut ctx = UiContext::new(1311.0, 603.0);
            ctx.pad_labels = true;
            match key {
                "down" => ctx.key_down = true,
                _ => ctx.key_right = true,
            }
            let mut ui = test_frame(&mut ctx, &mut state);
            w.build(&mut ui);
        }
        assert!(w.new_account);
        assert!(w.stops().contains(&Stop::Sex));
        // Up x4 from Mode: Password, Account, Address, New server, then the second row
        for _ in 0..5 {
            let mut ctx = UiContext::new(1311.0, 603.0);
            ctx.pad_labels = true;
            ctx.key_up = true;
            let mut ui = test_frame(&mut ctx, &mut state);
            w.build(&mut ui);
        }
        assert_eq!(w.picked(), Some(1));
        assert_eq!(w.account.text, "m2");
    }

    /// rs: Remember password: off by default, on with a kept password, only where offered; never in a Debug line
    #[test]
    fn remember_is_off_by_default_and_follows_a_kept_password() {
        let mut kept = entry("Home", "10.0.0.2:6900", "player1");
        kept.password = Some("secret1".into());
        let mut w = RemoteWindow::new(vec![kept, entry("Other", "ro.example:6900", "m2")]);
        assert_eq!(w.password.text, "secret1");
        assert!(w.remember);
        // not offered (no Keychain): never asked for, and no stop for the pad
        assert!(matches!(w.request(), Ok(RemoteAction::Connect { remember: false, .. })));
        assert!(!w.stops().contains(&Stop::Remember));
        w.remember_available = true;
        assert!(matches!(w.request(), Ok(RemoteAction::Connect { remember: true, .. })));
        assert!(w.stops().contains(&Stop::Remember));
        w.pick(Some(1));
        assert!(!w.remember && w.password.text.is_empty(), "another server: off, no password");
        let shown = format!("{:?} {:?}", w.servers[0], RemoteWindow::new(vec![]).request());
        assert!(!shown.contains("secret1"), "{shown}");
        w.password.text = "secret2".into();
        let shown = format!("{:?}", w.request());
        assert!(!shown.contains("secret2"), "{shown}");
    }

    #[test]
    fn a_busy_window_takes_nothing() {
        let mut w = RemoteWindow::new(vec![entry("Home", "10.0.0.2:6900", "player1")]);
        w.password.text = "secret1".into();
        w.busy = true;
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1311.0, 603.0);
        ctx.key_escape = true;
        ctx.key_enter = true;
        let mut ui = test_frame(&mut ctx, &mut state);
        assert_eq!(w.build(&mut ui), None);
    }

    #[test]
    fn it_fits_an_upright_phone() {
        let mut w = RemoteWindow::new(vec![entry("Home", "10.0.0.2:6900", "player1")]);
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(402.0, 874.0);
        let mut ui = test_frame(&mut ctx, &mut state);
        w.build(&mut ui);
        let out = ui.finish();
        assert!(!out.draw_calls.is_empty());
    }
}
