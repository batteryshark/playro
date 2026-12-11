//! d22: TV mode. An external display (HDMI, a DisplayPort/USB-C monitor or glasses, AirPlay) gets its own
//! non-interactive scene: on iOS 27 only through a scene accessory registered on a view controller of the app's
//! main UI (`UIViewController.registerSceneAccessory:` with `UISceneAccessory externalNonInteractive...`), otherwise
//! iOS mirrors the phone. The scene's delegate (`NRTvSceneDelegate`, made at run time) puts a plain window with a
//! Metal-backed view on it; the client draws the game into that view through a second wgpu surface
//! (`nostalre_client::set_tv`), the phone's surface kept. The phone then shows a black status overlay (tap it:
//! "Play on phone"); the idle timer is off while the TV is in use. Each connect and disconnect bumps a generation the
//! client polls once a frame (hot-plug mid-game).

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char};

use nostalre_client::TvState;

thread_local! {
    static STATE: RefCell<Tv> = RefCell::new(Tv::default());
}

#[derive(Default)]
struct Tv {
    registered: bool,
    /// The view controller and the accessory's registration (retained), when; how many times registered
    vc: usize,
    registration: usize,
    registered_at: Option<std::time::Instant>,
    tries: u32,
    /// The external scene's window and its Metal view (retained), its pixel size
    window: usize,
    view: usize,
    size: (u32, u32),
    generation: u64,
    /// "Play on phone" tapped on the overlay: the TV waits until it is plugged in again
    phone_wanted: bool,
    /// The phone's overlay (retained) while shown, and its status labels' container
    overlay: usize,
    labels: usize,
    /// Off mode: the phone's brightness before it was dimmed (dimmed now), the status shown until then (a tap)
    saved_brightness: Option<f64>,
    awake_until: Option<std::time::Instant>,
    /// Off mode is on (the setting, last frame)
    dark: bool,
    /// d25: the app is not active (resigned, backgrounded, terminating): no dimming until it is again
    inactive: bool,
    /// The TV's own "playing on the phone" cover (after "Play on phone"), on the scene's view
    tv_cover: usize,
    /// d24: the generation whose layer was logged
    layer_logged: u64,
}

/// d24: the drawable for a display of `w`x`h` pixels: at most 1080 lines and 2560 columns, the display's aspect
pub fn capped(w: u32, h: u32) -> (u32, u32) {
    let (mut cw, mut ch) = (w as f64, h as f64);
    if ch > 1080.0 {
        cw = cw * 1080.0 / ch;
        ch = 1080.0;
    }
    if cw > 2560.0 {
        ch = ch * 2560.0 / cw;
        cw = 2560.0;
    }
    (cw.round().max(1.0) as u32, ch.round().max(1.0) as u32)
}

/// Off mode: a tap shows the status this long, then the phone goes dark again
const WAKE: std::time::Duration = std::time::Duration::from_secs(5);

/// The TV as the client reads it each frame (registers the scene accessory on the first call that finds the app's
/// main view controller)
pub fn state() -> TvState {
    #[cfg(target_os = "ios")]
    unsafe {
        uikit::register_once();
        uikit::retry_registration();
        uikit::tv_cover();
        uikit::log_layer();
        uikit::cast_check();
    }
    STATE.with(|s| {
        let s = s.borrow();
        TvState {
            connected: s.view != 0,
            use_tv: s.view != 0 && !s.phone_wanted,
            view: s.view,
            width: s.size.0,
            height: s.size.1,
            generation: s.generation,
        }
    })
}

/// The phone's overlay shown or not (the client: while the TV draws the game), its line for a missing controller,
/// and dark (Settings' Phone screen on TV: Off: pure black and the backlight at its least, a tap shows the status a
/// few seconds)
///
/// pF: `mode` 0 Off (dark), 1 Status, 2 Controller: the phone is a touch controller (tv_pad.rs). With no game
/// controller connected the phone is the controller in every mode (nothing else could play the TV).
pub fn overlay(show: bool, has_controller: bool, mode: u8) {
    let _ = has_controller; // the client's counts the touch pad too: the real one is pad.rs's
    let real = crate::pad::real_connected();
    let touch = show && (mode == 2 || !real);
    let dark = show && mode == 0 && !touch;
    #[cfg(target_os = "ios")]
    unsafe {
        uikit::overlay(show, real, dark, touch);
        dark::dark_frame(dark);
    }
    #[cfg(not(target_os = "ios"))]
    let _ = (dark, touch);
}

