//! rs: Play online. Character select's "Play online" opens the Connect screen (ui-component
//! `account::remote_window`): the game logs in to another rAthena server (someone else's, or a PlayRO home server:
//! docs/HOME-SERVER.md in the PlayRO repo) with an account and password of that server, and "Single player" comes
//! back to this device's own servers and the player's account.
//!
//! While on a remote server ([`remote_active`]):
//! - every host hook that reaches this device's own servers or save answers None (the accessors in main.rs,
//!   loadouts.rs, move_lab.rs): the gear comparison's and the target card's totals, the stat preview, auto-loot by the
//!   embedded map server, Export / Import save, cloud save, the move lab's direction walk. The client then does what
//!   it does on any server without them (server_caps.rs: a stock server is vanilla, a PlayRO one gives its mods by
//!   the handshake; auto-loot by @autoloot for a GM);
//! - the host is told ([`RemoteHooks::changed`]): the iOS host pauses the cloud save (the lock let go), and keeps the
//!   quick resume off;
//! - what the client keeps per character (stash rules, New marks, gear sets) is keyed by the server too, as character
//!   ids repeat from server to server (150000 is everyone's first);
//! - the password lives in memory for the session (a dropped connection logs in again quietly, as d29's), never in
//!   config.json; the account name and the address are remembered (`Config::remote_servers`).
//!
//! `Config::remote_resume`: the game left while on a remote server opens on the Connect screen next time, and the iOS
//! host does not start its own servers until Single player asks ([`RemoteHooks::start_local`]).
use crate::App;
use crate::config::{RemoteServer, SoloLaunch};
use nostalre_game::app_state::AppState;
use nostalre_network::NetworkCommand;
use nostalre_ui_component::account::remote_window::{RemoteAction, RemoteEntry, RemoteWindow};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How many servers the Connect screen remembers
pub const REMOTE_SERVERS_KEPT: usize = 8;
/// A login with no answer at all (an address nothing answers at) gives up after this
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// The host's own servers may take this long to come up after Single player asked for them (a cold map server)
const LOCAL_START_TIMEOUT: Duration = Duration::from_secs(240);

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// True while the game is on a remote server (from Log in until Single player): the host's hooks are off
pub fn remote_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// The host's own servers, as [`RemoteHooks::local_servers`] says
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalServers {
    /// Not started (the launch was on a remote server)
    NotStarted,
    Starting,
    Up,
    Failed,
}

/// rs: what a host with its own servers (iOS) does for Play online
#[derive(Clone, Copy)]
pub struct RemoteHooks {
    /// The game went on (true) or off (false) a remote server: the cloud save pauses or carries on
    pub changed: fn(bool),
    /// Its servers' state
    pub local_servers: fn() -> LocalServers,
    /// Start them (Single player after a launch on a remote server)
    pub start_local: fn(),
}

static HOOKS: std::sync::OnceLock<RemoteHooks> = std::sync::OnceLock::new();

/// Sets the host's Play online hooks (once, before `run`)
pub fn set_remote_hooks(hooks: RemoteHooks) {
    let _ = HOOKS.set(hooks);
}

fn hooks() -> Option<RemoteHooks> {
    HOOKS.get().copied()
}

/// rs: the host's secure store for Remember password (iOS and Mac: the Keychain, this device only). Keys are
/// "account@host:port". Without it (Linux, Windows, Android: no simple secure store there) the option is not shown
#[derive(Clone, Copy)]
pub struct SecretHooks {
    pub load: fn(&str) -> Option<String>,
    pub store: fn(&str, &str) -> bool,
    pub forget: fn(&str),
}

static SECRETS: std::sync::OnceLock<SecretHooks> = std::sync::OnceLock::new();

/// Sets the host's secure store (once, before `run`)
pub fn set_secret_hooks(hooks: SecretHooks) {
    let _ = SECRETS.set(hooks);
}

fn secrets() -> Option<SecretHooks> {
    SECRETS.get().copied()
}

/// The store's key for an account on a server
pub(crate) fn secret_key(account: &str, address: &str) -> String {
    format!("{account}@{address}")
}

