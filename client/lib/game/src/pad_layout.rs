//! cl (d57m): the controller layout of the console scheme (iOS, the Deck) as one registry: every (layer, button,
//! gesture) the field reads and what it does. `client/src/input/console.rs` dispatches the field's presses through
//! [`lookup`], the Settings › Controls page draws its diagram from [`BINDINGS`], and a unit test fails when two
//! actions share a binding in the same layer (au and sg both took View + L3 on one day in d57l, and nothing caught it).
//!
//! The layout (the revised hybrid, docs/CONTROLLER-LAYOUT-PROPOSAL.md option C):
//! - Three hotbar sets of eight: X Y B RT and the D-pad's Up Right Down Left. Bare: set 1. LT held (or latched by a
//!   tap, Comfort › LT: Toggle): set 2. LT + LB held: set 3. 24 quick slots, any skill or item.
//! - Set N's eight are hotbar slots `12 (N-1) + 0..8` (the 36-slot bar's pages of twelve, ts): the faces 0-3, the
//!   D-pad 4-7. Slots 9-12 of each set are on the wheel's Items page.
//! - Slow and social things are on the View wheel (hold View): Actions, Emotes, Shortcuts, Gear sets, Items,
//!   Minimap. L3's tap is free (the minimap moved to the wheel); L3 held peeks the quest tracker.
use std::time::Duration;

/// cl (cb conflict 14): one hold time for every hold: the wheel (View), the quest peek (L3), the breakdown (R3),
/// an empty slot's picker; LT let go sooner is a tap (its Toggle latch)
pub const HOLD: Duration = Duration::from_millis(400);

/// A controller button, by its function (after Swap A/B and the Comfort remap), Xbox names
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    LB,
    RB,
    LT,
    RT,
    L3,
    R3,
    Menu,
    View,
    Up,
    Right,
    Down,
    Left,
}

impl PadButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::X => "X",
            Self::Y => "Y",
            Self::LB => "LB",
            Self::RB => "RB",
            Self::LT => "LT",
            Self::RT => "RT",
            Self::L3 => "L3",
            Self::R3 => "R3",
            Self::Menu => "Menu",
            Self::View => "View",
            Self::Up => "Up",
            Self::Right => "Right",
            Self::Down => "Down",
            Self::Left => "Left",
        }
    }
}

/// A set's eight buttons in slot order: X Y B RT, then the D-pad's Up Right Down Left
pub const SLOT_BUTTONS: [PadButton; 8] =
    [PadButton::X, PadButton::Y, PadButton::B, PadButton::RT, PadButton::Up, PadButton::Right, PadButton::Down, PadButton::Left];
/// The hotbar's slots a set has (its page of the 36), of which the controller's buttons reach the first eight
pub const SET_STRIDE: usize = crate::hotkey::PAD_SET_SLOTS;
/// Sets the buttons reach
pub const SETS: u8 = 3;

/// The hotbar slot `button` fires in set `set` (0-2): `None` for a button that is no slot
pub fn slot_of(set: u8, button: PadButton) -> Option<usize> {
    let i = SLOT_BUTTONS.iter().position(|&b| b == button)?;
    Some(SET_STRIDE * usize::from(set.min(SETS - 1)) + i)
}

/// The wheel's Items page: each set's slots 9-12 (the ones no button reaches), set by set
pub fn extra_slots() -> Vec<usize> {
    (0..usize::from(SETS)).flat_map(|s| (8..SET_STRIDE).map(move |i| SET_STRIDE * s + i)).collect()
}

/// What else is held when a button goes down: the layer its press is read in
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Nothing held: set 1
    Bare,
    /// LT held, or latched (Toggle): set 2
    Lt,
    /// LT and LB held: set 3
    LtLb,
    /// LB and RB together
    Shoulders,
    /// View held, the wheel not up yet (its chords)
    View,
    /// The wheel up (View held past HOLD, or left open on a submenu)
    Wheel,
    /// Skills' "To bar" picker
    Picker,
}

