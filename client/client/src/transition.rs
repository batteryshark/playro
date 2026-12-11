//! d27 (TODO 15a): every map change as a short fade: about 200 ms out to black, held black until the new map has
//! drawn, about 300 ms back in, then the area's name (hud/transition.rs) when the map's name changed. No loading
//! screen. The server's map change arrives unannounced, so the fade out is made by holding that event (and every
//! event after it) for the fade's length before the client acts on them in their order (`take_events`).

use std::time::{Duration, Instant};

use nostalre_game::event::GameEvent;

use crate::App;

/// pA: what the map-prefetch worker reads during the fade out
pub(crate) type Prefetched = (nostalre_game::map_loader::MapData, nostalre_renderer::prefetch::MapPrefetch);

const OUT: Duration = Duration::from_millis(200);
const IN: Duration = Duration::from_millis(300);
/// mA: how long the black screen may wait for the map-prefetch worker before the frame reads the map itself
const PREFETCH_WAIT: Duration = Duration::from_millis(2500);
/// Frames drawn black after the new map loaded, before the fade in (its first frames, its textures)
const BLACK_FRAMES: u32 = 2;

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    /// Fading out; the map change and what came after it, held
    Out { start: Instant, held: Vec<GameEvent> },
    /// Black while the new map loads and draws its first frames
    Black { frames: u32 },
    In { start: Instant },
}

#[derive(Default)]
pub(crate) struct Transition {
    phase: Phase,
    /// The banner to show once the fade in starts: (title, subtitle)
    pending_banner: Option<(String, Option<String>)>,
    banner: Option<(String, Option<String>, Instant)>,
    /// pA: the new map's files read and parsed on a worker during the fade out (`load_map` takes them)
    prefetch: Option<(String, std::thread::JoinHandle<Option<Prefetched>>)>,
    /// fx1 (rv1 F1, F2): where the HUD wants the banner (set each frame before `draw`), else high in the middle
    pub(crate) place: Option<nostalre_ui_component::hud::transition::BannerPlace>,
}

impl Transition {
    /// pA: the prefetched map data for `map_name` (waits for the worker if it is still reading), or None
    pub(crate) fn take_prefetched(&mut self, map_name: &str) -> Option<Prefetched> {
        let (name, job) = self.prefetch.take()?;
        if name != map_name {
            return None;
        }
        let wait = Instant::now();
        let data = job.join().ok().flatten();
        let ms = wait.elapsed().as_millis();
        if ms > 0 {
            tracing::info!("map load: waited {ms} ms for the prefetch of {map_name}");
        }
        data
    }

    /// How black the screen is
    fn alpha(&self) -> f32 {
        match &self.phase {
            Phase::Idle => 0.0,
            Phase::Out { start, .. } => (start.elapsed().as_secs_f32() / OUT.as_secs_f32()).min(1.0),
            Phase::Black { .. } => 1.0,
            Phase::In { start } => 1.0 - (start.elapsed().as_secs_f32() / IN.as_secs_f32()).min(1.0),
        }
    }

