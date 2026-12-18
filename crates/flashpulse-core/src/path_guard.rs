//! Pure, zero-OS-side-effect path traversal, deletion, and recovery safety policies.
//!
//! All decision predicates run against string/byte slices in a zero-allocation core
//! so `#[cfg(kani)]` bounded model checking, `proptest`, and `Miri` can verify them
//! exhaustively before any filesystem or Trash syscall is issued.

/// Critical macOS system roots that must NEVER be deleted, modified, or targeted.
pub const PROTECTED_SYSTEM_ROOTS: &[&str] = &[
    "/",
    "/System",
    "/Library",
    "/Applications",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/private",
    "/dev",
    "/Volumes",
    "/Users",
    "/Network",
    "/cores",
    "/opt",
    "/tmp",
];

/// System root prefixes where BOTH the directory and anything inside it are forbidden for deletion.
pub const FORBIDDEN_DELETION_PREFIXES: &[&str] = &[
    "/System",
    "/Library",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/private",
    "/Applications",
    "/dev",
    "/Network",
    "/cores",
    "/opt",
    "/tmp",
];

/// Protected direct top-level directories inside a user's home folder.
pub const PROTECTED_HOME_SUBDIRS: &[&str] = &["Library", "Desktop", "Documents", "Downloads"];

/// Protected hidden config/credential directories inside Linux `$HOME`.
pub const PROTECTED_LINUX_HOME_DOTDIRS: &[&str] = &[".ssh", ".gnupg", ".config", ".local"];

/// Forbidden macOS & Linux system directory prefixes for forensic recovery output destinations.
pub const FORBIDDEN_RECOVERY_DEST_PREFIXES: &[&str] = &[
    "/System",
    "/Library",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/private",
    "/Applications",
    "/dev",
    "/Network",
    "/cores",
    "/opt",
    "/tmp",
    "/boot",
    "/proc",
    "/sys",
    "/root",
    "/lib",
    "/lib64",
    "/srv",
];

/// Compact, copyable policy violation code produced by the zero-allocation core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathGuardError {
    Empty,
    NullByte,
    NotAbsolute,
    ParentTraversal,
    ProtectedRoot,
    ForbiddenPrefix,
    OutsideAllowedHierarchy,
    TooShallow,
    UserHomeRoot,
    ProtectedHomeSubdir,
    KeychainsForbidden,
    InvalidFilename,
}

#[inline]
fn has_path_prefix_bytes(path: &[u8], prefix: &[u8]) -> bool {
    path == prefix || (path.starts_with(prefix) && path.get(prefix.len()) == Some(&b'/'))
}

#[inline]
fn eq_ignore_ascii_case_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

#[inline]
fn trim_trailing_slashes(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 1 && bytes[end - 1] == b'/' {
        end -= 1;
    }
    &bytes[..end]
}

/// Zero-allocation flat lexical pre-check for raw deletion paths before touching the filesystem.
pub fn check_raw_deletion_bytes(raw: &[u8]) -> Result<(), PathGuardError> {
    if raw.is_empty() {
        return Err(PathGuardError::Empty);
    }
    if raw[0] != b'/' {
        if raw.contains(&0) {
            return Err(PathGuardError::NullByte);
        }
        return Err(PathGuardError::NotAbsolute);
    }

    let mut i = 0usize;
    let mut seg_start = 1usize;
    while i < raw.len() {
        let b = raw[i];
        if b == 0 {
            return Err(PathGuardError::NullByte);
        }
        if b == b'/' {
            if i >= seg_start
                && i - seg_start == 2
                && raw[seg_start] == b'.'
                && raw[seg_start + 1] == b'.'
            {
                return Err(PathGuardError::ParentTraversal);
            }
            seg_start = i + 1;
        }
        i += 1;
    }

    if raw.len() >= seg_start
        && raw.len() - seg_start == 2
        && raw[seg_start] == b'.'
        && raw[seg_start + 1] == b'.'
    {
        return Err(PathGuardError::ParentTraversal);
    }

    Ok(())
}