/// The remote session: the server, the login (its password in memory only)
pub(crate) struct RemoteSession {
    pub server: RemoteServer,
    pub login: SoloLaunch,
    /// The account was asked to be made (`_M` / `_F`): the first login carries the suffix
    pub new_account: Option<char>,
    /// Remember password: kept in the host's secure store once the login works (false: a kept one forgotten)
    pub remember: bool,
}

#[derive(Default)]
pub(crate) struct Remote {
    /// The Connect screen, while it is up (app state Login)
    pub screen: Option<RemoteWindow>,
    pub session: Option<RemoteSession>,
    /// A login sent: when (the screen's timeout)
    pub asked: Option<Instant>,
    /// Single player asked the host to start its servers: when (the login follows once they are up)
    pub waiting_local: Option<Instant>,
}

/// "host:port" of a remembered server, as the list shows it, with its kept password (the secure store's)
fn entry(s: &RemoteServer) -> RemoteEntry {
    let password = secrets().and_then(|h| (h.load)(&secret_key(&s.account, &s.address())));
    RemoteEntry {
        name: if s.name.is_empty() { s.host.clone() } else { s.name.clone() },
        address: s.address(),
        account: s.account.clone(),
        password,
    }
}

/// `servers` with `server` first (the same address replaced), at most [`REMOTE_SERVERS_KEPT`]
pub(crate) fn remember(servers: &mut Vec<RemoteServer>, server: RemoteServer) {
    servers.retain(|s| !s.same_place(&server));
    servers.insert(0, server);
    servers.truncate(REMOTE_SERVERS_KEPT);
}

/// What a refused login means on the Connect screen (rAthena's codes; a new account's are the creation's)
pub(crate) fn refusal(code: u8, new_account: bool) -> String {
    match (code, new_account) {
        (0, true) => "This server does not make accounts from the game (or refused the name). Ask its owner for one.".into(),
        (1, true) => "That name is taken, or the name or the password is too short (6 characters each, usually).".into(),
        (3, true) => "The server makes one account at a time: try again in a few seconds.".into(),
        (0, false) => "No such account on this server. New account makes one, where the server allows it.".into(),
        (1, false) => "Wrong password.".into(),
        (2, _) => "This account has expired.".into(),
        (3, false) => "The server rejected the login.".into(),
        (4, _) | (6, _) => "This account is blocked on this server.".into(),
        (5, _) => "The server wants another game version (PlayRO speaks packet version 20250716).".into(),
        _ => format!("The server refused the login (code {code})."),
    }
}

impl App {
    /// rs: the Connect screen's address for the login, else the configured login server's
    pub(crate) fn login_address(&self) -> Option<String> {
        if let Some(s) = &self.remote.session {
            return Some(s.server.address());
        }
        self.config
            .login_servers
            .get(self.selected_login_server)
            .map(|s| format!("{}:{}", s.host, s.port))
    }

    /// rs: the login the game makes by itself: the remote session's, else the host's player (config `solo`)
    pub(crate) fn auto_login(&self) -> Option<&SoloLaunch> {
        match &self.remote.session {
            Some(s) => Some(&s.login),
            None => self.config.solo.as_ref(),
        }
    }

    pub(crate) fn auto_login_mut(&mut self) -> Option<&mut SoloLaunch> {
        match &mut self.remote.session {
            Some(s) => Some(&mut s.login),
            None => self.config.solo.as_mut(),
        }
    }

    /// rs: what keys a character's own client-side data (stash rules, New marks, gear sets): its id, and on a remote
    /// server the server's address too
    pub(crate) fn char_key(&self, gid: u32) -> String {
        match &self.remote.session {
            Some(s) => format!("{gid}@{}", s.server.address()),
            None => gid.to_string(),
        }
    }

    /// rs: the remote server's name while on one (character select's title, Settings' cloud row)
    pub(crate) fn remote_name(&self) -> Option<String> {
        self.remote.session.as_ref().map(|s| {
            if s.server.name.is_empty() { s.server.host.clone() } else { s.server.name.clone() }
        })
    }

    /// rs: character select's Play online / Single player
    pub(crate) fn remote_char_select_button(&mut self) {
        if self.remote.session.is_some() {
            tracing::info!("play online: Single player from character select");
            self.remote_single_player();
        } else {
            self.open_remote_screen();
        }
    }

