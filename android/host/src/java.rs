//! PlayROActivity's Java side (android/app), called through JNI from the game's thread: the phone's haptics
//! (`vibrate`) and the display cutout's safe insets (`safeInsets`, logged).

use jni::JavaVM;
use jni::objects::{JObject, JValue};

fn with_activity<R>(f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread_permanently().ok()?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let out = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    out.ok()
}

/// The client's phone haptics (intensity 0-1, sharpness 0-1): a sharp one a short tick, a soft one a longer buzz
pub fn tap(intensity: f32, sharpness: f32) {
    let ms: i64 = if sharpness >= 0.7 { 0 } else if sharpness <= 0.3 { 40 } else { 20 };
    let amplitude = (intensity.clamp(0.0, 1.0) * 255.0).round().max(1.0) as i32;
    with_activity(|env, activity| {
        env.call_method(activity, "vibrate", "(JI)V", &[JValue::Long(ms), JValue::Int(amplitude)])?;
        Ok(())
    });
}

/// The cutout's safe insets (left, top, right, bottom pixels), into client.log: the theme letterboxes the cutout
/// (windowLayoutInDisplayCutoutMode never, honoured while target-sdk is 34), so the game never draws under it
pub fn log_safe_insets() {
    let insets = with_activity(|env, activity| {
        let arr = env.call_method(activity, "safeInsets", "()[I", &[])?.l()?;
        let arr = jni::objects::JIntArray::from(arr);
        let mut v = [0i32; 4];
        env.get_int_array_region(&arr, 0, &mut v)?;
        Ok(v)
    });
    match insets {
        Some(v) => tracing::info!("display cutout safe insets (l, t, r, b px): {v:?}"),
        None => tracing::warn!("display cutout: PlayROActivity.safeInsets failed"),
    }
}

/// Android's 12/24-hour setting (DateFormat.is24HourFormat): the HUD clock's style (ios/host device.rs)
pub fn clock_24h() -> Option<bool> {
    with_activity(|env, activity| {
        let class = env.find_class("android/text/format/DateFormat")?;
        env.call_static_method(class, "is24HourFormat", "(Landroid/content/Context;)Z", &[JValue::Object(activity)])?.z()
    })
}

/// The client's keyboard hook (platform::set_keyboard_hook): PlayROActivity.keyboard
pub fn keyboard(shown: bool) {
    tracing::info!("keyboard: {}", if shown { "shown" } else { "put away" });
    with_activity(|env, activity| {
        env.call_method(activity, "keyboard", "(Z)V", &[JValue::Bool(u8::from(shown))])?;
        Ok(())
    });
}

/// "All files access" granted (Environment.isExternalStorageManager)
pub fn all_files() -> bool {
    with_activity(|env, activity| env.call_method(activity, "allFiles", "()Z", &[])?.z()).unwrap_or(false)
}

/// The game files are missing: PlayROActivity.askGameFiles (with "Allow access" when All files access is not granted)
pub fn ask_game_files(title: &str, text: &str, offer_access: bool) {
    with_activity(|env, activity| {
        let t = env.new_string(title)?;
        let m = env.new_string(text)?;
        env.call_method(
            activity,
            "askGameFiles",
            "(Ljava/lang/String;Ljava/lang/String;Z)V",
            &[JValue::Object(&t), JValue::Object(&m), JValue::Bool(u8::from(offer_access))],
        )?;
        Ok(())
    });
}

/// The battery for the menu's header (ios/host device.rs): BatteryManager, asked at most every 30 s
pub fn battery() -> Option<nostalre_client::device_status::Battery> {
    use nostalre_client::device_status::{Battery, Charge};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<(Instant, Option<Battery>)>> = Mutex::new(None);
    let mut last = LAST.lock().ok()?;
    if let Some((at, value)) = *last
        && at.elapsed() < Duration::from_secs(30)
    {
        return value;
    }
    let value = with_activity(|env, activity| {
        let arr = env.call_method(activity, "battery", "()[I", &[])?.l()?;
        let arr = jni::objects::JIntArray::from(arr);
        let mut v = [0i32; 2];
        env.get_int_array_region(&arr, 0, &mut v)?;
        Ok(v)
    })
    .and_then(|[percent, status]| {
        (0..=100).contains(&percent).then(|| Battery {
            percent: percent as u8,
            charge: match status {
                2 => Charge::Charging,
                5 => Charge::Full,
                _ => Charge::Draining,
            },
        })
    });
    *last = Some((Instant::now(), value));
    value
}

/// The client's keyboard preview hook (platform::set_keyboard_preview_hook): PlayROActivity.preview, the bar above the
/// keyboard with the text being typed
pub fn preview(text: &str) {
    with_activity(|env, activity| {
        let t = env.new_string(text)?;
        env.call_method(activity, "preview", "(Ljava/lang/String;)V", &[JValue::Object(&t)])?;
        Ok(())
    });
}
