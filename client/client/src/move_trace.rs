//! Movement trace (d14 spike): with `NOSTALRE_MOVE_TRACE=1` in env.txt the client logs, as "mvt" lines, every
//! frame of the player's movement and every walk request and server walk it sees. Off by default; the lines are
//! read by ios/scripts/movement-trace.py.
//!
//! ```text
//! mvt f t=MS dt=MS rx= ry= lx= ly= dir=D mv=0|1 dest=X,Y stick=SX,SY yaw=DEG     one frame: rendered (r) and
//!                                                                               logical (l) cell position
//! mvt req t=MS src=stick|tap|hold|queued|approach from=X,Y to=X,Y               a walk request sent
//! mvt srv t=MS start=X,Y dest=X,Y rx= ry= lx= ly=                               a server walk (own), with the
//!                                                                               rendered/logical place before it
//! ```
//!
//! The run's first frame line is preceded by "mvt smooth=0|1" (the d14 setting in force).

use crate::App;

pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NOSTALRE_MOVE_TRACE").is_ok_and(|v| v == "1"))
}

impl App {
    /// d14 smooth movement on: config.json `move_smooth` (default on), `NOSTALRE_MOVE_SMOOTH=0|1` overriding it
    pub(crate) fn move_smooth(&self) -> bool {
        static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
        let env = *ENV.get_or_init(|| match std::env::var("NOSTALRE_MOVE_SMOOTH").as_deref() {
            Ok("0") => Some(false),
            Ok("1") => Some(true),
            _ => None,
        });
        env.unwrap_or(self.config.move_smooth)
    }

    fn trace_ms(&self) -> f64 {
        self.start_time.elapsed().as_secs_f64() * 1000.0
    }

    /// One frame of the player's movement, after the movement and the facing were updated
    pub(crate) fn move_trace_frame(&self, delta: f32) {
        if !enabled() {
            return;
        }
        let Some(p) = self.game.world.entities.player() else {
            return;
        };
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::info!("mvt smooth={}", u8::from(self.move_smooth())));
        let (rx, ry) = p.movement.position();
        let (lx, ly) = p.movement.logical_position();
        let dest = p.movement.destination().map_or("-".to_string(), |(x, y)| format!("{x},{y}"));
        let stick = self.windows.hud.touch_input().stick;
        let yaw = self.renderer.as_ref().map_or(0.0, |r| r.camera.yaw.to_degrees());
        tracing::info!(
            "mvt f t={:.1} dt={:.1} rx={rx:.3} ry={ry:.3} lx={lx:.3} ly={ly:.3} dir={} mv={} dest={dest} stick={:.2},{:.2} yaw={yaw:.0}",
            self.trace_ms(),
            delta * 1000.0,
            p.direction,
            u8::from(p.movement.is_moving()),
            stick.0,
            stick.1,
        );
    }

    /// Every walk request sent: traced, and (d15) any other than the stick's release ends the release's hold on the
    /// server walks that follow it
    pub(crate) fn walk_requested(&mut self, src: &str, to: (u16, u16)) {
        // mD: a walk asked for by the player stops "take me there"
        self.travel_note_walk(src);
        if src != "release" {
            self.gamepad.release_stop = None;
        }
        // mJ: any walk but the attack's own approach is movement input: chill auto-attack stops
        if src != "approach" {
            self.chill_stop(src);
        }
        if !enabled() {
            return;
        }
        let from = self
            .game
            .world
            .entities
            .player()
            .map(|p| p.movement.cell_position())
            .unwrap_or_default();
        tracing::info!(
            "mvt req t={:.1} src={src} from={},{} to={},{}",
            self.trace_ms(),
            from.0,
            from.1,
            to.0,
            to.1
        );
    }

    pub(crate) fn move_trace_server(&self, start: (u16, u16), dest: (u16, u16)) {
        if !enabled() {
            return;
        }
        let Some(p) = self.game.world.entities.player() else {
            return;
        };
        let (rx, ry) = p.movement.position();
        let (lx, ly) = p.movement.logical_position();
        tracing::info!(
            "mvt srv t={:.1} start={},{} dest={},{} rx={rx:.3} ry={ry:.3} lx={lx:.3} ly={ly:.3}",
            self.trace_ms(),
            start.0,
            start.1,
            dest.0,
            dest.1
        );
    }
}