/// pF: Settings' Cast to TV: AirPlay's route picker (AVRoutePickerView, video devices first)
pub fn cast() {
    #[cfg(target_os = "ios")]
    unsafe {
        uikit::cast();
    }
}

thread_local! {
    static OVERLAY_SHOWN: Cell<(bool, bool, bool, bool)> = const { Cell::new((false, false, false, false)) };
}

#[cfg(test)]
mod tests {
    use super::capped;

    #[test]
    fn the_drawable_stays_at_1080_lines() {
        assert_eq!(capped(3840, 2160), (1920, 1080));
        assert_eq!(capped(2560, 1440), (1920, 1080));
        assert_eq!(capped(1920, 1080), (1920, 1080));
        assert_eq!(capped(1280, 720), (1280, 720));
        assert_eq!(capped(3440, 1440), (2560, 1072));
        assert_eq!(capped(5120, 1440), (2560, 720));
    }
}

#[cfg(target_os = "ios")]
mod uikit {
    use super::*;
    use objc2::declare::ClassBuilder;
    use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, Sel};
    use objc2::{class, msg_send, sel};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    use objc2::encode::{Encode, Encoding};
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        static UIWindowSceneSessionRoleApplication: *const AnyObject;
        static UIWindowSceneSessionRoleExternalDisplayNonInteractive: *const AnyObject;
    }
    #[link(name = "QuartzCore", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AVKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGColorSpaceSRGB: *const std::ffi::c_void;
        fn CGColorSpaceCreateWithName(name: *const std::ffi::c_void) -> *mut AnyObject;
        fn CGColorSpaceRelease(space: *mut AnyObject);
    }

    /// d24: once per connection, after the client configured the TV's surface: the layer as the display gets it
    pub unsafe fn log_layer() {
        let (view, logged, generation) = STATE.with(|s| {
            let s = s.borrow();
            (s.view, s.layer_logged, s.generation)
        });
        if view == 0 || logged == generation {
            return;
        }
        unsafe {
            let layer: *mut AnyObject = msg_send![view as *mut AnyObject, layer];
            let size: CGSize = msg_send![layer, drawableSize];
            if size.width <= 0.0 {
                return;
            }
            let format: usize = msg_send![layer, pixelFormat];
            let scale: f64 = msg_send![layer, contentsScale];
            let edr: Bool = msg_send![layer, wantsExtendedDynamicRangeContent];
            let space: *mut AnyObject = msg_send![layer, colorspace];
            let count: usize = msg_send![layer, maximumDrawableCount];
            tracing::info!(
                "tv: layer drawableSize {}x{}, pixelFormat {format} (80 BGRA8Unorm, 81 BGRA8Unorm_sRGB), contentsScale {scale:.3}, EDR {}, colorspace {}, maximumDrawableCount {count}",
                size.width,
                size.height,
                edr.as_bool(),
                describe(space)
            );
            STATE.with(|s| s.borrow_mut().layer_logged = generation);
        }
    }

    fn ns_string(text: &str) -> *mut AnyObject {
        let c = std::ffi::CString::new(text).expect("no NUL");
        unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
    }

    unsafe fn describe(o: *mut AnyObject) -> String {
        if o.is_null() {
            return "nil".into();
        }
        unsafe {
            let d: *mut AnyObject = msg_send![o, description];
            let s: *const c_char = msg_send![d, UTF8String];
            CStr::from_ptr(s).to_string_lossy().into_owned()
        }
    }

    /// The run-time classes: the external scene's delegate, the Metal-backed view, the overlay's tap target
    pub fn register_classes() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            // a view whose layer is a CAMetalLayer (wgpu draws into it)
            let mut view = ClassBuilder::new("NRTvMetalView", class!(UIView)).expect("NRTvMetalView");
            extern "C" fn layer_class(_: &AnyClass, _: Sel) -> *const AnyClass {
                class!(CAMetalLayer)
            }
            view.add_class_method(sel!(layerClass), layer_class as extern "C" fn(_, _) -> _);
            view.register();

            let mut delegate = ClassBuilder::new("NRTvSceneDelegate", class!(UIResponder)).expect("NRTvSceneDelegate");
            if let Some(p) = AnyProtocol::get("UIWindowSceneDelegate") {
                delegate.add_protocol(p);
            }
            extern "C" fn will_connect(_this: &AnyObject, _: Sel, scene: *mut AnyObject, _session: *mut AnyObject, _options: *mut AnyObject) {
                unsafe { scene_will_connect(scene) }
            }
            extern "C" fn did_disconnect(_this: &AnyObject, _: Sel, scene: *mut AnyObject) {
                unsafe { scene_did_disconnect(scene) }
            }
            delegate.add_method(
                sel!(scene:willConnectToSession:options:),
                will_connect as extern "C" fn(_, _, _, _, _),
            );
            delegate.add_method(sel!(sceneDidDisconnect:), did_disconnect as extern "C" fn(_, _, _));
            delegate.register();

            let mut target = ClassBuilder::new("NRTvOverlayTarget", class!(NSObject)).expect("NRTvOverlayTarget");
            extern "C" fn tapped(_this: &AnyObject, _: Sel, _sender: *mut AnyObject) {
                // Off mode, dark: the first tap shows the status (and brings the brightness back) a few seconds; a tap
                // on the status: "Play on phone"
                let woke = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    let awake = s.awake_until.is_some_and(|t| std::time::Instant::now() < t);
                    if s.dark && !awake {
                        s.awake_until = Some(std::time::Instant::now() + WAKE);
                        true
                    } else {
                        s.phone_wanted = true;
                        false
                    }
                });
                if woke {
                    tracing::info!("tv: phone tapped: the status for a few seconds");
                } else {
                    tracing::info!("tv: \"Play on phone\" tapped");
                    super::dark::restore_brightness("play on phone");
                }
            }
            target.add_method(sel!(tapped:), tapped as extern "C" fn(_, _, _));
            target.register();
        });
    }

    /// The app's main window scene's key window's root view controller
    unsafe fn main_view_controller() -> *mut AnyObject {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let scenes: *mut AnyObject = msg_send![app, connectedScenes];
            let all: *mut AnyObject = msg_send![scenes, allObjects];
            let n: usize = msg_send![all, count];
            for i in 0..n {
                let scene: *mut AnyObject = msg_send![all, objectAtIndex: i];
                let session: *mut AnyObject = msg_send![scene, session];
                let role: *mut AnyObject = msg_send![session, role];
                let main: Bool = msg_send![role, isEqualToString: UIWindowSceneSessionRoleApplication];
                if !main.as_bool() {
                    continue;
                }
                let windows: *mut AnyObject = msg_send![scene, windows];
                let first: *mut AnyObject = msg_send![windows, firstObject];
                if first.is_null() {
                    return std::ptr::null_mut();
                }
                return msg_send![first, rootViewController];
            }
            std::ptr::null_mut()
        }
    }

    /// The scene accessory, once the app's main view controller exists (iOS 27; earlier iOS uses the Info.plist's
    /// external-display scene configuration)
    pub unsafe fn register_once() {
        if STATE.with(|s| s.borrow().registered) {
            return;
        }
        unsafe {
            let vc = main_view_controller();
            if vc.is_null() {
                return;
            }
            STATE.with(|s| s.borrow_mut().registered = true);
            let can: Bool = msg_send![vc, respondsToSelector: sel!(registerSceneAccessory:)];
            if !can.as_bool() {
                tracing::info!("tv: no scene accessories on this iOS (the Info.plist's external scene applies)");
                return;
            }
            let config: *mut AnyObject = msg_send![class!(UISceneConfiguration), alloc];
            let config: *mut AnyObject = msg_send![config, initWithName: ns_string("TV"), sessionRole: UIWindowSceneSessionRoleExternalDisplayNonInteractive];
            let delegate_class = class!(NRTvSceneDelegate);
            let _: () = msg_send![config, setDelegateClass: delegate_class];
            let accessory: *mut AnyObject =
                msg_send![class!(UISceneAccessory), externalNonInteractiveSceneAccessoryWithConfiguration: config];
            let registration: *mut AnyObject = msg_send![vc, registerSceneAccessory: accessory];
            let _: *mut AnyObject = msg_send![registration, retain];
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.vc = vc as usize;
                s.registration = registration as usize;
                s.registered_at = Some(std::time::Instant::now());
                s.tries += 1;
            });
            tracing::info!("tv: scene accessory registered on {} ({})", describe(vc), describe(registration));
        }
    }

    /// A display already attached at launch sometimes gets no scene from the first registration (seen in the
    /// simulator after the app was ended while it drew on it): registered again after 3 s without a scene, at most
    /// three times; a display attached later connects as it is plugged in
    pub unsafe fn retry_registration() {
        let (due, vc, reg) = STATE.with(|s| {
            let s = s.borrow();
            let due = s.view == 0 && s.registration != 0 && s.tries < 4
                && s.registered_at.is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(3));
            (due, s.vc, s.registration)
        });
        if !due {
            return;
        }
        unsafe {
            let vc = vc as *mut AnyObject;
            let reg = reg as *mut AnyObject;
            let available: Bool = msg_send![reg, isAvailable];
            if !available.as_bool() {
                // no display: nothing to retry (a later plug connects)
                STATE.with(|s| s.borrow_mut().registered_at = Some(std::time::Instant::now()));
                return;
            }
            tracing::info!("tv: a display is there but no scene came: registering again");
            let _: () = msg_send![vc, unregisterSceneAccessory: reg];
            let _: () = msg_send![reg, release];
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.registered = false;
                s.registration = 0;
            });
            register_once();
        }
    }

    /// After "Play on phone": the TV says so (a black cover over its last frame), once per scene
    pub unsafe fn tv_cover() {
        let (want, view) = STATE.with(|s| {
            let s = s.borrow();
            (s.phone_wanted && s.view != 0 && s.tv_cover == 0, s.view)
        });
        if !want {
            return;
        }
        unsafe {
            let v = view as *mut AnyObject;
            let bounds: CGRect = msg_send![v, bounds];
            let cover: *mut AnyObject = msg_send![class!(UIView), alloc];
            let cover: *mut AnyObject = msg_send![cover, initWithFrame: bounds];
            let black: *mut AnyObject = msg_send![class!(UIColor), blackColor];
            let _: () = msg_send![cover, setBackgroundColor: black];
            let label: *mut AnyObject = msg_send![class!(UILabel), alloc];
            let label: *mut AnyObject = msg_send![label, initWithFrame: bounds];
            let _: () = msg_send![label, setText: ns_string("PlayRO is playing on the phone. Plug the display in again to play here.")];
            let _: () = msg_send![label, setTextAlignment: 1isize];
            let grey: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: 0.7f64];
            let _: () = msg_send![label, setTextColor: grey];
            let font: *mut AnyObject = msg_send![class!(UIFont), boldSystemFontOfSize: (bounds.size.height / 30.0).max(18.0)];
            let _: () = msg_send![label, setFont: font];
            let _: () = msg_send![cover, addSubview: label];
            let _: () = msg_send![label, release];
            let _: () = msg_send![v, addSubview: cover];
            STATE.with(|s| s.borrow_mut().tv_cover = cover as usize);
            tracing::info!("tv: the TV says the game is on the phone");
        }
    }

    /// pF: AirPlay's route picker, as if its button were tapped: an AVRoutePickerView kept (nearly invisible) in the
    /// main view, its inner button sent a touch-up
    pub unsafe fn cast() {
        unsafe {
            let vc = main_view_controller();
            if vc.is_null() {
                tracing::warn!("tv: cast: no main view");
                return;
            }
            let root: *mut AnyObject = msg_send![vc, view];
            let mut picker = PICKER.get() as *mut AnyObject;
            if picker.is_null() {
                let Some(cls) = objc2::runtime::AnyClass::get("AVRoutePickerView") else {
                    tracing::warn!("tv: cast: no AVRoutePickerView");
                    return;
                };
                let p: *mut AnyObject = msg_send![cls, alloc];
                picker = msg_send![p, initWithFrame: CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 44.0, height: 44.0 } }];
                let _: () = msg_send![picker, setPrioritizesVideoDevices: true];
                let _: () = msg_send![picker, setAlpha: 0.02f64];
                PICKER.set(picker as usize);
            }
            let sup: *mut AnyObject = msg_send![picker, superview];
            if sup != root {
                let _: () = msg_send![root, addSubview: picker];
            }
            // laid out (its button has no size before), at the top left corner, under the game's own HUD
            let _: () = msg_send![root, bringSubviewToFront: picker];
            let _: () = msg_send![picker, setNeedsLayout];
            let _: () = msg_send![picker, layoutIfNeeded];
            let button = find_button(picker);
            if button.is_null() {
                tracing::warn!("tv: cast: the route picker has no button");
                return;
            }
            let _: () = msg_send![button, sendActionsForControlEvents: 64usize]; // touch up inside
            let presented: *mut AnyObject = msg_send![vc, presentedViewController];
            tracing::info!("tv: cast: AirPlay route picker's {} pressed; presented: {}", describe(button), describe(presented));
            CAST_CHECK.set(Some(std::time::Instant::now()));
            CAST_LOGGED.set(false);
        }
    }

    thread_local! {
        /// When the picker was pressed: what it presented is logged a second later
        static CAST_CHECK: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
        static CAST_LOGGED: Cell<bool> = const { Cell::new(false) };
        /// The route picker (retained), made at the first Cast to TV
        static PICKER: Cell<usize> = const { Cell::new(0) };
    }

    /// A second after Cast to TV: what the main view controller presents (the route picker's sheet, or nil)
    pub unsafe fn cast_check() {
        let Some(at) = CAST_CHECK.get() else {
            return;
        };
        if at.elapsed() > std::time::Duration::from_secs(3) {
            // out of the view again (its faint icon showed over the overlay); the system's sheet stays
            CAST_CHECK.set(None);
            let picker = PICKER.get() as *mut AnyObject;
            if !picker.is_null() {
                unsafe {
                    let _: () = msg_send![picker, removeFromSuperview];
                }
            }
            return;
        }
        if CAST_LOGGED.get() || at.elapsed() < std::time::Duration::from_secs(1) {
            return;
        }
        CAST_LOGGED.set(true);
        unsafe {
            let vc = main_view_controller();
            if vc.is_null() {
                return;
            }
            let presented: *mut AnyObject = msg_send![vc, presentedViewController];
            tracing::info!("tv: cast: a second later the main view presents {}", describe(presented));
        }
    }

    unsafe fn find_button(view: *mut AnyObject) -> *mut AnyObject {
        unsafe {
            let is: Bool = msg_send![view, isKindOfClass: class!(UIButton)];
            if is.as_bool() {
                return view;
            }
            let subs: *mut AnyObject = msg_send![view, subviews];
            let n: usize = msg_send![subs, count];
            for i in 0..n {
                let b = find_button(msg_send![subs, objectAtIndex: i]);
                if !b.is_null() {
                    return b;
                }
            }
            std::ptr::null_mut()
        }
    }

    unsafe fn scene_will_connect(scene: *mut AnyObject) {
        unsafe {
            let session: *mut AnyObject = msg_send![scene, session];
            let role: *mut AnyObject = msg_send![session, role];
            tracing::info!("tv: scene connecting, role {}", describe(role));
            let window: *mut AnyObject = msg_send![class!(UIWindow), alloc];
            let window: *mut AnyObject = msg_send![window, initWithWindowScene: scene];
            let screen: *mut AnyObject = msg_send![scene, screen];
            let bounds: CGRect = msg_send![screen, bounds];
            let scale: f64 = msg_send![screen, scale];
            let view: *mut AnyObject = msg_send![class!(NRTvMetalView), alloc];
            let view: *mut AnyObject = msg_send![view, initWithFrame: bounds];
            let _: () = msg_send![view, setContentScaleFactor: scale];
            let black: *mut AnyObject = msg_send![class!(UIColor), blackColor];
            let _: () = msg_send![view, setBackgroundColor: black];
            let vc: *mut AnyObject = msg_send![class!(UIViewController), alloc];
            let vc: *mut AnyObject = msg_send![vc, init];
            let _: () = msg_send![vc, setView: view];
            let _: () = msg_send![window, setRootViewController: vc];
            let _: () = msg_send![window, setHidden: false];
            let (nw, nh) = ((bounds.size.width * scale).round() as u32, (bounds.size.height * scale).round() as u32);
            // d24: the game draws at most 1080 lines (2560 wide) at the display's aspect, scaled up by the compositor:
            // a 4K TV showed nothing with a native 3840x2160 drawable (the glasses' 1080p worked)
            let (w, h) = super::capped(nw, nh);
            let k = h as f64 / nh as f64;
            let _: () = msg_send![view, setContentScaleFactor: scale * k];
            let layer: *mut AnyObject = msg_send![view, layer];
            // a plain 8-bit sRGB layer: no EDR (HDR TVs), opaque
            let _: () = msg_send![layer, setWantsExtendedDynamicRangeContent: false];
            let _: () = msg_send![layer, setOpaque: true];
            let srgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if !srgb.is_null() {
                let _: () = msg_send![layer, setColorspace: srgb];
                CGColorSpaceRelease(srgb);
            }
            tracing::info!(
                "tv: external window {nw}x{nh} px ({}x{} pt at {scale}x); drawing at {w}x{h} (contentsScale {:.3})",
                bounds.size.width,
                bounds.size.height,
                scale * k
            );
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.window = window as usize;
                s.view = view as usize;
                s.size = (w, h);
                s.generation += 1;
                s.phone_wanted = false;
                s.tv_cover = 0;
            });
            // d25: a TV connected while the app is active: it may dim the phone again
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let state: isize = msg_send![app, applicationState];
            if state == 0 {
                STATE.with(|s| s.borrow_mut().inactive = false);
            }
        }
    }

    unsafe fn scene_did_disconnect(_scene: *mut AnyObject) {
        tracing::info!("tv: scene disconnected");
        // d25: the backlight back now (the app may not draw another frame: AirPlay stopped from Control Center)
        super::dark::restore_brightness("TV scene disconnected");
        let window = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let w = s.window;
            s.window = 0;
            s.view = 0;
            s.size = (0, 0);
            s.generation += 1;
            s.tv_cover = 0;
            w
        });
        if window != 0 {
            unsafe {
                let w = window as *mut AnyObject;
                let _: () = msg_send![w, setHidden: true];
                let _: () = msg_send![w, release];
            }
        }
    }

    /// The phone's black overlay over the game while the TV draws it: "Playing on the TV", a line about the
    /// controller, "Tap to play on the phone"; the idle timer off while it shows
    pub unsafe fn overlay(show: bool, has_controller: bool, dark: bool, touch: bool) {
        if OVERLAY_SHOWN.get() == (show, has_controller, dark, touch) {
            return;
        }
        OVERLAY_SHOWN.set((show, has_controller, dark, touch));
        crate::tv_pad::hide();
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let _: () = msg_send![app, setIdleTimerDisabled: show];
            let old = STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.labels = 0;
                std::mem::take(&mut s.overlay)
            });
            if old != 0 {
                let o = old as *mut AnyObject;
                let _: () = msg_send![o, removeFromSuperview];
                let _: () = msg_send![o, release];
            }
            if !show {
                return;
            }
            let vc = main_view_controller();
            if vc.is_null() {
                return;
            }
            let root: *mut AnyObject = msg_send![vc, view];
            let bounds: CGRect = msg_send![root, bounds];
            let o: *mut AnyObject = msg_send![class!(UIView), alloc];
            let o: *mut AnyObject = msg_send![o, initWithFrame: bounds];
            let _: () = msg_send![o, setAutoresizingMask: 18usize]; // flexible width | height
            let black: *mut AnyObject = msg_send![class!(UIColor), blackColor];
            let _: () = msg_send![o, setBackgroundColor: black];
            if touch {
                // pF: the phone is the controller: the touch pad, and "Play on phone" in the top middle
                let pad = crate::tv_pad::make((0.0, 0.0, bounds.size.width, bounds.size.height));
                let _: () = msg_send![o, addSubview: pad];
                let _: () = msg_send![pad, release];
                let button: *mut AnyObject = msg_send![class!(UIButton), buttonWithType: 1isize]; // system
                let w = 150.0;
                let frame = CGRect { origin: CGPoint { x: (bounds.size.width - w) / 2.0, y: 8.0 }, size: CGSize { width: w, height: 34.0 } };
                let _: () = msg_send![button, setFrame: frame];
                let _: () = msg_send![button, setTitle: ns_string("Play on phone"), forState: 0usize];
                let grey: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: 0.6f64];
                let _: () = msg_send![button, setTitleColor: grey, forState: 0usize];
                let _: () = msg_send![button, setAutoresizingMask: 5usize]; // flexible left | right margins
                let target: *mut AnyObject = msg_send![class!(NRTvOverlayTarget), new];
                let _: () = msg_send![button, addTarget: target, action: sel!(tapped:), forControlEvents: 64usize];
                let _: () = msg_send![o, addSubview: button];
                let _: () = msg_send![root, addSubview: o];
                STATE.with(|s| s.borrow_mut().overlay = o as usize);
                tracing::info!("tv: phone overlay shown: touch controller (controller {})", if has_controller { "connected" } else { "missing" });
                return;
            }
            let lines = [
                ("Playing on the TV", 30.0f64, 1.0f64),
                (
                    if has_controller {
                        "The controller plays. Keep the phone nearby."
                    } else {
                        "Connect a controller to play on the TV (Settings > Bluetooth)."
                    },
                    17.0,
                    0.75,
                ),
                (if dark { "Tap again to play on the phone" } else { "Play on phone: tap here" }, 17.0, 0.55),
            ];
            let labels: *mut AnyObject = msg_send![class!(UIView), alloc];
            let labels: *mut AnyObject = msg_send![labels, initWithFrame: bounds];
            let _: () = msg_send![labels, setAutoresizingMask: 18usize];
            let _: () = msg_send![labels, setUserInteractionEnabled: false];
            let _: () = msg_send![o, addSubview: labels];
            let mut y = bounds.size.height / 2.0 - 60.0;
            for (text, size, alpha) in lines {
                let label: *mut AnyObject = msg_send![class!(UILabel), alloc];
                let frame = CGRect { origin: CGPoint { x: 0.0, y }, size: CGSize { width: bounds.size.width, height: size * 1.6 } };
                let label: *mut AnyObject = msg_send![label, initWithFrame: frame];
                let _: () = msg_send![label, setText: ns_string(text)];
                let _: () = msg_send![label, setTextAlignment: 1isize]; // centred
                let colour: *mut AnyObject = msg_send![class!(UIColor), colorWithWhite: 1.0f64, alpha: alpha];
                let _: () = msg_send![label, setTextColor: colour];
                let font: *mut AnyObject = msg_send![class!(UIFont), boldSystemFontOfSize: size];
                let _: () = msg_send![label, setFont: font];
                let _: () = msg_send![label, setAutoresizingMask: 2usize]; // flexible width
                let _: () = msg_send![labels, addSubview: label];
                let _: () = msg_send![label, release];
                y += size * 1.6 + 14.0;
            }
            let target: *mut AnyObject = msg_send![class!(NRTvOverlayTarget), new];
            let tap: *mut AnyObject = msg_send![class!(UITapGestureRecognizer), alloc];
            let tap: *mut AnyObject = msg_send![tap, initWithTarget: target, action: sel!(tapped:)];
            let _: () = msg_send![o, addGestureRecognizer: tap];
            let _: () = msg_send![root, addSubview: o];
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.overlay = o as usize;
                s.labels = labels as usize;
            });
            tracing::info!("tv: phone overlay shown (controller {})", if has_controller { "connected" } else { "missing" });
        }
    }
}

