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

/// Detected container/media signature extracted cleanly from raw header bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedSignature {
    pub file_type: String,
    pub extension: String,
    pub confidence: String,
    pub confidence_label: String,
    pub camera_model: Option<String>,
    pub date_time: Option<String>,
}

/// Inspect raw header bytes (typically first 512 bytes) without panicking on corrupt/non-UTF-8 media.
pub fn detect_signature_from_bytes(header: &[u8]) -> Option<DetectedSignature> {
    if header.len() < 3 {
        return None;
    }

    // 1. JPEG Photo: FF D8 FF
    if header.len() >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF {
        let (camera, dt) = parse_jpeg_exif_bytes(header);
        return Some(DetectedSignature {
            file_type: "JPEG Photo".to_string(),
            extension: "jpg".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact Header Structure".to_string(),
            camera_model: camera,
            date_time: dt,
        });
    }

    // 2. PNG Image: 89 50 4E 47 0D 0A 1A 0A
    if header.len() >= 8
        && header[0] == 0x89
        && header[1] == 0x50
        && header[2] == 0x4E
        && header[3] == 0x47
        && header[4] == 0x0D
        && header[5] == 0x0A
        && header[6] == 0x1A
        && header[7] == 0x0A
    {
        return Some(DetectedSignature {
            file_type: "PNG Image".to_string(),
            extension: "png".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact Header Structure".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 3. Fuji RAF RAW: "FUJIFILMCCD-RAW "
    if header.len() >= 16 && &header[0..16] == b"FUJIFILMCCD-RAW " {
        return Some(DetectedSignature {
            file_type: "Fujifilm RAF RAW Photo".to_string(),
            extension: "raf".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact RAF Container".to_string(),
            camera_model: Some("Fujifilm Camera".to_string()),
            date_time: None,
        });
    }

    // 4. Olympus / OM Digital ORF RAW: IIRO or MMSR
    if header.len() >= 4 && (&header[0..4] == b"IIRO" || &header[0..4] == b"MMSR") {
        return Some(DetectedSignature {
            file_type: "Olympus ORF RAW Photo".to_string(),
            extension: "orf".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact ORF Structure".to_string(),
            camera_model: Some("Olympus / OM Digital Camera".to_string()),
            date_time: None,
        });
    }

    // 5. Panasonic Lumix RW2 RAW: 49 49 55 00
    if header.len() >= 4
        && header[0] == 0x49
        && header[1] == 0x49
        && header[2] == 0x55
        && header[3] == 0x00
    {
        return Some(DetectedSignature {
            file_type: "Panasonic Lumix RW2 RAW Photo".to_string(),
            extension: "rw2".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact RW2 Structure".to_string(),
            camera_model: Some("Panasonic Lumix Camera".to_string()),
            date_time: None,
        });
    }

    // 6. TIFF-based RAW & DNG: Canon CR2, Sony ARW, Nikon NEF, Adobe DNG
    if header.len() >= 8 {
        let is_tiff_le =
            header[0] == 0x49 && header[1] == 0x49 && header[2] == 0x2A && header[3] == 0x00;
        let is_tiff_be =
            header[0] == 0x4D && header[1] == 0x4D && header[2] == 0x00 && header[3] == 0x2A;

        if is_tiff_le || is_tiff_be {
            if header.len() >= 10 && header[8] == b'C' && header[9] == b'R' {
                return Some(DetectedSignature {
                    file_type: "Canon CR2 RAW Photo".to_string(),
                    extension: "cr2".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Canon CR2 Header".to_string(),
                    camera_model: Some("Canon EOS Camera".to_string()),
                    date_time: None,
                });
            }

            let header_str = String::from_utf8_lossy(header);
            if header_str.contains("SONY") {
                return Some(DetectedSignature {
                    file_type: "Sony ARW RAW Photo".to_string(),
                    extension: "arw".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Sony ARW Header".to_string(),
                    camera_model: Some("Sony Alpha Camera".to_string()),
                    date_time: None,
                });
            } else if header_str.contains("NIKON") {
                return Some(DetectedSignature {
                    file_type: "Nikon NEF RAW Photo".to_string(),
                    extension: "nef".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Nikon NEF Header".to_string(),
                    camera_model: Some("Nikon Camera".to_string()),
                    date_time: None,
                });
            }

            return Some(DetectedSignature {
                file_type: "TIFF / DNG Digital Negative".to_string(),
                extension: "dng".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact TIFF / DNG Header".to_string(),
                camera_model: None,
                date_time: None,
            });
        }
    }

    // 7. ISOBMFF Family: MP4, QuickTime MOV, Canon CR3, Cinema CRM, Sony XAVC, HEIF/HEIC, AVIF
    if header.len() >= 12 && &header[4..8] == b"ftyp" {
        let subtype = &header[8..12];
        match subtype {
            b"qt  " => {
                return Some(DetectedSignature {
                    file_type: "QuickTime MOV Video".to_string(),
                    extension: "mov".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact QuickTime Atom".to_string(),
                    camera_model: None,
                    date_time: None,
                });
            }
            b"crx " => {
                return Some(DetectedSignature {
                    file_type: "Canon CR3 RAW Photo".to_string(),
                    extension: "cr3".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Canon CRX Container".to_string(),
                    camera_model: Some("Canon Digital Camera".to_string()),
                    date_time: None,
                });
            }
            b"crm " => {
                return Some(DetectedSignature {
                    file_type: "Canon Cinema RAW Light".to_string(),
                    extension: "crm".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Cinema RAW Container".to_string(),
                    camera_model: Some("Canon Cinema Camera".to_string()),
                    date_time: None,
                });
            }
            b"braw" => {
                return Some(DetectedSignature {
                    file_type: "Blackmagic RAW Cinema Video".to_string(),
                    extension: "braw".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Blackmagic RAW Atom".to_string(),
                    camera_model: Some("Blackmagic Cinema Camera".to_string()),
                    date_time: None,
                });
            }
            b"msnv" | b"xavc" => {
                return Some(DetectedSignature {
                    file_type: "Sony XAVC Video".to_string(),
                    extension: "mp4".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact Sony XAVC Atom".to_string(),
                    camera_model: Some("Sony Professional Camera".to_string()),
                    date_time: None,
                });
            }
            b"heic" | b"heix" | b"mif1" | b"msf1" => {
                return Some(DetectedSignature {
                    file_type: "HEIF / HEIC Photo".to_string(),
                    extension: "heic".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact HEIF Container".to_string(),
                    camera_model: None,
                    date_time: None,
                });
            }
            b"avif" | b"avis" => {
                return Some(DetectedSignature {
                    file_type: "AVIF Modern Image".to_string(),
                    extension: "avif".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact AVIF Container".to_string(),
                    camera_model: None,
                    date_time: None,
                });
            }
            b"M4A " => {
                return Some(DetectedSignature {
                    file_type: "M4A Audio Track".to_string(),
                    extension: "m4a".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact M4A Atom".to_string(),
                    camera_model: None,
                    date_time: None,
                });
            }
            _ => {
                return Some(DetectedSignature {
                    file_type: "MP4 Video".to_string(),
                    extension: "mp4".to_string(),
                    confidence: "high".to_string(),
                    confidence_label: "Intact MP4 ftyp Atom".to_string(),
                    camera_model: None,
                    date_time: None,
                });
            }
        }
    }

    // 8. Matroska / MKV Video: 1A 45 DF A3 (EBML ID)
    if header.len() >= 4
        && header[0] == 0x1A
        && header[1] == 0x45
        && header[2] == 0xDF
        && header[3] == 0xA3
    {
        return Some(DetectedSignature {
            file_type: "Matroska / MKV Video".to_string(),
            extension: "mkv".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact EBML Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 9. AVCHD / MTS / M2TS Video Transport Stream
    if header.len() >= 192 {
        let is_ts_188 = header[0] == 0x47 && header[188] == 0x47;
        let is_m2ts_192 = header[4] == 0x47 && (header.len() > 196 && header[196] == 0x47);
        if is_ts_188 || is_m2ts_192 {
            return Some(DetectedSignature {
                file_type: "AVCHD / MTS Video Stream".to_string(),
                extension: "mts".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact MPEG-TS Sync Frames".to_string(),
                camera_model: Some("AVCHD Camcorder".to_string()),
                date_time: None,
            });
        }
    }

    // 10. RIFF Family: BWF/WAV Audio or AVI Video
    if header.len() >= 12 && &header[0..4] == b"RIFF" {
        let riff_type = &header[8..12];
        if riff_type == b"WAVE" {
            return Some(DetectedSignature {
                file_type: "BWF / WAV Audio Recording".to_string(),
                extension: "wav".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact RIFF-WAVE Header".to_string(),
                camera_model: None,
                date_time: None,
            });
        } else if riff_type == b"AVI " {
            return Some(DetectedSignature {
                file_type: "AVI Video".to_string(),
                extension: "avi".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact RIFF-AVI Header".to_string(),
                camera_model: None,
                date_time: None,
            });
        }
    }

    // 11. AIFF Audio
    if header.len() >= 12 && &header[0..4] == b"FORM" {
        let form_type = &header[8..12];
        if form_type == b"AIFF" || form_type == b"AIFC" {
            return Some(DetectedSignature {
                file_type: "AIFF Audio".to_string(),
                extension: "aiff".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact AIFF Container".to_string(),
                camera_model: None,
                date_time: None,
            });
        }
    }

    // 12. FLAC Audio
    if header.len() >= 4 && &header[0..4] == b"fLaC" {
        return Some(DetectedSignature {
            file_type: "FLAC Lossless Audio".to_string(),
            extension: "flac".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact FLAC Stream Marker".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 13. OGG / Opus Audio
    if header.len() >= 4 && &header[0..4] == b"OggS" {
        return Some(DetectedSignature {
            file_type: "OGG / Opus Audio".to_string(),
            extension: "ogg".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact OGG Page Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 14. MP3 Audio
    if (header.len() >= 3 && &header[0..3] == b"ID3")
        || (header.len() >= 2 && header[0] == 0xFF && (header[1] == 0xFB || header[1] == 0xF3))
    {
        return Some(DetectedSignature {
            file_type: "MP3 Audio".to_string(),
            extension: "mp3".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact MP3 Frame / ID3".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 15. PDF
    if header.len() >= 5 && &header[0..5] == b"%PDF-" {
        return Some(DetectedSignature {
            file_type: "PDF Document".to_string(),
            extension: "pdf".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact PDF Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 16. ZIP / Office OpenXML
    if header.len() >= 4
        && header[0] == 0x50
        && header[1] == 0x4B
        && header[2] == 0x03
        && header[3] == 0x04
    {
        let content_str = String::from_utf8_lossy(header);
        if content_str.contains("word/") {
            return Some(DetectedSignature {
                file_type: "Word Document".to_string(),
                extension: "docx".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact OpenXML Structure".to_string(),
                camera_model: None,
                date_time: None,
            });
        } else if content_str.contains("xl/") {
            return Some(DetectedSignature {
                file_type: "Excel Spreadsheet".to_string(),
                extension: "xlsx".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact OpenXML Structure".to_string(),
                camera_model: None,
                date_time: None,
            });
        } else if content_str.contains("ppt/") {
            return Some(DetectedSignature {
                file_type: "PowerPoint Presentation".to_string(),
                extension: "pptx".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact OpenXML Structure".to_string(),
                camera_model: None,
                date_time: None,
            });
        } else {
            return Some(DetectedSignature {
                file_type: "ZIP Archive".to_string(),
                extension: "zip".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact ZIP Local Header".to_string(),
                camera_model: None,
                date_time: None,
            });
        }
    }

    // 17. 7-Zip Archive
    if header.len() >= 6
        && header[0] == 0x37
        && header[1] == 0x7A
        && header[2] == 0xBC
        && header[3] == 0xAF
        && header[4] == 0x27
        && header[5] == 0x1C
    {
        return Some(DetectedSignature {
            file_type: "7-Zip Archive".to_string(),
            extension: "7z".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact 7-Zip Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 18. RAR Archive
    if header.len() >= 7 && &header[0..6] == b"Rar!\x1A\x07" {
        return Some(DetectedSignature {
            file_type: "RAR Archive".to_string(),
            extension: "rar".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact RAR Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 19. GZIP Archive
    if header.len() >= 3 && header[0] == 0x1F && header[1] == 0x8B && header[2] == 0x08 {
        return Some(DetectedSignature {
            file_type: "GZIP Archive".to_string(),
            extension: "gz".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact GZIP Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 20. Legacy Microsoft OLE Compound Document
    if header.len() >= 8
        && header[0] == 0xD0
        && header[1] == 0xCF
        && header[2] == 0x11
        && header[3] == 0xE0
        && header[4] == 0xA1
        && header[5] == 0xB1
        && header[6] == 0x1A
        && header[7] == 0xE1
    {
        return Some(DetectedSignature {
            file_type: "Legacy Office Document".to_string(),
            extension: "doc".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact OLE Compound Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 21. SQLite Database
    if header.len() >= 16 && &header[0..16] == b"SQLite format 3\0" {
        return Some(DetectedSignature {
            file_type: "SQLite Database".to_string(),
            extension: "sqlite".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact SQLite Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 22. REDCODE RAW Video (.r3d)
    if header.len() >= 4 && (&header[0..4] == b"RED1" || &header[0..4] == b"RED2") {
        return Some(DetectedSignature {
            file_type: "RED Cinema RAW Video".to_string(),
            extension: "r3d".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact REDCODE Container".to_string(),
            camera_model: Some("RED Cinema Camera".to_string()),
            date_time: None,
        });
    }

    // 23. Adobe Photoshop Document (.psd / .psb)
    if header.len() >= 4 && &header[0..4] == b"8BPS" {
        return Some(DetectedSignature {
            file_type: "Adobe Photoshop Document".to_string(),
            extension: "psd".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact Photoshop Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 24. Adobe InDesign Document (.indd)
    if header.len() >= 8
        && header[0] == 0x06
        && header[1] == 0x06
        && header[2] == 0xED
        && header[3] == 0xF5
        && header[4] == 0xD8
        && header[5] == 0x1D
        && header[6] == 0x46
        && header[7] == 0xE5
    {
        return Some(DetectedSignature {
            file_type: "Adobe InDesign Document".to_string(),
            extension: "indd".to_string(),
            confidence: "high".to_string(),
            confidence_label: "Intact InDesign Header".to_string(),
            camera_model: None,
            date_time: None,
        });
    }

    // 25. Final Cut Pro XML
    if header.len() >= 5 && &header[0..5] == b"<?xml" {
        let s = String::from_utf8_lossy(header);
        if s.contains("fcpxml") || s.contains("FinalCut") {
            return Some(DetectedSignature {
                file_type: "Final Cut Pro XML Project".to_string(),
                extension: "fcpxml".to_string(),
                confidence: "high".to_string(),
                confidence_label: "Intact FCPXML Structure".to_string(),
                camera_model: None,
                date_time: None,
            });
        }
    }

    None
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
    #[kani::unwind(10)]
    fn proof_pattern_block_roundtrip() {
        let seq1: u64 = 0xA5A5_5A5A_1234_5678;
        for size in [0usize, 4, 8, 9, 16] {
            let block = generate_pattern_block(size, seq1);
            assert!(block.len() == size);
            assert!(verify_pattern_block(&block, seq1) == 0);
        }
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
            let _ = detect_signature_from_bytes(&data);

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
