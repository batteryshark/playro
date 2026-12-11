//! pF: the phone as the TV's controller. While the game draws on the TV and Settings > Display > Phone screen on TV is
//! Controller (or no game controller is connected), the phone's overlay is a touch gamepad drawn with UIKit (no world
//! rendering on the phone): the left stick (walk), A and the hotbar's X Y B RT, LT and LB/RB, the D-pad (quick slots
//! 5-8, menu arrows), Menu and View, and a drag on the right half as the right stick (camera). It reads as a
//! controller (pad.rs merges it into the GCController snapshot, Xbox glyphs), so the TV shows the controller HUD.
//! Each touch keeps the control it began on until it lifts. A press taps the phone's haptics; the game's rumble does
//! too while no controller is connected.

use std::cell::RefCell;

use nostalre_client::{PadKind, PadSnapshot};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    Stick,
    /// The right half, off the buttons: a stick from where the finger went down
    Camera(f64, f64),
    Button(u32),
    Lt,
    Rt,
}

#[derive(Default)]
struct Pad {
    /// Shown now (the overlay holds the view)
    shown: bool,
    /// Its view (retained by the overlay), the stick's knob and each control's view: (control, view, centre, radius)
    knob: usize,
    controls: Vec<(Control, usize, (f64, f64), f64)>,
    stick: ((f64, f64), f64),
    /// Touches held: (UITouch, its control, where it is now)
    touches: Vec<(usize, Control, (f64, f64))>,
    buttons: u32,
    left: [f32; 2],
    right: [f32; 2],
    lt: f32,
    rt: f32,
    haptic: usize,
}

thread_local! {
    static PAD: RefCell<Pad> = RefCell::new(Pad::default());
}

/// The touch pad's state as a controller while it is shown
pub fn snapshot() -> Option<PadSnapshot> {
    PAD.with(|p| {
        let p = p.borrow();
        p.shown.then(|| PadSnapshot {
            connected: true,
            kind: PadKind::Xbox,
            buttons: p.buttons,
            left: p.left,
            right: p.right,
            lt: p.lt,
            rt: p.rt,
        })
    })
}

/// The game's rumble on the phone (while the touch pad is the controller): false when it is not shown
pub fn rumble(intensity: f32) -> bool {
    if !PAD.with(|p| p.borrow().shown) {
        return false;
    }
    #[cfg(target_os = "ios")]
    unsafe {
        ui::impact(if intensity > 0.6 { 2 } else { 1 });
    }
    #[cfg(not(target_os = "ios"))]
    let _ = intensity;
    true
}

/// The stick's value for a finger at `d` (points) from its centre, `r` its reach: -1..1, y up
fn stick_value(d: (f64, f64), r: f64) -> [f32; 2] {
    let (mut x, mut y) = (d.0 / r, -d.1 / r);
    let len = (x * x + y * y).sqrt();
    if len > 1.0 {
        x /= len;
        y /= len;
    }
    [x as f32, y as f32]
}

/// The control under a finger going down at `pt` on a view `w` wide: a button within 1.25 of its radius (the
/// nearest), else the stick on the left half, the camera on the right
fn hit(controls: &[(Control, (f64, f64), f64)], pt: (f64, f64), w: f64) -> Control {
    let mut best: Option<(f64, Control)> = None;
    for &(c, (cx, cy), r) in controls {
        let d = ((pt.0 - cx).powi(2) + (pt.1 - cy).powi(2)).sqrt();
        if d <= r * 1.25 && best.is_none_or(|(bd, _)| d / r < bd) {
            best = Some((d / r, c));
        }
    }
    match best {
        Some((_, c)) => c,
        None if pt.0 < w / 2.0 => Control::Stick,
        None => Control::Camera(pt.0, pt.1),
    }
}