#[cfg(target_os = "ios")]
mod dark {
    use super::*;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    unsafe fn main_screen() -> *mut AnyObject {
        unsafe { msg_send![class!(UIScreen), mainScreen] }
    }

    /// d25: how far the phone is dimmed (0.01: the least, never 0)
    const DIM_TO: f64 = 0.01;

    /// The backlight back where the player had it (unplugged, the status tapped awake, the app leaving the screen),
    /// the marker file removed
    pub fn restore_brightness(why: &str) {
        if let Some(b) = STATE.with(|s| s.borrow_mut().saved_brightness.take()) {
            unsafe {
                let _: () = msg_send![main_screen(), setBrightness: b];
            }
            tracing::info!("tv: phone brightness restored to {b:.2} ({why})");
        }
        if let Some(p) = super::marker_path()
            && p.exists()
        {
            let _ = std::fs::remove_file(&p);
        }
    }

    /// At launch: a marker left by a run that ended dimmed (a force-quit, a crash): its brightness given back
    pub fn recover() {
        let Some(p) = super::marker_path() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(&p) else {
            return;
        };
        if let Ok(b) = text.trim().parse::<f64>() {
            unsafe {
                let _: () = msg_send![main_screen(), setBrightness: b.clamp(0.05, 1.0)];
            }
            tracing::info!("tv: launch: the last run ended with the phone dimmed: brightness restored to {b:.2}");
        }
        let _ = std::fs::remove_file(&p);
    }