/// Lexical pre-check for raw deletion path strings.
pub fn check_raw_deletion_path(raw: &str) -> Result<(), PathGuardError> {
    check_raw_deletion_bytes(raw.as_bytes())
}

/// Pure verdict check for protected home subdirectories and case-insensitive `Keychains` access
/// once the first four path segments (`seg0`/`_user`/`seg2`/`seg3`) are isolated.
#[inline]
pub fn check_user_hierarchy_segments(
    seg0: &[u8],
    seg2: &[u8],
    seg3: Option<&[u8]>,
) -> Result<(), PathGuardError> {
    if seg0 == b"Users" {
        if seg3.is_none()
            && PROTECTED_HOME_SUBDIRS
                .iter()
                .any(|d| eq_ignore_ascii_case_bytes(seg2, d.as_bytes()))
        {
            return Err(PathGuardError::ProtectedHomeSubdir);
        }
        if eq_ignore_ascii_case_bytes(seg2, b"Library") {
            if let Some(lib_child) = seg3 {
                if eq_ignore_ascii_case_bytes(lib_child, b"Keychains") {
                    return Err(PathGuardError::KeychainsForbidden);
                }
            }
        }
    } else if seg0 == b"home" {
        if seg3.is_none()
            && (PROTECTED_HOME_SUBDIRS
                .iter()
                .any(|d| eq_ignore_ascii_case_bytes(seg2, d.as_bytes()))
                || PROTECTED_LINUX_HOME_DOTDIRS
                    .iter()
                    .any(|d| eq_ignore_ascii_case_bytes(seg2, d.as_bytes())))
        {
            return Err(PathGuardError::ProtectedHomeSubdir);
        }
        if eq_ignore_ascii_case_bytes(seg2, b".ssh") || eq_ignore_ascii_case_bytes(seg2, b".gnupg")
        {
            return Err(PathGuardError::KeychainsForbidden);
        }
    }
    Ok(())
}

