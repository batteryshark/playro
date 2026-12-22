//! Settings: the option pages in the menu's frame, pages down the left and their options beside them. A change
//! applies at once, sent as the classic option windows send theirs (`docs/nostalre-menu.md`, "Settings").
use super::frame::{self, COLUMN_GAP, HANDHELD, Hint, Key, Keys, ROW_H, ROW_TEXT};
use super::{ROW_BASE_ID, SETTINGS_KEY_BASE_ID, SETTINGS_PAGE_BASE_ID, SETTINGS_RESET_ID};
use crate::game::graphic_options::{UI_SCALE_LABELS, UI_SCALE_OPTIONS, ui_scale_index};
use crate::game::shortcut_list_window::{LINE_MAX, SLOT_COUNT};
use crate::hud::style;
use nostalre_game::auto_potion::{AutoPotionSettings, BELOW_MAX, BELOW_MIN, BELOW_STEP};
use nostalre_game::combat_feel::{HAPTIC_LABELS, LOOT_FILTER_LABELS, SHAKE_LABELS};
use nostalre_game::comfort::{ComfortSettings, HoldAction, PAD_BUTTON_LABELS, PAD_BUTTONS, PALETTE_LABELS, TEXT_SIZE_LABELS};
use nostalre_game::display::{GraphicsSettings, HudLayout, InputMode, SoundSettings};
use nostalre_game::event::GameEvent;
use nostalre_game::keybinding::{HotkeyAction, KeyBindings, KeyChord};
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;
use nostalre_ui::text_input::TextInput;

const PAGES_W: f32 = 200.0;
const CHOICE_W: f32 = 110.0;
const SLIDER_W: f32 = 160.0;
const SECTION_GAP: f32 = 12.0;
const VOLUME_STEP: u32 = 5;
const LINE_LABEL_W: f32 = 90.0;
/// The shortest a glass options row gets before the page scrolls instead (mJ)
const MIN_GLASS_ROW: f32 = 34.0;
/// The chat lines' keys, Alt+1 to Alt+9 then Alt+0
const LINE_LABELS: [&str; SLOT_COUNT] = [
    "Alt+1", "Alt+2", "Alt+3", "Alt+4", "Alt+5", "Alt+6", "Alt+7", "Alt+8", "Alt+9", "Alt+0",
];
const PAD_NOTE: &str =
    "Controller buttons are fixed: A, B, X, Y, LB and RB do what the menu's hints show.";

/// What the pages show and change, as the client's config holds it
#[derive(Debug, Clone, Default)]
pub struct SettingsValues {
    pub graphics: GraphicsSettings,
    pub sound: SoundSettings,
    pub hud: HudLayout,
    pub keys: KeyBindings,
    /// Alt+1 to Alt+0
    pub chat_lines: Vec<String>,
    /// d18 (iOS): which controls the HUD shows (the Controller row, shown while a controller is connected)
    pub input_mode: InputMode,
    /// kbm (playtest: "an option to switch back and forth between the classic UI and the new UI"): Settings › Display ›
    /// Interface: Classic (the desktop UI, kRO's windows) or New (the handheld one); a desktop host reads it at launch
    pub classic_interface: bool,
    /// d20: the controller's HUD as a straight bottom bar (vitals at the bottom) instead of corner clusters
    pub pad_bar: bool,
    /// d21: the controller's rumble
    pub pad_haptics: bool,
    /// d27c: the monster's HP numbers on the plate over the target
    pub pad_hp_numbers: bool,
    /// d28: drops straight to the bag (rAthena's autoloot on the character); off: on the ground, lit by rarity
    pub auto_loot: bool,
    /// mG: Combat feel (hit-stop, shake, haptics, loot beam, auto-loot's filter, boss warnings)
    pub combat_feel: nostalre_game::combat_feel::CombatFeel,
    /// d28: the bag's order in Items (0 as picked up, 1 by kind, 2 by name, 3 by weight)
    pub bag_sort: u8,
    /// sg: the character's automatic junk rules (Loot and bag)
    pub junk_rules: nostalre_game::junk::JunkRules,
    /// d21: Swap A/B (as it applies now: the setting, else the controller's convention)
    pub pad_swap_ab: bool,
    /// d22: the phone's screen while the TV draws: 0 dark (Off), 1 the status overlay, 2 (pF) the touch controller
    pub tv_phone: u8,
    /// pI: the DS-style portrait layout off (the game stays in landscape)
    pub portrait_off: bool,
    /// mA-4: a ProMotion iPhone kept at 60 fps (battery); off: up to 120
    pub frame_rate_60: bool,
    /// hf: Frame rate: 0 Auto (the screen's full rate, steadily halved when frames keep missing it), 60, 30
    pub frame_cap: u32,
    /// hf: Render resolution: the world's scale (0 Auto, else 1.0 / 0.85 / 0.7 / 0.5); the HUD stays sharp
    pub render_scale: f32,
    /// hf: the frame-rate overlay (fps, frame times, the drawn size)
    pub fps_overlay: bool,
    /// d30: the quest tracker: 0 always shown, 1 auto-hide (folds to its icon), 2 off
    pub quest_tracker: u8,
    /// d31: the host's cloud save (None: the host has none)
    pub cloud: Option<CloudValues>,
    /// d32: the stick's walk: 8-way (false) or the true angle
    pub stick_free_angle: bool,
    /// d38c: the top target panel without the frosted backdrop (the look before d38c)
    pub target_panel_clear: bool,
    /// d34: the camera settles to the nearest 45° after a turn
    pub camera_settle: bool,
    /// d35: controller mode's quest tracker: 0 Peek, 1 Always, 2 Auto-hide, 3 Off
    pub quest_tracker_pad: u8,
    /// d36: the move lab's mode (d38: always; 0 classic, 3 modern; 1-2 the lab's A, A+B)
    pub move_lab: Option<u8>,
    /// d38: the lab app (NOSTALRE_MOVE_PROTO=1): the row offers all four modes
    pub move_lab_full: bool,
    /// mJ: Settings › Comfort
    pub comfort: ComfortSettings,
    /// au: Settings › Gameplay › Auto-potion
    pub auto_potion: AutoPotionSettings,
}

/// hf: Render resolution's choices: (scale, label); 0 is Auto
pub const RENDER_SCALES: [(f32, &str); 5] =
    [(0.0, "Auto"), (1.0, "Native"), (0.85, "High 85%"), (0.7, "Balanced 70%"), (0.5, "Low 50%")];

/// hf: the Render resolution choice nearest `scale`
pub fn render_scale_index(scale: f32) -> usize {
    if scale <= 0.0 {
        return 0;
    }
    (1..RENDER_SCALES.len())
        .min_by(|&a, &b| (RENDER_SCALES[a].0 - scale).abs().total_cmp(&(RENDER_SCALES[b].0 - scale).abs()))
        .unwrap_or(0)
}

/// hf: Frame rate's choices on this screen: (cap, label; the help line says "120: smoother camera, more battery":
/// the row's value shows about 12 characters, so "120 (smoother camera, more battery)" was cut). mf: 60 steady first (the default; playtest: "60 steady on
/// landscape runs way better"); 120 on a ProMotion iPhone only, for what it adds: walking characters' places and the
/// camera's scroll drawn twice as often (sprites animate on their own clock, a frame each 50-200 ms); d57e's Auto
/// (0) is gone and reads as 60
fn frame_caps() -> &'static [(u32, &'static str)] {
    if HIGH_REFRESH.load(std::sync::atomic::Ordering::Relaxed) {
        // hz: a computer or the Deck: the screen's full rate (90, 120, 144 ...)
        if cfg!(target_os = "ios") {
            &[(60, "60 steady"), (120, "120 (smooth)"), (30, "30 (battery)")]
        } else if cfg!(target_os = "android") {
            &[(60, "60 steady"), (120, "Max (smooth)"), (30, "30 (battery)"), (24, "24 (battery)")]
        } else {
            &[(60, "60 steady"), (120, "Max (smooth)"), (30, "30 (battery)")]
        }
    } else {
        #[cfg(target_os = "android")]
        {
            &[(60, "60 steady"), (30, "30 (battery)"), (24, "24 (battery)")]
        }
        #[cfg(not(target_os = "android"))]
        {
            &[(60, "60 steady"), (30, "30 (battery)")]
        }
    }
}

/// hf: the Frame rate choice showing `cap` (mf: 0, d57e's Auto, or a 120 on a 60 Hz screen show 60 steady)
fn frame_cap_index(cap: u32) -> usize {
    frame_caps().iter().position(|&(c, _)| c == cap).unwrap_or(0)
}

/// d31: Settings › Gameplay › Cloud save as the host keeps it
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CloudValues {
    pub enabled: bool,
    pub url: String,
    pub token: String,
    pub device: String,
}