    /// rs: the Connect screen, from character select (the char server left) or at launch (`remote_resume`)
    pub(crate) fn open_remote_screen(&mut self) {
        tracing::info!("play online: the Connect screen ({} server(s) remembered)", self.config.remote_servers.len());
        self.channel.send_cmd(NetworkCommand::Disconnect);
        self.leave_account_screens();
        let mut w = RemoteWindow::new(self.config.remote_servers.iter().map(entry).collect());
        // a host without its own servers and no automatic login: Single player is the login screen
        w.local_available = true;
        w.remember_available = secrets().is_some();
        self.remote.screen = Some(w);
        self.remote.asked = None;
        self.game.session.app_state = AppState::Login;
    }

    /// Back to a login screen: no account screen, no session
    fn leave_account_screens(&mut self) {
        self.server_list_window = None;
        self.char_select_window = None;
        self.char_create_window = None;
        self.account_anims.clear();
        self.game.session.login_session = None;
        self.windows.system_menu.open = false;
        self.solo_entering = false;
        self.account_dialog.dismiss();
    }

    /// rs: the Connect screen's answer
    pub(crate) fn remote_action(&mut self, action: RemoteAction) {
        match action {
            RemoteAction::Forget(i) => {
                if i < self.config.remote_servers.len() {
                    let gone = self.config.remote_servers.remove(i);
                    if let Some(h) = secrets() {
                        (h.forget)(&secret_key(&gone.account, &gone.address()));
                    }
                    tracing::info!("play online: forgot {}", gone.address());
                    self.config.save("config.json");
                    if let Some(w) = &mut self.remote.screen {
                        w.servers = self.config.remote_servers.iter().map(entry).collect();
                        w.pick(if w.servers.is_empty() { None } else { Some(0) });
                    }
                }
            }
            RemoteAction::SinglePlayer => self.remote_single_player(),
            RemoteAction::Connect { address, account, password, new_account, remember } => {
                let Some((host, port)) = RemoteServer::parse_address(&address) else {
                    if let Some(w) = &mut self.remote.screen {
                        w.status = Some(("That address does not read as host or host:port.".into(), true));
                    }
                    return;
                };
                // a remembered server keeps the name it had
                let name = self
                    .config
                    .remote_servers
                    .iter()
                    .find(|s| s.host.eq_ignore_ascii_case(&host) && s.port == port)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                let server = RemoteServer { name, host, port, account: account.clone() };
                self.remote_login(server, account, password, new_account, remember);
            }
        }
    }

    fn remote_login(&mut self, server: RemoteServer, account: String, password: String, new_account: Option<char>, remember: bool) {
        tracing::info!(
            "play online: logging in to {} as {account}{}",
            server.address(),
            if new_account.is_some() { " (making the account)" } else { "" }
        );
        self.channel.send_cmd(NetworkCommand::Disconnect);
        self.remote.session = Some(RemoteSession {
            server,
            login: SoloLaunch { username: account.clone(), password: password.clone(), char_id: None },
            new_account,
            remember,
        });
        if let Some(w) = &mut self.remote.screen {
            w.busy = true;
            w.status = Some((format!("Connecting to {}…", w.address.text.trim()), false));
        }
        self.remote.asked = Some(Instant::now());
        let username = match new_account {
            Some(sex) => format!("{account}_{sex}"),
            None => account,
        };
        self.pending_events.push(nostalre_game::event::GameEvent::RequestLogin { username, password });
    }

    /// The hooks off or on, the host told, Settings told
    fn set_remote(&mut self, on: bool) {
        if ACTIVE.swap(on, Ordering::Relaxed) != on {
            // the gear sets read again for the next character (ids repeat from server to server)
            self.game.character.loadouts = Default::default();
            tracing::info!("play online: {}", if on { "on a remote server: the host's hooks are off" } else { "back on this device's servers" });
            if let Some(h) = hooks() {
                (h.changed)(on);
            }
        }
        nostalre_ui_component::menu::set_online(if on { self.remote_name().or(Some(String::new())) } else { None });
    }