/// Zero-allocation canonical policy check for deletion / Trash paths.
///
/// Enforces:
/// 1. Non-empty, NUL-free, absolute path without `..` segments.
/// 2. Not equal to any of the 17 `PROTECTED_SYSTEM_ROOTS`.
/// 3. Not inside any of the 14 `FORBIDDEN_DELETION_PREFIXES`.
/// 4. Must reside under `/Users/<user>/<item>`, `/Volumes/<vol>/<item>`,
///    `/home/<user>/<item>`, `/mnt/<vol>/<item>`, `/media/.../<item>`, or `/run/media/<user>/<vol>/<item>`.
/// 5. Cannot target `$HOME` itself, top-level home dirs (`Library`/`Desktop`/`Documents`/`Downloads`/
///    `.ssh`/`.gnupg`/`.config`/`.local`), `/Users/<user>/Library/Keychains`, or `~/.local/share/keyrings`.
pub fn check_canonical_deletion_path(
    canonical: &str,
    home_canonical: Option<&str>,
) -> Result<(), PathGuardError> {
    let bytes = trim_trailing_slashes(canonical.as_bytes());
    check_raw_deletion_bytes(bytes)?;

    for &protected in PROTECTED_SYSTEM_ROOTS {
        if bytes == protected.as_bytes() {
            return Err(PathGuardError::ProtectedRoot);
        }
    }

    for &prefix in FORBIDDEN_DELETION_PREFIXES {
        if has_path_prefix_bytes(bytes, prefix.as_bytes()) {
            return Err(PathGuardError::ForbiddenPrefix);
        }
    }

    let is_run_media = has_path_prefix_bytes(bytes, b"/run/media");
    if !has_path_prefix_bytes(bytes, b"/Users")
        && !has_path_prefix_bytes(bytes, b"/Volumes")
        && !has_path_prefix_bytes(bytes, b"/home")
        && !has_path_prefix_bytes(bytes, b"/mnt")
        && !has_path_prefix_bytes(bytes, b"/media")
        && !is_run_media
    {
        return Err(PathGuardError::OutsideAllowedHierarchy);
    }

    // Extract up to 4 non-empty segments in a single flat pass (depth >= 4 requires >= 3 segments).
    let mut segs = [(0usize, 0usize); 4];
    let mut seg_count = 0usize;
    let mut i = 0usize;
    while i < bytes.len() && seg_count < 4 {
        while i < bytes.len() && bytes[i] == b'/' {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != b'/' {
            i += 1;
        }
        if i > start {
            segs[seg_count] = (start, i);
            seg_count += 1;
        }
    }

    if seg_count < 3 {
        return Err(PathGuardError::TooShallow);
    }
    if is_run_media {
        let mut j = i;
        while j < bytes.len() && bytes[j] == b'/' {
            j += 1;
        }
        if seg_count < 4 || j >= bytes.len() {
            return Err(PathGuardError::TooShallow);
        }
    }

    if let Some(home) = home_canonical {
        let home_bytes = trim_trailing_slashes(home.as_bytes());
        if !home_bytes.is_empty() {
            if bytes == home_bytes {
                return Err(PathGuardError::UserHomeRoot);
            }
            if let Some(rest) = bytes.strip_prefix(home_bytes) {
                if let Some(child) = rest.strip_prefix(b"/") {
                    for &subdir in PROTECTED_HOME_SUBDIRS {
                        if child == subdir.as_bytes() {
                            return Err(PathGuardError::ProtectedHomeSubdir);
                        }
                    }
                    for &dotdir in PROTECTED_LINUX_HOME_DOTDIRS {
                        if child == dotdir.as_bytes() {
                            return Err(PathGuardError::ProtectedHomeSubdir);
                        }
                    }
                }
            }
        }
    }

    let seg0 = &bytes[segs[0].0..segs[0].1];
    let seg2 = &bytes[segs[2].0..segs[2].1];
    let seg3 = if seg_count >= 4 {
        Some(&bytes[segs[3].0..segs[3].1])
    } else {
        None
    };

    if seg0 == b"home"
        && eq_ignore_ascii_case_bytes(seg2, b".local")
        && seg3.is_some_and(|s| eq_ignore_ascii_case_bytes(s, b"share"))
        && has_path_prefix_bytes(&bytes[segs[3].1..], b"/keyrings")
    {
        return Err(PathGuardError::KeychainsForbidden);
    }

    check_user_hierarchy_segments(seg0, seg2, seg3)
}

/// Rich-error raw-path pre-check invoked before touching filesystem metadata.
pub fn validate_raw_deletion_path(raw_path: &str) -> Result<(), String> {
    match check_raw_deletion_path(raw_path) {
        Ok(()) => {}
        Err(PathGuardError::Empty) => return Err("Path cannot be empty".to_string()),
        Err(PathGuardError::NullByte) => {
            return Err("Security Violation: Path contains null bytes".to_string())
        }
        Err(PathGuardError::NotAbsolute) => {
            return Err("Security Violation: Deletion path must be absolute".to_string())
        }
        Err(PathGuardError::ParentTraversal) => {
            return Err(
                "Security Violation: Parent directory traversal ('..') is forbidden".to_string(),
            )
        }
        Err(_) => return Err("Security Shield Blocked: Invalid deletion path".to_string()),
    }

    let trimmed = trim_trailing_slashes(raw_path.as_bytes());
    for &protected in PROTECTED_SYSTEM_ROOTS {
        if trimmed == protected.as_bytes() {
            return Err(format!(
                "Security Shield Blocked: Attempt to delete protected system root '{}'",
                raw_path
            ));
        }
    }

    Ok(())
}

/// Validate both the raw deletion path and its resolved canonical path against system/home shields.
pub fn validate_deletion_path_policy(
    raw_path: &str,
    canonical_path: &str,
    home_canonical: Option<&str>,
) -> Result<(), String> {
    validate_raw_deletion_path(raw_path)?;

    match check_canonical_deletion_path(canonical_path, home_canonical) {
        Ok(()) => Ok(()),
        Err(PathGuardError::Empty) => Err("Path cannot be empty".to_string()),
        Err(PathGuardError::NullByte) => {
            Err("Security Violation: Path contains null bytes".to_string())
        }
        Err(PathGuardError::NotAbsolute) => {
            Err("Security Violation: Deletion path must be absolute".to_string())
        }
        Err(PathGuardError::ParentTraversal) => {
            Err("Security Violation: Parent directory traversal ('..') is forbidden".to_string())
        }
        Err(PathGuardError::ProtectedRoot) => Err(format!(
            "Security Shield Blocked: Attempt to delete protected system root '{}'",
            canonical_path
        )),
        Err(PathGuardError::ForbiddenPrefix) => Err(format!(
            "Security Shield Blocked: Path '{}' is inside a protected system directory",
            canonical_path
        )),
        Err(PathGuardError::OutsideAllowedHierarchy) => Err(format!(
            "Security Shield Blocked: Deletion only permitted under user home or removable mount directories (got '{}')",
            canonical_path
        )),
        Err(PathGuardError::TooShallow) => Err(format!(
            "Security Shield Blocked: Path '{}' is too close to root or volume/home boundary",
            canonical_path
        )),
        Err(PathGuardError::UserHomeRoot) => {
            Err("Security Shield Blocked: Cannot delete entire user home directory".to_string())
        }
        Err(PathGuardError::ProtectedHomeSubdir) => Err(format!(
            "Security Shield Blocked: Cannot delete top-level user directory '{}'",
            canonical_path
        )),
        Err(PathGuardError::KeychainsForbidden) => Err(format!(
            "Security Shield Blocked: Access to user Keychains '{}' is forbidden",
            canonical_path
        )),
        Err(PathGuardError::InvalidFilename) => {
            Err("Security Shield Blocked: Invalid filename".to_string())
        }
    }
}

/// Zero-allocation policy check for recovery destination paths (raw or canonicalized).
pub fn check_recovery_dest_policy(path: &str) -> Result<(), PathGuardError> {
    let bytes = trim_trailing_slashes(path.as_bytes());
    check_raw_deletion_bytes(bytes)?;

    if bytes == b"/" || bytes == b"/Users" || bytes == b"/Volumes" {
        return Err(PathGuardError::ProtectedRoot);
    }

    for &prefix in FORBIDDEN_RECOVERY_DEST_PREFIXES {
        if has_path_prefix_bytes(bytes, prefix.as_bytes()) {
            return Err(PathGuardError::ForbiddenPrefix);
        }
    }

    Ok(())
}

/// Rich-error wrapper around [`check_recovery_dest_policy`].
pub fn validate_recovery_dest_policy(path: &str) -> Result<(), String> {
    match check_recovery_dest_policy(path) {
        Ok(()) => Ok(()),
        Err(PathGuardError::NullByte) => {
            Err("Security Violation: Destination path contains null bytes".to_string())
        }
        Err(PathGuardError::Empty) => {
            Err("Security Violation: Destination directory cannot be empty".to_string())
        }
        Err(PathGuardError::NotAbsolute) => {
            Err("Security Violation: Recovery destination must be an absolute path".to_string())
        }
        Err(PathGuardError::ParentTraversal) => {
            Err("Security Violation: Destination path cannot contain '..' traversal".to_string())
        }
        Err(PathGuardError::ProtectedRoot) => Err(format!(
            "Security Violation: Recovery destination '{}' cannot be a system root or top-level container.",
            path
        )),
        Err(PathGuardError::ForbiddenPrefix) => Err(format!(
            "Security Violation: Recovery destination '{}' cannot reside in a protected system directory.",
            path
        )),
        Err(_) => Err(format!(
            "Security Violation: Recovery destination '{}' is blocked.",
            path
        )),
    }
}

/// Pure byte-slice filename sanitizer returning `(start, end)` bounds into `bytes`.
///
/// Invariant: any `Ok((start, end))` slice is non-empty, not `.` or `..`,
/// and contains zero `\0`, `/`, or `\` characters.
pub fn sanitize_recovery_filename_bounds(bytes: &[u8]) -> Result<(usize, usize), PathGuardError> {
    if bytes.contains(&0) {
        return Err(PathGuardError::NullByte);
    }
    let mut start = 0usize;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    while end > start && (bytes[end - 1] == b'/' || bytes[end - 1] == b'\\') {
        end -= 1;
    }
    if start >= end {
        return Err(PathGuardError::InvalidFilename);
    }

    let trimmed = &bytes[start..end];
    let mut last_sep: Option<usize> = None;
    for (idx, &b) in trimmed.iter().enumerate() {
        if b == b'/' || b == b'\\' {
            last_sep = Some(idx);
        }
    }
    let leaf_offset = last_sep.map_or(0, |idx| idx + 1);
    let leaf = &trimmed[leaf_offset..];
    if leaf.is_empty() || leaf == b"." || leaf == b".." {
        return Err(PathGuardError::InvalidFilename);
    }

    Ok((start + leaf_offset, end))
}

/// Zero-allocation slice extractor returning the sanitized flat recovery filename.
pub fn sanitize_recovery_filename_slice(raw: &str) -> Result<&str, PathGuardError> {
    if raw.contains('\0') {
        return Err(PathGuardError::NullByte);
    }
    let trimmed = raw.trim();
    let (start, end) = sanitize_recovery_filename_bounds(trimmed.as_bytes())?;
    Ok(&trimmed[start..end])
}

/// Sanitize a user- or artifact-supplied recovery filename into a safe flat filename.
pub fn sanitize_recovery_filename(raw_name: &str) -> Result<String, String> {
    match sanitize_recovery_filename_slice(raw_name) {
        Ok(leaf) => Ok(leaf.to_string()),
        Err(PathGuardError::NullByte) => Err("Target filename contains null byte".to_string()),
        Err(_) => Err(format!("Invalid target filename '{}'", raw_name)),
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(7)]
    fn proof_raw_deletion_path_blocks_nul_relative_and_traversal() {
        let bytes: [u8; 5] = kani::any();
        let res = check_raw_deletion_bytes(&bytes);
        if res.is_ok() {
            assert!(bytes[0] == b'/');
            let mut idx = 0usize;
            let mut seg_start = 1usize;
            while idx < bytes.len() {
                assert!(bytes[idx] != 0);
                if bytes[idx] == b'/' {
                    if idx >= seg_start && idx - seg_start == 2 {
                        assert!(!(bytes[seg_start] == b'.' && bytes[seg_start + 1] == b'.'));
                    }
                    seg_start = idx + 1;
                }
                idx += 1;
            }
            if bytes.len() - seg_start == 2 {
                assert!(!(bytes[seg_start] == b'.' && bytes[seg_start + 1] == b'.'));
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(20)]
    fn proof_canonical_deletion_blocks_system_prefix_for_any_child() {
        let mut buf = *b"/System/xx";
        let b1: u8 = kani::any();
        let b2: u8 = kani::any();
        kani::assume(b1 < 128 && b2 < 128);
        buf[8] = b1;
        buf[9] = b2;
        let path = core::str::from_utf8(&buf).unwrap();
        assert!(check_canonical_deletion_path(path, None).is_err());
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn proof_user_hierarchy_blocks_all_case_variants_of_keychains() {
        let mut lib = *b"Library";
        for idx in 0..lib.len() {
            if kani::any() {
                lib[idx] |= 0x20;
            }
        }
        let mut kc = *b"Keychains";
        for idx in 0..kc.len() {
            if kani::any() {
                kc[idx] |= 0x20;
            }
        }
        assert_eq!(
            check_user_hierarchy_segments(b"Users", &lib, Some(&kc)),
            Err(PathGuardError::KeychainsForbidden)
        );
        assert!(check_user_hierarchy_segments(b"Users", b"Desktop", None).is_err());
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn proof_sanitize_recovery_filename_safe() {
        let bytes: [u8; 4] = kani::any();
        if let Ok((start, end)) = sanitize_recovery_filename_bounds(&bytes) {
            let leaf = &bytes[start..end];
            assert!(!leaf.is_empty());
            assert!(leaf != b".");
            assert!(leaf != b"..");
            assert!(!leaf.contains(&0));
            assert!(!leaf.contains(&b'/'));
            assert!(!leaf.contains(&b'\\'));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_protected_roots_and_prefixes_rejected() {
        for &root in PROTECTED_SYSTEM_ROOTS {
            assert!(check_canonical_deletion_path(root, None).is_err());
        }
        assert!(check_canonical_deletion_path("/System/Library/Extensions", None).is_err());
        assert!(check_canonical_deletion_path("/private/etc/passwd", None).is_err());
        assert!(check_canonical_deletion_path("/Volumes/USB", None).is_err());
        assert!(check_canonical_deletion_path("/Volumes//USB/", None).is_err());
        assert!(check_canonical_deletion_path("/Users/demo", Some("/Users/demo")).is_err());
        assert!(check_canonical_deletion_path("/Users/demo/", Some("/Users/demo/")).is_err());
        assert!(check_canonical_deletion_path("/Users/demo/ok.txt", Some("")).is_ok());

        // Exercise raw lexical traversal, relative paths, NUL bytes, and wrapper APIs directly
        assert!(validate_raw_deletion_path("").is_err());
        assert!(validate_raw_deletion_path("relative/path").is_err());
        assert!(validate_raw_deletion_path("/Users/demo/\0file").is_err());
        assert!(validate_raw_deletion_path("/Users/demo/../etc/passwd").is_err());
        assert!(validate_raw_deletion_path("/..").is_err());
        assert!(validate_raw_deletion_path("/Users/demo/..").is_err());
        assert!(validate_raw_deletion_path("/").is_err());
        assert!(validate_raw_deletion_path("///").is_err());
        assert!(validate_raw_deletion_path("/System").is_err());
        assert!(validate_deletion_path_policy("/", "/mnt/vol/file", None).is_err());
        assert!(validate_deletion_path_policy("/System", "/mnt/vol/file", None).is_err());
        assert!(validate_raw_deletion_path("/Users/demo/.a/ok").is_ok());
        assert!(validate_raw_deletion_path("/Users/demo/a.b/ok").is_ok());
        assert!(validate_raw_deletion_path("/Users/demo/foo.").is_ok());
        assert!(validate_raw_deletion_path("/Users/.x").is_ok());
        assert!(
            check_canonical_deletion_path("/Volumes/USB/MyHome", Some("/Volumes/USB/MyHome"))
                .is_err()
        );
        assert!(check_canonical_deletion_path("/home/alice/.config", None).is_err());
        assert!(check_canonical_deletion_path("/home/alice/Desktop", None).is_err());
        assert!(validate_raw_deletion_path("/Users/demo/..hidden").is_ok());
        assert!(validate_raw_deletion_path("/Users/demo/a..b").is_ok());

        assert!(
            validate_deletion_path_policy("/Users/demo/../etc/passwd", "/etc/passwd", None)
                .is_err()
        );
        assert!(validate_deletion_path_policy(
            "/Users/demo/Documents",
            "/Users/demo/Documents",
            Some("/Users/demo")
        )
        .is_err());
        assert!(validate_deletion_path_policy(
            "/Volumes/USB/DCIM/a.jpg",
            "/Volumes/USB/DCIM/a.jpg",
            None
        )
        .is_ok());
    }

    #[test]
    fn test_protected_home_and_keychains_case_insensitive() {
        for &sub in PROTECTED_HOME_SUBDIRS {
            let p = format!("/Users/demo/{}", sub);
            assert!(check_canonical_deletion_path(&p, Some("/Users/demo")).is_err());
        }
        assert!(check_canonical_deletion_path("/Users/demo/library/keychains", None).is_err());
        assert!(check_canonical_deletion_path(
            "/Users/demo/Library/Keychains/login.keychain-db",
            None
        )
        .is_err());
        assert!(check_canonical_deletion_path(
            "/Users/demo/Library/Caches/com.example.app",
            Some("/Users/demo")
        )
        .is_ok());
        assert!(check_canonical_deletion_path("/Volumes/CAM_SD/DCIM/IMG_0001.JPG", None).is_ok());
    }

    #[test]
    fn test_linux_deletion_and_credential_guards() {
        for forbidden in [
            "/boot/vmlinuz",
            "/proc/1/mem",
            "/sys/class/block",
            "/root/.bashrc",
            "/lib/systemd",
            "/lib64/ld-linux-x86-64.so.2",
            "/srv/www",
            "/run/systemd/private",
            "/media",
            "/media/demo",
            "/run/media",
            "/run/media/demo",
            "/run/media/demo/SDCARD",
            "/mnt/usb",
            "/home",
            "/home/demo",
            "/home/demo/Desktop",
            "/home/demo/Documents",
            "/home/demo/Downloads",
            "/home/demo/.ssh",
            "/home/demo/.ssh/id_ed25519",
            "/home/demo/.gnupg/secring.gpg",
            "/home/demo/.config",
            "/home/demo/.local",
            "/home/demo/.local/share/keyrings/login.keyring",
        ] {
            assert!(
                check_canonical_deletion_path(forbidden, Some("/home/demo")).is_err(),
                "expected '{}' to be blocked",
                forbidden
            );
        }

        assert!(check_canonical_deletion_path(
            "/home/demo/Downloads/old_iso.iso",
            Some("/home/demo")
        )
        .is_ok());
        assert!(
            check_canonical_deletion_path("/home/demo/.local/share/app", Some("/home/demo"))
                .is_ok()
        );
        assert!(
            check_canonical_deletion_path("/home/demo/.config/app", Some("/home/demo")).is_ok()
        );
        assert!(check_canonical_deletion_path(
            "/run/media/demo/SDCARD/DCIM/IMG_0001.JPG",
            Some("/home/demo")
        )
        .is_ok());
        assert!(
            check_canonical_deletion_path("/run/media/demo/SDCARD///", Some("/home/demo")).is_err()
        );
        assert!(check_canonical_deletion_path(
            "/run/media///demo//SDCARD/file",
            Some("/home/demo")
        )
        .is_ok());
        assert!(check_canonical_deletion_path("/mnt/usb/DCIM/.DS_Store", None).is_ok());
    }

    #[test]
    fn test_recovery_dest_and_filename_guards() {
        for &root in ["/", "/Users", "/Volumes"].iter() {
            assert!(validate_recovery_dest_policy(root).is_err());
        }
        for &pfx in FORBIDDEN_RECOVERY_DEST_PREFIXES {
            assert!(check_recovery_dest_policy(pfx).is_err());
            assert!(validate_recovery_dest_policy(pfx).is_err());
        }
        assert!(validate_recovery_dest_policy("/Users/demo/Recovered").is_ok());
        assert_eq!(
            sanitize_recovery_filename("../../evil.jpg").unwrap(),
            "evil.jpg"
        );
        assert_eq!(
            sanitize_recovery_filename_bounds(b"  foo\\bar.jpg/\\  ")
                .map(|(s, e)| &b"  foo\\bar.jpg/\\  "[s..e]),
            Ok(&b"bar.jpg"[..])
        );
        assert!(sanitize_recovery_filename_bounds(b"   ").is_err());
        assert!(sanitize_recovery_filename("").is_err());
        assert!(sanitize_recovery_filename(".").is_err());
        assert!(sanitize_recovery_filename("..").is_err());
        assert!(sanitize_recovery_filename("foo/..").is_err());
        assert!(sanitize_recovery_filename("a\0b").is_err());
    }

    proptest! {
        #[test]
        fn prop_deletion_path_never_panics_and_blocks_traversal(raw in ".*") {
            let res = check_raw_deletion_path(&raw);
            if raw.is_empty() || raw.contains('\0') || !raw.starts_with('/') || raw.split('/').any(|s| s == "..") {
                prop_assert!(res.is_err());
            } else {
                prop_assert!(res.is_ok());
            }
        }

        #[test]
        fn prop_sanitize_recovery_filename_always_flat(raw in ".*") {
            if let Ok(clean) = sanitize_recovery_filename(&raw) {
                prop_assert!(!clean.is_empty());
                prop_assert_ne!(clean.as_str(), ".");
                prop_assert_ne!(clean.as_str(), "..");
                prop_assert!(!clean.contains('/'));
                prop_assert!(!clean.contains('\\'));
                prop_assert!(!clean.contains('\0'));
            }
        }
    }
}