/// d31: the host has a cloud save (Gameplay shows its section); it is on (its other rows show)
static CLOUD_AVAILABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// mA-4: the screen can show more than 60 fps (a ProMotion iPhone with the app allowed to): Settings shows Frame rate
static HIGH_REFRESH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// mA-4: the client: the screen goes over 60 fps (Display › Frame rate is shown)
pub fn set_high_refresh_available(on: bool) {
    HIGH_REFRESH.store(on, std::sync::atomic::Ordering::Relaxed);
}
static CLOUD_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// d31: the cloud save's last status ("Up to date (v12) 12:30"), from the client each frame
static CLOUD_STATUS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn set_cloud_available(on: bool) {
    CLOUD_AVAILABLE.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn set_cloud_status(status: String) {
    if let Ok(mut s) = CLOUD_STATUS.lock() {
        *s = status;
    }
}

fn cloud_status() -> String {
    CLOUD_STATUS.lock().map(|s| s.clone()).unwrap_or_default()
}

/// d31: a cloud row's text, as edited in place
fn cloud_text(v: &mut SettingsValues, opt: Opt) -> Option<&mut String> {
    let c = v.cloud.as_mut()?;
    match opt {
        Opt::CloudServer => Some(&mut c.url),
        Opt::CloudToken => Some(&mut c.token),
        Opt::CloudDevice => Some(&mut c.device),
        _ => None,
    }
}

/// d31: the token shown: its last four characters only
fn masked(token: &str) -> String {
    if token.is_empty() {
        return "—".into();
    }
    let tail: String = token.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("****{tail}")
}

/// d18: a controller is connected (the client sets it each frame): the Display page shows its Controller row
/// fx2 (rv2 F2): the saved HUD is kRO's classic windows (set_values): only then does a handheld show the HUD row
static HUD_CLASSIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static PAD_CONNECTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// d18: the client says whether a controller is connected (the Controller row shows only then)
pub fn set_pad_connected(connected: bool) {
    PAD_CONNECTED.store(connected, std::sync::atomic::Ordering::Relaxed);
}

/// d30: the quest tracker's ways (Settings › Display › Quest tracker)
pub const TRACKER_LABELS: [&str; 3] = ["Always", "Auto-hide", "Off"];
/// pF: Settings, Phone screen on TV (`SettingsValues::tv_phone`)
pub const TV_PHONE_LABELS: [&str; 3] = ["Off", "Status", "Controller"];
/// d36: the move lab's modes
pub const LAB_LABELS: [&str; 4] = ["Mainline", "A: prediction", "A+B: direction walk", "A+B+C: easing"];
static MOVE_LAB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// d38: the lab app (all four modes); otherwise the row is Movement: Modern (3) / Classic (0)
static MOVE_LAB_FULL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn lab_full() -> bool {
    MOVE_LAB_FULL.load(std::sync::atomic::Ordering::Relaxed)
}

/// d35: controller mode's quest tracker ways
pub const TRACKER_PAD_LABELS: [&str; 4] = ["Peek", "Always", "Auto-hide", "Off"];

/// d28: the bag orders Items offers (Settings → Gameplay → Bag order; Items' Sort steps through them)
pub const BAG_SORT_LABELS: [&str; 5] = crate::bag_view::SORT_LABELS;

/// d28: the host can export and import the save (iOS, the Deck): the Display page shows its Save data rows
static SAVE_DATA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_save_data_available(on: bool) {
    SAVE_DATA.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// rs: Play online: the remote server's name while the game is on one (None: this device's game). Cloud save says
/// it is off there (it keeps the single-player save); Export / Import save and the cloud's own rows are hidden
static ONLINE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn set_online(server: Option<String>) {
    if let Ok(mut o) = ONLINE.lock() {
        *o = server;
    }
}

pub(super) fn online() -> Option<String> {
    ONLINE.lock().ok().and_then(|o| o.clone())
}

fn input_label(mode: InputMode) -> &'static str {
    match mode {
        InputMode::Automatic => "Automatic",
        InputMode::Touch => "Touch",
        InputMode::Controller => "Controller",
        InputMode::MouseKeyboard => "Mouse & keyboard",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opt {
    Fullscreen,
    Scale,
    Hud,
    FilterWorld,
    FilterEffects,
    FilterSprites,
    Upscale,
    Fog,
    SkillEffects,
    Aura,
    NamePlayer,
    NameMonster,
    NameNpc,
    OtherDamage,
    OtherCast,
    Clearer,
    RefuseTrade,
    RefuseParty,
    SnapMonster,
    SnapSkill,
    SnapItem,
    Music,
    Effects,
    Stereo,
    Background,
    /// d18: Automatic / Touch / Controller; kbm: Mouse & keyboard (a desktop host)
    InputMode,
    /// kbm: New / Classic (a desktop host; after a restart)
    Interface,
    /// d20: Clusters / Bottom bar
    PadHud,
    /// d21: the controller's rumble
    Vibration,
    /// d21: the bottom and right face buttons trade roles
    SwapAb,
    PadHpNumbers,
    ExportSave,
    ImportSave,
    AutoLoot,
    BagSort,
    PhotoMode,
    /// d22: Off / Status; pF: Controller
    TvPhone,
    /// pF: Cast to TV (AirPlay's route picker)
    CastTv,
    /// pI: Portrait layout: DS split / Off
    Portrait,
    /// mA-4: Frame rate: 120 fps / 60 (battery), a ProMotion iPhone only; hf: Auto / 60 / 30, on iOS (Graphics ›
    /// Performance)
    FrameRate,
    /// hf: Render resolution: Auto / Native / High / Balanced / Low
    RenderScale,
    /// hf: the frame-rate overlay
    FpsOverlay,
    /// d30: Always / Auto-hide / Off
    QuestTracker,
    /// d32: 8-way / Free angle
    StickMode,
    /// d38c: Frosted / Clear
    TargetPanel,
    /// d34: on/off
    CameraSettle,
    /// d35: Peek / Always / Auto-hide / Off
    QuestTrackerPad,
    /// d36: the move lab's mode (NOSTALRE_MOVE_PROTO=1 only)
    MoveLab,
    /// d31: Cloud save: on/off, the server, the token, the device's name, Sync now (with the status)
    CloudSave,
    CloudServer,
    CloudToken,
    CloudDevice,
    CloudSync,
    /// mK: Looks: the preset (Off / Low / High, Custom when mixed) and each effect
    LooksPreset,
    Lighting,
    Bloom,
    Grade,
    Shadows,
    SpriteEdges,
    /// mG: Combat feel
    HitStop,
    Shake,
    Haptics,
    BossWarning,
    LootBeam,
    /// sg: the junk rules: unused materials, gear the job can't wear
    JunkMaterials,
    JunkUnwearable,
    LootFilter,
    /// mJ: Comfort: Small / Normal / Large / Huge
    TextSize,
    /// mJ: Standard / Protanopia / Deuteranopia / Tritanopia
    Palette,
    /// mJ: the whole screen through the palette's filter
    ScreenFilter,
    /// mJ: the controller's buttons remapped (opens the map)
    ButtonMap,
    /// cl: the controller's layout, drawn (opens the Controls page)
    Controls,
    /// tw: the same page with no controller (Comfort's last row: the rows above keep their places for the sims)
    ControlsTouch,
    /// mJ: LT's hotbar set: Hold / Toggle
    HoldHotbar,
    /// mJ: L3's quest peek: Hold / Toggle
    HoldPeek,
    /// mJ: chill auto-attack
    ChillAttack,
    /// fw: the world map's fog of war
    MapFog,
    /// fx3 (rv3 T17)
    Coordinates,
    ReduceMotion,
    /// au: auto-potion for HP, its threshold; for SP, its threshold
    AutoHp,
    AutoHpBelow,
    AutoSp,
    AutoSpBelow,
}

/// mK: a Looks level's name
const LOOKS_LEVELS: [&str; 3] = ["Off", "Low", "High"];

impl Opt {
    /// mK: a Looks row's level and its highest
    fn looks_level(self, v: &mut SettingsValues) -> Option<(&mut u8, u8)> {
        let l = &mut v.graphics.looks;
        Some(match self {
            Self::Lighting => (&mut l.lighting, 2),
            Self::Bloom => (&mut l.bloom, 2),
            Self::Grade => (&mut l.grade, 2),
            Self::Shadows => (&mut l.shadows, 2),
            Self::SpriteEdges => (&mut l.sprite_edges, 1),
            _ => return None,
        })
    }
}

/// Which event a change sends
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Graphics,
    Hud,
    Sound,
    Input,
    /// kbm
    Interface,
    PadHud,
    Haptics,
    Swap,
    PadHpNumbers,
    SaveData,
    Loot,
    Sort,
    TvPhone,
    Portrait,
    FrameRate,
    /// hf: Render resolution, the overlay
    Performance,
    Tracker,
    Cloud,
    Stick,
    TargetPanel,
    CameraSettle,
    TrackerPad,
    MoveLab,
    CombatFeel,
    Comfort,
    /// au
    AutoPotion,
    /// sg
    Junk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// Left: off, the choice before, quieter
    Prev,
    /// Right: on, the choice after, louder
    Next,
    /// Enter: the other way, the next choice round
    Flip,
}

impl Opt {
    fn label(self) -> &'static str {
        match self {
            Self::Fullscreen => "Full screen",
            Self::Scale => "Interface scale",
            Self::Hud => "HUD",
            Self::FilterWorld => "Smooth map textures",
            Self::FilterEffects => "Smooth effect textures",
            Self::FilterSprites => "Smooth sprite textures",
            Self::Upscale => "Sprite upscale",
            Self::Fog => "Fog",
            Self::SkillEffects => "Skill effects",
            Self::Aura => "Level 99 aura",
            Self::NamePlayer => "Players",
            Self::NameMonster => "Monsters",
            Self::NameNpc => "NPCs",
            Self::OtherDamage => "Their damage numbers",
            Self::OtherCast => "Their cast bars",
            Self::Clearer => "Bold name plates",
            Self::RefuseTrade => "Trade requests",
            Self::RefuseParty => "Party invites",
            Self::SnapMonster => "To monsters",
            Self::SnapSkill => "To monsters, skill ready",
            Self::SnapItem => "To items",
            Self::Music => "Music",
            Self::Effects => "Effects",
            Self::Stereo => "Stereo",
            Self::Background => "Play in background",
            Self::InputMode => "Controls",
            Self::Interface => "Interface",
            Self::PadHud => "Controller HUD",
            Self::Vibration => "Vibration",
            Self::SwapAb => "Swap A/B",
            Self::PadHpNumbers => "Monster HP numbers",
            Self::AutoLoot => "Auto-loot",
            Self::PhotoMode => "Photo mode",
            Self::BagSort => "Items order",
            Self::ExportSave => "Export save",
            Self::ImportSave => "Import save",
            Self::TvPhone => "Phone screen on TV",
            Self::CastTv => "Cast to TV",
            Self::Portrait => "Portrait layout",
            Self::FrameRate => "Frame rate",
            Self::RenderScale => "Render resolution",
            Self::FpsOverlay => "Frame-rate overlay",
            Self::QuestTracker => "Quest tracker",
            Self::StickMode => "Stick",
            Self::TargetPanel => "Target panel",
            Self::CameraSettle => "Camera: settle to 45°",
            Self::QuestTrackerPad => "Quest tracker",
            Self::MoveLab => if lab_full() { "Move lab" } else { "Movement" },
            Self::CloudSave => "Cloud save",
            Self::CloudServer => "Server",
            Self::CloudToken => "Token",
            Self::CloudDevice => "Device name",
            Self::CloudSync => "Sync now",
            Self::LooksPreset => "Looks",
            Self::Lighting => "Lighting",
            Self::Bloom => "Bloom",
            Self::Grade => "Colour grading",
            Self::Shadows => "Shadows",
            Self::SpriteEdges => "Sprite edges",
            Self::HitStop => "Hit-stop",
            Self::Shake => "Screen shake",
            Self::Haptics => "Haptics",
            Self::BossWarning => "Boss skill warnings",
            Self::LootBeam => "Rare drop beam",
            Self::JunkMaterials => "Junk: unused materials",
            Self::JunkUnwearable => "Junk: gear you can't wear",
            Self::LootFilter => "Auto-loot takes",
            Self::TextSize => "Text size",
            Self::Palette => "Colours",
            Self::ScreenFilter => "Screen filter",
            Self::ButtonMap => "Controller buttons",
            Self::Controls | Self::ControlsTouch => "Controls",
            Self::HoldHotbar => "LT hotbar set",
            Self::HoldPeek => "L3 quest peek",
            Self::ChillAttack => "Chill auto-attack",
            Self::MapFog => "Map fog",
            Self::Coordinates => "Show coordinates",
            Self::ReduceMotion => "Reduce motion",
            Self::AutoHp => "Drink for HP",
            Self::AutoHpBelow => "HP below",
            Self::AutoSp => "Drink for SP",
            Self::AutoSpBelow => "SP below",
        }
    }

    /// ux: one short line (the foot shows one line; playtest: no text explanations he doesn't need)
    fn help(self) -> &'static str {
        match self {
            Self::Fullscreen => "Fill the screen, or a window",
            Self::Scale => "Size of the HUD, the menu and text",
            Self::Hud => "Modern or classic windows",
            Self::FilterWorld => "Smooth ground and models, or sharp pixels",
            Self::FilterEffects => "Smooth skill effects",
            Self::FilterSprites => "Smooth characters and monsters",
            Self::Upscale => "Sharpen sprites as they scale up",
            Self::Fog => "The map's distance fog",
            Self::SkillEffects => "Draw skill effects",
            Self::Aura => "Glow around max-level characters",
            Self::NamePlayer => "Names over other players",
            Self::NameMonster => "Names over monsters",
            Self::NameNpc => "Names over NPCs",
            Self::OtherDamage => "Damage by other players",
            Self::OtherCast => "Cast bars over other players",
            Self::Clearer => "Names in bold",
            Self::RefuseTrade => "Turn down trade requests",
            Self::RefuseParty => "Turn down party invites",
            Self::SnapMonster => "The cursor jumps to a monster",
            Self::SnapSkill => "The same, while a skill waits for a target",
            Self::SnapItem => "The cursor jumps to an item on the ground",
            Self::Music => "Background music",
            Self::Effects => "Skills, hits and the interface",
            Self::Stereo => "Sounds pan with where they happen",
            Self::Background => "Sound on while in the background",
            Self::TvPhone => "The phone while the game is on the TV",
            Self::CastTv => "Send the game to a TV (AirPlay)",
            Self::SwapAb => "Swap confirm and back",
            Self::PadHpNumbers => "HP numbers over targets",
            Self::PhotoMode => "Hide the HUD and take a photo",
            Self::AutoLoot => "Drops go straight to your bag",
            Self::MoveLab => if lab_full() {
                "Movement spike modes (View + X switches)"
            } else {
                "Modern: smooth movement. Classic: the grid walk"
            },
            Self::QuestTrackerPad => "Quest tracker with a controller (View + Y)",
            Self::CameraSettle => "The camera eases to the nearest 45°",
            Self::StickMode => "8-way or free-angle walking",
            Self::FrameRate => "Higher is smoother, lower saves battery",
            Self::RenderScale => "World sharpness; lower is faster",
            Self::FpsOverlay => "Frame rate and times at the top",
            Self::Portrait => "Upright: game on top, controls below",
            Self::TargetPanel => "Frosted or clear target panel",
            // rs: Play online: why it is off
            Self::CloudSave if online().is_some() => "Off online. Your single-player save stays on this device.",
            Self::CloudSave => "One save on your own server, on every device",
            Self::CloudServer => "Your cloud save server's address",
            Self::CloudToken => "Your cloud save server's token",
            Self::CloudDevice => "This device's name",
            Self::CloudSync => "Sync with the cloud now",
            Self::LooksPreset => "Every look below at once",
            Self::Lighting => "Torch and sky light",
            Self::Bloom => "Soft glow around bright parts",
            Self::Grade => "Tone curve and richer colour",
            Self::Shadows => "Sprite, soft or cast shadows",
            Self::SpriteEdges => "Smooth diagonals when zoomed in",
            // qk: Auto-hide and Off show it from the wheel's Quest slice (hold Chat)
            Self::QuestTracker => "Shows the quest when it changes. Hold Chat for the quick menu to see it again.",
            Self::BagSort => "How Items sorts your bag",
            Self::ExportSave => if cfg!(target_os = "ios") { "Copy the save to Files (On My iPhone › PlayRO)" } else if cfg!(target_os = "android") { "Copy the save to Android/data/com.batteryshark.playro/files/saves" } else { "Copy the save to the nostalRE-saves folder in your home folder" },
            Self::ImportSave => "Load a save the next time the game opens",
            Self::Vibration => "Controller rumble",
            Self::PadHud => "Corner clusters or one bottom bar",
            Self::InputMode => if nostalre_resources::platform::desktop_input() { "Mouse & keyboard, controller or touch HUD, or the last used" } else { "Controller or touch HUD, or the last used" },
            Self::Interface => "New or classic UI (takes effect after a restart)",
            Self::HitStop => "Brief freeze on big hits",
            Self::Shake => "Shake on big hits",
            Self::Haptics => "Rumble on the phone and the controller (Off: none)",
            Self::BossWarning => "Warn before a boss's big skill",
            Self::LootBeam => "Light beam over rare drops",
            Self::JunkMaterials => "Materials nothing you know needs",
            Self::JunkUnwearable => "Gear your job can't wear",
            Self::LootFilter => "What auto-loot picks up",
            Self::TextSize => "Text size in windows, chat and the HUD",
            Self::Palette => "Colour-blind palette",
            Self::ScreenFilter => "Colour-blind screen filter",
            Self::ButtonMap => "Put functions on other buttons",
            Self::Controls => "What every button and touch control does: sets, the quick menu, chords",
            Self::ControlsTouch => "Touch and controller: the quick menu, the hotbar's pages and sets",
            Self::HoldHotbar => "LT: hold or toggle hotbar set 2",
            Self::HoldPeek => "L3: hold or toggle the quest peek",
            Self::ChillAttack => "Keep attacking the same kind nearby",
            Self::ReduceMotion => "Panels fade without moving; long names cut, not slid",
            Self::MapFog => "Hide unvisited places on the world map",
            Self::Coordinates => "Map coordinates under the minimap and on the menu",
            Self::AutoHp => "Drink the best HP potion by itself",
            Self::AutoHpBelow => "Drink below this share of Max HP",
            Self::AutoSp => "Drink the best SP potion by itself",
            Self::AutoSpBelow => "Drink below this share of Max SP",
        }
    }

    /// What Enter does to it; a volume moves with left and right only
    fn verb(self) -> Option<&'static str> {
        match self {
            Self::Scale | Self::Hud | Self::InputMode | Self::Interface | Self::PadHud | Self::TvPhone | Self::Portrait | Self::FrameRate | Self::RenderScale | Self::BagSort | Self::QuestTracker | Self::StickMode | Self::TargetPanel | Self::QuestTrackerPad | Self::MoveLab => Some("change"),
            Self::LooksPreset | Self::Lighting | Self::Bloom | Self::Grade | Self::Shadows | Self::SpriteEdges => Some("change"),
            Self::Shake | Self::Haptics | Self::LootFilter => Some("change"),
            Self::TextSize | Self::Palette | Self::HoldHotbar | Self::HoldPeek => Some("change"),
            Self::ButtonMap | Self::Controls | Self::ControlsTouch => Some("open"),
            Self::ExportSave | Self::ImportSave | Self::PhotoMode | Self::CastTv | Self::CloudSync => Some("run"),
            Self::CloudServer | Self::CloudToken | Self::CloudDevice => Some("edit"),
            Self::Music | Self::Effects | Self::AutoHpBelow | Self::AutoSpBelow => None,
            _ => Some("toggle"),
        }
    }

    fn group(self) -> Group {
        match self {
            Self::Hud => Group::Hud,
            Self::InputMode => Group::Input,
            Self::Interface => Group::Interface,
            Self::PadHud => Group::PadHud,
            Self::Vibration => Group::Haptics,
            Self::SwapAb => Group::Swap,
            Self::PadHpNumbers => Group::PadHpNumbers,
            Self::ExportSave | Self::ImportSave => Group::SaveData,
            Self::AutoLoot => Group::Loot,
            Self::JunkMaterials | Self::JunkUnwearable => Group::Junk,
            Self::PhotoMode | Self::CastTv => Group::SaveData,
            Self::BagSort => Group::Sort,
            Self::QuestTracker => Group::Tracker,
            Self::StickMode => Group::Stick,
            Self::TargetPanel => Group::TargetPanel,
            Self::CameraSettle => Group::CameraSettle,
            Self::QuestTrackerPad => Group::TrackerPad,
            Self::MoveLab => Group::MoveLab,
            Self::CloudSave | Self::CloudServer | Self::CloudToken | Self::CloudDevice | Self::CloudSync => Group::Cloud,
            Self::TvPhone => Group::TvPhone,
            Self::Portrait => Group::Portrait,
            Self::FrameRate => Group::FrameRate,
            Self::RenderScale | Self::FpsOverlay => Group::Performance,
            Self::HitStop | Self::Shake | Self::Haptics | Self::BossWarning | Self::LootBeam | Self::LootFilter => Group::CombatFeel,
            Self::TextSize | Self::Palette | Self::ScreenFilter | Self::ButtonMap | Self::Controls | Self::ControlsTouch | Self::HoldHotbar | Self::HoldPeek | Self::ChillAttack | Self::MapFog | Self::Coordinates | Self::ReduceMotion => Group::Comfort,
            Self::AutoHp | Self::AutoHpBelow | Self::AutoSp | Self::AutoSpBelow => Group::AutoPotion,
            Self::Music | Self::Effects | Self::Stereo | Self::Background => Group::Sound,
            _ => Group::Graphics,
        }
    }

    /// rs: hidden while the game is on a remote server (`online`): the save's rows are this device's
    fn hidden_online(self, online: bool) -> bool {
        online
            && matches!(self, Self::ExportSave | Self::ImportSave | Self::CloudServer | Self::CloudToken | Self::CloudDevice | Self::CloudSync)
    }

    /// A handheld has no window to leave (fe: nor an iPhone, whose host fills the screen at every launch: the row was a switch that did nothing lasting)
    fn shown(self) -> bool {
        !((HANDHELD || cfg!(target_os = "ios")) && self == Self::Fullscreen)
            && (!matches!(self, Self::TvPhone | Self::CastTv | Self::Portrait) || cfg!(target_os = "ios"))
            && (!matches!(self, Self::InputMode | Self::PadHud | Self::Vibration | Self::SwapAb | Self::PadHpNumbers) || PAD_CONNECTED.load(std::sync::atomic::Ordering::Relaxed)
                // kbm: Controls always on a desktop host (Mouse & keyboard is one of its choices)
                || (self == Self::InputMode && nostalre_resources::platform::desktop_input()))
            // kbm: Interface (New / Classic) on a desktop host only
            && (self != Self::Interface || nostalre_resources::platform::desktop_input())
            && (!matches!(self, Self::ExportSave | Self::ImportSave) || SAVE_DATA.load(std::sync::atomic::Ordering::Relaxed))
            // rs: on a remote server the save is that server's: no Export / Import, no cloud rows but the off line
            && !self.hidden_online(online().is_some())
            // d31: Cloud save when the host has one; its other rows while it is on
            // hf: Frame rate on iOS (Auto / 60 / 30, or Auto / 30 on a 60 Hz screen), and on a faster screen elsewhere
            && (self != Self::FrameRate || cfg!(target_os = "ios") || HIGH_REFRESH.load(std::sync::atomic::Ordering::Relaxed))
            && (self != Self::CloudSave || CLOUD_AVAILABLE.load(std::sync::atomic::Ordering::Relaxed))
            && (self != Self::MoveLab || MOVE_LAB.load(std::sync::atomic::Ordering::Relaxed))
            && (!matches!(self, Self::CloudServer | Self::CloudToken | Self::CloudDevice | Self::CloudSync)
                || (CLOUD_AVAILABLE.load(std::sync::atomic::Ordering::Relaxed) && CLOUD_ON.load(std::sync::atomic::Ordering::Relaxed)))
            // d28: the cursor's snapping is the desktop's (a handheld has no cursor most of the time): its page room
            // goes to Loot and Save data
            && !(nostalre_resources::platform::handheld() && matches!(self, Self::SnapMonster | Self::SnapSkill | Self::SnapItem))
            // mJ: the controller's rows while one is connected; its map on the glass menu only
            && (!matches!(self, Self::ButtonMap | Self::Controls | Self::HoldHotbar | Self::HoldPeek | Self::QuestTrackerPad) || PAD_CONNECTED.load(std::sync::atomic::Ordering::Relaxed))
            // tw: with no controller the page (it describes touch too) is Comfort's last row
            && (self != Self::ControlsTouch || !PAD_CONNECTED.load(std::sync::atomic::Ordering::Relaxed))
            && (self != Self::ButtonMap || frame::glass())
            // fx3 (rv3 T10): other players' rows only online (single player has none)
            && (!self.other_players() || online().is_some())
            // fx2 (rv2 F2): the classic (mouse-era) windows are the desktop's: a phone or the Deck has no HUD row, unless
            // a save already chose Classic (the row is then the way back)
            && (self != Self::Hud || !nostalre_resources::platform::handheld() || HUD_CLASSIC.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// fx3 (rv3 T10): a row about other players (their numbers and cast bars, their trades and invites)
    fn other_players(self) -> bool {
        matches!(self, Self::OtherDamage | Self::OtherCast | Self::RefuseTrade | Self::RefuseParty)
    }

    /// An on/off option's flag; for a name, the flag hides it
    fn flag(self, v: &mut SettingsValues) -> Option<&mut bool> {
        let (g, s) = (&mut v.graphics, &mut v.sound);
        Some(match self {
            Self::Fullscreen => &mut g.fullscreen,
            Self::FilterWorld => &mut g.filter_world,
            Self::FilterEffects => &mut g.filter_effects,
            Self::FilterSprites => &mut g.filter_sprites,
            Self::Upscale => &mut g.sprite_upscale,
            Self::Fog => &mut g.fog,
            Self::SkillEffects => &mut g.show_skill_effects,
            Self::Aura => &mut g.display.show_level_aura,
            Self::NamePlayer => &mut g.display.hide_name_player,
            Self::NameMonster => &mut g.display.hide_name_monster,
            Self::NameNpc => &mut g.display.hide_name_npc,
            Self::OtherDamage => &mut g.display.show_other_damage,
            Self::OtherCast => &mut g.display.show_other_cast_bars,
            Self::Clearer => &mut g.accessibility,
            Self::RefuseTrade => &mut g.refuse_trade,
            Self::RefuseParty => &mut g.refuse_party_invite,
            Self::SnapMonster => &mut g.snap.monster_no_skill,
            Self::SnapSkill => &mut g.snap.monster_skill,
            Self::SnapItem => &mut g.snap.item,
            Self::Stereo => &mut s.stereo,
            Self::Background => &mut s.play_when_unfocused,
            Self::Vibration => &mut v.pad_haptics,
            Self::SwapAb => &mut v.pad_swap_ab,
            Self::PadHpNumbers => &mut v.pad_hp_numbers,
            Self::AutoLoot => &mut v.auto_loot,
            Self::CameraSettle => &mut v.camera_settle,
            Self::HitStop => &mut v.combat_feel.hit_stop,
            Self::BossWarning => &mut v.combat_feel.boss_warning,
            Self::LootBeam => &mut v.combat_feel.loot_beam,
            Self::JunkMaterials => &mut v.junk_rules.materials,
            Self::JunkUnwearable => &mut v.junk_rules.unwearable,
            Self::FpsOverlay => &mut v.fps_overlay,
            Self::Shake | Self::Haptics | Self::LootFilter => return None,
            Self::Scale | Self::Hud | Self::Music | Self::Effects | Self::InputMode | Self::Interface | Self::PadHud | Self::TvPhone | Self::Portrait | Self::FrameRate | Self::RenderScale | Self::ExportSave | Self::ImportSave | Self::BagSort | Self::PhotoMode | Self::CastTv | Self::QuestTracker | Self::StickMode | Self::TargetPanel | Self::QuestTrackerPad | Self::MoveLab => return None,
            Self::ScreenFilter => &mut v.comfort.screen_filter,
            Self::ChillAttack => &mut v.comfort.chill_attack,
            Self::MapFog => &mut v.comfort.map_fog,
            Self::Coordinates => &mut v.comfort.coordinates,
            Self::ReduceMotion => &mut v.comfort.reduce_motion,
            Self::AutoHp => &mut v.auto_potion.hp,
            Self::AutoSp => &mut v.auto_potion.sp,
            Self::AutoHpBelow | Self::AutoSpBelow => return None,
            Self::TextSize | Self::Palette | Self::ButtonMap | Self::Controls | Self::ControlsTouch | Self::HoldHotbar | Self::HoldPeek => return None,
            Self::CloudSave => return v.cloud.as_mut().map(|c| &mut c.enabled),
            Self::CloudServer | Self::CloudToken | Self::CloudDevice | Self::CloudSync => return None,
            Self::LooksPreset | Self::Lighting | Self::Bloom | Self::Grade | Self::Shadows | Self::SpriteEdges => return None,
        })
    }

    /// A slider tapped or dragged to `to` percent (a volume, au: a threshold); true when it changed
    fn slide(self, v: &mut SettingsValues, to: u32) -> bool {
        if let Some((volume, on)) = self.volume(v) {
            let old = percent(*volume, *on);
            set_volume(volume, on, to);
            return old != to;
        }
        if let Some(at) = self.threshold(v) {
            let new = (to.min(100) as u8).clamp(BELOW_MIN, BELOW_MAX);
            return std::mem::replace(at, new) != new;
        }
        false
    }

    fn hides(self) -> bool {
        matches!(self, Self::NamePlayer | Self::NameMonster | Self::NameNpc)
    }

    /// A volume and whether it plays
    fn volume(self, v: &mut SettingsValues) -> Option<(&mut f32, &mut bool)> {
        let s = &mut v.sound;
        match self {
            Self::Music => Some((&mut s.bgm_volume, &mut s.bgm_enabled)),
            Self::Effects => Some((&mut s.sfx_volume, &mut s.sfx_enabled)),
            _ => None,
        }
    }

    /// au: a threshold slider's percent (5 to 95)
    fn threshold(self, v: &mut SettingsValues) -> Option<&mut u8> {
        match self {
            Self::AutoHpBelow => Some(&mut v.auto_potion.hp_below),
            Self::AutoSpBelow => Some(&mut v.auto_potion.sp_below),
            _ => None,
        }
    }

    fn shown_value(self, v: &mut SettingsValues) -> Shown {
        // rs: on a remote server: off, and why (the hint)
        if self == Self::CloudSave && online().is_some() {
            return Shown::Text("Off online".into());
        }
        if let Some(flag) = self.flag(v) {
            return Shown::Toggle(*flag != self.hides());
        }
        if let Some(at) = self.threshold(v) {
            return Shown::Slider(u32::from((*at).clamp(BELOW_MIN, BELOW_MAX)));
        }
        if let Some((volume, on)) = self.volume(v) {
            return Shown::Slider(percent(*volume, *on));
        }
        match self {
            Self::CloudServer | Self::CloudDevice => {
                return Shown::Text(cloud_text(v, self).map(|t| t.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "—".into()));
            }
            Self::CloudToken => return Shown::Text(masked(cloud_text(v, self).map_or("", |t| t.as_str()))),
            Self::CloudSync => return Shown::Status(cloud_status()),
            Self::ExportSave => return Shown::Action("Export"),
            Self::ImportSave => return Shown::Action("Import"),
            Self::PhotoMode => return Shown::Action("Open"),
            Self::CastTv => return Shown::Action("AirPlay"),
            Self::LooksPreset => {
                return Shown::Choice(v.graphics.looks.preset().map_or("Custom", |i| LOOKS_LEVELS[i as usize]));
            }
            Self::SpriteEdges => {
                return Shown::Choice(if v.graphics.looks.sprite_edges > 0 { "Smooth" } else { "Off" });
            }
            Self::ButtonMap => return Shown::Action(if v.comfort.pad_map() == nostalre_game::comfort::IDENTITY { "Edit" } else { "Edited" }),
            Self::Controls | Self::ControlsTouch => return Shown::Action("View"),
            _ => {}
        }
        if let Some((level, _)) = self.looks_level(v) {
            return Shown::Choice(LOOKS_LEVELS[(*level as usize).min(2)]);
        }
        Shown::Choice(match self {
            Self::Hud => hud_label(v.hud),
            Self::InputMode => input_label(v.input_mode),
            Self::Interface => if v.classic_interface { "Classic" } else { "New" },
            Self::PadHud => if v.pad_bar { "Bottom bar" } else { "Clusters" },
            Self::TvPhone => TV_PHONE_LABELS[(v.tv_phone as usize).min(2)],
            Self::Portrait => if v.portrait_off { "Off" } else { "DS split" },
            Self::FrameRate => frame_caps()[frame_cap_index(v.frame_cap)].1,
            Self::RenderScale => RENDER_SCALES[render_scale_index(v.render_scale)].1,
            Self::BagSort => BAG_SORT_LABELS[(v.bag_sort as usize).min(BAG_SORT_LABELS.len() - 1)],
            Self::QuestTracker => TRACKER_LABELS[(v.quest_tracker as usize).min(TRACKER_LABELS.len() - 1)],
            Self::StickMode => if v.stick_free_angle { "Free angle" } else { "8-way" },
            Self::TargetPanel => if v.target_panel_clear { "Clear" } else { "Frosted" },
            Self::QuestTrackerPad => TRACKER_PAD_LABELS[(v.quest_tracker_pad as usize).min(3)],
            Self::MoveLab if !lab_full() => if v.move_lab == Some(0) { "Classic" } else { "Modern" },
            Self::MoveLab => LAB_LABELS[(v.move_lab.unwrap_or(0) as usize).min(3)],
            Self::Shake => SHAKE_LABELS[(v.combat_feel.shake as usize).min(SHAKE_LABELS.len() - 1)],
            Self::Haptics => HAPTIC_LABELS[(v.combat_feel.haptics as usize).min(HAPTIC_LABELS.len() - 1)],
            Self::LootFilter => LOOT_FILTER_LABELS[(v.combat_feel.loot_filter as usize).min(LOOT_FILTER_LABELS.len() - 1)],
            Self::TextSize => TEXT_SIZE_LABELS[(v.comfort.text_size as usize).min(3)],
            Self::Palette => PALETTE_LABELS[(v.comfort.palette as usize).min(3)],
            Self::HoldHotbar => if v.comfort.toggles(HoldAction::HotbarSet) { "Toggle" } else { "Hold" },
            Self::HoldPeek => if v.comfort.toggles(HoldAction::QuestPeek) { "Toggle" } else { "Hold" },
            _ => UI_SCALE_LABELS[ui_scale_index(v.graphics.ui_scale)],
        })
    }

    /// True when the value changed
    fn change(self, v: &mut SettingsValues, how: Change) -> bool {
        // rs: the cloud save does not change on a remote server
        if self == Self::CloudSave && online().is_some() {
            return false;
        }
        let hides = self.hides();
        if let Some(flag) = self.flag(v) {
            let old = *flag;
            *flag = match how {
                Change::Prev => hides,
                Change::Next => !hides,
                Change::Flip => !old,
            };
            return *flag != old;
        }
        if let Some((volume, on)) = self.volume(v) {
            return step_volume(volume, on, how);
        }
        if let Some(at) = self.threshold(v) {
            let old = (*at).clamp(BELOW_MIN, BELOW_MAX);
            *at = match how {
                Change::Prev => old.saturating_sub(BELOW_STEP).max(BELOW_MIN),
                Change::Next => (old + BELOW_STEP).min(BELOW_MAX),
                Change::Flip => return false,
            };
            return *at != old;
        }
        match self {
            // d28: actions, not values: any press runs them
            Self::ExportSave | Self::ImportSave | Self::PhotoMode | Self::CastTv | Self::CloudSync => true,
            // d31: edited in place (options_glass), not stepped
            Self::CloudServer | Self::CloudToken | Self::CloudDevice => false,
            // mK: a preset sets every look; from Custom, Prev goes to Low and Next to High
            Self::LooksPreset => {
                let old = v.graphics.looks;
                let new = match (how, old.preset()) {
                    (Change::Prev, Some(i)) => i.saturating_sub(1),
                    (Change::Next, Some(i)) => (i + 1).min(2),
                    (Change::Flip, Some(i)) => (i + 1) % 3,
                    (Change::Prev, None) => 1,
                    (Change::Next | Change::Flip, None) => 2,
                };
                v.graphics.looks = nostalre_game::display::LOOKS_PRESETS[new as usize];
                v.graphics.looks != old
            }
            Self::Lighting | Self::Bloom | Self::Grade | Self::Shadows | Self::SpriteEdges => {
                let Some((level, top)) = self.looks_level(v) else { return false };
                let old = (*level).min(top);
                *level = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(top),
                    Change::Flip => (old + 1) % (top + 1),
                };
                *level != old
            }
            // mJ: opens the map (options_glass), changes nothing itself
            Self::ButtonMap | Self::Controls | Self::ControlsTouch => false,
            Self::TextSize | Self::Palette => {
                let field = if self == Self::TextSize { &mut v.comfort.text_size } else { &mut v.comfort.palette };
                let old = (*field).min(3);
                *field = step4(old, how);
                *field != old
            }
            Self::HoldHotbar | Self::HoldPeek => {
                let action = if self == Self::HoldHotbar { HoldAction::HotbarSet } else { HoldAction::QuestPeek };
                let old = v.comfort.toggles(action);
                let new = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.comfort.set_toggle(action, new);
                new != old
            }
            Self::BagSort => {
                let n = BAG_SORT_LABELS.len() as u8;
                let old = v.bag_sort.min(n - 1);
                v.bag_sort = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(n - 1),
                    Change::Flip => (old + 1) % n,
                };
                v.bag_sort != old
            }
            Self::MoveLab => {
                let Some(old) = v.move_lab else { return false };
                // d38: outside the lab, two ways: Modern (3) and Classic (0)
                let new = if !lab_full() {
                    if old == 0 { 3 } else { 0 }
                } else {
                    match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(3),
                    Change::Flip => (old + 1) % 4,
                    }
                };
                v.move_lab = Some(new);
                new != old
            }
            Self::Shake | Self::Haptics | Self::LootFilter => {
                let f = &mut v.combat_feel;
                let (value, n) = match self {
                    Self::Shake => (&mut f.shake, SHAKE_LABELS.len() as u8),
                    Self::Haptics => (&mut f.haptics, HAPTIC_LABELS.len() as u8),
                    _ => (&mut f.loot_filter, LOOT_FILTER_LABELS.len() as u8),
                };
                let old = (*value).min(n - 1);
                *value = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(n - 1),
                    Change::Flip => (old + 1) % n,
                };
                *value != old
            }
            Self::QuestTrackerPad => {
                let old = v.quest_tracker_pad.min(3);
                v.quest_tracker_pad = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(3),
                    Change::Flip => (old + 1) % 4,
                };
                v.quest_tracker_pad != old
            }
            // hf: Auto / 60 / 30; the old flag kept as before (on at 60 or 30), for a build without Frame rate's cap
            Self::FrameRate => {
                let caps = frame_caps();
                let i = frame_cap_index(v.frame_cap);
                let n = caps.len();
                let new = match how {
                    Change::Prev => i.saturating_sub(1),
                    Change::Next => (i + 1).min(n - 1),
                    Change::Flip => (i + 1) % n,
                };
                let old = v.frame_cap;
                v.frame_cap = caps[new].0;
                // the old flag (d55 reads only it): on unless 120
                v.frame_rate_60 = v.frame_cap != 120;
                v.frame_cap != old
            }
            Self::RenderScale => {
                let i = render_scale_index(v.render_scale);
                let n = RENDER_SCALES.len();
                let new = match how {
                    Change::Prev => i.saturating_sub(1),
                    Change::Next => (i + 1).min(n - 1),
                    Change::Flip => (i + 1) % n,
                };
                v.render_scale = RENDER_SCALES[new].0;
                new != i
            }
            Self::Portrait => {
                let old = v.portrait_off;
                v.portrait_off = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.portrait_off != old
            }
            Self::TargetPanel => {
                let old = v.target_panel_clear;
                v.target_panel_clear = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.target_panel_clear != old
            }
            Self::StickMode => {
                let old = v.stick_free_angle;
                v.stick_free_angle = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.stick_free_angle != old
            }
            Self::QuestTracker => {
                let n = TRACKER_LABELS.len() as u8;
                let old = v.quest_tracker.min(n - 1);
                v.quest_tracker = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(n - 1),
                    Change::Flip => (old + 1) % n,
                };
                v.quest_tracker != old
            }
            Self::Hud => {
                let old = v.hud;
                v.hud = match (how, old) {
                    (Change::Prev, _) | (Change::Flip, HudLayout::Classic) => HudLayout::Modern,
                    (Change::Next, _) | (Change::Flip, HudLayout::Modern) => HudLayout::Classic,
                };
                v.hud != old
            }
            Self::TvPhone => {
                let old = v.tv_phone.min(2);
                v.tv_phone = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(2),
                    Change::Flip => (old + 1) % 3,
                };
                v.tv_phone != old
            }
            Self::PadHud => {
                let old = v.pad_bar;
                v.pad_bar = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.pad_bar != old
            }
            Self::Interface => {
                let old = v.classic_interface;
                v.classic_interface = match how {
                    Change::Prev => false,
                    Change::Next => true,
                    Change::Flip => !old,
                };
                v.classic_interface != old
            }
            Self::InputMode => {
                // kbm: Mouse & keyboard on a desktop host
                const ORDER: [InputMode; 3] = [InputMode::Automatic, InputMode::Touch, InputMode::Controller];
                const DESKTOP: [InputMode; 4] =
                    [InputMode::Automatic, InputMode::MouseKeyboard, InputMode::Controller, InputMode::Touch];
                let order: &[InputMode] = if nostalre_resources::platform::desktop_input() { &DESKTOP } else { &ORDER };
                let old = v.input_mode;
                let at = order.iter().position(|&m| m == old).unwrap_or(0);
                let new = match how {
                    Change::Prev => at.saturating_sub(1),
                    Change::Next => (at + 1).min(order.len() - 1),
                    Change::Flip => (at + 1) % order.len(),
                };
                v.input_mode = order[new];
                v.input_mode != old
            }
            _ => {
                let old = ui_scale_index(v.graphics.ui_scale);
                let last = UI_SCALE_OPTIONS.len() - 1;
                let new = match how {
                    Change::Prev => old.saturating_sub(1),
                    Change::Next => (old + 1).min(last),
                    Change::Flip => (old + 1) % UI_SCALE_OPTIONS.len(),
                };
                let scale = UI_SCALE_OPTIONS[new] as f32;
                std::mem::replace(&mut v.graphics.ui_scale, scale) != scale
            }
        }
    }

    /// Back to `defaults`' value; true when that changed it
    fn reset(self, v: &mut SettingsValues, defaults: &mut SettingsValues) -> bool {
        if let (Some(flag), Some(&mut default)) = (self.flag(v), self.flag(defaults)) {
            return std::mem::replace(flag, default) != default;
        }
        if let (Some((volume, on)), Some((dv, don))) = (self.volume(v), self.volume(defaults)) {
            let changed = *volume != *dv || *on != *don;
            (*volume, *on) = (*dv, *don);
            return changed;
        }
        if let (Some(at), Some(&mut default)) = (self.threshold(v), self.threshold(defaults)) {
            return std::mem::replace(at, default) != default;
        }
        match self {
            Self::Hud => std::mem::replace(&mut v.hud, defaults.hud) != defaults.hud,
            Self::InputMode => std::mem::replace(&mut v.input_mode, defaults.input_mode) != defaults.input_mode,
            Self::Interface => std::mem::replace(&mut v.classic_interface, defaults.classic_interface) != defaults.classic_interface,
            Self::PadHud => std::mem::replace(&mut v.pad_bar, defaults.pad_bar) != defaults.pad_bar,
            Self::TvPhone => std::mem::replace(&mut v.tv_phone, defaults.tv_phone) != defaults.tv_phone,
            Self::Portrait => std::mem::replace(&mut v.portrait_off, defaults.portrait_off) != defaults.portrait_off,
            Self::FrameRate => {
                v.frame_rate_60 = defaults.frame_rate_60;
                std::mem::replace(&mut v.frame_cap, defaults.frame_cap) != defaults.frame_cap
            }
            Self::RenderScale => std::mem::replace(&mut v.render_scale, defaults.render_scale) != defaults.render_scale,
            Self::ExportSave | Self::ImportSave | Self::PhotoMode | Self::CastTv => false,
            Self::CloudSave | Self::CloudServer | Self::CloudToken | Self::CloudDevice | Self::CloudSync => false,
            Self::BagSort => std::mem::replace(&mut v.bag_sort, defaults.bag_sort) != defaults.bag_sort,
            Self::QuestTracker => std::mem::replace(&mut v.quest_tracker, defaults.quest_tracker) != defaults.quest_tracker,
            Self::MoveLab => false,
            Self::LooksPreset => std::mem::replace(&mut v.graphics.looks, defaults.graphics.looks) != defaults.graphics.looks,
            Self::Lighting | Self::Bloom | Self::Grade | Self::Shadows | Self::SpriteEdges => {
                let Some((&mut default, _)) = self.looks_level(defaults) else { return false };
                let Some((level, _)) = self.looks_level(v) else { return false };
                std::mem::replace(level, default) != default
            }
            Self::QuestTrackerPad => std::mem::replace(&mut v.quest_tracker_pad, defaults.quest_tracker_pad) != defaults.quest_tracker_pad,
            Self::StickMode => std::mem::replace(&mut v.stick_free_angle, defaults.stick_free_angle) != defaults.stick_free_angle,
            Self::TargetPanel => std::mem::replace(&mut v.target_panel_clear, defaults.target_panel_clear) != defaults.target_panel_clear,
            Self::TextSize => std::mem::replace(&mut v.comfort.text_size, defaults.comfort.text_size) != defaults.comfort.text_size,
            Self::Palette => std::mem::replace(&mut v.comfort.palette, defaults.comfort.palette) != defaults.comfort.palette,
            Self::ButtonMap => std::mem::replace(&mut v.comfort.pad_map, defaults.comfort.pad_map) != defaults.comfort.pad_map,
            Self::Controls | Self::ControlsTouch => false,
            Self::HoldHotbar | Self::HoldPeek => {
                let action = if self == Self::HoldHotbar { HoldAction::HotbarSet } else { HoldAction::QuestPeek };
                let (old, default) = (v.comfort.toggles(action), defaults.comfort.toggles(action));
                v.comfort.set_toggle(action, default);
                old != default
            }
            _ => {
                let scale = defaults.graphics.ui_scale;
                std::mem::replace(&mut v.graphics.ui_scale, scale) != scale
            }
        }
    }
}