    pub(crate) fn active(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    /// d27b: the screen is black or the area banner is up (the target frame waits)
    pub(crate) fn banner_up(&self) -> bool {
        !matches!(self.phase, Phase::Idle) || self.banner.is_some() || self.pending_banner.is_some()
    }

    /// Once a frame, over everything the UI drew: the black and the banner
    pub(crate) fn draw(&mut self, ui: &mut nostalre_ui::frame::UiFrame) {
        use nostalre_ui_component::hud::transition;
        let t = self;
        match &mut t.phase {
            Phase::Black { frames } => {
                *frames += 1;
                if *frames > BLACK_FRAMES {
                    t.phase = Phase::In { start: Instant::now() };
                    if let Some((main, sub)) = t.pending_banner.take() {
                        tracing::info!("transition: fading in; banner \"{main}\" / {sub:?}");
                        t.banner = Some((main, sub, Instant::now()));
                    } else {
                        tracing::info!("transition: fading in");
                    }
                }
            }
            Phase::In { start } if start.elapsed() >= IN => t.phase = Phase::Idle,
            _ => {}
        }
        transition::fade(ui, t.alpha());
        // fx3 (rv3 W10): the area's banner waits under a glass sheet (it lay across Settings' tabs): its time starts
        // again each frame a sheet is up, so it shows whole once the sheet is gone
        if t.banner.is_some() && nostalre_ui_component::glass::sheet_on_screen(ui).is_some() {
            if let Some((_, _, start)) = &mut t.banner {
                *start = Instant::now();
            }
            return;
        }
        if let Some((main, sub, start)) = &t.banner {
            let secs = start.elapsed().as_secs_f32();
            if secs >= transition::BANNER_SECS {
                t.banner = None;
            } else {
                transition::banner_at(ui, main, sub.as_deref(), secs, t.place);
            }
        }
    }
}

impl App {
    /// This frame's network events: all of them, unless a map change is among them, which starts the fade out
    /// and is held with what follows it until the screen is black
    pub(crate) fn take_events(&mut self, mut events: Vec<GameEvent>) -> Vec<GameEvent> {
        let t = &mut self.transition;
        if let Phase::Out { start, held } = &mut t.phase {
            held.append(&mut events);
            if start.elapsed() < OUT {
                return Vec::new();
            }
            // mA: black frames go on drawing while the worker still reads the new map (the frame used to stop and
            // wait for it: "waited N ms"), PREFETCH_WAIT at most
            if t.prefetch.as_ref().is_some_and(|(_, job)| !job.is_finished()) && start.elapsed() < OUT + PREFETCH_WAIT {
                return Vec::new();
            }
            let held = std::mem::take(held);
            t.phase = Phase::Black { frames: 0 };
            tracing::info!("transition: black after {:.0} ms; the map change goes ahead", OUT.as_secs_f64() * 1000.0);
            return held;
        }
        let Some(i) = events.iter().position(|e| matches!(e, GameEvent::MapChanged { .. })) else {
            return events;
        };
        if let GameEvent::MapChanged { map_name, .. } = &events[i] {
            let to = map_name.strip_suffix(".gat").unwrap_or(map_name).to_string();
            let same = self.game.session.current_map.as_deref() == Some(to.as_str());
            tracing::info!(
                "transition: map change to {to} ({}): fading out",
                if same { "same map: no banner" } else { "new map" }
            );
            if !same {
                self.transition.pending_banner = self.banner_for(&to);
                // NOSTALRE_NO_MAP_PREFETCH=1: read on the frame thread as before (measuring)
                static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                let off = *OFF.get_or_init(|| std::env::var_os("NOSTALRE_NO_MAP_PREFETCH").is_some());
                if !off && let Some(grf) = self.grf.clone() {
                    let name = to.clone();
                    let loaded = self.renderer.as_ref().map(|r| r.texture_cache.loaded_names()).unwrap_or_default();
                    let world_mips = self.renderer.as_ref().is_some_and(|r| r.texture_cache.world_filtering());
                    let job = std::thread::Builder::new().name("map-prefetch".into()).spawn(move || {
                        let data = nostalre_game::map_loader::load_map_data(&grf, &name)?;
                        let files = nostalre_renderer::prefetch::prefetch_map(&data.rsw, &data.gnd, &grf, &loaded, world_mips);
                        Some((data, files))
                    });
                    self.transition.prefetch = job.ok().map(|job| (to.clone(), job));
                }
            }
        }
        let held = events.split_off(i);
        self.transition.phase = Phase::Out { start: Instant::now(), held };
        events
    }

    /// The first map entered after login: black, then the fade in and the banner
    pub(crate) fn transition_entered(&mut self, map: &str) {
        self.transition.pending_banner = self.banner_for(map);
        // a map change held behind this entry (the same batch) keeps its fade: its events must still go ahead
        if !matches!(self.transition.phase, Phase::Out { .. }) {
            self.transition.phase = Phase::Black { frames: 0 };
        }
    }

    /// The map's banner texts: kRO's sign for the map where it has one (its texture banner then not shown on iOS),
    /// else the display name
    fn banner_for(&self, map: &str) -> Option<(String, Option<String>)> {
        if let Some(t) = self.game.data_table.map_titles.on_enter(map)
            && !t.main_title.trim().is_empty()
        {
            let sub = t.sub_title.trim();
            return Some((t.main_title.trim().to_string(), (!sub.is_empty()).then(|| sub.to_string())));
        }
        let name = self.game.data_table.map_name.as_ref()?.display_name(map)?;
        // ux (from wm): "Hugel Field 6", as the World Map and the warper say it
        let name = nostalre_game::navigation::world::World::refined_name(map, name).unwrap_or(name);
        Some(nostalre_ui_component::hud::transition::titles(name))
    }
}
