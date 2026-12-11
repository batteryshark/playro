//! pF2: the device's clock and battery for the menu's header (`nostalre_client::device_status`). Shared by path with
//! mac/host and deck/host.
//! - Clock: the local time in the device's 12/24-hour style. iOS and the Mac: NSDateFormatter's "jmm" template for
//!   the current locale (it follows Settings' 24-Hour Time); the Deck: 24-hour unless the C locale's time format
//!   is 12-hour (`nl_langinfo(T_FMT)` has %p / %r / %I).
//! - Battery: iOS UIDevice (monitoring turned on; the simulator says unknown, -1: nothing shown); the Mac `pmset -g
//!   batt` every 30 s on a thread (no "InternalBattery" line: a desktop, nothing shown); the Deck
//!   /sys/class/power_supply/BAT1 (or BAT0) capacity and status; Android (android/host) BatteryManager, read every
//!   30 s by the host (java.rs); Windows (windows/host) GetSystemPowerStatus (power.rs; none on a desktop).

use nostalre_client::device_status::{Battery, Charge};

/// The hooks, once before `run`
pub fn init() {
    #[cfg(target_os = "macos")]
    mac::start();
    nostalre_client::device_status::set_device_hooks(clock, battery);
}

fn clock() -> Option<String> {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        objc2::rc::autoreleasepool(|_| unsafe { apple::clock() })
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    {
        linux::clock()
    }
}

fn battery() -> Option<Battery> {
    #[cfg(target_os = "ios")]
    {
        unsafe { apple::battery() }
    }
    #[cfg(target_os = "macos")]
    {
        mac::battery()
    }
    // and: Android's BatteryManager through the host's PlayROActivity (an app may not read /sys's power supply)
    #[cfg(target_os = "android")]
    {
        crate::java::battery()
    }
    // win: a Windows laptop's battery (windows/host/src/power.rs: GetSystemPowerStatus; a desktop shows none)
    #[cfg(windows)]
    {
        crate::power::battery()
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "android", windows)))]
    {
        linux::battery()
    }
}

/// `pmset -g batt`'s internal battery: "...InternalBattery-0 (id=...)\t85%; discharging; 3:12 remaining present: true"
#[allow(dead_code)]
fn parse_pmset(text: &str) -> Option<Battery> {
    let line = text.lines().find(|l| l.contains("InternalBattery"))?;
    let pct_end = line.find('%')?;
    let start = line[..pct_end].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    let percent: u8 = line[start..pct_end].parse().ok()?;
    let rest = line[pct_end..].to_ascii_lowercase();
    let charge = if rest.contains("discharging") {
        Charge::Draining
    } else if rest.contains("charging") && !rest.contains("not charging") {
        Charge::Charging
    } else if rest.contains("charged") || rest.contains("ac attached") || rest.contains("not charging") {
        Charge::Full
    } else {
        Charge::Draining
    };
    Some(Battery { percent: percent.min(100), charge })
}