/// mJ: one of four steps moved (stopping at the ends; Enter goes round)
fn step4(old: u8, how: Change) -> u8 {
    match how {
        Change::Prev => old.saturating_sub(1),
        Change::Next => (old + 1).min(3),
        Change::Flip => (old + 1) % 4,
    }
}

/// A volume as the slider shows it: 0 to 100, 0 while it does not play
fn percent(volume: f32, on: bool) -> u32 {
    if on {
        (volume.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    }
}

/// The slider at `percent`: at 0 the sound is off, above it on
fn set_volume(volume: &mut f32, on: &mut bool, percent: u32) {
    *volume = percent as f32 / 100.0;
    *on = percent > 0;
}

/// Left or right on a volume, onto the steps (29 goes to 25 or 30). One muted elsewhere comes back at its own
/// level on the first step up; true when it changed
fn step_volume(volume: &mut f32, on: &mut bool, how: Change) -> bool {
    let old = percent(*volume, *on);
    if how == Change::Next && !*on && *volume > 0.0 {
        *on = true;
        return true;
    }
    let new = match how {
        Change::Prev => old.saturating_sub(1) / VOLUME_STEP * VOLUME_STEP,
        Change::Next => ((old / VOLUME_STEP + 1) * VOLUME_STEP).min(100),
        Change::Flip => return false,
    };
    set_volume(volume, on, new);
    new != old
}

fn hud_label(hud: HudLayout) -> &'static str {
    match hud {
        HudLayout::Modern => "Frameless",
        HudLayout::Classic => "Classic",
    }
}

