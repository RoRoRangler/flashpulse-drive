#![no_main]

use flashpulse_core::validation::{
    sanitize_volume_label, validate_api_key, validate_bsd_device, validate_bsd_partition,
    validate_https_endpoint, validate_linux_block_device, validate_linux_partition,
    validate_tm_snapshot_name,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let s = String::from_utf8_lossy(data);

    let _ = validate_bsd_device(&s);
    if let Ok(bsd) = validate_bsd_partition(&s) {
        assert!(bsd.starts_with("/dev/disk"));
        assert!(!bsd.starts_with("/dev/disk0s"));
        assert_ne!(bsd, "/dev/disk0");
    }

    let _ = validate_linux_block_device(&s);
    if let Ok(lin) = validate_linux_partition(&s) {
        assert!(lin.starts_with("/dev/"));
        assert!(validate_linux_block_device(&lin).is_ok());
    }

    let _ = validate_tm_snapshot_name(&s);
    let label = sanitize_volume_label(&s);
    assert!((1..=11).contains(&label.len()));

    let _ = validate_api_key(&s);
    if let Ok(url) = validate_https_endpoint(&s) {
        assert!(url.starts_with("https://"));
    }
});
