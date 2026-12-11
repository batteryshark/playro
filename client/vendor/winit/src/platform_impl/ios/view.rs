#![allow(clippy::unnecessary_cast)]
use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::rc::Allocated;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{class, declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass};
use objc2_foundation::{
    CGFloat, CGPoint, CGRect, CGSize, MainThreadMarker, NSObject, NSSet, NSString,
};
use objc2_ui_kit::{
    UICoordinateSpace, UIEvent, UIForceTouchCapability, UIGestureRecognizer,
    UIGestureRecognizerDelegate, UIGestureRecognizerState, UIKeyInput, UIPanGestureRecognizer,
    UIPinchGestureRecognizer, UIResponder, UIRotationGestureRecognizer, UITapGestureRecognizer,
    UITextAutocapitalizationType, UITextAutocorrectionType, UITextInputTraits,
    UIKeyboardType, UITextSmartDashesType, UITextSmartQuotesType, UITextSpellCheckingType, UITouch, UITouchPhase,
    UITouchType, UITraitEnvironment, UIView,
};

use super::app_state::{self, EventWrapper};
use super::window::WinitUIWindow;
use crate::dpi::PhysicalPosition;
use crate::event::{ElementState, Event, Force, Ime, KeyEvent, Touch, TouchPhase, WindowEvent};
use crate::keyboard::{Key, KeyCode, KeyLocation, NamedKey, NativeKeyCode, PhysicalKey};
use crate::platform_impl::platform::DEVICE_ID;
use crate::platform_impl::KeyEventExtra;
use crate::window::{WindowAttributes, WindowId as RootWindowId};

pub struct WinitViewState {
    pinch_gesture_recognizer: RefCell<Option<Retained<UIPinchGestureRecognizer>>>,
    doubletap_gesture_recognizer: RefCell<Option<Retained<UITapGestureRecognizer>>>,
    rotation_gesture_recognizer: RefCell<Option<Retained<UIRotationGestureRecognizer>>>,
    pan_gesture_recognizer: RefCell<Option<Retained<UIPanGestureRecognizer>>>,

    // for iOS delta references the start of the Gesture
    rotation_last_delta: Cell<CGFloat>,
    pinch_last_delta: Cell<CGFloat>,
    pan_last_delta: Cell<CGPoint>,

    // nostalre-client: the on-screen keyboard's bar (inputAccessoryView): what is being typed (the field may be under
    // the keyboard) and Done, which puts the keyboard away
    keyboard_bar: RefCell<Option<Retained<AnyObject>>>,
    keyboard_text: RefCell<Option<Retained<AnyObject>>>,
    // nostalre-client (kg): the focused text field takes digits only (an amount, zeny): the number pad
    keyboard_numeric: Cell<bool>,
    // nostalre-client (cb): the keyboard's bar is left off (the game draws its own compose bar over the keys)
    keyboard_bar_off: Cell<bool>,
}

