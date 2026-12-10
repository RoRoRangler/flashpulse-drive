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
            if prefix.is_empty() && suffix.is_empty() {
                "••••••••".to_string()
            } else {
                format!("{}...{}", prefix, suffix)
            }
        }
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
    }

    #[test]
    fn test_format_key_preview() {
        assert_eq!(format_key_preview(""), "");
        assert_eq!(format_key_preview("short123"), "••••••••");
        assert_eq!(format_key_preview("sk_live_abcdefghij"), "sk_...ghij");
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
    }
}
