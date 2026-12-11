//! mG (modern pass, "Combat feel"): what a hit feels like, every piece optional (Settings › Gameplay › Combat feel,
//! nostalre_game::combat_feel):
//! - hit-stop: as a critical or a big skill hit of the player's lands, the sprites' animation clocks hold for a few
//!   frames (a flash too on a critical). Render only: the server's timing, walking and the damage queue go on.
//! - screen shake: big hits taken, a boss's big skills landing on the player, an MVP; added to the effects' own
//!   quakes, which the same setting scales (Off silences both).
//! - haptics: the controller's rumble (d21's patterns) scaled by the strength; in touch play the phone's taps
//!   (UIImpactFeedbackGenerator through the iOS host's hook) for hits taken, criticals, a level up, an MVP.
//! - the boss warning: a boss starting a long or dangerous cast gets a banner, a bigger red cast bar with the
//!   skill's name over it, and its area on the ground (the cast's own scope, or a square round the boss for the
//!   NPC_ wide skills that have none).
use crate::App;
use crate::input::pad::PadHaptic;
use models::enums::skill_enums::SkillEnum;
use crate::game_state::CastMark;
use nostalre_game::cast_scope::CastScope;
use nostalre_game::combat_feel::{boss_cast_warns, dangerous_boss_skill};
use nostalre_game::cursor::RenderEntry;
use nostalre_game::scheduled_hit::ScheduledHit;
use nostalre_renderer::{UiDrawCall, UiTextureRef};

/// A critical's hold and flash, seconds
const CRIT_STOP: f32 = 0.07;
const CRIT_FLASH: f32 = 0.09;
/// A big skill hit's hold
const BIG_STOP: f32 = 0.09;
/// A skill hit is big when it is one of the big skills (nostalre_game::combat_feel::big_player_skill), or does this
/// many times the player's usual (plain, not critical) blow, or this share of the target's HP
const BIG_FACTOR: f32 = 2.0;
const BIG_SHARE: f32 = 0.25;
/// A hit taken shakes the screen when it takes this share of the player's HP
const HURT_SHARE: f32 = 0.12;
/// le: a big skill's hold comes at most this often (a Storm Gust's ticks, a Double Strafe spam, many targets of one
/// Magnum Break: one hold, not a stutter)
const BIG_STOP_GAP: f32 = 0.6;
/// How long a boss warning's banner stays after the cast ends (it fades)
const WARN_FADE: f32 = 0.6;

/// The phone's haptic tap: (intensity 0-1, sharpness 0-1), set by the iOS host
static PHONE_HAPTICS: std::sync::OnceLock<fn(f32, f32)> = std::sync::OnceLock::new();

/// The host's phone haptics (iOS: UIImpactFeedbackGenerator), set once before `run`
pub fn set_phone_haptics(play: fn(f32, f32)) {
    let _ = PHONE_HAPTICS.set(play);
}

/// fy3 (rv4 M3): a refusal's second tick, due at this time
static SECOND_TICK: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// fy3 (rv4 M3): a refusal's second tick once due (each frame)
pub(crate) fn second_tick() {
    let Ok(mut due) = SECOND_TICK.lock() else { return };
    if due.is_some_and(|t| std::time::Instant::now() >= t) {
        *due = None;
        if let Some(play) = PHONE_HAPTICS.get() {
            play(0.45, 1.0);
        }
    }
}

/// fy3 (rv4 M3): an interface cue's tap on the phone (intensity, sharpness; a refusal is two): light on a tap or a
/// tab, firmer on a confirm or a deal; none for a sheet's own coming and going
pub(crate) fn ui_haptic_pattern(cue: nostalre_ui::cue::Cue) -> Option<(f32, f32)> {
    use nostalre_ui::cue::Cue;
    match cue {
        Cue::Tap | Cue::Tab => Some((0.3, 0.9)),
        Cue::Confirm | Cue::Coin => Some((0.55, 0.7)),
        Cue::Refuse => Some((0.45, 1.0)),
        Cue::QuestDone => Some((0.6, 0.5)),
        Cue::Open | Cue::Close | Cue::QuestNew => None,
    }
}

