use serde::{Deserialize, Serialize};

/// Which HUD the game screen draws: kRO's windows, or our frameless one (`docs/nostalre-hud.md`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HudLayout {
    Classic,
    #[default]
    Modern,
}

/// d18 (iOS): which controls the HUD shows. Automatic: a controller's input switches to the controller's HUD, a
/// finger on the screen back to the touch HUD; Touch and Controller keep one
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InputMode {
    #[default]
    Automatic,
    Touch,
    Controller,
    /// kbm (playtest: "make keyboard and mouse a first-class input"): a desktop's mouse and keyboard: the HUD without
    /// the touch controls, the hotbar along the bottom with its keys (offered on desktop hosts only)
    MouseKeyboard,
}

/// kbm: which controls the HUD is drawn for now (the client keeps it as `UiContext::pad_labels` / `kbm`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    /// the on-screen touch controls
    Touch,
    /// the controller's HUD (its bottom bar, the hints' button glyphs)
    Controller,
    /// no touch controls: the mouse clicks the world, the hotbar along the bottom with its keys
    MouseKeyboard,
}

/// kbm: an input the player just gave
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    /// a keyboard's key (not Escape, the arrows or the volume, which a handheld's own buttons send too)
    Key,
    /// a real mouse moved or clicked (or a host's mouse-made touch)
    Mouse,
    /// a controller's button, stick or trigger
    Pad,
    /// a touchscreen's real finger
    Finger,
}

impl Controls {
    /// kbm: where a launch starts: mouse & keyboard on a desktop host (unless Settings › Controls is Touch), else
    /// the touch controls (the controller's take over at its first input)
    pub fn at_launch(mode: InputMode, desktop: bool) -> Self {
        match mode {
            InputMode::Touch => Self::Touch,
            InputMode::MouseKeyboard if desktop => Self::MouseKeyboard,
            _ if desktop => Self::MouseKeyboard,
            _ => Self::Touch,
        }
    }

    /// kbm: the controls after `input`, given Settings › Controls (`mode`), a desktop host or not, a controller
    /// connected or not. A forced mode holds (Controller only while a controller is connected, d60v); Automatic
    /// follows the input: a controller's to its HUD, a finger to touch, a key to mouse & keyboard on a desktop
    /// (touch elsewhere, as before), a mouse to mouse & keyboard on a desktop (no change elsewhere)
    pub fn after(self, input: InputSource, mode: InputMode, desktop: bool, pad_connected: bool) -> Self {
        match mode {
            InputMode::Touch => return Self::Touch,
            InputMode::MouseKeyboard if desktop => return Self::MouseKeyboard,
            InputMode::Controller if pad_connected => return Self::Controller,
            _ => {}
        }
        match input {
            InputSource::Pad => Self::Controller,
            InputSource::Finger => Self::Touch,
            InputSource::Key if desktop => Self::MouseKeyboard,
            InputSource::Key => Self::Touch,
            InputSource::Mouse if desktop => Self::MouseKeyboard,
            InputSource::Mouse => self,
        }
    }

    /// kbm: the controller went away: back to the controls there are (Controller keeps its HUD until another input,
    /// as before)
    pub fn without_pad(self, mode: InputMode, desktop: bool) -> Self {
        match mode {
            InputMode::Controller => self,
            _ if self != Self::Controller => self,
            _ => Self::at_launch(mode, desktop),
        }
    }
}

#[cfg(test)]
mod kbm_tests {
    use super::{Controls as C, InputMode as M, InputSource as I};

    #[test]
    fn a_desktop_starts_in_mouse_and_keyboard_and_ios_on_touch() {
        assert_eq!(C::at_launch(M::Automatic, true), C::MouseKeyboard);
        assert_eq!(C::at_launch(M::Touch, true), C::Touch);
        assert_eq!(C::at_launch(M::Controller, true), C::MouseKeyboard);
        assert_eq!(C::at_launch(M::Automatic, false), C::Touch);
        // not offered off a desktop: it reads as Automatic
        assert_eq!(C::at_launch(M::MouseKeyboard, false), C::Touch);
    }

    #[test]
    fn automatic_on_a_desktop_follows_the_input() {
        for from in [C::Touch, C::Controller, C::MouseKeyboard] {
            assert_eq!(from.after(I::Key, M::Automatic, true, true), C::MouseKeyboard);
            assert_eq!(from.after(I::Mouse, M::Automatic, true, true), C::MouseKeyboard);
            assert_eq!(from.after(I::Pad, M::Automatic, true, true), C::Controller);
            // only a touchscreen's real finger brings the touch controls
            assert_eq!(from.after(I::Finger, M::Automatic, true, false), C::Touch);
        }
    }

    #[test]
    fn forced_modes_hold() {
        for input in [I::Key, I::Mouse, I::Pad, I::Finger] {
            for from in [C::Touch, C::Controller, C::MouseKeyboard] {
                assert_eq!(from.after(input, M::Touch, true, true), C::Touch);
                assert_eq!(from.after(input, M::MouseKeyboard, true, true), C::MouseKeyboard);
                assert_eq!(from.after(input, M::Controller, true, true), C::Controller);
                assert_eq!(from.after(input, M::Controller, false, true), C::Controller);
            }
        }
        // Controller without a controller: the other inputs still bring their controls (d60v)
        assert_eq!(C::Controller.after(I::Key, M::Controller, true, false), C::MouseKeyboard);
        assert_eq!(C::Controller.after(I::Finger, M::Controller, false, false), C::Touch);
    }

