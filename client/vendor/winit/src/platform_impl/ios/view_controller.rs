use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{declare_class, msg_send_id, mutability, ClassType, DeclaredClass};
use objc2_foundation::{MainThreadMarker, NSObject};
use objc2_ui_kit::{
    UIDevice, UIInterfaceOrientationMask, UIRectEdge, UIResponder, UIStatusBarStyle,
    UIUserInterfaceIdiom, UIView, UIViewController,
};

use super::app_state::{self};
use crate::platform::ios::{ScreenEdge, StatusBarStyle, ValidOrientations};
use crate::window::WindowAttributes;

pub struct ViewControllerState {
    prefers_status_bar_hidden: Cell<bool>,
    preferred_status_bar_style: Cell<UIStatusBarStyle>,
    prefers_home_indicator_auto_hidden: Cell<bool>,
    supported_orientations: Cell<UIInterfaceOrientationMask>,
    preferred_screen_edges_deferring_system_gestures: Cell<UIRectEdge>,
}

declare_class!(
    pub(crate) struct WinitViewController;

    unsafe impl ClassType for WinitViewController {
        #[inherits(UIResponder, NSObject)]
        type Super = UIViewController;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "WinitUIViewController";
    }

    impl DeclaredClass for WinitViewController {
        type Ivars = ViewControllerState;
    }

    unsafe impl WinitViewController {
        #[method(shouldAutorotate)]
        fn should_autorotate(&self) -> bool {
            true
        }

        #[method(prefersStatusBarHidden)]
        fn prefers_status_bar_hidden(&self) -> bool {
            self.ivars().prefers_status_bar_hidden.get()
        }

        #[method(preferredStatusBarStyle)]
        fn preferred_status_bar_style(&self) -> UIStatusBarStyle {
            self.ivars().preferred_status_bar_style.get()
        }

        #[method(prefersHomeIndicatorAutoHidden)]
        fn prefers_home_indicator_auto_hidden(&self) -> bool {
            self.ivars().prefers_home_indicator_auto_hidden.get()
        }

        #[method(supportedInterfaceOrientations)]
        fn supported_orientations(&self) -> UIInterfaceOrientationMask {
            self.ivars().supported_orientations.get()
        }

        // nostalre-client (pI): after the interface turned, the game's view is laid out again for the new
        // orientation when its frame is still the old one's (its layoutSubviews reads the scene's orientation)
        #[method(viewDidLayoutSubviews)]
        fn view_did_layout_subviews(&self) {
            unsafe {
                let _: () = objc2::msg_send![super(self), viewDidLayoutSubviews];
                let view: *mut objc2::runtime::AnyObject = objc2::msg_send![self, view];
                if view.is_null() {
                    return;
                }
                let window: *mut objc2::runtime::AnyObject = objc2::msg_send![view, window];
                if window.is_null() {
                    return;
                }
                let scene: *mut objc2::runtime::AnyObject = objc2::msg_send![window, windowScene];
                if scene.is_null() {
                    return;
                }
                let orientation: isize = objc2::msg_send![scene, interfaceOrientation];
                let frame: objc2_foundation::CGRect = objc2::msg_send![view, frame];
                let wide = frame.size.width >= frame.size.height;
                let want_wide = matches!(orientation, 3 | 4);
                if matches!(orientation, 1..=4) && wide != want_wide {
                    let _: () = objc2::msg_send![view, setNeedsLayout];
                }
            }
        }
    }
);

impl WinitViewController {
    pub(crate) fn set_prefers_status_bar_hidden(&self, val: bool) {
        self.ivars().prefers_status_bar_hidden.set(val);
        self.setNeedsStatusBarAppearanceUpdate();
    }

    pub(crate) fn set_preferred_status_bar_style(&self, val: StatusBarStyle) {
        let val = match val {
            StatusBarStyle::Default => UIStatusBarStyle::Default,
            StatusBarStyle::LightContent => UIStatusBarStyle::LightContent,
            StatusBarStyle::DarkContent => UIStatusBarStyle::DarkContent,
        };
        self.ivars().preferred_status_bar_style.set(val);
        self.setNeedsStatusBarAppearanceUpdate();
    }

    pub(crate) fn set_prefers_home_indicator_auto_hidden(&self, val: bool) {
        self.ivars().prefers_home_indicator_auto_hidden.set(val);
        let os_capabilities = app_state::os_capabilities();
        if os_capabilities.home_indicator_hidden {
            self.setNeedsUpdateOfHomeIndicatorAutoHidden();
        } else {
            os_capabilities.home_indicator_hidden_err_msg("ignoring")
        }
    }

    pub(crate) fn set_preferred_screen_edges_deferring_system_gestures(&self, val: ScreenEdge) {
        let val = {
            assert_eq!(val.bits() & !ScreenEdge::ALL.bits(), 0, "invalid `ScreenEdge`");
            UIRectEdge(val.bits().into())
        };
        self.ivars().preferred_screen_edges_deferring_system_gestures.set(val);
        let os_capabilities = app_state::os_capabilities();
        if os_capabilities.defer_system_gestures {
            self.setNeedsUpdateOfScreenEdgesDeferringSystemGestures();
        } else {
            os_capabilities.defer_system_gestures_err_msg("ignoring")
        }
    }

