//! iOS's on-screen keyboard: up while a text input has the keyboard (ui-core's keyboard owner), and the player can
//! always put it away again:
//! - Done on the keyboard's bar (winit's iOS view), or iOS hiding it any other way: winit sends Ime::Disabled and
//!   the text input lets go of the focus;
//! - Return: the window takes it as Enter (chat sends, a dialog confirms), and an input still focused after it lets
//!   go;
//! - a tap anywhere but on the text input lets go of it (the tap then does what it does: walk, a button).
//!
//! Its bar shows the text being typed, as the input itself may be under the keyboard.
//!
//! Put away, the keyboard stays down for that input until the player taps the input itself: a dialog that gives
//! its input the focus every frame (the shop's amount popup) would otherwise bring it straight back up.
//!
//! d57b: a tap off the input that puts the keyboard away keeps the layout raised (`raised`) until the frame after
//! the finger lifts: a prompt drawn above the keyboard (the amount popup, a dialog's input) stays where it was
//! under the finger, so the tap presses what it landed on (the popup's OK) instead of what the prompt's move to
//! the screen's middle put there.
//!
//! kg: a digits-only input (an amount, a price, zeny: TextInput::numeric_only) brings up the number pad; the
//! keyboard is set to it before it is asked up, and one already up changes over when the focus moves between a
//! digits field and a text one. The number pad has no Return: the bar's Done puts it away, and the prompt's own OK
//! (one tap, as above) confirms.

use nostalre_ui::rect::Rect;

#[derive(Default)]
pub(crate) struct IosKeyboard {
    /// The keyboard was asked up (and not put away since)
    pub(crate) shown: bool,
    /// Return was typed since the last frame
    pub(crate) entered: bool,
    /// What the keyboard's bar shows
    pub(crate) preview: String,
    /// The input the keyboard was put away from: no keyboard for it until it is tapped
    pub(crate) suppressed: Option<u32>,
    /// The input that had the keyboard last frame
    owner: Option<u32>,
    /// A tap off the input put the keyboard away and its finger is still down (or lifted this frame): the layout
    /// stays raised under it
    held: bool,
    /// That finger lifted: the layout comes down after this frame
    lifted: bool,
    /// When `held` began (a lift that never comes, a cancelled touch, lets it go after `HELD_AT_MOST`)
    held_at: Option<std::time::Instant>,
    /// The keyboard was last set to the number pad
    pub(crate) numeric: bool,
}

/// The longest the layout stays raised under a finger that put the keyboard away
const HELD_AT_MOST: std::time::Duration = std::time::Duration::from_secs(3);

/// What the frame asks of the keyboard
#[derive(Debug, PartialEq)]
pub(crate) enum KeyboardChange {
    Show,
    Hide,
    /// Let go of the text input's focus and put the keyboard away
    DropFocus,
}

impl IosKeyboard {
    /// After a frame was built: `field`, the text input that has the keyboard (where it was drawn, what it shows)
    #[cfg(test)]
    pub(crate) fn frame(&mut self, field: Option<&(Rect, String)>) -> Option<KeyboardChange> {
        self.frame_for(field, field.map(|_| 0))
    }

    /// `frame` with the widget id of the input that has the keyboard (`owner`)
    pub(crate) fn frame_for(
        &mut self,
        field: Option<&(Rect, String)>,
        owner: Option<u32>,
    ) -> Option<KeyboardChange> {
        // another input (or none) has the keyboard: the one put away may have it again later
        if owner != self.suppressed {
            self.suppressed = None;
        }
        self.owner = owner;
        // the frame that took the tap's lift was built raised: the layout may come down now
        if std::mem::take(&mut self.lifted) || self.held_at.is_some_and(|at| at.elapsed() >= HELD_AT_MOST) {
            self.held = false;
            self.held_at = None;
        }
        let field = field.filter(|_| self.suppressed.is_none());
        let entered = std::mem::take(&mut self.entered);
        match (self.shown, field) {
            // Return typed and the input still has the keyboard (a name field): done with it
            (true, Some(_)) if entered => {
                self.shown = false;
                self.suppressed = self.owner;
                Some(KeyboardChange::DropFocus)
            }
            (false, Some(_)) => {
                self.shown = true;
                self.held = false;
                Some(KeyboardChange::Show)
            }
            (true, None) => {
                self.shown = false;
                Some(KeyboardChange::Hide)
            }
            _ => None,
        }
    }

