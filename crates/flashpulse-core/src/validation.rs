//! Pure, zero-OS-side-effect security validators and plist parsers.

use std::collections::BTreeSet;
use std::net::IpAddr;

/// Zero-allocation byte-scanner for Time Machine local snapshot identifiers:
/// `\A(?:com\.apple\.TimeMachine\.)?\d{4}-\d{2}-\d{2}-\d{6}(?:\.local)?\z`.
pub fn check_tm_snapshot_bytes(bytes: &[u8]) -> bool {
    let mut slice = bytes;
    if let Some(rest) = slice.strip_prefix(b"com.apple.TimeMachine.") {
        slice = rest;
    }
    if let Some(rest) = slice.strip_suffix(b".local") {
        slice = rest;
    }
    if slice.len() != 17 {
        return false;
    }
    // Format: YYYY-MM-DD-HHMMSS
    slice[0].is_ascii_digit()
        && slice[1].is_ascii_digit()
        && slice[2].is_ascii_digit()
        && slice[3].is_ascii_digit()
        && slice[4] == b'-'
        && slice[5].is_ascii_digit()
        && slice[6].is_ascii_digit()
        && slice[7] == b'-'
        && slice[8].is_ascii_digit()
        && slice[9].is_ascii_digit()
        && slice[10] == b'-'
        && slice[11].is_ascii_digit()
        && slice[12].is_ascii_digit()
        && slice[13].is_ascii_digit()
        && slice[14].is_ascii_digit()
        && slice[15].is_ascii_digit()
        && slice[16].is_ascii_digit()
}

/// Zero-allocation byte-scanner for BSD whole disks & partitions: `\A/dev/disk[0-9]+(?:s[0-9]+)?\z`.
pub fn check_bsd_device_bytes(bytes: &[u8]) -> bool {
    let prefix = b"/dev/disk";
    if !bytes.starts_with(prefix) {
        return false;
    }
    let mut i = prefix.len();
    let disk_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == disk_start {
        return false;
    }
    if i == bytes.len() {
        return true;
    }
    if bytes[i] != b's' {
        return false;
    }
    i += 1;
    let slice_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    i > slice_start && i == bytes.len()
}

/// Zero-allocation byte-scanner for non-disk0 BSD partitions: `\A/dev/disk[0-9]+s[0-9]+\z`
/// where the disk index contains at least one non-`'0'` digit (rejecting `disk0`, `disk00`, etc.).
pub fn check_bsd_partition_bytes(bytes: &[u8]) -> bool {
    let prefix = b"/dev/disk";
    if !bytes.starts_with(prefix) {
        return false;
    }
    let mut i = prefix.len();
    let disk_start = i;
    let mut all_zero = true;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        if bytes[i] != b'0' {
            all_zero = false;
        }
        i += 1;
    }
    if i == disk_start || all_zero {
        return false;
    }
    if i >= bytes.len() || bytes[i] != b's' {
        return false;
    }
    i += 1;
    let slice_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    i > slice_start && i == bytes.len()
}

#[inline]
fn is_bsd_partition_syntax_only(bytes: &[u8]) -> bool {
    check_bsd_device_bytes(bytes)
        && bytes
            .get(b"/dev/disk".len()..)
            .is_some_and(|r| r.contains(&b's'))
}

/// Validate that a device node strictly matches `\A/dev/disk[0-9]+(?:s[0-9]+)?\z`.
pub fn validate_bsd_device(dev: &str) -> Result<String, String> {
    if dev.is_empty() {
        return Err("Device identifier cannot be empty".to_string());
    }

    if !check_bsd_device_bytes(dev.as_bytes()) {
        return Err(format!(
            "Security Violation: '{}' does not match strict BSD device pattern ^/dev/disk[0-9]+(s[0-9]+)?$",
            dev
        ));
    }

    Ok(dev.to_string())
}

/// Validate that a device node is a non-disk0 BSD partition (`\A/dev/disk[0-9]+s[0-9]+\z`).
/// Explicitly rejects `/dev/disk0`, `/dev/disk0s*` (including leading-zero variants like `disk00s1`),
/// whole disks, traversal, and metacharacters.
pub fn validate_bsd_partition(dev: &str) -> Result<String, String> {
    if dev.is_empty() {
        return Err("Device partition identifier cannot be empty".to_string());
    }

    let bytes = dev.as_bytes();
    if !is_bsd_partition_syntax_only(bytes) {
        return Err(format!(
            "Security Violation: '{}' does not match strict BSD partition pattern ^/dev/disk[0-9]+s[0-9]+$",
            dev
        ));
    }

    if !check_bsd_partition_bytes(bytes) {
        return Err(format!(
            "Security Violation: Partition '{}' targets primary internal boot disk0",
            dev
        ));
    }

    Ok(dev.to_string())
}