    pub(crate) fn set_supported_interface_orientations(
        &self,
        mtm: MainThreadMarker,
        valid_orientations: ValidOrientations,
    ) {
        let mask = match (valid_orientations, UIDevice::currentDevice(mtm).userInterfaceIdiom()) {
            (ValidOrientations::LandscapeAndPortrait, UIUserInterfaceIdiom::Phone) => {
                UIInterfaceOrientationMask::AllButUpsideDown
            },
            (ValidOrientations::LandscapeAndPortrait, _) => UIInterfaceOrientationMask::All,
            (ValidOrientations::Landscape, _) => UIInterfaceOrientationMask::Landscape,
            (ValidOrientations::Portrait, UIUserInterfaceIdiom::Phone) => {
                UIInterfaceOrientationMask::Portrait
            },
            (ValidOrientations::Portrait, _) => {
                UIInterfaceOrientationMask::Portrait
                    | UIInterfaceOrientationMask::PortraitUpsideDown
            },
        };
        self.ivars().supported_orientations.set(mask);
        #[allow(deprecated)]
        UIViewController::attemptRotationToDeviceOrientation(mtm);
        // nostalre-client (pI): iOS 16 and later ignore attemptRotationToDeviceOrientation: the view controller says
        // its orientations changed
        unsafe {
            let responds: bool = objc2::msg_send![self, respondsToSelector: objc2::sel!(setNeedsUpdateOfSupportedInterfaceOrientations)];
            if responds {
                let _: () = objc2::msg_send![self, setNeedsUpdateOfSupportedInterfaceOrientations];
            }
        }
    }

    /// nostalre-client (pI): asks the window's scene to turn the interface upright (`portrait`) or to landscape
    /// (iOS 16+: `-[UIWindowScene requestGeometryUpdateWithPreferences:errorHandler:]`), as turning the phone would
    pub(crate) fn request_orientation(&self, portrait: bool) {
        use objc2::runtime::{AnyClass, AnyObject};
        let mask = if portrait { UIInterfaceOrientationMask::Portrait } else { UIInterfaceOrientationMask::Landscape };
        unsafe {
            // the device's orientation as UIKit reads it (the simulator's rotation; `NOSTALRE_DEVICE_TURN`, tests only)
            if std::env::var_os("NOSTALRE_DEVICE_TURN").is_some() {
                let device: *mut AnyObject = objc2::msg_send![objc2::class!(UIDevice), currentDevice];
                let value: *mut AnyObject = objc2::msg_send![objc2::class!(NSNumber), numberWithInteger: if portrait { 1isize } else { 3isize }];
                let key = objc2_foundation::NSString::from_str("orientation");
                let _: () = objc2::msg_send![device, setValue: value, forKey: &*key];
                #[allow(deprecated)]
                UIViewController::attemptRotationToDeviceOrientation(MainThreadMarker::new().unwrap());
                return;
            }
            let Some(class) = AnyClass::get("UIWindowSceneGeometryPreferencesIOS") else { return };
            let view: *mut AnyObject = objc2::msg_send![self, view];
            if view.is_null() {
                return;
            }
            let window: *mut AnyObject = objc2::msg_send![view, window];
            if window.is_null() {
                return;
            }
            let scene: *mut AnyObject = objc2::msg_send![window, windowScene];
            if scene.is_null() {
                return;
            }
            let prefs: *mut AnyObject = objc2::msg_send![class, alloc];
            let prefs: *mut AnyObject = objc2::msg_send![prefs, initWithInterfaceOrientations: mask.0];
            if prefs.is_null() {
                return;
            }
            let no_handler: *mut AnyObject = std::ptr::null_mut();
            let _: () = objc2::msg_send![scene, requestGeometryUpdateWithPreferences: prefs, errorHandler: no_handler];
            let _: () = objc2::msg_send![prefs, release];
        }
    }

    pub(crate) fn new(
        mtm: MainThreadMarker,
        window_attributes: &WindowAttributes,
        view: &UIView,
    ) -> Retained<Self> {
        // These are set properly below, we just to set them to something in the meantime.
        let this = mtm.alloc().set_ivars(ViewControllerState {
            prefers_status_bar_hidden: Cell::new(false),
            preferred_status_bar_style: Cell::new(UIStatusBarStyle::Default),
            prefers_home_indicator_auto_hidden: Cell::new(false),
            supported_orientations: Cell::new(UIInterfaceOrientationMask::All),
            preferred_screen_edges_deferring_system_gestures: Cell::new(UIRectEdge::empty()),
        });
        let this: Retained<Self> = unsafe { msg_send_id![super(this), init] };

        this.set_prefers_status_bar_hidden(
            window_attributes.platform_specific.prefers_status_bar_hidden,
        );

        this.set_preferred_status_bar_style(
            window_attributes.platform_specific.preferred_status_bar_style,
        );

        this.set_supported_interface_orientations(
            mtm,
            window_attributes.platform_specific.valid_orientations,
        );

        this.set_prefers_home_indicator_auto_hidden(
            window_attributes.platform_specific.prefers_home_indicator_hidden,
        );

        this.set_preferred_screen_edges_deferring_system_gestures(
            window_attributes.platform_specific.preferred_screen_edges_deferring_system_gestures,
        );

        this.setView(Some(view));

        this
    }
}