impl Layer {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bare => "Field",
            Self::Lt => "LT held: set 2",
            Self::LtLb => "LT + LB held: set 3",
            Self::Shoulders => "LB + RB",
            Self::View => "View held",
            Self::Wheel => "Quick menu open",
            Self::Picker => "To bar picker",
        }
    }

    /// The layers whose missing buttons read as the bare field's (a modifier passes the rest through)
    fn falls_through(self) -> bool {
        matches!(self, Self::Lt | Self::LtLb)
    }
}

/// How the button is used
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gesture {
    Press,
    /// Let go before HOLD
    Tap,
    /// Held past HOLD
    Hold,
}

/// What a binding does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAction {
    /// The soft target's action: attack, talk, pick up, a player's menu
    Context,
    /// A hotbar slot (0-35)
    Slot(usize),
    TargetPrev,
    TargetNext,
    ClearTarget,
    /// LT itself: set 2 while held (a tap latches it with Comfort's Toggle)
    Set2,
    /// LB under LT: set 3 while held (not a target step)
    Set3,
    CameraReset,
    Breakdown,
    QuestPeek,
    Menu,
    Cursor,
    Wheel,
    HpPotion,
    SpPotion,
    QuestTracker,
    AutoPotion,
    NewestPickup,
    MarkJunk,
    SitStand,
    GearPrev,
    GearNext,
    /// d36's move lab (NOSTALRE_MOVE_PROTO=1 only)
    LabMode,
    /// Nothing: a button left free
    Free,
    WheelEnter,
    WheelBack,
    WheelPagePrev,
    WheelPageNext,
    WheelStepPrev,
    WheelStepNext,
    WheelClose,
    PickerPut(u8),
    PickerSetPrev,
    PickerSetNext,
    PickerEnter,
    PickerBack,
    PickerMove,
}

impl PadAction {
    /// The diagram's words for it
    pub fn label(self) -> String {
        match self {
            Self::Context => "Attack / talk / pick up".into(),
            Self::Slot(i) => format!("Slot {} (set {})", i % SET_STRIDE + 1, i / SET_STRIDE + 1),
            Self::TargetPrev => "Target left".into(),
            Self::TargetNext => "Target right".into(),
            Self::ClearTarget => "Clear target".into(),
            Self::Set2 => "Set 2 (hold)".into(),
            Self::Set3 => "Set 3 (with LT)".into(),
            Self::CameraReset => "Camera reset".into(),
            Self::Breakdown => "Target breakdown".into(),
            Self::QuestPeek => "Quest tracker peek".into(),
            Self::Menu => "Menu".into(),
            Self::Cursor => "Cursor".into(),
            Self::Wheel => "Quick menu".into(),
            Self::HpPotion => "Best HP potion".into(),
            Self::SpPotion => "Best SP potion".into(),
            Self::QuestTracker => "Quest tracker".into(),
            Self::AutoPotion => "Auto-potion on/off".into(),
            Self::NewestPickup => "Newest pickup".into(),
            Self::MarkJunk => "Mark pickup junk".into(),
            Self::SitStand => "Sit / Stand".into(),
            Self::GearPrev => "Previous gear set".into(),
            Self::GearNext => "Next gear set".into(),
            Self::LabMode => "Move lab (dev)".into(),
            Self::Free => "Free".into(),
            Self::WheelEnter => "Open / pick".into(),
            Self::WheelBack => "Back".into(),
            Self::WheelPagePrev => "Page back".into(),
            Self::WheelPageNext => "Next page".into(),
            Self::WheelStepPrev => "Point left".into(),
            Self::WheelStepNext => "Point right".into(),
            Self::WheelClose => "Close".into(),
            Self::PickerPut(f) => format!("Put on {}", SLOT_BUTTONS[usize::from(f.min(7))].label()),
            Self::PickerSetPrev => "Set back".into(),
            Self::PickerSetNext => "Next set".into(),
            Self::PickerEnter => "Put on the picked".into(),
            Self::PickerBack => "Back".into(),
            Self::PickerMove => "Pick a slot".into(),
        }
    }
}

