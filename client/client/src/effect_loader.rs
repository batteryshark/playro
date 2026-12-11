//! Effect art loads a little each frame instead of all at once on the first map: there it took seconds on the
//! RP6, the input queue went unread and Android called the game not responding (2026-10-21). First what draws
//! wrong when missing (the hand-written effects' textures draw white, their sprites not at all), then the common
//! effects (hits, heals, level up, warps), then the player's own skills once the skill list comes, then the rest.
//! An STR effect played before its turn loads when it plays (`game_updates`), with the names tried after its
//! first.
use crate::App;
use models::enums::effect_id::EffectId;
use models::enums::skill_enums::SkillEnum;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// A frame's share of loading; one item goes each frame even when it alone takes longer
const FRAME_BUDGET: Duration = Duration::from_millis(4);
/// d37d: the move lab: the frame's share of uploading prepared STR art and loading the small textures and sprites
const UPLOAD_BUDGET: Duration = Duration::from_millis(1);
/// d37d: the lab's loading finished (no worker started again)
static LAB_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Effects nearly every session shows soon: hits, heals, levels, refining and brewing, warps, items, MVPs
const COMMON: [EffectId; 23] = [
    EffectId::Hit1,
    EffectId::Hit2,
    EffectId::Hitline7,
    EffectId::Heal,
    EffectId::Heal2,
    EffectId::Heal3,
    EffectId::Heal4,
    EffectId::Angel,
    EffectId::Angel2,
    EffectId::Angel3,
    EffectId::Joblvup,
    EffectId::Joblvup50,
    EffectId::Refineok,
    EffectId::Refinefail,
    EffectId::Warpzone2,
    EffectId::Portal,
    EffectId::Portal2,
    EffectId::Readyportal2,
    EffectId::Teleportation2,
    EffectId::Entry2,
    EffectId::GetItem,
    EffectId::Mvp,
    EffectId::Lockon,
];

enum Asset {
    Texture(String),
    Sprite(&'static str),
    /// An STR effect: its first name, then the names tried after it
    Str(&'static [&'static str]),
}

pub(crate) struct EffectLoader {
    queue: VecDeque<Asset>,
    /// Every STR effect's names by its first, for one loaded when it plays
    str_names: HashMap<&'static str, &'static [&'static str]>,
    started: Option<Instant>,
    loaded: usize,
    /// d37d (the move lab): STR effects are read and decoded on a worker thread; the frame only uploads them
    prepared: Option<std::sync::mpsc::Receiver<nostalre_renderer::effect::str_pipeline::PreparedStr>>,
    worker_done: bool,
}

impl EffectLoader {
    pub(crate) fn new() -> Self {
        let all_strs = nostalre_game::effect::effect_str_names();
        let str_names = all_strs.iter().map(|names| (names[0], *names)).collect();
        let mut queue: VecDeque<Asset> = nostalre_game::effect::effect_texture_paths()
            .into_iter()
            .map(Asset::Texture)
            .collect();
        let mut sprites: Vec<&'static str> = nostalre_game::effect::effect_spr_paths();
        sprites.extend(nostalre_game::effect::custom_effect_sprite_paths());
        sprites.extend(nostalre_game::effect::skill_unit_sprite_paths());
        sprites.sort();
        sprites.dedup();
        queue.extend(sprites.into_iter().map(Asset::Sprite));
        let common = COMMON
            .into_iter()
            .filter_map(nostalre_game::effect::str_names_of);
        queue.extend(common.map(Asset::Str));
        queue.extend(all_strs.into_iter().map(Asset::Str));
        Self {
            queue,
            str_names,
            started: None,
            loaded: 0,
            prepared: None,
            worker_done: false,
        }
    }

    /// The names an STR effect is also found under, after `name`
    pub(crate) fn other_names(&self, name: &str) -> &'static [&'static str] {
        self.str_names.get(name).map_or(&[], |names| &names[1..])
    }

    /// The player's skills come first: their STR effects go to the front of what is left
    pub(crate) fn put_skills_first(&mut self, skills: impl Iterator<Item = SkillEnum>) {
        if self.queue.is_empty() {
            return;
        }
        for skill in skills {
            let ids = nostalre_game::effect::skill_effect_ids(skill);
            for names in ids
                .into_iter()
                .filter_map(nostalre_game::effect::str_names_of)
            {
                self.queue.push_front(Asset::Str(names));
            }
        }
    }
}