#[derive(Debug, PartialEq)]
enum Shown {
    Toggle(bool),
    Choice(&'static str),
    Slider(u32),
    /// d30: an action (Export, Import, Photo mode): a plain button, no arrows
    Action(&'static str),
    /// d31: a text (the cloud's server, token, device name), edited in place
    Text(String),
    /// d31: Sync now: the last sync's status beside a Sync button
    Status(String),
}

enum Entry {
    Section(&'static str),
    Opt(Opt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Display,
    Graphics,
    OnScreen,
    Gameplay,
    Sound,
    /// mJ: accessibility and comfort
    Comfort,
    Keys,
    ChatLines,
}

const PAGES: [Page; 8] = [
    Page::Display,
    Page::Graphics,
    Page::OnScreen,
    Page::Gameplay,
    Page::Sound,
    Page::Comfort,
    Page::Keys,
    Page::ChatLines,
];

/// fx3 (rv3 T9): a hardware keyboard was used (a key pressed while the on-screen keyboard was down; the client says)
static KEYBOARD_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// fx3: the client saw a hardware keyboard's key: Settings shows its Keys and Chat lines pages
pub fn set_keyboard_seen() {
    KEYBOARD_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// fx3 (rv3 T9): the pages Settings shows: Keys and Chat lines (Alt+1 lines) are a keyboard's, so a phone or a
/// controller without one does not see them; the desktop always does
fn shown_pages() -> Vec<Page> {
    pages_for(!nostalre_resources::platform::handheld() || KEYBOARD_SEEN.load(std::sync::atomic::Ordering::Relaxed))
}

fn pages_for(keyboard: bool) -> Vec<Page> {
    PAGES.iter().copied().filter(|p| keyboard || !matches!(p, Page::Keys | Page::ChatLines)).collect()
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Graphics => "Graphics",
            Self::OnScreen => "On screen",
            Self::Gameplay => "Gameplay",
            Self::Sound => "Sound",
            Self::Comfort => "Comfort",
            Self::Keys => "Keys",
            Self::ChatLines => "Chat lines",
        }
    }

    fn entries(self) -> &'static [Entry] {
        use Entry::{Opt as O, Section as S};
        match self {
            // ux: Frame rate on Graphics only; the controller's rows on Comfort; the cloud and the save files in Data
            Self::Display => &[
                S("Screen"),
                O(Opt::Fullscreen),
                O(Opt::Scale),
                O(Opt::Hud),
                // kbm: a desktop host's New / Classic (hidden elsewhere: nothing below moves on iOS)
                O(Opt::Interface),
                O(Opt::QuestTracker),
                O(Opt::TargetPanel),
                O(Opt::Portrait),
                O(Opt::TvPhone),
                O(Opt::CastTv),
                O(Opt::PhotoMode),
                S("Movement"),
                O(Opt::MoveLab),
                O(Opt::StickMode),
                O(Opt::CameraSettle),
                S("Data"),
                O(Opt::CloudSave),
                O(Opt::CloudServer),
                O(Opt::CloudToken),
                O(Opt::CloudDevice),
                O(Opt::CloudSync),
                O(Opt::ExportSave),
                O(Opt::ImportSave),
            ],
            Self::Graphics => &[
                S("Smoothing"),
                O(Opt::FilterWorld),
                O(Opt::FilterEffects),
                O(Opt::FilterSprites),
                O(Opt::Upscale),
                S("World"),
                O(Opt::Fog),
                O(Opt::SkillEffects),
                O(Opt::Aura),
                // mK
                S("Looks"),
                O(Opt::LooksPreset),
                O(Opt::Lighting),
                O(Opt::Bloom),
                O(Opt::Grade),
                O(Opt::Shadows),
                O(Opt::SpriteEdges),
                // hf: what the frame costs
                S("Performance"),
                O(Opt::FrameRate),
                O(Opt::RenderScale),
                O(Opt::FpsOverlay),
            ],
            Self::OnScreen => &[
                S("Names"),
                O(Opt::NamePlayer),
                O(Opt::NameMonster),
                O(Opt::NameNpc),
                O(Opt::Clearer),
                S("Other players"),
                O(Opt::OtherDamage),
                O(Opt::OtherCast),
                // d31: from Gameplay (its room went to Cloud save)
                S("Auto-refuse"),
                O(Opt::RefuseTrade),
                O(Opt::RefuseParty),
            ],
            Self::Gameplay => &[
                S("Combat feel"),
                O(Opt::HitStop),
                O(Opt::Shake),
                O(Opt::Haptics),
                O(Opt::BossWarning),
                // au
                S("Auto-potion"),
                O(Opt::AutoHp),
                O(Opt::AutoHpBelow),
                O(Opt::AutoSp),
                O(Opt::AutoSpBelow),
                S("Loot and bag"),
                O(Opt::AutoLoot),
                O(Opt::LootFilter),
                O(Opt::LootBeam),
                O(Opt::BagSort),
                O(Opt::JunkMaterials),
                O(Opt::JunkUnwearable),
                S("Cursor snap"),
                O(Opt::SnapMonster),
                O(Opt::SnapSkill),
                O(Opt::SnapItem),
            ],
            Self::Sound => &[
                S("Volume"),
                O(Opt::Music),
                O(Opt::Effects),
                S("Output"),
                O(Opt::Stereo),
                O(Opt::Background),
            ],
            // mJ: a new comfort option goes in one of these sections (or a new one): its row, label, help and value
            // come from `Opt`, and its change is sent with the others of `Group::Comfort`
            Self::Comfort => &[
                S("Text"),
                O(Opt::TextSize),
                O(Opt::ReduceMotion),
                S("Colours"),
                O(Opt::Palette),
                O(Opt::ScreenFilter),
                // ux: every controller row here, shown while one is connected (ButtonMap, LT and L3 first, where
                // they were: sim scripts tap them by row)
                S("Controller"),
                O(Opt::ButtonMap),
                O(Opt::HoldHotbar),
                O(Opt::HoldPeek),
                O(Opt::InputMode),
                O(Opt::QuestTrackerPad),
                O(Opt::SwapAb),
                // ul: Vibration merged into Gameplay › Haptics (one row: Off turns the phone and the controller off)
                O(Opt::PadHpNumbers),
                // cl: the layout's diagram (last: the rows above keep their places for the sim scripts)
                O(Opt::Controls),
                S("Combat"),
                O(Opt::ChillAttack),
                S("Map"),
                O(Opt::MapFog),
                O(Opt::Coordinates),
                // tw: the Controls page with no controller (last: nothing above moves)
                S("Controls"),
                O(Opt::ControlsTouch),
            ],
            Self::Keys | Self::ChatLines => &[],
        }
    }

    /// The options a player can pick, in order
    fn opts(self) -> impl Iterator<Item = Opt> {
        self.entries().iter().filter_map(|e| match e {
            Entry::Opt(o) if o.shown() => Some(*o),
            _ => None,
        })
    }
}

/// The section heading at `n` has an option shown under it
fn section_shown(entries: &[Entry], n: usize) -> bool {
    entries[n + 1..]
        .iter()
        .take_while(|e| matches!(e, Entry::Opt(_)))
        .any(|e| matches!(e, Entry::Opt(o) if o.shown()))
}

/// d20: a step in a two-wide grid of `len` (row-major): up/down a row, left/right across, wrapping at the ends
fn grid_step(keys: &Keys, picked: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let p = picked.min(len - 1);
    if keys.down {
        if p + 2 < len { p + 2 } else { p % 2 }
    } else if keys.up {
        if p >= 2 { p - 2 } else { let last_row = (len - 1) - (len - 1) % 2; (last_row + p % 2).min(len - 1) }
    } else if keys.right && p % 2 == 0 && p + 1 < len {
        p + 1
    } else if keys.left && p % 2 == 1 {
        p - 1
    } else {
        p
    }
}

/// An action as the menu names it: its commands' names, not the classic windows'
fn key_name(action: HotkeyAction) -> &'static str {
    match action {
        HotkeyAction::ToggleInventory => "Items",
        HotkeyAction::ToggleShortcutList => "Chat lines",
        // fx3 (rv3 T1-T6): the glossary's names
        HotkeyAction::ToggleEquipment => "Gear",
        HotkeyAction::ToggleEquipmentProperties => "Gear attributes",
        HotkeyAction::ToggleStatus => "Character",
        HotkeyAction::ToggleBasicInfo => "Basic info",
        HotkeyAction::ToggleChatRoomCreate => "Chat room",
        HotkeyAction::MercenaryFollow => "Mercenary follow",
        HotkeyAction::ToggleWorldMap => "Map",
        HotkeyAction::ToggleServerRules => "Game rules",
        HotkeyAction::ToggleEmotion => "Emotions",
        HotkeyAction::ToggleQuest => "Quests",
        _ => action.label(),
    }
}

/// A binding as the menu writes it: `Alt+E`, a dash for none
fn chord_label(chord: Option<&KeyChord>) -> String {
    chord.map_or_else(|| "—".to_string(), KeyChord::short_display)
}

struct Loaded {
    now: SettingsValues,
    defaults: SettingsValues,
    /// Each action's key as the Keys page writes it, in `HotkeyAction::ALL`'s order
    key_labels: Vec<String>,
}

impl Loaded {
    fn new(mut now: SettingsValues, defaults: SettingsValues) -> Self {
        now.chat_lines.resize(SLOT_COUNT, String::new());
        let mut loaded = Self {
            now,
            defaults,
            key_labels: Vec::new(),
        };
        loaded.label_keys();
        loaded
    }

    fn label_keys(&mut self) {
        let keys = &self.now.keys;
        self.key_labels = HotkeyAction::ALL
            .iter()
            .map(|a| chord_label(keys.get(*a)))
            .collect();
    }
}

#[derive(Default)]
pub(super) struct Settings {
    page: Page,
    picked: usize,
    /// Read from the client each time the screen opens
    values: Option<Box<Loaded>>,
    /// The action whose new key the next press is
    capturing: Option<HotkeyAction>,
    /// The picked chat line, being typed (d31: or the cloud row in `edit_opt`)
    editing: Option<TextInput>,
    /// d31: the cloud text row being typed
    edit_opt: Option<Opt>,
    /// What the last key press did, said in the help line until the next move
    note: Option<String>,
    /// iOS: the first row in sight on a page longer than the sheet (Keys, Chat Lines)
    glass_offset: usize,
    /// pI-3: the glass sheet is upright (one column of sections)
    narrow: bool,
    /// mJ: Comfort's controller map is open (its rows instead of the page's)
    remapping: bool,
    /// cl: the Controls page (the layout's diagram) is up
    controls: bool,
    /// mJ: the map's picked function
    remap_picked: usize,
    /// mJ: the function whose new button the controller's next press is
    pad_capture: Option<usize>,
    /// fx2 (rv2 F30): when a stepped interface scale is sent (the UI clock), 0 when none waits
    scale_due: u64,
    /// fx2 (rv2 F30): the waiting scale's event when the screen was left before it went
    flushed: Option<GameEvent>,
}

/// fx2 (rv2 F30): how long the interface scale waits after its last step before it applies (ms)
const SCALE_SETTLE_MS: u64 = 600;

/// fx2 (rv2 F30): a change of the interface scale alone waits for the steps to pause; any other graphics change goes
/// at once (and takes the scale with it)
fn scale_waits(changed: &[Opt]) -> bool {
    !changed.is_empty() && changed.iter().all(|o| *o == Opt::Scale)
}

impl Settings {
    /// The screen is open without the client's values
    pub fn needs_values(&self) -> bool {
        self.values.is_none()
    }

    pub fn set_values(&mut self, now: SettingsValues, defaults: SettingsValues) {
        HUD_CLASSIC.store(now.hud == HudLayout::Classic, std::sync::atomic::Ordering::Relaxed);
        MOVE_LAB.store(now.move_lab.is_some(), std::sync::atomic::Ordering::Relaxed);
        MOVE_LAB_FULL.store(now.move_lab_full, std::sync::atomic::Ordering::Relaxed);
        CLOUD_ON.store(now.cloud.as_ref().is_some_and(|c| c.enabled), std::sync::atomic::Ordering::Relaxed);
        self.values = Some(Box::new(Loaded::new(now, defaults)));
    }

    /// fx2 (rv2 F30): the scale change left waiting when the screen closed
    pub fn take_flushed(&mut self) -> Option<GameEvent> {
        self.flushed.take()
    }

    /// The screen closed: values are read again next time, a key or line being changed is dropped
    pub fn leave(&mut self) {
        // fx2 (rv2 F30): a scale still waiting goes now (the menu sends it, `take_flushed`)
        if std::mem::take(&mut self.scale_due) != 0
            && let Some(v) = &self.values
        {
            self.flushed = Some(GameEvent::GraphicsSettingsChanged { settings: v.now.graphics.clone(), persist: true });
        }
        self.values = None;
        self.capturing = None;
        self.editing = None;
        self.edit_opt = None;
        self.note = None;
        self.remapping = false;
        self.controls = false;
        self.pad_capture = None;
    }

    /// d40: B would step back inside the screen (a key being set, a line being typed; mJ: the controller map)
    pub fn in_inner(&self) -> bool {
        self.capturing.is_some() || self.editing.is_some() || self.remapping || self.controls || self.pad_capture.is_some()
    }

    /// Escape: out of a key being set or a line being typed (mJ: a button being set, then the map); false when
    /// there was none
    pub fn back(&mut self) -> bool {
        self.note = None;
        self.edit_opt = None;
        if self.pad_capture.take().is_some() {
            return true;
        }
        if std::mem::take(&mut self.controls) {
            return true;
        }
        if std::mem::take(&mut self.remapping) {
            return true;
        }
        self.capturing.take().is_some() || self.editing.take().is_some()
    }

    /// mJ: the controller map waits for a button: the client gives it the next physical press instead of the game
    pub fn is_capturing_pad(&self) -> bool {
        self.pad_capture.is_some()
    }

    /// mJ: the physical button (`PAD_BUTTON_LABELS`' index) pressed for the function waiting for one; the function
    /// that had it takes the old one
    pub fn capture_pad(&mut self, physical: u8) -> Option<GameEvent> {
        let function = self.pad_capture.take()?;
        let loaded = self.values.as_mut()?;
        let c = &mut loaded.now.comfort;
        let old = c.pad_map()[function];
        let other = c.pad_map().iter().position(|&p| p == physical).filter(|&o| o != function);
        c.assign_pad(function, physical);
        self.note = Some(match other {
            Some(o) => format!(
                "{} is on {} now; {} moved to {}.",
                PAD_BUTTON_LABELS[function],
                PAD_BUTTON_LABELS[physical as usize],
                PAD_BUTTON_LABELS[o],
                PAD_BUTTON_LABELS[old as usize]
            ),
            None => format!("{} is on {} now.", PAD_BUTTON_LABELS[function], PAD_BUTTON_LABELS[physical as usize]),
        });
        Some(GameEvent::ComfortChanged(*c))
    }

    pub fn cancel_capture(&mut self) {
        self.capturing = None;
        self.note = None;
    }

    pub fn is_capturing(&self) -> bool {
        self.capturing.is_some()
    }

    /// A chat line is being typed: the keys are text, not the game's
    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    /// The key pressed for the action waiting for one. One another action had is swapped: that action gets
    /// the old key. A key the game keeps for itself is refused and the page goes on waiting. The client
    /// takes the press away from the rest of the frame (`UiContext::forget_key_press`)
    pub fn capture(&mut self, chord: KeyChord) -> Option<GameEvent> {
        let action = self.capturing?;
        let loaded = self.values.as_mut()?;
        let keys = &mut loaded.now.keys;
        if chord.is_reserved() {
            self.note = Some(format!(
                "{} is the game's own key. Press another.",
                chord.short_display()
            ));
            return None;
        }
        let old = keys.get(action).cloned();
        let taken = keys.conflict(&chord, action);
        self.note = taken.map(|other| match &old {
            Some(old) => format!(
                "{} took {}; {} now has {}.",
                key_name(action),
                chord.short_display(),
                key_name(other),
                old.short_display()
            ),
            None => format!("{} took {}.", key_name(action), chord.short_display()),
        });
        if let (Some(other), Some(old)) = (taken, old) {
            keys.set(other, old);
        }
        keys.set(action, chord);
        let event = GameEvent::KeyBindingsChanged(Box::new(keys.clone()));
        loaded.label_keys();
        self.capturing = None;
        Some(event)
    }

    pub fn footer(&self) -> (String, Vec<Hint>) {
        let action = |label| Hint::tap("Enter", label, Key::Enter);
        // mJ: the controller map
        if let Some(function) = self.pad_capture {
            let help = format!("Press the button for {}. Tap Cancel to keep it.", PAD_BUTTON_LABELS[function]);
            return (help, vec![Hint::CANCEL]);
        }
        if self.controls {
            return ("The controller's layout. Back returns to Comfort.".to_string(), vec![Hint::BACK]);
        }
        if self.remapping {
            let help = format!(
                "{}: Enter, then press the controller button to put it on. Back returns to Comfort.",
                PAD_BUTTON_LABELS[self.remap_picked.min(PAD_BUTTONS - 1)]
            );
            return (self.note.clone().unwrap_or(help), vec![Hint::MOVE, action("change"), Hint::tap("Del", "reset setting", Key::Remove), Hint::BACK]);
        }
        if let Some(waiting) = self.capturing {
            let keeps = self
                .values
                .as_ref()
                .map(|v| chord_label(v.now.keys.get(waiting)));
            let help = self.note.clone().unwrap_or_else(|| {
                format!(
                    "Press the new key for {}. Escape keeps {}.",
                    key_name(waiting),
                    keeps.unwrap_or_default()
                )
            });
            return (help, vec![Hint::CANCEL]);
        }
        if self.editing.is_some() {
            let help = format!("Type {}'s line.", LINE_LABELS[self.picked]);
            return (help, vec![action("keep"), Hint::CANCEL]);
        }
        let (help, verb) = match self.page {
            Page::Keys => {
                let help = HotkeyAction::ALL
                    .get(self.picked)
                    .map(|a| format!("{}: Enter, then press its new key.", key_name(*a)))
                    .unwrap_or_default();
                (help, Some("change"))
            }
            Page::ChatLines => (
                format!("Sent to chat with {}.", LINE_LABELS[self.picked]),
                Some("edit"),
            ),
            page => match page.opts().nth(self.picked) {
                Some(opt) => (opt.help().to_string(), opt.verb()),
                None => (String::new(), None),
            },
        };
        let arrows = match self.page {
            Page::Keys | Page::ChatLines => Hint::MOVE,
            _ => Hint::MOVE_CHANGE,
        };
        let mut hints = vec![arrows, Hint::PAGES];
        hints.extend(verb.map(action));
        hints.extend([Hint::tap("Del", "reset setting", Key::Remove), Hint::BACK]);
        (self.note.clone().unwrap_or(help), hints)
    }

    pub fn build(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        keys: &Keys,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(mut values) = self.values.take() else {
            return;
        };
        // a key being set or a line being typed has the keys to itself: only a tap turns the page
        let busy = self.capturing.is_some() || self.editing.is_some();
        let free = if busy { Keys::default() } else { *keys };
        let pages_w = PAGES_W.min(area.w * 0.3).floor();
        let turned = self.pages(ui, area, pages_w, &free);
        let reset_all = self.reset_row(ui, area, pages_w);
        if let Some(page) = turned {
            // a line being typed is kept, as Enter keeps it
            self.commit_line(&mut values.now, events);
            self.turn_to(page);
        }
        let x = area.x + pages_w + COLUMN_GAP;
        let opts = Rect::new(x, area.y, (area.x + area.w - x).max(0.0), area.h);
        let v = &mut *values;
        match self.page {
            Page::Keys => self.keys_page(ui, opts, &free, reset_all, v, events),
            Page::ChatLines => self.lines_page(ui, opts, &free, keys.enter, reset_all, v, events),
            page => self.options_page(ui, opts, page, &free, reset_all, v, events),
        }
        self.values = Some(values);
    }

    fn turn_to(&mut self, page: Page) {
        if page != self.page {
            self.page = page;
            self.picked = 0;
        }
        self.capturing = None;
        self.editing = None;
        self.note = None;
        self.remapping = false;
        self.controls = false;
        self.pad_capture = None;
    }

