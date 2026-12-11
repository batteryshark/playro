//! hf: the frame rate the game asks of the screen. On a ProMotion iPhone the panel's refresh follows what the app
//! asks for: a CADisplayLink's `preferredFrameRateRange` is how an app says it. The game paces its own frames (the
//! client's cadence, frames presented through wgpu's CAMetalLayer); this display link draws nothing and its tick
//! does nothing: it only tells iOS the rate the game is drawing at (120 on Auto, 60 when Auto has halved or Frame
//! rate is 60, 30), so the panel holds that rate instead of guessing from the presents.

#[cfg(target_os = "ios")]
mod uikit {
    use objc2::declare::ClassBuilder;
    use objc2::encode::{Encode, Encoding};
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use std::cell::Cell;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CAFrameRateRange {
        minimum: f32,
        maximum: f32,
        preferred: f32,
    }
    unsafe impl Encode for CAFrameRateRange {
        const ENCODING: Encoding = Encoding::Struct("CAFrameRateRange", &[f32::ENCODING, f32::ENCODING, f32::ENCODING]);
    }

    thread_local! {
        static LINK: Cell<usize> = const { Cell::new(0) };
    }

    fn register_target() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let mut target = ClassBuilder::new("NRFrameRateTarget", class!(NSObject)).expect("NRFrameRateTarget");
            extern "C" fn tick(_this: &AnyObject, _: Sel, _link: *mut AnyObject) {}
            unsafe { target.add_method(sel!(tick:), tick as extern "C" fn(_, _, _)) };
            target.register();
        });
    }

    /// The display link (made on first use, on the main run loop's common modes) asked for `hz`
    pub fn request(hz: u32) {
        unsafe {
            let mut link = LINK.with(Cell::get) as *mut AnyObject;
            if link.is_null() {
                register_target();
                let target: *mut AnyObject = msg_send![class!(NRFrameRateTarget), new];
                link = msg_send![class!(CADisplayLink), displayLinkWithTarget: target, selector: sel!(tick:)];
                if link.is_null() {
                    tracing::warn!("frame rate: no display link");
                    return;
                }
                let link_retained: *mut AnyObject = msg_send![link, retain];
                let run_loop: *mut AnyObject = msg_send![class!(NSRunLoop), mainRunLoop];
                let mode = std::ffi::CString::new("kCFRunLoopCommonModes").expect("no NUL");
                let mode: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: mode.as_ptr()];
                let _: () = msg_send![link_retained, addToRunLoop: run_loop, forMode: mode];
                LINK.with(|l| l.set(link_retained as usize));
                link = link_retained;
            }
            let hz = hz.clamp(10, 120) as f32;
            // the range: exactly this rate (a ProMotion panel may otherwise settle anywhere from 60 to 120)
            let range = CAFrameRateRange { minimum: hz, maximum: hz, preferred: hz };
            let responds: bool = msg_send![link, respondsToSelector: sel!(setPreferredFrameRateRange:)];
            if responds {
                let _: () = msg_send![link, setPreferredFrameRateRange: range];
            } else {
                let _: () = msg_send![link, setPreferredFramesPerSecond: hz as isize];
            }
            tracing::info!("frame rate: the display link asks the screen for {hz} fps");
        }
    }
}

/// hf: the client's hook (`nostalre_client::set_frame_rate_hook`): the screen asked for `hz`
pub fn request(hz: u32) {
    #[cfg(target_os = "ios")]
    uikit::request(hz);
    #[cfg(not(target_os = "ios"))]
    let _ = hz;
}
