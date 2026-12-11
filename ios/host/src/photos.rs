//! d29 (photo mode): a photo into the Photos library (UIImageWriteToSavedPhotosAlbum; the app asks once for adding
//! to Photos: Info.plist NSPhotoLibraryAddUsageDescription). Called on the client's photo thread; the save itself
//! runs on the main thread and its answer comes back to that thread.

#[cfg(target_os = "ios")]
mod uikit {
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use objc2::declare::ClassBuilder;
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};

    unsafe extern "C" {
        static _dispatch_main_q: c_void;
        fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
        fn UIImageWriteToSavedPhotosAlbum(image: *mut AnyObject, target: *mut AnyObject, selector: Sel, context: *mut c_void);
    }

    /// The save waiting for its answer
    static ANSWER: Mutex<Option<Sender<Result<String, String>>>> = Mutex::new(None);

    fn register() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let mut c = ClassBuilder::new("NRPhotoSaved", class!(NSObject)).expect("NRPhotoSaved");
            extern "C" fn saved(_this: &AnyObject, _: Sel, _image: *mut AnyObject, error: *mut AnyObject, _ctx: *mut c_void) {
                let result = if error.is_null() {
                    Ok("Photos".to_string())
                } else {
                    unsafe {
                        let d: *mut AnyObject = msg_send![error, localizedDescription];
                        let s: *const std::ffi::c_char = msg_send![d, UTF8String];
                        Err(std::ffi::CStr::from_ptr(s).to_string_lossy().into_owned())
                    }
                };
                if let Some(tx) = ANSWER.lock().ok().and_then(|mut a| a.take()) {
                    let _ = tx.send(result);
                }
            }
            c.add_method(sel!(image:didFinishSavingWithError:contextInfo:), saved as extern "C" fn(_, _, _, _, _));
            c.register();
        });
    }

    extern "C" fn write(ctx: *mut c_void) {
        register();
        let png = unsafe { Box::from_raw(ctx as *mut Vec<u8>) };
        unsafe {
            let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: png.as_ptr() as *const c_void, length: png.len()];
            let image: *mut AnyObject = msg_send![class!(UIImage), imageWithData: data];
            if image.is_null() {
                if let Some(tx) = ANSWER.lock().ok().and_then(|mut a| a.take()) {
                    let _ = tx.send(Err("the image could not be made".into()));
                }
                return;
            }
            let target: *mut AnyObject = msg_send![class!(NRPhotoSaved), new];
            let _: *mut AnyObject = msg_send![target, retain];
            UIImageWriteToSavedPhotosAlbum(image, target, sel!(image:didFinishSavingWithError:contextInfo:), std::ptr::null_mut());
        }
    }

    /// The photo's PNG into Photos; waits (20 s at most) for the library's answer
    pub fn save(png: Vec<u8>) -> Result<String, String> {
        let (tx, rx) = channel();
        if let Ok(mut a) = ANSWER.lock() {
            *a = Some(tx);
        }
        let ctx = Box::into_raw(Box::new(png)) as *mut c_void;
        unsafe { dispatch_async_f(&_dispatch_main_q, ctx, write) };
        rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| Err("Photos did not answer (permission?)".into()))
    }
}

#[cfg(target_os = "ios")]
pub use uikit::save;

#[cfg(not(target_os = "ios"))]
pub fn save(_png: Vec<u8>) -> Result<String, String> {
    Err("no Photos library here".into())
}