/// One binding
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub layer: Layer,
    pub button: PadButton,
    pub gesture: Gesture,
    pub action: PadAction,
}

const fn b(layer: Layer, button: PadButton, gesture: Gesture, action: PadAction) -> Binding {
    Binding { layer, button, gesture, action }
}

use Gesture::{Hold, Press, Tap};
use Layer::*;
use PadAction as Act;
use PadButton as P;

/// Every binding of the field, the wheel and the picker. The sets' slots are added by [`all`].
pub const BINDINGS: &[Binding] = &[
    // the bare field
    b(Bare, P::A, Press, Act::Context),
    b(Bare, P::LB, Press, Act::TargetPrev),
    b(Bare, P::RB, Press, Act::TargetNext),
    b(Bare, P::LT, Press, Act::Set2),
    b(Bare, P::Menu, Press, Act::Menu),
    b(Bare, P::View, Tap, Act::Cursor),
    b(Bare, P::View, Hold, Act::Wheel),
    // cl: L3's tap was the minimap's view (now on the wheel's Minimap page): free
    b(Bare, P::L3, Tap, Act::Free),
    b(Bare, P::L3, Hold, Act::QuestPeek),
    b(Bare, P::R3, Tap, Act::CameraReset),
    b(Bare, P::R3, Hold, Act::Breakdown),
    // LT held: LB is set 3's modifier (cb conflict 5: only while LT is *held*; latched, LB targets)
    b(Lt, P::LB, Press, Act::Set3),
    b(Lt, P::RB, Press, Act::TargetNext),
    b(LtLb, P::RB, Press, Act::TargetNext),
    b(Shoulders, P::LB, Press, Act::ClearTarget),
    b(Shoulders, P::RB, Press, Act::ClearTarget),
    // View held (before the wheel is up): the chords
    b(View, P::A, Press, Act::HpPotion),
    b(View, P::B, Press, Act::SpPotion),
    b(View, P::Y, Press, Act::QuestTracker),
    b(View, P::X, Press, Act::LabMode),
    b(View, P::Up, Press, Act::SitStand),
    b(View, P::Down, Press, Act::AutoPotion),
    b(View, P::Left, Press, Act::GearPrev),
    b(View, P::Right, Press, Act::GearNext),
    b(View, P::R3, Press, Act::NewestPickup),
    b(View, P::L3, Press, Act::MarkJunk),
    // the wheel up: the right stick points; A opens a submenu or picks, B goes back
    b(Wheel, P::A, Press, Act::WheelEnter),
    b(Wheel, P::B, Press, Act::WheelBack),
    b(Wheel, P::LB, Press, Act::WheelPagePrev),
    b(Wheel, P::RB, Press, Act::WheelPageNext),
    b(Wheel, P::Left, Press, Act::WheelStepPrev),
    b(Wheel, P::Right, Press, Act::WheelStepNext),
    b(Wheel, P::View, Press, Act::WheelClose),
    b(Wheel, P::Menu, Press, Act::WheelClose),
    // Skills' To bar picker: every slot of every set (cb conflict 10)
    b(Picker, P::X, Press, Act::PickerPut(0)),
    b(Picker, P::Y, Press, Act::PickerPut(1)),
    b(Picker, P::RT, Press, Act::PickerPut(3)),
    b(Picker, P::A, Press, Act::PickerEnter),
    b(Picker, P::B, Press, Act::PickerBack),
    b(Picker, P::LB, Press, Act::PickerSetPrev),
    b(Picker, P::RB, Press, Act::PickerSetNext),
    b(Picker, P::Up, Press, Act::PickerMove),
    b(Picker, P::Right, Press, Act::PickerMove),
    b(Picker, P::Down, Press, Act::PickerMove),
    b(Picker, P::Left, Press, Act::PickerMove),
];

