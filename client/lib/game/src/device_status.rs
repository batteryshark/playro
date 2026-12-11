//! pF2: the device's clock and battery for the menu's header (local time "hh:mm" in the device's 12/24-hour style, the
//! battery's percent and whether it charges). The host gives both (`set_device_hooks`: iOS UIDevice and
//! NSDateFormatter, the Mac pmset and NSDateFormatter, the Deck /sys/class/power_supply); the UI reads them through
//! `clock()` and `battery()`, asked of the host at most every few seconds. No hooks (desktop builds): nothing shown.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The battery as the host reads it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// 0 to 100
    pub percent: u8,
    pub charge: Charge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    /// On battery
    Draining,
    Charging,
    /// Plugged in and full
    Full,
}

#[derive(Clone, Copy)]
struct Hooks {
    clock: fn() -> Option<String>,
    battery: fn() -> Option<Battery>,
}

struct Cache {
    hooks: Option<Hooks>,
    clock: (Option<Instant>, Option<String>),
    battery: (Option<Instant>, Option<Battery>),
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { hooks: None, clock: (None, None), battery: (None, None) });

/// The clock is asked again after this long, the battery after `BATTERY_EVERY`
const CLOCK_EVERY: Duration = Duration::from_secs(2);
const BATTERY_EVERY: Duration = Duration::from_secs(20);

/// The host's clock (local "hh:mm" or "h:mm AM", None: none) and battery (None: no battery, or unknown, as the
/// simulator's); once, before `run`
pub fn set_device_hooks(clock: fn() -> Option<String>, battery: fn() -> Option<Battery>) {
    if let Ok(mut c) = CACHE.lock() {
        c.hooks = Some(Hooks { clock, battery });
    }
}

/// The local time in the device's style, None without a host clock
pub fn clock() -> Option<String> {
    let mut c = CACHE.lock().ok()?;
    let hooks = c.hooks?;
    if c.clock.0.is_none_or(|t| t.elapsed() >= CLOCK_EVERY) {
        c.clock = (Some(Instant::now()), (hooks.clock)());
    }
    c.clock.1.clone()
}

/// The battery, None when there is none (a desktop Mac) or it is unknown (the simulator)
pub fn battery() -> Option<Battery> {
    let mut c = CACHE.lock().ok()?;
    let hooks = c.hooks?;
    if c.battery.0.is_none_or(|t| t.elapsed() >= BATTERY_EVERY) {
        let b = (hooks.battery)();
        if c.battery.0.is_none() || b != c.battery.1 {
            tracing::info!("device status: battery {b:?}");
        }
        c.battery = (Some(Instant::now()), b);
    }
    c.battery.1
}

/// "85%", "85% charging", "100% full"
pub fn battery_text(b: Battery) -> String {
    match b.charge {
        Charge::Draining => format!("{}%", b.percent),
        Charge::Charging => format!("{}% charging", b.percent),
        Charge::Full => format!("{}% plugged in", b.percent),
    }
}

/// A 24-hour local time in 12-hour style: "9:05 AM", "12:30 PM", "12:00 AM"
pub fn twelve_hour(hour: u8, minute: u8) -> String {
    let h = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{h}:{minute:02} {}", if hour < 12 { "AM" } else { "PM" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_hour_style() {
        assert_eq!(twelve_hour(0, 0), "12:00 AM");
        assert_eq!(twelve_hour(9, 5), "9:05 AM");
        assert_eq!(twelve_hour(12, 30), "12:30 PM");
        assert_eq!(twelve_hour(23, 59), "11:59 PM");
    }

    #[test]
    fn battery_words() {
        assert_eq!(battery_text(Battery { percent: 85, charge: Charge::Draining }), "85%");
        assert_eq!(battery_text(Battery { percent: 40, charge: Charge::Charging }), "40% charging");
    }
}
