//! Touch screens (Android): one finger drives the mouse the client is built around. Down presses the left
//! button where the finger lands, moving drags the cursor, lifting releases. Other fingers, and a finger that
//! lands on an on-screen control (the HUD's stick and buttons read the fingers themselves), are not the mouse.
//! The press waits one frame after the cursor jumps there: the UI must see the finger over a button (the
//! HUD's menu line) before the press, or the world takes the tap as a walk. What the finger does meanwhile
//! waits behind the press, in order, so the press lands where the finger did.
//! Android's Back key stands in for Escape.
//!
//! With `drag_rotates` (iOS), a finger that lands on the world (not on a window, not on a control) is not pressed
//! at once: lifted soon it is a tap (the left button pressed and released there: walk, attack, talk, pick up);
//! moved past [`DRAG_START_PX`] it turns the camera, as the desktop's right button dragged does; held still for
//! [`LONG_PRESS`] it is the left button held (walking after the finger). A finger landing on a window or a control
//! works as without it. A second finger landing on the world beside a world finger makes a pinch: what the first was
//! doing is called off (no tap, the held button let go), and the fingers' spread zooms the camera as the mouse wheel
//! does, until both are lifted. A finger on a control (the stick) never makes a pinch.

use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

/// Android's Back (button or gesture) as Escape: it closes windows and opens the game menu, like the original
/// client's Escape. Other events pass through.
pub(crate) fn back_as_escape(event: WindowEvent) -> WindowEvent {
    match event {
        WindowEvent::KeyboardInput {
            device_id,
            mut event,
            is_synthetic,
        } if event.logical_key == Key::Named(NamedKey::BrowserBack) => {
            event.logical_key = Key::Named(NamedKey::Escape);
            event.physical_key = PhysicalKey::Code(KeyCode::Escape);
            WindowEvent::KeyboardInput {
                device_id,
                event,
                is_synthetic,
            }
        }
        other => other,
    }
}

/// How far (physical pixels) a finger on the world moves before it turns the camera instead of tapping (10 points on
/// a 3x iPhone); d28: other screens use the same 10 points (`set_points_scale`: the Deck's 1.35 pixels a point)
pub(crate) const DRAG_START_PX: f64 = 30.0;
/// d28: the drag start in touch points (DRAG_START_PX on the phone)
const DRAG_START_PT: f64 = 10.0;
/// How long a finger on the world stays still before it is the left button held
pub(crate) const LONG_PRESS: Duration = Duration::from_millis(350);

/// A pinch's spread change (physical pixels) for one mouse-wheel notch of zoom
pub(crate) const PINCH_PX_PER_NOTCH: f64 = 60.0;

/// Two world fingers: their ids and where they are; the spread last turned into zoom
struct Pinch {
    fingers: [(u64, PhysicalPosition<f64>); 2],
    lifted: [bool; 2],
    spread: f64,
}

/// `drag_rotates`: where a finger that landed is in deciding what it is
enum Pending {
    /// The UI has not yet drawn a frame with the cursor where it landed: what it did meanwhile, in order
    Landing {
        start: PhysicalPosition<f64>,
        behind: Vec<(TouchPhase, PhysicalPosition<f64>)>,
        frames: u8,
    },
    /// On the world: a tap, a hold or a drag, not known yet
    Deciding {
        start: PhysicalPosition<f64>,
        last: PhysicalPosition<f64>,
        since: Instant,
    },
    /// Turning the camera: the right button held
    Rotating,
}

#[derive(Default)]
pub(crate) struct TouchMouse {
    finger: Option<u64>,
    /// The press (and a release right behind it) of a finger that just landed, held for a frame
    waiting: Vec<WindowEvent>,
    /// What waited a frame: sent at the next frame's start
    ready: Vec<WindowEvent>,
    /// A drag on the world turns the camera (iOS; see the module's notes)
    drag_rotates: bool,
    pending: Option<Pending>,
    device_id: Option<DeviceId>,
    pinch: Option<Pinch>,
    /// Where the finger the mouse follows was last
    last_position: Option<PhysicalPosition<f64>>,
    /// The left button is held by a world finger (a long press): a pinch lets it go
    left_held_on_world: bool,
    /// d28: the drag start in physical pixels for this screen (0: DRAG_START_PX)
    drag_start_px: f64,
}

