//! rs: Play online's Remember password (off by default): the password of an account on a remote server in the
//! Keychain, as a generic password (service "PlayRO Play online", account "<account>@<host:port>"), readable only
//! on this device after its first unlock (kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: not in iCloud Keychain,
//! not in a backup to another device). Never in config.json, never logged. Shared by path with mac/host.
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use core_foundation_sys::base::{CFTypeRef, OSStatus};
use core_foundation_sys::dictionary::CFDictionaryRef;
use core_foundation_sys::string::CFStringRef;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: CFStringRef;
    static kSecClassGenericPassword: CFStringRef;
    static kSecAttrService: CFStringRef;
    static kSecAttrAccount: CFStringRef;
    static kSecAttrAccessible: CFStringRef;
    static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: CFStringRef;
    static kSecValueData: CFStringRef;
    static kSecReturnData: CFStringRef;
    static kSecMatchLimit: CFStringRef;
    static kSecMatchLimitOne: CFStringRef;
    fn SecItemAdd(attributes: CFDictionaryRef, result: *mut CFTypeRef) -> OSStatus;
    fn SecItemCopyMatching(query: CFDictionaryRef, result: *mut CFTypeRef) -> OSStatus;
    fn SecItemDelete(query: CFDictionaryRef) -> OSStatus;
}

const SERVICE: &str = "PlayRO Play online";
const ERR_SEC_SUCCESS: OSStatus = 0;
const ERR_SEC_ITEM_NOT_FOUND: OSStatus = -25300;

fn s(r: CFStringRef) -> CFString {
    unsafe { CFString::wrap_under_get_rule(r) }
}

/// The item's identity: class, service, account
fn query(key: &str, extra: Vec<(CFString, CFType)>) -> CFDictionary<CFString, CFType> {
    let mut pairs = unsafe {
        vec![
            (s(kSecClass), s(kSecClassGenericPassword).as_CFType()),
            (s(kSecAttrService), CFString::new(SERVICE).as_CFType()),
            (s(kSecAttrAccount), CFString::new(key).as_CFType()),
        ]
    };
    pairs.extend(extra);
    CFDictionary::from_CFType_pairs(&pairs)
}

pub fn load(key: &str) -> Option<String> {
    let q = unsafe {
        query(key, vec![
            (s(kSecReturnData), CFBoolean::true_value().as_CFType()),
            (s(kSecMatchLimit), s(kSecMatchLimitOne).as_CFType()),
        ])
    };
    let mut out: CFTypeRef = std::ptr::null();
    let status = unsafe { SecItemCopyMatching(q.as_concrete_TypeRef(), &mut out) };
    if status != ERR_SEC_SUCCESS || out.is_null() {
        if status != ERR_SEC_ITEM_NOT_FOUND {
            tracing::warn!("keychain: reading a kept password failed (OSStatus {status})");
        }
        return None;
    }
    let data = unsafe { CFData::wrap_under_create_rule(out as _) };
    String::from_utf8(data.bytes().to_vec()).ok()
}

pub fn store(key: &str, password: &str) -> bool {
    forget(key);
    let attrs = unsafe {
        query(key, vec![
            (s(kSecValueData), CFData::from_buffer(password.as_bytes()).as_CFType()),
            (s(kSecAttrAccessible), s(kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly).as_CFType()),
        ])
    };
    let status = unsafe { SecItemAdd(attrs.as_concrete_TypeRef(), std::ptr::null_mut()) };
    if status != ERR_SEC_SUCCESS {
        tracing::warn!("keychain: keeping the password failed (OSStatus {status})");
    }
    status == ERR_SEC_SUCCESS
}

pub fn forget(key: &str) {
    let status = unsafe { SecItemDelete(query(key, Vec::new()).as_concrete_TypeRef()) };
    if status != ERR_SEC_SUCCESS && status != ERR_SEC_ITEM_NOT_FOUND {
        tracing::warn!("keychain: forgetting a kept password failed (OSStatus {status})");
    }
}

pub fn hooks() -> nostalre_client::SecretHooks {
    nostalre_client::SecretHooks { load, store, forget }
}