declare_class!(
    pub(crate) struct WinitView;

    unsafe impl ClassType for WinitView {
        #[inherits(UIResponder, NSObject)]
        type Super = UIView;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "WinitUIView";
    }

    impl DeclaredClass for WinitView {
        type Ivars = WinitViewState;
    }

    unsafe impl WinitView {
        #[method(drawRect:)]
        fn draw_rect(&self, rect: CGRect) {
            let mtm = MainThreadMarker::new().unwrap();
            let window = self.window().unwrap();
            app_state::handle_nonuser_event(
                mtm,
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::RedrawRequested,
                }),
            );
            let _: () = unsafe { msg_send![super(self), drawRect: rect] };
        }

        #[method(layoutSubviews)]
        fn layout_subviews(&self) {
            let mtm = MainThreadMarker::new().unwrap();
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };

            let window = self.window().unwrap();
            let screen = window.screen();
            let window_bounds = self.desired_frame();
            let screen_frame = window_bounds;
            let scale_factor = screen.scale();
            let size = crate::dpi::LogicalSize {
                width: screen_frame.size.width as f64,
                height: screen_frame.size.height as f64,
            }
            .to_physical(scale_factor as f64);

            // If the app is started in landscape, the view frame and window bounds can be mismatched.
            // The view frame will be in portrait and the window bounds in landscape. So apply the
            // window bounds to the view frame to make it consistent.
            let view_frame = self.frame();
            if view_frame != window_bounds {
                self.setFrame(window_bounds);
            }
            if std::env::var_os("NOSTALRE_TRACE").is_some() {
                let (bounds, t): (CGRect, [f64; 6]) = unsafe { (msg_send![self, bounds], msg_send![self, transform]) };
                let sub: CGRect = unsafe {
                    let layer: *mut AnyObject = msg_send![self, layer];
                    let subs: *mut AnyObject = msg_send![layer, sublayers];
                    let n: usize = if subs.is_null() { 0 } else { msg_send![subs, count] };
                    if n > 0 { let l: *mut AnyObject = msg_send![subs, objectAtIndex: 0usize]; msg_send![l, frame] } else { CGRect::default() }
                };
                eprintln!("ios view: frame {view_frame:?} -> {window_bounds:?} (window {:?}); now bounds {bounds:?} transform {t:?} sublayer {sub:?}", window.bounds());
            }

            app_state::handle_nonuser_event(
                mtm,
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::Resized(size),
                }),
            );
        }

        #[method(setContentScaleFactor:)]
        fn set_content_scale_factor(&self, untrusted_scale_factor: CGFloat) {
            let mtm = MainThreadMarker::new().unwrap();
            let _: () =
                unsafe { msg_send![super(self), setContentScaleFactor: untrusted_scale_factor] };

            // `window` is null when `setContentScaleFactor` is invoked prior to `[UIWindow
            // makeKeyAndVisible]` at window creation time (either manually or internally by
            // UIKit when the `UIView` is first created), in which case we send no events here
            let window = match self.window() {
                Some(window) => window,
                None => return,
            };
            // `setContentScaleFactor` may be called with a value of 0, which means "reset the
            // content scale factor to a device-specific default value", so we can't use the
            // parameter here. We can query the actual factor using the getter
            let scale_factor = self.contentScaleFactor();
            assert!(
                !scale_factor.is_nan()
                    && scale_factor.is_finite()
                    && scale_factor.is_sign_positive()
                    && scale_factor > 0.0,
                "invalid scale_factor set on UIView",
            );
            let scale_factor = scale_factor as f64;
            let bounds = self.bounds();
            let screen = window.screen();
            let screen_space = screen.coordinateSpace();
            let screen_frame = self.convertRect_toCoordinateSpace(bounds, &screen_space);
            let size = crate::dpi::LogicalSize {
                width: screen_frame.size.width as f64,
                height: screen_frame.size.height as f64,
            };
            let window_id = RootWindowId(window.id());
            app_state::handle_nonuser_events(
                mtm,
                std::iter::once(EventWrapper::ScaleFactorChanged(
                    app_state::ScaleFactorChanged {
                        window,
                        scale_factor,
                        suggested_size: size.to_physical(scale_factor),
                    },
                ))
                .chain(std::iter::once(EventWrapper::StaticEvent(
                    Event::WindowEvent {
                        window_id,
                        event: WindowEvent::Resized(size.to_physical(scale_factor)),
                    },
                ))),
            );
        }

        #[method(touchesBegan:withEvent:)]
        fn touches_began(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesMoved:withEvent:)]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesEnded:withEvent:)]
        fn touches_ended(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesCancelled:withEvent:)]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(pinchGesture:)]
        fn pinch_gesture(&self, recognizer: &UIPinchGestureRecognizer) {
            let window = self.window().unwrap();

            let (phase, delta) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().pinch_last_delta.set(recognizer.scale());
                    (TouchPhase::Started, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_scale: f64 = self.ivars().pinch_last_delta.replace(recognizer.scale());
                    (TouchPhase::Moved, recognizer.scale() - last_scale)
                }
                UIGestureRecognizerState::Ended => {
                    let last_scale: f64 = self.ivars().pinch_last_delta.replace(0.0);
                    (TouchPhase::Moved, recognizer.scale() - last_scale)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    self.ivars().rotation_last_delta.set(0.0);
                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -recognizer.scale())
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };

            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::PinchGesture {
                    device_id: DEVICE_ID,
                    delta: delta as f64,
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        #[method(doubleTapGesture:)]
        fn double_tap_gesture(&self, recognizer: &UITapGestureRecognizer) {
            let window = self.window().unwrap();

            if recognizer.state() == UIGestureRecognizerState::Ended {
                let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::DoubleTapGesture {
                        device_id: DEVICE_ID,
                    },
                });

                let mtm = MainThreadMarker::new().unwrap();
                app_state::handle_nonuser_event(mtm, gesture_event);
            }
        }

        #[method(rotationGesture:)]
        fn rotation_gesture(&self, recognizer: &UIRotationGestureRecognizer) {
            let window = self.window().unwrap();

            let (phase, delta) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().rotation_last_delta.set(0.0);

                    (TouchPhase::Started, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_rotation = self.ivars().rotation_last_delta.replace(recognizer.rotation());

                    (TouchPhase::Moved, recognizer.rotation() - last_rotation)
                }
                UIGestureRecognizerState::Ended => {
                    let last_rotation = self.ivars().rotation_last_delta.replace(0.0);

                    (TouchPhase::Ended, recognizer.rotation() - last_rotation)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    self.ivars().rotation_last_delta.set(0.0);

                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -recognizer.rotation())
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };

            // Make delta negative to match macos, convert to degrees
            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::RotationGesture {
                    device_id: DEVICE_ID,
                    delta: -delta.to_degrees() as _,
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        #[method(panGesture:)]
        fn pan_gesture(&self, recognizer: &UIPanGestureRecognizer) {
            let window = self.window().unwrap();

            let translation = recognizer.translationInView(Some(self));

            let (phase, dx, dy) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().pan_last_delta.set(translation);

                    (TouchPhase::Started, 0.0, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(translation);

                    let dx = translation.x - last_pan.x;
                    let dy = translation.y - last_pan.y;

                    (TouchPhase::Moved, dx, dy)
                }
                UIGestureRecognizerState::Ended => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(CGPoint{x:0.0, y:0.0});

                    let dx = translation.x - last_pan.x;
                    let dy = translation.y - last_pan.y;

                    (TouchPhase::Ended, dx, dy)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(CGPoint{x:0.0, y:0.0});

                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -last_pan.x, -last_pan.y)
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };


            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::PanGesture {
                    device_id: DEVICE_ID,
                    delta: PhysicalPosition::new(dx as _, dy as _),
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        #[method(canBecomeFirstResponder)]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        // nostalre-client: the keyboard's bar (keyboard_bar)
        #[method(inputAccessoryView)]
        fn input_accessory_view(&self) -> *mut AnyObject {
            if self.ivars().keyboard_bar_off.get() {
                return std::ptr::null_mut();
            }
            self.keyboard_bar()
        }

        // nostalre-client (cb): the on-screen keyboard's frame is changing (up, down, its bar in or out): where its
        // top will be, in the view's points, for the game (platform::ios::keyboard_top)
        #[method(nostalreKeyboardFrame:)]
        fn keyboard_frame(&self, note: *mut AnyObject) {
            unsafe {
                if note.is_null() {
                    return;
                }
                let info: *mut AnyObject = msg_send![note, userInfo];
                if info.is_null() {
                    return;
                }
                let key = NSString::from_str("UIKeyboardFrameEndUserInfoKey");
                let value: *mut AnyObject = msg_send![info, objectForKey: &*key];
                if value.is_null() {
                    return;
                }
                let frame: CGRect = msg_send![value, CGRectValue];
                let local: CGRect = msg_send![self, convertRect: frame, fromView: std::ptr::null::<AnyObject>()];
                let h = self.bounds().size.height;
                let top = local.origin.y as f64;
                set_keyboard_top((local.size.height > 1.0 && top < h as f64 - 1.0).then_some(top.max(0.0)));
            }
        }

        // nostalre-client: the keyboard went away, by Done, the app or iOS: an Ime::Disabled tells the app, so a
        // text field it still has focused can let go of it
        #[method(resignFirstResponder)]
        fn resign_first_responder(&self) -> bool {
            let resigned: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if resigned {
                if let Some(window) = self.window() {
                    let mtm = MainThreadMarker::new().unwrap();
                    app_state::handle_nonuser_event(
                        mtm,
                        EventWrapper::StaticEvent(Event::WindowEvent {
                            window_id: RootWindowId(window.id()),
                            event: WindowEvent::Ime(Ime::Disabled),
                        }),
                    );
                }
            }
            resigned
        }

        // nostalre-client: the bar's Done
        #[method(nostalreHideKeyboard:)]
        fn hide_keyboard(&self, _sender: *mut AnyObject) {
            let _: bool = unsafe { msg_send![self, resignFirstResponder] };
        }
    }

    unsafe impl NSObjectProtocol for WinitView {}

    unsafe impl UIGestureRecognizerDelegate for WinitView {
        #[method(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:)]
        fn should_recognize_simultaneously(&self, _gesture_recognizer: &UIGestureRecognizer, _other_gesture_recognizer: &UIGestureRecognizer) -> bool {
            true
        }
    }

    // nostalre-client: typed text arrives as written (names, passwords, @commands): no capital first letter,
    // no autocorrection, no smart quotes or dashes
    unsafe impl UITextInputTraits for WinitView {
        #[method(autocapitalizationType)]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            UITextAutocapitalizationType::None
        }

        #[method(autocorrectionType)]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            UITextAutocorrectionType::No
        }

        #[method(spellCheckingType)]
        fn spell_checking_type(&self) -> UITextSpellCheckingType {
            UITextSpellCheckingType::No
        }

        #[method(smartQuotesType)]
        fn smart_quotes_type(&self) -> UITextSmartQuotesType {
            UITextSmartQuotesType::No
        }

        #[method(smartDashesType)]
        fn smart_dashes_type(&self) -> UITextSmartDashesType {
            UITextSmartDashesType::No
        }

        // nostalre-client (kg): the number pad for a digits-only field (ASCII digits whatever the region's
        // numerals); the bar above it (keyboard_bar) keeps Done, as the pad has no Return
        #[method(keyboardType)]
        fn keyboard_type(&self) -> UIKeyboardType {
            if self.ivars().keyboard_numeric.get() {
                UIKeyboardType::ASCIICapableNumberPad
            } else {
                UIKeyboardType::Default
            }
        }
    }

    unsafe impl UIKeyInput for WinitView {
        #[method(hasText)]
        fn has_text(&self) -> bool {
            true
        }

        #[method(insertText:)]
        fn insert_text(&self, text: &NSString) {
            self.handle_insert_text(text)
        }

        #[method(deleteBackward)]
        fn delete_backward(&self) {
            self.handle_delete_backward()
        }
    }
);