fn moved(device_id: DeviceId, position: PhysicalPosition<f64>) -> WindowEvent {
    WindowEvent::CursorMoved {
        device_id,
        position,
    }
}

fn button(device_id: DeviceId, button: MouseButton, state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id,
        state,
        button,
    }
}

fn distance(a: PhysicalPosition<f64>, b: PhysicalPosition<f64>) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

impl TouchMouse {
    pub(crate) fn new(drag_rotates: bool) -> Self {
        Self {
            drag_rotates,
            ..Default::default()
        }
    }

    /// d28: the screen's pixels per touch point: the drag start is the same 10 points everywhere (30 px on a 3x
    /// iPhone, about 13.5 px on the Deck)
    pub(crate) fn set_points_scale(&mut self, pixels_per_point: f64) {
        self.drag_start_px = (DRAG_START_PT * pixels_per_point).max(4.0);
    }

    fn drag_start(&self) -> f64 {
        if self.drag_start_px > 0.0 { self.drag_start_px } else { DRAG_START_PX }
    }

    /// `on_control`: the finger landed on an on-screen control
    pub(crate) fn translate(&mut self, touch: Touch, on_control: bool) -> Vec<WindowEvent> {
        let Touch {
            device_id,
            phase,
            location: position,
            id,
            ..
        } = touch;
        if self.finger == Some(id) {
            self.last_position = Some(position);
        }
        if self.drag_rotates {
            self.device_id = Some(device_id);
            if let Some(events) = self.pinch_touch(device_id, phase, position, id, on_control) {
                return events;
            }
            match phase {
                TouchPhase::Started if self.finger.is_none() && !on_control => {
                    self.finger = Some(id);
                    self.pending = Some(Pending::Landing {
                        start: position,
                        behind: Vec::new(),
                        frames: 0,
                    });
                    return vec![moved(device_id, position)];
                }
                _ if self.finger == Some(id) && self.pending.is_some() => {
                    return self.pending_touch(device_id, phase, position);
                }
                _ => {}
            }
        }
        let moved = WindowEvent::CursorMoved {
            device_id,
            position,
        };
        let button = |state| WindowEvent::MouseInput {
            device_id,
            state,
            button: MouseButton::Left,
        };
        match phase {
            TouchPhase::Started if self.finger.is_none() && !on_control => {
                self.finger = Some(id);
                self.waiting.push(button(ElementState::Pressed));
                vec![moved]
            }
            TouchPhase::Moved if self.finger == Some(id) => self.behind_press(vec![moved]),
            TouchPhase::Ended | TouchPhase::Cancelled if self.finger == Some(id) => {
                self.finger = None;
                self.left_held_on_world = false;
                self.behind_press(vec![moved, button(ElementState::Released)])
            }
            _ => Vec::new(),
        }
    }

    /// `events` now, or queued behind a press still waiting
    fn behind_press(&mut self, events: Vec<WindowEvent>) -> Vec<WindowEvent> {
        if self.waiting.is_empty() && self.ready.is_empty() {
            events
        } else {
            self.waiting.extend(events);
            Vec::new()
        }
    }

    /// At a frame's start: the presses that have waited a frame
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn frame(&mut self) -> Vec<WindowEvent> {
        self.frame_with(false, Instant::now())
    }

