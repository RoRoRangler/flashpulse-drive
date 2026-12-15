//! Pure BYOK privacy redaction, credential stripping, and secret-preview formatting.
//!
//! Ensures volume labels can never leave the host when omitted, provider responses echoing
//! credentials or sensitive labels are recursively scrubbed, and UI key previews never reveal
//! short secrets or full keys.

use serde_json::Value;

/// Redact a volume label cleanly using only its removability flag so raw user labels
/// cannot be serialized into outbound diagnostics.
#[inline]
pub fn redact_volume_label(is_removable: bool) -> &'static str {
    if is_removable {
        "external_volume"
    } else {
        "internal_volume"
    }
}

/// Zero-allocation volume export redaction helper whose output is invariant
/// with respect to any raw volume-label bytes.
#[inline]
pub fn redact_volume_label_for_export(_raw_label: &[u8], is_removable: bool) -> &'static str {
    redact_volume_label(is_removable)
}

/// Recursively scrub any JSON string value or object key containing any non-empty secret.
pub fn sanitize_json_secrets(value: &mut Value, secrets: &[&str]) {
    let sensitive = |s: &str| {
        secrets
            .iter()
            .any(|secret| !secret.is_empty() && s.contains(*secret))
    };
    match value {
        Value::String(s) if sensitive(s) => s.clear(),
        Value::Object(map) => map.retain(|k, v| {
            sanitize_json_secrets(v, secrets);
            !sensitive(k)
        }),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|v| sanitize_json_secrets(v, secrets)),
        _ => {}
    }
}

/// Zero-allocation slicing plan for displaying a masked credential preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPreviewPlan {
    Empty,
    FullyMasked,
    Partial {
        prefix_len: usize,
        suffix_start: usize,
    },
}

/// Compute safe byte-slice boundaries for credential preview masking.
///
/// Invariants:
/// - `len == 0` -> `Empty`
/// - `len <= 8` -> `FullyMasked` (0 characters exposed)
/// - `len >= 9` -> `prefix_len == 3` and `suffix_start == len - 4` (`suffix_start > prefix_len + 1`,
///   guaranteeing at least 2 interior bytes are always elided)
#[inline]
pub fn key_preview_plan(len: usize) -> KeyPreviewPlan {
    if len == 0 {
        KeyPreviewPlan::Empty
    } else if len <= 8 {
        KeyPreviewPlan::FullyMasked
    } else {
        KeyPreviewPlan::Partial {
            prefix_len: 3,
            suffix_start: len - 4,
        }
    }
}

/// Format an API key into a safe masked preview (e.g. `"sk-...abcd"` or `"••••••••"`).
pub fn format_key_preview(key: &str) -> String {
    let trimmed = key.trim();
    match key_preview_plan(trimmed.len()) {
        KeyPreviewPlan::Empty => String::new(),
        KeyPreviewPlan::FullyMasked => "••••••••".to_string(),
        KeyPreviewPlan::Partial {
            prefix_len,
            suffix_start,
        } => {
            let prefix = trimmed.get(..prefix_len).unwrap_or("");
            let suffix = trimmed.get(suffix_start..).unwrap_or("");
            if prefix.is_empty() || suffix.is_empty() {
                "••••••••".to_string()
            } else {
                format!("{}...{}", prefix, suffix)
            }
        }
    }
}

/// Zero-allocation byte-level masked preview verdict used for 2-safety non-interference proofs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPreviewBytes {
    Empty,
    FullyMasked,
    Partial([u8; 10]),
}