#[inline]
fn scan_digits(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    i
}

#[inline]
fn parse_linux_sd_tail(bytes: &[u8], after_prefix: usize) -> (bool, bool) {
    let mut i = after_prefix;
    let letter_start = i;
    while i < bytes.len() && bytes[i].is_ascii_lowercase() && (i - letter_start) < 4 {
        i += 1;
    }
    let letters = i - letter_start;
    if letters == 0 {
        return (false, false);
    }
    if i == bytes.len() {
        return (true, false);
    }
    // Reject >4 letters if the 5th byte is another lowercase letter
    if bytes[i].is_ascii_lowercase() {
        return (false, false);
    }
    let part_start = i;
    let end = scan_digits(bytes, part_start);
    if end > part_start && end == bytes.len() {
        (true, true)
    } else {
        (false, false)
    }
}

#[inline]
fn parse_linux_indexed_tail(bytes: &[u8], after_prefix: usize) -> (bool, bool) {
    let i = scan_digits(bytes, after_prefix);
    if i == after_prefix {
        return (false, false);
    }
    if i == bytes.len() {
        return (true, false);
    }
    if bytes[i] != b'p' {
        return (false, false);
    }
    let part_start = i + 1;
    let end = scan_digits(bytes, part_start);
    if end > part_start && end == bytes.len() {
        (true, true)
    } else {
        (false, false)
    }
}

#[inline]
fn parse_linux_nvme_tail(bytes: &[u8], after_prefix: usize) -> (bool, bool) {
    let ctrl_end = scan_digits(bytes, after_prefix);
    if ctrl_end == after_prefix || ctrl_end >= bytes.len() || bytes[ctrl_end] != b'n' {
        return (false, false);
    }
    parse_linux_indexed_tail(bytes, ctrl_end + 1)
}

#[inline]
fn classify_linux_device_bytes(bytes: &[u8]) -> (bool, bool) {
    if bytes.starts_with(b"/dev/sd") {
        parse_linux_sd_tail(bytes, b"/dev/sd".len())
    } else if bytes.starts_with(b"/dev/mmcblk") {
        parse_linux_indexed_tail(bytes, b"/dev/mmcblk".len())
    } else if bytes.starts_with(b"/dev/nvme") {
        parse_linux_nvme_tail(bytes, b"/dev/nvme".len())
    } else {
        (false, false)
    }
}

/// Zero-allocation byte-scanner for Linux physical block disks & partitions:
/// `/dev/sd[a-z]{1,4}[0-9]*`, `/dev/mmcblk[0-9]+(p[0-9]+)?`, or `/dev/nvme[0-9]+n[0-9]+(p[0-9]+)?`.
pub fn check_linux_block_device_bytes(bytes: &[u8]) -> bool {
    classify_linux_device_bytes(bytes).0
}

/// Zero-allocation byte-scanner strictly for Linux removable/NVMe partitions:
/// `/dev/sd[a-z]{1,4}[0-9]+`, `/dev/mmcblk[0-9]+p[0-9]+`, or `/dev/nvme[0-9]+n[0-9]+p[0-9]+`.
/// Rejects whole disks, `/dev/loop*`, `/dev/dm-*`, `/dev/md*`, traversal, and metacharacters.
pub fn check_linux_partition_bytes(bytes: &[u8]) -> bool {
    let (valid_dev, has_part) = classify_linux_device_bytes(bytes);
    valid_dev && has_part
}

/// Validate a Linux block device node (whole disk or partition).
pub fn validate_linux_block_device(dev: &str) -> Result<String, String> {
    if dev.is_empty() {
        return Err("Device identifier cannot be empty".to_string());
    }
    if !check_linux_block_device_bytes(dev.as_bytes()) {
        return Err(format!(
            "Security Violation: '{}' does not match strict Linux block device pattern (/dev/sd*, /dev/mmcblk*, /dev/nvme*)",
            dev
        ));
    }
    Ok(dev.to_string())
}

/// Validate a Linux partition device node (`/dev/sd*N`, `/dev/mmcblk*pN`, `/dev/nvme*n*pN`).
pub fn validate_linux_partition(dev: &str) -> Result<String, String> {
    if dev.is_empty() {
        return Err("Device partition identifier cannot be empty".to_string());
    }
    if !check_linux_partition_bytes(dev.as_bytes()) {
        return Err(format!(
            "Security Violation: '{}' is not a valid Linux partition device node",
            dev
        ));
    }
    Ok(dev.to_string())
}