impl App {
    /// A frame's share of the effect art; nothing once it is all in
    pub(crate) fn load_effects_in_background(&mut self) {
        let (Some(renderer), Some(grf)) = (self.renderer.as_mut(), self.grf.as_ref()) else {
            return;
        };
        let loader = &mut self.effect_loader;
        // d37d: the move lab: the STR effects (254 of them took over 5 ms each on the frame, up to 47 ms: s87) go to
        // a worker thread for their reads and decodes; each frame uploads what it finished within UPLOAD_BUDGET
        // d38: for everyone (NOSTALRE_EFFECT_WORKER=0: the old way, all on the frame)
        if !std::env::var("NOSTALRE_EFFECT_WORKER").is_ok_and(|v| v == "0") {
            if LAB_DONE.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            if loader.prepared.is_none() && !loader.worker_done {
                let mut strs = Vec::new();
                loader.queue.retain(|a| match a {
                    Asset::Str(names) => {
                        strs.push(*names);
                        false
                    }
                    _ => true,
                });
                let (tx, rx) = std::sync::mpsc::channel();
                let grf = grf.clone();
                let spawned = std::thread::Builder::new().name("effect-prep".into()).spawn(move || {
                    for names in strs {
                        let prepared = nostalre_renderer::effect::str_pipeline::prepare_str(names[0], &names[1..], &grf);
                        if tx.send(prepared).is_err() {
                            return;
                        }
                    }
                });
                if spawned.is_ok() {
                    loader.prepared = Some(rx);
                    tracing::info!("effects: STR art read and decoded on a worker thread");
                }
            }
            let start = Instant::now();
            let started = *loader.started.get_or_insert(start);
            if let Some(rx) = &loader.prepared {
                loop {
                    match rx.try_recv() {
                        Ok(prepared) => {
                            if !self.str_effects.known(&prepared.name) {
                                self.str_effects.insert_prepared(
                                    prepared,
                                    &renderer.texture_cache,
                                    &renderer.device.device,
                                    &renderer.device.queue,
                                );
                            }
                            loader.loaded += 1;
                            if start.elapsed() >= UPLOAD_BUDGET {
                                break;
                            }
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            loader.prepared = None;
                            loader.worker_done = true;
                            break;
                        }
                    }
                }
            }
            // the textures and sprites (cheap) as before, in what is left of the budget
            while start.elapsed() < UPLOAD_BUDGET
                && let Some(asset) = loader.queue.pop_front()
            {
                match asset {
                    Asset::Texture(path) => {
                        renderer.load_effect_texture(&path, grf);
                    }
                    Asset::Sprite(path) => {
                        self.effect_sprites.load(
                            path,
                            grf,
                            &renderer.device.device,
                            &renderer.device.queue,
                            &renderer.texture_cache.bind_group_layout,
                        );
                    }
                    Asset::Str(names) => {
                        self.str_effects.load(
                            names[0],
                            &names[1..],
                            grf,
                            &mut renderer.texture_cache,
                            &renderer.device.device,
                            &renderer.device.queue,
                        );
                    }
                }
                loader.loaded += 1;
            }
            if loader.queue.is_empty() && loader.worker_done && loader.started.is_some() {
                tracing::info!(
                    "Effect art loaded in the background: {} items in {:.1} s",
                    loader.loaded,
                    started.elapsed().as_secs_f32()
                );
                loader.started = None;
                loader.worker_done = false;
                loader.prepared = None;
                // nothing more to do: the queue is empty and stays so
                loader.queue.clear();
                LAB_DONE.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            return;
        }
        if loader.queue.is_empty() {
            return;
        }
        let start = Instant::now();
        let started = *loader.started.get_or_insert(start);
        while let Some(asset) = loader.queue.pop_front() {
            let item = Instant::now();
            let what = match &asset {
                Asset::Texture(p) => format!("texture {p}"),
                Asset::Sprite(p) => format!("sprite {p}"),
                Asset::Str(n) => format!("str {}", n[0]),
            };
            match asset {
                Asset::Texture(path) => {
                    renderer.load_effect_texture(&path, grf);
                }
                Asset::Sprite(path) => {
                    self.effect_sprites.load(
                        path,
                        grf,
                        &renderer.device.device,
                        &renderer.device.queue,
                        &renderer.texture_cache.bind_group_layout,
                    );
                }
                Asset::Str(names) => {
                    self.str_effects.load(
                        names[0],
                        &names[1..],
                        grf,
                        &mut renderer.texture_cache,
                        &renderer.device.device,
                        &renderer.device.queue,
                    );
                }
            }
            loader.loaded += 1;
            if crate::move_trace::enabled() && item.elapsed() >= Duration::from_millis(5) {
                tracing::info!("effect item {:.1} ms: {what}", item.elapsed().as_secs_f32() * 1000.0);
            }
            if start.elapsed() >= FRAME_BUDGET {
                break;
            }
        }
        if loader.queue.is_empty() {
            tracing::info!(
                "Effect art loaded in the background: {} items in {:.1} s",
                loader.loaded,
                started.elapsed().as_secs_f32()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_common_effects_and_every_str_are_queued() {
        let loader = EffectLoader::new();
        let strs = loader
            .queue
            .iter()
            .filter(|a| matches!(a, Asset::Str(_)))
            .count();
        assert!(strs >= loader.str_names.len());
        assert_eq!(
            loader.other_names("newfirewall"),
            &["firewall1", "firewall2"]
        );
        assert!(loader.other_names("no such effect").is_empty());
    }

    #[test]
    fn a_skill_goes_to_the_front() {
        let mut loader = EffectLoader::new();
        loader.put_skills_first(std::iter::once(SkillEnum::AlAngelus));
        assert!(matches!(loader.queue.front(), Some(Asset::Str(_))));
    }
}
