//! The UI scale on an Android phone, as ios/host's screen.rs picks one for an iPhone (the largest of the phone steps
//! whose screen still holds the touch HUD's MIN_UNITS) and mac/host's follows the window: the surface's size is known
//! only once winit has it, so the client's auto hook (platform::set_auto_ui_scale) sets it on the first frame and
//! after a rotation or a fold, until the player picks one in Settings.

/// The least screen, in game units, the touch HUD lays out on without overlapping itself (ios/host screen.rs)
const MIN_UNITS: (f64, f64) = (1100.0, 580.0);
/// The phone steps (graphic_options.rs UI_SCALE_OPTIONS on iOS and Android)
const STEPS: [f64; 6] = [100.0, 150.0, 200.0, 225.0, 250.0, 300.0];

/// Screen pixels per iPhone point for touch sizing (44 points the smallest target): a dp is 1/160", an iPhone point
/// about 1/163"; density is the screen's dpi bucket (AConfiguration)
pub fn pixels_per_point(density: u32) -> f32 {
    (density.max(120) as f32 / 160.0).max(1.0)
}

/// The scale for a surface of `w` x `h` pixels (either orientation)
pub fn default_scale(w: f64, h: f64) -> f64 {
    let (w, h) = (w.max(h), w.min(h));
    let fits = 100.0 * (w / MIN_UNITS.0).min(h / MIN_UNITS.1);
    STEPS.into_iter().filter(|step| *step <= fits).last().unwrap_or(STEPS[0])
}

static AUTO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static STATE_FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// At launch: the scale the host wrote (Some) or the player's own (None)
pub fn set_auto(scale: Option<f64>, state_file: std::path::PathBuf) {
    AUTO.store(scale.map_or(0, |s| (s as f32).to_bits()), std::sync::atomic::Ordering::Relaxed);
    let _ = STATE_FILE.set(state_file);
}

/// The client's hook: the surface is now width x height pixels, `current` the scale in use
pub fn auto_ui_scale(width: u32, height: u32, current: f32) -> Option<f32> {
    use std::sync::atomic::Ordering;
    let auto = f32::from_bits(AUTO.load(Ordering::Relaxed));
    if auto == 0.0 || width == 0 || height == 0 {
        return None;
    }
    if auto != current {
        tracing::info!("UI scale: the player's {current}% from now on (was automatic {auto}%)");
        AUTO.store(0, Ordering::Relaxed);
        return None;
    }
    let scale = default_scale(width as f64, height as f64) as f32;
    if scale == current {
        return None;
    }
    tracing::info!("UI scale: {scale}% for the {width}x{height} surface (automatic)");
    AUTO.store(scale.to_bits(), Ordering::Relaxed);
    if let Some(path) = STATE_FILE.get() {
        let mut state: serde_json::Value = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        state["dpi_scale"] = serde_json::json!(scale as f64);
        if let Ok(text) = serde_json::to_string_pretty(&state) {
            let _ = std::fs::write(path, text);
        }
    }
    Some(scale)
}

#[cfg(test)]
mod tests {
    #[test]
    fn phones() {
        // 2400x1080 (a 1080p phone): 150%; 3120x1440: 225%; 1600x720: 100%; the emulator's 2400x1080 too
        assert_eq!(super::default_scale(2400.0, 1080.0), 150.0);
        assert_eq!(super::default_scale(1440.0, 3120.0), 225.0);
        assert_eq!(super::default_scale(1600.0, 720.0), 100.0);
        assert_eq!(super::pixels_per_point(420), 2.625);
    }
}