/// Strip a Linux partition suffix to its whole-disk short identifier
/// (e.g. `"/dev/sdb1"` -> `"sdb"`, `"/dev/mmcblk0p1"` -> `"mmcblk0"`,
/// `"/dev/nvme1n1p2"` -> `"nvme1n1"`).
pub fn strip_linux_partition_to_whole_disk(dev_id: &str) -> String {
    let trimmed = dev_id.trim().trim_start_matches("/dev/");
    if let Some(after_sd) = trimmed.strip_prefix("sd") {
        let letters_len = after_sd
            .bytes()
            .take_while(|b| b.is_ascii_lowercase())
            .count();
        let rest = &after_sd[letters_len..];
        if letters_len > 0 && !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return trimmed[..2 + letters_len].to_string();
        }
    } else if let Some(rest) = trimmed.strip_prefix("mmcblk") {
        if let Some(p_pos) = rest.find('p') {
            let disk_idx = &rest[..p_pos];
            let part_idx = &rest[p_pos + 1..];
            if !disk_idx.is_empty()
                && disk_idx.bytes().all(|b| b.is_ascii_digit())
                && !part_idx.is_empty()
                && part_idx.bytes().all(|b| b.is_ascii_digit())
            {
                return format!("mmcblk{}", disk_idx);
            }
        }
    } else if let Some(rest) = trimmed.strip_prefix("nvme") {
        if let Some(n_pos) = rest.find('n') {
            let ctrl = &rest[..n_pos];
            let after_n = &rest[n_pos + 1..];
            if let Some(p_pos) = after_n.find('p') {
                let ns = &after_n[..p_pos];
                let part = &after_n[p_pos + 1..];
                if !ctrl.is_empty()
                    && ctrl.bytes().all(|b| b.is_ascii_digit())
                    && !ns.is_empty()
                    && ns.bytes().all(|b| b.is_ascii_digit())
                    && !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
                {
                    return format!("nvme{}n{}", ctrl, ns);
                }
            }
        }
    }
    trimmed.to_string()
}

fn sanitize_volume_label_buf(bytes: &[u8]) -> ([u8; 11], usize) {
    let mut buf = [0u8; 11];
    let mut len = 0usize;
    for &b in bytes {
        let up = b.to_ascii_uppercase();
        if matches!(up, b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-') {
            buf[len] = up;
            len += 1;
            if len == 11 {
                break;
            }
        }
    }

    if len == 0 {
        (*b"UNTITLED\0\0\0", 8)
    } else {
        (buf, len)
    }
}

/// Sanitize a volume label for FAT/ExFAT filesystem specifications.
///
/// Invariant: output length is ALWAYS in `1..=11` and every byte is strictly
/// ASCII uppercase in `[A-Z0-9_-]`. Empty/all-illegal inputs fall back to `"UNTITLED"`.
pub fn sanitize_volume_label(label: &str) -> String {
    let (buf, len) = sanitize_volume_label_buf(label.as_bytes());
    String::from_utf8(buf[..len].to_vec()).expect("ASCII volume label")
}

/// Validate a Time Machine local snapshot identifier against strict date/prefix grammar.
pub fn validate_tm_snapshot_name(name: &str) -> Result<&str, String> {
    if !check_tm_snapshot_bytes(name.as_bytes()) {
        return Err(format!(
            "Security Violation: Invalid Time Machine snapshot identifier '{}'",
            name
        ));
    }
    Ok(name)
}

/// Validate an API key against header/config/CLI injection characters (`\r`, `\n`, `\0`, `"`)
/// and reject blank inputs.
pub fn validate_api_key(key: &str) -> Result<&str, String> {
    if key.chars().any(|c| matches!(c, '\r' | '\n' | '\0' | '"')) {
        return Err(
            "Security Violation: API key contains forbidden control or quote characters"
                .to_string(),
        );
    }
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err("API key cannot be blank".to_string());
    }
    Ok(trimmed)
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xC0) == 64) // CGNAT 100.64.0.0/10
        }
        IpAddr::V6(v6) => {
            if let Some(mapped_v4) = v6.to_ipv4_mapped() {
                return is_forbidden_ip(IpAddr::V4(mapped_v4));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // fc00::/7 ULA
                || (seg0 & 0xffc0) == 0xfe80 // fe80::/10 link-local
        }
    }
}