impl WinitView {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        window_attributes: &WindowAttributes,
        frame: CGRect,
    ) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(WinitViewState {
            pinch_gesture_recognizer: RefCell::new(None),
            doubletap_gesture_recognizer: RefCell::new(None),
            rotation_gesture_recognizer: RefCell::new(None),
            pan_gesture_recognizer: RefCell::new(None),

            rotation_last_delta: Cell::new(0.0),
            pinch_last_delta: Cell::new(0.0),
            pan_last_delta: Cell::new(CGPoint { x: 0.0, y: 0.0 }),
            keyboard_bar: RefCell::new(None),
            keyboard_text: RefCell::new(None),
            keyboard_numeric: Cell::new(false),
            keyboard_bar_off: Cell::new(false),
        });
        let this: Retained<Self> = unsafe { msg_send_id![super(this), initWithFrame: frame] };

        // nostalre-client (cb): told where the on-screen keyboard is (keyboard_frame)
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let name = NSString::from_str("UIKeyboardWillChangeFrameNotification");
            let _: () = msg_send![
                center,
                addObserver: &*this,
                selector: sel!(nostalreKeyboardFrame:),
                name: &*name,
                object: std::ptr::null::<AnyObject>()
            ];
        }

        this.setMultipleTouchEnabled(true);

        if let Some(scale_factor) = window_attributes.platform_specific.scale_factor {
            this.setContentScaleFactor(scale_factor as _);
        }

        this
    }

    /// nostalre-client: the on-screen keyboard's bar, made the first time it is asked for: the text being typed
    /// (cut at its start when long, so the end being typed shows) and Done
    fn keyboard_bar(&self) -> *mut AnyObject {
        if let Some(bar) = &*self.ivars().keyboard_bar.borrow() {
            return Retained::as_ptr(bar) as *mut AnyObject;
        }
        let width = self.bounds().size.width.max(320.0);
        unsafe {
            let bar: Allocated<AnyObject> = msg_send_id![class!(UIToolbar), alloc];
            let bar: Retained<AnyObject> = msg_send_id![
                bar,
                initWithFrame: CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width, 44.0))
            ];
            let label: Allocated<AnyObject> = msg_send_id![class!(UILabel), alloc];
            let label: Retained<AnyObject> = msg_send_id![
                label,
                initWithFrame: CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width * 0.75, 32.0))
            ];
            // NSLineBreakByTruncatingHead
            let _: () = msg_send![&*label, setLineBreakMode: 3isize];
            let text_item: Allocated<AnyObject> = msg_send_id![class!(UIBarButtonItem), alloc];
            let text_item: Retained<AnyObject> = msg_send_id![text_item, initWithCustomView: &*label];
            // UIBarButtonSystemItemFlexibleSpace, UIBarButtonSystemItemDone
            let space: Allocated<AnyObject> = msg_send_id![class!(UIBarButtonItem), alloc];
            let space: Retained<AnyObject> = msg_send_id![
                space,
                initWithBarButtonSystemItem: 5isize,
                target: std::ptr::null::<AnyObject>(),
                action: sel!(nostalreHideKeyboard:)
            ];
            let done: Allocated<AnyObject> = msg_send_id![class!(UIBarButtonItem), alloc];
            let done: Retained<AnyObject> = msg_send_id![
                done,
                initWithBarButtonSystemItem: 0isize,
                target: self,
                action: sel!(nostalreHideKeyboard:)
            ];
            let items = [
                Retained::as_ptr(&text_item),
                Retained::as_ptr(&space),
                Retained::as_ptr(&done),
            ];
            let items: Retained<AnyObject> =
                msg_send_id![class!(NSArray), arrayWithObjects: items.as_ptr(), count: 3usize];
            let _: () = msg_send![&*bar, setItems: &*items, animated: false];
            let pointer = Retained::as_ptr(&bar) as *mut AnyObject;
            *self.ivars().keyboard_text.borrow_mut() = Some(label);
            *self.ivars().keyboard_bar.borrow_mut() = Some(bar);
            pointer
        }
    }

    /// nostalre-client (kg): the number pad (`numeric`) or the letters for the next keyboard; a keyboard already up
    /// changes over at once (reloadInputViews)
    pub(crate) fn set_keyboard_numeric(&self, numeric: bool) {
        if self.ivars().keyboard_numeric.replace(numeric) != numeric && unsafe { self.isFirstResponder() } {
            unsafe { self.reloadInputViews() };
        }
    }

    /// nostalre-client (cb): the keyboard's bar shown (`true`) or left off; a keyboard already up changes at once
    pub(crate) fn set_keyboard_bar(&self, shown: bool) {
        if self.ivars().keyboard_bar_off.replace(!shown) != !shown && unsafe { self.isFirstResponder() } {
            unsafe { self.reloadInputViews() };
        }
    }

    /// nostalre-client: the text the keyboard's bar shows
    pub(crate) fn set_keyboard_preview(&self, text: &str) {
        self.keyboard_bar();
        if let Some(label) = &*self.ivars().keyboard_text.borrow() {
            let text = NSString::from_str(text);
            let _: () = unsafe { msg_send![&**label, setText: &*text] };
        }
    }

    fn window(&self) -> Option<Retained<WinitUIWindow>> {
        // SAFETY: `WinitView`s are always installed in a `WinitUIWindow`
        (**self).window().map(|window| unsafe { Retained::cast(window) })
    }

    pub(crate) fn recognize_pinch_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().pinch_gesture_recognizer.borrow().is_none() {
                let pinch = unsafe {
                    UIPinchGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(pinchGesture:)),
                    )
                };
                pinch.setDelegate(Some(ProtocolObject::from_ref(self)));
                self.addGestureRecognizer(&pinch);
                self.ivars().pinch_gesture_recognizer.replace(Some(pinch));
            }
        } else if let Some(recognizer) = self.ivars().pinch_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_pan_gesture(
        &self,
        should_recognize: bool,
        minimum_number_of_touches: u8,
        maximum_number_of_touches: u8,
    ) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().pan_gesture_recognizer.borrow().is_none() {
                let pan = unsafe {
                    UIPanGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(panGesture:)),
                    )
                };
                pan.setDelegate(Some(ProtocolObject::from_ref(self)));
                pan.setMinimumNumberOfTouches(minimum_number_of_touches as _);
                pan.setMaximumNumberOfTouches(maximum_number_of_touches as _);
                self.addGestureRecognizer(&pan);
                self.ivars().pan_gesture_recognizer.replace(Some(pan));
            }
        } else if let Some(recognizer) = self.ivars().pan_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_doubletap_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().doubletap_gesture_recognizer.borrow().is_none() {
                let tap = unsafe {
                    UITapGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(doubleTapGesture:)),
                    )
                };
                tap.setDelegate(Some(ProtocolObject::from_ref(self)));
                tap.setNumberOfTapsRequired(2);
                tap.setNumberOfTouchesRequired(1);
                self.addGestureRecognizer(&tap);
                self.ivars().doubletap_gesture_recognizer.replace(Some(tap));
            }
        } else if let Some(recognizer) = self.ivars().doubletap_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_rotation_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().rotation_gesture_recognizer.borrow().is_none() {
                let rotation = unsafe {
                    UIRotationGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(rotationGesture:)),
                    )
                };
                rotation.setDelegate(Some(ProtocolObject::from_ref(self)));
                self.addGestureRecognizer(&rotation);
                self.ivars().rotation_gesture_recognizer.replace(Some(rotation));
            }
        } else if let Some(recognizer) = self.ivars().rotation_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    /// nostalre-client: where the game's view goes in its window (the screen less the safe area's sides, by the
    /// interface's orientation)
    fn desired_frame(&self) -> CGRect {
        let window = self.window().unwrap();
        // nostalre-client (pI): the window keeps the frame it was made with (winit sets it, and moves it between
        // screens at launch), so after a turn it can stay the old orientation's, off to the side: it fills the
        // screen as the interface now stands
        let screen_rect = window.screen().bounds();
        if window.frame() != screen_rect {
            window.setFrame(screen_rect);
        }
        // nostalre-client (pI): the screen's bounds follow the interface's orientation at once; while the
        // interface turns (the DS-style portrait layout) the window's bounds can still be the old orientation's
        // and its insets the new one's (the view was set to a stale, rotated strip)
        let screen = window.screen();
        let mut window_bounds = screen.bounds();
        // the scene's interface orientation is the one to trust (1, 2 upright; 3, 4 landscape); the bounds are
        // laid out that way round
        let orientation: isize = unsafe {
            let scene: *mut objc2::runtime::AnyObject = msg_send![&window, windowScene];
            if scene.is_null() { 0 } else { msg_send![scene, interfaceOrientation] }
        };
        let (long, short) = (
            window_bounds.size.width.max(window_bounds.size.height),
            window_bounds.size.width.min(window_bounds.size.height),
        );
        let landscape = match orientation {
            1 | 2 => false,
            3 | 4 => true,
            _ => window_bounds.size.width >= window_bounds.size.height,
        };
        window_bounds.origin = CGPoint { x: 0.0, y: 0.0 };
        window_bounds.size = if landscape { CGSize { width: long, height: short } } else { CGSize { width: short, height: long } };
        // nostalre-client: the view keeps clear of the left and right safe area insets (a landscape
        // iPhone's Dynamic Island and rounded corners), which would cover the game's controls at the
        // screen's edges; the window's black shows there. Top and bottom (the home indicator) stay drawn.
        // pI: upright, the top (the Dynamic Island) and the bottom (the home indicator) instead, so the game's
        // HUD at the top and the control deck at the bottom stay clear of them. Insets of the other
        // orientation (asked mid-turn) are read turned: the island's side is the larger
        // fy3 (rv4 C3): the view fills the screen (the world drawn edge to edge, behind the island and the home
        // indicator); the insets are kept for the game's interface, which stays inside them (`safe_insets`)
        let i = window.safeAreaInsets();
        let island = i.left.max(i.right).max(i.top);
        let insets = if landscape {
            let (l, r) = if i.left == 0.0 && i.right == 0.0 { (island, island) } else { (i.left, i.right) };
            [l, 0.0, r, 0.0]
        } else {
            let (t, b) = if i.top == 0.0 { (island, i.bottom.max(34.0_f64.min(island))) } else { (i.top, i.bottom) };
            [0.0, t, 0.0, b]
        };
        if std::env::var_os("NOSTALRE_LETTERBOX").is_some() {
            // the old letterbox (the view kept clear of the insets), for comparison
            window_bounds.origin.x += insets[0];
            window_bounds.origin.y += insets[1];
            window_bounds.size.width -= insets[0] + insets[2];
            window_bounds.size.height -= insets[1] + insets[3];
            set_safe_insets([0.0; 4]);
        } else {
            set_safe_insets(insets);
        }
        window_bounds
    }

    /// nostalre-client (pI): the view laid out again when it is not where the interface's orientation wants it (an
    /// interface turned without a layout pass reaching the view)
    pub(crate) fn check_layout(&self) {
        if self.window().is_some() && self.frame() != self.desired_frame() {
            unsafe { self.setNeedsLayout() };
        }
    }

    fn handle_touches(&self, touches: &NSSet<UITouch>) {
        let window = self.window().unwrap();
        let mut touch_events = Vec::new();
        let os_supports_force = app_state::os_capabilities().force_touch;
        for touch in touches {
            // nostalre-client: in the view, which no longer starts at the window's left edge (layoutSubviews)
            let logical_location = touch.locationInView(Some(self));
            let touch_type = touch.r#type();
            let force = if os_supports_force {
                let trait_collection = self.traitCollection();
                let touch_capability = trait_collection.forceTouchCapability();
                // Both the OS _and_ the device need to be checked for force touch support.
                if touch_capability == UIForceTouchCapability::Available
                    || touch_type == UITouchType::Pencil
                {
                    let force = touch.force();
                    let max_possible_force = touch.maximumPossibleForce();
                    let altitude_angle: Option<f64> = if touch_type == UITouchType::Pencil {
                        let angle = touch.altitudeAngle();
                        Some(angle as _)
                    } else {
                        None
                    };
                    Some(Force::Calibrated {
                        force: force as _,
                        max_possible_force: max_possible_force as _,
                        altitude_angle,
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let touch_id = touch as *const UITouch as u64;
            let phase = touch.phase();
            let phase = match phase {
                UITouchPhase::Began => TouchPhase::Started,
                UITouchPhase::Moved => TouchPhase::Moved,
                // 2 is UITouchPhase::Stationary and is not expected here
                UITouchPhase::Ended => TouchPhase::Ended,
                UITouchPhase::Cancelled => TouchPhase::Cancelled,
                _ => panic!("unexpected touch phase: {phase:?}"),
            };

            let physical_location = {
                let scale_factor = self.contentScaleFactor();
                PhysicalPosition::from_logical::<(f64, f64), f64>(
                    (logical_location.x as _, logical_location.y as _),
                    scale_factor as f64,
                )
            };
            touch_events.push(EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::Touch(Touch {
                    device_id: DEVICE_ID,
                    id: touch_id,
                    location: physical_location,
                    force,
                    phase,
                }),
            }));
        }
        let mtm = MainThreadMarker::new().unwrap();
        app_state::handle_nonuser_events(mtm, touch_events);
    }

    fn handle_insert_text(&self, text: &NSString) {
        let window = self.window().unwrap();
        let window_id = RootWindowId(window.id());
        let mtm = MainThreadMarker::new().unwrap();
        // send individual events for each character
        app_state::handle_nonuser_events(
            mtm,
            text.to_string().chars().flat_map(|c| {
                let text = smol_str::SmolStr::from_iter([c]);
                // Emit both press and release events
                [ElementState::Pressed, ElementState::Released].map(|state| {
                    EventWrapper::StaticEvent(Event::WindowEvent {
                        window_id,
                        event: WindowEvent::KeyboardInput {
                            event: KeyEvent {
                                text: if state == ElementState::Pressed {
                                    Some(text.clone())
                                } else {
                                    None
                                },
                                state,
                                location: KeyLocation::Standard,
                                repeat: false,
                                logical_key: Key::Character(text.clone()),
                                physical_key: PhysicalKey::Unidentified(
                                    NativeKeyCode::Unidentified,
                                ),
                                platform_specific: KeyEventExtra {},
                            },
                            is_synthetic: false,
                            device_id: DEVICE_ID,
                        },
                    })
                })
            }),
        );
    }

    fn handle_delete_backward(&self) {
        let window = self.window().unwrap();
        let window_id = RootWindowId(window.id());
        let mtm = MainThreadMarker::new().unwrap();
        app_state::handle_nonuser_events(
            mtm,
            [ElementState::Pressed, ElementState::Released].map(|state| {
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id,
                    event: WindowEvent::KeyboardInput {
                        device_id: DEVICE_ID,
                        event: KeyEvent {
                            state,
                            logical_key: Key::Named(NamedKey::Backspace),
                            physical_key: PhysicalKey::Code(KeyCode::Backspace),
                            platform_specific: KeyEventExtra {},
                            repeat: false,
                            location: KeyLocation::Standard,
                            text: None,
                        },
                        is_synthetic: false,
                    },
                })
            }),
        );
    }
}

