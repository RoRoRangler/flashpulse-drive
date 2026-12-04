//! Pure, panic-free binary algorithms: SD CRC7, deterministic flash verification
//! patterns, byte-slice EXIF parsing, and embedded JPEG carving.

/// Compute SD Specification 7-bit CRC (`G(x) = x^7 + x^3 + 1`).
///
/// Invariant: the returned value is strictly `<= 0x7F`.
pub fn compute_crc7(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        for bit in (0..8).rev() {
            let bit_val = (b >> bit) & 1;
            let inv = ((crc >> 6) & 1) ^ bit_val;
            crc = (crc << 1) & 0x7F;
            if inv != 0 {
                crc ^= 0x09;
            }
        }
    }
    crc
}

#[inline]
fn lcg_next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

/// Generate a deterministic payload block seeded by block sequence ID `seq_id`.
pub fn generate_pattern_block(size: usize, seq_id: u64) -> Vec<u8> {
    let mut data = vec![0u8; size];
    let mut state = seq_id.wrapping_mul(0x9E3779B97F4A7C15);

    let seq_bytes = seq_id.to_le_bytes();
    let header_len = seq_bytes.len().min(size);
    data[..header_len].copy_from_slice(&seq_bytes[..header_len]);

    let mut idx = header_len;
    while idx + 8 <= size {
        let val = lcg_next(&mut state);
        data[idx..idx + 8].copy_from_slice(&val.to_le_bytes());
        idx += 8;
    }
    while idx < size {
        data[idx] = (lcg_next(&mut state) & 0xFF) as u8;
        idx += 1;
    }
    data
}

/// Verify a read block against the deterministic sequence pattern for `seq_id`.
/// Returns the number of mismatched bytes (`0` means exact match).
pub fn verify_pattern_block(data: &[u8], seq_id: u64) -> usize {
    let mut corrupt_count = 0usize;
    let size = data.len();
    let mut state = seq_id.wrapping_mul(0x9E3779B97F4A7C15);

    let seq_bytes = seq_id.to_le_bytes();
    let header_len = seq_bytes.len().min(size);
    for k in 0..header_len {
        if data[k] != seq_bytes[k] {
            corrupt_count += 1;
        }
    }

    let mut idx = header_len;
    while idx + 8 <= size {
        let val = lcg_next(&mut state);
        let expected = val.to_le_bytes();
        if data[idx..idx + 8] != expected {
            for k in 0..8 {
                if data[idx + k] != expected[k] {
                    corrupt_count += 1;
                }
            }
        }
        idx += 8;
    }
    while idx < size {
        let expected = (lcg_next(&mut state) & 0xFF) as u8;
        if data[idx] != expected {
            corrupt_count += 1;
        }
        idx += 1;
    }

    corrupt_count
}

/// Parse basic ASCII EXIF metadata (camera model, capture datetime) from raw header bytes.
///
/// Operates strictly on `&[u8]` byte windows to avoid UTF-8 boundary slicing panics
/// on arbitrary binary payloads.
pub fn parse_jpeg_exif_bytes(bytes: &[u8]) -> (Option<String>, Option<String>) {
    let mut dt = None;
    if bytes.len() >= 19 {
        for w in bytes.windows(19) {
            if w[0] == b'2'
                && w[1] == b'0'
                && w[2].is_ascii_digit()
                && w[3].is_ascii_digit()
                && w[4] == b':'
                && w[5].is_ascii_digit()
                && w[6].is_ascii_digit()
                && w[7] == b':'
                && w[8].is_ascii_digit()
                && w[9].is_ascii_digit()
                && w[10] == b' '
                && w[11].is_ascii_digit()
                && w[12].is_ascii_digit()
                && w[13] == b':'
                && w[14].is_ascii_digit()
                && w[15].is_ascii_digit()
                && w[16] == b':'
                && w[17].is_ascii_digit()
                && w[18].is_ascii_digit()
            {
                if let Ok(s) = std::str::from_utf8(w) {
                    dt = Some(s.to_string());
                    break;
                }
            }
        }
    }

    let mut camera = None;
    const CAMERA_BRANDS: &[&str] = &[
        "SONY",
        "Canon",
        "NIKON",
        "FUJIFILM",
        "Panasonic",
        "DJI",
        "Apple",
        "GoPro",
        "Olympus",
        "OM Digital",
        "LEICA",
        "Hasselblad",
        "Phase One",
        "Blackmagic",
        "RED",
        "Sigma",
        "Pentax",
        "Insta360",
    ];

    for brand in CAMERA_BRANDS {
        let needle = brand.as_bytes();
        if needle.is_empty() || bytes.len() < needle.len() {
            continue;
        }
        if let Some(pos) = bytes.windows(needle.len()).position(|w| w == needle) {
            let end = (pos + 30).min(bytes.len());
            let slice = &bytes[pos..end];
            let ascii_len = slice
                .iter()
                .position(|&b| b == 0 || !(0x20..=0x7E).contains(&b))
                .unwrap_or(slice.len());
            if let Ok(clean) = std::str::from_utf8(&slice[..ascii_len]) {
                let trimmed = clean.trim();
                if !trimmed.is_empty() {
                    camera = Some(trimmed.to_string());
                    break;
                }
            }
        }
    }

    (camera, dt)
}