/// Validate a custom BYOK HTTPS endpoint URL (HTTPS-only, no userinfo, no control chars,
/// and SSRF-hardened against localhost and private/link-local/loopback IPv4/IPv6 ranges).
pub fn validate_https_endpoint(url: &str) -> Result<String, String> {
    if url
        .chars()
        .any(|c| c.is_control() || matches!(c, '"' | '\''))
    {
        return Err("Endpoint URL contains forbidden characters".to_string());
    }
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Endpoint URL cannot be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_whitespace()) {
        return Err("Endpoint URL must not contain whitespace".to_string());
    }
    if !trimmed.starts_with("https://") {
        return Err("Endpoint URL must start with https://".to_string());
    }

    let after_scheme = &trimmed["https://".len()..];
    let authority = after_scheme
        .split(&['/', '?', '#'][..])
        .next()
        .unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Endpoint URL must contain a valid HTTPS host without credentials".to_string());
    }

    let (host_raw, port_opt) = if authority.starts_with('[') {
        let end_bracket = authority
            .find(']')
            .ok_or_else(|| "Malformed IPv6 host in endpoint URL".to_string())?;
        let after_bracket = &authority[end_bracket + 1..];
        let port = if after_bracket.is_empty() {
            None
        } else if let Some(p) = after_bracket.strip_prefix(':') {
            Some(p)
        } else {
            return Err("Malformed port after IPv6 host in endpoint URL".to_string());
        };
        (&authority[..=end_bracket], port)
    } else if let Some((h, p)) = authority.split_once(':') {
        (h, Some(p))
    } else {
        (authority, None)
    };

    if let Some(port_str) = port_opt {
        if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Malformed port in endpoint URL".to_string());
        }
        let port: u16 = port_str
            .parse()
            .map_err(|_| "Port out of range in endpoint URL".to_string())?;
        if port == 0 {
            return Err("Port 0 is not permitted in endpoint URL".to_string());
        }
    }

    if host_raw.is_empty() {
        return Err("Endpoint URL host cannot be empty".to_string());
    }

    let host_lower = host_raw.to_ascii_lowercase();
    let host_norm = host_lower.trim_end_matches('.');
    if host_norm.is_empty()
        || host_norm == "localhost"
        || host_norm.ends_with(".localhost")
        || host_norm.ends_with(".local")
        || host_norm == "[::1]"
        || host_norm == "[::]"
        || host_norm.starts_with("[fe80:")
        || host_norm.starts_with("[fc")
        || host_norm.starts_with("[fd")
        || host_norm.starts_with("127.")
        || host_norm == "0.0.0.0"
        || host_norm.starts_with("169.254.")
        || host_norm.starts_with("10.")
        || host_norm.starts_with("192.168.")
    {
        return Err(format!(
            "Security Violation: Endpoint host '{}' is blocked by SSRF protection",
            host_raw
        ));
    }

    let ip_candidate = host_norm.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = ip_candidate.parse::<IpAddr>() {
        if is_forbidden_ip(ip) {
            return Err(format!(
                "Security Violation: Private or loopback IP '{}' is blocked by SSRF protection",
                host_raw
            ));
        }
    }

    Ok(trimmed.to_string())
}

fn validate_cluster_size_kb_value(kb: u32) -> Option<u32> {
    let clamped = kb.clamp(16, 4096);
    if clamped.is_power_of_two() {
        Some(clamped)
    } else {
        None
    }
}

/// Clamp and validate ExFAT cluster size in KB (power-of-two in `16..=4096`).
pub fn validate_cluster_size_kb(kb: u32) -> Result<u32, String> {
    validate_cluster_size_kb_value(kb).ok_or_else(|| {
        format!(
            "Invalid ExFAT cluster size {} KB: must be a power of two between 16 KB and 4096 KB",
            kb
        )
    })
}

/// Strip a BSD partition or APFS snapshot suffix (e.g. `"disk0s2"`, `"/dev/disk0s2"`,
/// or `"disk3s1s1"` -> `"disk0"` / `"disk3"`).
pub fn strip_partition_to_whole_disk(dev_id: &str) -> String {
    let trimmed = dev_id.trim().trim_start_matches("/dev/");
    if let Some(rest) = trimmed.strip_prefix("disk") {
        if let Some(s_pos) = rest.find('s') {
            let whole_digits = &rest[..s_pos];
            let suffix = &rest[s_pos + 1..];
            let valid_suffix = !suffix.is_empty()
                && suffix
                    .split('s')
                    .all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()));
            if !whole_digits.is_empty()
                && whole_digits.bytes().all(|b| b.is_ascii_digit())
                && valid_suffix
            {
                return format!("disk{}", whole_digits);
            }
        }
    }
    trimmed.to_string()
}