    /// rs: Single player: off the remote server, this device's servers (started first when the launch was remote),
    /// the player's login, character select
    pub(crate) fn remote_single_player(&mut self) {
        self.channel.send_cmd(NetworkCommand::Disconnect);
        self.remote.session = None;
        self.remote.asked = None;
        self.set_remote(false);
        if self.config.remote_resume {
            self.config.remote_resume = false;
            self.config.save("config.json");
        }
        self.leave_account_screens();
        self.game.session.app_state = AppState::Login;
        match hooks().map(|h| (h.local_servers)()) {
            Some(LocalServers::NotStarted) => {
                tracing::info!("play online: starting this device's servers");
                if let Some(h) = hooks() {
                    (h.start_local)();
                }
                self.remote_wait_local();
            }
            Some(LocalServers::Starting) => self.remote_wait_local(),
            _ => self.remote_local_login(),
        }
    }

    fn remote_wait_local(&mut self) {
        self.remote.waiting_local = Some(Instant::now());
        let w = self.remote.screen.get_or_insert_with(|| RemoteWindow::new(Vec::new()));
        w.busy = true;
        w.status = Some(("Starting single player…".into(), false));
    }

    /// The player's own login (char select), or the login screen without one
    fn remote_local_login(&mut self) {
        self.remote.waiting_local = None;
        self.remote.screen = None;
        self.select_login_server(0);
        if let Some(solo) = &self.config.solo {
            tracing::info!("play online: single player: logging in to this device's servers");
            self.pending_events.push(nostalre_game::event::GameEvent::RequestLogin {
                username: solo.username.clone(),
                password: solo.password.clone(),
            });
        }
    }

    /// Once a frame: the login's timeout, this device's servers coming up
    pub(crate) fn remote_frame(&mut self) {
        if let Some(since) = self.remote.waiting_local {
            let state = hooks().map_or(LocalServers::Up, |h| (h.local_servers)());
            match state {
                LocalServers::Up => {
                    tracing::info!("play online: this device's servers are up after {:.1}s", since.elapsed().as_secs_f32());
                    self.remote_local_login();
                }
                LocalServers::Failed => {
                    self.remote.waiting_local = None;
                    if let Some(w) = &mut self.remote.screen {
                        w.busy = false;
                        w.status = Some(("This device's servers did not start: close the app and open it again.".into(), true));
                    }
                }
                _ if since.elapsed() > LOCAL_START_TIMEOUT => {
                    self.remote.waiting_local = None;
                    if let Some(w) = &mut self.remote.screen {
                        w.busy = false;
                        w.status = Some(("This device's servers are slow to start: try Single player again.".into(), true));
                    }
                }
                _ => {}
            }
        }
        if let Some(asked) = self.remote.asked
            && self.remote.screen.is_some()
            && self.game.session.app_state == AppState::Login
            && asked.elapsed() > CONNECT_TIMEOUT
        {
            let address = self.remote.session.as_ref().map(|s| s.server.address()).unwrap_or_default();
            tracing::info!("play online: no answer from {address} in {CONNECT_TIMEOUT:?}");
            self.remote_failed(format!("No answer from {address}. Check the address, and that the server is up and reachable."));
        }
    }

    /// rs: off the remote server (character select's ✕): the Connect screen, the hooks back on
    pub(crate) fn remote_logout(&mut self) {
        self.channel.send_cmd(NetworkCommand::Disconnect);
        self.remote.session = None;
        self.remote.asked = None;
        self.set_remote(false);
        self.open_remote_screen();
    }

    /// The login did not get through: the Connect screen says why, nothing is on
    pub(crate) fn remote_failed(&mut self, why: String) {
        self.channel.send_cmd(NetworkCommand::Disconnect);
        self.remote.asked = None;
        self.remote.session = None;
        self.set_remote(false);
        if self.remote.screen.is_none() {
            self.open_remote_screen();
        }
        if let Some(w) = &mut self.remote.screen {
            w.busy = false;
            w.status = Some((why, true));
        }
    }

    /// rs: a refused login while the Connect screen is up (true: handled here)
    pub(crate) fn remote_login_refused(&mut self, code: u8) -> bool {
        if self.remote.screen.is_none() || self.remote.session.is_none() {
            return false;
        }
        let new_account = self.remote.session.as_ref().is_some_and(|s| s.new_account.is_some());
        tracing::info!("play online: login refused (code {code}{})", if new_account { ", making the account" } else { "" });
        self.remote_failed(refusal(code, new_account));
        true
    }