    /// Once a frame: Off mode's dark phone (labels hidden, backlight least) or its status (a tap: a few seconds)
    pub unsafe fn dark_frame(dark: bool) {
        let (labels, awake, dimmed) = STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.dark = dark;
            if !dark {
                s.awake_until = None;
            }
            let awake = s.awake_until.is_some_and(|t| std::time::Instant::now() < t);
            if !awake {
                s.awake_until = None;
            }
            (s.labels, awake, s.saved_brightness.is_some())
        });
        let inactive = STATE.with(|s| s.borrow().inactive);
        let black_now = dark && !awake && !inactive;
        if labels != 0 {
            unsafe {
                let l = labels as *mut AnyObject;
                let _: () = msg_send![l, setHidden: black_now];
            }
        }
        if black_now && !dimmed {
            unsafe {
                let screen = main_screen();
                let was: f64 = msg_send![screen, brightness];
                STATE.with(|s| s.borrow_mut().saved_brightness = Some(was));
                // the marker first: a run killed while dimmed is undone at the next launch
                if let Some(p) = super::marker_path() {
                    let _ = std::fs::write(&p, format!("{was}"));
                }
                // the least the display takes (not 0: never wholly unreadable)
                let _: () = msg_send![screen, setBrightness: DIM_TO];
                tracing::info!("tv: phone dimmed (brightness {was:.2} -> {DIM_TO})");
            }
        } else if !black_now && dimmed {
            restore_brightness(if inactive { "inactive" } else { "status shown or TV gone" });
        }
    }
}