/// /sys/class/power_supply/BATn's capacity ("85") and status ("Discharging", "Charging", "Full", "Not charging")
#[allow(dead_code)]
fn parse_sys(capacity: &str, status: &str) -> Option<Battery> {
    let percent: u8 = capacity.trim().parse().ok()?;
    let charge = match status.trim().to_ascii_lowercase().as_str() {
        "charging" => Charge::Charging,
        "full" | "not charging" => Charge::Full,
        _ => Charge::Draining,
    };
    Some(Battery { percent: percent.min(100), charge })
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple {
    use std::cell::Cell;
    use std::ffi::{CStr, c_char};

    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    thread_local! {
        /// The formatter (retained), made once per thread
        static FORMATTER: Cell<usize> = const { Cell::new(0) };
    }

    pub unsafe fn clock() -> Option<String> {
        unsafe {
            let mut f = FORMATTER.get() as *mut AnyObject;
            if f.is_null() {
                let locale: *mut AnyObject = msg_send![class!(NSLocale), currentLocale];
                let template = c"jmm";
                let t: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: template.as_ptr()];
                let format: *mut AnyObject =
                    msg_send![class!(NSDateFormatter), dateFormatFromTemplate: t, options: 0usize, locale: locale];
                if format.is_null() {
                    return None;
                }
                f = msg_send![class!(NSDateFormatter), new];
                let _: () = msg_send![f, setLocale: locale];
                let _: () = msg_send![f, setDateFormat: format];
                FORMATTER.set(f as usize);
                tracing::info!("device status: clock format {}", string(format).unwrap_or_default());
            }
            let now: *mut AnyObject = msg_send![class!(NSDate), date];
            let s: *mut AnyObject = msg_send![f, stringFromDate: now];
            // "5:55\u{202f}PM": the game's font has no narrow or no-break space
            string(s).map(|t| t.replace(['\u{202f}', '\u{a0}'], " "))
        }
    }

    unsafe fn string(s: *mut AnyObject) -> Option<String> {
        if s.is_null() {
            return None;
        }
        unsafe {
            let p: *const c_char = msg_send![s, UTF8String];
            (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
        }
    }

    /// UIDevice's battery: level -1 / state unknown (the simulator) is None
    #[cfg(target_os = "ios")]
    pub unsafe fn battery() -> Option<super::Battery> {
        use super::Charge;
        unsafe {
            let device: *mut AnyObject = msg_send![class!(UIDevice), currentDevice];
            let on: objc2::runtime::Bool = msg_send![device, isBatteryMonitoringEnabled];
            if !on.as_bool() {
                let _: () = msg_send![device, setBatteryMonitoringEnabled: true];
            }
            let level: f32 = msg_send![device, batteryLevel];
            let state: isize = msg_send![device, batteryState];
            if level < 0.0 || state == 0 {
                return None;
            }
            let charge = match state {
                2 => Charge::Charging,
                3 => Charge::Full,
                _ => Charge::Draining,
            };
            Some(super::Battery { percent: (level * 100.0).round().clamp(0.0, 100.0) as u8, charge })
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::Mutex;

    static LAST: Mutex<Option<super::Battery>> = Mutex::new(None);

    /// `pmset -g batt` now and every 30 s on its own thread (a process start is too slow for the frame)
    pub fn start() {
        let _ = std::thread::Builder::new().name("battery".into()).spawn(|| {
            loop {
                let b = std::process::Command::new("/usr/bin/pmset")
                    .args(["-g", "batt"])
                    .output()
                    .ok()
                    .and_then(|o| super::parse_pmset(&String::from_utf8_lossy(&o.stdout)));
                if let Ok(mut last) = LAST.lock() {
                    *last = b;
                }
                std::thread::sleep(std::time::Duration::from_secs(30));
            }
        });
    }

    pub fn battery() -> Option<super::Battery> {
        *LAST.lock().ok()?
    }
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
mod linux {
    pub fn clock() -> Option<String> {
        unsafe {
            let mut t: libc::time_t = 0;
            libc::time(&mut t);
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return None;
            }
            let (h, m) = (tm.tm_hour as u8, tm.tm_min as u8);
            Some(if twelve() { nostalre_client::device_status::twelve_hour(h, m) } else { format!("{h:02}:{m:02}") })
        }
    }

    /// and: Android's C library has no locale time format: the host asks Android's own setting (DateFormat.
    /// is24HourFormat, android/host java.rs) and passes it as NOSTALRE_CLOCK_12H
    #[cfg(target_os = "android")]
    fn twelve() -> bool {
        std::env::var("NOSTALRE_CLOCK_12H").is_ok_and(|v| v == "1")
    }

    /// The C locale's time format is 12-hour (asked once)
    #[cfg(not(target_os = "android"))]
    fn twelve() -> bool {
        static TWELVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *TWELVE.get_or_init(|| unsafe {
            libc::setlocale(libc::LC_TIME, c"".as_ptr());
            let f = libc::nl_langinfo(libc::T_FMT);
            let f = if f.is_null() { String::new() } else { std::ffi::CStr::from_ptr(f).to_string_lossy().into_owned() };
            let twelve = f.contains("%p") || f.contains("%r") || f.contains("%I");
            tracing::info!("device status: clock format \"{f}\" ({})", if twelve { "12-hour" } else { "24-hour" });
            twelve
        })
    }

    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn battery() -> Option<super::Battery> {
        for dir in ["/sys/class/power_supply/BAT1", "/sys/class/power_supply/BAT0"] {
            let (Ok(c), Ok(s)) = (std::fs::read_to_string(format!("{dir}/capacity")), std::fs::read_to_string(format!("{dir}/status"))) else {
                continue;
            };
            return super::parse_sys(&c, &s);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pmset_lines() {
        let laptop = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1234)\t85%; discharging; 3:12 remaining present: true\n";
        assert_eq!(parse_pmset(laptop), Some(Battery { percent: 85, charge: Charge::Draining }));
        let charging = " -InternalBattery-0 (id=1)\t40%; charging; 1:00 remaining present: true";
        assert_eq!(parse_pmset(charging), Some(Battery { percent: 40, charge: Charge::Charging }));
        let full = " -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true";
        assert_eq!(parse_pmset(full), Some(Battery { percent: 100, charge: Charge::Full }));
        assert_eq!(parse_pmset("Now drawing from 'AC Power'\n"), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_mac_clock_reads() {
        let c = clock().expect("a clock");
        eprintln!("clock: {c}");
        assert!(c.contains(':'));
    }

    #[test]
    fn sys_files() {
        assert_eq!(parse_sys("85\n", "Discharging\n"), Some(Battery { percent: 85, charge: Charge::Draining }));
        assert_eq!(parse_sys("100", "Full"), Some(Battery { percent: 100, charge: Charge::Full }));
        assert_eq!(parse_sys("?", "Full"), None);
    }
}
