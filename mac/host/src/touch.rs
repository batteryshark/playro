//! The mouse as a finger: the left button's press, drag and release reach the game as one touch (winit
//! `WindowEvent::Touch`), the way the phone's and the Deck's touchscreens do, so the touch HUD (the stick, the action
//! buttons, the rail), taps on the world, a drag turning the camera and a long press for item info all work by mouse.
//! Moving without a button, the right button, the wheel (zoom) and the keyboard stay as they are.
//!
//! kbm (playtest: "make keyboard and mouse a first-class input"): in the client's mouse & keyboard mode
//! (`platform::mouse_as_touch()` off) a press stays the mouse's: the left button clicks the world, held it walks after
//! the cursor, as on a desktop. A touch already under way still ends as one. The touches made here carry
//! `platform::MOUSE_TOUCH_ID`, so the client tells them from a touchscreen's finger.
//!
//! The client calls this for each real window event (`nostalre_client::set_event_filter`; never for its own
//! synthetic mouse events); `Some(events)` replaces the event.

use std::cell::Cell;

use winit::dpi::PhysicalPosition;
use nostalre_client::platform::{MOUSE_TOUCH_ID, mouse_as_touch};
use winit::event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase, WindowEvent};

thread_local! {
    /// Where the pointer is (physical pixels, as winit's touches)
    static AT: Cell<PhysicalPosition<f64>> = const { Cell::new(PhysicalPosition::new(0.0, 0.0)) };
    /// The touch id while the left button is down
    static DOWN: Cell<Option<u64>> = const { Cell::new(None) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

fn touch(id: u64, phase: TouchPhase) -> WindowEvent {
    WindowEvent::Touch(Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: AT.get(),
        force: None,
        id: id | MOUSE_TOUCH_ID,
    })
}

pub fn filter(event: &WindowEvent) -> Option<Vec<WindowEvent>> {
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            AT.set(*position);
            DOWN.get().map(|id| vec![touch(id, TouchPhase::Moved)])
        }
        // kbm: mouse & keyboard mode: the press is the mouse's (its drag and release too)
        WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if !mouse_as_touch() && DOWN.get().is_none() => None,
        WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
            // a press while one is down (a lost release): that touch ends first
            let mut events = Vec::new();
            if let Some(old) = DOWN.take() {
                events.push(touch(old, TouchPhase::Cancelled));
            }
            let id = NEXT_ID.get();
            NEXT_ID.set(id + 1);
            DOWN.set(Some(id));
            events.push(touch(id, TouchPhase::Started));
            Some(events)
        }
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => match DOWN.take() {
            Some(id) => Some(vec![touch(id, TouchPhase::Ended)]),
            // kbm: a press that was the mouse's (mouse & keyboard mode then) ends as the mouse's
            None if !mouse_as_touch() => None,
            None => Some(Vec::new()),
        },
        // focus lost with the button down: its release may never come
        WindowEvent::Focused(false) if DOWN.get().is_some() => {
            let id = DOWN.take().expect("down");
            Some(vec![touch(id, TouchPhase::Cancelled), event.clone()])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(x: f64) -> WindowEvent {
        WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: PhysicalPosition::new(x, 10.0) }
    }
    fn button(state: ElementState) -> WindowEvent {
        WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Left }
    }
    fn phases(events: Option<Vec<WindowEvent>>) -> Vec<(TouchPhase, f64)> {
        events
            .unwrap_or_default()
            .into_iter()
            .filter_map(|e| match e {
                WindowEvent::Touch(t) => Some((t.phase, t.location.x)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_press_drag_release_is_one_touch() {
        assert!(filter(&moved(5.0)).is_none(), "hover stays a mouse move");
        assert_eq!(phases(filter(&button(ElementState::Pressed))), vec![(TouchPhase::Started, 5.0)]);
        assert_eq!(phases(filter(&moved(9.0))), vec![(TouchPhase::Moved, 9.0)]);
        assert_eq!(phases(filter(&button(ElementState::Released))), vec![(TouchPhase::Ended, 9.0)]);
        assert!(filter(&moved(12.0)).is_none());
        // the touches the filter made pass through untouched
        assert!(filter(&touch(1, TouchPhase::Started)).is_none());

        // kbm: in mouse & keyboard mode the mouse stays a mouse; the touches carry the mouse's id mark (one test:
        // the mode is process-wide)
        let ids = |events: Option<Vec<WindowEvent>>| -> Vec<u64> {
            events
                .unwrap_or_default()
                .into_iter()
                .filter_map(|e| match e {
                    WindowEvent::Touch(t) => Some(t.id),
                    _ => None,
                })
                .collect()
        };
        // a touch under way when the mode changes still ends as one
        let started = ids(filter(&button(ElementState::Pressed)));
        assert!(started.len() == 1 && started[0] & MOUSE_TOUCH_ID != 0, "{started:?}");
        nostalre_client::platform::set_mouse_as_touch(false);
        assert_eq!(phases(filter(&moved(20.0))), vec![(TouchPhase::Moved, 20.0)]);
        assert_eq!(phases(filter(&button(ElementState::Released))), vec![(TouchPhase::Ended, 20.0)]);
        // then press, drag and release are the mouse's
        assert!(filter(&button(ElementState::Pressed)).is_none());
        assert!(filter(&moved(30.0)).is_none());
        assert!(filter(&button(ElementState::Released)).is_none());
        nostalre_client::platform::set_mouse_as_touch(true);
        assert_eq!(phases(filter(&button(ElementState::Pressed))), vec![(TouchPhase::Started, 30.0)]);
        assert_eq!(phases(filter(&button(ElementState::Released))), vec![(TouchPhase::Ended, 30.0)]);
    }
}
