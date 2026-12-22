use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

const BASE_FONT_PX_HEIGHT: f32 = 15.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowStateEntry {
    pub position: [f32; 2],
    pub open: bool,
    pub collapsed: bool,
}

impl Default for WindowStateEntry {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0],
            open: false,
            collapsed: false,
        }
    }
}

pub use nostalre_game::cursor::MouseSnapPrefs;
pub use nostalre_game::display::{DisplayOptions, HudLayout};
pub use nostalre_game::keybinding::{EmotionKeys, KeyBindings};
pub use nostalre_profiling::debug::PacketTrace;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugConfig {
    pub trace_packet: PacketTrace,
    pub trace_effects: bool,
    pub trace_input: bool,
    pub trace_texture_load: bool,
    /// Logs the sprite magnification measured on map entry, along with the
    /// upscale factor derived from it.
    pub trace_sprite_scale: bool,
}

/// Behaviour the original game has no counterpart for, off unless opted into.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomConfig {
    /// Green aura under boss monsters at level 99 or above.
    pub boss_aura: bool,
    /// Base level a player's aura is drawn from. The original game hard-codes
    /// 99; raise it on a server whose reported levels go past that.
    pub aura_level: i16,
    /// Multiplies both fog distances. The original game's are tuned for its own
    /// window and camera range; raise this to push fog back on a screen that
    /// shows more of the map, lower it to pull fog in. 1.0 is the original.
    pub fog_scale: f32,
    /// Deprecated alias of `accessibility.bold_name_plates`, folded into it at
    /// load time and never written back.
    #[serde(skip_serializing)]
    pub accessibility: bool,
    /// Replay walks against the server clock the way the original game does:
    /// read 72 ms behind the estimate and corrected in 144 ms steps, so the
    /// walk cycle stalls and jumps under lag. Off keeps the smooth local walk.
    pub latency_coupled_walk: bool,
    pub filtering: CustomFilteringConfig,
    pub sound: CustomSoundConfig,
    pub window: CustomWindowConfig,
    pub skill: CustomSkillConfig,
}

impl Default for CustomConfig {
    fn default() -> Self {
        Self {
            boss_aura: false,
            aura_level: nostalre_game::level_aura::LEVEL_AURA_THRESHOLD,
            fog_scale: 1.0,
            accessibility: false,
            latency_coupled_walk: false,
            filtering: CustomFilteringConfig::default(),
            sound: CustomSoundConfig::default(),
            window: CustomWindowConfig::default(),
            skill: CustomSkillConfig::default(),
        }
    }
}

/// Texture filtering per family. The original game filters all three, so `false`
/// is the deviation here.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomFilteringConfig {
    /// Filter ground and model textures, over a mip chain. Off point-samples them.
    pub world: bool,
    /// Filter effect textures, both the STR ones and the primitive ones.
    pub effects: bool,
    /// Filter entity sprites. Off point-samples them, which keeps every texel
    /// hard and drops the dark rim filtering leaves on a silhouette.
    pub sprites: bool,
    /// Upload entity sprites enlarged, so filtering only softens a fraction of a
    /// source texel. The factor is derived from the camera on map entry and
    /// capped at 4; memory grows with its square. Ignored while `sprites` is off.
    pub sprite_upscale: bool,
}

impl Default for CustomFilteringConfig {
    fn default() -> Self {
        Self {
            world: true,
            effects: true,
            sprites: true,
            sprite_upscale: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSkillConfig {
    pub al_teleport: CustomAlTeleportConfig,
    /// Auras drawn around the bearer's weapon while a status lasts, one per status. kRO draws none; empty by
    /// default.
    pub weapon_aura: Rules<WeaponAuraRule>,
    /// Effects around the body while a status lasts or a counter is up (`docs/configuration.md`, "Body effects");
    /// the counters kRO draws keep its look where no rule fits. Empty by default.
    pub body_effect: Rules<crate::body_effect::BodyEffectRule>,
}

/// A list of rules read one by one: a rule that does not parse is left out with a warning, not the whole config
/// (whose next save would write the defaults over the user's file), and every rule is saved back as written
#[derive(Debug, Clone)]
pub struct Rules<T> {
    written: Vec<serde_json::Value>,
    parsed: Vec<T>,
}

impl<T> Default for Rules<T> {
    fn default() -> Self {
        Self {
            written: Vec::new(),
            parsed: Vec::new(),
        }
    }
}

impl<T> std::ops::Deref for Rules<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.parsed
    }
}

impl<T> Serialize for Rules<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.written.serialize(serializer)
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Rules<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let written = Vec::<serde_json::Value>::deserialize(deserializer)?;
        let parsed = written
            .iter()
            .filter_map(|rule| {
                serde_json::from_value(rule.clone())
                    .inspect_err(|e| tracing::warn!("config: rule left out ({e}): {rule}"))
                    .ok()
            })
            .collect();
        Ok(Self { written, parsed })
    }
}

impl CustomSkillConfig {
    /// The aura a status puts on its bearer's weapon, if any
    pub fn weapon_aura_for(&self, status: &str) -> Option<&WeaponAuraRule> {
        let key = status_key(status);
        self.weapon_aura
            .iter()
            .find(|rule| status_key(&rule.status) == key)
    }
}

/// One weapon aura: `{ "status": "EFST_AURABLADE", "style": "pulse", "inner": "#EAF4FF", "outer": "#3C78FF" }`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeaponAuraRule {
    /// The status, by name: `EFST_AURABLADE`, `AURABLADE` or `Aurablade` alike
    pub status: String,
    pub style: WeaponAuraStyleName,
    /// The hottest or brightest part, at the weapon
    pub inner: HexColor,
    /// Where it fades out, away from the weapon
    pub outer: HexColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeaponAuraStyleName {
    /// Flames rising off the weapon
    Flame,
    /// A glow hugging the weapon, breathing a faint ring outward
    Pulse,
}

/// A status name without its `EFST_` prefix, its underscores or its case
pub fn status_key(name: &str) -> String {
    let upper = name.trim().to_ascii_uppercase();
    upper
        .strip_prefix("EFST_")
        .unwrap_or(&upper)
        .replace('_', "")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomAlTeleportConfig {
    /// Give the skill a level picker in the skill tree. The original game casts
    /// it at the learned level, with no way to pick a lower one.
    pub separate_lvl: bool,
    /// Answer the server's one-entry warp list without showing it, so a level 1
    /// cast warps straight away.
    pub skip_lvl1_menu: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomWindowConfig {
    /// Windows Escape must leave alone, by the names in
    /// `ui::escape::ESC_WINDOW_NAMES` (case- and space-insensitive). Escape then
    /// moves on to the next window behind them.
    pub exclude_close_via_esc: Vec<String>,
    /// Wrap a long item name inside the item information window, pushing the
    /// description down. The original game keeps it on one line and lets it run
    /// past the right edge.
    pub wrap_item_info_title: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSoundConfig {
    /// Percentage of ACT frame sounds (monster grunts, footsteps) that play.
    pub act_percent: u32,
    /// Pan world sounds across the stereo field. Off keeps distance attenuation
    /// but centres everything.
    pub stereo: bool,
    /// Keep the mixer running while the window is not focused. The original
    /// game always pauses.
    pub play_when_unfocused: bool,
}

impl Default for CustomSoundConfig {
    fn default() -> Self {
        Self {
            act_percent: 100,
            stereo: true,
            play_when_unfocused: false,
        }
    }
}

/// RGBA colour written in config as `"#RRGGBB"` or `"#RRGGBBAA"`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexColor([f32; 4]);

impl HexColor {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            1.0,
        ])
    }

    pub fn rgba(&self) -> [f32; 4] {
        self.0
    }

    pub fn rgb8(&self) -> [u8; 3] {
        let [r, g, b, _] = self.0.map(|c| (c * 255.0).round() as u8);
        [r, g, b]
    }
}

impl std::str::FromStr for HexColor {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if !hex.is_ascii() || (hex.len() != 6 && hex.len() != 8) {
            return Err(format!("expected #RRGGBB or #RRGGBBAA, got {s:?}"));
        }
        let byte = |i: usize| {
            u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("invalid hex color {s:?}"))
        };
        let alpha = if hex.len() == 8 { byte(6)? } else { 255 };
        Ok(Self([
            byte(0)? as f32 / 255.0,
            byte(2)? as f32 / 255.0,
            byte(4)? as f32 / 255.0,
            alpha as f32 / 255.0,
        ]))
    }
}