/// A boss's cast being warned of
#[derive(Debug, Clone)]
pub(crate) struct BossWarning {
    pub(crate) gid: u32,
    pub(crate) caster: String,
    pub(crate) skill: String,
    pub(crate) total: f32,
    pub(crate) elapsed: f32,
}

impl BossWarning {
    fn progress(&self) -> f32 {
        (self.elapsed / self.total.max(0.01)).clamp(0.0, 1.0)
    }
    fn alpha(&self) -> f32 {
        if self.elapsed <= self.total { 1.0 } else { (1.0 - (self.elapsed - self.total) / WARN_FADE).clamp(0.0, 1.0) }
    }
}

#[derive(Default)]
pub(crate) struct FeelState {
    /// The hit-stop's time left
    stop_left: f32,
    flash_left: f32,
    flash_total: f32,
    /// The combat shake: amplitude (world units), elapsed, duration
    shake: (f32, f32, f32),
    shake_frame: u32,
    /// The player's usual blow (a running mean of their plain hits, criticals left out)
    usual_hit: f32,
    /// le: seconds since the last big skill hold (starts long ago)
    since_big: Option<f32>,
    pub(crate) warnings: Vec<BossWarning>,
}

impl FeelState {
    /// Starts a hold of `secs` (and a flash of `flash`), the longer one kept
    pub(crate) fn stop(&mut self, secs: f32, flash: f32) {
        self.stop_left = self.stop_left.max(secs);
        if flash > 0.0 {
            self.flash_left = flash;
            self.flash_total = flash;
        }
    }

    pub(crate) fn shake(&mut self, amplitude: f32, secs: f32) {
        let (amp, el, dur) = self.shake;
        let remaining = if dur > 0.0 && el < dur { amp * (1.0 - el / dur) } else { 0.0 };
        if amplitude >= remaining {
            self.shake = (amplitude, 0.0, secs.max(0.01));
        }
    }

    /// One frame: the animation's delta (0 while held)
    pub(crate) fn frame(&mut self, delta: f32) -> f32 {
        self.flash_left = (self.flash_left - delta).max(0.0);
        self.shake.1 += delta;
        if let Some(t) = &mut self.since_big {
            *t += delta;
        }
        self.shake_frame = self.shake_frame.wrapping_add(1);
        for w in &mut self.warnings {
            w.elapsed += delta;
        }
        self.warnings.retain(|w| w.elapsed < w.total + WARN_FADE);
        if self.stop_left > 0.0 {
            self.stop_left -= delta;
            return 0.0;
        }
        delta
    }

    pub(crate) fn shake_offset(&self) -> [f32; 3] {
        let (amp, el, dur) = self.shake;
        if dur <= 0.0 || el >= dur {
            return [0.0; 3];
        }
        let a = amp * (1.0 - el / dur);
        let t = el * 38.0;
        [a * t.sin(), a * 0.4 * (t * 1.7).cos(), a * (t * 1.3 + 1.0).cos()]
    }

    /// Notes one of the player's blows; returns whether it is a big skill hit (`skill` the skill, None for a plain
    /// blow; a critical plain blow leaves the usual blow as it is: with high LUK every blow was one and Bash on a
    /// Poring then never reached 2.5 of it, mG-a)
    fn note_hit(&mut self, damage: i32, skill: Option<SkillEnum>, critical: bool, target_hp: Option<u32>) -> bool {
        let d = damage.max(0) as f32;
        let Some(skill) = skill else {
            if !critical {
                self.usual_hit = if self.usual_hit == 0.0 { d } else { self.usual_hit * 0.85 + d * 0.15 };
            }
            return false;
        };
        nostalre_game::combat_feel::big_player_skill(skill)
            || (self.usual_hit > 0.0 && d >= self.usual_hit * BIG_FACTOR)
            || target_hp.is_some_and(|hp| hp > 0 && d >= hp as f32 * BIG_SHARE)
    }

