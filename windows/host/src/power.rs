//! The laptop battery for the menu's header (ios/host/src/device.rs calls `battery` on Windows): GetSystemPowerStatus,
//! asked when the header refreshes. A desktop (no system battery) or an unknown level: None, nothing shown.

use nostalre_client::device_status::{Battery, Charge};

#[cfg(windows)]
pub fn battery() -> Option<Battery> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return None;
    }
    from_status(s.ACLineStatus, s.BatteryFlag, s.BatteryLifePercent)
}

/// SYSTEM_POWER_STATUS's fields as the header's battery: `flag` 128 (no system battery) or 255 (unknown), or a
/// `percent` of 255 (unknown): none; flag bit 8 charging; on AC power (`ac` 1) and not charging: full; else draining
pub fn from_status(ac: u8, flag: u8, percent: u8) -> Option<Battery> {
    if flag == 255 || flag & 128 != 0 || percent > 100 {
        return None;
    }
    let charge = if flag & 8 != 0 {
        Charge::Charging
    } else if ac == 1 {
        Charge::Full
    } else {
        Charge::Draining
    };
    Some(Battery { percent, charge })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses() {
        // a desktop: no system battery; unknown flag or level: nothing shown
        assert!(from_status(1, 128, 255).is_none());
        assert!(from_status(255, 255, 255).is_none());
        assert!(from_status(0, 1, 255).is_none());
        // charging (flag 8, with the high/low bits), plugged and full, on battery
        assert!(matches!(from_status(1, 8 | 1, 64), Some(Battery { percent: 64, charge: Charge::Charging })));
        assert!(matches!(from_status(1, 1, 100), Some(Battery { percent: 100, charge: Charge::Full })));
        assert!(matches!(from_status(0, 2, 30), Some(Battery { percent: 30, charge: Charge::Draining })));
    }
}
