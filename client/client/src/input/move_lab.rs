//! d36 (TODO 22): the movement spike's lab, behind NOSTALRE_MOVE_PROTO=1 (off: nothing here runs). The stick's walk
//! in four modes, switched in Settings › Display › Controller › Move lab or with View + X:
//!   0 Mainline   the 8-way steer as shipped (d35)
//!   1 A          client-side prediction: the local character is drawn moving at walking speed along the held way
//!                (sub-cell, instant facing), the server's walk (still the steer's requests) reconciled behind it:
//!                a soft pull across the way, a lead capped at LEAD_MAX cells along it, a snap only past SNAP_CELLS
//!   2 A+B        prediction over a direction-stream walk: the map server walks the held way itself
//!                (ios/servers/map_walk.cpp), the client only says the way (on change, and twice a second) and stop
//!   3 A+B+C      the same with easing: the speed builds up (and turns blend) over EASE_SECS, the stop eases out
//! On release the walk ends at the cell the drawn character is heading into: the server is sent there and the drawn
//! character walks on to it (no step back). Attacks, casts, pickups, sitting and dialogs hand back to the mainline.
//! NOSTALRE_MOVE_TRACE=1 logs "lab f" (each frame: drawn, server, error, lead) and "lab correction" lines.

use std::sync::OnceLock;
use std::time::Instant;

use nostalre_game::entity::EntityState;
use nostalre_game::movement::direction_from_delta;
use nostalre_game::walk_guard::{constrain_move, stop_cell};

use super::{SNAP_8WAY, map_direction, snap_dir};
#[allow(unused_imports)]
use super::Steer;
use crate::App;

pub(crate) const MODE_LABELS: [&str; 4] = ["Mainline", "A: prediction", "A+B: direction walk", "A+B+C: easing"];

/// d36's jump (and, NOSTALRE_LAB_SNAP=1, its lead cap) (cells)
const SNAP_CELLS: f32 = 1.5;
const OLD_LEAD_MAX: f32 = 1.2;
/// d37c: past this the drawn place eases fast to the server's (`CATCHUP_SECS`), no jump (cells)
const CATCHUP_CELLS: f32 = 2.5;
/// d37c: the lead along the way: past LEAD_SOFT eased back (`LEAD_SECS`), never past LEAD_MAX. The old hard cap
/// (1.2) held the drawn character 12% of frames (s86) and stopped it dead whenever the server's updates paused
/// (80 ms jitter: pauses up to 0.5 s): a lurch that read as lag
const LEAD_SOFT: f32 = 1.0;
const LEAD_SECS: f32 = 0.15;
/// d37c: after the stop request the drawn character waits this long for the server before the replay may take over
/// with the server elsewhere: handed back at once, a pause between the server's walk updates drew a lurch back
const HANDBACK_GRACE: f32 = 0.3;
/// d37c: the fast catch-up's time constant (seconds)
const CATCHUP_SECS: f32 = 0.08;
/// d37c: only past this is the drawn place put on the server's at once (a warp, a knock-back) (cells)
const TELEPORT_CELLS: f32 = 4.0;
/// d37c: drawn behind the server along the way: pulled forward with this time constant (seconds). Nothing pulled
/// it before, so lost distance (the ease-in, a turn's blend, a slow frame) added up until the 1.5-cell snap
const BEHIND_SECS: f32 = 0.25;
/// The drawn place may run at most this far ahead of the server's along the way (cells; d37c: 1.2 → 2.0, LEAD_SOFT)
const LEAD_MAX: f32 = 2.0;
/// The pull across the way toward the server's line (seconds)
const LATERAL_SECS: f32 = 0.2;
/// Mode C: the speed's build-up and a turn's blend (seconds)
const EASE_SECS: f32 = 0.07;
/// Mode B: the way is said again this often (the map server stops after 1.5 s without it)
const KEEPALIVE_SECS: f32 = 0.5;

static WALK_HOOK: OnceLock<fn(i8)> = OnceLock::new();

/// sr: whether the host registered the walk hook (the capability table's `host.walk`)
pub(crate) fn walk_hook_set() -> bool {
    // rs: the host's map server only (not a remote one's)
    WALK_HOOK.get().is_some() && !crate::remote_active()
}

