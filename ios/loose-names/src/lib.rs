//! The loose data/ files' names as the game wants them. ROenglishRE (and upstream's importer) spell the Korean names
//! of kRO's folders and files as their CP949 bytes read as Latin-1 ("À¯ÀúÀÎÅÍÆäÀÌ½º" for "유저인터페이스"); the
//! game looks for the Korean, so the host links each file under its decoded name (Android's NativeGame.looseFiles).
//!
//! A copy can store such a name decomposed: devicectl's copy to the phone wrote "À" as "A" + U+0300 (evidence d5),
//! which no longer reads as Latin-1, so the name is composed (NFC) before it is decoded.

/// `text` in Unicode's composed form (NFC), by Foundation's NSString
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub fn nfc(text: &str) -> String {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use std::ffi::{CStr, CString, c_char};
    let Ok(c_text) = CString::new(text) else { return text.to_string() };
    unsafe {
        let string: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c_text.as_ptr()];
        if string.is_null() {
            return text.to_string();
        }
        let composed: *mut AnyObject = msg_send![string, precomposedStringWithCanonicalMapping];
        let utf8: *const c_char = msg_send![composed, UTF8String];
        if utf8.is_null() {
            return text.to_string();
        }
        CStr::from_ptr(utf8).to_string_lossy().into_owned()
    }
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
pub fn nfc(text: &str) -> String {
    text.to_string()
}

/// The name the game looks the file up by: Latin-1 spellings (after composing) decoded from CP949; ASCII, real
/// Unicode and bytes that are not CP949 stay as they are
pub fn decoded(relative: &str) -> String {
    decoded_as_given(&nfc(relative))
}

/// [`decoded`] without composing first (what the host did before d6: decomposed names stayed undecoded)
pub fn decoded_as_given(relative: &str) -> String {
    if !relative.chars().all(|c| (c as u32) < 0x100) {
        return relative.to_string();
    }
    let bytes: Vec<u8> = relative.chars().map(|c| c as u8).collect();
    let (text, _, bad) = encoding_rs::EUC_KR.decode(&bytes);
    if bad { relative.to_string() } else { text.into_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATIN1: &str = "texture/\u{c0}\u{af}\u{c0}\u{fa}\u{c0}\u{ce}\u{c5}\u{cd}\u{c6}\u{e4}\u{c0}\u{cc}\u{bd}\u{ba}/btn_ok.bmp";
    const KOREAN: &str = "texture/유저인터페이스/btn_ok.bmp";

    /// As devicectl stored it: every "À" (U+00C0) as "A" + U+0300, "Í" as "I" + U+0301...
    fn decomposed(text: &str) -> String {
        text.chars()
            .flat_map(|c| match c {
                '\u{c0}' => vec!['A', '\u{300}'],
                '\u{c5}' => vec!['A', '\u{30a}'],
                '\u{cd}' => vec!['I', '\u{301}'],
                '\u{e4}' => vec!['a', '\u{308}'],
                '\u{ce}' => vec!['I', '\u{302}'],
                '\u{cc}' => vec!['I', '\u{300}'],
                c => vec![c],
            })
            .collect()
    }

    #[test]
    fn a_composed_latin1_spelling_decodes() {
        assert_eq!(decoded(LATIN1), KOREAN);
    }

    #[test]
    fn a_decomposed_spelling_decodes_the_same() {
        let nfd = decomposed(LATIN1);
        assert_ne!(nfd, LATIN1);
        assert_eq!(decoded(&nfd), KOREAN);
    }

    #[test]
    fn without_composing_a_decomposed_spelling_stays_undecoded() {
        // the d5 defect: the game then looks for the Korean name and finds no such file
        let nfd = decomposed(LATIN1);
        assert_eq!(decoded_as_given(&nfd), nfd);
    }

    #[test]
    fn ascii_and_real_korean_stay_as_they_are() {
        assert_eq!(decoded("msgstringtable.txt"), "msgstringtable.txt");
        assert_eq!(decoded(KOREAN), KOREAN);
    }
}