/// The sets' eight buttons in their layers
fn set_bindings() -> impl Iterator<Item = Binding> {
    [(Bare, 0u8), (Lt, 1), (LtLb, 2)].into_iter().flat_map(|(layer, set)| {
        SLOT_BUTTONS.iter().map(move |&button| b(layer, button, Press, Act::Slot(slot_of(set, button).unwrap_or(0))))
    })
}

/// Every binding: [`BINDINGS`] and the sets' slots
pub fn all() -> Vec<Binding> {
    set_bindings().chain(BINDINGS.iter().copied()).collect()
}

/// What `button` does in `layer` (a modifier's layer passes the buttons it does not take to the bare field's)
pub fn lookup(layer: Layer, button: PadButton, gesture: Gesture) -> Option<PadAction> {
    let find = |layer| {
        if gesture == Press && let Some(set) = set_of_layer(layer) {
            if let Some(slot) = slot_of(set, button) {
                return Some(Act::Slot(slot));
            }
        }
        BINDINGS.iter().find(|x| x.layer == layer && x.button == button && x.gesture == gesture).map(|x| x.action)
    };
    find(layer).or_else(|| if layer.falls_through() { find(Bare) } else { None })
}

fn set_of_layer(layer: Layer) -> Option<u8> {
    match layer {
        Bare => Some(0),
        Lt => Some(1),
        LtLb => Some(2),
        _ => None,
    }
}

/// What is held as a button goes down
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub lt: bool,
    /// LT latched by a tap (Comfort › LT: Toggle)
    pub lt_latched: bool,
    pub lb: bool,
    pub rb: bool,
    /// View held (the wheel not up yet)
    pub view: bool,
    pub wheel: bool,
}

/// The set the slot buttons fire now: 0 bare, 1 LT (held or latched), 2 LT + LB *held*
pub fn active_set(h: Held) -> u8 {
    match (h.lt, h.lt_latched, h.lb) {
        (true, _, true) => 2,
        (true, _, _) | (_, true, _) => 1,
        _ => 0,
    }
}

/// The layer `button`'s press is read in
pub fn layer_for(h: Held, button: PadButton) -> Layer {
    if h.wheel {
        return Wheel;
    }
    if h.view {
        return View;
    }
    let shoulder = matches!(button, P::LB | P::RB);
    // LB + RB clear the target, unless LT is held (then LB is set 3's)
    if shoulder && !h.lt && ((button == P::LB && h.rb) || (button == P::RB && h.lb)) {
        return Shoulders;
    }
    // cb conflict 5: a latched LT keeps LB and RB the targets'
    if shoulder && !h.lt {
        return Bare;
    }
    match active_set(h) {
        2 if button != P::LB => LtLb,
        0 => Bare,
        _ => Lt,
    }
}

/// The Controls page's words for `button` in the field: its press (a set's slot by number), tap, hold, and what LT
/// or the other shoulder change
pub fn describe(button: PadButton) -> String {
    let mut parts: Vec<String> = Vec::new();
    match lookup(Bare, button, Press) {
        Some(Act::Slot(s)) => parts.push(format!("Slot {} of the set", s % SET_STRIDE + 1)),
        Some(a) => parts.push(a.label()),
        None => {}
    }
    for (g, word) in [(Tap, "tap"), (Hold, "hold")] {
        if let Some(a) = lookup(Bare, button, g) {
            parts.push(format!("{word}: {}", a.label()));
        }
    }
    for x in BINDINGS.iter().filter(|x| x.button == button && x.gesture == Press) {
        match (x.layer, x.action) {
            (Lt, Act::Set3) => parts.push("with LT: set 3".into()),
            (Shoulders, a) if button == P::RB => parts.push(format!("with LB: {}", a.label().to_lowercase())),
            _ => {}
        }
    }
    parts.join(" · ")
}