/// Extract deduplicated whole-disk identifiers (e.g. `["disk0", "disk3"]`) from a
/// `diskutil info -plist` dictionary by resolving `ParentWholeDisk`, `DeviceIdentifier`,
/// and `APFSPhysicalStores`.
pub fn extract_apfs_backing_whole_disks_from_dict(dict: &plist::Dictionary) -> Vec<String> {
    let mut disks = BTreeSet::new();

    if let Some(parent) = dict.get("ParentWholeDisk").and_then(|v| v.as_string()) {
        let whole = strip_partition_to_whole_disk(parent);
        if !whole.is_empty() {
            disks.insert(whole);
        }
    }

    if let Some(dev_id) = dict.get("DeviceIdentifier").and_then(|v| v.as_string()) {
        let whole = strip_partition_to_whole_disk(dev_id);
        if !whole.is_empty() {
            disks.insert(whole);
        }
    }

    if let Some(stores) = dict.get("APFSPhysicalStores").and_then(|v| v.as_array()) {
        for store in stores {
            if let Some(store_dict) = store.as_dictionary() {
                for key in ["APFSPhysicalStore", "DeviceIdentifier"] {
                    if let Some(id) = store_dict.get(key).and_then(|v| v.as_string()) {
                        let whole = strip_partition_to_whole_disk(id);
                        if !whole.is_empty() {
                            disks.insert(whole);
                        }
                    }
                }
            } else if let Some(id) = store.as_string() {
                let whole = strip_partition_to_whole_disk(id);
                if !whole.is_empty() {
                    disks.insert(whole);
                }
            }
        }
    }

    disks.into_iter().collect()
}