    /// The page list, the open one in bold; returns the one turned to by a tap or the page keys
    fn pages(&mut self, ui: &mut UiFrame, area: Rect, w: f32, keys: &Keys) -> Option<Page> {
        let at = PAGES.iter().position(|&p| p == self.page).unwrap_or(0);
        let mut turned = frame::switch_tab(keys, at, PAGES.len(), None);
        for (i, page) in PAGES.iter().enumerate() {
            let rect = Rect::new(area.x, area.y + i as f32 * ROW_H, w, ROW_H);
            let resp = ui.interact(WidgetId(SETTINGS_PAGE_BASE_ID + i as u32), rect);
            let baseline = frame::row_baseline(ui, rect);
            if i == at {
                let size = (ROW_H * 0.32).floor();
                let y = rect.y + ((ROW_H - size) / 2.0).floor();
                style::caret(ui, rect.x + 6.0, y, size, style::ACCENT);
                style::text_bold(ui, rect.x + ROW_TEXT, baseline, page.label(), style::TEXT);
            } else {
                let color = if resp.hovered() {
                    style::TEXT
                } else {
                    style::DIM
                };
                style::text(ui, rect.x + ROW_TEXT, baseline, page.label(), color);
            }
            if resp.clicked() {
                turned = i;
            }
        }
        (turned != at).then_some(PAGES[turned])
    }

    /// "Reset page" under the page list; true when tapped
    fn reset_row(&mut self, ui: &mut UiFrame, area: Rect, w: f32) -> bool {
        let y = area.y + PAGES.len() as f32 * ROW_H + SECTION_GAP;
        style::rule(ui, area.x, y, w);
        let rect = Rect::new(area.x, y + SECTION_GAP, w, ROW_H);
        let resp = ui.interact(SETTINGS_RESET_ID, rect);
        let color = if resp.hovered() {
            style::TEXT
        } else {
            style::DIM
        };
        let baseline = frame::row_baseline(ui, rect);
        style::text(ui, rect.x + ROW_TEXT, baseline, "Reset page", color);
        resp.clicked()
    }

