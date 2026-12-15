#![no_main]

use flashpulse_core::path_guard::{
    sanitize_recovery_filename, validate_deletion_path_policy, validate_raw_deletion_path,
    validate_recovery_dest_policy, PROTECTED_SYSTEM_ROOTS,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let s = String::from_utf8_lossy(data);
    let mut parts = s.splitn(3, '\x1f');
    let raw = parts.next().unwrap_or("");
    let canonical = parts.next().unwrap_or(raw);
    let home = parts.next().filter(|h| !h.is_empty());

    let _ = validate_raw_deletion_path(raw);
    if validate_deletion_path_policy(raw, canonical, home).is_ok() {
        assert!(!PROTECTED_SYSTEM_ROOTS.contains(&raw));
        assert!(!PROTECTED_SYSTEM_ROOTS.contains(&canonical));
    }

    if validate_recovery_dest_policy(raw).is_ok() {
        assert!(!raw.is_empty());
    }

    if let Ok(name) = sanitize_recovery_filename(raw) {
        assert!(!name.contains('/'));
        assert!(!name.contains('\\'));
        assert!(!name.contains('\0'));
        assert!(name != "." && name != "..");
    }
});