    /// Before `frame_for`: the number pad (`true`) or the letters for the input that has the keyboard, when that
    /// changes. With no input the last kind stays (the keyboard going down does not change over on its way).
    pub(crate) fn kind_for(&mut self, field: Option<&(Rect, String)>, numeric: bool) -> Option<bool> {
        (field.is_some() && numeric != self.numeric).then(|| {
            self.numeric = numeric;
            numeric
        })
    }

    /// kb: the input that had the keyboard last frame
    pub(crate) fn owner(&self) -> Option<u32> {
        self.owner
    }

    /// kb: `owner`'s keyboard waits (a number the controller's D-pad steps) until it is tapped or asked up
    pub(crate) fn hold(&mut self, owner: Option<u32>) {
        self.suppressed = owner;
    }

    /// kb: the input that waits for its keyboard gets it next frame (the controller's X)
    pub(crate) fn release_hold(&mut self) {
        self.suppressed = None;
    }

    /// kb: the input that has the focus waits for its keyboard (put away, or a number not asked up yet)
    pub(crate) fn waiting(&self) -> bool {
        !self.shown && self.suppressed.is_some() && self.suppressed == self.owner
    }

    /// The left button pressed at `at` (UI pixels): a tap off the text input lets go of it
    pub(crate) fn pressed(&mut self, at: (f32, f32), field: Option<&(Rect, String)>) -> Option<KeyboardChange> {
        match field {
            Some((rect, _)) if self.shown && !rect.contains(at.0, at.1) => {
                self.shown = false;
                self.suppressed = self.owner;
                self.held = true;
                self.lifted = false;
                self.held_at = Some(std::time::Instant::now());
                Some(KeyboardChange::DropFocus)
            }
            // another finger: the one that put the keyboard away is gone
            _ if self.held && !self.shown && !self.lifted => {
                self.lifted = true;
                if let Some((rect, _)) = field
                    && self.suppressed.is_some()
                    && rect.contains(at.0, at.1)
                {
                    self.suppressed = None;
                }
                None
            }
            // the input put away is tapped: its keyboard comes back next frame
            Some((rect, _)) if !self.shown && self.suppressed.is_some() && rect.contains(at.0, at.1) => {
                self.suppressed = None;
                None
            }
            _ => None,
        }
    }

    /// The left button let go (a finger lifted)
    pub(crate) fn released(&mut self) {
        if self.held {
            self.lifted = true;
        }
    }

    /// The layout is raised above the keyboard: while it is up, and under a finger whose tap put it away
    pub(crate) fn raised(&self) -> bool {
        self.shown || self.held
    }

    /// iOS put the keyboard away (Done, or the system): the text input lets go if the game still wanted it
    pub(crate) fn dismissed(&mut self) -> Option<KeyboardChange> {
        if self.shown {
            self.shown = false;
            self.suppressed = self.owner;
            // already down: only the focus to drop
            Some(KeyboardChange::DropFocus)
        } else {
            None
        }
    }