/// rs: the hook, while the game plays on the host's own map server
fn walk_hook() -> Option<&'static fn(i8)> {
    WALK_HOOK.get().filter(|_| !crate::remote_active())
}

/// The host's way to the map server's direction walk (once, before `run`)
pub fn set_walk_dir_hook(hook: fn(i8)) {
    let _ = WALK_HOOK.set(hook);
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NOSTALRE_MOVE_PROTO").is_ok_and(|v| v == "1"))
}

/// d37c, for comparisons: NOSTALRE_LAB_SNAP=1 brings back d36's reconciliation (a jump past 1.5 cells, no forward
/// pull when behind)
fn old_snap() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NOSTALRE_LAB_SNAP").is_ok_and(|v| v == "1"))
}

fn trace() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NOSTALRE_MOVE_TRACE").is_ok_and(|v| v == "1"))
}

#[derive(Default)]
pub(crate) struct MoveLab {
    /// Drawing the walk (stick held, or walking on to the stop cell)
    active: bool,
    vel: (f32, f32),
    last: Option<Instant>,
    /// Mode B: the way the map server walks, and when it was last said
    sent_dir: Option<i8>,
    sent_at: Option<Instant>,
    /// The way (grid step) held
    way: (i32, i32),
    /// After release: the cell the walk ends at, and (d37c) when the stop was asked
    stop_cell: Option<(u16, u16)>,
    stop_at: Option<Instant>,
    /// The numbers
    pub corrections: u32,
    pub max_err: f32,
    pressed_at: Option<Instant>,
    /// d37c: catching up fast (past SNAP_CELLS) now
    catching_up: bool,
    /// d37c: the per-second numbers (always on in the lab, "lab 1s" lines)
    stats: LabStats,
}

/// d37c: one second of the lab's walk, logged as one line while it walks: frames and the slowest, the drawn place's
/// most ahead of / behind the server along the way and its largest error, the longest gap between the server's walk
/// updates, catch-ups and teleports
#[derive(Default)]
struct LabStats {
    since: Option<Instant>,
    frames: u32,
    frame_max: f32,
    lead_max: f32,
    behind_max: f32,
    err_max: f32,
    gap_max: f32,
    last_srv: Option<Instant>,
    catchups: u32,
    teleports: u32,
    walked: bool,
    /// d37d: the frames' own work and swapchain wait (worst, ms), and frames that missed a refresh slot
    work_max: f32,
    wait_max: f32,
    missed: u32,
}

impl App {
    pub(crate) fn lab_mode_enabled(&self) -> bool {
        enabled()
    }

    /// d38: the movement in force. Everyone's default is A+B+C (Settings › Movement: Modern; Classic = 0); the lab app
    /// may pick A or A+B too. B (and C, which rides on it) needs our own map server's direction walk: on another
    /// server (not the embedded one on loopback) or without the host's hook it falls back to A over move requests
    pub(crate) fn lab_mode(&self) -> u8 {
        let mode = self.config.move_lab_mode.min(3);
        static NO_B: OnceLock<bool> = OnceLock::new();
        // test only: NOSTALRE_MOVE_NO_B=1 acts as if the server had no direction walk (the fallback to A)
        let no_b = *NO_B.get_or_init(|| std::env::var("NOSTALRE_MOVE_NO_B").is_ok_and(|v| v == "1"));
        if mode >= 2 && (no_b || !(walk_hook().is_some() && self.map_on_loopback)) { 1 } else { mode }
    }

    /// View + X: the next mode
    pub(crate) fn lab_cycle(&mut self) {
        if !enabled() {
            return;
        }
        self.lab_release();
        self.config.move_lab_mode = (self.config.move_lab_mode + 1) % 4;
        self.save_config_soon();
        let label = MODE_LABELS[self.config.move_lab_mode as usize];
        tracing::info!("lab: mode {label}");
        self.windows.chat_window.add_system(format!("Move lab: {label}"));
    }

