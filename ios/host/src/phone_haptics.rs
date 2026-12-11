//! mG (combat feel): the phone's own haptics in touch play: hits taken, criticals, a level up, an MVP, a boss's big
//! cast (the client's `PadHaptic::phone`, scaled by Settings › Gameplay › Haptics). UIImpactFeedbackGenerator, one
//! per style, made on first use on the main thread (the game's loop runs there); a sharp pattern taps Rigid, a soft
//! one Soft, the rest Medium, at the asked intensity. The controller's rumble stays pad.rs's.

/// One tap: `intensity` 0-1, `sharpness` 0-1 (picks the style)
pub fn tap(intensity: f32, sharpness: f32) {
    #[cfg(target_os = "ios")]
    imp::tap(intensity, sharpness);
    #[cfg(not(target_os = "ios"))]
    let _ = (intensity, sharpness);
}

#[cfg(target_os = "ios")]
mod imp {
    use std::cell::Cell;

    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    /// UIImpactFeedbackStyle: Medium 1, Soft 3, Rigid 4
    const STYLES: [isize; 3] = [1, 3, 4];

    thread_local! {
        /// The generators (retained), by STYLES' order; null until first used
        static GENERATORS: [Cell<*mut AnyObject>; 3] = const { [const { Cell::new(std::ptr::null_mut()) }; 3] };
    }

    pub fn tap(intensity: f32, sharpness: f32) {
        let which = if sharpness >= 0.7 { 2 } else if sharpness <= 0.3 { 1 } else { 0 };
        objc2::rc::autoreleasepool(|_| unsafe {
            GENERATORS.with(|g| {
                let mut generator = g[which].get();
                if generator.is_null() {
                    let made: *mut AnyObject = msg_send![class!(UIImpactFeedbackGenerator), alloc];
                    generator = msg_send![made, initWithStyle: STYLES[which]];
                    if generator.is_null() {
                        return;
                    }
                    let _: () = msg_send![generator, prepare];
                    g[which].set(generator);
                    tracing::info!("phone haptics: generator made (style {})", STYLES[which]);
                }
                let _: () = msg_send![generator, impactOccurredWithIntensity: f64::from(intensity.clamp(0.0, 1.0))];
                let _: () = msg_send![generator, prepare];
            });
        });
    }
}