    /// At a frame's start: the presses that have waited a frame. `over_ui`: the UI drew the last frame with the
    /// cursor over a window (`drag_rotates`: where a finger that landed then is decides what it does)
    pub(crate) fn frame_with(&mut self, over_ui: bool, now: Instant) -> Vec<WindowEvent> {
        let mut due = std::mem::take(&mut self.ready);
        self.ready = std::mem::take(&mut self.waiting);
        let Some(device_id) = self.device_id else {
            return due;
        };
        match self.pending.take() {
            Some(Pending::Landing {
                start,
                behind,
                frames,
            }) if frames >= 1 => {
                if over_ui {
                    // on a window: pressed where it landed, as without drag_rotates
                    due.push(button(device_id, MouseButton::Left, ElementState::Pressed));
                    for (phase, position) in behind {
                        due.push(moved(device_id, position));
                        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                            due.push(button(device_id, MouseButton::Left, ElementState::Released));
                            self.finger = None;
                        }
                    }
                } else {
                    self.pending = Some(Pending::Deciding {
                        start,
                        last: start,
                        since: now,
                    });
                    for (phase, position) in behind {
                        due.extend(self.pending_touch(device_id, phase, position));
                    }
                }
            }
            Some(Pending::Landing {
                start,
                behind,
                frames,
            }) => {
                self.pending = Some(Pending::Landing {
                    start,
                    behind,
                    frames: frames + 1,
                })
            }
            Some(Pending::Deciding { since, .. }) if now.duration_since(since) >= LONG_PRESS => {
                // held still: the left button held where it is (walking after the finger)
                due.push(button(device_id, MouseButton::Left, ElementState::Pressed));
                self.left_held_on_world = true;
            }
            other => self.pending = other,
        }
        due
    }

    /// `drag_rotates`: a pinch's fingers, and the second world finger that starts one; None when the touch is not
    /// the pinch's
    fn pinch_touch(
        &mut self,
        device_id: DeviceId,
        phase: TouchPhase,
        position: PhysicalPosition<f64>,
        id: u64,
        on_control: bool,
    ) -> Option<Vec<WindowEvent>> {
        if let Some(pinch) = &mut self.pinch {
            let i = pinch.fingers.iter().position(|(f, _)| *f == id)?;
            match phase {
                TouchPhase::Moved => {
                    pinch.fingers[i].1 = position;
                    let spread = distance(pinch.fingers[0].1, pinch.fingers[1].1);
                    // fingers apart: closer (a wheel notch up brings the camera nearer)
                    let notches = (pinch.spread - spread) / PINCH_PX_PER_NOTCH;
                    if notches.abs() < 0.05 {
                        return Some(Vec::new());
                    }
                    pinch.spread = spread;
                    let (a, b) = (pinch.fingers[0].1, pinch.fingers[1].1);
                    let middle = PhysicalPosition::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                    return Some(vec![
                        moved(device_id, middle),
                        WindowEvent::MouseWheel {
                            device_id,
                            delta: MouseScrollDelta::LineDelta(0.0, notches as f32),
                            phase: TouchPhase::Moved,
                        },
                    ]);
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    pinch.lifted[i] = true;
                    if pinch.lifted.iter().all(|l| *l) {
                        self.pinch = None;
                    }
                    return Some(Vec::new());
                }
                TouchPhase::Started => return Some(Vec::new()),
            }
        }
        // a second finger on the world beside a world finger: a pinch, the first finger's doing called off
        let first = self.finger?;
        let world_first = matches!(
            self.pending,
            Some(Pending::Landing { .. } | Pending::Deciding { .. } | Pending::Rotating)
        ) || self.left_held_on_world;
        if phase != TouchPhase::Started || on_control || id == first || !world_first {
            return None;
        }
        let first_at = match &self.pending {
            Some(Pending::Landing { start, .. }) => *start,
            Some(Pending::Deciding { last, .. }) => *last,
            _ => self.last_position.unwrap_or(position),
        };
        let mut events = Vec::new();
        if matches!(self.pending, Some(Pending::Rotating)) {
            events.push(button(device_id, MouseButton::Right, ElementState::Released));
        }
        if self.left_held_on_world {
            events.push(button(device_id, MouseButton::Left, ElementState::Released));
        }
        self.pending = None;
        self.left_held_on_world = false;
        self.finger = None;
        self.waiting.clear();
        self.ready.clear();
        self.pinch = Some(Pinch {
            fingers: [(first, first_at), (id, position)],
            lifted: [false; 2],
            spread: distance(first_at, position),
        });
        Some(events)
    }

    /// A move or lift of the finger whose meaning is still pending (`drag_rotates`)
    fn pending_touch(
        &mut self,
        device_id: DeviceId,
        phase: TouchPhase,
        position: PhysicalPosition<f64>,
    ) -> Vec<WindowEvent> {
        let lifted = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        match self.pending.take() {
            Some(Pending::Landing {
                start,
                mut behind,
                frames,
            }) => {
                behind.push((phase, position));
                self.pending = Some(Pending::Landing {
                    start,
                    behind,
                    frames,
                });
                Vec::new()
            }
            Some(Pending::Deciding { start, last, since }) => {
                if lifted {
                    self.finger = None;
                    if phase == TouchPhase::Cancelled {
                        return vec![moved(device_id, position)];
                    }
                    // a tap: the left button pressed and released where the finger was
                    return vec![
                        moved(device_id, position),
                        button(device_id, MouseButton::Left, ElementState::Pressed),
                        button(device_id, MouseButton::Left, ElementState::Released),
                    ];
                }
                if distance(start, position) > self.drag_start() {
                    // a drag: the camera turns as with the right button dragged, from where the finger was
                    self.pending = Some(Pending::Rotating);
                    return vec![
                        moved(device_id, last),
                        button(device_id, MouseButton::Right, ElementState::Pressed),
                        moved(device_id, last),
                        moved(device_id, position),
                    ];
                }
                self.pending = Some(Pending::Deciding {
                    start,
                    last: position,
                    since,
                });
                vec![moved(device_id, position)]
            }
            Some(Pending::Rotating) => {
                if lifted {
                    self.finger = None;
                    vec![
                        moved(device_id, position),
                        button(device_id, MouseButton::Right, ElementState::Released),
                    ]
                } else {
                    self.pending = Some(Pending::Rotating);
                    vec![moved(device_id, position)]
                }
            }
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LONG_PRESS, TouchMouse};
    use winit::event::MouseScrollDelta;
    use std::time::Instant;
    use winit::dpi::PhysicalPosition;
    use winit::event::{DeviceId, ElementState, Force, MouseButton, Touch, TouchPhase, WindowEvent};

    fn touch(id: u64, phase: TouchPhase, x: f64) -> Touch {
        let device_id = DeviceId::dummy();
        Touch {
            device_id,
            phase,
            location: PhysicalPosition::new(x, 10.0),
            force: None::<Force>,
            id,
        }
    }

    fn summary(events: &[WindowEvent]) -> Vec<String> {
        events
            .iter()
            .map(|e| match e {
                WindowEvent::CursorMoved { position, .. } => format!("move {}", position.x),
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                } => "press".into(),
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    ..
                } => "release".into(),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn one_finger_is_the_left_button_pressed_a_frame_after_it_lands() {
        let mut mouse = TouchMouse::default();
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Started, 5.0), false)),
            ["move 5"]
        );
        // the frame that sees the cursor there, then the press
        assert!(mouse.frame().is_empty());
        assert_eq!(summary(&mouse.frame()), ["press"]);
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Moved, 7.0), false)),
            ["move 7"]
        );
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Ended, 8.0), false)),
            ["move 8", "release"]
        );
    }

    #[test]
    fn a_quick_tap_releases_after_its_press() {
        let mut mouse = TouchMouse::default();
        mouse.translate(touch(1, TouchPhase::Started, 5.0), false);
        assert!(
            mouse
                .translate(touch(1, TouchPhase::Ended, 5.0), false)
                .is_empty()
        );
        assert!(mouse.frame().is_empty());
        assert_eq!(summary(&mouse.frame()), ["press", "move 5", "release"]);
    }

    #[test]
    fn a_finger_moving_before_its_press_presses_where_it_landed() {
        let mut mouse = TouchMouse::default();
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Started, 5.0), false)),
            ["move 5"]
        );
        assert!(
            mouse
                .translate(touch(1, TouchPhase::Moved, 9.0), false)
                .is_empty()
        );
        assert!(mouse.frame().is_empty());
        mouse.translate(touch(1, TouchPhase::Moved, 12.0), false);
        // the press, then the moves in order
        assert_eq!(summary(&mouse.frame()), ["press", "move 9"]);
        assert_eq!(summary(&mouse.frame()), ["move 12"]);
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Moved, 14.0), false)),
            ["move 14"]
        );
    }

    #[test]
    fn a_finger_on_a_control_is_not_the_mouse() {
        let mut mouse = TouchMouse::default();
        assert!(
            mouse
                .translate(touch(1, TouchPhase::Started, 5.0), true)
                .is_empty()
        );
        assert!(
            mouse
                .translate(touch(1, TouchPhase::Moved, 9.0), false)
                .is_empty()
        );
        // a finger elsewhere meanwhile still is
        assert!(
            !mouse
                .translate(touch(2, TouchPhase::Started, 50.0), false)
                .is_empty()
        );
        assert!(
            mouse
                .translate(touch(1, TouchPhase::Ended, 9.0), false)
                .is_empty()
        );
    }

    fn rotating_mouse() -> TouchMouse {
        TouchMouse::new(true)
    }

    fn rsummary(events: &[WindowEvent]) -> Vec<String> {
        events
            .iter()
            .map(|e| match e {
                WindowEvent::CursorMoved { position, .. } => format!("move {}", position.x),
                WindowEvent::MouseInput { state, button, .. } => format!(
                    "{} {}",
                    if *button == MouseButton::Right { "right" } else { "left" },
                    if *state == ElementState::Pressed { "press" } else { "release" }
                ),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn drag_rotates_a_tap_on_the_world_is_a_click_where_it_lifts() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Started, 100.0), false)), ["move 100"]);
        assert!(mouse.frame_with(false, t0).is_empty());
        // the UI saw the cursor on the world: nothing pressed yet
        assert!(mouse.frame_with(false, t0).is_empty());
        assert_eq!(
            rsummary(&mouse.translate(touch(1, TouchPhase::Ended, 104.0), false)),
            ["move 104", "left press", "left release"]
        );
        assert!(mouse.frame_with(false, t0 + LONG_PRESS * 2).is_empty());
    }

    #[test]
    fn drag_rotates_a_quick_tap_lifted_before_the_ui_saw_it_still_clicks() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        assert!(mouse.translate(touch(1, TouchPhase::Ended, 101.0), false).is_empty());
        assert!(mouse.frame_with(false, t0).is_empty());
        assert_eq!(
            rsummary(&mouse.frame_with(false, t0)),
            ["move 101", "left press", "left release"]
        );
    }

    #[test]
    fn drag_rotates_a_drag_on_the_world_holds_the_right_button_and_never_the_left() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Moved, 110.0), false)), ["move 110"]);
        assert_eq!(
            rsummary(&mouse.translate(touch(1, TouchPhase::Moved, 140.0), false)),
            ["move 110", "right press", "move 110", "move 140"]
        );
        // past LONG_PRESS while turning: still no left press
        assert!(mouse.frame_with(false, t0 + LONG_PRESS * 2).is_empty());
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Moved, 200.0), false)), ["move 200"]);
        assert_eq!(
            rsummary(&mouse.translate(touch(1, TouchPhase::Ended, 200.0), false)),
            ["move 200", "right release"]
        );
        // the next finger starts over
        assert_eq!(rsummary(&mouse.translate(touch(2, TouchPhase::Started, 300.0), false)), ["move 300"]);
    }

    #[test]
    fn drag_rotates_a_finger_held_still_is_the_left_button_held() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        assert!(mouse.frame_with(false, t0 + LONG_PRESS / 2).is_empty());
        assert_eq!(rsummary(&mouse.frame_with(false, t0 + LONG_PRESS)), ["left press"]);
        // then as the plain touch mouse: moves drag the cursor, lifting releases
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Moved, 160.0), false)), ["move 160"]);
        assert_eq!(
            rsummary(&mouse.translate(touch(1, TouchPhase::Ended, 160.0), false)),
            ["move 160", "left release"]
        );
    }

    #[test]
    fn drag_rotates_a_finger_on_a_window_presses_at_once_and_drags_it() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        assert!(mouse.frame_with(true, t0).is_empty());
        assert_eq!(rsummary(&mouse.frame_with(true, t0)), ["left press"]);
        // a window dragged, a list scrolled: the left button, never the camera
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Moved, 180.0), false)), ["move 180"]);
        assert_eq!(
            rsummary(&mouse.translate(touch(1, TouchPhase::Ended, 180.0), false)),
            ["move 180", "left release"]
        );
    }

    #[test]
    fn drag_rotates_a_finger_on_a_control_is_not_the_mouse() {
        let mut mouse = rotating_mouse();
        assert!(mouse.translate(touch(1, TouchPhase::Started, 5.0), true).is_empty());
        assert!(mouse.translate(touch(1, TouchPhase::Moved, 90.0), false).is_empty());
        assert!(mouse.frame_with(false, Instant::now()).is_empty());
        assert!(mouse.translate(touch(1, TouchPhase::Ended, 90.0), false).is_empty());
    }

    #[test]
    fn drag_rotates_a_cancelled_touch_does_not_click() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        assert_eq!(rsummary(&mouse.translate(touch(1, TouchPhase::Cancelled, 100.0), false)), ["move 100"]);
    }

    fn wheel(events: &[WindowEvent]) -> f32 {
        events
            .iter()
            .map(|e| match e {
                WindowEvent::MouseWheel {
                    delta: MouseScrollDelta::LineDelta(_, y),
                    ..
                } => *y,
                _ => 0.0,
            })
            .sum()
    }

    fn clicks(events: &[WindowEvent]) -> usize {
        events
            .iter()
            .filter(|e| matches!(e, WindowEvent::MouseInput { state: ElementState::Pressed, .. }))
            .count()
    }

    #[test]
    fn drag_rotates_two_world_fingers_pinch_out_and_in_as_the_wheel() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 400.0), false);
        assert!(mouse.translate(touch(2, TouchPhase::Started, 500.0), false).is_empty());
        // apart by 120 px: two notches nearer (the wheel's -2: the camera's distance shrinks)
        let out = mouse.translate(touch(2, TouchPhase::Moved, 620.0), false);
        assert!((wheel(&out) + 2.0).abs() < 1e-3, "{:?}", rsummary(&out));
        // together by 180 px: three notches farther
        let back = mouse.translate(touch(1, TouchPhase::Moved, 580.0), false);
        assert!((wheel(&back) - 3.0).abs() < 1e-3, "{:?}", rsummary(&back));
        // lifting is no tap, and nothing waits behind a frame
        assert!(mouse.translate(touch(1, TouchPhase::Ended, 580.0), false).is_empty());
        assert!(mouse.translate(touch(2, TouchPhase::Ended, 620.0), false).is_empty());
        assert!(mouse.frame_with(false, t0).is_empty());
        assert!(mouse.frame_with(false, t0 + LONG_PRESS * 2).is_empty());
        // the next finger is a tap again
        mouse.translate(touch(3, TouchPhase::Started, 300.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        assert_eq!(clicks(&mouse.translate(touch(3, TouchPhase::Ended, 300.0), false)), 1);
    }

    #[test]
    fn drag_rotates_a_pinch_calls_off_a_turn_and_a_held_walk() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        mouse.translate(touch(1, TouchPhase::Started, 100.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        mouse.translate(touch(1, TouchPhase::Moved, 160.0), false);
        // turning (right button held): the second finger lets it go, no left press anywhere
        let start = mouse.translate(touch(2, TouchPhase::Started, 400.0), false);
        assert_eq!(rsummary(&start), ["right release"]);
        assert_eq!(clicks(&mouse.translate(touch(1, TouchPhase::Ended, 160.0), false)), 0);
        assert_eq!(clicks(&mouse.translate(touch(2, TouchPhase::Ended, 400.0), false)), 0);

        // held still (the left button held, walking): the second finger lets it go
        mouse.translate(touch(3, TouchPhase::Started, 100.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        assert_eq!(rsummary(&mouse.frame_with(false, t0 + LONG_PRESS)), ["left press"]);
        let start = mouse.translate(touch(4, TouchPhase::Started, 400.0), false);
        assert_eq!(rsummary(&start), ["left release"]);
        assert!(mouse.translate(touch(3, TouchPhase::Ended, 100.0), false).is_empty());
        assert!(mouse.translate(touch(4, TouchPhase::Ended, 400.0), false).is_empty());
    }

    #[test]
    fn drag_rotates_the_stick_and_a_world_finger_are_no_pinch() {
        let mut mouse = rotating_mouse();
        let t0 = Instant::now();
        // the stick's finger is a control's: not the mouse
        assert!(mouse.translate(touch(1, TouchPhase::Started, 50.0), true).is_empty());
        // a world finger meanwhile still taps
        mouse.translate(touch(2, TouchPhase::Started, 400.0), false);
        mouse.frame_with(false, t0);
        mouse.frame_with(false, t0);
        let tap = mouse.translate(touch(2, TouchPhase::Ended, 402.0), false);
        assert_eq!(clicks(&tap), 1);
        assert_eq!(wheel(&tap), 0.0);
        // and a world finger landing while the stick is held is the mouse, not a pinch
        let start = mouse.translate(touch(3, TouchPhase::Started, 500.0), false);
        assert_eq!(rsummary(&start), ["move 500"]);
    }

    #[test]
    fn a_second_finger_is_ignored() {
        let mut mouse = TouchMouse::default();
        mouse.translate(touch(1, TouchPhase::Started, 5.0), false);
        mouse.frame();
        mouse.frame();
        assert!(
            mouse
                .translate(touch(2, TouchPhase::Started, 50.0), false)
                .is_empty()
        );
        assert!(
            mouse
                .translate(touch(2, TouchPhase::Ended, 50.0), false)
                .is_empty()
        );
        assert_eq!(
            summary(&mouse.translate(touch(1, TouchPhase::Ended, 6.0), false)),
            ["move 6", "release"]
        );
    }
}