/// Zero-allocation byte-level masked preview for trimmed credential buffers.
///
/// For `len >= 9`, exposes only `[p0, p1, p2, '.', '.', '.', s0, s1, s2, s3]` while
/// remaining non-interferent to all interior bytes and total key length.
pub fn preview_secret_bytes(trimmed: &[u8]) -> KeyPreviewBytes {
    match key_preview_plan(trimmed.len()) {
        KeyPreviewPlan::Empty => KeyPreviewBytes::Empty,
        KeyPreviewPlan::FullyMasked => KeyPreviewBytes::FullyMasked,
        KeyPreviewPlan::Partial { suffix_start, .. } => KeyPreviewBytes::Partial([
            trimmed[0],
            trimmed[1],
            trimmed[2],
            b'.',
            b'.',
            b'.',
            trimmed[suffix_start],
            trimmed[suffix_start + 1],
            trimmed[suffix_start + 2],
            trimmed[suffix_start + 3],
        ]),
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_key_preview_plan_never_exposes_full_secret() {
        let len: usize = kani::any();
        match key_preview_plan(len) {
            KeyPreviewPlan::Empty => assert_eq!(len, 0),
            KeyPreviewPlan::FullyMasked => assert!((1..=8).contains(&len)),
            KeyPreviewPlan::Partial {
                prefix_len,
                suffix_start,
            } => {
                assert!(len >= 9);
                assert!(prefix_len == 3);
                assert!(suffix_start <= len);
                assert!(suffix_start > prefix_len + 1);
                let exposed = prefix_len + (len - suffix_start);
                assert!(exposed < len);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(20)]
    fn proof_2safety_volume_redaction_non_interference() {
        let l1: [u8; 16] = kani::any();
        let l2: [u8; 16] = kani::any();
        let len1: usize = kani::any();
        let len2: usize = kani::any();
        kani::assume(len1 <= 16);
        kani::assume(len2 <= 16);
        let is_removable: bool = kani::any();

        assert_eq!(
            redact_volume_label_for_export(&l1[..len1], is_removable),
            redact_volume_label_for_export(&l2[..len2], is_removable)
        );
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_2safety_short_secret_non_interference() {
        let s1: [u8; 8] = kani::any();
        let s2: [u8; 8] = kani::any();
        let len1: usize = kani::any();
        let len2: usize = kani::any();
        kani::assume((1..=8).contains(&len1));
        kani::assume((1..=8).contains(&len2));

        let p1 = preview_secret_bytes(&s1[..len1]);
        let p2 = preview_secret_bytes(&s2[..len2]);
        assert_eq!(p1, KeyPreviewBytes::FullyMasked);
        assert_eq!(p1, p2);
    }

    #[kani::proof]
    #[kani::unwind(14)]
    fn proof_2safety_long_secret_interior_non_interference() {
        let s1: [u8; 16] = kani::any();
        let s2: [u8; 16] = kani::any();
        let len1: usize = kani::any();
        let len2: usize = kani::any();
        kani::assume((9..=16).contains(&len1));
        kani::assume((9..=16).contains(&len2));

        // Same visible 3-byte prefix and 4-byte suffix; all interior bytes & total lengths are free.
        kani::assume(s1[0] == s2[0] && s1[1] == s2[1] && s1[2] == s2[2]);
        kani::assume(
            s1[len1 - 4] == s2[len2 - 4]
                && s1[len1 - 3] == s2[len2 - 3]
                && s1[len1 - 2] == s2[len2 - 2]
                && s1[len1 - 1] == s2[len2 - 1],
        );

        assert_eq!(
            preview_secret_bytes(&s1[..len1]),
            preview_secret_bytes(&s2[..len2])
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn test_redact_volume_label() {
        assert_eq!(redact_volume_label(true), "external_volume");
        assert_eq!(redact_volume_label(false), "internal_volume");
        assert_eq!(
            redact_volume_label_for_export(b"MY_PRIVATE_BACKUP", true),
            "external_volume"
        );
        assert_eq!(
            redact_volume_label_for_export(b"OTHER_DISK", false),
            "internal_volume"
        );
    }

    #[test]
    fn test_format_key_preview() {
        assert_eq!(format_key_preview(""), "");
        assert_eq!(format_key_preview("short123"), "••••••••");
        assert_eq!(format_key_preview("sk_live_abcdefghij"), "sk_...ghij");
        // Multi-byte UTF-8 boundaries falling mid-character fail closed to "••••••••"
        assert_eq!(format_key_preview("\u{1F511}\u{1F511}xxx"), "••••••••");
        assert_eq!(format_key_preview("\u{1F511}aaaaa"), "••••••••");
        assert_eq!(preview_secret_bytes(b""), KeyPreviewBytes::Empty);
        assert_eq!(
            preview_secret_bytes(b"short123"),
            KeyPreviewBytes::FullyMasked
        );
        assert_eq!(
            preview_secret_bytes(b"sk_live_SECRET1_ghij"),
            KeyPreviewBytes::Partial(*b"sk_...ghij")
        );
        assert_eq!(
            preview_secret_bytes(b"sk_live_SECRET1_ghij"),
            preview_secret_bytes(b"sk_live_DIFF2_ghij")
        );

        let mut payload = json!({
            "ok": "keep_me",
            "leak": "hello sk_secret_1 world",
            "sk_secret_1": "nested",
        });
        sanitize_json_secrets(&mut payload, &["", "sk_secret_1"]);
        assert_eq!(payload["ok"], "keep_me");
        assert_eq!(payload["leak"], "");
        assert!(payload.get("sk_secret_1").is_none());
    }

    proptest! {
        #[test]
        fn prop_sanitize_json_secrets_removes_secret_and_label(
            secret in "[A-Za-z0-9_]{6,20}",
            volume in "[A-Za-z0-9_-]{4,16}",
        ) {
            prop_assume!(!secret.contains("ok"));
            let mut v = json!({
                "reason": format!("Bearer {} on {}", secret, volume),
                (secret.clone()): "echoed-key",
                "nested": [
                    { "label": volume.clone(), "ok": "safe" }
                ]
            });
            sanitize_json_secrets(&mut v, &[&secret, &volume]);
            let rendered = serde_json::to_string(&v).unwrap();
            prop_assert!(!rendered.contains(&secret));
            prop_assert!(!rendered.contains(&volume));
        }

        #[test]
        fn prop_format_key_preview_never_returns_raw_key(key in "[A-Za-z0-9_.-]{1,64}") {
            let preview = format_key_preview(&key);
            prop_assert!(!preview.is_empty());
            prop_assert_ne!(preview, key);
        }

        #[test]
        fn prop_preview_secret_bytes_non_interference(
            prefix in "[A-Za-z0-9]{3}",
            mid1 in "[A-Za-z0-9]{2,16}",
            mid2 in "[A-Za-z0-9]{2,16}",
            suffix in "[A-Za-z0-9]{4}",
        ) {
            let k1 = format!("{prefix}{mid1}{suffix}");
            let k2 = format!("{prefix}{mid2}{suffix}");
            prop_assert_eq!(preview_secret_bytes(k1.as_bytes()), preview_secret_bytes(k2.as_bytes()));
        }
    }
}
