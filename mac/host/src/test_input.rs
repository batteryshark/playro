//! Test input (NOSTALRE_TEST_INPUT=1 only): real AppKit mouse and key events posted into the game's own event queue
//! (`[NSApp postEvent:atStart:]`, which needs no Accessibility permission, unlike posting to the whole system), so a
//! test run drives the same path a hand on the mouse does: AppKit → winit → touch.rs (the mouse as a finger) → the
//! game. mac/tools/drive.sh writes the commands to `<support>/test-input.txt`; a thread here takes the file, runs its
//! lines in order and deletes it.
//!
//! Commands (points from the top-left of the window's content):
//!   move X Y | down X Y | up X Y | click X Y | rclick X Y | hold X Y SECS | drag X1 Y1 X2 Y2 [SECS]
//!   scroll DY | key KEYCODE [CHARS] [SECS] | cmdkey KEYCODE CHARS | type TEXT | wait SECS | shot NAME (shots/NAME.png)

use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::time::Duration;

type Id = *mut c_void;
type Sel = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct NSPoint {
    x: f64,
    y: f64,
}

unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    fn CGEventCreateScrollWheelEvent(source: *const c_void, units: u32, count: u32, wheel1: i32, ...) -> *const c_void;
    fn CFRelease(cf: *const c_void);
}

fn class(name: &str) -> Id {
    let c = CString::new(name).expect("name");
    unsafe { objc_getClass(c.as_ptr()) }
}

fn sel(name: &str) -> Sel {
    let c = CString::new(name).expect("name");
    unsafe { sel_registerName(c.as_ptr()) }
}

const LEFT_DOWN: u64 = 1;
const LEFT_UP: u64 = 2;
const RIGHT_DOWN: u64 = 3;
const RIGHT_UP: u64 = 4;
const MOVED: u64 = 5;
const LEFT_DRAGGED: u64 = 6;
const KEY_DOWN: u64 = 10;
const KEY_UP: u64 = 11;

struct Window {
    number: i64,
    /// The content's height (points): AppKit's window coordinates start at the bottom left
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NSRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn window() -> Option<Window> {
    let (number, _, frame_h) = crate::shot::own_window_frame()?;
    // the content view's height (the title bar's differs between macOS versions; none in full screen)
    let height = unsafe {
        let send_id = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> Id>(objc_msgSend as *const ());
        let send_index = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel, usize) -> Id>(objc_msgSend as *const ());
        let send_count = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> usize>(objc_msgSend as *const ());
        let send_int = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> i64>(objc_msgSend as *const ());
        let send_rect = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> NSRect>(objc_msgSend as *const ());
        let app = send_id(class("NSApplication"), sel("sharedApplication"));
        let windows = send_id(app, sel("windows"));
        let mut height = None;
        for i in 0..send_count(windows, sel("count")) {
            let w = send_index(windows, sel("objectAtIndex:"), i);
            if send_int(w, sel("windowNumber")) == number as i64 {
                let view = send_id(w, sel("contentView"));
                if !view.is_null() {
                    height = Some(send_rect(view, sel("frame")).h);
                }
            }
        }
        height.unwrap_or(frame_h - 28.0)
    };
    Some(Window { number: number as i64, height })
}

fn uptime() -> f64 {
    unsafe {
        let info: Id = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> Id>(objc_msgSend as *const ())(
            class("NSProcessInfo"),
            sel("processInfo"),
        );
        std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> f64>(objc_msgSend as *const ())(info, sel("systemUptime"))
    }
}

fn post(event: Id) {
    if event.is_null() {
        tracing::warn!("test input: no event made");
        return;
    }
    unsafe {
        let app: Id = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel) -> Id>(objc_msgSend as *const ())(
            class("NSApplication"),
            sel("sharedApplication"),
        );
        std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel, Id, bool)>(objc_msgSend as *const ())(
            app,
            sel("postEvent:atStart:"),
            event,
            false,
        );
    }
}

fn mouse(w: &Window, kind: u64, x: f64, y: f64) {
    let event: Id = unsafe {
        std::mem::transmute::<
            _,
            unsafe extern "C" fn(Id, Sel, u64, NSPoint, u64, f64, i64, Id, i64, i64, f32) -> Id,
        >(objc_msgSend as *const ())(
            class("NSEvent"),
            sel("mouseEventWithType:location:modifierFlags:timestamp:windowNumber:context:eventNumber:clickCount:pressure:"),
            kind,
            NSPoint { x, y: w.height - y },
            0,
            uptime(),
            w.number,
            std::ptr::null_mut(),
            0,
            1,
            if matches!(kind, LEFT_DOWN | LEFT_DRAGGED | RIGHT_DOWN) { 1.0 } else { 0.0 },
        )
    };
    post(event);
}

fn nsstring(text: &str) -> Id {
    let c = CString::new(text).unwrap_or_default();
    unsafe {
        std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel, *const c_char) -> Id>(objc_msgSend as *const ())(
            class("NSString"),
            sel("stringWithUTF8String:"),
            c.as_ptr(),
        )
    }
}

fn key(w: &Window, down: bool, code: u16, chars: &str) {
    key_with(w, down, code, chars, 0)
}

