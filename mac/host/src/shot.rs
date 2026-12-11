//! Test screenshots of the game's own window: `kill -USR1 <pid>` (mac/tools/shot.sh) writes
//! `<support>/shots/shot-<n>.png`. The window server's image of a process's own window needs no Screen Recording
//! permission (another process's does), so a test run captures what the player sees, HUD and all.
//! CGWindowListCreateImage is looked up at run time (it is deprecated in the current SDK headers).

use std::ffi::{CString, c_char, c_int, c_long, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

type CFTypeRef = *const c_void;
type CFIndex = c_long;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: u32 = 1 << 0;
const K_CG_WINDOW_LIST_OPTION_INCLUDING_WINDOW: u32 = 1 << 3;
const K_CG_WINDOW_IMAGE_BOUNDS_IGNORE_FRAMING: u32 = 1 << 0;
const K_CF_NUMBER_SINT64_TYPE: c_int = 4;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

unsafe extern "C" {
    static kCGWindowOwnerPID: CFTypeRef;
    static kCGWindowNumber: CFTypeRef;
    static kCGWindowLayer: CFTypeRef;
    static kCGWindowBounds: CFTypeRef;
    fn CGRectMakeWithDictionaryRepresentation(dict: CFTypeRef, rect: *mut CGRect) -> bool;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFTypeRef;
    fn CFArrayGetCount(array: CFTypeRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: CFIndex) -> CFTypeRef;
    fn CFDictionaryGetValue(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn CFNumberGetValue(number: CFTypeRef, kind: c_int, out: *mut c_void) -> bool;
    fn CFRelease(cf: CFTypeRef);
    fn CFURLCreateFromFileSystemRepresentation(alloc: CFTypeRef, path: *const u8, len: CFIndex, dir: bool) -> CFTypeRef;
    fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const c_char, encoding: u32) -> CFTypeRef;
    fn CGImageDestinationCreateWithURL(url: CFTypeRef, kind: CFTypeRef, count: usize, options: CFTypeRef) -> CFTypeRef;
    fn CGImageDestinationAddImage(dest: CFTypeRef, image: CFTypeRef, props: CFTypeRef);
    fn CGImageDestinationFinalize(dest: CFTypeRef) -> bool;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

type CreateImage = unsafe extern "C" fn(CGRect, u32, u32, u32) -> CFTypeRef;

fn number(dict: CFTypeRef, key: CFTypeRef) -> Option<i64> {
    unsafe {
        let v = CFDictionaryGetValue(dict, key);
        if v.is_null() {
            return None;
        }
        let mut out: i64 = 0;
        CFNumberGetValue(v, K_CF_NUMBER_SINT64_TYPE, &mut out as *mut i64 as *mut c_void).then_some(out)
    }
}

/// This process's main window (layer 0, on screen)
fn own_window() -> Option<u32> {
    own_window_frame().map(|(n, _, _)| n)
}

/// This process's main window: its number, width and height (points, title bar included)
pub fn own_window_frame() -> Option<(u32, f64, f64)> {
    let pid = std::process::id() as i64;
    unsafe {
        let list = CGWindowListCopyWindowInfo(K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY, 0);
        if list.is_null() {
            return None;
        }
        let mut found = None;
        for i in 0..CFArrayGetCount(list) {
            let w = CFArrayGetValueAtIndex(list, i);
            let mut r = CGRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
            let bounds = CFDictionaryGetValue(w, kCGWindowBounds);
            if number(w, kCGWindowOwnerPID) == Some(pid)
                && number(w, kCGWindowLayer) == Some(0)
                && !bounds.is_null()
                && CGRectMakeWithDictionaryRepresentation(bounds, &mut r)
                && r.h > 100.0
            {
                found = number(w, kCGWindowNumber).map(|n| (n as u32, r.w, r.h));
                break;
            }
        }
        CFRelease(list);
        found
    }
}

fn write_png(image: CFTypeRef, path: &Path) -> bool {
    let bytes = path.display().to_string();
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), bytes.len() as CFIndex, false);
        let kind = CFStringCreateWithCString(std::ptr::null(), c"public.png".as_ptr(), K_CF_STRING_ENCODING_UTF8);
        let dest = CGImageDestinationCreateWithURL(url, kind, 1, std::ptr::null());
        let ok = !dest.is_null() && {
            CGImageDestinationAddImage(dest, image, std::ptr::null());
            CGImageDestinationFinalize(dest)
        };
        if !dest.is_null() {
            CFRelease(dest);
        }
        CFRelease(kind);
        CFRelease(url);
        ok
    }
}

static COUNT: AtomicU32 = AtomicU32::new(0);

/// One screenshot of the game's window into `dir`: its path
pub fn take(dir: &Path) -> Result<PathBuf, String> {
    let create: CreateImage = unsafe {
        let name = CString::new("CGWindowListCreateImage").expect("name");
        let f = dlsym(RTLD_DEFAULT, name.as_ptr());
        if f.is_null() {
            return Err("CGWindowListCreateImage is gone from this macOS".into());
        }
        std::mem::transmute::<*mut c_void, CreateImage>(f)
    };
    let window = own_window().ok_or("no window of ours on screen")?;
    // CGRectNull: the window's own bounds
    let null = CGRect { x: f64::INFINITY, y: f64::INFINITY, w: 0.0, h: 0.0 };
    let image = unsafe {
        create(null, K_CG_WINDOW_LIST_OPTION_INCLUDING_WINDOW, window, K_CG_WINDOW_IMAGE_BOUNDS_IGNORE_FRAMING)
    };
    if image.is_null() {
        return Err(format!("no image of window {window}"));
    }
    let _ = std::fs::create_dir_all(dir);
    let n = COUNT.fetch_add(1, Ordering::SeqCst) + 1;
    let path = dir.join(format!("shot-{n}.png"));
    let ok = write_png(image, &path);
    unsafe { CFRelease(image) };
    if ok { Ok(path) } else { Err(format!("cannot write {}", path.display())) }
}