    /// The text for the keyboard's bar, when it changed
    pub(crate) fn preview(&mut self, field: Option<&(Rect, String)>) -> Option<String> {
        let text = field.map(|(_, text)| text.clone())?;
        (text != self.preview).then(|| {
            self.preview = text.clone();
            text
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> (Rect, String) {
        (Rect::new(100.0, 100.0, 96.0, 18.0), "Hero".to_string())
    }

    #[test]
    fn up_while_an_input_has_the_keyboard_down_when_none_has() {
        let mut kb = IosKeyboard::default();
        assert_eq!(kb.frame(None), None);
        assert_eq!(kb.frame(Some(&field())), Some(KeyboardChange::Show));
        assert_eq!(kb.frame(Some(&field())), None);
        // chat sent with Return: its input is gone
        assert_eq!(kb.frame(None), Some(KeyboardChange::Hide));
        assert!(!kb.shown);
    }

    #[test]
    fn return_in_an_input_that_stays_lets_go_of_it() {
        let mut kb = IosKeyboard::default();
        kb.frame(Some(&field()));
        kb.entered = true;
        assert_eq!(kb.frame(Some(&field())), Some(KeyboardChange::DropFocus));
        // the next frame no input has it: nothing more to do
        assert_eq!(kb.frame(None), None);
    }

    #[test]
    fn a_tap_off_the_input_lets_go_a_tap_on_it_does_not() {
        let mut kb = IosKeyboard::default();
        kb.frame(Some(&field()));
        assert_eq!(kb.pressed((120.0, 108.0), Some(&field())), None);
        assert_eq!(kb.pressed((500.0, 300.0), Some(&field())), Some(KeyboardChange::DropFocus));
        assert!(!kb.shown);
        // a tap while the keyboard is down changes nothing
        assert_eq!(kb.pressed((500.0, 300.0), Some(&field())), None);
    }

    #[test]
    fn done_or_ios_hiding_it_lets_go_but_not_when_the_game_put_it_away() {
        let mut kb = IosKeyboard::default();
        kb.frame(Some(&field()));
        assert_eq!(kb.dismissed(), Some(KeyboardChange::DropFocus));
        // the game's own hide also comes back as Ime::Disabled: nothing to do then
        assert_eq!(kb.dismissed(), None);
    }

    #[test]
    fn reopened_by_focusing_the_input_again() {
        let mut kb = IosKeyboard::default();
        kb.frame(Some(&field()));
        kb.dismissed();
        assert_eq!(kb.frame(None), None);
        assert_eq!(kb.frame(Some(&field())), Some(KeyboardChange::Show));
    }

    #[test]
    fn put_away_it_stays_down_for_an_input_that_takes_the_focus_back_until_that_input_is_tapped() {
        let mut kb = IosKeyboard::default();
        let amount = Some(709);
        assert_eq!(kb.frame_for(Some(&field()), amount), Some(KeyboardChange::Show));
        // Done (✓): the popup gives its input the focus again every frame
        assert_eq!(kb.dismissed(), Some(KeyboardChange::DropFocus));
        for _ in 0..5 {
            assert_eq!(kb.frame_for(Some(&field()), amount), None);
        }
        // a tap elsewhere changes nothing; a tap on the input brings it back
        assert_eq!(kb.pressed((500.0, 300.0), Some(&field())), None);
        assert_eq!(kb.frame_for(Some(&field()), amount), None);
        assert_eq!(kb.pressed((120.0, 108.0), Some(&field())), None);
        assert_eq!(kb.frame_for(Some(&field()), amount), Some(KeyboardChange::Show));
    }

    #[test]
    fn put_away_by_return_or_a_tap_off_it_stays_down_too_and_another_input_still_gets_it() {
        let mut kb = IosKeyboard::default();
        kb.frame_for(Some(&field()), Some(709));
        kb.entered = true;
        assert_eq!(kb.frame_for(Some(&field()), Some(709)), Some(KeyboardChange::DropFocus));
        assert_eq!(kb.frame_for(Some(&field()), Some(709)), None);
        // the popup closes, the chat's input is focused: the keyboard comes up for it
        assert_eq!(kb.frame_for(None, None), None);
        assert_eq!(kb.frame_for(Some(&field()), Some(301)), Some(KeyboardChange::Show));
        assert_eq!(kb.pressed((500.0, 300.0), Some(&field())), Some(KeyboardChange::DropFocus));
        assert_eq!(kb.frame_for(Some(&field()), Some(301)), None);
    }

    #[test]
    fn a_tap_that_puts_the_keyboard_away_keeps_the_layout_raised_until_the_frame_after_its_lift() {
        let mut kb = IosKeyboard::default();
        let amount = Some(709);
        kb.frame_for(Some(&field()), amount);
        assert!(kb.raised());
        // the finger lands on the popup's OK, off the input: the keyboard goes, the popup stays where it is
        assert_eq!(kb.pressed((500.0, 300.0), Some(&field())), Some(KeyboardChange::DropFocus));
        assert!(!kb.shown);
        assert!(kb.raised());
        // frames while the finger is down: still raised
        assert_eq!(kb.frame_for(Some(&field()), amount), None);
        assert!(kb.raised());
        // it lifts: the frame that takes the lift is still built raised (the tap lands on OK)...
        kb.released();
        assert!(kb.raised());
        assert_eq!(kb.frame_for(None, None), None);
        // ...and the next one is not
        assert!(!kb.raised());
        // a lift with no such tap changes nothing
        kb.released();
        assert_eq!(kb.frame_for(None, None), None);
        assert!(!kb.raised());
    }

    #[test]
    fn return_and_done_do_not_hold_the_layout_up() {
        let mut kb = IosKeyboard::default();
        kb.frame_for(Some(&field()), Some(709));
        kb.entered = true;
        assert_eq!(kb.frame_for(Some(&field()), Some(709)), Some(KeyboardChange::DropFocus));
        assert!(!kb.raised());
        kb.suppressed = None;
        kb.frame_for(Some(&field()), Some(709));
        kb.dismissed();
        assert!(!kb.raised());
    }

    #[test]
    fn a_digits_field_gets_the_number_pad_before_its_keyboard_comes_up_and_a_text_one_the_letters() {
        let mut kb = IosKeyboard::default();
        // the amount popup's field: the number pad, then the keyboard
        assert_eq!(kb.kind_for(Some(&field()), true), Some(true));
        assert_eq!(kb.frame_for(Some(&field()), Some(709)), Some(KeyboardChange::Show));
        assert_eq!(kb.kind_for(Some(&field()), true), None);
        // the popup closes: no change on the way down
        assert_eq!(kb.kind_for(None, false), None);
        assert_eq!(kb.frame_for(None, None), Some(KeyboardChange::Hide));
        // the chat's line: the letters
        assert_eq!(kb.kind_for(Some(&field()), false), Some(false));
        assert_eq!(kb.frame_for(Some(&field()), Some(301)), Some(KeyboardChange::Show));
        // focus straight from the chat to a zeny field with the keyboard up: changes over, stays up
        assert_eq!(kb.kind_for(Some(&field()), true), Some(true));
        assert_eq!(kb.frame_for(Some(&field()), Some(812)), None);
        assert!(kb.shown);
    }

    /// kb: a number field in controller mode waits for its keyboard (the D-pad steps it) until X asks it up; put
    /// away again it waits again; another field is not held
    #[test]
    fn a_held_field_waits_until_asked_up() {
        let mut kb = IosKeyboard::default();
        let amount = Some(709);
        kb.hold(amount);
        for _ in 0..3 {
            assert_eq!(kb.frame_for(Some(&field()), amount), None);
            assert!(kb.waiting());
        }
        kb.release_hold();
        assert!(!kb.waiting());
        assert_eq!(kb.frame_for(Some(&field()), amount), Some(KeyboardChange::Show));
        assert_eq!(kb.owner(), amount);
        // B on the empty field (the glass keyboard's close, as iOS's Done)
        assert_eq!(kb.dismissed(), Some(KeyboardChange::DropFocus));
        assert_eq!(kb.frame_for(Some(&field()), amount), None);
        assert!(kb.waiting());
        // a tap (the controller's A) on it brings it back
        assert_eq!(kb.pressed((120.0, 108.0), Some(&field())), None);
        assert_eq!(kb.frame_for(Some(&field()), amount), Some(KeyboardChange::Show));
        // a text field focused next is not held
        kb.hold(amount);
        assert_eq!(kb.frame_for(Some(&field()), Some(301)), None, "already up: it stays for the next field");
        assert!(!kb.waiting());
    }

    #[test]
    fn the_bar_follows_the_text() {
        let mut kb = IosKeyboard::default();
        assert_eq!(kb.preview(Some(&field())), Some("Hero".to_string()));
        assert_eq!(kb.preview(Some(&field())), None);
        assert_eq!(kb.preview(None), None);
    }
}
