//! nostalre-client: UIScene lifecycle. iOS 27 stops an app built with its SDK that does not adopt scenes
//! (`_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption` traps at launch). An app whose Info.plist
//! declares `UIApplicationSceneManifest` gets winit's launch (`did_finish_launching`) when its first scene connects,
//! instead of at `application:didFinishLaunchingWithOptions:` when no scene exists yet, and its windows are made in
//! that scene. Without the manifest, winit behaves as before. Still without a scene or app delegate of winit's own:
//! the scene comes from `UISceneWillConnectNotification`.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send_id};
use objc2_foundation::NSString;

thread_local! {
    // main thread only (UIKit)
    static WINDOW_SCENE: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Whether the app's Info.plist declares a scene manifest (the scene-based lifecycle).
pub(crate) fn uses_scenes() -> bool {
    unsafe {
        let bundle: Option<Retained<AnyObject>> = msg_send_id![class!(NSBundle), mainBundle];
        let Some(bundle) = bundle else { return false };
        let key = NSString::from_str("UIApplicationSceneManifest");
        let manifest: Option<Retained<AnyObject>> =
            msg_send_id![&bundle, objectForInfoDictionaryKey: &*key];
        manifest.is_some()
    }
}

/// The notification UIKit posts as a scene connects (its object: the `UIScene`).
pub(crate) fn will_connect_notification() -> Retained<NSString> {
    NSString::from_str("UISceneWillConnectNotification")
}

#[link(name = "UIKit", kind = "framework")]
extern "C" {
    static UIWindowSceneSessionRoleApplication: &'static NSString;
}

/// Keeps the first connected `UIWindowScene` of the app's own role; true when it is the first. nostalre d22: an
/// external display's scene (role `UIWindowSceneSessionRoleExternalDisplayNonInteractive`, the app's TV mode with
/// `UIApplicationSupportsMultipleScenes`) is never the app's: its window and launch stay in the main scene.
pub(crate) fn scene_connected(scene: Retained<AnyObject>) -> bool {
    let is_window_scene: bool =
        unsafe { objc2::msg_send![&scene, isKindOfClass: class!(UIWindowScene)] };
    if !is_window_scene {
        return false;
    }
    let main_role: bool = unsafe {
        let session: Option<Retained<AnyObject>> = msg_send_id![&scene, session];
        let Some(session) = session else { return false };
        let role: Option<Retained<NSString>> = msg_send_id![&session, role];
        role.is_some_and(|r| r.isEqualToString(UIWindowSceneSessionRoleApplication))
    };
    if !main_role {
        return false;
    }
    WINDOW_SCENE.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_some() {
            false
        } else {
            *cell = Some(scene);
            true
        }
    })
}

/// The window scene new windows go into, once one connected.
pub(crate) fn window_scene() -> Option<Retained<AnyObject>> {
    WINDOW_SCENE.with(|cell| cell.borrow().clone())
}