impl std::fmt::Display for HexColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b, a] = self.0.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        if a == 255 {
            write!(f, "#{r:02X}{g:02X}{b:02X}")
        } else {
            write!(f, "#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }
}

impl Serialize for HexColor {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for HexColor {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

const BAR_BACKGROUND_COLOR: HexColor = HexColor::rgb(0x42, 0x42, 0x42);
const BAR_BORDER_COLOR: HexColor = HexColor::rgb(0x10, 0x18, 0x9C);

/// Geometry and frame colours of one overhead bar. The fill colour is not here:
/// HP takes it from the ratio and the entity type, SP and cast are fixed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BarStyle {
    pub width: f32,
    pub height: f32,
    pub background_color: HexColor,
    pub border_color: HexColor,
    pub fill_color: HexColor,
    /// Fill below a quarter of the bar. The SP and cast defaults repeat
    /// `fill_color`, so only the HP bars change colour as they drain.
    pub fill_color_low: HexColor,
}

impl Default for BarStyle {
    fn default() -> Self {
        Self {
            width: 60.0,
            height: 5.0,
            background_color: BAR_BACKGROUND_COLOR,
            border_color: BAR_BORDER_COLOR,
            fill_color: HexColor::rgb(0x10, 0xEF, 0x21),
            fill_color_low: HexColor::rgb(0xFF, 0x00, 0x00),
        }
    }
}

impl BarStyle {
    fn monster_hp() -> Self {
        Self {
            fill_color: HexColor::rgb(0xFF, 0x00, 0xE7),
            fill_color_low: HexColor::rgb(0xFF, 0xFF, 0x00),
            ..Self::default()
        }
    }

    fn sp() -> Self {
        let fill = HexColor::rgb(0x18, 0x63, 0xDE);
        Self {
            fill_color: fill,
            fill_color_low: fill,
            ..Self::default()
        }
    }

    /// AP, under SP, for 4th jobs only
    fn ap() -> Self {
        let fill = HexColor::rgb(0xFF, 0xC6, 0x63);
        Self {
            fill_color: fill,
            fill_color_low: fill,
            ..Self::default()
        }
    }

    fn cast() -> Self {
        let fill = HexColor::rgb(0x00, 0xCC, 0x00);
        Self {
            height: 7.0,
            fill_color: fill,
            fill_color_low: fill,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessibilityConfig {
    /// Draw name plates, floor-item labels and the pending-skill level in a bold
    /// weight with a heavier outline. The original game has one weight only.
    pub bold_name_plates: bool,
    pub hp_bar: BarStyle,
    pub monster_hp_bar: BarStyle,
    pub sp_bar: BarStyle,
    pub ap_bar: BarStyle,
    pub cast_bar: BarStyle,
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            bold_name_plates: false,
            hp_bar: BarStyle::default(),
            monster_hp_bar: BarStyle::monster_hp(),
            sp_bar: BarStyle::sp(),
            ap_bar: BarStyle::ap(),
            cast_bar: BarStyle::cast(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginServer {
    pub name: String,
    pub host: String,
    pub port: u16,
    /// rAthena's web server on the same host (guild emblems); none answering is fine, emblems then come only
    /// from the map server
    #[serde(default = "default_web_port")]
    pub web_port: u16,
}

fn default_web_port() -> u16 {
    8888
}

impl Default for LoginServer {
    fn default() -> Self {
        Self {
            name: "Local".to_string(),
            host: "127.0.0.1".to_string(),
            port: 6900,
            web_port: default_web_port(),
        }
    }
}

/// rs: a server the player connected to from character select's Play online (Connect screen): another person's
/// rAthena or a PlayRO home server (docs/HOME-SERVER.md). The account name is remembered, never the password.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteServer {
    /// What the list shows (the address when the player gave no name)
    pub name: String,
    pub host: String,
    pub port: u16,
    pub account: String,
}

impl RemoteServer {
    /// "host:port" (an IPv6 literal in brackets)
    pub fn address(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// "host", "host:port", "[v6]:port" (rAthena's login port 6900 when none is given); None for an empty or bad
    /// address
    pub fn parse_address(text: &str) -> Option<(String, u16)> {
        let text = text.trim();
        if text.is_empty() || text.chars().any(char::is_whitespace) {
            return None;
        }
        let (host, port) = if let Some(rest) = text.strip_prefix('[') {
            let (host, after) = rest.split_once(']')?;
            match after.strip_prefix(':') {
                Some(p) => (host.to_string(), p.parse().ok()?),
                None if after.is_empty() => (host.to_string(), 6900),
                None => return None,
            }
        } else {
            match text.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse().ok()?),
                // a bare IPv6 address
                Some(_) => (text.to_string(), 6900),
                None => (text.to_string(), 6900),
            }
        };
        (!host.is_empty() && port != 0).then_some((host, port))
    }

    /// The same server (address), whatever its name or account
    pub fn same_place(&self, other: &RemoteServer) -> bool {
        self.host.eq_ignore_ascii_case(&other.host) && self.port == other.port
    }
}

/// See [`Config::solo`]. `char_id` is used once: back at character select the player chooses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoloLaunch {
    pub username: String,
    pub password: String,
    pub char_id: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Set by Ragnarok Solo's hub: log in and enter this character directly, skipping the login and
    /// character select screens.
    pub solo: Option<SoloLaunch>,
    /// Selectable connection (login) servers. The first is used by default; when
    /// more than one is present the client shows a selection screen before login.
    pub login_servers: Vec<LoginServer>,
    /// When true, the last login ID is stored in `saved_username` and pre-filled
    /// on the login screen (never the password).
    pub keep_login_id: bool,
    pub saved_username: String,
    pub screen_width: u32,
    pub screen_height: u32,
    pub bgm_volume: f32,
    pub sfx_volume: f32,
    pub bgm_enabled: bool,
    pub sfx_enabled: bool,
    pub bgm_path: String,
    pub emblem_path: String,
    /// Screenshot escape hatch: drops the pitch band, the indoor rotation clamp
    /// and the zoom clamp. Off keeps the original game's bands.
    pub free_camera: bool,
    pub dpi_scale: f32,
    pub grf_paths: Vec<String>,
    /// Optional directory of files extracted from a GRF. Its contents mirror the
    /// inside of the archive's `data/` folder (e.g. `sprite/…`, `texture/…`) and
    /// take priority over every entry in `grf_paths`.
    pub data_dir: Option<String>,
    /// The pinned client's folder (its `System`, `SystemEN`): the tables kRO keeps outside its archive
    pub install_dir: Option<String>,
    pub debug_network_delay_ms: u32,
    pub debug: DebugConfig,
    pub window_state: HashMap<u32, WindowStateEntry>,
    pub hotkey_visible_rows: u8,
    pub battle_mode: bool,
    pub fog: bool,
    pub fullscreen: bool,
    /// The `/effect` flag: when false, one-shot skill/attack/item effects are
    /// dropped (keyed persistent visuals like auras stay).
    pub show_skill_effects: bool,
    /// The Damage Indicator tab's damage skin (its `DSList` id) and direction, as kRO keeps them in
    /// `SaveData\OptionInfo.lua` (`DamageSkin`, `DamageDir`; 0xd78970)
    #[serde(default)]
    pub damage_skin: u32,
    #[serde(default)]
    pub damage_dir: u8,
    pub refuse_trade: bool,
    pub refuse_party_invite: bool,
    /// NPC shop "Toggle Item Amount." checkbox: when set, dragging a stack in or
    /// out of the sell basket moves all of it instead of asking for a count.
    pub no_item_amount_question: bool,
    pub display: DisplayOptions,
    pub hud_layout: HudLayout,
    /// iOS HUD: its left rail was left open (d12; closed by default)
    #[serde(default)]
    pub ios_hud_rail_open: bool,
    /// iOS HUD: its map was left collapsed to its compass medallion (d13; shown by default)
    #[serde(default)]
    pub ios_hud_map_collapsed: bool,
    /// d19: controller mode's map see-through (L3 cycles full, see-through, collapsed)
    #[serde(default)]
    pub ios_hud_map_clear: bool,
    /// tw: the touch HUD's one-time hint by Chat ("Hold for quick menu") was shown (or the wheel was opened by touch)
    #[serde(default)]
    pub touch_wheel_hint_seen: bool,
    /// d20: the controller HUD's "Bottom bar" layout (vitals at the bottom, the status card folded away)
    #[serde(default)]
    pub ios_pad_bar: bool,
    /// d20: the minimap's zoom step (L3 held + D-pad up / down), kept across maps and launches
    #[serde(default)]
    pub ios_minimap_zoom: usize,
    /// cl (d57m): the characters whose hotbar had the controller's D-pad migration (LT + D-pad fires set 2's slots
    /// 5-8, not set 1's: set 1's were copied into sets 2 and 3's empty D-pad slots, once)
    #[serde(default)]
    pub pad_dpad_migrated: Vec<u32>,
    /// d21: the controller's rumble (Settings → Controller → Vibration), on by default
    #[serde(default = "default_true")]
    pub ios_pad_haptics: bool,
    /// d27c: the monster's HP numbers on the controller's plate over the target (off by default; the top frame always
    /// shows them)
    #[serde(default)]
    pub ios_pad_hp_numbers: bool,
    /// d28: drops straight to the bag (on by default, as before d28); off: on the ground, lit by rarity
    #[serde(default = "default_true")]
    pub auto_loot: bool,
    /// mG: Settings › Gameplay › Combat feel (hit-stop, shake, haptics, loot beam, auto-loot's filter, boss warnings)
    #[serde(default)]
    pub combat_feel: nostalre_game::combat_feel::CombatFeel,
    /// au: Settings › Gameplay › Auto-potion (off by default). A new key: an older build keeps it as it is
    #[serde(default)]
    pub auto_potion: nostalre_game::auto_potion::AutoPotionSettings,
    /// d28: Items' bag order (0 as picked up, 1 by kind, 2 by name, 3 by weight)
    #[serde(default)]
    pub bag_sort: u8,
    /// d30: the quest tracker: 0 always shown, 1 auto-hide, 2 off
    #[serde(default)]
    pub quest_tracker: u8,
    /// wz: the touch tracker is a fly-out (playtest: "keep that as a fly out instead of constantly keeping it on the
    /// screen"): Auto-hide (1) is the default, and a config from before (Always, 0) moves to it once
    #[serde(default)]
    pub quest_tracker_flyout: bool,
    /// rs: the servers Play online connected to, the last used first (at most `REMOTE_SERVERS_KEPT`); no passwords
    #[serde(default)]
    pub remote_servers: Vec<RemoteServer>,
    /// rs: the game was left while on a remote server: the next launch opens the Connect screen and the iOS host starts
    /// no in-app servers (they start when the player picks Single player)
    #[serde(default)]
    pub remote_resume: bool,
    /// d32: the stick's walk: false 8-way (the default), true the true angle (d30)
    #[serde(default)]
    pub stick_free_angle: bool,
    /// d34: the camera eases to the nearest 45° after a turn (d33b's detent), off by default
    #[serde(default)]
    pub camera_settle: bool,
    /// mJ: Settings › Comfort (text size, palettes, button map, hold/toggle, chill attack)
    #[serde(default)]
    pub comfort: nostalre_game::comfort::ComfortSettings,
    /// d38c: the top target panel without its frosted backdrop (Settings › Display › Target panel: Clear)
    #[serde(default)]
    pub target_panel_clear: bool,
    /// d35: controller mode's quest tracker: 0 Peek (hidden, L3 held shows it), 1 Always, 2 Auto-hide, 3 Off
    #[serde(default)]
    pub quest_tracker_pad: u8,
    /// d36: the move lab's mode: 0 classic (d35's steer), 1 A, 2 A+B, 3 A+B+C. d38: everyone's Movement setting
    /// (Modern = 3, the default; Classic = 0); 1-2 only from the lab app
    #[serde(default = "default_lab_mode")]
    pub move_lab_mode: u8,
    /// d28: the item ids marked junk (Items; a shop's Sell junk sells them)
    #[serde(default)]
    pub junk_items: Vec<u32>,
    /// mH-1: Items' kind, the storage's kind and order (ui-component bag_view), the item ids marked favourite
    #[serde(default)]
    pub bag_filter: u8,
    #[serde(default)]
    pub storage_filter: u8,
    #[serde(default)]
    pub storage_sort: u8,
    #[serde(default)]
    pub favourite_items: Vec<u32>,
    /// sv: the storage's stash rules and item marks (always / never / restock), per character id. A new key: an
    /// older build leaves it alone
    /// sv: the glass storage as an icon grid (true) or a list (false); absent: grid on a wide screen, list upright.
    /// A new key
    #[serde(default)]
    pub storage_grid: Option<bool>,
    /// jx: the Journal's Spoilers switch: monsters not met, items and cards not found shown whole (off: "???"). A new
    /// key: an older build leaves it alone
    #[serde(default)]
    pub journal_spoilers: bool,
    /// ig: Items as an icon grid (true) or a list (false); absent: grid on a wide screen, list upright. A new key
    #[serde(default)]
    pub items_grid: Option<bool>,
    /// nm: the bag's New marks (items picked up since last looked at), per character id: the items' keys
    /// (nostalre_game::new_items). A new key: an older build leaves it alone
    #[serde(default)]
    pub new_items: std::collections::BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub stash_prefs: std::collections::BTreeMap<String, nostalre_game::stash::StashPrefs>,
    /// sg: each character's junk marks, "never junk" list and automatic rules, by character id. A new key (d28's
    /// `junk_items` seeds a character without one and is no longer written)
    #[serde(default)]
    pub junk_prefs: std::collections::BTreeMap<String, nostalre_game::junk::JunkPrefs>,
    /// d21: Swap A/B (Settings → Controller): the bottom and right face buttons trade roles. None: the controller's
    /// own convention (on for a Nintendo controller, whose confirm is its right button, A; off otherwise)
    #[serde(default)]
    pub ios_pad_swap_ab: Option<bool>,
    /// d22: the phone's screen while the TV draws: dark and dimmed (Off, the default) or the status overlay
    #[serde(default = "default_true")]
    pub ios_tv_phone_dark: bool,
    /// pF: the phone is a touch controller while the TV draws (Settings' Phone screen on TV: Controller; wins over
    /// `ios_tv_phone_dark`)
    #[serde(default)]
    pub ios_tv_phone_pad: bool,
    /// pI: Settings › Display › Portrait layout: the iPhone held upright splits the screen DS-style (the game over
    /// a control deck, the default); Off keeps the game in landscape
    #[serde(default)]
    pub ios_portrait_off: bool,
    /// mA-4: Settings › Display › Frame rate on a ProMotion iPhone: 60 (battery) instead of up to 120
    #[serde(default)]
    pub ios_frame_rate_60: bool,
    /// hf: Settings › Graphics › Frame rate: 0 Auto (the screen's full rate; `ios_frame_rate_60` still caps at 60, as
    /// an older build wrote it), 60 or 30. A new key: an older build reads `ios_frame_rate_60` only (set at 60 and 30)
    /// mf: 60 steady (the default), 120 (a ProMotion iPhone: the screen's full rate, halved to a steady 60 when it
    /// keeps missing, d57e's Auto) or 30. 0 (d57e's Auto, or no key) reads as 60 and is written as 60 at load
    /// (`settle_frame_cap`). d57e reads 120 as its Auto; d55 reads `ios_frame_rate_60` (off only at 120)
    #[serde(default)]
    pub frame_cap: u32,
    /// hf: Settings › Graphics › Render resolution: the world's scale (1.0 Native, 0.85, 0.7, 0.5); 0 Auto (on iOS
    /// the world draws at most 1080 lines, as on a 1080p TV or glasses; elsewhere native). The HUD stays native
    #[serde(default)]
    pub render_scale: f32,
    /// hf: Settings › Graphics › Frame-rate overlay
    #[serde(default)]
    pub fps_overlay: bool,
    /// d14 smooth movement (the player's own): the stick steers along its true angle with look-ahead walk
    /// requests, server walks join the one under way, the drawn place and facing are smoothed. Default on;
    /// `NOSTALRE_MOVE_SMOOTH=0|1` (env.txt) overrides it
    #[serde(default = "default_move_smooth")]
    pub move_smooth: bool,
    /// d18 (iOS): Settings' Controls: Automatic (a controller's input switches to its HUD, a touch back), Touch,
    /// Controller
    #[serde(default)]
    pub ios_input_mode: nostalre_game::display::InputMode,
    /// kbm: Settings › Display › Interface: Classic (the desktop UI, kRO's windows) or New (the handheld UI); a
    /// desktop host reads it before the game starts (`interface_handheld`), so it takes effect at the next launch
    #[serde(default)]
    pub classic_interface: bool,
    #[serde(default)]
    pub snap: MouseSnapPrefs,
    /// Slot of the character selected last, restored to preselect it (and its page)
    /// on the next character-select screen. Client-side only; the server sends no
    /// "last used" marker.
    pub last_char_slot: Option<u8>,
    /// Command sent (as chat) by the map-recovery window's warp button when a map
    /// cannot be loaded because its data is missing from the GRF.
    pub map_recovery_command: String,
    /// Chat commands bound to Alt+1..Alt+0 by the Shortcut List window (10 slots).
    pub shortcut_commands: Vec<String>,
    #[serde(default = "KeyBindings::defaults")]
    pub keybindings: KeyBindings,
    #[serde(default)]
    pub emotion_keys: EmotionKeys,
    /// GRF texture paths for the account-screen background. One is picked (at
    /// random) per session and stretched behind the login/server/character
    /// screens. Empty or all-missing falls back to the solid clear color.
    #[serde(default = "default_account_backgrounds")]
    pub account_backgrounds: Vec<String>,
    /// Account ids treated as GM: their characters use the Operator body sprite
    /// and render their name, guild name and chat in yellow.
    #[serde(default)]
    pub admin_account_ids: Vec<u32>,
    /// When the local player is a GM (its account id is in `admin_account_ids`),
    /// also render it as a GM to itself. Has no effect for non-GM accounts.
    #[serde(default)]
    pub see_self_as_gm_when_gm: bool,
    #[serde(default)]
    pub custom: CustomConfig,
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
    /// mK: Settings › Graphics › Looks (missing: the platform's preset, Low on a handheld, High elsewhere)
    pub looks: nostalre_game::display::Looks,
    /// d56b: what config.json held that this build does not know (a newer build's settings, key bindings for
    /// actions it lacks): written back unchanged by `save`, so a rollback and a roll forward keep them
    #[serde(skip)]
    pub kept: serde_json::Map<String, serde_json::Value>,
}


fn default_account_backgrounds() -> Vec<String> {
    vec![
        nostalre_resources::ui::RAG_TITLE.to_string(),
        nostalre_resources::ui::RAG_TITLE2.to_string(),
        nostalre_resources::ui::RAG_TITLE3.to_string(),
    ]
}

fn default_map_recovery_command() -> String {
    "@go prontera".to_string()
}

fn default_shortcut_commands() -> Vec<String> {
    nostalre_game::emotion::default_shortcut_commands()
}

impl Config {
    /// hf: Frame rate's cap. mf: 120, 60 or 30; anything else (d57e's Auto 0, no key) is 60 steady
    pub fn effective_frame_cap(&self) -> u32 {
        match self.frame_cap {
            24 | 30 | 60 | 120 => self.frame_cap,
            _ => 60,
        }
    }

    /// mf: d57e's Frame rate Auto (or a config from before it) moves to 60 steady, once: `frame_cap` 60 and the old
    /// 60 flag on, so d57e and d55 cap at 60 too. True when it changed something (the caller saves)
    pub fn settle_frame_cap(&mut self) -> bool {
        let cap = self.effective_frame_cap();
        let flag = cap != 120;
        let changed = cap != self.frame_cap || flag != self.ios_frame_rate_60;
        if changed {
            tracing::info!("frames: Frame rate {} (60 flag {}) read as {cap}", self.frame_cap, self.ios_frame_rate_60);
        }
        self.frame_cap = cap;
        self.ios_frame_rate_60 = flag;
        changed
    }

    /// pF: Settings' Phone screen on TV: 0 Off (dark), 1 Status, 2 Controller
    pub fn tv_phone_mode(&self) -> u8 {
        if self.ios_tv_phone_pad {
            2
        } else if self.ios_tv_phone_dark {
            0
        } else {
            1
        }
    }

    /// The graphics options as the option windows, the menu's Settings and the chat commands change them
    pub fn graphics(&self) -> nostalre_game::display::GraphicsSettings {
        nostalre_game::display::GraphicsSettings {
            ui_scale: self.dpi_scale,
            fullscreen: self.fullscreen,
            fog: self.fog,
            show_skill_effects: self.show_skill_effects,
            display: self.display.clone(),
            snap: self.snap,
            refuse_trade: self.refuse_trade,
            refuse_party_invite: self.refuse_party_invite,
            accessibility: self.accessibility.bold_name_plates,
            filter_world: self.custom.filtering.world,
            filter_effects: self.custom.filtering.effects,
            filter_sprites: self.custom.filtering.sprites,
            sprite_upscale: self.custom.filtering.sprite_upscale,
            looks: self.looks,
        }
    }

    pub fn sound(&self) -> nostalre_game::display::SoundSettings {
        nostalre_game::display::SoundSettings {
            bgm_volume: self.bgm_volume,
            sfx_volume: self.sfx_volume,
            bgm_enabled: self.bgm_enabled,
            sfx_enabled: self.sfx_enabled,
            stereo: self.custom.sound.stereo,
            play_when_unfocused: self.custom.sound.play_when_unfocused,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            solo: None,
            login_servers: vec![LoginServer::default()],
            keep_login_id: false,
            saved_username: String::new(),
            screen_width: 1024,
            screen_height: 768,
            bgm_volume: 0.8,
            sfx_volume: 0.8,
            bgm_enabled: true,
            sfx_enabled: true,
            bgm_path: "BGM".to_string(),
            emblem_path: "emblem".to_string(),
            free_camera: false,
            // a handheld's screen is a few inches across: its windows and controls at 150%
            dpi_scale: if cfg!(target_os = "android") {
                150.0
            } else {
                125.0
            },
            grf_paths: vec![nostalre_resources::grf::DEFAULT_ARCHIVE.to_string()],
            data_dir: None,
            install_dir: None,
            debug_network_delay_ms: 0,
            debug: DebugConfig::default(),
            window_state: HashMap::new(),
            hotkey_visible_rows: 1,
            battle_mode: false,
            fog: true,
            fullscreen: false,
            show_skill_effects: true,
            damage_skin: 0,
            damage_dir: 0,
            refuse_trade: false,
            no_item_amount_question: false,
            refuse_party_invite: false,
            display: DisplayOptions::default(),
            hud_layout: HudLayout::default(),
            ios_hud_rail_open: false,
            ios_hud_map_collapsed: false,
            move_smooth: true,
            ios_input_mode: Default::default(),
            classic_interface: false,
            ios_hud_map_clear: false,
            touch_wheel_hint_seen: false,
            ios_pad_bar: false,
            ios_minimap_zoom: 0,
            pad_dpad_migrated: Vec::new(),
            ios_pad_haptics: true,
            ios_pad_hp_numbers: false,
            auto_loot: true,
            combat_feel: Default::default(),
            auto_potion: Default::default(),
            bag_sort: 0,
            quest_tracker: 1,
            quest_tracker_flyout: true,
            remote_servers: Vec::new(),
            remote_resume: false,
            stick_free_angle: false,
            camera_settle: false,
            comfort: Default::default(),
            target_panel_clear: false,
            quest_tracker_pad: 0,
            move_lab_mode: 3,
            junk_items: Vec::new(),
            bag_filter: 0,
            storage_filter: 0,
            storage_sort: 0,
            favourite_items: Vec::new(),
            stash_prefs: Default::default(),
            junk_prefs: Default::default(),
            storage_grid: None,
            journal_spoilers: false,
            items_grid: None,
            new_items: Default::default(),
            ios_pad_swap_ab: None,
            ios_tv_phone_dark: true,
            ios_tv_phone_pad: false,
            ios_portrait_off: false,
            ios_frame_rate_60: true,
            frame_cap: 60,
            render_scale: 0.0,
            fps_overlay: false,
            snap: MouseSnapPrefs::default(),
            last_char_slot: None,
            map_recovery_command: default_map_recovery_command(),
            shortcut_commands: default_shortcut_commands(),
            keybindings: KeyBindings::defaults(),
            emotion_keys: EmotionKeys::default(),
            account_backgrounds: default_account_backgrounds(),
            admin_account_ids: Vec::new(),
            see_self_as_gm_when_gm: false,
            custom: CustomConfig::default(),
            accessibility: AccessibilityConfig::default(),
            looks: nostalre_game::display::Looks::default(),
            kept: serde_json::Map::new(),
        }
    }
}

impl Config {
    pub fn effective_bgm_volume(&self) -> f32 {
        if self.bgm_enabled {
            self.bgm_volume
        } else {
            0.0
        }
    }

    pub fn effective_sfx_volume(&self) -> f32 {
        if self.sfx_enabled {
            self.sfx_volume
        } else {
            0.0
        }
    }

    pub fn font_px_height(&self) -> f32 {
        // mJ: Settings › Comfort › Text size
        BASE_FONT_PX_HEIGHT * self.comfort.text_factor()
    }

    pub fn is_gm_account(&self, account_id: u32) -> bool {
        self.admin_account_ids.contains(&account_id)
    }

    /// d56b: config.json as an older build can still read it. Key bindings for actions d55 does not know go to
    /// `keybindings_more` (d55 fails on an unknown action in `keybindings` and loses the whole file); what the file
    /// held that this build does not know (`kept`) is written back.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::Value;
        let mut value = serde_json::to_value(self).unwrap_or_else(|_| Value::Object(Default::default()));
        let Some(root) = value.as_object_mut() else { return value };
        let mut more = serde_json::Map::new();
        if let Some(Value::Object(bindings)) = root.get_mut(KEYBINDINGS) {
            let new: Vec<String> = bindings
                .keys()
                .filter(|k| {
                    serde_json::from_value::<HotkeyAction>(Value::String((*k).clone()))
                        .map_or(true, |a| !a.known_to_d55())
                })
                .cloned()
                .collect();
            for k in new {
                if let Some(v) = bindings.remove(&k) {
                    more.insert(k, v);
                }
            }
        }
        for (k, v) in &self.kept {
            if k == KEYBINDINGS_MORE {
                // bindings of actions this build does not know (a newer build's)
                if let Value::Object(kept) = v {
                    for (a, c) in kept {
                        more.entry(a.clone()).or_insert_with(|| c.clone());
                    }
                }
            } else if !root.contains_key(k) {
                root.insert(k.clone(), v.clone());
            }
        }
        if !more.is_empty() {
            root.insert(KEYBINDINGS_MORE.into(), Value::Object(more));
        }
        value
    }

    pub fn save(&self, path: &str) {
        if let Ok(json) = serde_json::to_string_pretty(&self.to_json()) {
            let _ = std::fs::write(path, json);
        }
    }

    /// d56b: config.json's text as the game's settings. Never fails: a key, a key binding or a value this build does
    /// not know (a newer build's) is left out of the settings (and kept for `save`), everything else is read; only
    /// text that is not JSON at all gives the defaults (the iOS/Mac/Deck hosts write their keys again each launch).
    pub fn from_json_text(text: &str) -> Self {
        use serde_json::Value;
        let Ok(Value::Object(mut file)) = serde_json::from_str::<Value>(text) else {
            if !text.trim().is_empty() {
                tracing::warn!("config.json is not a JSON object: using defaults");
            }
            return Config::default();
        };
        // the bindings d55 cannot read live in their own section: back into `keybindings` for this build
        let more = file.remove(KEYBINDINGS_MORE);
        if let Some(Value::Object(more)) = &more {
            let bindings = file
                .entry(KEYBINDINGS)
                .or_insert_with(|| Value::Object(Default::default()));
            if let Value::Object(bindings) = bindings {
                for (k, v) in more {
                    bindings.entry(k.clone()).or_insert_with(|| v.clone());
                }
            } else {
                *bindings = Value::Object(more.clone());
            }
        }
        let file = Value::Object(file);
        let mut config = match serde_json::from_value::<Config>(file.clone()) {
            Ok(config) => config,
            Err(e) => {
                tracing::warn!("config.json: {e}: reading it setting by setting");
                let mut merged = serde_json::to_value(Config::default()).expect("the defaults serialize");
                let mut dropped = Vec::new();
                if let Value::Object(user) = &file {
                    merge_lenient(&mut merged, &mut Vec::new(), user, &mut dropped);
                }
                for d in &dropped {
                    tracing::warn!("config.json: {d} not understood by this build: left at its default");
                }
                serde_json::from_value::<Config>(merged).unwrap_or_else(|e| {
                    tracing::warn!("config.json: {e}: using defaults");
                    Config::default()
                })
            }
        };
        // kept for save: top-level keys this build has no field for, bindings of actions it does not know
        let known = serde_json::to_value(Config::default()).unwrap_or_default();
        if let (Value::Object(file), Value::Object(known)) = (&file, &known) {
            for (k, v) in file {
                if !known.contains_key(k) {
                    config.kept.insert(k.clone(), v.clone());
                }
            }
            if let Some(Value::Object(bindings)) = file.get(KEYBINDINGS) {
                let unknown: serde_json::Map<String, Value> = bindings
                    .iter()
                    .filter(|(k, _)| serde_json::from_value::<HotkeyAction>(Value::String((*k).clone())).is_err())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if !unknown.is_empty() {
                    config.kept.insert(KEYBINDINGS_MORE.into(), Value::Object(unknown));
                }
            }
        }
        config
    }

    /// ul: Vibration (`ios_pad_haptics`, the controller on / off) merged into Haptics (`combat_feel.haptics`, the
    /// strength, phone and controller): either off is Off, and the two keys agree afterwards (both still written for
    /// d57m and d55). True when it changed something
    pub fn merge_haptics(&mut self) -> bool {
        let merged = if self.ios_pad_haptics { self.combat_feel.haptics } else { 0 };
        let on = merged > 0;
        let changed = merged != self.combat_feel.haptics || on != self.ios_pad_haptics;
        self.combat_feel.haptics = merged;
        self.ios_pad_haptics = on;
        changed
    }

    /// wz: once, a touch tracker shown Always (0, d30's default) becomes Auto-hide (1): a fly-out that shows for a
    /// few seconds on a change and folds to its icon (a tap opens it). True when it changed something
    pub fn settle_quest_flyout(&mut self) -> bool {
        if self.quest_tracker_flyout {
            return false;
        }
        if self.quest_tracker == 0 {
            self.quest_tracker = 1;
        }
        self.quest_tracker_flyout = true;
        true
    }

    pub fn load_or_default(path: &str) -> Self {
        let path = Path::new(path);
        if path.exists() {
            let content = std::fs::read_to_string(path).unwrap_or_else(|e| {
                tracing::warn!("Failed to read config: {e}, using defaults");
                String::new()
            });
            let mut config = Config::from_json_text(&content);
            config.keybindings.fill_missing_from_defaults();
            // mf: d57e's Auto frame rate becomes 60 steady, written back at once
            if config.settle_frame_cap() {
                config.save(path.to_str().unwrap_or("config.json"));
            }
            if config.custom.accessibility {
                config.accessibility.bold_name_plates = true;
            }
            // ul: Vibration and Haptics are one row now; a config with either off keeps it off, written back so
            // older clients read the same
            if config.merge_haptics() {
                config.save(path.to_str().unwrap_or("config.json"));
            }
            if config.settle_quest_flyout() {
                config.save(path.to_str().unwrap_or("config.json"));
            }
            config
        } else {
            let mut config = Config::default();
            // fx3 (rv3 T17): a new install starts without the map coordinates (Settings › Comfort turns them on)
            config.comfort.coordinates = false;
            config.save(path.to_str().unwrap_or("config.json"));
            config
        }
    }
}

use nostalre_game::keybinding::HotkeyAction;

const KEYBINDINGS: &str = "keybindings";
/// d56b: config.json's section for the key bindings of actions d55 does not know (`HotkeyAction::known_to_d55`)
const KEYBINDINGS_MORE: &str = "keybindings_more";

/// d56b: the value at `path` under `root`
fn value_at<'a>(root: &'a mut serde_json::Value, path: &[String]) -> Option<&'a mut serde_json::Value> {
    let mut v = root;
    for k in path {
        v = v.as_object_mut()?.get_mut(k)?;
    }
    Some(v)
}

/// d56b: does `merged` read as a Config
fn reads(merged: &serde_json::Value) -> bool {
    serde_json::from_value::<Config>(merged.clone()).is_ok()
}

/// d56b: the file's entries `user` (the object at `path`) put into `merged` (the defaults as JSON) one by one, each
/// kept only if the whole still reads as a Config; an object or a list that does not read goes in entry by entry
/// (a map of key bindings loses only the action it does not know, a list only its bad items), anything else that
/// does not read stays at its default and is named in `dropped`.
fn merge_lenient(
    merged: &mut serde_json::Value,
    path: &mut Vec<String>,
    user: &serde_json::Map<String, serde_json::Value>,
    dropped: &mut Vec<String>,
) {
    use serde_json::Value;
    for (k, v) in user {
        let Some(parent) = value_at(merged, path).and_then(Value::as_object_mut) else { return };
        let old = parent.insert(k.clone(), v.clone());
        if reads(merged) {
            continue;
        }
        let parent = value_at(merged, path).and_then(Value::as_object_mut).expect("the parent is still there");
        path.push(k.clone());
        match (v, &old) {
            // a struct or a map: its entries one by one over what was there (the default, or an empty one)
            (Value::Object(sub), old) => {
                let start = match old {
                    Some(Value::Object(o)) => Value::Object(o.clone()),
                    _ => Value::Object(Default::default()),
                };
                parent.insert(k.clone(), start);
                if reads(merged) {
                    merge_lenient(merged, path, sub, dropped);
                } else {
                    restore(merged, path, old.clone());
                    dropped.push(path.join("."));
                }
            }
            // a list: the items that read, in order
            (Value::Array(items), old) => {
                parent.insert(k.clone(), Value::Array(Vec::new()));
                if reads(merged) {
                    let mut lost = false;
                    for item in items {
                        let Some(Value::Array(list)) = value_at(merged, path) else { break };
                        list.push(item.clone());
                        if !reads(merged) {
                            if let Some(Value::Array(list)) = value_at(merged, path) {
                                list.pop();
                            }
                            lost = true;
                        }
                    }
                    if lost {
                        dropped.push(format!("{} (some items)", path.join(".")));
                    }
                } else {
                    restore(merged, path, old.clone());
                    dropped.push(path.join("."));
                }
            }
            (_, old) => {
                restore(merged, path, old.clone());
                dropped.push(path.join("."));
            }
        }
        path.pop();
    }
}

/// d56b: the entry at `path` back to `old` (removed when there was none)
fn restore(merged: &mut serde_json::Value, path: &[String], old: Option<serde_json::Value>) {
    let (last, parent) = path.split_last().expect("a path");
    if let Some(parent) = value_at(merged, parent).and_then(serde_json::Value::as_object_mut) {
        match old {
            Some(old) => {
                parent.insert(last.clone(), old);
            }
            None => {
                parent.remove(last);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ti: the simulator runs' configs (the parent's ios/scripts/sim/config: the d55-era config.json every sim run
    /// restores, and the variants a few sims put on top of it) read as those sims expect, so a config regression
    /// shows here instead of as a sim silently running on defaults. Replaces au-c's and ul-v's config half, ju-b's,
    /// kg-c4's and pk-a's config reads (docs/TESTING.md "Out of the simulator").
    #[test]
    fn the_sim_configs_read_as_their_sims_expect() {
        let base: serde_json::Value =
            serde_json::from_str(include_str!("testdata/sim-config-d55-era.json")).expect("the d55-era config is JSON");
        let with = |patch: serde_json::Value| {
            let mut v = base.clone();
            for (k, x) in patch.as_object().unwrap() {
                v[k] = x.clone();
            }
            let mut c = Config::from_json_text(&v.to_string());
            c.merge_haptics();
            c
        };
        // the base: d55's config reads whole (nothing a newer build would not know set aside), its login kept
        let c = with(serde_json::json!({}));
        assert!(c.kept.is_empty(), "d55-era keys this build did not read: {:?}", c.kept.keys().collect::<Vec<_>>());
        assert_eq!((c.login_servers[0].host.as_str(), c.login_servers[0].port), ("127.0.0.1", 6900));
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics > 0), (true, true));
        assert!(!c.auto_potion.hp && !c.journal_spoilers);
        // au-a / au-b / au-c: auto-potion HP and SP on under 60%
        let c = with(serde_json::json!({"auto_potion": {"hp": true, "hp_below": 60, "sp": true, "sp_below": 60}}));
        assert_eq!((c.auto_potion.hp, c.auto_potion.hp_below, c.auto_potion.sp, c.auto_potion.sp_below), (true, 60, true, 60));
        // ju-b: the Journal's spoilers on
        assert!(with(serde_json::json!({"journal_spoilers": true})).journal_spoilers);
        // kg-c4: the largest text
        assert_eq!(with(serde_json::json!({"comfort": {"text_size": 3}})).comfort.text_size, 3);
        // pk-a: junk and favourites by item id
        let c = with(serde_json::json!({"favourite_items": [935], "junk_items": [938, 935, 1201]}));
        assert_eq!((c.favourite_items.clone(), c.junk_items.clone()), (vec![935], vec![938, 935, 1201]));
        // ul-v: an old config with Vibration off: Haptics off too, both keys agree
        let c = with(serde_json::json!({"ios_pad_haptics": false}));
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics), (false, 0));
    }

    /// ul: Vibration merged into Haptics: either off is Off, the two keys agree, a merged config is left alone
    #[test]
    fn vibration_off_or_haptics_off_stays_off_and_the_keys_agree() {
        let mut c = Config::default();
        assert!(!c.merge_haptics(), "the defaults agree already");
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics), (true, 2));
        c.ios_pad_haptics = false;
        assert!(c.merge_haptics());
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics), (false, 0));
        let mut c = Config::default();
        c.combat_feel.haptics = 0;
        assert!(c.merge_haptics());
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics), (false, 0));
        let mut c = Config::default();
        c.combat_feel.haptics = 3;
        assert!(!c.merge_haptics());
        assert_eq!((c.ios_pad_haptics, c.combat_feel.haptics), (true, 3));
    }

    #[test]
    fn a_rule_that_does_not_parse_is_left_out_and_saved_back_as_written() {
        let json = r##"{"weapon_aura": [
            {"status": "EFST_AURABLADE", "style": "pulse", "inner": "#EAF4FF", "outer": "#3C78FF"},
            {"status": "EFST_LIGHTBLADE", "style": "sparkle", "inner": "#FFFFFF", "outer": "#FFFFFF"}],
            "body_effect": [{"counter": "souls"}, {"status": "EFST_ENCHANTBLADE", "glow": {}}]}"##;
        let skill: CustomSkillConfig = serde_json::from_str(json).expect("the config still loads");
        assert_eq!(skill.weapon_aura.len(), 1);
        assert!(skill.weapon_aura_for("Lightblade").is_none());
        assert_eq!(skill.body_effect.len(), 1);
        let saved: serde_json::Value = serde_json::to_value(&skill).unwrap();
        let written: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(
            saved["weapon_aura"], written["weapon_aura"],
            "the bad rule kept for the user to fix"
        );
        assert_eq!(
            saved["body_effect"], written["body_effect"],
            "no defaults written into a rule"
        );
    }

    #[test]
    fn a_weapon_aura_rule_matches_its_status_by_any_spelling() {
        let skill: CustomSkillConfig = serde_json::from_str(
            r##"{"weapon_aura": [{"status": "EFST_AURABLADE", "style": "pulse",
                "inner": "#EAF4FF", "outer": "#3C78FF"}]}"##,
        )
        .unwrap();
        use models::enums::EnumWithStringValue;
        use models::enums::client_effect_icon::ClientEffectIcon;
        let rule = skill
            .weapon_aura_for(ClientEffectIcon::Aurablade.as_str())
            .expect("Aura Blade's");
        assert_eq!(rule.style, WeaponAuraStyleName::Pulse);
        assert_eq!(rule.outer.rgb8(), [0x3C, 0x78, 0xFF]);
        assert!(skill.weapon_aura_for("aura_blade").is_some());
        assert!(skill.weapon_aura_for("Lightblade").is_none());
        assert!(
            CustomSkillConfig::default()
                .weapon_aura_for("Aurablade")
                .is_none()
        );
    }

    #[test]
    fn default_config_roundtrips() {
        let config = Config::default();
        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.login_servers.len(), 1);
        assert_eq!(parsed.login_servers[0].host, "127.0.0.1");
        assert_eq!(parsed.login_servers[0].port, 6900);
        assert_eq!(parsed.screen_width, 1024);
        assert_eq!(parsed.grf_paths, vec!["data/data.grf"]);
        assert_eq!(parsed.account_backgrounds.len(), 3);
    }

    /// The client speaks one packet version: an older config's `packetver` on a server is read past
    #[test]
    fn a_login_servers_old_packetver_is_ignored() {
        let json = r#"{"login_servers":[
            {"name":"Live","host":"live.example.com","port":6900},
            {"name":"Old","host":"10.0.0.1","port":6901,"packetver":20220406}
        ]}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.login_servers.len(), 2);
        assert_eq!(config.login_servers[1].host, "10.0.0.1");
    }

    #[test]
    fn window_state_roundtrips() {
        let mut config = Config::default();
        config.window_state.insert(
            800,
            WindowStateEntry {
                position: [100.0, 200.0],
                open: true,
                collapsed: false,
            },
        );
        config.window_state.insert(
            900,
            WindowStateEntry {
                position: [50.0, 60.0],
                open: false,
                collapsed: true,
            },
        );
        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        let inv = parsed.window_state.get(&800).unwrap();
        assert_eq!(inv.position, [100.0, 200.0]);
        assert!(inv.open);
        assert!(!inv.collapsed);
        let eq = parsed.window_state.get(&900).unwrap();
        assert!(!eq.open);
        assert!(eq.collapsed);
    }

    #[test]
    fn keybinding_remap_roundtrips_and_missing_filled() {
        use nostalre_game::keybinding::{HotkeyAction, KeyChord};
        let mut config = Config::default();
        config.keybindings.set(
            HotkeyAction::ToggleInventory,
            KeyChord::new("KeyB", true, false, false),
        );
        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.keybindings.get(HotkeyAction::ToggleInventory),
            Some(&KeyChord::new("KeyB", true, false, false))
        );

        let mut sparse: Config = serde_json::from_str(r#"{"keybindings": {}}"#).unwrap();
        assert!(sparse.keybindings.get(HotkeyAction::SitStand).is_none());
        sparse.keybindings.fill_missing_from_defaults();
        assert_eq!(
            sparse.keybindings.get(HotkeyAction::SitStand),
            Some(&KeyChord::new("Insert", false, false, false))
        );
    }

    #[test]
    fn partial_json_uses_defaults() {
        let json = r#"{"screen_width": 1024}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.login_servers.len(), 1);
        assert_eq!(config.login_servers[0].port, 6900);
        assert_eq!(config.screen_width, 1024);
        assert!(config.custom.window.exclude_close_via_esc.is_empty());
        assert!(!config.custom.window.wrap_item_info_title);
        assert!(!config.custom.skill.al_teleport.separate_lvl);

        let json = r#"{"custom": {"window": {"exclude_close_via_esc": ["Stats", "Inventory"]}}}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(
            config.custom.window.exclude_close_via_esc,
            vec!["Stats".to_string(), "Inventory".to_string()]
        );
        assert!(!config.custom.skill.al_teleport.separate_lvl);

        let json = r#"{"custom": {"skill": {"al_teleport": {"separate_lvl": true}}}}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert!(config.custom.skill.al_teleport.separate_lvl);
        assert!(!config.custom.skill.al_teleport.skip_lvl1_menu);
        assert!(!config.custom.boss_aura);
        assert!(config.custom.filtering.world);
        assert!(config.custom.filtering.effects);
        assert!(config.custom.filtering.sprites);
        assert!(!config.custom.filtering.sprite_upscale);
        assert_eq!(config.custom.fog_scale, 1.0);

        let json = r#"{"custom": {"fog_scale": 2.5}}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.custom.fog_scale, 2.5);
    }

    #[test]
    fn debug_section_parses_and_legacy_trace_keys_ignored() {
        let json = r#"{
            "trace_packets_send": true,
            "trace_packets_recv": true,
            "debug": {"trace_packet": "unhandled", "trace_input": true}
        }"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.debug.trace_packet, PacketTrace::Unhandled);
        assert!(config.debug.trace_input);
        assert!(!config.debug.trace_effects);
        assert!(!config.debug.trace_texture_load);
        assert!(!config.debug.trace_sprite_scale);

        let reparsed: Config =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(reparsed.debug.trace_packet, PacketTrace::Unhandled);
    }

    #[test]
    fn missing_debug_section_defaults_to_none() {
        let config: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(config.debug.trace_packet, PacketTrace::None);
    }

    #[test]
    fn accessibility_bars_default_to_todays_look_and_parse_hex() {
        let config = Config::default();
        assert_eq!(config.accessibility.hp_bar.width, 60.0);
        assert_eq!(config.accessibility.hp_bar.height, 5.0);
        assert_eq!(config.accessibility.sp_bar.height, 5.0);
        assert_eq!(config.accessibility.cast_bar.height, 7.0);
        assert_eq!(
            config.accessibility.cast_bar.border_color.rgba(),
            [16.0 / 255.0, 24.0 / 255.0, 156.0 / 255.0, 1.0]
        );
        assert_eq!(
            config.accessibility.monster_hp_bar.fill_color.rgba(),
            [1.0, 0.0, 231.0 / 255.0, 1.0]
        );
        assert_eq!(
            config.accessibility.monster_hp_bar.fill_color_low.rgba(),
            [1.0, 1.0, 0.0, 1.0]
        );
        assert_eq!(
            config.accessibility.cast_bar.fill_color_low,
            config.accessibility.cast_bar.fill_color
        );
        assert_eq!(
            config.accessibility.ap_bar.fill_color.rgba(),
            [1.0, 198.0 / 255.0, 99.0 / 255.0, 1.0]
        );

        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains(r##""border_color":"#10189C""##), "{json}");
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.accessibility.hp_bar.background_color,
            config.accessibility.hp_bar.background_color
        );

        let json = r##"{"accessibility": {"hp_bar": {"width": 90.0, "height": 8.0,
            "background_color": "#1A1A1A", "border_color": "#FFCC0080"}}}"##;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.accessibility.hp_bar.width, 90.0);
        assert_eq!(
            config.accessibility.hp_bar.border_color.rgba(),
            [1.0, 204.0 / 255.0, 0.0, 128.0 / 255.0]
        );
        assert_eq!(config.accessibility.sp_bar.height, 5.0);
        assert_eq!(config.accessibility.cast_bar.height, 7.0);
        assert_eq!(
            config.accessibility.monster_hp_bar.fill_color,
            BarStyle::monster_hp().fill_color
        );
        assert!(!config.accessibility.bold_name_plates);

        assert!("#GGG000".parse::<HexColor>().is_err());
        assert!(serde_json::from_str::<Config>(r#"{"accessibility": {"hp_bar": {"border_color": "red"}}}"#).is_err());
    }

    #[test]
    fn deprecated_custom_accessibility_folds_into_bold_name_plates() {
        let path = std::env::temp_dir().join("nostalre_legacy_accessibility.json");
        std::fs::write(&path, r#"{"custom": {"accessibility": true}}"#).unwrap();
        let config = Config::load_or_default(path.to_str().unwrap());
        assert!(config.accessibility.bold_name_plates);
        assert!(!serde_json::to_string(&config).unwrap().contains(r#""accessibility":true"#));
        std::fs::remove_file(&path).unwrap();
    }

    /// d56b: a newer build's key binding and settings (unknown action, unknown enum value, unknown key) cost only
    /// themselves: the login, the game files and the player's other settings are read
    #[test]
    fn unknown_bindings_and_values_are_left_out_and_the_rest_is_read() {
        let text = r#"{
            "grf_paths": ["/game/data.grf"],
            "login_servers": [{"name": "PlayRO", "host": "127.0.0.1", "port": 6900}],
            "solo": {"username": "player", "password": "x", "char_id": 150000},
            "bgm_volume": 0.3,
            "ios_input_mode": "Telepathy",
            "comfort": {"text_size": 3, "future_option": true},
            "a_d57_setting": {"on": true},
            "junk_items": [501, "not an id", 502],
            "keybindings": {
                "ToggleInventory": {"key": "KeyI", "alt": false, "ctrl": true, "shift": false},
                "ToggleTimeMachine": {"key": "KeyT", "alt": true, "ctrl": false, "shift": false}
            },
            "keybindings_more": {
                "ToggleJournal": {"key": "KeyK", "alt": false, "ctrl": true, "shift": false}
            }
        }"#;
        let config = Config::from_json_text(text);
        assert_eq!(config.grf_paths, vec!["/game/data.grf".to_string()]);
        assert_eq!(config.solo.as_ref().map(|s| s.char_id), Some(Some(150000)));
        assert_eq!(config.bgm_volume, 0.3);
        assert_eq!(config.ios_input_mode, Default::default());
        assert_eq!(config.junk_items, vec![501, 502]);
        use nostalre_game::keybinding::{HotkeyAction, KeyChord};
        assert_eq!(
            config.keybindings.get(HotkeyAction::ToggleInventory),
            Some(&KeyChord::new("KeyI", false, true, false))
        );
        assert_eq!(
            config.keybindings.get(HotkeyAction::ToggleJournal),
            Some(&KeyChord::new("KeyK", false, true, false))
        );
        // written back: d55's section holds only actions d55 knows, the rest (ours and a newer build's) beside it
        let saved = config.to_json();
        let bindings = saved["keybindings"].as_object().unwrap();
        assert!(bindings.keys().all(|k| serde_json::from_value::<HotkeyAction>(k.clone().into())
            .is_ok_and(|a| a.known_to_d55())));
        assert_eq!(saved["keybindings_more"]["ToggleJournal"]["key"], "KeyK");
        assert_eq!(saved["keybindings_more"]["ToggleTimeMachine"]["key"], "KeyT");
        assert_eq!(saved["a_d57_setting"]["on"], true);
        // and read again, it is the same
        let again = Config::from_json_text(&saved.to_string());
        assert_eq!(again.keybindings, config.keybindings);
        assert_eq!(again.to_json(), saved);
    }

    /// d56b: what d56 writes, read the way d55 reads it (d55's binding actions only in `keybindings`)
    #[test]
    fn the_saved_keybindings_section_has_only_actions_d55_knows() {
        let saved = Config::default().to_json();
        let bindings = saved["keybindings"].as_object().unwrap();
        assert_eq!(bindings.len(), nostalre_game::keybinding::HotkeyAction::KNOWN_TO_D55);
        assert!(!bindings.contains_key("ToggleJournal"));
        assert!(saved["keybindings_more"].as_object().unwrap().contains_key("ToggleJournal"));
    }

    #[test]
    fn text_that_is_not_json_gives_the_defaults() {
        let config = Config::from_json_text("{ not json");
        assert_eq!(config.login_servers[0].port, 6900);
    }

    #[test]
    fn load_nonexistent_returns_default() {
        let config = Config::load_or_default("/tmp/nonexistent_nostalre_config.json");
        assert_eq!(config.login_servers[0].port, 6900);
    }

    /// mf: d57e's Frame rate Auto (0, the 60 flag off) and a config from before it move to 60 steady once, written
    /// back with the 60 flag on (d57e and d55 cap at 60 too); 120 and 30 stay; a fresh config is 60
    #[test]
    fn auto_frame_rate_moves_to_60_once() {
        let dir = std::env::temp_dir().join(format!("nostalre-mf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.json");
        let path = file.to_str().unwrap();
        for (text, cap, flag, rewritten) in [
            (r#"{"frame_cap": 0, "ios_frame_rate_60": false, "quest_tracker_flyout": true}"#, 60, true, true),
            (r#"{"ios_frame_rate_60": false, "quest_tracker_flyout": true}"#, 60, true, true),
            (r#"{"frame_cap": 60, "ios_frame_rate_60": true, "quest_tracker_flyout": true}"#, 60, true, false),
            (r#"{"frame_cap": 120, "ios_frame_rate_60": false, "quest_tracker_flyout": true}"#, 120, false, false),
            (r#"{"frame_cap": 30, "ios_frame_rate_60": true, "quest_tracker_flyout": true}"#, 30, true, false),
        ] {
            std::fs::write(&file, text).unwrap();
            let config = Config::load_or_default(path);
            assert_eq!((config.frame_cap, config.ios_frame_rate_60, config.effective_frame_cap()), (cap, flag, cap), "{text}");
            let after = std::fs::read_to_string(&file).unwrap();
            assert_eq!(after != text, rewritten, "{text}: written back only when moved");
            let saved: serde_json::Value = serde_json::from_str(&after).unwrap();
            if rewritten {
                assert_eq!((saved["frame_cap"].as_u64(), saved["ios_frame_rate_60"].as_bool()), (Some(60), Some(true)));
                // once: the next load leaves it
                let mut again = Config::load_or_default(path);
                assert!(!again.settle_frame_cap());
            }
        }
        let fresh = Config::default();
        assert_eq!((fresh.frame_cap, fresh.ios_frame_rate_60), (60, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// nm: the New marks per character: absent in an older config (none), kept as each character's list of keys
    #[test]
    fn new_items_are_a_new_key_per_character() {
        let old: Config = serde_json::from_str(r#"{"items_grid": true}"#).unwrap();
        assert!(old.new_items.is_empty());
        let mut c = Config::default();
        c.new_items.insert("150000".into(), vec!["1201+4:4001,0,0,0".into(), "909".into()]);
        let text = serde_json::to_string(&c).unwrap();
        assert!(text.contains(r#""new_items":{"150000":["1201+4:4001,0,0,0","909"]}"#), "{text}");
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back.new_items, c.new_items);
    }

    /// rs: Play online's servers are kept with their account, never a password; an older config has none
    #[test]
    fn remote_servers_keep_no_password() {
        let old: Config = serde_json::from_str(r#"{"items_grid": true}"#).unwrap();
        assert!(old.remote_servers.is_empty());
        assert!(!old.remote_resume);
        let mut c = Config::default();
        c.remote_servers.push(RemoteServer { name: "Home".into(), host: "10.0.0.2".into(), port: 6900, account: "player1".into() });
        c.remote_resume = true;
        let text = serde_json::to_string(&c.to_json()).unwrap();
        assert!(text.contains(r#""remote_servers":[{"account":"player1","host":"10.0.0.2","name":"Home","port":6900}]"#), "{text}");
        let back = Config::from_json_text(&text);
        assert_eq!(back.remote_servers, c.remote_servers);
        assert!(back.remote_resume);
        let entry = serde_json::to_value(&c.remote_servers[0]).unwrap();
        assert_eq!(entry.as_object().map(|o| o.len()), Some(4), "name, host, port, account: no password");
    }

    #[test]
    fn sample_config_parses() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../config.sample.json");
        let config: Config = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

        assert_eq!(config.login_servers.len(), 1);
        assert_eq!(config.grf_paths, vec!["data/data.grf".to_string()]);
        assert!(config.saved_username.is_empty());
        assert!(config.admin_account_ids.is_empty());
        assert!(config.window_state.is_empty());
    }
}

fn default_lab_mode() -> u8 {
    3
}

fn default_move_smooth() -> bool {
    true
}

fn default_true() -> bool {
    true
}
