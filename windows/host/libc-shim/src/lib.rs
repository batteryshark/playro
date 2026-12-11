//! The libc crate as windows/host's `libc` (Cargo.toml renames this crate to it), plus what Windows' C runtime lacks
//! and the shared ios/host modules call: `localtime_r` (as UCRT's `localtime_s`) and `nl_langinfo(T_FMT)` (the
//! user's time format from Windows' regional settings, in strftime terms: "%I:%M:%S %p" for a 12-hour clock).
//! Off Windows only the plain libc crate and `strftime_of` (its unit test runs on the Mac).

#![allow(non_camel_case_types)]

pub use libc::*;

#[cfg(windows)]
use std::ffi::CString;
#[cfg(windows)]
use std::sync::OnceLock;

#[cfg(windows)]
/// POSIX `localtime_r`: `result` filled with `*time` as local time, or null
///
/// # Safety
/// `time` and `result` point at valid values
pub unsafe fn localtime_r(time: *const time_t, result: *mut tm) -> *mut tm {
    if unsafe { localtime_s(result, time) } == 0 { result } else { std::ptr::null_mut() }
}

#[cfg(windows)]
/// nl_langinfo's item for the time format (the only one this answers)
pub const T_FMT: c_int = 0x2_0001;

#[cfg(windows)]
/// The user's time format (Control Panel › Region, LOCALE_STIMEFORMAT: "h:mm:ss tt" or "HH:mm:ss") in strftime terms;
/// any other item: ""
///
/// # Safety
/// none (the pointer stays valid for the process)
pub unsafe fn nl_langinfo(item: c_int) -> *const c_char {
    static TIME: OnceLock<CString> = OnceLock::new();
    static EMPTY: &std::ffi::CStr = c"";
    if item != T_FMT {
        return EMPTY.as_ptr();
    }
    TIME.get_or_init(|| CString::new(strftime_of(&windows_time_format())).unwrap_or_default()).as_ptr()
}

#[cfg(windows)]
fn windows_time_format() -> String {
    use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_STIMEFORMAT};
    let mut buf = [0u16; 128];
    // LOCALE_NAME_USER_DEFAULT is null
    let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_STIMEFORMAT, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 1 {
        return "HH:mm:ss".into();
    }
    String::from_utf16_lossy(&buf[..n as usize - 1])
}

/// Windows' time picture ("h:mm:ss tt") as strftime's ("%I:%M:%S %p"): `h` is 12-hour, `H` 24-hour, `t` AM/PM
pub fn strftime_of(windows: &str) -> String {
    let mut out = String::new();
    let mut chars = windows.chars().peekable();
    while let Some(c) = chars.next() {
        let mut run = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            run += 1;
        }
        match c {
            'h' => out.push_str("%I"),
            'H' => out.push_str("%H"),
            'm' => out.push_str("%M"),
            's' => out.push_str("%S"),
            't' => out.push_str("%p"),
            _ => out.extend(std::iter::repeat_n(c, run)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats() {
        assert_eq!(super::strftime_of("h:mm:ss tt"), "%I:%M:%S %p");
        assert_eq!(super::strftime_of("HH:mm:ss"), "%H:%M:%S");
        assert_eq!(super::strftime_of("tt h:mm"), "%p %I:%M");
    }
}