    /// The stick this frame (none: released). True when the lab handled it (the mainline does not steer)
    pub(crate) fn lab_walk(&mut self, now: Instant, stick: (f32, f32)) -> bool {
        let mode = self.lab_mode();
        if mode == 0 || !self.move_smooth() {
            return false;
        }
        let raw_dt = self.lab.last.map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let dt = raw_dt.min(0.05);
        self.lab.last = Some(now);
        let _ = raw_dt;
        let Some(player) = self.game.world.entities.player() else { return true };
        let state = player.state();
        let busy = matches!(
            state,
            EntityState::Attacking | EntityState::SkillExec | EntityState::Casting | EntityState::Pickup | EntityState::Sitting
                | EntityState::Dead | EntityState::Hurt
        );
        if busy {
            // the mainline's way (a walk cancels an attack as before), drawn by the replay
            if self.lab.active {
                self.lab_release();
            }
            return stick == (0.0, 0.0);
        }
        if stick == (0.0, 0.0) {
            if self.lab.sent_dir.is_some() || (self.lab.active && self.lab.stop_cell.is_none()) {
                self.lab_stop();
            }
            if self.lab.stop_cell.is_some() {
                self.lab_walk_on(dt, mode);
            }
            return true;
        }
        if self.lab.pressed_at.is_none() {
            self.lab.pressed_at = Some(now);
            // d37c: the server gap is measured from the push (not from the last walk before it)
            self.lab.stats.last_srv = Some(now);
        }
        self.lab.stop_cell = None;
        // the held way, 8-way with hysteresis (as the mainline's)
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw);
        let (_, way) = snap_dir(map_direction(stick, yaw), self.gamepad.snapped, SNAP_8WAY);
        let Some(o) = way else { return true };
        let a = (o as f32 * 45.0).to_radians();
        let (dx, dy) = (a.cos().round() as i32, a.sin().round() as i32);
        // the server's walk
        if mode == 1 {
            self.stick_steer(now, stick);
        } else {
            self.gamepad.snapped = way;
            let dir = direction_from_delta(dx as f32, dy as f32).map(|d| d as i8).unwrap_or(0);
            let due = self.lab.sent_dir != Some(dir) || self.lab.sent_at.is_none_or(|t| now.duration_since(t).as_secs_f32() >= KEEPALIVE_SECS);
            if due && let Some(hook) = walk_hook() {
                if self.lab.sent_dir != Some(dir) && trace() {
                    tracing::info!("lab: way {dir}");
                }
                hook(dir);
                self.lab.sent_dir = Some(dir);
                self.lab.sent_at = Some(now);
            }
        }
        self.lab.way = (dx, dy);
        self.lab_predict(dt, mode, (dx, dy));
        true
    }

    /// One frame of the drawn walk along `way`
    fn lab_predict(&mut self, dt: f32, mode: u8, way: (i32, i32)) {
        let Some(gat) = self.game.session.gat.as_ref() else { return };
        let Some(player) = self.game.world.entities.player() else { return };
        let speed = player.speed.max(20) as f32;
        let cps = 1000.0 / speed;
        // a diagonal step takes 1.4 straight ones on the server
        let per_axis = if way.0 != 0 && way.1 != 0 { cps / 1.4 } else { cps };
        let target = (way.0 as f32 * per_axis, way.1 as f32 * per_axis);
        let (vx, vy) = if mode >= 3 {
            let k = 1.0 - (-dt / EASE_SECS).exp();
            (self.lab.vel.0 + (target.0 - self.lab.vel.0) * k, self.lab.vel.1 + (target.1 - self.lab.vel.1) * k)
        } else {
            target
        };
        self.lab.vel = (vx, vy);
        let (px, py) = if self.lab.active { player.movement.visual_position() } else { player.movement.position() };
        // mv: only steps the server's walk could take (walk_guard: a walkable cell, no corner cut), sliding along a
        // wall; the old check (the cell only) let a diagonal cut a corner onto the next terrace (c_tower3 183,221)
        let walkable = |x: i32, y: i32| gat.is_walkable(x, y);
        let (mut nx, mut ny) = constrain_move(&walkable, (px, py), (px + vx * dt, py + vy * dt));
        let walked = (nx, ny);
        let (lx, ly) = player.movement.logical_position();
        let n = ((way.0 * way.0 + way.1 * way.1) as f32).sqrt().max(1.0);
        let (ux, uy) = (way.0 as f32 / n, way.1 as f32 / n);
        let (ex, ey) = (nx - lx, ny - ly);
        let err = (ex * ex + ey * ey).sqrt();
        let lead_now = ex * ux + ey * uy;
        {
            let s = &mut self.lab.stats;
            s.walked = true;
            s.lead_max = s.lead_max.max(lead_now);
            s.behind_max = s.behind_max.max(-lead_now);
            s.err_max = s.err_max.max(err);
        }
        let teleport_at = if old_snap() { SNAP_CELLS } else { TELEPORT_CELLS };
        if err > teleport_at {
            self.lab.corrections += 1;
            self.lab.stats.teleports += 1;
            tracing::info!("lab correction: drawn {nx:.2},{ny:.2} server {lx:.2},{ly:.2} ({err:.2} cells)");
            (nx, ny) = (lx, ly);
        } else {
            // across the way: pulled toward the server's line; along it: at most LEAD_MAX ahead, and (d37c) pulled
            // forward when behind
            let lead = lead_now;
            let (sx, sy) = (ex - lead * ux, ey - lead * uy);
            let k = 1.0 - (-dt / LATERAL_SECS).exp();
            nx -= sx * k;
            ny -= sy * k;
            let (soft, hard) = if old_snap() { (OLD_LEAD_MAX, OLD_LEAD_MAX) } else { (LEAD_SOFT, LEAD_MAX) };
            if lead > hard {
                nx -= (lead - hard) * ux;
                ny -= (lead - hard) * uy;
            } else if lead > soft {
                let kl = 1.0 - (-dt / LEAD_SECS).exp();
                nx -= (lead - soft) * kl * ux;
                ny -= (lead - soft) * kl * uy;
            } else if lead < 0.0 && !old_snap() {
                let kb = 1.0 - (-dt / BEHIND_SECS).exp();
                nx -= lead * kb * ux;
                ny -= lead * kb * uy;
            }
            // d37c: far off (a turn the server took late, a burst of server updates): eased fast to the server's
            // place instead of the old jump, which read as "snapped to lag"
            let (fx, fy) = (nx - lx, ny - ly);
            let far = (fx * fx + fy * fy).sqrt();
            if far > CATCHUP_CELLS && !old_snap() {
                if !self.lab.catching_up {
                    self.lab.catching_up = true;
                    self.lab.stats.catchups += 1;
                    tracing::info!("lab catch-up: drawn {nx:.2},{ny:.2} server {lx:.2},{ly:.2} ({far:.2} cells, lead {lead:.2})");
                }
                let kc = 1.0 - (-dt / CATCHUP_SECS).exp();
                nx -= fx * kc;
                ny -= fy * kc;
            } else if far < CATCHUP_CELLS * 0.5 {
                self.lab.catching_up = false;
            }
        }
        // mv: the reconciliation's pulls (across the way, the lead, the catch-up) kept to such steps too; a teleport
        // puts it on the server's place, which is one
        if err <= teleport_at {
            (nx, ny) = constrain_move(&walkable, walked, (nx, ny));
        }
        self.lab.max_err = self.lab.max_err.max(err.min(SNAP_CELLS));
        let facing = direction_from_delta(way.0 as f32, way.1 as f32).unwrap_or(0);
        if trace() {
            let lead = ex * ux + ey * uy;
            tracing::info!("lab f mode={mode} drawn={nx:.3},{ny:.3} server={lx:.3},{ly:.3} err={err:.3} lead={lead:.3} v={:.2}", (vx * vx + vy * vy).sqrt());
        }
        if let Some(p) = self.game.world.entities.player_mut() {
            p.movement.set_predicted(Some(facing));
            p.movement.predict_to(nx, ny);
        }
        self.lab.active = true;
    }

    /// d37c: a server walk update for the player came in: the gap since the last (while the lab walks)
    pub(crate) fn lab_server_walk(&mut self) {
        if self.lab_mode() == 0 {
            return;
        }
        let now = Instant::now();
        let held = self.lab.pressed_at.is_some();
        let s = &mut self.lab.stats;
        if held
            && let Some(last) = s.last_srv
        {
            s.gap_max = s.gap_max.max(now.duration_since(last).as_secs_f32());
        }
        s.last_srv = Some(now);
    }

    /// d37c: each lab frame: the slowest frame; once a second, the second's line (only when the lab walked in it)
    /// (d37d: from the frame loop, every frame: inside the walk code a skipped frame's time was counted too)
    pub(crate) fn lab_stats_frame(&mut self, now: Instant, raw_dt: f32) {
        let s = &mut self.lab.stats;
        let since = *s.since.get_or_insert(now);
        s.frames += 1;
        if raw_dt < 1.0 {
            s.frame_max = s.frame_max.max(raw_dt);
        }
        if now.duration_since(since).as_secs_f32() < 1.0 {
            return;
        }
        // d38b: every build (one line a second while walking, or when the target box changed or a frame ran long)
        let boxes = crate::ui::in_game::BOX_CHANGES.swap(0, std::sync::atomic::Ordering::Relaxed);
        let recent = crate::ui::in_game::BOX_RECENT.lock().map(|mut r| std::mem::take(&mut *r)).unwrap_or_default();
        let panel = nostalre_ui_component::hud::target::PANEL_EVENTS.swap(0, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut log) = nostalre_ui_component::hud::target::PANEL_LOG.lock()
            && !log.is_empty()
        {
            tracing::info!("panel: {}", log.drain(..).collect::<Vec<_>>().join(" | "));
        }
        // d38d: every change logged for now (the panel flicker hunt on the phone)
        if boxes >= 1 {
            tracing::info!("target box: {boxes} change(s), panel {panel}: {}", recent.join(" "));
        }
        if s.walked || s.frame_max > 0.02 || boxes > 1 {
            tracing::info!(
                "lab 1s: frames={} frame_max={:.1}ms work_max={:.1}ms wait_max={:.1}ms missed={} box={boxes} panel={panel} lead_max={:.2} behind_max={:.2} err_max={:.2} srv_gap_max={:.0}ms catchups={} teleports={}",
                s.frames,
                s.frame_max * 1000.0,
                s.work_max,
                s.wait_max,
                s.missed,
                s.lead_max,
                s.behind_max,
                s.err_max,
                s.gap_max * 1000.0,
                s.catchups,
                s.teleports
            );
        }
        let last_srv = s.last_srv;
        *s = LabStats { since: Some(now), last_srv, ..LabStats::default() };
    }

    /// d37d: the last frame's work and swapchain wait (us), and whether it missed its refresh slot
    pub(crate) fn lab_frame_cost(&mut self, work_us: u64, wait_us: u64, missed: bool) {
        let s = &mut self.lab.stats;
        s.work_max = s.work_max.max(work_us as f32 / 1000.0);
        s.wait_max = s.wait_max.max(wait_us as f32 / 1000.0);
        s.missed += u32::from(missed);
    }

    /// The stick let go: the walk ends at the cell the drawn character is heading into
    fn lab_stop(&mut self) {
        // d37: the direction walk only ends (-3); the move request below says where. A stop at the server's own cell
        // ahead (-1) raced that request: taken after it, the unit stopped a cell short of the drawn stop cell and the
        // character stepped back (s82: 0.59 cells)
        let ends = if self.lab.active { -3 } else { -1 };
        if let (Some(_), Some(hook)) = (self.lab.sent_dir.take(), walk_hook()) {
            hook(ends);
        }
        self.lab.sent_at = None;
        self.lab.pressed_at = None;
        self.gamepad.steer = None;
        self.gamepad.snapped = None;
        if !self.lab.active {
            return;
        }
        let Some(player) = self.game.world.entities.player() else { return };
        let (vx, vy) = player.movement.visual_position();
        let n = ((self.lab.way.0 * self.lab.way.0 + self.lab.way.1 * self.lab.way.1) as f32).sqrt().max(1.0);
        let (ux, uy) = (self.lab.way.0 as f32 / n, self.lab.way.1 as f32 / n);
        // mv: a cell ahead the drawn cell steps onto (no corner cut), and only one the server's character walks to
        // by a short path from the cell it is on or entering; else its own (the old pick took any walkable cell ahead:
        // across a corner onto the next terrace the server walked a long way round, or not at all, and the drawn
        // character jumped back)
        let server = player.movement.next_node();
        let Some(gat) = self.game.session.gat.as_ref() else { return };
        let walkable = |x: i32, y: i32| gat.is_walkable(x, y);
        let path_len = |c: (i32, i32)| {
            let path = nostalre_game::path::path_search(gat, server.0, server.1, c.0.max(0) as u16, c.1.max(0) as u16);
            (!path.is_empty()).then_some(path.len())
        };
        let cell = stop_cell(&walkable, (vx, vy), (ux, uy), (server.0 as i32, server.1 as i32), path_len);
        let cell = (cell.0.max(0) as u16, cell.1.max(0) as u16);
        self.lab.stop_cell = Some(cell);
        self.lab.stop_at = Some(Instant::now());
        self.walk_requested("lab-stop", cell);
        self.channel.send_packet(nostalre_network::build_request_move_packet(cell.0, cell.1, self.active_packetver));
        if trace() {
            tracing::info!("lab: stop at {},{} (drawn {vx:.2},{vy:.2})", cell.0, cell.1);
        }
    }

    /// After release: the drawn character walks on to the stop cell (mode C: easing out), then the replay draws again
    fn lab_walk_on(&mut self, dt: f32, mode: u8) {
        let Some(cell) = self.lab.stop_cell else { return };
        let Some(player) = self.game.world.entities.player() else { return };
        let cps = 1000.0 / player.speed.max(20) as f32;
        let (vx, vy) = player.movement.visual_position();
        let (tx, ty) = (cell.0 as f32, cell.1 as f32);
        let (dx, dy) = (tx - vx, ty - vy);
        let d = (dx * dx + dy * dy).sqrt();
        let (lx, ly) = player.movement.logical_position();
        let server_off = ((lx - tx).powi(2) + (ly - ty).powi(2)).sqrt();
        let moving = player.movement.is_moving();
        // the server's walk ended (there, or somewhere else): the replay draws again. Until then the drawn character
        // waits at the stop cell: handed back while the server (behind it) still walked, the replay's smoothing drew it
        // back toward the server's place first (a step back)
        let waited = old_snap() || self.lab.stop_at.is_none_or(|t| t.elapsed().as_secs_f32() >= HANDBACK_GRACE);
        if !moving && (server_off <= 0.3 || (d >= 0.02 && waited)) {
            if let Some(p) = self.game.world.entities.player_mut() {
                if d < 0.02 && server_off <= 0.3 {
                    p.movement.predict_to(lx, ly);
                }
                p.movement.set_predicted(None);
            }
            self.lab.active = false;
            self.lab.stop_cell = None;
            self.lab.vel = (0.0, 0.0);
            return;
        }
        if d < 0.02 {
            return;
        }
        let speed = if mode >= 3 { cps * (d / 0.5).clamp(0.35, 1.0) } else { cps };
        let step = (speed * dt).min(d);
        let mut to = (vx + dx / d * step, vy + dy / d * step);
        // mv: by steps the server's walk could take (the stop cell is one, so this only bites when the map changed)
        if let Some(gat) = self.game.session.gat.as_ref() {
            to = constrain_move(&|x, y| gat.is_walkable(x, y), (vx, vy), to);
        }
        if let Some(p) = self.game.world.entities.player_mut() {
            p.movement.predict_to(to.0, to.1);
        }
    }

    /// The lab lets go at once (a dialog, the menu, a busy state, a mode change): the server's walk stops, the
    /// replay draws
    pub(crate) fn lab_release(&mut self) {
        if let (Some(_), Some(hook)) = (self.lab.sent_dir.take(), walk_hook()) {
            hook(-1);
        }
        self.lab.sent_at = None;
        self.lab.pressed_at = None;
        self.lab.stop_cell = None;
        self.lab.active = false;
        self.lab.catching_up = false;
        self.lab.vel = (0.0, 0.0);
        if let Some(p) = self.game.world.entities.player_mut()
            && p.movement.is_predicted()
        {
            p.movement.set_predicted(None);
        }
    }
}