    #[test]
    fn ios_is_unchanged() {
        // off a desktop: a key is touch (pad_labels off) as before, a mouse changes nothing, a controller its HUD
        assert_eq!(C::Controller.after(I::Key, M::Automatic, false, true), C::Touch);
        assert_eq!(C::Controller.after(I::Mouse, M::Automatic, false, true), C::Controller);
        assert_eq!(C::Touch.after(I::Mouse, M::Automatic, false, false), C::Touch);
        assert_eq!(C::Touch.after(I::Pad, M::Automatic, false, true), C::Controller);
        assert_eq!(C::Controller.after(I::Finger, M::Automatic, false, true), C::Touch);
        // Touch holds against the controller; Controller against a key and a finger while one is connected
        assert_eq!(C::Touch.after(I::Pad, M::Touch, false, true), C::Touch);
        assert_eq!(C::Controller.after(I::Key, M::Controller, false, true), C::Controller);
        // never mouse & keyboard
        for input in [I::Key, I::Mouse, I::Pad, I::Finger] {
            for mode in [M::Automatic, M::Touch, M::Controller, M::MouseKeyboard] {
                for from in [C::Touch, C::Controller] {
                    assert_ne!(from.after(input, mode, false, true), C::MouseKeyboard);
                    assert_ne!(from.after(input, mode, false, false), C::MouseKeyboard);
                }
            }
        }
    }

    #[test]
    fn a_controller_gone_leaves_the_controls_there_are() {
        assert_eq!(C::Controller.without_pad(M::Automatic, true), C::MouseKeyboard);
        assert_eq!(C::Controller.without_pad(M::Automatic, false), C::Touch);
        assert_eq!(C::Controller.without_pad(M::Controller, true), C::Controller);
        assert_eq!(C::MouseKeyboard.without_pad(M::Automatic, true), C::MouseKeyboard);
        assert_eq!(C::Touch.without_pad(M::Automatic, true), C::Touch);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayOptions {
    pub show_other_damage: bool,
    pub show_other_cast_bars: bool,
    pub hide_name_player: bool,
    pub hide_name_monster: bool,
    pub hide_name_npc: bool,
    pub show_level_aura: bool,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            show_other_damage: true,
            show_other_cast_bars: true,
            hide_name_player: false,
            hide_name_monster: false,
            hide_name_npc: false,
            show_level_aura: true,
        }
    }
}

/// The graphics options changed together: the classic Graphic Settings window, the menu's Settings, the chat
/// commands (`/effect`, `/fog`...)
#[derive(Debug, Clone, Default)]
pub struct GraphicsSettings {
    /// Percent
    pub ui_scale: f32,
    pub fullscreen: bool,
    pub fog: bool,
    pub show_skill_effects: bool,
    pub display: DisplayOptions,
    pub snap: crate::cursor::MouseSnapPrefs,
    pub refuse_trade: bool,
    pub refuse_party_invite: bool,
    /// Bold name plates
    pub accessibility: bool,
    pub filter_world: bool,
    pub filter_effects: bool,
    pub filter_sprites: bool,
    pub sprite_upscale: bool,
    /// mK: Settings › Graphics › Looks
    pub looks: Looks,
}

/// mK: the modern looks, each optional (Settings › Graphics › Looks). Levels are 0 Off, 1 Low, 2 High; sprite edges
/// 0 Pixel, 1 Smooth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// Low: torches light the ground and walls and flicker, characters take the light around them; High: also a
    /// sky/ground fill on the ground and buildings
    pub lighting: u8,
    /// a glow around bright parts
    pub bloom: u8,
    /// Low: a mild tone curve, saturation and warmth; High: stronger, with a vignette
    pub grade: u8,
    /// 0 the classic shadow sprite; Low: soft shadows that lie on the ground; High: cast away from the sun
    pub shadows: u8,
    /// rounded diagonals on magnified sprites
    pub sprite_edges: u8,
}

/// mK: a Looks preset (Off, Low, High) and its levels
pub const LOOKS_PRESETS: [Looks; 3] = [
    Looks { lighting: 0, bloom: 0, grade: 0, shadows: 0, sprite_edges: 0 },
    // the phone's: nothing that needs a pass over the whole screen
    Looks { lighting: 1, bloom: 0, grade: 0, shadows: 1, sprite_edges: 1 },
    Looks { lighting: 2, bloom: 2, grade: 2, shadows: 2, sprite_edges: 1 },
];

impl Looks {
    /// The preset these levels are (0 Off, 1 Low, 2 High), None: Custom
    pub fn preset(&self) -> Option<u8> {
        LOOKS_PRESETS.iter().position(|p| p == self).map(|i| i as u8)
    }

    /// Low on a handheld (the phone, the Deck), High elsewhere
    pub fn platform_default() -> Self {
        if nostalre_resources::platform::handheld() { LOOKS_PRESETS[1] } else { LOOKS_PRESETS[2] }
    }
}

impl Default for Looks {
    fn default() -> Self {
        Self::platform_default()
    }
}

/// The sound options changed together: the classic Sound window, the menu's Settings
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoundSettings {
    /// 0 to 1
    pub bgm_volume: f32,
    pub sfx_volume: f32,
    pub bgm_enabled: bool,
    pub sfx_enabled: bool,
    pub stereo: bool,
    pub play_when_unfocused: bool,
}