    #[allow(clippy::too_many_arguments)]
    fn options_page(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        page: Page,
        keys: &Keys,
        reset_all: bool,
        loaded: &mut Loaded,
        events: &mut Vec<GameEvent>,
    ) {
        let count = page.opts().count();
        let before = self.picked;
        self.picked = frame::step(keys, self.picked, count);
        if self.picked != before {
            self.note = None;
        }
        let mut changed: Vec<Opt> = Vec::new();
        let Loaded { now, defaults, .. } = loaded;
        if reset_all {
            changed.extend(page.opts().filter(|o| o.reset(now, defaults)));
        }
        if let Some(opt) = page.opts().nth(self.picked) {
            let how = if keys.left {
                Some(Change::Prev)
            } else if keys.right {
                Some(Change::Next)
            } else if keys.enter {
                Some(Change::Flip)
            } else {
                None
            };
            let stepped = how.is_some_and(|how| opt.change(now, how));
            if stepped || (keys.remove && opt.reset(now, defaults)) {
                changed.push(opt);
            }
            if keys.enter && self.editing.is_none() && let Some(text) = cloud_text(now, opt) {
                let mut input = TextInput::new(200, false);
                input.text = text.clone();
                input.move_cursor_to_end();
                self.editing = Some(input);
                self.edit_opt = Some(opt);
                ui.set_focus(super::SETTINGS_FIELD_ID);
            }
        }

        let mut y = area.y;
        let mut index = 0;
        for (n, entry) in page.entries().iter().enumerate() {
            match entry {
                // a section whose options are all hidden (Controller without a controller) is not drawn
                Entry::Section(_) if !section_shown(page.entries(), n) => {}
                Entry::Section(heading) => {
                    if n > 0 {
                        y += SECTION_GAP;
                    }
                    y = frame::section(ui, area.x, y, area.w, heading);
                }
                Entry::Opt(opt) if opt.shown() => {
                    let rect = Rect::new(area.x, y, area.w, ROW_H);
                    let id = WidgetId(ROW_BASE_ID + index as u32);
                    let resp = frame::row(ui, id, rect, index == self.picked);
                    let baseline = frame::row_baseline(ui, rect);
                    style::text(ui, rect.x + ROW_TEXT, baseline, opt.label(), style::TEXT);
                    let tap = value(ui, rect, opt.shown_value(now));
                    if resp.clicked() {
                        self.picked = index;
                        self.note = None;
                        let tap_changed = match tap {
                            Tap::Change(how) => opt.change(now, how),
                            Tap::Volume(to) => opt.slide(now, to),
                            Tap::None => false,
                        };
                        if tap_changed {
                            changed.push(*opt);
                        }
                    }
                    y += ROW_H;
                    index += 1;
                }
                Entry::Opt(_) => {}
            }
        }

        let sent = |g: Group| changed.iter().any(|o| o.group() == g);
        if sent(Group::Graphics) {
            events.push(GameEvent::GraphicsSettingsChanged {
                settings: now.graphics.clone(),
                persist: true,
            });
        }
        if sent(Group::Sound) {
            events.push(GameEvent::SoundSettingsChanged {
                settings: now.sound,
                persist: true,
            });
        }
        if sent(Group::Hud) {
            events.push(GameEvent::HudLayoutChanged { layout: now.hud });
        }
        if sent(Group::Input) {
            events.push(GameEvent::InputModeChanged { mode: now.input_mode });
        }
        if sent(Group::Interface) {
            events.push(GameEvent::InterfaceChanged { classic: now.classic_interface });
        }
        if sent(Group::PadHud) {
            events.push(GameEvent::PadHudChanged { bar: now.pad_bar });
        }
        if sent(Group::Haptics) {
            events.push(GameEvent::PadHapticsChanged { on: now.pad_haptics });
        }
        if sent(Group::Swap) {
            events.push(GameEvent::PadSwapChanged { swap: now.pad_swap_ab });
        }
        if sent(Group::PadHpNumbers) {
            events.push(GameEvent::PadHpNumbersChanged { on: now.pad_hp_numbers });
        }
        if sent(Group::Loot) {
            events.push(GameEvent::AutoLootChanged { on: now.auto_loot });
        }
        if sent(Group::Junk) {
            events.push(GameEvent::JunkRulesChanged { rules: now.junk_rules });
        }
        if sent(Group::CombatFeel) {
            events.push(GameEvent::CombatFeelChanged { feel: now.combat_feel.clone() });
        }
        if sent(Group::AutoPotion) {
            events.push(GameEvent::AutoPotionChanged { settings: now.auto_potion });
        }
        if sent(Group::Sort) {
            events.push(GameEvent::BagSortChanged { sort: now.bag_sort });
        }
        if sent(Group::Tracker) {
            events.push(GameEvent::QuestTrackerModeChanged { mode: now.quest_tracker });
        }
        if changed.contains(&Opt::PhotoMode) {
            events.push(GameEvent::EnterPhotoMode);
        }
        if changed.contains(&Opt::ExportSave) {
            events.push(GameEvent::ExportSave);
        }
        if changed.contains(&Opt::ImportSave) {
            events.push(GameEvent::ImportSave);
        }
        if changed.contains(&Opt::CastTv) {
            events.push(GameEvent::CastToTv);
        }
        if sent(Group::TvPhone) {
            events.push(GameEvent::TvPhoneScreenChanged { mode: now.tv_phone });
        }
        if sent(Group::Portrait) {
            events.push(GameEvent::PortraitLayoutChanged { off: now.portrait_off });
        }
        if sent(Group::FrameRate) {
            events.push(GameEvent::FrameRateChanged { cap_60: now.frame_rate_60, cap: now.frame_cap });
        }
        if sent(Group::Performance) {
            events.push(GameEvent::PerformanceChanged { render_scale: now.render_scale, fps_overlay: now.fps_overlay });
        }
        if sent(Group::Comfort) {
            events.push(GameEvent::ComfortChanged(now.comfort));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn keys_page(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        keys: &Keys,
        reset_all: bool,
        loaded: &mut Loaded,
        events: &mut Vec<GameEvent>,
    ) {
        let all = &HotkeyAction::ALL;
        let per_column = all.len().div_ceil(2);
        let before = self.picked;
        self.picked = frame::step(keys, self.picked, all.len());
        if keys.left || keys.right {
            self.picked = if self.picked < per_column {
                (self.picked + per_column).min(all.len() - 1)
            } else {
                self.picked - per_column
            };
        }
        if self.picked != before {
            self.note = None;
        }
        let Loaded { now, defaults, .. } = &mut *loaded;
        let mut changed = false;
        if reset_all {
            changed = now.keys != defaults.keys;
            now.keys = defaults.keys.clone();
        }
        if keys.enter {
            self.capturing = Some(all[self.picked]);
            self.note = None;
        }
        if keys.remove {
            changed |= reset_key(all[self.picked], now, defaults);
        }
        if changed {
            events.push(GameEvent::KeyBindingsChanged(Box::new(now.keys.clone())));
            loaded.label_keys();
        }

        let y = frame::section(ui, area.x, area.y, area.w, "Keyboard");
        let col_w = ((area.w - COLUMN_GAP) / 2.0).floor();
        for (i, action) in all.iter().enumerate() {
            let (col, row) = (i / per_column, i % per_column);
            let x = area.x + col as f32 * (col_w + COLUMN_GAP);
            let rect = Rect::new(x, y + row as f32 * ROW_H, col_w, ROW_H);
            let id = WidgetId(SETTINGS_KEY_BASE_ID + i as u32);
            let resp = frame::row(ui, id, rect, i == self.picked);
            let baseline = frame::row_baseline(ui, rect);
            style::text(
                ui,
                rect.x + ROW_TEXT,
                baseline,
                key_name(*action),
                style::TEXT,
            );
            let right = rect.x + rect.w - 8.0;
            if self.capturing == Some(*action) {
                style::text_right(ui, right, baseline, "press a key", style::ACCENT);
            } else {
                let label = &loaded.key_labels[i];
                let w = style::key_cap_width(ui, label);
                let top = rect.y + ((ROW_H - style::line(ui)) / 2.0).floor();
                style::key_cap(ui, right - w, top, label);
            }
            if resp.clicked() {
                self.picked = i;
                self.capturing = Some(*action);
                self.note = None;
            }
        }
        let note_y = y + per_column as f32 * ROW_H + SECTION_GAP;
        let pad = style::fit(ui, PAD_NOTE, area.w);
        style::text(ui, area.x, style::baseline(ui, note_y), &pad, style::DIM);
    }

    /// The line being typed into the picked slot, sent; nothing when none is
    fn commit_line(&mut self, now: &mut SettingsValues, events: &mut Vec<GameEvent>) {
        if let Some(opt) = self.edit_opt.take() {
            if let Some(input) = self.editing.take()
                && let Some(text) = cloud_text(now, opt)
                && *text != input.text.trim()
            {
                *text = input.text.trim().to_string();
                if let Some(c) = &now.cloud {
                    events.push(GameEvent::CloudSettingsChanged {
                        enabled: c.enabled,
                        url: c.url.clone(),
                        token: c.token.clone(),
                        device: c.device.clone(),
                    });
                }
            }
            return;
        }
        if let Some(input) = self.editing.take()
            && now.chat_lines[self.picked] != input.text
        {
            now.chat_lines[self.picked] = input.text;
            events.push(GameEvent::ShortcutBindingsChanged(now.chat_lines.clone()));
        }
    }

    /// `commit_tap`: the footer's "keep" was tapped (the menu's keys, which the page does not get while typing)
    #[allow(clippy::too_many_arguments)]
    fn lines_page(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        keys: &Keys,
        commit_tap: bool,
        reset_all: bool,
        loaded: &mut Loaded,
        events: &mut Vec<GameEvent>,
    ) {
        let Loaded { now, defaults, .. } = loaded;
        let mut changed = false;
        if reset_all {
            self.editing = None;
            changed = now.chat_lines != defaults.chat_lines;
            now.chat_lines.clone_from(&defaults.chat_lines);
            now.chat_lines.resize(SLOT_COUNT, String::new());
        }
        // typing: the menu's keys are held back, the field reads the raw ones
        if let Some(input) = &mut self.editing {
            input.process_keys(ui.ctx);
            if ui.ctx.key_enter || commit_tap {
                self.commit_line(now, events);
            }
        } else {
            self.picked = if ui.ctx.pad_labels { grid_step(keys, self.picked, SLOT_COUNT) } else { frame::step(keys, self.picked, SLOT_COUNT) };
            if keys.enter {
                self.edit(&now.chat_lines[self.picked]);
            }
            if keys.remove {
                let default = defaults.chat_lines.get(self.picked).cloned();
                let default = default.unwrap_or_default();
                changed |= std::mem::replace(&mut now.chat_lines[self.picked], default)
                    != now.chat_lines[self.picked];
            }
        }

        let y = frame::section(ui, area.x, area.y, area.w, "Alt + 1 to 0");
        let mut tapped = None;
        for (i, label) in LINE_LABELS.iter().enumerate() {
            let rect = Rect::new(area.x, y + i as f32 * ROW_H, area.w, ROW_H);
            let resp = frame::row(ui, WidgetId(ROW_BASE_ID + i as u32), rect, i == self.picked);
            let baseline = frame::row_baseline(ui, rect);
            style::text(ui, rect.x + ROW_TEXT, baseline, label, style::DIM);
            let tx = rect.x + LINE_LABEL_W;
            let max_w = (rect.x + rect.w - 8.0 - tx).max(0.0);
            match self.editing.as_ref().filter(|_| i == self.picked) {
                Some(input) => {
                    let text = input.display_text();
                    style::text(ui, tx, baseline, &text, style::TEXT);
                    let before = &text[..input.display_cursor_offset().min(text.len())];
                    let cx = tx + style::measure(ui, before);
                    let line = style::line(ui);
                    let top = rect.y + ((ROW_H - line) / 2.0).floor();
                    style::fill(ui, Rect::new(cx, top, 1.0, line), style::ACCENT);
                    style::underline_accent(ui, Rect::new(tx, top, max_w, line + 4.0));
                }
                None if now.chat_lines[i].is_empty() => {
                    style::text(ui, tx, baseline, "—", style::DIM);
                }
                None => {
                    let text = style::fit(ui, &now.chat_lines[i], max_w);
                    style::text(ui, tx, baseline, &text, style::TEXT);
                }
            }
            if resp.clicked() && self.editing.is_none() {
                tapped = Some(i);
            }
        }
        if let Some(i) = tapped {
            self.picked = i;
            self.edit(&now.chat_lines[i]);
        }
        if changed {
            events.push(GameEvent::ShortcutBindingsChanged(now.chat_lines.clone()));
        }
    }

    fn edit(&mut self, line: &str) {
        let mut input = TextInput::new(LINE_MAX, false);
        input.text = line.to_string();
        input.move_cursor_to_end();
        self.editing = Some(input);
        self.note = None;
    }
}

/// One action back to its default key, swapped with whichever action had it
fn reset_key(action: HotkeyAction, now: &mut SettingsValues, defaults: &SettingsValues) -> bool {
    let Some(default) = defaults.keys.get(action).cloned() else {
        return false;
    };
    if now.keys.get(action) == Some(&default) {
        return false;
    }
    let holder = now.keys.conflict(&default, action);
    if let (Some(other), Some(old)) = (holder, now.keys.get(action).cloned()) {
        now.keys.set(other, old);
    }
    now.keys.set(action, default);
    true
}

/// What a tap on an option's row does, by where it landed
enum Tap {
    Change(Change),
    /// A volume, from where on the slider
    Volume(u32),
    None,
}

/// An option's value at the right of its row; returns what a tap there would do: a toggle flips, a choice goes
/// back on its left half and on on its right, a slider takes the tap's place
fn value(ui: &mut UiFrame, rect: Rect, shown: Shown) -> Tap {
    let right = rect.x + rect.w - 8.0;
    let baseline = frame::row_baseline(ui, rect);
    let line = style::line(ui);
    let top = rect.y + ((ROW_H - line) / 2.0).floor();
    let mouse_x = ui.ctx.mouse_x;
    match shown {
        Shown::Toggle(on) => {
            let word_w = style::measure(ui, "Off");
            let word = if on { "On" } else { "Off" };
            style::text(ui, right - word_w, baseline, word, style::DIM);
            let h = (line - 2.0).floor();
            let x = right - word_w - 10.0 - style::switch_width(h);
            style::switch(ui, x, top + 1.0, h, on);
            Tap::Change(Change::Flip)
        }
        Shown::Choice(label) => {
            let size = (line * 0.5).floor();
            let y = top + ((line - size) / 2.0).floor();
            let left = right - CHOICE_W;
            style::caret_left(ui, left, y, size, style::DIM);
            style::caret(ui, right - (size * 0.8).round(), y, size, style::DIM);
            style::text_centered(ui, left + CHOICE_W / 2.0, baseline, label, style::TEXT);
            let earlier = mouse_x >= left && mouse_x < left + CHOICE_W / 2.0;
            Tap::Change(if earlier { Change::Prev } else { Change::Next })
        }
        Shown::Action(label) => {
            style::text_centered(ui, right - CHOICE_W / 2.0, baseline, label, style::TEXT);
            Tap::Change(Change::Flip)
        }
        Shown::Text(text) | Shown::Status(text) => {
            let shown = style::fit(ui, &text, CHOICE_W * 1.6);
            style::text_right(ui, right, baseline, &shown, style::DIM);
            Tap::Change(Change::Flip)
        }
        Shown::Slider(percent) => {
            let number_w = style::measure(ui, "100");
            style::text_right(ui, right, baseline, &percent.to_string(), style::TEXT);
            let bar_x = right - number_w - 12.0 - SLIDER_W;
            let bar = Rect::new(bar_x, top + (line / 2.0).floor() - 3.0, SLIDER_W, 6.0);
            style::bar(ui, bar, percent as f32 / 100.0, style::SWITCH_ON);
            if mouse_x >= bar.x - 8.0 && mouse_x <= bar.x + bar.w + 8.0 {
                let ratio = ((mouse_x - bar.x) / bar.w).clamp(0.0, 1.0);
                let stepped = (ratio * 100.0 / VOLUME_STEP as f32).round() as u32 * VOLUME_STEP;
                Tap::Volume(stepped)
            } else {
                Tap::None
            }
        }
    }
}

// --- iOS: the glass settings screen: the pages as tabs over the options, each a large row with its value as a
// switch, a choice between arrows or a slider (a tap on the row changes it as a click does); the options' sections
// side by side; what the picked option does and the page's buttons (Default, Reset page...) along the bottom
impl Settings {
    pub fn build_glass(
        &mut self,
        ui: &mut UiFrame,
        s: &frame::Sheet,
        keys: &Keys,
        footer: &(String, Vec<Hint>),
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        let Some(mut values) = self.values.take() else {
            return;
        };
        // fx2 (rv2 F30): a new interface scale applies once the stepping has paused (0.6 s), not under the thumb at
        // each step (the sheet re-laid out between two presses)
        if self.scale_due != 0 && ui.ctx.now_ms >= self.scale_due {
            self.scale_due = 0;
            events.push(GameEvent::GraphicsSettingsChanged { settings: values.now.graphics.clone(), persist: true });
        }
        let area = s.content;
        let touch = s.row();
        let gap = s.gap;
        let mut keys = *keys;

        // the pages (fx3: without a keyboard's two)
        let pages = shown_pages();
        if !pages.contains(&self.page) {
            self.page = Page::Display;
        }
        let at = pages.iter().position(|&p| p == self.page).unwrap_or(0);
        self.narrow = s.narrow;
        // pI-3: upright the pages' tabs in two rows
        let (per_row, tab_rows) = tab_rows(pages.len(), s.narrow);
        let n = per_row as f32;
        let tab_w = ((area.w - 6.0 * (n - 1.0)) / n).floor();
        let tabs_h = tab_rows as f32 * touch + (tab_rows as f32 - 1.0) * 6.0;
        let mut clicked = None;
        for (i, page) in pages.iter().enumerate() {
            let (row, col) = (i / per_row, i % per_row);
            let r = Rect::new(area.x + col as f32 * (tab_w + 6.0), area.y + row as f32 * (touch + 6.0), tab_w, touch);
            if glass::tab(ui, WidgetId(SETTINGS_PAGE_BASE_ID + i as u32), r, page.label(), i == at) {
                clicked = Some(i);
            }
        }

        // the bottom strip: the page's buttons on the right, what the picked option does on the left
        let strip = Rect::new(area.x, area.y + area.h - touch, area.w, touch);
        // ux: no verb pill ("Change", "Toggle"): a tap on the row or A does it; only a line being typed keeps its
        // Keep (the tap that ends the typing)
        let typing = self.editing.is_some() || self.edit_opt.is_some();
        // ul: the Controls page changes nothing: no Reset page and no help line, one Back (B) to Comfort
        let controls_page = self.controls && self.page == Page::Comfort;
        let shown: Vec<Hint> = if controls_page {
            // a controller's foot row already says B Back: the button is touch's
            if ui.ctx.pad_labels { Vec::new() } else { vec![Hint::tap("Esc", "Back", Key::Back)] }
        } else {
            footer
                .1
                .iter()
                .copied()
                .filter(|h| h.key.is_some() && h.label != "back" && (h.key != Some(Key::Enter) || typing))
                .collect()
        };
        // d25: as wide as the widest label needs (with a controller's glyph), at least 2.3 rows: "Reset page" was cut
        // on the TV, where a row is 44 units
        let widest = shown
            .iter()
            .map(|h| glass::measure_bold(ui, h.label, glass::BODY))
            .fold(glass::measure_bold(ui, "Reset page", glass::BODY), f32::max);
        let glyph_room = if ui.ctx.pad_labels { 40.0 } else { 0.0 };
        let n_buttons = shown.len() as f32 + if controls_page { 0.0 } else { 1.0 };
        let mut bw = (touch * 2.3).max(widest + 36.0 + glyph_room).floor();
        if s.narrow {
            // pI-3: upright no wider than the strip shares out
            bw = bw.min(((strip.w - (n_buttons - 1.0) * 10.0) / n_buttons).floor());
        }
        let buttons_w = n_buttons * bw + (n_buttons - 1.0) * 10.0;
        let (reset, reset_all, actions) = if controls_page {
            let actions = Rect::new(strip.x + strip.w - bw, strip.y, bw, touch);
            (actions, false, actions)
        } else {
            let reset = Rect::new(strip.x + strip.w - bw, strip.y, bw, touch);
            let reset_all = glass::button(ui, SETTINGS_RESET_ID, reset, "Reset page", glass::Kind::Secondary);
            (reset, reset_all, Rect::new(reset.x - 10.0 - (buttons_w - bw - 10.0), strip.y, (buttons_w - bw - 10.0).max(0.0), touch))
        };
        let mut commit_tap = false;
        if let Some(key) = frame::glass_actions(ui, actions, &shown) {
            if key == Key::Enter && self.editing.is_some() {
                commit_tap = true;
            }
            keys.press(key);
        }
        let lh = glass::line(ui, 1.0);
        // ux: the help is one short line (pI-3: upright over the buttons, which take the strip's width)
        let help_box = if s.narrow {
            Rect::new(strip.x, strip.y - 6.0 - lh, strip.w, lh)
        } else {
            Rect::new(strip.x, strip.y, (actions.x.min(reset.x) - 16.0 - strip.x).max(0.0), strip.h)
        };
        let help = if controls_page { String::new() } else { glass::fit(ui, &footer.0, help_box.w - 4.0, 1.0) };
        glass::text(ui, strip.x + 4.0, glass::baseline(ui, help_box.y + ((help_box.h - lh) / 2.0).floor(), 1.0), &help, glass::INK_SOFT, 1.0);

        // a key being set or a line being typed has the keys to itself: only a tap turns the page
        let busy = self.capturing.is_some() || self.editing.is_some() || self.pad_capture.is_some();
        if keys.back {
            self.back();
        }
        let free = if busy { Keys::default() } else { keys };
        // ul: the open page's tab tapped on Controls goes back to it (touch's way out besides Back)
        if controls_page && clicked == Some(at) {
            self.back();
        }
        let turned = frame::switch_tab(&free, at, pages.len(), clicked);
        if turned != at {
            self.commit_line(&mut values.now, events);
            self.turn_to(pages[turned]);
            self.glass_offset = 0;
        }
        let rows_top = area.y + tabs_h + gap;
        let rows_bottom = if controls_page && shown.is_empty() {
            // nothing along the foot: the page takes its room
            strip.y + strip.h + gap
        } else if s.narrow {
            help_box.y
        } else {
            strip.y
        };
        let rows = Rect::new(area.x, rows_top, area.w, rows_bottom - gap - rows_top);
        let v = &mut *values;
        match self.page {
            Page::Keys => self.keys_glass(ui, rows, &free, reset_all, v, events),
            Page::ChatLines => self.lines_glass(ui, rows, &free, keys.enter || commit_tap, reset_all, v, events),
            Page::Comfort if self.remapping => self.remap_glass(ui, rows, &free, reset_all, v, events),
            Page::Comfort if self.controls => super::controls::draw(ui, rows),
            page => self.options_glass(ui, rows, page, &free, keys.enter || commit_tap, reset_all, v, events),
        }
        self.values = Some(values);
    }

    #[allow(clippy::too_many_arguments)]
    fn options_glass(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        page: Page,
        keys: &Keys,
        commit_tap: bool,
        reset_all: bool,
        loaded: &mut Loaded,
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        let touch = ui.touch_min().max(44.0).ceil();
        // d31: a cloud row being typed: the field reads the keys; Return (or the footer's Keep) keeps it
        if self.edit_opt.is_some() && (ui.ctx.key_enter || commit_tap) {
            self.commit_line(&mut loaded.now, events);
        }
        let count = page.opts().count();
        let before = self.picked;
        self.picked = frame::step(keys, self.picked, count);
        if self.picked != before {
            self.note = None;
        }
        let mut changed: Vec<Opt> = Vec::new();
        let Loaded { now, defaults, .. } = loaded;
        if reset_all {
            changed.extend(page.opts().filter(|o| o.reset(now, defaults)));
        }
        if let Some(opt) = page.opts().nth(self.picked) {
            let how = if keys.left {
                Some(Change::Prev)
            } else if keys.right {
                Some(Change::Next)
            } else if keys.enter {
                Some(Change::Flip)
            } else {
                None
            };
            let stepped = how.is_some_and(|how| opt.change(now, how));
            if stepped || (keys.remove && opt.reset(now, defaults)) {
                changed.push(opt);
            }
            // mJ: the controller map opens
            if opt == Opt::ButtonMap && keys.enter {
                self.open_remap();
            }
            if matches!(opt, Opt::Controls | Opt::ControlsTouch) && keys.enter {
                self.open_controls();
            }
        }

        // the sections, side by side
        let mut sections: Vec<(&str, Vec<Opt>)> = Vec::new();
        for entry in page.entries() {
            match entry {
                Entry::Section(h) => sections.push((h, Vec::new())),
                Entry::Opt(o) if o.shown() => {
                    if let Some(last) = sections.last_mut() {
                        last.1.push(*o);
                    }
                }
                Entry::Opt(_) => {}
            }
        }
        sections.retain(|(_, opts)| !opts.is_empty());
        let gap = 24.0;
        let rgap = 6.0;
        let head_h = frame::glass_section_height(ui) + 10.0;
        // pI-3: upright one column, the sections one under another. mJ: in landscape too when the two columns would
        // not fit even at the smallest row (the rows ran under the buttons: Display's Photo mode under Toggle)
        let balance = |cols: usize| {
            let mut need = [(0usize, 0usize); 2];
            // d31: each section into the shorter column (a head counts as a row), in page order; the pages before d31
            // came out as they did (alternating)
            let mut column = Vec::with_capacity(sections.len());
            for (_, opts) in sections.iter() {
                let c = if cols == 1 || need[0].0 + need[0].1 <= need[1].0 + need[1].1 { 0 } else { 1 };
                column.push(c);
                need[c].0 += 1;
                need[c].1 += opts.len();
            }
            (need, column)
        };
        // the row height that fits each column (its heads, the gaps between its sections, its rows)
        let fit_touch = |need: &[(usize, usize); 2]| {
            need.iter()
                .filter(|(_, rows)| *rows > 0)
                .map(|&(heads, rows)| {
                    ((area.h - heads as f32 * head_h - heads.saturating_sub(1) as f32 * 10.0 - rows as f32 * rgap + rgap) / rows as f32).floor()
                })
                .fold(touch, f32::min)
        };
        let mut cols = if self.narrow { 1 } else { sections.len().clamp(1, 2) };
        let (mut need, mut column) = balance(cols);
        let overflow = !self.narrow && fit_touch(&need) < MIN_GLASS_ROW;
        if overflow {
            cols = 1;
            (need, column) = balance(1);
        }
        // pI-3: upright a page longer than the sheet scrolls: its heads and rows as lines a finger tall, the picked
        // row kept in sight
        // fx2 (rv2 F29): a page scrolled in landscape (too long for two columns) has rows 80% of a finger's height, as
        // the two columns' rows shrink to fit: five rows and their heads in sight, not three; upright keeps the finger
        let full = if self.narrow { touch } else { (touch * 0.8).floor().max(MIN_GLASS_ROW) };
        let lines = sections.len() + sections.iter().map(|(_, o)| o.len()).sum::<usize>();
        // fx2 (rv2 F12): by touch a thin bar, not a column of arrows
        let gutter = if glass::finger_lists(ui) { glass::list_gutter(ui) } else { full };
        let scroll = settings_scroll(self.narrow || overflow, area.h, full, rgap, lines).map(|fit| {
            if self.picked != before || keys.up || keys.down {
                let line = picked_line(&sections, self.picked);
                if line < self.glass_offset {
                    self.glass_offset = line.saturating_sub(1);
                } else if line >= self.glass_offset + fit {
                    self.glass_offset = line + 1 - fit;
                }
            }
            self.glass_offset = glass::scroll(ui, super::SETTINGS_SCROLL, area, gutter, (self.glass_offset, fit, lines));
            fit
        });
        let col_w = if scroll.is_some() {
            area.w - gutter - 12.0
        } else if cols == 1 {
            area.w.min(620.0)
        } else {
            ((area.w - gap) / 2.0).floor()
        };
        let mut index = 0;
        // d28: a third section goes under the first (each column stacks its sections); the rows a little lower when
        // a column would run into the buttons under them
        let mut col_y = [area.y; 2];
        let touch = fit_touch(&need).max(MIN_GLASS_ROW);
        let touch = if scroll.is_some() { full } else { touch };
        let mut line = 0usize;
        let first = self.glass_offset;
        for (k, (heading, opts)) in sections.iter().enumerate() {
            let col = column[k];
            let x = area.x + col as f32 * (col_w + gap);
            let top = if col_y[col] > area.y { col_y[col] + 10.0 } else { area.y };
            let mut y = match scroll {
                None => frame::glass_section(ui, x, top, col_w, heading),
                Some(fit) => {
                    let at = area.y + line as f32 * (full + rgap) - first as f32 * (full + rgap);
                    if (first..first + fit).contains(&line) {
                        frame::glass_section(ui, x, at + ((full - frame::glass_section_height(ui)) / 2.0).floor().max(0.0), col_w, heading);
                    }
                    line += 1;
                    0.0
                }
            };
            for opt in opts {
                if let Some(fit) = scroll {
                    let shown = (first..first + fit).contains(&line);
                    y = area.y + (line as f32 - first as f32) * (full + rgap);
                    line += 1;
                    if !shown {
                        y += touch + rgap;
                        index += 1;
                        continue;
                    }
                }
                let rect = Rect::new(x, y, col_w, touch);
                let id = WidgetId(ROW_BASE_ID + index as u32);
                let resp = ui.interact(id, rect);
                glass::row(ui, rect, index == self.picked);
                glass::text(ui, rect.x + 16.0, glass::baseline_in(ui, rect, glass::BODY), opt.label(), glass::INK, glass::BODY);
                // d31: the cloud row being typed shows its field
                let typing = self.edit_opt == Some(*opt);
                let tap = if typing && let Some(input) = self.editing.as_mut() {
                    let lw = glass::measure(ui, opt.label(), glass::BODY) + 32.0;
                    let field = Rect::new(rect.x + lw, rect.y + 6.0, (rect.w - lw - 8.0).max(40.0), rect.h - 12.0);
                    glass::field(ui, super::SETTINGS_FIELD_ID, field, input);
                    Tap::None
                } else {
                    value_glass(ui, rect, opt.shown_value(now))
                };
                if resp.clicked() && !typing && self.editing.is_none() && let Some(text) = cloud_text(now, *opt) {
                    let mut input = TextInput::new(200, false);
                    input.text = text.clone();
                    input.move_cursor_to_end();
                    self.picked = index;
                    self.editing = Some(input);
                    self.edit_opt = Some(*opt);
                    ui.set_focus(super::SETTINGS_FIELD_ID);
                } else if resp.clicked() && !typing {
                    self.picked = index;
                    self.note = None;
                    if *opt == Opt::ButtonMap {
                        self.open_remap();
                    }
                    if matches!(*opt, Opt::Controls | Opt::ControlsTouch) {
                        self.open_controls();
                    }
                    let tap_changed = match tap {
                        Tap::Change(how) => opt.change(now, how),
                        Tap::Volume(to) => opt.slide(now, to),
                        Tap::None => false,
                    };
                    if tap_changed {
                        changed.push(*opt);
                    }
                }
                y += touch + rgap;
                index += 1;
            }
            col_y[col] = y;
        }

        let sent = |g: Group| changed.iter().any(|o| o.group() == g);
        if sent(Group::Graphics) {
            if scale_waits(&changed) {
                // fx2 (rv2 F30): applied by build_glass once the steps pause
                self.scale_due = ui.ctx.now_ms.max(1) + SCALE_SETTLE_MS;
            } else {
                self.scale_due = 0;
                events.push(GameEvent::GraphicsSettingsChanged { settings: now.graphics.clone(), persist: true });
            }
        }
        if sent(Group::Sound) {
            events.push(GameEvent::SoundSettingsChanged { settings: now.sound, persist: true });
        }
        if sent(Group::Hud) {
            events.push(GameEvent::HudLayoutChanged { layout: now.hud });
        }
        if sent(Group::Input) {
            events.push(GameEvent::InputModeChanged { mode: now.input_mode });
        }
        if sent(Group::Interface) {
            events.push(GameEvent::InterfaceChanged { classic: now.classic_interface });
        }
        if sent(Group::PadHud) {
            events.push(GameEvent::PadHudChanged { bar: now.pad_bar });
        }
        if sent(Group::Haptics) {
            events.push(GameEvent::PadHapticsChanged { on: now.pad_haptics });
        }
        if sent(Group::Swap) {
            events.push(GameEvent::PadSwapChanged { swap: now.pad_swap_ab });
        }
        if sent(Group::PadHpNumbers) {
            events.push(GameEvent::PadHpNumbersChanged { on: now.pad_hp_numbers });
        }
        if sent(Group::Loot) {
            events.push(GameEvent::AutoLootChanged { on: now.auto_loot });
        }
        if sent(Group::Junk) {
            events.push(GameEvent::JunkRulesChanged { rules: now.junk_rules });
        }
        if sent(Group::CombatFeel) {
            events.push(GameEvent::CombatFeelChanged { feel: now.combat_feel.clone() });
        }
        if sent(Group::AutoPotion) {
            events.push(GameEvent::AutoPotionChanged { settings: now.auto_potion });
        }
        if sent(Group::Sort) {
            events.push(GameEvent::BagSortChanged { sort: now.bag_sort });
        }
        if sent(Group::Tracker) {
            events.push(GameEvent::QuestTrackerModeChanged { mode: now.quest_tracker });
        }
        if sent(Group::TargetPanel) {
            events.push(GameEvent::TargetPanelChanged { clear: now.target_panel_clear });
        }
        if sent(Group::Stick) {
            events.push(GameEvent::StickModeChanged { free: now.stick_free_angle });
        }
        if sent(Group::MoveLab)
            && let Some(mode) = now.move_lab
        {
            events.push(GameEvent::MoveLabModeChanged { mode });
        }
        if sent(Group::TrackerPad) {
            events.push(GameEvent::QuestTrackerPadChanged { mode: now.quest_tracker_pad });
        }
        if sent(Group::CameraSettle) {
            events.push(GameEvent::CameraSettleChanged { on: now.camera_settle });
        }
        // d31: Cloud save on or off; Sync now
        if changed.contains(&Opt::CloudSave)
            && let Some(c) = &now.cloud
        {
            CLOUD_ON.store(c.enabled, std::sync::atomic::Ordering::Relaxed);
            events.push(GameEvent::CloudSettingsChanged { enabled: c.enabled, url: c.url.clone(), token: c.token.clone(), device: c.device.clone() });
        }
        if changed.contains(&Opt::CloudSync) {
            set_cloud_status("Syncing…".into());
            events.push(GameEvent::CloudSyncNow);
        }
        if changed.contains(&Opt::PhotoMode) {
            events.push(GameEvent::EnterPhotoMode);
        }
        if changed.contains(&Opt::ExportSave) {
            events.push(GameEvent::ExportSave);
        }
        if changed.contains(&Opt::ImportSave) {
            events.push(GameEvent::ImportSave);
        }
        if changed.contains(&Opt::CastTv) {
            events.push(GameEvent::CastToTv);
        }
        if sent(Group::TvPhone) {
            events.push(GameEvent::TvPhoneScreenChanged { mode: now.tv_phone });
        }
        if sent(Group::Portrait) {
            events.push(GameEvent::PortraitLayoutChanged { off: now.portrait_off });
        }
        if sent(Group::FrameRate) {
            events.push(GameEvent::FrameRateChanged { cap_60: now.frame_rate_60, cap: now.frame_cap });
        }
        if sent(Group::Performance) {
            events.push(GameEvent::PerformanceChanged { render_scale: now.render_scale, fps_overlay: now.fps_overlay });
        }
        if sent(Group::Comfort) {
            events.push(GameEvent::ComfortChanged(now.comfort));
        }
    }

    /// cl: the Controls page opens
    fn open_controls(&mut self) {
        self.controls = true;
        self.note = None;
        self.glass_offset = 0;
    }

    /// mJ: Comfort's controller map opens on its first function
    fn open_remap(&mut self) {
        self.remapping = true;
        self.remap_picked = 0;
        self.pad_capture = None;
        self.note = None;
        self.glass_offset = 0;
    }

    /// mJ: the controller map: each function and the button it is on, two to a line; Enter (or a tap) waits for the
    /// button to put it on, Del puts it back, Reset page all of them
    fn remap_glass(&mut self, ui: &mut UiFrame, area: Rect, keys: &Keys, reset_all: bool, loaded: &mut Loaded, events: &mut Vec<GameEvent>) {
        use crate::glass;
        let before = self.remap_picked;
        let pad = ui.ctx.pad_labels;
        self.remap_picked = if pad { grid_step(keys, self.remap_picked, PAD_BUTTONS) } else { frame::step(keys, self.remap_picked, PAD_BUTTONS) };
        if !pad && keys.left {
            self.remap_picked = self.remap_picked.saturating_sub(1);
        } else if !pad && keys.right {
            self.remap_picked = (self.remap_picked + 1).min(PAD_BUTTONS - 1);
        }
        if self.remap_picked != before {
            self.note = None;
        }
        let Loaded { now, defaults, .. } = &mut *loaded;
        let mut changed = false;
        if reset_all {
            changed = now.comfort.pad_map != defaults.comfort.pad_map;
            now.comfort.pad_map = defaults.comfort.pad_map;
            self.note = Some("Every button back where it was.".into());
        }
        if keys.enter {
            self.pad_capture = Some(self.remap_picked);
            self.note = None;
        }
        if keys.remove {
            let f = self.remap_picked;
            let default = defaults.comfort.pad_map()[f];
            if now.comfort.pad_map()[f] != default {
                now.comfort.assign_pad(f, default);
                changed = true;
            }
        }
        if changed {
            events.push(GameEvent::ComfortChanged(now.comfort));
        }
        // glass_grid follows `picked`: the map's own pick, for the moment
        let picked = std::mem::replace(&mut self.picked, self.remap_picked);
        let (_, rects) = self.glass_grid(ui, area, PAD_BUTTONS, before != self.remap_picked);
        self.picked = picked;
        let map = now.comfort.pad_map();
        for (i, function) in PAD_BUTTON_LABELS.iter().enumerate() {
            let rect = rects[i];
            if rect.w <= 0.0 {
                continue;
            }
            let resp = ui.interact(WidgetId(SETTINGS_KEY_BASE_ID + i as u32), rect);
            glass::row(ui, rect, i == self.remap_picked);
            let b = glass::baseline_in(ui, rect, glass::BODY);
            let right = rect.x + rect.w - 14.0;
            let waiting = self.pad_capture == Some(i);
            let value = if waiting {
                "press a button".to_string()
            } else if map[i] as usize == i {
                PAD_BUTTON_LABELS[i].to_string()
            } else {
                format!("on {}", PAD_BUTTON_LABELS[map[i] as usize])
            };
            let vw = glass::measure_bold(ui, &value, glass::BODY);
            let name = glass::fit(ui, &format!("{function} ({})", pad_function(i)), right - vw - 16.0 - rect.x - 16.0, glass::BODY);
            glass::text(ui, rect.x + 16.0, b, &name, glass::INK, glass::BODY);
            let color = if waiting { glass::BLUE_BOTTOM } else if map[i] as usize != i { glass::GOLD } else { glass::INK };
            glass::text_bold(ui, right - vw, b, &value, color, glass::BODY);
            if resp.clicked() {
                self.remap_picked = i;
                self.pad_capture = if waiting { None } else { Some(i) };
                self.note = None;
            }
        }
    }

    /// The rows of a long page, two to a line, from the first in sight: (rows that fit, the rects, the offset)
    fn glass_grid(&mut self, ui: &mut UiFrame, area: Rect, len: usize, follow: bool) -> (usize, Vec<Rect>) {
        let touch = ui.touch_min().max(44.0).ceil();
        let rgap = 6.0;
        let fit = (((area.h + rgap) / (touch + rgap)).floor() as usize).max(1);
        let lines = len.div_ceil(2);
        let scrolls = lines > fit;
        let gutter = crate::glass::list_gutter(ui);
        let w = if scrolls { area.w - gutter - 12.0 } else { area.w };
        if follow {
            let line = self.picked / 2;
            if line < self.glass_offset {
                self.glass_offset = line;
            } else if line >= self.glass_offset + fit {
                self.glass_offset = line + 1 - fit;
            }
        }
        self.glass_offset = crate::glass::scroll(ui, super::SETTINGS_SCROLL, area, gutter, (self.glass_offset, fit, lines));
        let col_w = ((w - 12.0) / 2.0).floor();
        let rects = (0..len)
            .map(|i| {
                let line = i / 2;
                if line < self.glass_offset || line >= self.glass_offset + fit {
                    return Rect::new(0.0, 0.0, 0.0, 0.0);
                }
                let y = area.y + (line - self.glass_offset) as f32 * (touch + rgap);
                Rect::new(area.x + (i % 2) as f32 * (col_w + 12.0), y, col_w, touch)
            })
            .collect();
        (fit, rects)
    }

    #[allow(clippy::too_many_arguments)]
    fn keys_glass(&mut self, ui: &mut UiFrame, area: Rect, keys: &Keys, reset_all: bool, loaded: &mut Loaded, events: &mut Vec<GameEvent>) {
        use crate::glass;
        let all = &HotkeyAction::ALL;
        let before = self.picked;
        // d20: with a controller the rows move as the two-wide grid they are drawn in
        self.picked = if ui.ctx.pad_labels { grid_step(keys, self.picked, all.len()) } else { frame::step(keys, self.picked, all.len()) };
        let pad = ui.ctx.pad_labels;
        if !pad && keys.left {
            self.picked = self.picked.saturating_sub(1);
        } else if !pad && keys.right {
            self.picked = (self.picked + 1).min(all.len() - 1);
        }
        if self.picked != before {
            self.note = None;
        }
        let Loaded { now, defaults, .. } = &mut *loaded;
        let mut changed = false;
        if reset_all {
            changed = now.keys != defaults.keys;
            now.keys = defaults.keys.clone();
        }
        if keys.enter {
            self.capturing = Some(all[self.picked]);
            self.note = None;
        }
        if keys.remove {
            changed |= reset_key(all[self.picked], now, defaults);
        }
        if changed {
            events.push(GameEvent::KeyBindingsChanged(Box::new(now.keys.clone())));
            loaded.label_keys();
        }
        let (_, rects) = self.glass_grid(ui, area, all.len(), before != self.picked);
        for (i, action) in all.iter().enumerate() {
            let rect = rects[i];
            if rect.w <= 0.0 {
                continue;
            }
            let resp = ui.interact(WidgetId(SETTINGS_KEY_BASE_ID + i as u32), rect);
            glass::row(ui, rect, i == self.picked);
            let b = glass::baseline_in(ui, rect, glass::BODY);
            let right = rect.x + rect.w - 14.0;
            let value = if self.capturing == Some(*action) { "press a key".to_string() } else { loaded.key_labels[i].clone() };
            let vw = glass::measure_bold(ui, &value, glass::BODY);
            let name = glass::fit(ui, key_name(*action), right - vw - 16.0 - rect.x - 16.0, glass::BODY);
            glass::text(ui, rect.x + 16.0, b, &name, glass::INK, glass::BODY);
            let color = if self.capturing == Some(*action) { glass::BLUE_BOTTOM } else { glass::INK };
            glass::text_bold(ui, right - vw, b, &value, color, glass::BODY);
            if resp.clicked() {
                self.picked = i;
                self.capturing = Some(*action);
                self.note = None;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lines_glass(
        &mut self,
        ui: &mut UiFrame,
        area: Rect,
        keys: &Keys,
        commit_tap: bool,
        reset_all: bool,
        loaded: &mut Loaded,
        events: &mut Vec<GameEvent>,
    ) {
        use crate::glass;
        let Loaded { now, defaults, .. } = loaded;
        let mut changed = false;
        if reset_all {
            self.editing = None;
            changed = now.chat_lines != defaults.chat_lines;
            now.chat_lines.clone_from(&defaults.chat_lines);
            now.chat_lines.resize(SLOT_COUNT, String::new());
        }
        let before = self.picked;
        if self.editing.is_some() {
            // the field reads the keys itself (it has the focus); Return or Keep keeps the line
            if ui.ctx.key_enter || commit_tap {
                self.commit_line(now, events);
            }
        } else {
            // pB2: with a controller the rows move as the two-wide grid they are drawn in (as Keys does): down is
            // the line under, not the next one
            self.picked = if ui.ctx.pad_labels { grid_step(keys, self.picked, SLOT_COUNT) } else { frame::step(keys, self.picked, SLOT_COUNT) };
            if keys.enter {
                self.edit(&now.chat_lines[self.picked]);
                ui.set_focus(super::SETTINGS_FIELD_ID);
            }
            if keys.remove {
                let default = defaults.chat_lines.get(self.picked).cloned().unwrap_or_default();
                changed |= std::mem::replace(&mut now.chat_lines[self.picked], default) != now.chat_lines[self.picked];
            }
        }
        let (_, rects) = self.glass_grid(ui, area, SLOT_COUNT, before != self.picked);
        let mut tapped = None;
        for (i, label) in LINE_LABELS.iter().enumerate() {
            let rect = rects[i];
            if rect.w <= 0.0 {
                continue;
            }
            let resp = ui.interact(WidgetId(ROW_BASE_ID + i as u32), rect);
            glass::row(ui, rect, i == self.picked);
            let b = glass::baseline_in(ui, rect, glass::BODY);
            glass::text_bold(ui, rect.x + 16.0, b, label, glass::INK_SOFT, glass::BODY);
            let tx = rect.x + 16.0 + glass::measure_bold(ui, "Alt+0", glass::BODY) + 16.0;
            let max_w = (rect.x + rect.w - 12.0 - tx).max(0.0);
            match self.editing.as_mut().filter(|_| i == self.picked) {
                Some(input) => {
                    let field = Rect::new(tx - 6.0, rect.y + 6.0, max_w + 6.0, rect.h - 12.0);
                    glass::field(ui, super::SETTINGS_FIELD_ID, field, input);
                }
                None if now.chat_lines[i].is_empty() => {
                    glass::text(ui, tx, b, "—", glass::INK_FAINT, glass::BODY);
                }
                None => {
                    let text = glass::fit(ui, &now.chat_lines[i], max_w, glass::BODY);
                    glass::text(ui, tx, b, &text, glass::INK, glass::BODY);
                }
            }
            if resp.clicked() && self.editing.is_none() {
                tapped = Some(i);
            }
        }
        if let Some(i) = tapped {
            self.picked = i;
            self.edit(&now.chat_lines[i]);
            ui.set_focus(super::SETTINGS_FIELD_ID);
        }
        if changed {
            events.push(GameEvent::ShortcutBindingsChanged(now.chat_lines.clone()));
        }
    }
}

/// mJ: what a controller function does in the world (the map's rows)
fn pad_function(i: usize) -> &'static str {
    ["target, talk", "slot, back", "slot", "slot", "prev. target", "next target", "map view", "camera", "menu", "cursor"][i.min(PAD_BUTTONS - 1)]
}

/// iOS: an option's value at the right of its glass row; returns what a tap on the row does there (as [`value`])
fn value_glass(ui: &mut UiFrame, rect: Rect, shown: Shown) -> Tap {
    use crate::glass;
    let right = rect.x + rect.w - 14.0;
    let mouse_x = ui.ctx.mouse_x;
    match shown {
        Shown::Toggle(on) => {
            let h = (rect.h * 0.5).floor().max(24.0);
            let w = (h * 1.8).floor();
            glass::switch(ui, Rect::new(right - w, rect.y + ((rect.h - h) / 2.0).floor(), w, h), on);
            Tap::Change(Change::Flip)
        }
        Shown::Choice(label) => {
            let cw = (glass::measure_bold(ui, "Classic HUD", glass::BODY) + 70.0).max(190.0);
            let f = Rect::new(right - cw, rect.y + 8.0, cw, rect.h - 16.0);
            glass::face(ui, f, (f.h / 2.0).floor());
            let cy = f.y + f.h / 2.0;
            glass::chevron(ui, f.x + 16.0, cy, -1.0, 0.0, 14.0, glass::INK_SOFT);
            glass::chevron(ui, f.x + f.w - 16.0, cy, 1.0, 0.0, 14.0, glass::INK_SOFT);
            let label = glass::fit_bold(ui, label, f.w - 64.0, glass::BODY);
            let w = glass::measure_bold(ui, &label, glass::BODY);
            glass::text_bold(ui, (f.x + (f.w - w) / 2.0).floor(), glass::baseline_in(ui, f, glass::BODY), &label, glass::INK, glass::BODY);
            let earlier = mouse_x >= f.x && mouse_x < f.x + f.w / 2.0;
            Tap::Change(if earlier { Change::Prev } else { Change::Next })
        }
        Shown::Text(text) => {
            // d31: the text at the right, a tap edits it
            let max = (rect.w * 0.55).floor();
            let shown = glass::fit(ui, &text, max, glass::BODY);
            glass::text_right(ui, right, glass::baseline_in(ui, rect, glass::BODY), &shown, glass::INK_SOFT, glass::BODY);
            Tap::None
        }
        Shown::Status(status) => {
            // d31: Sync now: a Sync button, the last status left of it
            let label = "Sync";
            let w = (glass::measure_bold(ui, label, glass::BODY) + 56.0).max(110.0);
            let b = Rect::new(right - w, rect.y + 8.0, w, rect.h - 16.0);
            let radius = (b.h / 2.0).floor();
            glass::push(ui, glass::rounded(Rect::new(b.x, b.y + 2.0, b.w, b.h), radius, glass::SHADOW));
            glass::push(ui, glass::rounded_grad(b, radius, glass::GOLD_LIGHT, glass::GOLD));
            glass::push(ui, glass::rounded_grad(glass::inset(b, 1.5), radius - 1.5, glass::FACE_TOP, glass::rgba(232, 226, 210, 0.97)));
            let tw = glass::measure_bold(ui, label, glass::BODY);
            glass::text_bold(ui, (b.x + (b.w - tw) / 2.0).floor(), glass::baseline_in(ui, b, glass::BODY), label, glass::INK, glass::BODY);
            let lw = glass::measure(ui, "Sync now", glass::BODY) + 40.0;
            let max = (b.x - 12.0 - (rect.x + lw)).max(0.0);
            let shown = glass::fit(ui, &status, max, 0.9);
            glass::text_right(ui, b.x - 12.0, glass::baseline_in(ui, rect, 0.9), &shown, glass::INK_SOFT, 0.9);
            Tap::Change(Change::Flip)
        }
        Shown::Action(label) => {
            // d30: a plain button (no arrows: it runs, it is not a list to step through)
            // drawn as the glass Secondary pill button (gold rim, warm face, dark label); the row takes the tap
            let w = (glass::measure_bold(ui, label, glass::BODY) + 56.0).max(130.0);
            let b = Rect::new(right - w, rect.y + 8.0, w, rect.h - 16.0);
            let radius = (b.h / 2.0).floor();
            glass::push(ui, glass::rounded(Rect::new(b.x, b.y + 2.0, b.w, b.h), radius, glass::SHADOW));
            glass::push(ui, glass::rounded_grad(b, radius, glass::GOLD_LIGHT, glass::GOLD));
            let f = glass::inset(b, 1.5);
            glass::push(ui, glass::rounded_grad(f, radius - 1.5, glass::FACE_TOP, glass::rgba(232, 226, 210, 0.97)));
            let tw = glass::measure_bold(ui, label, glass::BODY);
            glass::text_bold(ui, (b.x + (b.w - tw) / 2.0).floor(), glass::baseline_in(ui, b, glass::BODY), label, glass::INK, glass::BODY);
            Tap::Change(Change::Flip)
        }
        Shown::Slider(percent) => {
            let nw = glass::measure(ui, "100%", glass::BODY);
            glass::text_right(ui, right, glass::baseline_in(ui, rect, glass::BODY), &format!("{percent}%"), glass::INK, glass::BODY);
            let bw = (rect.w * 0.36).clamp(120.0, 240.0).floor();
            let bar = Rect::new(right - nw - 14.0 - bw, rect.y + (rect.h / 2.0).floor() - 4.0, bw, 8.0);
            glass::bar(ui, bar, percent as f32 / 100.0, glass::BLUE_TOP, glass::BLUE_BOTTOM);
            let knob = 22.0;
            let kx = bar.x + bar.w * percent as f32 / 100.0 - knob / 2.0;
            let k = Rect::new(kx.floor(), bar.y + 4.0 - knob / 2.0, knob, knob);
            glass::push(ui, glass::rounded(Rect::new(k.x, k.y + 1.5, k.w, k.h), knob / 2.0, glass::SHADOW));
            glass::push(ui, glass::rounded_grad(k, knob / 2.0, glass::GOLD_LIGHT, glass::GOLD));
            glass::push(ui, glass::rounded_grad(glass::inset(k, 1.5), knob / 2.0 - 1.5, glass::WHITE, glass::rgba(236, 240, 246, 1.0)));
            if mouse_x >= bar.x - 12.0 && mouse_x <= bar.x + bar.w + 12.0 {
                let ratio = ((mouse_x - bar.x) / bar.w).clamp(0.0, 1.0);
                let stepped = (ratio * 100.0 / VOLUME_STEP as f32).round() as u32 * VOLUME_STEP;
                Tap::Volume(stepped)
            } else {
                Tap::None
            }
        }
    }
}

/// pI-3: the lines that fit an upright settings page `h` tall when its `lines` (heads and rows, `row` tall) do not
/// all fit; None when they do, or in landscape
pub(super) fn settings_scroll(narrow: bool, h: f32, row: f32, gap: f32, lines: usize) -> Option<usize> {
    let fit = (((h + gap) / (row + gap)).floor() as usize).max(1);
    (narrow && lines > fit).then_some(fit)
}

/// pI-3: the line of option `picked` on a page of `sections` (each head a line before its rows)
fn picked_line(sections: &[(&str, Vec<Opt>)], picked: usize) -> usize {
    let mut seen = 0;
    for (k, (_, opts)) in sections.iter().enumerate() {
        if picked < seen + opts.len() {
            return seen + k + 1 + (picked - seen);
        }
        seen += opts.len();
    }
    seen + sections.len()
}

/// pI-3: the settings pages' tabs: (per row, rows): one row in landscape, two upright
pub(super) fn tab_rows(pages: usize, narrow: bool) -> (usize, usize) {
    let pages = pages.max(1);
    if narrow { (pages.div_ceil(2), pages.div_ceil(pages.div_ceil(2))) } else { (pages, 1) }
}

#[cfg(test)]
mod tests {
    /// fx3 (rv3 T9, T10): a phone without a keyboard has no Keys or Chat lines page; other players' rows only online
    #[test]
    fn keyboard_pages_and_other_players_rows() {
        assert_eq!(pages_for(true).len(), 8);
        let touch = pages_for(false);
        assert_eq!(touch.len(), 6);
        assert!(!touch.contains(&Page::Keys) && !touch.contains(&Page::ChatLines));
        set_online(None);
        assert!(!Opt::OtherDamage.shown() && !Opt::RefuseParty.shown());
        assert!(Opt::NameMonster.shown());
        set_online(Some("home".into()));
        assert!(Opt::OtherDamage.shown() && Opt::RefuseTrade.shown());
        set_online(None);
    }

    /// rs: Play online hides this device's save rows (Cloud save stays, saying it is off)
    #[test]
    fn online_hides_the_save_rows_but_not_cloud_save() {
        for opt in [Opt::ExportSave, Opt::ImportSave, Opt::CloudServer, Opt::CloudToken, Opt::CloudDevice, Opt::CloudSync] {
            assert!(opt.hidden_online(true), "{opt:?}");
            assert!(!opt.hidden_online(false), "{opt:?}");
        }
        assert!(!Opt::CloudSave.hidden_online(true));
        assert!(!Opt::AutoLoot.hidden_online(true));
    }

    /// tw: Controls describes touch too, so it is in Comfort with no controller (the controller's own rows are not)
    #[test]
    fn controls_is_there_without_a_controller() {
        if PAD_CONNECTED.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        assert!(Opt::ControlsTouch.shown());
        assert!(!Opt::Controls.shown() && !Opt::HoldPeek.shown());
        // last on its page: no row above it moves
        let rows = Page::Comfort.entries();
        assert!(matches!(rows.last(), Some(Entry::Opt(Opt::ControlsTouch))));
        assert!(super::super::controls::TOUCH.iter().any(|(h, _)| h.contains("Chat")));
    }

    use super::tab_rows;

    /// hf: Graphics › Performance: Frame rate (mf: 60 steady first, 120, 30; the old 60 flag on unless 120), Render
    /// resolution's five steps, the overlay a toggle; each sends its event
    #[test]
    fn performance_rows_step_their_choices() {
        use super::{Change, Opt, RENDER_SCALES, SettingsValues, render_scale_index};
        super::set_high_refresh_available(true);
        let mut v = SettingsValues::default();
        // mf: d57e's Auto (0) shows as 60 steady, the first choice
        assert_eq!(Opt::FrameRate.shown_value(&mut v), super::Shown::Choice("60 steady"));
        v.frame_cap = 60;
        v.frame_rate_60 = true;
        assert!(Opt::FrameRate.change(&mut v, Change::Next));
        assert_eq!((v.frame_cap, v.frame_rate_60), (120, false));
        let max = if cfg!(target_os = "ios") { "120 (smooth)" } else { "Max (smooth)" };
        assert_eq!(Opt::FrameRate.shown_value(&mut v), super::Shown::Choice(max));
        assert!(Opt::FrameRate.change(&mut v, Change::Next));
        assert_eq!((v.frame_cap, v.frame_rate_60), (30, true));
        assert!(!Opt::FrameRate.change(&mut v, Change::Next), "30 is the last");
        assert!(Opt::FrameRate.change(&mut v, Change::Flip));
        assert_eq!((v.frame_cap, v.frame_rate_60), (60, true));
        assert_eq!(Opt::FrameRate.shown_value(&mut v), super::Shown::Choice("60 steady"));
        super::set_high_refresh_available(false);
        v.frame_cap = 120;
        assert_eq!(Opt::FrameRate.shown_value(&mut v), super::Shown::Choice("60 steady"), "no 120 on a 60 Hz screen");
        v.frame_cap = 60;
        assert!(Opt::FrameRate.change(&mut v, Change::Next));
        assert_eq!(v.frame_cap, 30, "a 60 Hz screen: 60 or 30");

        assert_eq!(render_scale_index(0.0), 0);
        assert_eq!(render_scale_index(0.7), 3);
        assert_eq!(render_scale_index(0.86), 2);
        assert!(Opt::RenderScale.change(&mut v, Change::Next));
        assert_eq!(v.render_scale, RENDER_SCALES[1].0);
        assert_eq!(Opt::RenderScale.shown_value(&mut v), super::Shown::Choice("Native"));
        assert!(Opt::FpsOverlay.change(&mut v, Change::Flip));
        assert!(v.fps_overlay);
        assert_eq!(Opt::RenderScale.group(), Opt::FpsOverlay.group());
        assert!(super::Page::Graphics.entries().iter().any(|e| matches!(e, super::Entry::Opt(Opt::FrameRate))));
        assert!(!super::Page::Display.entries().iter().any(|e| matches!(e, super::Entry::Opt(Opt::FrameRate))), "ux: Graphics only");
    }

    /// pI-3: the seven pages in one row in landscape, 4 and 3 upright
    #[test]
    fn settings_tabs_upright_in_two_rows() {
        assert_eq!(tab_rows(7, false), (7, 1));
        assert_eq!(tab_rows(7, true), (4, 2));
        assert_eq!(tab_rows(6, true), (3, 2));
    }

    /// pI-3: an upright page longer than the sheet scrolls; one that fits, and landscape, do not
    #[test]
    fn a_stepped_scale_waits_for_the_steps_to_pause() {
        assert!(super::scale_waits(&[super::Opt::Scale, super::Opt::Scale]));
        assert!(!super::scale_waits(&[super::Opt::Scale, super::Opt::RenderScale]));
        assert!(!super::scale_waits(&[]));
    }

    #[test]
    fn settings_scroll_upright_only_when_long() {
        assert_eq!(super::settings_scroll(true, 560.0, 66.0, 6.0, 19), Some(7));
        assert_eq!(super::settings_scroll(true, 560.0, 66.0, 6.0, 7), None);
        assert_eq!(super::settings_scroll(false, 560.0, 66.0, 6.0, 19), None);
    }

    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn values() -> SettingsValues {
        SettingsValues {
            graphics: GraphicsSettings {
                ui_scale: 125.0,
                ..GraphicsSettings::default()
            },
            sound: SoundSettings {
                bgm_volume: 0.8,
                sfx_volume: 0.8,
                bgm_enabled: true,
                sfx_enabled: true,
                ..SoundSettings::default()
            },
            chat_lines: vec![String::new(); SLOT_COUNT],
            ..SettingsValues::default()
        }
    }

    fn loaded() -> Loaded {
        Loaded::new(values(), values())
    }

    #[test]
    fn the_phone_screen_on_tv_steps_through_off_status_controller() {
        let mut v = values();
        // pI: Portrait layout: DS split by default, Off
        assert!(matches!(Opt::Portrait.shown_value(&mut v), Shown::Choice("DS split")));
        assert!(Opt::Portrait.change(&mut v, Change::Flip));
        assert!(matches!(Opt::Portrait.shown_value(&mut v), Shown::Choice("Off")));
        assert!(!Opt::Portrait.change(&mut v, Change::Next));
        assert!(Opt::Portrait.change(&mut v, Change::Prev));
        assert!(!v.portrait_off);
        assert!(matches!(Opt::TvPhone.shown_value(&mut v), Shown::Choice("Off")));
        assert!(Opt::TvPhone.change(&mut v, Change::Next));
        assert!(matches!(Opt::TvPhone.shown_value(&mut v), Shown::Choice("Status")));
        assert!(Opt::TvPhone.change(&mut v, Change::Next));
        assert!(matches!(Opt::TvPhone.shown_value(&mut v), Shown::Choice("Controller")));
        assert!(!Opt::TvPhone.change(&mut v, Change::Next));
        assert!(Opt::TvPhone.change(&mut v, Change::Flip));
        assert_eq!(v.tv_phone, 0);
        // Cast to TV runs on any press and has no value to reset
        assert!(Opt::CastTv.change(&mut v, Change::Flip));
        assert!(matches!(Opt::CastTv.shown_value(&mut v), Shown::Action("AirPlay")));
    }

    /// Items waiting for its new key
    fn waiting() -> Settings {
        Settings {
            capturing: Some(HotkeyAction::ToggleInventory),
            ..Settings::default()
        }
    }

    /// One frame of the screen on `page`, `set` pressing what it presses
    fn frame_on(s: &mut Settings, keys: Keys, set: impl FnOnce(&mut UiContext)) -> Vec<GameEvent> {
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(1280.0, 720.0);
        set(&mut ctx);
        let mut ui = test_frame(&mut ctx, &mut state);
        let mut events = Vec::new();
        s.build(
            &mut ui,
            Rect::new(64.0, 80.0, 760.0, 520.0),
            &keys,
            &mut events,
        );
        events
    }

    fn enter() -> Keys {
        Keys {
            enter: true,
            ..Keys::default()
        }
    }

    fn on_page(page: Page) -> Settings {
        let mut s = Settings {
            page,
            ..Settings::default()
        };
        s.set_values(values(), values());
        s
    }

    #[test]
    fn a_name_toggle_shows_on_while_its_hide_flag_is_off() {
        let mut v = values();
        assert!(matches!(
            Opt::NameNpc.shown_value(&mut v),
            Shown::Toggle(true)
        ));
        assert!(Opt::NameNpc.change(&mut v, Change::Prev));
        assert!(v.graphics.display.hide_name_npc);
        assert!(!Opt::NameNpc.change(&mut v, Change::Prev));
    }

    #[test]
    fn the_grid_step_moves_by_rows_and_across() {
        let k = |f: fn(&mut Keys)| {
            let mut keys = Keys::default();
            f(&mut keys);
            keys
        };
        assert_eq!(grid_step(&k(|k| k.down = true), 0, 10), 2);
        assert_eq!(grid_step(&k(|k| k.down = true), 9, 10), 1);
        assert_eq!(grid_step(&k(|k| k.up = true), 1, 10), 9);
        assert_eq!(grid_step(&k(|k| k.right = true), 4, 10), 5);
        assert_eq!(grid_step(&k(|k| k.left = true), 5, 10), 4);
        assert_eq!(grid_step(&k(|k| k.up = true), 0, 9), 8);
    }

    #[test]
    fn scale_steps_stop_at_the_ends() {
        let mut v = values();
        v.graphics.ui_scale = 200.0;
        assert!(!Opt::Scale.change(&mut v, Change::Next));
        assert!(Opt::Scale.change(&mut v, Change::Prev));
        assert_eq!(v.graphics.ui_scale, 175.0);
        // a scale the steps do not have reads as the nearest
        v.graphics.ui_scale = 110.0;
        assert!(matches!(
            Opt::Scale.shown_value(&mut v),
            Shown::Choice("100%")
        ));
    }

    /// au: the auto-potion rows: off by default, a switch each, the thresholds stepping by 5 within 5..95, a slider
    /// tap kept in range, Reset back to the default, all sent as one group
    #[test]
    fn auto_potion_rows_step_and_reset() {
        let mut v = values();
        let mut d = values();
        assert!(matches!(Opt::AutoHp.shown_value(&mut v), Shown::Toggle(false)));
        assert!(Opt::AutoHp.change(&mut v, Change::Flip));
        assert!(v.auto_potion.hp && !v.auto_potion.sp);
        assert!(matches!(Opt::AutoHpBelow.shown_value(&mut v), Shown::Slider(40)));
        assert!(Opt::AutoHpBelow.change(&mut v, Change::Next));
        assert_eq!(v.auto_potion.hp_below, 45);
        assert!(Opt::AutoHpBelow.slide(&mut v, 60));
        assert_eq!(v.auto_potion.hp_below, 60);
        assert!(Opt::AutoSpBelow.slide(&mut v, 100));
        assert_eq!(v.auto_potion.sp_below, BELOW_MAX);
        assert!(!Opt::AutoSpBelow.change(&mut v, Change::Next), "held at the top");
        assert!(Opt::AutoSpBelow.slide(&mut v, 0));
        assert_eq!(v.auto_potion.sp_below, BELOW_MIN);
        assert!(!Opt::AutoSpBelow.change(&mut v, Change::Prev), "held at the bottom");
        assert!(Opt::AutoHpBelow.reset(&mut v, &mut d));
        assert_eq!(v.auto_potion.hp_below, 40);
        assert!([Opt::AutoHp, Opt::AutoHpBelow, Opt::AutoSp, Opt::AutoSpBelow].iter().all(|o| o.group() == Group::AutoPotion));
        assert!(Page::Gameplay.opts().any(|o| o == Opt::AutoSpBelow));
    }

    #[test]
    fn the_hud_choice_stops_at_its_ends() {
        let mut v = values();
        assert!(!Opt::Hud.change(&mut v, Change::Prev));
        assert!(Opt::Hud.change(&mut v, Change::Next));
        assert_eq!(v.hud, HudLayout::Classic);
        assert!(!Opt::Hud.change(&mut v, Change::Next));
    }

    /// kbm: Interface is New or Classic (kept for the next launch); off a desktop host Controls keeps its three
    /// choices (no Mouse & keyboard) and Interface is not shown
    #[test]
    fn the_interface_choice_and_controls_off_a_desktop() {
        let mut v = values();
        assert!(matches!(Opt::Interface.shown_value(&mut v), Shown::Choice("New")));
        assert!(!Opt::Interface.change(&mut v, Change::Prev));
        assert!(Opt::Interface.change(&mut v, Change::Next));
        assert!(v.classic_interface);
        assert!(matches!(Opt::Interface.shown_value(&mut v), Shown::Choice("Classic")));
        assert_eq!(Opt::Interface.group(), Group::Interface);
        let mut d = values();
        assert!(Opt::Interface.reset(&mut v, &mut d));
        assert!(!v.classic_interface);
        // these tests run off a desktop host (no platform::set_desktop_input)
        assert!(!Opt::Interface.shown());
        let mut seen = vec![v.input_mode];
        for _ in 0..3 {
            Opt::InputMode.change(&mut v, Change::Flip);
            seen.push(v.input_mode);
        }
        assert_eq!(seen, [InputMode::Automatic, InputMode::Touch, InputMode::Controller, InputMode::Automatic]);
    }

    #[test]
    fn a_volume_at_zero_is_off_and_back_up_is_on() {
        let mut v = values();
        v.sound.bgm_volume = 0.05;
        assert!(Opt::Music.change(&mut v, Change::Prev));
        assert!(!v.sound.bgm_enabled);
        assert!(Opt::Music.change(&mut v, Change::Next));
        assert!(v.sound.bgm_enabled);
        assert_eq!(percent(v.sound.bgm_volume, v.sound.bgm_enabled), 5);
        // a volume between the steps moves onto them
        v.sound.bgm_volume = 0.29;
        assert!(Opt::Music.change(&mut v, Change::Next));
        assert_eq!(percent(v.sound.bgm_volume, v.sound.bgm_enabled), 30);
        v.sound.bgm_volume = 0.29;
        assert!(Opt::Music.change(&mut v, Change::Prev));
        assert_eq!(percent(v.sound.bgm_volume, v.sound.bgm_enabled), 25);
    }

    #[test]
    fn a_volume_muted_elsewhere_comes_back_at_its_level() {
        let mut v = values();
        v.sound.bgm_enabled = false;
        assert!(matches!(Opt::Music.shown_value(&mut v), Shown::Slider(0)));
        assert!(Opt::Music.change(&mut v, Change::Next));
        assert_eq!(percent(v.sound.bgm_volume, v.sound.bgm_enabled), 80);
    }

    #[test]
    fn reset_puts_the_default_back() {
        let mut l = loaded();
        l.now.graphics.fog = !l.defaults.graphics.fog;
        assert!(Opt::Fog.reset(&mut l.now, &mut l.defaults));
        assert_eq!(l.now.graphics.fog, l.defaults.graphics.fog);
        assert!(!Opt::Fog.reset(&mut l.now, &mut l.defaults));
    }

    #[test]
    fn a_taken_key_swaps_and_a_reserved_one_is_refused() {
        let mut s = waiting();
        s.set_values(values(), values());
        // a bare letter belongs to chat
        assert!(
            s.capture(KeyChord::new("KeyI", false, false, false))
                .is_none()
        );
        assert!(s.is_capturing());
        let alt_q = KeyChord::new("KeyQ", true, false, false);
        let Some(GameEvent::KeyBindingsChanged(keys)) = s.capture(alt_q.clone()) else {
            panic!("no change");
        };
        assert_eq!(keys.get(HotkeyAction::ToggleInventory), Some(&alt_q));
        let alt_e = KeyChord::new("KeyE", true, false, false);
        assert_eq!(keys.get(HotkeyAction::ToggleEquipment), Some(&alt_e));
        assert!(!s.is_capturing());
    }

    #[test]
    fn a_key_back_to_its_default_swaps_too() {
        let mut l = loaded();
        let alt_e = KeyChord::new("KeyE", true, false, false);
        let alt_q = KeyChord::new("KeyQ", true, false, false);
        l.now.keys.set(HotkeyAction::ToggleInventory, alt_q.clone());
        l.now.keys.set(HotkeyAction::ToggleEquipment, alt_e.clone());
        assert!(reset_key(
            HotkeyAction::ToggleInventory,
            &mut l.now,
            &l.defaults
        ));
        assert_eq!(l.now.keys.get(HotkeyAction::ToggleInventory), Some(&alt_e));
        assert_eq!(l.now.keys.get(HotkeyAction::ToggleEquipment), Some(&alt_q));
    }

    #[test]
    fn escape_leaves_a_key_waiting_then_nothing() {
        let mut s = waiting();
        assert!(s.back());
        assert!(!s.back());
    }

    #[test]
    fn the_keep_tap_keeps_the_line_typed() {
        let mut s = on_page(Page::ChatLines);
        frame_on(&mut s, enter(), |_| {});
        assert!(s.is_editing());
        frame_on(&mut s, Keys::default(), |c| c.typed_chars = vec!['h', 'i']);
        let tap = Keys {
            enter: true,
            ..Keys::default()
        };
        let events = frame_on(&mut s, tap, |_| {});
        assert!(!s.is_editing());
        let [GameEvent::ShortcutBindingsChanged(lines)] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(lines[0], "hi");
    }

    #[test]
    fn the_page_keys_do_not_drop_a_line_being_typed() {
        let mut s = on_page(Page::ChatLines);
        frame_on(&mut s, enter(), |_| {});
        frame_on(&mut s, Keys::default(), |c| c.typed_chars = vec!['a']);
        let tab = Keys {
            next_tab: true,
            ..Keys::default()
        };
        frame_on(&mut s, tab, |_| {});
        assert_eq!(s.page, Page::ChatLines);
        assert!(s.is_editing());
    }

    #[test]
    fn a_looks_preset_sets_every_look_and_a_mix_is_custom() {
        use nostalre_game::display::LOOKS_PRESETS;
        let mut v = values();
        v.graphics.looks = LOOKS_PRESETS[1];
        assert!(Opt::LooksPreset.change(&mut v, Change::Next));
        assert_eq!(v.graphics.looks, LOOKS_PRESETS[2]);
        assert!(!Opt::LooksPreset.change(&mut v, Change::Next), "High is the last");
        assert!(Opt::Bloom.change(&mut v, Change::Prev));
        assert_eq!(v.graphics.looks.bloom, 1);
        assert!(matches!(Opt::LooksPreset.shown_value(&mut v), Shown::Choice("Custom")));
        assert!(matches!(Opt::Bloom.shown_value(&mut v), Shown::Choice("Low")));
        assert!(Opt::LooksPreset.change(&mut v, Change::Prev));
        assert_eq!(v.graphics.looks, LOOKS_PRESETS[1], "from Custom, back goes to Low");
        assert!(Opt::SpriteEdges.change(&mut v, Change::Flip));
        assert!(Opt::SpriteEdges.change(&mut v, Change::Flip));
        assert_eq!(v.graphics.looks.sprite_edges, 1, "edges are off or smooth only");
        let mut defaults = values();
        defaults.graphics.looks = LOOKS_PRESETS[0];
        assert!(Opt::Shadows.reset(&mut v, &mut defaults));
        assert_eq!(v.graphics.looks.shadows, 0);
        assert!(Page::Graphics.opts().any(|o| o == Opt::LooksPreset));
    }

    #[test]
    fn the_hud_row_sends_the_layout() {
        let mut s = on_page(Page::Display);
        s.picked = Page::Display.opts().position(|o| o == Opt::Hud).unwrap();
        let right = Keys {
            right: true,
            ..Keys::default()
        };
        let events = frame_on(&mut s, right, |_| {});
        assert!(matches!(
            events.as_slice(),
            [GameEvent::HudLayoutChanged {
                layout: HudLayout::Classic
            }]
        ));
    }

    #[test]
    fn reset_page_puts_every_option_back() {
        let mut s = on_page(Page::Sound);
        if let Some(l) = s.values.as_mut() {
            l.now.sound.stereo = !l.defaults.sound.stereo;
            l.now.sound.bgm_volume = 0.1;
        }
        // "Reset page" sits under the seven pages
        let y = 80.0 + PAGES.len() as f32 * ROW_H + 2.0 * SECTION_GAP + ROW_H / 2.0;
        let events = frame_on(&mut s, Keys::default(), |c| {
            (c.mouse_x, c.mouse_y, c.mouse_clicked) = (100.0, y, true)
        });
        let [GameEvent::SoundSettingsChanged { settings, .. }] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(*settings, values().sound);
    }
}