fn key_with(w: &Window, down: bool, code: u16, chars: &str, flags: u64) {
    let s = nsstring(chars);
    let event: Id = unsafe {
        std::mem::transmute::<
            _,
            unsafe extern "C" fn(Id, Sel, u64, NSPoint, u64, f64, i64, Id, Id, Id, bool, u16) -> Id,
        >(objc_msgSend as *const ())(
            class("NSEvent"),
            sel("keyEventWithType:location:modifierFlags:timestamp:windowNumber:context:characters:charactersIgnoringModifiers:isARepeat:keyCode:"),
            if down { KEY_DOWN } else { KEY_UP },
            NSPoint { x: 0.0, y: 0.0 },
            flags,
            uptime(),
            w.number,
            std::ptr::null_mut(),
            s,
            s,
            false,
            code,
        )
    };
    post(event);
}

fn scroll(dy: i32) {
    unsafe {
        let cg = CGEventCreateScrollWheelEvent(std::ptr::null(), 1, 1, dy);
        if cg.is_null() {
            return;
        }
        let event: Id = std::mem::transmute::<_, unsafe extern "C" fn(Id, Sel, *const c_void) -> Id>(
            objc_msgSend as *const (),
        )(class("NSEvent"), sel("eventWithCGEvent:"), cg);
        post(event);
        CFRelease(cg);
    }
}

fn pause(secs: f64) {
    std::thread::sleep(Duration::from_secs_f64(secs.max(0.0)));
}

fn run(line: &str, shots: &PathBuf) {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((&verb, rest)) = words.split_first() else { return };
    let n = |i: usize| rest.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let Some(w) = window() else {
        tracing::warn!("test input: no window for '{line}'");
        return;
    };
    tracing::info!("test input: {line}");
    match verb {
        "move" => mouse(&w, MOVED, n(0), n(1)),
        "down" => {
            mouse(&w, MOVED, n(0), n(1));
            pause(0.03);
            mouse(&w, LEFT_DOWN, n(0), n(1))
        }
        "up" => mouse(&w, LEFT_UP, n(0), n(1)),
        "click" => {
            mouse(&w, MOVED, n(0), n(1));
            pause(0.05);
            mouse(&w, LEFT_DOWN, n(0), n(1));
            pause(0.08);
            mouse(&w, LEFT_UP, n(0), n(1))
        }
        "rclick" => {
            mouse(&w, MOVED, n(0), n(1));
            pause(0.05);
            mouse(&w, RIGHT_DOWN, n(0), n(1));
            pause(0.08);
            mouse(&w, RIGHT_UP, n(0), n(1))
        }
        "hold" => {
            mouse(&w, MOVED, n(0), n(1));
            pause(0.05);
            mouse(&w, LEFT_DOWN, n(0), n(1));
            pause(n(2));
            mouse(&w, LEFT_UP, n(0), n(1))
        }
        "drag" => {
            let (x1, y1, x2, y2) = (n(0), n(1), n(2), n(3));
            let secs = if rest.len() > 4 { n(4) } else { 0.6 };
            mouse(&w, MOVED, x1, y1);
            pause(0.05);
            mouse(&w, LEFT_DOWN, x1, y1);
            let steps = ((secs * 60.0) as usize).max(10);
            // to the end point in the first half, held there for the rest (a stick push)
            for i in 1..=steps {
                let t = (2.0 * i as f64 / steps as f64).min(1.0);
                mouse(&w, LEFT_DRAGGED, x1 + (x2 - x1) * t, y1 + (y2 - y1) * t);
                pause(secs / steps as f64);
            }
            mouse(&w, LEFT_UP, x2, y2)
        }
        "scroll" => scroll(n(0) as i32),
        "key" => {
            let code = n(0) as u16;
            let chars = rest.get(1).copied().unwrap_or("");
            key(&w, true, code, chars);
            pause(if rest.len() > 2 { n(2) } else { 0.06 });
            key(&w, false, code, chars)
        }
        // Command + a key (cmdkey 12 q: Quit, through the app menu's key equivalent)
        "cmdkey" => {
            let code = n(0) as u16;
            let chars = rest.get(1).copied().unwrap_or("");
            key_with(&w, true, code, chars, 1 << 20);
            pause(0.06);
            key_with(&w, false, code, chars, 1 << 20)
        }
        "type" => {
            let text = line.splitn(2, ' ').nth(1).unwrap_or("");
            for ch in text.chars() {
                let s = ch.to_string();
                key(&w, true, 0, &s);
                key(&w, false, 0, &s);
                pause(0.04);
            }
        }
        "wait" => pause(n(0)),
        "shot" => {
            // the window server's image after the frames posted so far were drawn
            pause(0.25);
            match crate::shot::take(shots) {
                Ok(path) => {
                    let name = rest.first().copied().unwrap_or("shot");
                    let to = shots.join(format!("{name}.png"));
                    let _ = std::fs::rename(&path, &to);
                    tracing::info!("test input: screenshot {}", to.display());
                }
                Err(e) => tracing::warn!("test input: screenshot failed: {e}"),
            }
        }
        _ => tracing::warn!("test input: unknown command '{verb}'"),
    }
}

/// The command file's watcher (NOSTALRE_TEST_INPUT=1)
pub fn install(support: PathBuf) {
    std::thread::Builder::new()
        .name("test-input".into())
        .spawn(move || {
            let file = support.join("test-input.txt");
            let shots = support.join("shots");
            tracing::info!("test input: watching {}", file.display());
            loop {
                if let Ok(text) = std::fs::read_to_string(&file) {
                    let _ = std::fs::remove_file(&file);
                    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                        run(line, &shots);
                        pause(0.03);
                    }
                    let _ = std::fs::write(support.join("test-input.done"), "");
                }
                pause(0.1);
            }
        })
        .expect("a thread");
}