/// The run-time classes, before UIApplicationMain (the Info.plist names NRTvSceneDelegate)
pub fn init() {
    #[cfg(target_os = "ios")]
    {
        uikit::register_classes();
        dark::recover();
        unsafe {
            let center: *mut objc2::runtime::AnyObject =
                objc2::msg_send![objc2::class!(NSNotificationCenter), defaultCenter];
            crate::lifecycle::observe(center, "UIApplicationDidBecomeActiveNotification", became_active);
            crate::lifecycle::observe(center, "UIApplicationWillTerminateNotification", || restore_now("will terminate"));
            crate::lifecycle::observe(center, "UISceneDidDisconnectNotification", main_scene_gone);
        }
    }
}

/// d25: a scene gone: the main one (the app closing) gives the backlight back; the TV's restores in its delegate
fn main_scene_gone() {
    #[cfg(target_os = "ios")]
    dark::restore_brightness("a scene disconnected");
}

/// A tap on the phone's overlay (the client's script: `tv_tap`), as UIKit's gesture does
pub fn tap() {
    #[cfg(target_os = "ios")]
    unsafe {
        let target: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NRTvOverlayTarget), new];
        let _: () = objc2::msg_send![target, tapped: std::ptr::null_mut::<objc2::runtime::AnyObject>()];
        let _: () = objc2::msg_send![target, release];
    }
}

/// d25: the phone's backlight back as the player had it (and the dim marker cleared), from any of: resign active,
/// background, will terminate, the TV's scene gone, Exit Game, "Play on phone". Until the app is active again it is
/// not dimmed again
pub fn restore_now(why: &str) {
    #[cfg(target_os = "ios")]
    {
        STATE.with(|s| s.borrow_mut().inactive = true);
        dark::restore_brightness(why);
    }
    #[cfg(not(target_os = "ios"))]
    let _ = why;
}

/// d25: the app active again: TV mode may dim the phone again (a TV still connected)
fn became_active() {
    STATE.with(|s| s.borrow_mut().inactive = false);
}

/// d25: the dimmed marker (the brightness to give back), under Library/ so a later launch restores it after a crash or
/// a force-quit no handler saw
fn marker_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/tv-dimmed-brightness.txt"))
}