/// A layer's own presses (the View chords, the wheel's keys), for the Controls page
pub fn layer_presses(layer: Layer) -> Vec<(PadButton, PadAction)> {
    BINDINGS.iter().filter(|x| x.layer == layer && x.gesture == Press).map(|x| (x.button, x.action)).collect()
}

/// d57m migration (cl): LT + D-pad fired set 1's D-pad slots before; now it fires set 2's (and LT + LB + D-pad set
/// 3's). So a character keeps what LT + D-pad did, each of sets 2 and 3's D-pad slots that is empty takes set 1's
/// D-pad slot (once per character: the client keeps the ids it ran for). Returns the (slot, from slot) copies.
pub fn dpad_migration(bar: &crate::hotkey::HotkeyBar) -> Vec<(usize, usize)> {
    use crate::hotkey::HotkeySlotContent::Empty;
    let mut out = Vec::new();
    for set in 1..SETS {
        for i in 4..8 {
            let (to, from) = (SET_STRIDE * usize::from(set) + i, i);
            if bar.get_slot(to) == Empty && bar.get_slot(from) != Empty {
                out.push((to, from));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::{HotkeyBar, HotkeySlotContent};

    /// The registry's rule: one action per (layer, button, gesture). Two features taking the same chord fail here.
    #[test]
    fn no_two_actions_share_a_binding() {
        let all = all();
        for (i, x) in all.iter().enumerate() {
            for y in &all[i + 1..] {
                assert!(
                    !(x.layer == y.layer && x.button == y.button && x.gesture == y.gesture),
                    "{:?} {:?} {:?} is bound twice: {:?} and {:?}",
                    x.layer,
                    x.button,
                    x.gesture,
                    x.action,
                    y.action
                );
            }
        }
    }

    #[test]
    fn a_duplicate_would_be_caught() {
        // the check above, on a table with au's and sg's View + L3 of d57l
        let table = [b(View, P::L3, Press, Act::AutoPotion), b(View, P::L3, Press, Act::MarkJunk)];
        let clash = table.iter().enumerate().any(|(i, x)| table[i + 1..].iter().any(|y| (x.layer, x.button, x.gesture) == (y.layer, y.button, y.gesture)));
        assert!(clash);
    }

    #[test]
    fn the_sets_reach_24_slots_once_each() {
        let mut slots: Vec<usize> = all()
            .iter()
            .filter_map(|x| match x.action {
                Act::Slot(s) => Some(s),
                _ => None,
            })
            .collect();
        slots.sort_unstable();
        let want: Vec<usize> = (0..3).flat_map(|s| (0..8).map(move |i| 12 * s + i)).collect();
        assert_eq!(slots, want);
        // the other twelve are the wheel's Items page
        assert_eq!(extra_slots(), vec![8, 9, 10, 11, 20, 21, 22, 23, 32, 33, 34, 35]);
    }

    #[test]
    fn the_d_pad_follows_the_set() {
        let lt = Held { lt: true, ..Default::default() };
        let lt_lb = Held { lt: true, lb: true, ..Default::default() };
        // cb conflict 4: LT + D-pad was set 1's slots 5-8
        assert_eq!(lookup(layer_for(lt, P::Up), P::Up, Press), Some(Act::Slot(16)));
        assert_eq!(lookup(layer_for(lt_lb, P::Left), P::Left, Press), Some(Act::Slot(31)));
        assert_eq!(lookup(layer_for(Held::default(), P::Down), P::Down, Press), Some(Act::Slot(6)));
        assert_eq!(lookup(layer_for(lt, P::RT), P::RT, Press), Some(Act::Slot(15)));
        assert_eq!(lookup(layer_for(lt_lb, P::B), P::B, Press), Some(Act::Slot(26)));
    }

    #[test]
    fn a_latched_lt_keeps_lb_the_targets() {
        // cb conflict 5
        let latched = Held { lt_latched: true, ..Default::default() };
        assert_eq!(active_set(latched), 1);
        assert_eq!(lookup(layer_for(latched, P::LB), P::LB, Press), Some(Act::TargetPrev));
        assert_eq!(lookup(layer_for(latched, P::X), P::X, Press), Some(Act::Slot(12)));
        // LB held to target while latched: still set 2, not 3
        let latched_lb = Held { lt_latched: true, lb: true, ..Default::default() };
        assert_eq!(active_set(latched_lb), 1);
        assert_eq!(lookup(layer_for(latched_lb, P::Y), P::Y, Press), Some(Act::Slot(13)));
        assert_eq!(lookup(layer_for(Held { lt_latched: true, rb: true, ..Default::default() }, P::LB), P::LB, Press), Some(Act::ClearTarget));
        // LT held: LB is set 3's, and LB + RB do not clear
        let held = Held { lt: true, ..Default::default() };
        assert_eq!(lookup(layer_for(held, P::LB), P::LB, Press), Some(Act::Set3));
        assert_eq!(lookup(layer_for(Held { lt: true, lb: true, ..Default::default() }, P::RB), P::RB, Press), Some(Act::TargetNext));
    }

    #[test]
    fn modifiers_pass_the_rest_through() {
        let lt = Held { lt: true, ..Default::default() };
        assert_eq!(lookup(layer_for(lt, P::A), P::A, Press), Some(Act::Context));
        assert_eq!(lookup(Lt, P::R3, Tap), Some(Act::CameraReset));
        // the wheel and the chords do not
        assert_eq!(lookup(Wheel, P::X, Press), None);
        assert_eq!(lookup(View, P::RT, Press), None);
    }

    #[test]
    fn view_chords_and_the_wheel_read_a_and_b_apart() {
        assert_eq!(lookup(layer_for(Held { view: true, ..Default::default() }, P::A), P::A, Press), Some(Act::HpPotion));
        assert_eq!(lookup(layer_for(Held { view: true, wheel: true, ..Default::default() }, P::A), P::A, Press), Some(Act::WheelEnter));
        assert_eq!(lookup(layer_for(Held { wheel: true, ..Default::default() }, P::B), P::B, Press), Some(Act::WheelBack));
        assert_eq!(lookup(Bare, P::L3, Tap), Some(Act::Free));
    }

    #[test]
    fn the_controls_page_describes_the_field() {
        assert_eq!(describe(P::X), "Slot 1 of the set");
        assert_eq!(describe(P::Left), "Slot 8 of the set");
        assert_eq!(describe(P::LB), "Target left · with LT: set 3");
        assert_eq!(describe(P::RB), "Target right · with LB: clear target");
        assert_eq!(describe(P::View), "tap: Cursor · hold: Quick menu");
        assert_eq!(describe(P::L3), "tap: Free · hold: Quest tracker peek");
        assert!(layer_presses(View).contains(&(P::Up, Act::SitStand)));
    }

    #[test]
    fn migration_copies_set_1s_d_pad_into_empty_set_2_and_3_slots() {
        let mut bar = HotkeyBar::new();
        let potion = HotkeySlotContent::Item { item_id: 501 };
        let wing = HotkeySlotContent::Item { item_id: 602 };
        bar.set_slot(4, potion);
        bar.set_slot(6, wing);
        // set 2's Down is taken already: kept
        bar.set_slot(18, HotkeySlotContent::Item { item_id: 505 });
        let m = dpad_migration(&bar);
        assert_eq!(m, vec![(16, 4), (28, 4), (30, 6)]);
        // deterministic: applying it leaves nothing more to do
        for &(to, from) in &m {
            let c = bar.get_slot(from);
            bar.set_slot(to, c);
        }
        assert!(dpad_migration(&bar).is_empty());
        assert!(dpad_migration(&HotkeyBar::new()).is_empty());
    }
}