    /// Whether a big skill hit may hold now (not within BIG_STOP_GAP of the last); counts it when so
    fn big_stop_due(&mut self) -> bool {
        if self.since_big.is_some_and(|t| t < BIG_STOP_GAP) {
            return false;
        }
        self.since_big = Some(0.0);
        true
    }
}

/// `NPC_EARTHQUAKE` → "Earthquake": a name the skill table lacks, made readable
fn readable(name: &str) -> String {
    if !name.contains('_') || name.chars().any(|c| c.is_ascii_lowercase()) {
        return name.to_string();
    }
    let rest = name.split_once('_').map_or(name, |(_, r)| r);
    rest.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + &c.as_str().to_ascii_lowercase()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl App {
    /// The haptic `kind`: on the controller in controller mode (Vibration on), else the phone's tap for the ones
    /// that have one; scaled by the strength (Off: none)
    pub(crate) fn feel_haptic(&mut self, kind: PadHaptic) {
        let scale = self.config.combat_feel.haptic_scale();
        if scale <= 0.0 {
            return;
        }
        let pad_mode = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        if self.console_scheme() && pad_mode && self.gamepad.console.connected {
            if !self.config.ios_pad_haptics {
                return;
            }
            let played = crate::input::pad::play_haptic_scaled(kind, scale);
            if crate::script::trace() {
                tracing::info!("trace: pad haptic {kind:?} x{scale} ({})", if played { "played" } else { "no haptics on this controller" });
            }
            return;
        }
        let Some((i, s)) = kind.phone() else { return };
        if let Some(play) = PHONE_HAPTICS.get() {
            play((i * scale).min(1.0), s);
            if crate::script::trace() {
                tracing::info!("trace: phone haptic {kind:?} x{scale}");
            }
        }
    }

    /// fy3 (rv4 M3): an interface cue felt: on the phone in touch play only (a controller's menus are not rumbled),
    /// scaled by Gameplay › Haptics (Off: none)
    pub(crate) fn ui_haptic(&mut self, cue: nostalre_ui::cue::Cue) {
        let scale = self.config.combat_feel.haptic_scale();
        let pad_mode = self.ui_context.as_ref().is_some_and(|c| c.pad_labels);
        if scale <= 0.0 || pad_mode {
            return;
        }
        let Some((i, s)) = ui_haptic_pattern(cue) else { return };
        if let Some(play) = PHONE_HAPTICS.get() {
            play((i * scale).min(1.0), s);
            if cue == nostalre_ui::cue::Cue::Refuse
                && let Ok(mut due) = SECOND_TICK.lock()
            {
                *due = Some(std::time::Instant::now() + std::time::Duration::from_millis(90));
            }
        }
        if crate::script::trace() {
            tracing::info!("trace: ui haptic {cue:?} x{scale}");
        }
    }

    /// The Auto-loot setting and its filter onto the character (the host's map server hook)
    pub(crate) fn apply_autoloot(&self) {
        let on = self.config.auto_loot;
        let a = self.config.combat_feel.autoloot(on);
        let Some(h) = crate::query_hooks() else {
            self.autoloot_by_command(on, &a);
            return;
        };
        match h.autoloot_filter {
            Some(set) => set(a.rate, a.type_mask, &a.ids),
            None => (h.autoloot)(on),
        }
        tracing::info!("loot: auto-loot {} (rate {}, types {:#x}, list {:?})", if on { "on" } else { "off" }, a.rate, a.type_mask, a.ids);
    }

    /// sr: no host hook (a remote server): rAthena's own `@autoloot` / `@alootid`. Stock conf/groups.yml gives them
    /// to "Super Player" (group 1) and up, not to a new account's group 0, whose unknown command a stock server sends
    /// to public chat: so only for a character the handshake says is a GM (docs/modern/sr.md: the design's
    /// "group 0 may" was wrong). Otherwise nothing is sent; the setting does nothing there
    fn autoloot_by_command(&self, on: bool, a: &nostalre_game::combat_feel::AutoLoot) {
        if !self.server_caps.gm() {
            tracing::info!("loot: auto-loot {} not sent: no host hook, and no GM's commands here ({})", if on { "on" } else { "off" }, self.server_caps.summary());
            return;
        }
        let Some(name) = self.game.session.selected_character.as_ref().map(|c| c.name.clone()) else { return };
        let mut lines = Vec::new();
        if !a.ids.is_empty() {
            lines.push("@autoloot 0".to_string());
            lines.push("@alootid reset".to_string());
            lines.extend(a.ids.iter().map(|id| format!("@alootid +{id}")));
        } else {
            lines.push(format!("@autoloot {}", if a.rate > 0 || a.type_mask != 0 { 100 } else { 0 }));
        }
        for l in lines {
            tracing::info!("loot: auto-loot by command: {l}");
            self.channel.send_packet(nostalre_network::build_chat_packet(&format!("{name} : {l}"), self.active_packetver));
        }
    }

    /// `/aloot [item]`: the item on or off auto-loot's list; alone, the list
    pub(crate) fn aloot_command(&mut self, arg: &str) {
        let db = nostalre_game::item_db::ItemDb::get();
        let name_of = |id: u32| db.and_then(|d| d.item(id)).map_or_else(|| format!("#{id}"), |e| e.name.clone());
        let lines: Vec<String> = if arg.trim().is_empty() {
            let list = &self.config.combat_feel.loot_list;
            let names: Vec<String> = list.iter().map(|&id| name_of(id)).collect();
            vec![if names.is_empty() {
                "Auto-loot list: empty. /aloot <item> adds one.".to_string()
            } else {
                format!("Auto-loot list ({}/{}): {}", names.len(), nostalre_game::combat_feel::LOOT_LIST_MAX, names.join(", "))
            }]
        } else {
            let id = arg.trim().parse::<u32>().ok().or_else(|| db.and_then(|d| d.find_name(arg)).map(|e| e.id));
            match id {
                None => vec![format!("No item called \"{}\".", arg.trim())],
                Some(id) => {
                    let name = name_of(id);
                    let feel = &mut self.config.combat_feel;
                    let mut out = Vec::new();
                    if feel.list_remove(id) {
                        out.push(format!("{name} taken off the auto-loot list."));
                    } else if feel.list_add(id) {
                        out.push(format!("{name} added to the auto-loot list."));
                        if feel.loot_filter != 2 {
                            out.push("It is used when Settings > Gameplay > Auto-loot takes is \"My list\".".into());
                        }
                    } else {
                        out.push(format!("The list is full ({} items): /aloot an item on it to take it off.", nostalre_game::combat_feel::LOOT_LIST_MAX));
                    }
                    self.config.save("config.json");
                    self.apply_autoloot();
                    out
                }
            }
        };
        for l in lines {
            tracing::info!("loot: {l}");
            self.windows.chat_window.add_system(l);
        }
    }

    /// A blow drawn landing on `target` (process_scheduled_hits): the hold, the flash, the shake, the haptics
    pub(crate) fn feel_hit_landed(&mut self, target: u32, hit: &ScheduledHit) {
        let me = self.game.world.entities.player_id();
        if me.is_none() || hit.damage <= 0 {
            return;
        }
        let feel = self.config.combat_feel.clone();
        if me == Some(hit.attacker_gid) && target != hit.attacker_gid {
            let hp = self.game.world.entities.get(target).and_then(|e| e.max_hp);
            let big = self.feel.note_hit(hit.damage, hit.skill, hit.is_critical, hp) && hit.is_last_hit;
            if crate::script::trace() {
                tracing::info!("trace: feel own blow {} skill {:?} crit {} last {} big {}", hit.damage, hit.skill, hit.is_critical, hit.is_last_hit, big);
            }
            if hit.is_critical && feel.hit_stop {
                self.feel.stop(CRIT_STOP, CRIT_FLASH);
                tracing::info!("feel: hit-stop (critical, {})", hit.damage);
            } else if big && self.feel.big_stop_due() {
                if feel.hit_stop {
                    self.feel.stop(BIG_STOP, 0.0);
                    tracing::info!("feel: hit-stop (big skill hit {:?}, {})", hit.skill, hit.damage);
                }
                self.feel_shake(0.6, 0.18);
            }
        } else if me == Some(target) {
            let max = self.game.character.max_hp.max(1) as f32;
            let boss = self.game.world.entities.get(hit.attacker_gid).is_some_and(|e| e.is_boss || nostalre_game::combat_feel::is_boss_mob(e.job));
            if hit.damage as f32 >= max * HURT_SHARE || (boss && hit.skill.is_some()) {
                self.feel_shake(if boss { 1.4 } else { 1.0 }, 0.35);
                self.feel_haptic(PadHaptic::BigHit);
                tracing::info!("feel: big hit taken ({} of {max}{})", hit.damage, if boss { ", boss" } else { "" });
            }
        }
    }

    /// A shake of `amplitude` (world units, before the setting's scale) for `secs`
    pub(crate) fn feel_shake(&mut self, amplitude: f32, secs: f32) {
        let scale = self.config.combat_feel.shake_scale();
        if scale > 0.0 {
            self.feel.shake(amplitude * scale, secs);
        }
    }

    /// The camera's shake this frame: the effects' quakes and the combat's, scaled by the setting
    pub(crate) fn feel_camera_shake(&self, effects: [f32; 3]) -> [f32; 3] {
        let scale = self.config.combat_feel.shake_scale();
        let own = self.feel.shake_offset();
        [effects[0] * scale + own[0], effects[1] * scale + own[1], effects[2] * scale + own[2]]
    }

    /// The MVP went to the player: a rumble or tap and a shake
    pub(crate) fn feel_mvp(&mut self, gid: u32) {
        if self.game.world.entities.player_id() == Some(gid) {
            self.feel_haptic(PadHaptic::MvpKill);
            self.feel_shake(1.2, 0.6);
            tracing::info!("feel: MVP");
        }
    }

    /// A cast began (ZC_USESKILL_ACK): a boss's long or dangerous one is warned of
    pub(crate) fn feel_cast_began(&mut self, gid: u32, target: u32, skill: SkillEnum, x: i16, y: i16, cast_ms: u32) {
        if !self.config.combat_feel.boss_warning {
            return;
        }
        let Some(caster) = self.game.world.entities.get(gid) else { return };
        if crate::script::trace() && caster.entity_type == nostalre_game::entity::EntityType::Monster {
            tracing::info!("trace: monster cast {skill:?} by {gid} (job {}, boss {} / db {}), {cast_ms} ms", caster.job, caster.is_boss, nostalre_game::combat_feel::is_boss_mob(caster.job));
        }
        let boss = caster.is_boss || nostalre_game::combat_feel::is_boss_mob(caster.job);
        // d56b: NOSTALRE_FEEL_TEST_WARN=1 (env.txt, sim evidence only): every boss cast warns, for at least 3 s (a
        // boss's dangerous casts are rare)
        let test_warn = std::env::var("NOSTALRE_FEEL_TEST_WARN").is_ok_and(|v| v == "1");
        if !boss || !(boss_cast_warns(skill, cast_ms) || test_warn) {
            return;
        }
        let cast_ms = if test_warn { cast_ms.max(3000) } else { cast_ms };
        let name = caster.name.clone().unwrap_or_else(|| "Boss".into());
        let cell = caster.movement.cell_position();
        let table = self.game.data_table.skill_name.as_ref();
        let skill_name = readable(nostalre_game::data_table::skill_name_table::format_skill_display_name(skill, table));
        tracing::info!("feel: boss warning: {name} casts {skill_name} ({skill:?}, {cast_ms} ms)");
        self.feel.warnings.retain(|w| w.gid != gid);
        self.feel.warnings.push(BossWarning { gid, caster: name, skill: skill_name, total: cast_ms as f32 / 1000.0, elapsed: 0.0 });
        self.feel_haptic(PadHaptic::Warning);
        // the area: a wide skill round the boss has no ground cell of its own in the packet
        let own_area = target == 0 && x >= 0 && y >= 0 && (x != 0 || y != 0);
        if let Some(radius) = dangerous_boss_skill(skill).filter(|&r| r > 0)
            && !own_area
        {
            let scope = CastScope::sized(cell.0, cell.1, radius * 2 + 1, true, cast_ms as f32 / 1000.0);
            self.game.world.cast_marks.insert(gid, CastMark::Scope(scope));
        }
    }

    /// A cast stopped (cancelled, the caster gone)
    pub(crate) fn feel_cast_ended(&mut self, gid: u32) {
        for w in &mut self.feel.warnings {
            if w.gid == gid && w.elapsed < w.total {
                w.total = w.elapsed;
            }
        }
    }

    /// A boss's cast landed (its skill's damage): the shake when it reaches the player
    pub(crate) fn feel_boss_skill_landed(&mut self, src: u32, target: u32) {
        let me = self.game.world.entities.player_id();
        if me == Some(target) && self.game.world.entities.get(src).is_some_and(|e| e.is_boss || nostalre_game::combat_feel::is_boss_mob(e.job)) {
            self.feel_shake(1.6, 0.45);
        }
    }

    /// d56b: the newest warned cast, for the HUD's banner (hud::boss)
    pub(crate) fn boss_banner(&self) -> Option<nostalre_ui_component::hud::boss::BossBanner> {
        let w = self.feel.warnings.last()?;
        Some(nostalre_ui_component::hud::boss::BossBanner {
            caster: w.caster.clone(),
            skill: w.skill.clone(),
            progress: w.progress(),
            alpha: w.alpha(),
            elapsed: w.elapsed,
        })
    }

    /// Over the world: the critical's flash and the warned bosses' bars (the banner is the HUD's)
    pub(crate) fn feel_overlay(&self, render_list: &[RenderEntry], calls: &mut Vec<UiDrawCall>) {
        let Some(renderer) = &self.renderer else { return };
        let sw = renderer.device.surface_config.width as f32 / renderer.dpi_scale;
        let sh = renderer.device.surface_config.height as f32 / renderer.dpi_scale;
        let quad = |calls: &mut Vec<UiDrawCall>, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]| {
            let (v, i) = nostalre_ui::draw::quad_vertices(x, y, w, h, c);
            calls.push(UiDrawCall { vertices: v.into(), indices: i.into(), texture: UiTextureRef::White });
        };
        if self.feel.flash_left > 0.0 && self.feel.flash_total > 0.0 {
            let a = 0.32 * self.feel.flash_left / self.feel.flash_total;
            quad(calls, 0.0, 0.0, sw, sh, [1.0, 0.97, 0.88, a]);
        }
        let font = &renderer.font_atlas;
        let red = [1.0, 0.28, 0.22, 1.0];
        let outline = nostalre_ui::draw::TextOutline::ring([0.0, 0.0, 0.0, 1.0]);
        for w in &self.feel.warnings {
            let alpha = w.alpha();
            let Some(entry) = render_list.iter().find(|e| e.id == w.gid) else { continue };
            // a wide bar over the boss's head (over kRO's own little one), the skill's name over it
            let bw = 120.0;
            let bh = 9.0;
            let x = entry.screen_anchor[0] - bw / 2.0;
            let y = entry.screen_anchor[1] - entry.head_offset - 34.0;
            quad(calls, x - 1.5, y - 1.5, bw + 3.0, bh + 3.0, [0.0, 0.0, 0.0, 0.85 * alpha]);
            quad(calls, x, y, bw, bh, [0.25, 0.04, 0.04, 0.9 * alpha]);
            quad(calls, x, y, bw * w.progress(), bh, [red[0], red[1], red[2], alpha]);
            let tw = font.measure_text(&w.skill);
            nostalre_ui::draw::push_outlined_text(&w.skill, entry.screen_anchor[0] - tw / 2.0, y - font.line_height - 1.0, [1.0, 0.85, 0.3, alpha], &outline, font, calls);
        }
        // d56b: the banner is the HUD's (`boss_banner`), drawn over the windows and controls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_freezes_the_animation_then_lets_go() {
        let mut f = FeelState::default();
        f.stop(0.05, 0.0);
        assert_eq!(f.frame(0.016), 0.0);
        assert_eq!(f.frame(0.016), 0.0);
        assert_eq!(f.frame(0.016), 0.0);
        assert_eq!(f.frame(0.016), 0.0);
        assert_eq!(f.frame(0.016), 0.016);
    }

    #[test]
    fn a_shake_settles() {
        let mut f = FeelState::default();
        assert_eq!(f.shake_offset(), [0.0; 3]);
        f.shake(1.0, 0.2);
        f.frame(0.05);
        assert_ne!(f.shake_offset(), [0.0; 3]);
        f.frame(0.2);
        assert_eq!(f.shake_offset(), [0.0; 3]);
    }

    #[test]
    fn a_skill_hit_is_big_against_the_usual_blow() {
        let mut f = FeelState::default();
        let other = Some(SkillEnum::MgFirewall);
        for _ in 0..10 {
            assert!(!f.note_hit(100, None, false, None));
        }
        assert!(!f.note_hit(180, other, false, None));
        assert!(f.note_hit(400, other, false, None));
        assert!(f.note_hit(30, other, false, Some(100)));
    }

    /// le: Bash on a Poring (HP unknown) after critical blows (LUK 99, mG-a): big, by being Bash; plain blows and
    /// criticals never count as big skill hits, and the crits leave the usual blow alone
    #[test]
    fn bash_is_big_even_after_crits_and_plain_blows_never_are() {
        let mut f = FeelState::default();
        for _ in 0..10 {
            assert!(!f.note_hit(466, None, true, None));
            assert!(!f.note_hit(60, None, false, None));
        }
        assert!(f.usual_hit < 61.0, "crits kept out of the usual blow: {}", f.usual_hit);
        assert!(f.note_hit(300, Some(SkillEnum::SmBash), false, None));
        assert!(f.note_hit(1, Some(SkillEnum::SmMagnum), false, None));
        assert!(f.note_hit(500, Some(SkillEnum::KnBowlingbash), false, None));
        assert!(f.note_hit(90, Some(SkillEnum::MgColdbolt), false, None));
        // a small skill of no list, near the usual blow: no
        assert!(!f.note_hit(70, Some(SkillEnum::MgNapalmbeat), false, None));
    }

    /// le: one hold per BIG_STOP_GAP, so a Storm Gust's ticks or one Magnum Break over many targets don't stutter
    #[test]
    fn big_holds_are_spaced() {
        let mut f = FeelState::default();
        assert!(f.big_stop_due());
        assert!(!f.big_stop_due(), "a second target of the same blow");
        f.frame(0.3);
        assert!(!f.big_stop_due());
        f.frame(0.35);
        assert!(f.big_stop_due());
    }

    #[test]
    fn npc_skill_names_read() {
        assert_eq!(readable("NPC_EARTHQUAKE"), "Earthquake");
        assert_eq!(readable("NPC_DARK_BREATH"), "Dark Breath");
        assert_eq!(readable("Storm Gust"), "Storm Gust");
    }

    #[test]
    fn a_warning_fades_after_its_cast() {
        let mut f = FeelState::default();
        f.warnings.push(BossWarning { gid: 1, caster: "B".into(), skill: "S".into(), total: 1.0, elapsed: 0.0 });
        f.frame(1.2);
        assert_eq!(f.warnings.len(), 1);
        assert!(f.warnings[0].alpha() < 1.0);
        f.frame(0.5);
        assert!(f.warnings.is_empty());
    }
}
