#![no_main]

use flashpulse_core::carving::{
    carve_embedded_jpeg, compute_crc7, detect_signature_from_bytes, parse_jpeg_exif_bytes,
    verify_pattern_block,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let crc = compute_crc7(data);
    assert!(crc <= 0x7F);

    let _ = parse_jpeg_exif_bytes(data);
    let _ = detect_signature_from_bytes(data);

    if let Some(jpeg) = carve_embedded_jpeg(data) {
        assert!(jpeg.len() >= 2);
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    }

    if data.len() >= 8 {
        let mut seq_bytes = [0u8; 8];
        seq_bytes.copy_from_slice(&data[..8]);
        let seq_id = u64::from_le_bytes(seq_bytes);
        let _ = verify_pattern_block(&data[8..], seq_id);
    }
});