/// Carve an embedded JPEG payload (`FF D8 FF` .. `FF D9`) from a RAW container byte slice.
///
/// Handles small (`< 4096` byte) JPEGs cleanly and guarantees that any `Some(slice)`
/// starts with `[0xFF, 0xD8]` and ends with `[0xFF, 0xD9]`.
pub fn carve_embedded_jpeg(buffer: &[u8]) -> Option<&[u8]> {
    if buffer.len() < 4 {
        return None;
    }

    let soi = buffer.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF])?;
    let search_start = soi + 2;
    let search_end = buffer.len().saturating_sub(1);
    if search_start >= search_end {
        return None;
    }

    let mut eoi = None;
    for i in (search_start..search_end).rev() {
        if buffer[i] == 0xFF && buffer[i + 1] == 0xD9 {
            eoi = Some(i + 2);
            break;
        }
    }

    let end = eoi?;
    Some(&buffer[soi..end])
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(10)]
    fn proof_compute_crc7_bounded() {
        let data: [u8; 5] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= data.len());
        let crc = compute_crc7(&data[..len]);
        assert!(crc <= 0x7F);
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn proof_pattern_block_roundtrip() {
        let size: usize = kani::any();
        kani::assume(size <= 16);
        let seq1: u64 = 0xA5A5_5A5A_1234_5678;

        let block = generate_pattern_block(size, seq1);
        assert!(block.len() == size);
        assert!(verify_pattern_block(&block, seq1) == 0);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn proof_pattern_block_detects_seq_mismatch() {
        let seq1: u64 = kani::any();
        let seq2: u64 = kani::any();
        kani::assume(seq1 != seq2);

        let block = generate_pattern_block(8, seq1);
        assert!(verify_pattern_block(&block, seq2) > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_compute_crc7_known_sd_vectors() {
        // SD CMD0: [0x40, 0x00, 0x00, 0x00, 0x00] -> CRC7 = 0x4A (wire byte (0x4A<<1)|1 = 0x95)
        let cmd0 = [0x40, 0x00, 0x00, 0x00, 0x00];
        assert_eq!(compute_crc7(&cmd0), 0x4A);
        // SD CMD8: [0x48, 0x00, 0x00, 0x01, 0xAA] -> CRC7 = 0x43 (wire byte 0x87)
        let cmd8 = [0x48, 0x00, 0x00, 0x01, 0xAA];
        assert_eq!(compute_crc7(&cmd8), 0x43);
    }

    #[test]
    fn test_carve_small_embedded_jpeg_under_4096() {
        let mut payload = vec![0x00u8; 32];
        payload.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0, 0x11, 0x22, 0x33, 0xFF, 0xD9]);
        payload.extend_from_slice(&[0xAA; 16]);

        let carved = carve_embedded_jpeg(&payload).expect("carve succeeds");
        assert!(carved.len() < 4096);
        assert!(carved.starts_with(&[0xFF, 0xD8]));
        assert!(carved.ends_with(&[0xFF, 0xD9]));
    }

    #[test]
    fn test_parse_jpeg_exif_non_utf8_safe() {
        let mut raw = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x80, 0xFE, 0xFF, 0x00];
        raw.extend_from_slice(b"SONY ILCE-7M4\0");
        raw.extend_from_slice(&[0xC3, 0x28, 0xFF, 0x99]);
        raw.extend_from_slice(b"2026:11:05 14:22:10\0");
        let (cam, dt) = parse_jpeg_exif_bytes(&raw);
        assert_eq!(cam.as_deref(), Some("SONY ILCE-7M4"));
        assert_eq!(dt.as_deref(), Some("2026:11:05 14:22:10"));
    }

    proptest! {
        #[test]
        fn prop_arbitrary_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..4096)) {
            let crc = compute_crc7(&data);
            prop_assert!(crc <= 0x7F);

            let _ = parse_jpeg_exif_bytes(&data);

            if let Some(slice) = carve_embedded_jpeg(&data) {
                prop_assert!(slice.starts_with(&[0xFF, 0xD8]));
                prop_assert!(slice.ends_with(&[0xFF, 0xD9]));
            }
        }

        #[test]
        fn prop_carve_injected_jpeg_always_valid_bounds(
            prefix in proptest::collection::vec(any::<u8>(), 0..128),
            body in proptest::collection::vec(any::<u8>(), 0..512),
            suffix in proptest::collection::vec(any::<u8>(), 0..128),
        ) {
            // Avoid accidental earlier SOI in prefix so carved slice begins at our injected SOI
            let clean_prefix: Vec<u8> = prefix.into_iter().map(|b| if b == 0xFF { 0xFE } else { b }).collect();
            let mut buf = clean_prefix;
            buf.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
            buf.extend_from_slice(&body);
            buf.extend_from_slice(&[0xFF, 0xD9]);
            buf.extend_from_slice(&suffix);

            let carved = carve_embedded_jpeg(&buf);
            prop_assert!(carved.is_some());
            if let Some(slice) = carved {
                prop_assert!(slice.starts_with(&[0xFF, 0xD8]));
                prop_assert!(slice.ends_with(&[0xFF, 0xD9]));
            }
        }

        #[test]
        fn prop_pattern_block_roundtrip_and_uniqueness(
            size in 0usize..=512,
            seq1 in any::<u64>(),
            seq2 in any::<u64>(),
        ) {
            let block = generate_pattern_block(size, seq1);
            prop_assert_eq!(block.len(), size);
            prop_assert_eq!(verify_pattern_block(&block, seq1), 0);

            if size >= 8 && seq1 != seq2 {
                prop_assert!(verify_pattern_block(&block, seq2) > 0);
            }
        }
    }
}