/// The layout for a view `w`x`h` points (landscape): (control, label, centre, radius)
fn layout(w: f64, h: f64) -> (((f64, f64), f64), Vec<(Control, &'static str, (f64, f64), f64)>) {
    use nostalre_client::pad_buttons as b;
    let face = (h * 0.11).clamp(26.0, 40.0);
    let gap = face * 1.5;
    let fc = (w - face * 3.0, h * 0.60);
    let stick_r = (h * 0.24).clamp(60.0, 110.0);
    let stick = ((stick_r + 40.0, h * 0.62), stick_r);
    let dp = (face * 0.62).max(20.0);
    let dc = (w * 0.40, h * 0.74);
    let sh = (face * 0.8).max(22.0);
    let top = sh + 12.0;
    let mut v = vec![
        (Control::Button(b::A), "A", (fc.0, fc.1 + gap), face),
        (Control::Button(b::B), "B", (fc.0 + gap, fc.1), face),
        (Control::Button(b::X), "X", (fc.0 - gap, fc.1), face),
        (Control::Button(b::Y), "Y", (fc.0, fc.1 - gap), face),
        (Control::Button(b::UP), "\u{25B2}", (dc.0, dc.1 - dp * 1.6), dp),
        (Control::Button(b::DOWN), "\u{25BC}", (dc.0, dc.1 + dp * 1.6), dp),
        (Control::Button(b::LEFT), "\u{25C0}", (dc.0 - dp * 1.6, dc.1), dp),
        (Control::Button(b::RIGHT), "\u{25B6}", (dc.0 + dp * 1.6, dc.1), dp),
        (Control::Lt, "LT", (40.0 + sh, top), sh),
        (Control::Button(b::LB), "LB", (40.0 + sh * 3.4, top), sh),
        (Control::Button(b::RB), "RB", (w - 40.0 - sh * 3.4, top), sh),
        (Control::Rt, "RT", (w - 40.0 - sh, top), sh),
        (Control::Button(b::VIEW), "View", (w / 2.0 - sh * 1.6, top + sh * 2.6), sh * 0.85),
        (Control::Button(b::MENU), "Menu", (w / 2.0 + sh * 1.6, top + sh * 2.6), sh * 0.85),
    ];
    // a phone held upright: everything a step in from the edges still fits; nothing to change
    v.retain(|c| c.2.0 > 0.0 && c.2.1 > 0.0);
    (stick, v)
}

/// The held touches as the controller's state
fn recompute(p: &mut Pad) {
    let (mut buttons, mut left, mut right, mut lt, mut rt) = (0u32, [0.0f32; 2], [0.0f32; 2], 0.0f32, 0.0f32);
    for &(_, c, a) in &p.touches {
        match c {
            Control::Button(bit) => buttons |= bit,
            Control::Lt => lt = 1.0,
            Control::Rt => rt = 1.0,
            Control::Stick => {
                let ((cx, cy), r) = p.stick;
                left = stick_value((a.0 - cx, a.1 - cy), r);
            }
            Control::Camera(sx, sy) => right = stick_value((a.0 - sx, a.1 - sy), 50.0),
        }
    }
    (p.buttons, p.left, p.right, p.lt, p.rt) = (buttons, left, right, lt, rt);
}

#[cfg(target_os = "ios")]
pub use ui::{hide, make};

#[cfg(target_os = "ios")]
mod ui {
    use super::*;
    use objc2::declare::ClassBuilder;
    use objc2::encode::{Encode, Encoding};
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct CGPoint {
        pub x: f64,
        pub y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct CGSize {
        pub width: f64,
        pub height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct CGRect {
        pub origin: CGPoint,
        pub size: CGSize,
    }
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
        CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } }
    }

    fn ns_string(text: &str) -> *mut AnyObject {
        let c = std::ffi::CString::new(text).expect("no NUL");
        unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
    }

    fn register() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let mut view = ClassBuilder::new("NRTvPadView", class!(UIView)).expect("NRTvPadView");
            extern "C" fn began(this: &AnyObject, _: Sel, touches: *mut AnyObject, _event: *mut AnyObject) {
                unsafe { touched(this, touches, 0) }
            }
            extern "C" fn moved(this: &AnyObject, _: Sel, touches: *mut AnyObject, _event: *mut AnyObject) {
                unsafe { touched(this, touches, 1) }
            }
            extern "C" fn ended(this: &AnyObject, _: Sel, touches: *mut AnyObject, _event: *mut AnyObject) {
                unsafe { touched(this, touches, 2) }
            }
            view.add_method(sel!(touchesBegan:withEvent:), began as extern "C" fn(_, _, _, _));
            view.add_method(sel!(touchesMoved:withEvent:), moved as extern "C" fn(_, _, _, _));
            view.add_method(sel!(touchesEnded:withEvent:), ended as extern "C" fn(_, _, _, _));
            view.add_method(sel!(touchesCancelled:withEvent:), ended as extern "C" fn(_, _, _, _));
            view.register();
        });
    }

    /// Touches went down (0), moved (1) or lifted (2)
    unsafe fn touched(view: &AnyObject, touches: *mut AnyObject, phase: u8) {
        unsafe {
            let bounds: CGRect = msg_send![view, bounds];
            let all: *mut AnyObject = msg_send![touches, allObjects];
            let n: usize = msg_send![all, count];
            let mut at = Vec::with_capacity(n);
            for i in 0..n {
                let t: *mut AnyObject = msg_send![all, objectAtIndex: i];
                let p: CGPoint = msg_send![t, locationInView: view as *const AnyObject];
                at.push((t as usize, (p.x, p.y)));
            }
            let mut pressed = false;
            PAD.with(|p| {
                let mut p = p.borrow_mut();
                for &(t, pt) in &at {
                    match phase {
                        0 => {
                            let list: Vec<_> = p.controls.iter().map(|&(c, _, centre, r)| (c, centre, r)).collect();
                            let c = hit(&list, pt, bounds.size.width);
                            if !matches!(c, Control::Stick | Control::Camera(..)) {
                                pressed = true;
                            }
                            p.touches.retain(|(id, _, _)| *id != t);
                            p.touches.push((t, c, pt));
                        }
                        1 => {
                            if let Some(h) = p.touches.iter_mut().find(|(id, _, _)| *id == t) {
                                h.2 = pt;
                            }
                        }
                        _ => p.touches.retain(|(id, _, _)| *id != t),
                    }
                }
                recompute(&mut p);
                draw(&p);
            });
            if pressed {
                impact(0);
            }
        }
    }

    /// Pressed controls lit, the knob where the stick is
    fn draw(p: &Pad) {
        unsafe {
            for &(c, v, _, _) in &p.controls {
                let on = match c {
                    Control::Button(bit) => p.buttons & bit != 0,
                    Control::Lt => p.lt > 0.0,
                    Control::Rt => p.rt > 0.0,
                    _ => false,
                };
                let bg: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: if on { 0.45f64 } else { 0.12 }];
                let _: () = msg_send![v as *mut AnyObject, setBackgroundColor: bg];
            }
            if p.knob != 0 {
                let ((cx, cy), r) = p.stick;
                let c = CGPoint { x: cx + p.left[0] as f64 * r, y: cy - p.left[1] as f64 * r };
                let _: () = msg_send![p.knob as *mut AnyObject, setCenter: c];
            }
        }
    }

    /// A haptic tap: 0 light, 1 medium, 2 heavy
    pub unsafe fn impact(style: isize) {
        unsafe {
            let g = PAD.with(|p| p.borrow().haptic);
            let g = if g == 0 || style != 0 {
                let g: *mut AnyObject = msg_send![class!(UIImpactFeedbackGenerator), alloc];
                let g: *mut AnyObject = msg_send![g, initWithStyle: style];
                if style == 0 {
                    PAD.with(|p| p.borrow_mut().haptic = g as usize);
                } else {
                    let _: *mut AnyObject = msg_send![g, autorelease];
                }
                g
            } else {
                g as *mut AnyObject
            };
            let _: () = msg_send![g, impactOccurred];
        }
    }

    unsafe fn circle(parent: *mut AnyObject, centre: (f64, f64), r: f64, label: &str, alpha: f64) -> *mut AnyObject {
        unsafe {
            let v: *mut AnyObject = msg_send![class!(UILabel), alloc];
            let v: *mut AnyObject = msg_send![v, initWithFrame: rect(centre.0 - r, centre.1 - r, r * 2.0, r * 2.0)];
            let _: () = msg_send![v, setText: ns_string(label)];
            let _: () = msg_send![v, setTextAlignment: 1isize];
            let white: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: 0.85f64];
            let _: () = msg_send![v, setTextColor: white];
            let font: *mut AnyObject = msg_send![class!(UIFont), boldSystemFontOfSize: (r * 0.7).clamp(11.0, 26.0)];
            let _: () = msg_send![v, setFont: font];
            let bg: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: alpha];
            let _: () = msg_send![v, setBackgroundColor: bg];
            let layer: *mut AnyObject = msg_send![v, layer];
            let _: () = msg_send![layer, setCornerRadius: r];
            let _: () = msg_send![layer, setMasksToBounds: true];
            let _: () = msg_send![layer, setBorderWidth: 1.5f64];
            let border: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: 0.35f64];
            let cg: *mut AnyObject = msg_send![border, CGColor];
            let _: () = msg_send![layer, setBorderColor: cg];
            let _: () = msg_send![parent, addSubview: v];
            let _: () = msg_send![v, release];
            v
        }
    }

    /// The touch pad over `bounds` (added to `parent` by the caller's overlay): the controls, a line on top
    pub unsafe fn make(bounds: CGRectLike) -> *mut AnyObject {
        register();
        unsafe {
            let v: *mut AnyObject = msg_send![class!(NRTvPadView), alloc];
            let v: *mut AnyObject = msg_send![v, initWithFrame: rect(bounds.0, bounds.1, bounds.2, bounds.3)];
            let _: () = msg_send![v, setMultipleTouchEnabled: true];
            let _: () = msg_send![v, setAutoresizingMask: 18usize];
            let (w, h) = (bounds.2, bounds.3);
            let (stick, controls) = layout(w, h);
            let ((sx, sy), sr) = stick;
            let _ = circle(v, (sx, sy), sr, "", 0.07);
            let knob = circle(v, (sx, sy), sr * 0.42, "", 0.3);
            let mut kept = Vec::new();
            for (c, label, centre, r) in controls {
                let cv = circle(v, centre, r, label, 0.12);
                kept.push((c, cv as usize, centre, r));
            }
            let hint: *mut AnyObject = msg_send![class!(UILabel), alloc];
            let hint: *mut AnyObject = msg_send![hint, initWithFrame: rect(0.0, h - 30.0, w, 22.0)];
            let _: () = msg_send![hint, setText: ns_string("Playing on the TV: the phone is the controller. Drag the right half to turn the camera.")];
            let _: () = msg_send![hint, setTextAlignment: 1isize];
            let grey: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: 0.4f64];
            let _: () = msg_send![hint, setTextColor: grey];
            let font: *mut AnyObject = msg_send![class!(UIFont), systemFontOfSize: 12.0f64];
            let _: () = msg_send![hint, setFont: font];
            let _: () = msg_send![v, addSubview: hint];
            let _: () = msg_send![hint, release];
            PAD.with(|p| {
                let mut p = p.borrow_mut();
                p.shown = true;
                p.knob = knob as usize;
                p.controls = kept;
                p.stick = stick;
                p.touches.clear();
                (p.buttons, p.left, p.right, p.lt, p.rt) = (0, [0.0; 2], [0.0; 2], 0.0, 0.0);
            });
            tracing::info!("tv: phone touch controller shown ({w}x{h} pt)");
            v
        }
    }

    /// The pad gone (its view goes with the overlay): nothing held
    pub fn hide() {
        let was = PAD.with(|p| {
            let mut p = p.borrow_mut();
            let was = p.shown;
            let haptic = p.haptic;
            *p = Pad::default();
            p.haptic = haptic;
            was
        });
        if was {
            tracing::info!("tv: phone touch controller hidden");
        }
    }

    /// x, y, width, height in points
    pub type CGRectLike = (f64, f64, f64, f64);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_client::pad_buttons as b;

    #[test]
    fn the_stick_is_clamped_and_y_points_up() {
        assert_eq!(stick_value((0.0, -50.0), 100.0), [0.0, 0.5]);
        let v = stick_value((300.0, 0.0), 100.0);
        assert!((v[0] - 1.0).abs() < 1e-6 && v[1] == 0.0);
    }

    #[test]
    fn a_finger_finds_its_control() {
        let (_, controls) = layout(852.0, 393.0);
        let list: Vec<_> = controls.iter().map(|&(c, _, centre, r)| (c, centre, r)).collect();
        let a = controls.iter().find(|c| c.1 == "A").unwrap().2;
        assert_eq!(hit(&list, a, 852.0), Control::Button(b::A));
        assert_eq!(hit(&list, (150.0, 250.0), 852.0), Control::Stick);
        assert!(matches!(hit(&list, (520.0, 200.0), 852.0), Control::Camera(..)));
        // no two controls overlap
        for (i, x) in controls.iter().enumerate() {
            for y in &controls[i + 1..] {
                let d = ((x.2.0 - y.2.0).powi(2) + (x.2.1 - y.2.1).powi(2)).sqrt();
                assert!(d > x.3 + y.3, "{} and {} overlap", x.1, y.1);
            }
        }
    }
}