/// Parse raw XML or binary plist bytes from `diskutil info -plist` and resolve all
/// referenced whole-disk identifiers (`ParentWholeDisk`, `DeviceIdentifier`, and
/// `APFSPhysicalStores`). Returns an empty `Vec` on malformed or non-dictionary input.
pub fn extract_apfs_backing_whole_disks(plist_bytes: &[u8]) -> Vec<String> {
    if plist_bytes.is_empty() {
        return Vec::new();
    }
    let Ok(val) = plist::from_bytes::<plist::Value>(plist_bytes) else {
        return Vec::new();
    };
    let Some(dict) = val.as_dictionary() else {
        return Vec::new();
    };
    extract_apfs_backing_whole_disks_from_dict(dict)
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_validate_cluster_size_kb() {
        let kb: u32 = kani::any();
        match validate_cluster_size_kb_value(kb) {
            Some(res) => {
                assert!((16..=4096).contains(&res));
                assert!(res.is_power_of_two());
            }
            None => {
                let clamped = kb.clamp(16, 4096);
                assert!(!clamped.is_power_of_two());
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn proof_sanitize_volume_label() {
        let bytes: [u8; 8] = kani::any();
        let (buf, len) = sanitize_volume_label_buf(&bytes);
        assert!((1..=11).contains(&len));
        for &b in &buf[..len] {
            assert!(matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-'));
        }
    }

    #[kani::proof]
    #[kani::unwind(18)]
    fn proof_validate_bsd_partition_byte_scanner() {
        // 1. Arbitrary 8-byte inputs lacking `/dev/disk` prefix must always fail.
        let raw: [u8; 8] = kani::any();
        assert!(!check_bsd_partition_bytes(&raw));

        // 2. `/dev/disk` + up to 5 symbolic bytes (covers disk0, disk00s1, disk4s1, `;`, `..`, `\0`).
        let mut buf = [0u8; 14];
        buf[..9].copy_from_slice(b"/dev/disk");
        buf[9] = kani::any();
        buf[10] = kani::any();
        buf[11] = kani::any();
        buf[12] = kani::any();
        buf[13] = kani::any();
        let len: usize = kani::any();
        kani::assume(len >= 9 && len <= 14);
        let slice = &buf[..len];

        if check_bsd_partition_bytes(slice) {
            let suffix = &slice[9..];
            let s_pos = suffix.iter().position(|&b| b == b's').unwrap();
            let disk_digits = &suffix[..s_pos];
            let part_digits = &suffix[s_pos + 1..];
            assert!(!disk_digits.is_empty());
            assert!(!part_digits.is_empty());
            assert!(disk_digits.iter().any(|&b| b != b'0'));
            assert!(disk_digits.iter().all(|b| b.is_ascii_digit()));
            assert!(part_digits.iter().all(|b| b.is_ascii_digit()));
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn proof_validate_linux_partition_sd_byte_scanner() {
        let raw: [u8; 8] = kani::any();
        assert!(!check_linux_partition_bytes(&raw));

        let mut buf = [0u8; 11];
        buf[..7].copy_from_slice(b"/dev/sd");
        buf[7] = kani::any();
        buf[8] = kani::any();
        buf[9] = kani::any();
        buf[10] = kani::any();
        let len: usize = kani::any();
        kani::assume(len >= 7 && len <= 11);
        let slice = &buf[..len];

        if check_linux_partition_bytes(slice) {
            assert!(check_linux_block_device_bytes(slice));
            assert!(slice[7].is_ascii_lowercase());
            assert!(slice[len - 1].is_ascii_digit());
            assert!(!slice.contains(&0));
            assert!(!slice.contains(&b'.'));
            assert!(!slice.contains(&b';'));
        }
    }

    #[kani::proof]
    #[kani::unwind(20)]
    fn proof_validate_linux_partition_mmc_nvme_byte_scanner() {
        let mut mmc = [0u8; 15];
        mmc[..11].copy_from_slice(b"/dev/mmcblk");
        mmc[11] = kani::any();
        mmc[12] = kani::any();
        mmc[13] = kani::any();
        mmc[14] = kani::any();
        let mmc_len: usize = kani::any();
        kani::assume(mmc_len >= 11 && mmc_len <= 15);
        let mmc_slice = &mmc[..mmc_len];
        if check_linux_partition_bytes(mmc_slice) {
            assert!(check_linux_block_device_bytes(mmc_slice));
            assert!(mmc_slice[11].is_ascii_digit());
            assert!(mmc_slice[mmc_len - 1].is_ascii_digit());
            assert!(mmc_slice[11..].contains(&b'p'));
        }

        let mut nvme = [0u8; 15];
        nvme[..9].copy_from_slice(b"/dev/nvme");
        nvme[9] = kani::any();
        nvme[10] = kani::any();
        nvme[11] = kani::any();
        nvme[12] = kani::any();
        nvme[13] = kani::any();
        nvme[14] = kani::any();
        let nvme_len: usize = kani::any();
        kani::assume(nvme_len >= 9 && nvme_len <= 15);
        let nvme_slice = &nvme[..nvme_len];
        if check_linux_partition_bytes(nvme_slice) {
            assert!(check_linux_block_device_bytes(nvme_slice));
            assert!(nvme_slice[9].is_ascii_digit());
            assert!(nvme_slice[nvme_len - 1].is_ascii_digit());
            assert!(nvme_slice[9..].contains(&b'n'));
            assert!(nvme_slice[9..].contains(&b'p'));
        }
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn proof_validate_tm_snapshot_byte_scanner() {
        let buf: [u8; 46] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= 46);
        let slice = &buf[..len];

        if check_tm_snapshot_bytes(slice) {
            assert!(len == 17 || len == 23 || len == 39 || len == 45);
            for i in 0..46 {
                if i < len {
                    let b = buf[i];
                    assert!(!matches!(
                        b,
                        b'/' | b'\\' | b';' | b'\0' | b' ' | b'\n' | b'\r' | b'$' | b'`'
                    ));
                    if i + 1 < len {
                        assert!(!(buf[i] == b'.' && buf[i + 1] == b'.'));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_linux_device_and_partition_validators() {
        assert_eq!(
            validate_linux_block_device("/dev/sdb"),
            Ok("/dev/sdb".into())
        );
        assert_eq!(
            validate_linux_block_device("/dev/sdb1"),
            Ok("/dev/sdb1".into())
        );
        assert_eq!(
            validate_linux_block_device("/dev/mmcblk0"),
            Ok("/dev/mmcblk0".into())
        );
        assert_eq!(
            validate_linux_block_device("/dev/mmcblk0p1"),
            Ok("/dev/mmcblk0p1".into())
        );
        assert_eq!(
            validate_linux_block_device("/dev/nvme0n1"),
            Ok("/dev/nvme0n1".into())
        );
        assert_eq!(
            validate_linux_block_device("/dev/nvme0n1p2"),
            Ok("/dev/nvme0n1p2".into())
        );

        // Reject virtual, loop, whole-disk partitions, and traversal
        assert!(validate_linux_block_device("").is_err());
        assert!(validate_linux_block_device("sdb").is_err());
        assert!(validate_linux_block_device("/dev/loop0").is_err());
        assert!(validate_linux_block_device("/dev/dm-0").is_err());
        assert!(validate_linux_block_device("/dev/md0").is_err());
        assert!(validate_linux_block_device("/dev/sdb; rm -rf /").is_err());
        assert!(validate_linux_block_device("/dev/sdb/../sda1").is_err());
        assert!(validate_linux_block_device("/dev/sdaaaaa1").is_err());

        assert_eq!(
            validate_linux_partition("/dev/sdb1"),
            Ok("/dev/sdb1".into())
        );
        assert_eq!(
            validate_linux_partition("/dev/mmcblk1p2"),
            Ok("/dev/mmcblk1p2".into())
        );
        assert_eq!(
            validate_linux_partition("/dev/nvme1n1p3"),
            Ok("/dev/nvme1n1p3".into())
        );

        assert!(validate_linux_partition("/dev/sda").is_err());
        assert!(validate_linux_partition("/dev/mmcblk0").is_err());
        assert!(validate_linux_partition("/dev/nvme0n1").is_err());
        assert!(validate_linux_partition("/dev/loop0p1").is_err());
        assert!(validate_linux_partition("/dev/sdb1\0").is_err());

        assert_eq!(strip_linux_partition_to_whole_disk("/dev/sdb1"), "sdb");
        assert_eq!(strip_linux_partition_to_whole_disk("sdb1"), "sdb");
        assert_eq!(
            strip_linux_partition_to_whole_disk("/dev/mmcblk0p1"),
            "mmcblk0"
        );
        assert_eq!(
            strip_linux_partition_to_whole_disk("/dev/nvme1n1p2"),
            "nvme1n1"
        );
        assert_eq!(strip_linux_partition_to_whole_disk("/dev/sda"), "sda");
    }

    #[test]
    fn test_bsd_device_and_partition_validators() {
        assert_eq!(validate_bsd_device("/dev/disk0"), Ok("/dev/disk0".into()));
        assert_eq!(
            validate_bsd_device("/dev/disk4s1"),
            Ok("/dev/disk4s1".into())
        );
        assert!(validate_bsd_device("disk0").is_err());
        assert!(validate_bsd_device("/dev/disk0; id").is_err());
        assert!(validate_bsd_device("/dev/disk4/../disk0s2").is_err());

        assert_eq!(
            validate_bsd_partition("/dev/disk4s1"),
            Ok("/dev/disk4s1".into())
        );
        assert!(validate_bsd_partition("/dev/disk0").is_err());
        assert!(validate_bsd_partition("/dev/disk0s1").is_err());
        assert!(validate_bsd_partition("/dev/disk00s1").is_err());
        assert!(validate_bsd_partition("/dev/disk4").is_err());
    }

    #[test]
    fn test_sanitize_volume_label_examples() {
        assert_eq!(sanitize_volume_label("sony_fx3"), "SONY_FX3");
        assert_eq!(sanitize_volume_label("CANON RAW 4K"), "CANONRAW4K");
        assert_eq!(
            sanitize_volume_label("bad:label*with?illegal/chars"),
            "BADLABELWIT"
        );
        assert_eq!(
            sanitize_volume_label("VERYLONGLABELTHATEXCEEDS11CHARS"),
            "VERYLONGLAB"
        );
        assert_eq!(sanitize_volume_label(""), "UNTITLED");
        assert_eq!(sanitize_volume_label("   "), "UNTITLED");
        assert_eq!(sanitize_volume_label("STEAM-DECK"), "STEAM-DECK");
    }

    #[test]
    fn test_tm_snapshot_and_api_key_and_endpoint() {
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine.2024-11-15-143000").is_ok());
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine.2024-11-15-143000.local").is_ok());
        assert!(validate_tm_snapshot_name("2024-11-15-143000").is_ok());
        assert!(validate_tm_snapshot_name("2024-11-15-143000.local").is_ok());
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine..local").is_err());
        assert!(validate_tm_snapshot_name("2024-11-15-143000\n").is_err());
        assert!(validate_tm_snapshot_name("2024-11-15-14300").is_err());
        assert!(validate_tm_snapshot_name("../etc/passwd").is_err());

        assert_eq!(validate_api_key("  sk_test_123  "), Ok("sk_test_123"));
        assert!(validate_api_key("   ").is_err());
        assert!(validate_api_key("abc\r\n").is_err());
        assert!(validate_api_key("abc\0").is_err());
        assert!(validate_api_key("abc\"quote").is_err());

        assert_eq!(
            validate_https_endpoint("https://api.openai.com/v1/chat/completions"),
            Ok("https://api.openai.com/v1/chat/completions".to_string())
        );
        assert!(validate_https_endpoint("http://api.openai.com").is_err());
        assert!(validate_https_endpoint("file:///etc/passwd").is_err());
        assert!(validate_https_endpoint("https://user:pass@api.openai.com").is_err());
        assert!(validate_https_endpoint("https://localhost/v1").is_err());
        assert!(validate_https_endpoint("https://127.0.0.1/v1").is_err());
        assert!(validate_https_endpoint("https://169.254.169.254/latest").is_err());
        assert!(validate_https_endpoint("https://10.0.0.1/v1").is_err());
        assert!(validate_https_endpoint("https://192.168.1.1/v1").is_err());
        assert!(validate_https_endpoint("https://172.16.0.1/v1").is_err());
        assert!(validate_https_endpoint("https://[::1]/v1").is_err());
        assert!(validate_https_endpoint("https://[::ffff:127.0.0.1]/v1").is_err());
    }

    #[test]
    fn test_cluster_size_validation() {
        assert_eq!(validate_cluster_size_kb(16), Ok(16));
        assert_eq!(validate_cluster_size_kb(128), Ok(128));
        assert_eq!(validate_cluster_size_kb(4096), Ok(4096));
        assert_eq!(validate_cluster_size_kb(1), Ok(16));
        assert_eq!(validate_cluster_size_kb(u32::MAX), Ok(4096));
        assert!(validate_cluster_size_kb(100).is_err());
    }

    #[test]
    fn test_extract_apfs_backing_whole_disks() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>DeviceIdentifier</key>
    <string>disk3s1s1</string>
    <key>ParentWholeDisk</key>
    <string>disk3</string>
    <key>APFSPhysicalStores</key>
    <array>
        <dict>
            <key>APFSPhysicalStore</key>
            <string>disk0s2</string>
        </dict>
    </array>
</dict>
</plist>"#;
        let disks = extract_apfs_backing_whole_disks(xml);
        assert_eq!(disks, vec!["disk0".to_string(), "disk3".to_string()]);
        assert!(extract_apfs_backing_whole_disks(b"not valid plist").is_empty());
        assert!(extract_apfs_backing_whole_disks(b"").is_empty());
    }

    proptest! {
        #[test]
        fn prop_sanitize_volume_label_invariant(s in ".*") {
            let res = sanitize_volume_label(&s);
            prop_assert!((1..=11).contains(&res.len()));
            prop_assert!(res.bytes().all(|b| matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-')));
        }

        #[test]
        fn prop_validate_bsd_partition_never_accepts_dangerous(s in ".*") {
            let trimmed_check = s.contains("..") || s.contains(';') || s.contains('\n') || s == "/dev/disk0";
            if trimmed_check {
                prop_assert!(validate_bsd_partition(&s).is_err());
            }
            if let Ok(valid) = validate_bsd_partition(&s) {
                prop_assert!(valid.starts_with("/dev/disk"));
                prop_assert!(valid.contains('s'));
                prop_assert!(!valid.starts_with("/dev/disk0s"));
                prop_assert_ne!(valid, "/dev/disk0");
            }
        }

        #[test]
        fn prop_validate_linux_partition_never_accepts_dangerous(s in ".*") {
            let trimmed_check = s.contains("..")
                || s.contains(';')
                || s.contains('\n')
                || s.contains('\0')
                || s.starts_with("/dev/loop")
                || s.starts_with("/dev/dm-")
                || s.starts_with("/dev/md");
            if trimmed_check {
                prop_assert!(validate_linux_partition(&s).is_err());
            }
            if let Ok(valid) = validate_linux_partition(&s) {
                prop_assert!(validate_linux_block_device(&valid).is_ok());
                prop_assert!(valid.starts_with("/dev/"));
                prop_assert!(valid.as_bytes().last().is_some_and(u8::is_ascii_digit));
                let whole = strip_linux_partition_to_whole_disk(&valid);
                prop_assert!(!whole.is_empty());
                prop_assert_ne!(format!("/dev/{whole}"), valid);
            }
        }

        #[test]
        fn prop_validate_https_endpoint_blocks_ssrf_and_non_https(
            suffix in "[a-zA-Z0-9./?&=_-]{0,40}"
        ) {
            for prefix in [
                "http://example.com/",
                "file:///",
                "https://localhost/",
                "https://127.0.0.1/",
                "https://169.254.169.254/",
                "https://10.1.2.3/",
                "https://192.168.1.50/",
            ] {
                let candidate = format!("{prefix}{suffix}");
                prop_assert!(validate_https_endpoint(&candidate).is_err());
            }
        }

        #[test]
        fn prop_validate_https_endpoint_arbitrary_never_panics(s in ".*") {
            let _ = validate_https_endpoint(&s);
        }

        #[test]
        fn prop_validate_tm_snapshot_never_accepts_traversal_or_shell(s in ".*") {
            if let Ok(valid) = validate_tm_snapshot_name(&s) {
                prop_assert!(valid.len() == 17 || valid.len() == 23 || valid.len() == 39 || valid.len() == 45);
                prop_assert!(!valid.contains(".."));
                prop_assert!(!valid.contains('/'));
                prop_assert!(!valid.contains('\n'));
                prop_assert!(!valid.contains(';'));
            }
        }

        #[test]
        fn prop_validate_api_key_rejects_injection(s in ".*") {
            if s.contains('\r') || s.contains('\n') || s.contains('\0') || s.contains('"') || s.trim().is_empty() {
                prop_assert!(validate_api_key(&s).is_err());
            } else {
                prop_assert!(validate_api_key(&s).is_ok());
            }
        }
    }
}
