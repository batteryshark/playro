//! d28: iOS's file picker for Import save (save_data.rs): a UIDocumentPickerViewController opening a copy of any file
//! (the Files app, iCloud Drive, AirDrop's downloads), presented over the game on the main thread; the picked copy
//! goes to `save_data::picked`, a cancel to `save_data::failed`.

#[cfg(target_os = "ios")]
mod uikit {
    use std::ffi::{CStr, CString, c_void};
    use std::path::PathBuf;

    use objc2::declare::ClassBuilder;
    use objc2::runtime::{AnyObject, AnyProtocol, Sel};
    use objc2::{class, msg_send, sel};

    unsafe extern "C" {
        static _dispatch_main_q: c_void;
        fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    }

    fn ns_string(text: &str) -> *mut AnyObject {
        let text = CString::new(text).expect("no NUL");
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    fn register() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let mut d = ClassBuilder::new("NRSavePickerDelegate", class!(NSObject)).expect("NRSavePickerDelegate");
            if let Some(p) = AnyProtocol::get("UIDocumentPickerDelegate") {
                d.add_protocol(p);
            }
            extern "C" fn picked(_this: &AnyObject, _: Sel, _picker: *mut AnyObject, urls: *mut AnyObject) {
                unsafe {
                    let count: usize = msg_send![urls, count];
                    if count == 0 {
                        crate::save_data::failed("Import cancelled.");
                        return;
                    }
                    let url: *mut AnyObject = msg_send![urls, objectAtIndex: 0usize];
                    let path: *mut AnyObject = msg_send![url, path];
                    let utf8: *const std::ffi::c_char = msg_send![path, UTF8String];
                    let path = PathBuf::from(CStr::from_ptr(utf8).to_string_lossy().into_owned());
                    // the checks and the copy off the main thread
                    std::thread::spawn(move || crate::save_data::picked(&path));
                }
            }
            extern "C" fn cancelled(_this: &AnyObject, _: Sel, _picker: *mut AnyObject) {
                crate::save_data::failed("Import cancelled.");
            }
            d.add_method(sel!(documentPicker:didPickDocumentsAtURLs:), picked as extern "C" fn(_, _, _, _));
            d.add_method(sel!(documentPickerWasCancelled:), cancelled as extern "C" fn(_, _, _));
            d.register();
        });
    }

    /// The topmost view controller of the app's first window
    unsafe fn top_controller() -> *mut AnyObject {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let windows: *mut AnyObject = msg_send![app, windows];
            let count: usize = msg_send![windows, count];
            for i in 0..count {
                let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
                let mut vc: *mut AnyObject = msg_send![w, rootViewController];
                if vc.is_null() {
                    continue;
                }
                loop {
                    let next: *mut AnyObject = msg_send![vc, presentedViewController];
                    if next.is_null() {
                        break;
                    }
                    vc = next;
                }
                return vc;
            }
            std::ptr::null_mut()
        }
    }

    extern "C" fn present(_: *mut c_void) {
        register();
        unsafe {
            let vc = top_controller();
            if vc.is_null() {
                crate::save_data::failed("Import: no window to show the file picker in.");
                return;
            }
            let item: *mut AnyObject = msg_send![class!(UTType), typeWithIdentifier: ns_string("public.item")];
            let types: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: item];
            let picker: *mut AnyObject = msg_send![class!(UIDocumentPickerViewController), alloc];
            let picker: *mut AnyObject = msg_send![picker, initForOpeningContentTypes: types, asCopy: true];
            let delegate: *mut AnyObject = msg_send![class!(NRSavePickerDelegate), new];
            // the picker holds its delegate weakly: kept for the app's life
            let _: *mut AnyObject = msg_send![delegate, retain];
            let _: () = msg_send![picker, setDelegate: delegate];
            let _: () = msg_send![picker, setAllowsMultipleSelection: false];
            let none: *mut AnyObject = std::ptr::null_mut();
            let _: () = msg_send![vc, presentViewController: picker, animated: true, completion: none];
            tracing::info!("save data: the file picker is up");
        }
    }

    extern "C" fn present_export(ctx: *mut c_void) {
        let path = unsafe { Box::from_raw(ctx as *mut PathBuf) };
        unsafe {
            let vc = top_controller();
            if vc.is_null() {
                return;
            }
            let p = ns_string(&path.display().to_string());
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: p];
            let urls: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: url];
            let picker: *mut AnyObject = msg_send![class!(UIDocumentPickerViewController), alloc];
            let picker: *mut AnyObject = msg_send![picker, initForExportingURLs: urls, asCopy: true];
            let none: *mut AnyObject = std::ptr::null_mut();
            let _: () = msg_send![vc, presentViewController: picker, animated: true, completion: none];
            tracing::info!("save data: the export picker is up for {}", path.display());
        }
    }

    /// d29: from any thread: the exported copy offered onward (Save to Files: iCloud Drive, On My iPhone...)
    pub fn export(path: &std::path::Path) {
        let ctx = Box::into_raw(Box::new(path.to_path_buf())) as *mut c_void;
        unsafe { dispatch_async_f(&_dispatch_main_q, ctx, present_export) };
    }

    /// From any thread: the picker on the main thread
    pub fn pick() {
        unsafe { dispatch_async_f(&_dispatch_main_q, std::ptr::null_mut(), present) };
    }
}

#[cfg(target_os = "ios")]
pub use uikit::{export, pick};

#[cfg(not(target_os = "ios"))]
pub fn export(_path: &std::path::Path) {}

#[cfg(not(target_os = "ios"))]
pub fn pick() {
    crate::save_data::failed("Import: no file picker on this system.");
}