/// cb: the on-screen keyboard's top in the view's points (NaN while it is down)
static KEYBOARD_TOP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x7ff8_0000_0000_0000);

fn set_keyboard_top(top: Option<f64>) {
    KEYBOARD_TOP.store(top.unwrap_or(f64::NAN).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// cb: where the on-screen keyboard's top is (or is going), in the view's points; None while it is down
pub fn keyboard_top() -> Option<f64> {
    let top = f64::from_bits(KEYBOARD_TOP.load(std::sync::atomic::Ordering::Relaxed));
    (!top.is_nan()).then_some(top)
}

/// fy3 (rv4 C3): the safe area's insets (left, top, right, bottom, in points) the view no longer keeps clear of
static SAFE_INSETS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

fn set_safe_insets(insets: [f64; 4]) {
    for (slot, v) in SAFE_INSETS.iter().zip(insets) {
        slot.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}

/// fy3 (rv4 C3): (left, top, right, bottom) in points: where the game's interface keeps clear of the island, the
/// rounded corners and the home indicator while the world is drawn edge to edge
pub fn safe_insets() -> [f64; 4] {
    let mut out = [0.0; 4];
    for (o, slot) in out.iter_mut().zip(&SAFE_INSETS) {
        *o = f64::from_bits(slot.load(std::sync::atomic::Ordering::Relaxed));
    }
    out
}