    /// rs: the connection dropped or could not be made while the Connect screen waits (true: handled here)
    pub(crate) fn remote_disconnected(&mut self, reason: &str) -> bool {
        if self.remote.screen.is_none() || self.remote.asked.is_none() {
            return false;
        }
        let address = self.remote.session.as_ref().map(|s| s.server.address()).unwrap_or_default();
        tracing::info!("play online: could not reach {address}: {reason}");
        self.remote_failed(format!("Could not reach {address} ({reason})."));
        true
    }

    /// rs: the remote server accepted the login: the server remembered (no password), the Connect screen gone, the
    /// next launch opens on it
    pub(crate) fn remote_login_accepted(&mut self) {
        let Some(session) = &mut self.remote.session else { return };
        // the account exists now: a reconnect logs in plainly
        session.new_account = None;
        let server = session.server.clone();
        tracing::info!("play online: logged in to {}", server.address());
        // Remember password: kept (or a kept one forgotten) only now that it worked
        if let Some(h) = secrets() {
            let key = secret_key(&session.login.username, &server.address());
            if session.remember {
                let kept = (h.store)(&key, &session.login.password);
                tracing::info!("play online: password {} in the secure store", if kept { "kept" } else { "NOT kept (the store refused)" });
            } else {
                (h.forget)(&key);
            }
        }
        remember(&mut self.config.remote_servers, server);
        self.config.remote_resume = true;
        self.config.save("config.json");
        self.remote.screen = None;
        self.remote.asked = None;
        self.set_remote(true);
    }

    /// rs: character select's button and title for where the game is
    pub(crate) fn remote_char_select(&self, win: &mut nostalre_ui_component::account::char_select_window::CharSelectWindow) {
        win.online_entry = true;
        win.online = self.remote_name();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str, port: u16) -> RemoteServer {
        RemoteServer { name: String::new(), host: host.into(), port, account: "a".into() }
    }

    #[test]
    fn remembering_puts_the_server_first_once_and_keeps_eight() {
        let mut list = Vec::new();
        for i in 0..10 {
            remember(&mut list, server(&format!("h{i}"), 6900));
        }
        assert_eq!(list.len(), REMOTE_SERVERS_KEPT);
        assert_eq!(list[0].host, "h9");
        remember(&mut list, server("H5", 6900));
        assert_eq!(list[0].host, "H5");
        assert_eq!(list.iter().filter(|s| s.host.eq_ignore_ascii_case("h5")).count(), 1);
        remember(&mut list, server("h5", 7000));
        assert_eq!(list.iter().filter(|s| s.host.eq_ignore_ascii_case("h5")).count(), 2, "another port is another server");
    }

    #[test]
    fn refusals_say_what_to_do() {
        assert!(refusal(1, false).contains("Wrong password"));
        assert!(refusal(0, false).contains("No such account"));
        assert!(refusal(0, true).contains("does not make accounts"));
        assert!(refusal(1, true).contains("taken"));
        assert!(refusal(5, false).contains("20250716"));
    }

    #[test]
    fn addresses_parse_with_rathenas_port_by_default() {
        assert_eq!(RemoteServer::parse_address("home.example.net"), Some(("home.example.net".into(), 6900)));
        assert_eq!(RemoteServer::parse_address(" 192.168.1.20:7000 "), Some(("192.168.1.20".into(), 7000)));
        assert_eq!(RemoteServer::parse_address("[fd00::2]:6900"), Some(("fd00::2".into(), 6900)));
        assert_eq!(RemoteServer::parse_address("fd00::2"), Some(("fd00::2".into(), 6900)));
        assert_eq!(RemoteServer::parse_address("host:notaport"), None);
        assert_eq!(RemoteServer::parse_address("host:0"), None);
        assert_eq!(RemoteServer::parse_address(""), None);
        assert_eq!(RemoteServer::parse_address("two words"), None);
        assert_eq!(server("fd00::2", 6900).address(), "[fd00::2]:6900");
        assert_eq!(server("h", 6900).address(), "h:6900");
    }

    #[test]
    fn secret_keys_name_the_account_and_the_server() {
        assert_eq!(secret_key("player1", "10.0.0.2:6900"), "player1@10.0.0.2:6900");
        assert_ne!(secret_key("player1", "a:6900"), secret_key("player1", "a:7000"));
    }

    #[test]
    fn the_flag_is_off_by_default() {
        assert!(!remote_active());
    }
}
