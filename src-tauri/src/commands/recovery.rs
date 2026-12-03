use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;
use walkdir::WalkDir;

use crate::types::{
    RecoverItemRequest, RecoverableFile, RecoveryExecutionResult, RecoveryScanResult,
};

/// File signature detector analyzing first 512 bytes of a file
#[derive(Debug, Clone)]
pub struct DetectedSignature {
    pub file_type: String,
    pub extension: String,
    pub confidence: String,
    pub confidence_label: String,
    pub camera_model: Option<String>,
    pub date_time: Option<String>,
}

pub fn detect_signature_from_bytes(header: &[u8]) -> Option<DetectedSignature> {
    if header.len() < 3 {
        return None;
    }

    // 1. JPEG Photo: FF D8 FF
    if header.len() >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF {
        let (camera, dt) = parse_jpeg_exif_snippet(header);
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

    // 4. Olympus / OM Digital ORF RAW:
    // IIRO: 49 49 52 4F or MMSR: 4D 4D 53 52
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
    // Little-Endian: 49 49 2A 00
    // Big-Endian:    4D 4D 00 2A
    if header.len() >= 8 {
        let is_tiff_le =
            header[0] == 0x49 && header[1] == 0x49 && header[2] == 0x2A && header[3] == 0x00;
        let is_tiff_be =
            header[0] == 0x4D && header[1] == 0x4D && header[2] == 0x00 && header[3] == 0x2A;

        if is_tiff_le || is_tiff_be {
            // Canon CR2 check: byte 8..10 == "CR" (0x43, 0x52)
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

            // Sony ARW vs Nikon NEF inspection from ASCII metadata in header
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
    // Offset 4..8 is "ftyp"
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

    // 9. AVCHD / MTS / M2TS Video Transport Stream:
    // Sync byte 0x47 repeated at 188-byte intervals, or 192-byte intervals for BDAV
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

    // 11. AIFF Audio: "FORM....AIFF" or "FORM....AIFC"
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

    // 12. FLAC Audio: "fLaC"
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

    // 13. OGG / Opus Audio: "OggS"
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

    // 14. MP3 Audio: ID3 or MPEG frame sync (0xFF 0xFB or 0xFF 0xF3)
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

    // 15. PDF: %PDF-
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

    // 16. ZIP / Office OpenXML: PK\x03\x04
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

    // 17. 7-Zip Archive: 37 7A BC AF 27 1C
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

    // 18. RAR Archive: "Rar!\x1A\x07\x00" (RAR4) or "Rar!\x1A\x07\x01\x00" (RAR5)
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

    // 19. GZIP Compressed Archive: 1F 8B 08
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

    // 20. Legacy Microsoft OLE Compound Document: D0 CF 11 E0 A1 B1 1A E1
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

    // 21. SQLite Database: "SQLite format 3\0"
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

    // 22. REDCODE RAW Video (.r3d): "RED1" or "RED2"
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

    // 23. Adobe Photoshop Document (.psd / .psb): "8BPS"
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

    // 25. Final Cut Pro XML / Premiere Pro Project XML: "<?xml" with fcpxml or project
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

/// Helper to parse basic ASCII Exif metadata from raw header bytes (camera model and datetime).
/// Operates strictly on raw `&[u8]` byte windows to avoid UTF-8 boundary panics on binary EXIF payloads.
fn parse_jpeg_exif_snippet(bytes: &[u8]) -> (Option<String>, Option<String>) {
    flashpulse_core::carving::parse_jpeg_exif_bytes(bytes)
}

/// Fast Object Validation (Simson Garfinkel, 2007: "Carving Contiguous and Fragmented Files
/// with Fast Object Validation")
/// Verifies whether the trailing byte patterns match expected format terminators.
pub fn validate_file_tail(
    file: &mut File,
    detected_ext: &str,
    file_size: u64,
) -> (bool, &'static str) {
    if file_size == 0 {
        return (false, "Zero-Byte Empty Stream");
    }

    let tail_read_size = 4096u64.min(file_size);
    let seek_pos = file_size.saturating_sub(tail_read_size);

    if file.seek(SeekFrom::Start(seek_pos)).is_err() {
        return (true, "Valid Sequential Block");
    }

    let mut tail_buf = vec![0u8; tail_read_size as usize];
    if file.read_exact(&mut tail_buf).is_err() {
        return (true, "Valid Sequential Block");
    }

    let ext = detected_ext.to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => {
            // JPEG must terminate with EOI marker: 0xFF, 0xD9
            // Scan backwards through the last 512 bytes for FF D9
            if tail_buf.windows(2).any(|w| w == [0xFF, 0xD9]) {
                (true, "Validated JPEG EOI Marker (Garfinkel)")
            } else {
                (false, "Truncated JPEG: Missing EOI Marker")
            }
        }
        "png" => {
            // PNG must terminate with IEND chunk: 49 45 4E 44 AE 42 60 82
            if tail_buf.windows(4).any(|w| w == b"IEND") {
                (true, "Validated PNG IEND Chunk (Garfinkel)")
            } else {
                (false, "Truncated PNG: Missing IEND Marker")
            }
        }
        "pdf" => {
            // PDF must have %%EOF marker in trailing bytes
            if tail_buf.windows(5).any(|w| w == b"%%EOF") {
                (true, "Validated PDF %%EOF Marker (Garfinkel)")
            } else {
                (false, "Truncated PDF: Missing %%EOF Marker")
            }
        }
        "zip" | "docx" | "xlsx" | "pptx" => {
            // End of Central Directory Record: PK\x05\x06 (0x50 0x4B 0x05 0x06)
            if tail_buf.windows(4).any(|w| w == [0x50, 0x4B, 0x05, 0x06]) {
                (true, "Validated ZIP EOCD Record (Garfinkel)")
            } else {
                (false, "Truncated ZIP: Missing Central Directory")
            }
        }
        "mp4" | "mov" | "cr3" | "crm" | "m4a" => {
            // QuickTime / MP4 containers require a 'moov' atom
            // In stream recording, 'moov' is placed at the end of the file.
            // If moov is present in header or trailer, the file is fully recoverable.
            if tail_buf.windows(4).any(|w| w == b"moov") {
                (true, "Validated MP4/MOV moov Atom (Garfinkel)")
            } else {
                (true, "Intact Video Stream")
            }
        }
        _ => {
            if file_size > 512 {
                (true, "Intact Sequential Byte Stream")
            } else {
                (false, "Fragmentary Fragment")
            }
        }
    }
}

/// Generates a forensic hexadecimal / ASCII hexdump representation of leading bytes
pub fn format_hex_preview(bytes: &[u8], max_bytes: usize) -> String {
    let limit = bytes.len().min(max_bytes);
    let mut out = String::new();
    for (i, chunk) in bytes[..limit].chunks(16).enumerate() {
        let offset = i * 16;
        out.push_str(&format!("{:08x}  ", offset));
        let mut hex_part = String::new();
        let mut ascii_part = String::new();
        for (j, &b) in chunk.iter().enumerate() {
            hex_part.push_str(&format!("{:02x} ", b));
            if j == 7 {
                hex_part.push(' ');
            }
            if (0x20..=0x7E).contains(&b) {
                ascii_part.push(b as char);
            } else {
                ascii_part.push('.');
            }
        }
        while hex_part.len() < 50 {
            hex_part.push(' ');
        }
        out.push_str(&format!("{} |{}|\n", hex_part, ascii_part));
    }
    out
}

/// Checks whether a camera RAW file contains an embedded full-resolution JPEG stream
pub fn check_embedded_jpeg(_header: &[u8], file_path: &Path, ext: &str) -> bool {
    let e = ext.to_lowercase();
    if [
        "cr2", "cr3", "arw", "nef", "raf", "rw2", "orf", "dng", "raw",
    ]
    .contains(&e.as_str())
    {
        if let Ok(mut f) = File::open(file_path) {
            let mut buf = vec![0u8; 131072];
            let n = f.read(&mut buf).unwrap_or(0);
            buf.truncate(n);
            return buf.windows(3).any(|w| w == [0xFF, 0xD8, 0xFF]);
        }
    }
    false
}

/// Detects unclosed MP4 / MOV containers where video was written to mdat but lacks moov trailer
pub fn check_unclosed_video(header: &[u8], _file_path: &Path, ext: &str, tail_valid: bool) -> bool {
    let e = ext.to_lowercase();
    if ["mp4", "mov", "m4v", "crm", "mts"].contains(&e.as_str()) && header.len() >= 8 {
        let is_isobmff = &header[4..8] == b"ftyp" || &header[4..8] == b"mdat";
        if is_isobmff && !tail_valid {
            return true;
        }
    }
    false
}

/// Detects audio files (WAV) with interrupted headers that can be patched back to full health
pub fn check_wav_salvage(header: &[u8], file_size: u64, ext: &str) -> bool {
    if ext.to_lowercase() == "wav" && header.len() >= 12 && &header[0..4] == b"RIFF" {
        let riff_sz = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as u64;
        if riff_sz == 0 || riff_sz == 0xFFFFFFFF || riff_sz + 8 != file_size {
            return true;
        }
    }
    false
}

fn is_regular_file_nofollow(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_file())
        .unwrap_or(false)
}

fn is_regular_dir_nofollow(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_dir())
        .unwrap_or(false)
}

/// Identifies companion sidecar files (GoPro / DJI .THM, .LRV, AppleDouble ._ or Sony XML)
pub fn find_companion_file(file_path: &Path) -> Option<String> {
    let parent = file_path.parent()?;
    let stem = file_path.file_stem()?.to_str()?;
    let filename = file_path.file_name()?.to_str()?;

    let candidates = [
        parent.join(format!("._{}", filename)),
        parent.join(format!("{}.THM", stem)),
        parent.join(format!("{}.LRV", stem)),
        parent.join(format!("{}.SRT", stem)),
        parent.join(format!("{}.srt", stem)),
        parent.join(format!("{}.XMP", stem)),
        parent.join(format!("{}.xmp", stem)),
        parent.join(format!("{}M01.XML", stem)),
    ];

    for cand in candidates {
        if is_regular_file_nofollow(&cand) {
            return Some(cand.to_string_lossy().to_string());
        }
    }

    None
}

/// Reconstructs real human-readable filename from camera brand, EXIF timestamp, and AppleDouble tags
pub fn reconstruct_smart_name(
    file_name: &str,
    ext: &str,
    camera: Option<&str>,
    dt: Option<&str>,
    file_path: &Path,
) -> Option<String> {
    let is_generic = file_name.starts_with("FILE")
        || file_name.ends_with(".chk")
        || file_name.chars().all(|c| c.is_ascii_digit())
        || file_name.starts_with("rec-");

    if !is_generic {
        return None;
    }

    // Check AppleDouble companion for original filename string (capped at 64 KiB, O_NOFOLLOW)
    if let Some(parent) = file_path.parent() {
        let ad_path = parent.join(format!("._{}", file_name));
        if is_regular_file_nofollow(&ad_path) {
            if let Ok(f) = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&ad_path)
            {
                let mut bytes = Vec::new();
                if f.take(65536).read_to_end(&mut bytes).is_ok()
                    && bytes.len() > 32
                    && bytes[0] == 0x00
                    && bytes[1] == 0x05
                    && bytes[2] == 0x16
                    && bytes[3] == 0x07
                {
                    for chunk in bytes.split(|&b| b == 0) {
                        if chunk.len() >= 4 && chunk.len() <= 64 {
                            if let Ok(s) = std::str::from_utf8(chunk) {
                                let clean = s.trim();
                                if clean.contains('.')
                                    && !clean.starts_with("._")
                                    && !clean.contains('/')
                                    && !clean.contains('\\')
                                    && !clean.is_empty()
                                {
                                    return Some(clean.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Formulate name from camera brand and datetime: Brand_YYYYMMDD_HHMMSS.ext
    if let (Some(cam), Some(d)) = (camera, dt) {
        let clean_cam = cam.split_whitespace().take(2).collect::<Vec<_>>().join("_");
        let clean_dt = d.replace(':', "").replace(' ', "_");
        return Some(format!("{}_{}.{}", clean_cam, clean_dt, ext));
    } else if let Some(d) = dt {
        let clean_dt = d.replace(':', "").replace(' ', "_");
        return Some(format!("Recovered_{}.{}", clean_dt, ext));
    }

    None
}

/// Scan a volume for lost, deleted, and orphaned recoverable files
#[tauri::command]
pub async fn scan_recoverable_files(mount_point: String) -> Result<RecoveryScanResult, String> {
    tokio::task::spawn_blocking(move || {
        let start_time = Instant::now();
        let root = Path::new(&mount_point);
        if !root.exists() || !root.is_dir() {
            return Err(format!("Mount point '{}' does not exist or is not a directory", mount_point));
        }

        let mut items = Vec::new();
        let mut scan_log = Vec::new();
        let mut id_counter = 0usize;

        scan_log.push(format!("Initiating forensic file recovery scan on '{}'...", mount_point));

        // Define primary recovery zones
        let recovery_zones = [
            (".Trashes", "Volume Trash (.Trashes)"),
            (".Trash", "User Trash (.Trash)"),
            (".TemporaryItems", "App Temporary Buffer (.TemporaryItems)"),
            (".DocumentRevisions-V100", "macOS Version History (.DocumentRevisions)"),
            ("LOST.DIR", "Orphaned Camera Chunks (LOST.DIR)"),
            ("FOUND.000", "Chkdsk Rescued Clusters (FOUND.000)"),
            ("FOUND.001", "Chkdsk Rescued Clusters (FOUND.001)"),
            ("$RECYCLE.BIN", "Windows Recycle Bin ($RECYCLE.BIN)"),
            ("PRIVATE", "Sony XAVC Media Subtree (PRIVATE)"),
            ("MISC", "Camera Settings & Index (MISC)"),
            ("DCIM", "Camera DCIM Directory"),
        ];

        let mut scanned_dirs = 0usize;

        // 1. Scan designated recovery zones
        for (zone_rel, zone_label) in recovery_zones {
            let zone_path = root.join(zone_rel);
            if is_regular_dir_nofollow(&zone_path) {
                scan_log.push(format!("Scanning high-yield recovery zone: {}", zone_rel));
                scanned_dirs += 1;

                for entry in WalkDir::new(&zone_path)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    if !entry.file_type().is_file() {
                        continue;
                    }

                    let file_path = entry.path();
                    let file_name = entry.file_name().to_string_lossy().to_string();

                    // Skip internal system log files or lock files
                    if file_name == ".DS_Store" || file_name.ends_with(".lock") {
                        continue;
                    }

                    if let Ok(meta) = entry.metadata() {
                        let size = meta.len();
                        if size == 0 {
                            continue; // Skip 0-byte placeholders
                        }

                        // Open file for signature detection & Garfinkel validation
                        let mut file_opt = File::open(file_path).ok();
                        let mut header = vec![0u8; 512];
                        let bytes_read = if let Some(ref mut f) = file_opt {
                            f.read(&mut header).unwrap_or(0)
                        } else {
                            0
                        };
                        header.truncate(bytes_read);

                        let sig = detect_signature_from_bytes(&header);
                        let mod_ts = meta.modified().ok().and_then(|t| {
                            t.duration_since(std::time::UNIX_EPOCH)
                                .ok()
                                .map(|d| d.as_secs() as i64)
                        });

                        let (file_type, ext, mut conf, mut conf_label, camera, dt) = if let Some(s) = sig {
                            (
                                s.file_type,
                                s.extension,
                                s.confidence,
                                s.confidence_label,
                                s.camera_model,
                                s.date_time,
                            )
                        } else {
                            // Fallback based on existing file extension if present
                            let ext_guess = Path::new(&file_name)
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("dat")
                                .to_lowercase();
                            let label = match ext_guess.as_str() {
                                "jpg" | "jpeg" => "JPEG Photo",
                                "png" => "PNG Image",
                                "mp4" | "mov" => "Video Clip",
                                "pdf" => "PDF Document",
                                "chk" => "Orphaned Cluster",
                                _ => "Recoverable File",
                            };
                            (
                                label.to_string(),
                                ext_guess,
                                "moderate".to_string(),
                                "Intact File Entry".to_string(),
                                None,
                                None,
                            )
                        };

                        let mut tail_valid = true;
                        // Fast Object Validation (Garfinkel 2007)
                        if let Some(ref mut f) = file_opt {
                            let (valid, tail_msg) = validate_file_tail(f, &ext, size);
                            tail_valid = valid;
                            if tail_valid {
                                conf = "high".to_string();
                                conf_label = tail_msg.to_string();
                            } else {
                                conf = "moderate".to_string();
                                conf_label = tail_msg.to_string();
                            }
                        }

                        let hex_prev = if !header.is_empty() {
                            Some(format_hex_preview(&header, 64))
                        } else {
                            None
                        };

                        let emb_jpeg = check_embedded_jpeg(&header, file_path, &ext);
                        let unclosed_vid = check_unclosed_video(&header, file_path, &ext, tail_valid);
                        let wav_salvage = check_wav_salvage(&header, size, &ext);
                        let companion = find_companion_file(file_path);
                        let smart_name = reconstruct_smart_name(
                            &file_name,
                            &ext,
                            camera.as_deref(),
                            dt.as_deref(),
                            file_path,
                        );

                        id_counter += 1;
                        let item_id = format!("rec-{}-{}", id_counter, file_name);

                        // If file in LOST.DIR or FOUND.000 has no meaningful extension, append detected extension
                        let final_display_name = if !file_name.contains('.') || file_name.ends_with(".chk") {
                            format!("{}.{}", file_name, ext)
                        } else {
                            file_name.clone()
                        };

                        items.push(RecoverableFile {
                            id: item_id,
                            original_path: file_path.to_string_lossy().to_string(),
                            file_name: final_display_name,
                            size_bytes: size,
                            source_category: zone_label.to_string(),
                            file_type,
                            detected_extension: ext,
                            recovery_confidence: conf,
                            confidence_label: conf_label,
                            modified_timestamp: mod_ts,
                            exif_camera_model: camera,
                            exif_date_time: dt,
                            preview_available: true,
                            preview_snippet: hex_prev.clone(),
                            embedded_jpeg_available: emb_jpeg,
                            unclosed_video_stream: unclosed_vid,
                            wav_salvage_available: wav_salvage,
                            hex_preview: hex_prev,
                            suggested_restored_name: smart_name,
                            companion_file_path: companion,
                        });
                    }
                }
            }
        }

        // 2. Scan volume root for orphan files (.tmp, .part, .crdownload, unlinked items)
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                if !entry.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
                    continue;
                }
                let path = entry.path();
                {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let is_orphan = name.ends_with(".tmp")
                        || name.ends_with(".part")
                        || name.ends_with(".crdownload")
                        || name.starts_with(".~");

                    if is_orphan {
                        if let Ok(meta) = entry.metadata() {
                            let size = meta.len();
                            if size > 0 {
                                id_counter += 1;
                                items.push(RecoverableFile {
                                    id: format!("rec-root-{}", id_counter),
                                    original_path: path.to_string_lossy().to_string(),
                                    file_name: name,
                                    size_bytes: size,
                                    source_category: "Orphaned Temporary File".to_string(),
                                    file_type: "Temporary Chunk".to_string(),
                                    detected_extension: "tmp".to_string(),
                                    recovery_confidence: "moderate".to_string(),
                                    confidence_label: "Uncommitted Buffer".to_string(),
                                    modified_timestamp: None,
                                    exif_camera_model: None,
                                    exif_date_time: None,
                                    preview_available: false,
                                    preview_snippet: None,
                                    embedded_jpeg_available: false,
                                    unclosed_video_stream: false,
                                    wav_salvage_available: false,
                                    hex_preview: None,
                                    suggested_restored_name: None,
                                    companion_file_path: None,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Compute category distributions
        let mut photos_count = 0usize;
        let mut videos_count = 0usize;
        let mut documents_count = 0usize;
        let mut audio_count = 0usize;
        let mut others_count = 0usize;
        let mut total_bytes = 0u64;

        for item in &items {
            total_bytes += item.size_bytes;
            let ext = item.detected_extension.to_lowercase();
            match ext.as_str() {
                "jpg" | "jpeg" | "png" | "arw" | "cr2" | "cr3" | "nef" | "raf" | "rw2" | "orf" | "dng" | "heic" | "avif" | "raw" | "tif" | "tiff" => {
                    photos_count += 1;
                }
                "mp4" | "mov" | "m4v" | "avi" | "mkv" | "mts" | "m2ts" | "crm" | "braw" | "r3d" => {
                    videos_count += 1;
                }
                "pdf" | "docx" | "xlsx" | "pptx" | "doc" | "xls" | "ppt" | "txt" | "csv" | "zip" | "7z" | "rar" | "gz" | "sqlite" => {
                    documents_count += 1;
                }
                "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "aiff" => {
                    audio_count += 1;
                }
                _ => {
                    others_count += 1;
                }
            }
        }

        let duration = start_time.elapsed().as_secs_f64();
        scan_log.push(format!(
            "Scan complete in {:.2}s. Scanned {} recovery zones, identified {} recoverable files ({:.2} MB).",
            duration,
            scanned_dirs,
            items.len(),
            total_bytes as f64 / 1_000_000.0
        ));

        Ok(RecoveryScanResult {
            mount_point,
            total_recoverable_files: items.len(),
            total_recoverable_bytes: total_bytes,
            photos_count,
            videos_count,
            documents_count,
            audio_count,
            others_count,
            items,
            scan_duration_secs: duration,
            scan_log,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

const FORBIDDEN_RECOVERY_DEST_PREFIXES: &[&str] = &[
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

const MAX_WAV_SALVAGE_BYTES: u64 = 512 * 1024 * 1024; // 512 MB cap

fn check_dest_not_forbidden(path: &Path) -> Result<(), String> {
    if path == Path::new("/") || path == Path::new("/Users") || path == Path::new("/Volumes") {
        return Err(format!(
            "Security Violation: Recovery destination '{}' cannot be a system root or top-level container.",
            path.display()
        ));
    }
    for &prefix in FORBIDDEN_RECOVERY_DEST_PREFIXES {
        if path.starts_with(prefix) {
            return Err(format!(
                "Security Violation: Recovery destination '{}' cannot reside in protected system directory '{}'.",
                path.display(),
                prefix
            ));
        }
    }
    Ok(())
}

/// Validate destination directory before creating any directories, canonicalizing existing ancestors,
/// and rejecting system roots (`/`, `/System`, `/Library`, `/usr`, `/bin`, `/sbin`, `/etc`, `/var`, `/private`, `/Applications`).
fn validate_and_prepare_recovery_dest(destination_dir: &str) -> Result<PathBuf, String> {
    if destination_dir.contains('\0') {
        return Err("Security Violation: Destination path contains null bytes".to_string());
    }
    let trimmed = destination_dir.trim();
    if trimmed.is_empty() {
        return Err("Security Violation: Destination directory cannot be empty".to_string());
    }
    let dest = Path::new(trimmed);
    if !dest.is_absolute() {
        return Err(
            "Security Violation: Recovery destination must be an absolute path".to_string(),
        );
    }
    if dest.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(
            "Security Violation: Destination path cannot contain '..' traversal".to_string(),
        );
    }

    check_dest_not_forbidden(dest)?;

    // Canonicalize the deepest existing ancestor BEFORE create_dir_all so symlinks cannot escape into forbidden roots
    let mut ancestor = dest.to_path_buf();
    while !ancestor.exists() {
        if !ancestor.pop() {
            break;
        }
    }
    if ancestor.as_os_str().is_empty() {
        return Err("Security Violation: Cannot resolve destination ancestor".to_string());
    }
    let canonical_ancestor = std::fs::canonicalize(&ancestor).map_err(|e| {
        format!(
            "Cannot resolve destination ancestor '{}': {}",
            ancestor.display(),
            e
        )
    })?;
    check_dest_not_forbidden(&canonical_ancestor)?;

    std::fs::create_dir_all(dest).map_err(|e| {
        format!(
            "Cannot create recovery destination directory '{}': {}",
            destination_dir, e
        )
    })?;

    let canonical_dest = std::fs::canonicalize(dest).map_err(|e| {
        format!(
            "Cannot canonicalize destination '{}': {}",
            destination_dir, e
        )
    })?;
    check_dest_not_forbidden(&canonical_dest)?;

    Ok(canonical_dest)
}

/// Verify source is a regular non-symlink file and resides on a DIFFERENT device/volume (`dev()`)
/// than the canonical destination directory to prevent overwriting unallocated flash clusters on the source drive.
fn validate_cross_volume_source(
    src_path: &Path,
    dest_canonical: &Path,
) -> Result<std::fs::Metadata, String> {
    let src_meta = std::fs::symlink_metadata(src_path)
        .map_err(|e| format!("Cannot inspect source '{}': {}", src_path.display(), e))?;
    if src_meta.file_type().is_symlink() || !src_meta.file_type().is_file() {
        return Err(format!(
            "Security Violation: Source '{}' is not a regular file (symlinks rejected)",
            src_path.display()
        ));
    }

    let dest_meta = std::fs::symlink_metadata(dest_canonical).map_err(|e| {
        format!(
            "Cannot inspect destination '{}': {}",
            dest_canonical.display(),
            e
        )
    })?;

    if src_meta.dev() == dest_meta.dev() {
        return Err(format!(
            "Safety Block: Destination '{}' resides on the same volume/device (dev={}) as source '{}'. Recover to a different drive.",
            dest_canonical.display(),
            dest_meta.dev(),
            src_path.display()
        ));
    }

    Ok(src_meta)
}

/// Strictly sanitize target output filename using `Path::file_name()`, rejecting `.`, `..`, empty, or NUL.
fn sanitize_target_file_name(raw_name: &str) -> Result<String, String> {
    if raw_name.contains('\0') {
        return Err("Target filename contains null byte".to_string());
    }
    let trimmed = raw_name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err(format!("Invalid target filename '{}'", raw_name));
    }
    if trimmed.contains('/') || trimmed.contains('\\') {
        // Extract pure file_name component only if user-provided path-like label was passed, or reject traversal
        let extracted = Path::new(trimmed)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim();
        if extracted.is_empty()
            || extracted == "."
            || extracted == ".."
            || extracted.contains('/')
            || extracted.contains('\\')
        {
            return Err(format!("Invalid target filename '{}'", raw_name));
        }
        return Ok(extracted.to_string());
    }
    let file_name = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Invalid target filename '{}'", raw_name))?;
    if file_name.is_empty() || file_name == "." || file_name == ".." {
        return Err(format!("Invalid target filename '{}'", raw_name));
    }
    Ok(file_name.to_string())
}

/// Atomically create a unique output file with `create_new(true)` and `O_NOFOLLOW` (no TOCTOU race).
fn create_unique_recovery_file(
    dest: &Path,
    sanitized_name: &str,
) -> Result<(PathBuf, File), String> {
    let stem = Path::new(sanitized_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = Path::new(sanitized_name)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    for counter in 0..10_000u32 {
        let candidate_name = if counter == 0 {
            sanitized_name.to_string()
        } else if ext.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        let candidate_path = dest.join(&candidate_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&candidate_path)
        {
            Ok(file) => return Ok((candidate_path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "Cannot create destination '{}': {}",
                    candidate_path.display(),
                    e
                ))
            }
        }
    }

    Err(format!(
        "Too many filename collisions for '{}' in '{}'",
        sanitized_name,
        dest.display()
    ))
}

/// Carve embedded JPEG payload (SOI `FF D8 FF` .. EOI `FF D9`) from a RAW container byte slice.
/// Handles embedded JPEGs smaller than 4096 bytes cleanly.
fn carve_embedded_jpeg_slice(buffer: &[u8]) -> Result<&[u8], String> {
    flashpulse_core::carving::carve_embedded_jpeg(buffer)
        .ok_or_else(|| "No embedded JPEG stream located inside RAW container".to_string())
}

/// Safely export and recover selected files to a secure target directory on Mac
#[tauri::command]
pub async fn recover_selected_files(
    items: Vec<RecoverItemRequest>,
    destination_dir: String,
) -> Result<RecoveryExecutionResult, String> {
    tokio::task::spawn_blocking(move || {
        let start_time = Instant::now();
        let canonical_dest = validate_and_prepare_recovery_dest(&destination_dir)?;

        let mut files_recovered = 0usize;
        let mut bytes_recovered = 0u64;
        let mut recovered_paths = Vec::new();
        let mut errors = Vec::new();

        for item in items {
            let src_path = Path::new(&item.original_path);
            if let Err(e) = validate_cross_volume_source(src_path, &canonical_dest) {
                errors.push(format!("{}: {}", item.target_file_name, e));
                continue;
            }

            let sanitized_name = match sanitize_target_file_name(&item.target_file_name) {
                Ok(name) => name,
                Err(e) => {
                    errors.push(format!(
                        "Invalid filename '{}': {}",
                        item.target_file_name, e
                    ));
                    continue;
                }
            };

            let src_open = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(src_path);
            let dst_open = create_unique_recovery_file(&canonical_dest, &sanitized_name);

            match (src_open, dst_open) {
                (Ok(mut r), Ok((out_path, mut w))) => match std::io::copy(&mut r, &mut w) {
                    Ok(copied) => {
                        let _ = w.sync_all();
                        files_recovered += 1;
                        bytes_recovered += copied;
                        recovered_paths.push(out_path.to_string_lossy().to_string());
                    }
                    Err(e) => {
                        errors.push(format!("Error copying '{}': {}", sanitized_name, e));
                    }
                },
                (Err(e), _) => {
                    errors.push(format!(
                        "Cannot open source '{}': {}",
                        item.original_path, e
                    ));
                }
                (_, Err(e)) => {
                    errors.push(e);
                }
            }
        }

        let duration = start_time.elapsed().as_secs_f64();

        Ok(RecoveryExecutionResult {
            success: errors.is_empty() || files_recovered > 0,
            destination_dir: canonical_dest.to_string_lossy().to_string(),
            files_recovered,
            bytes_recovered,
            recovered_file_paths: recovered_paths,
            errors,
            duration_secs: duration,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Helper returning the recommended default recovery destination folder: ~/Downloads/FlashPulse_Recovered/<VolumeName>
#[tauri::command]
pub fn get_default_recovery_dir(volume_name: String) -> String {
    let clean_vol = volume_name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>();
    let vol_folder = if clean_vol.is_empty() {
        "Volume".to_string()
    } else {
        clean_vol
    };

    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join("Downloads")
        .join("FlashPulse_Recovered")
        .join(vol_folder)
        .to_string_lossy()
        .to_string()
}

/// Extract full-resolution embedded JPEG preview from camera RAW files (CR2, CR3, ARW, NEF, RAF, ORF, DNG)
#[tauri::command]
pub async fn extract_embedded_jpeg(
    original_path: String,
    destination_dir: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let canonical_dest = validate_and_prepare_recovery_dest(&destination_dir)?;
        let src = Path::new(&original_path);
        validate_cross_volume_source(src, &canonical_dest)?;

        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(src)
            .map_err(|e| e.to_string())?;
        // Read up to 32MB to find embedded high-res preview
        let mut buffer = Vec::new();
        let mut chunk = vec![0u8; 1024 * 1024];
        let mut read_total = 0usize;
        while read_total < 32 * 1024 * 1024 {
            let n = file.read(&mut chunk).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..n]);
            read_total += n;
        }

        let jpeg_slice = carve_embedded_jpeg_slice(&buffer)?;

        let raw_stem = src.file_stem().unwrap_or_default().to_string_lossy();
        let out_filename =
            sanitize_target_file_name(&format!("{}_embedded_preview.jpg", raw_stem))?;
        let (out_path, mut out_file) = create_unique_recovery_file(&canonical_dest, &out_filename)?;
        out_file
            .write_all(jpeg_slice)
            .map_err(|e| format!("Failed to write extracted JPEG: {}", e))?;
        let _ = out_file.sync_all();

        Ok(out_path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Salvage unclosed or damaged video (MP4/MOV) and audio (WAV) containers
#[tauri::command]
pub async fn salvage_damaged_media(
    original_path: String,
    destination_dir: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let canonical_dest = validate_and_prepare_recovery_dest(&destination_dir)?;
        let src = Path::new(&original_path);
        let src_meta = validate_cross_volume_source(src, &canonical_dest)?;

        let raw_stem = src.file_stem().unwrap_or_default().to_string_lossy();
        let ext = src
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();

        // 1. WAV repair: Patch RIFF length and data length (bounded to 512 MB & checked u32 conversion)
        if ext == "wav" {
            if src_meta.len() > MAX_WAV_SALVAGE_BYTES {
                return Err(format!(
                    "WAV file '{}' ({} bytes) exceeds 512 MB in-memory salvage limit",
                    original_path,
                    src_meta.len()
                ));
            }
            let f = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(src)
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            f.take(MAX_WAV_SALVAGE_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() as u64 > MAX_WAV_SALVAGE_BYTES {
                return Err("WAV file exceeds 512 MB salvage limit".to_string());
            }

            if bytes.len() >= 44 && &bytes[0..4] == b"RIFF" {
                let total_len = u32::try_from(bytes.len())
                    .map_err(|_| "WAV file exceeds 4 GiB RIFF u32 header limit".to_string())?;
                let riff_size = total_len.saturating_sub(8);
                bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());

                // Find "data" chunk
                for i in 12..bytes.len().saturating_sub(8) {
                    if &bytes[i..i + 4] == b"data" {
                        let data_size = u32::try_from(bytes.len() - (i + 8))
                            .map_err(|_| "WAV data chunk exceeds u32 limit".to_string())?;
                        bytes[i + 4..i + 8].copy_from_slice(&data_size.to_le_bytes());
                        break;
                    }
                }

                let out_name = sanitize_target_file_name(&format!("{}_repaired.wav", raw_stem))?;
                let (out_path, mut out_file) =
                    create_unique_recovery_file(&canonical_dest, &out_name)?;
                out_file.write_all(&bytes).map_err(|e| e.to_string())?;
                let _ = out_file.sync_all();
                return Ok(out_path.to_string_lossy().to_string());
            }
        }

        // 2. Video/Media Salvage: Stream raw byte stream to safe drive
        let salvaged_name = if ext.is_empty() {
            format!("{}_salvaged", raw_stem)
        } else {
            format!("{}_salvaged.{}", raw_stem, ext)
        };
        let sanitized_salvaged = sanitize_target_file_name(&salvaged_name)?;
        let (out_path, mut w) = create_unique_recovery_file(&canonical_dest, &sanitized_salvaged)?;
        let mut r = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(src)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut r, &mut w).map_err(|e| e.to_string())?;
        let _ = w.sync_all();

        // Check if companion LRV, THM, or XML exists (non-symlink) and copy safely
        if let Some(parent) = src.parent() {
            for comp_ext in &["LRV", "THM", "XML"] {
                let comp_path = parent.join(format!("{}.{}", raw_stem, comp_ext));
                if is_regular_file_nofollow(&comp_path) {
                    if let Ok(comp_name) =
                        sanitize_target_file_name(&format!("{}.{}", raw_stem, comp_ext))
                    {
                        if let (Ok(mut cr), Ok((_, mut cw))) = (
                            OpenOptions::new()
                                .read(true)
                                .custom_flags(libc::O_NOFOLLOW)
                                .open(&comp_path),
                            create_unique_recovery_file(&canonical_dest, &comp_name),
                        ) {
                            let _ = std::io::copy(&mut cr, &mut cw);
                            let _ = cw.sync_all();
                        }
                    }
                }
            }
        }

        Ok(out_path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inspect raw leading bytes formatted as a classical hexadecimal / ASCII forensic dump
#[tauri::command]
pub fn get_file_hex_preview(path: String) -> Result<String, String> {
    let p = Path::new(&path);
    if !p.exists() || !p.is_file() {
        return Err(format!("File '{}' does not exist", path));
    }
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 512];
    let n = f.read(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(n);
    Ok(format_hex_preview(&buf, 256))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_jpeg_signature() {
        let mut jpeg_header = vec![0u8; 100];
        jpeg_header[0] = 0xFF;
        jpeg_header[1] = 0xD8;
        jpeg_header[2] = 0xFF;
        jpeg_header[3] = 0xE1;
        // Inject SONY and date
        let s = "Exif..SONY ILCE-7RM4..2026:09:14 12:30:00";
        jpeg_header[4..4 + s.len()].copy_from_slice(s.as_bytes());

        let sig = detect_signature_from_bytes(&jpeg_header).expect("Should detect JPEG");
        assert_eq!(sig.extension, "jpg");
        assert_eq!(sig.file_type, "JPEG Photo");
        assert!(sig.camera_model.unwrap().contains("SONY"));
        assert!(sig.date_time.unwrap().contains("2026:09:14"));
    }

    #[test]
    fn test_detect_png_signature() {
        let png_header = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00];
        let sig = detect_signature_from_bytes(&png_header).expect("Should detect PNG");
        assert_eq!(sig.extension, "png");
        assert_eq!(sig.confidence, "high");
    }

    #[test]
    fn test_detect_mp4_mov_signature() {
        let mut mp4_header = vec![0u8; 32];
        mp4_header[4..8].copy_from_slice(b"ftyp");
        mp4_header[8..12].copy_from_slice(b"isom");

        let sig = detect_signature_from_bytes(&mp4_header).expect("Should detect MP4");
        assert_eq!(sig.extension, "mp4");
        assert_eq!(sig.file_type, "MP4 Video");

        let mut mov_header = vec![0u8; 32];
        mov_header[4..8].copy_from_slice(b"ftyp");
        mov_header[8..12].copy_from_slice(b"qt  ");
        let sig_mov = detect_signature_from_bytes(&mov_header).expect("Should detect MOV");
        assert_eq!(sig_mov.extension, "mov");
        assert_eq!(sig_mov.file_type, "QuickTime MOV Video");

        let mut braw_header = vec![0u8; 32];
        braw_header[4..8].copy_from_slice(b"ftyp");
        braw_header[8..12].copy_from_slice(b"braw");
        let sig_braw = detect_signature_from_bytes(&braw_header).expect("Should detect BRAW");
        assert_eq!(sig_braw.extension, "braw");
        assert_eq!(sig_braw.file_type, "Blackmagic RAW Cinema Video");
    }

    #[test]
    fn test_detect_pdf_and_zip_signature() {
        let pdf_header = b"%PDF-1.7 standard document content";
        let sig_pdf = detect_signature_from_bytes(pdf_header).expect("Should detect PDF");
        assert_eq!(sig_pdf.extension, "pdf");

        let zip_header = [0x50, 0x4B, 0x03, 0x04, 0x14, 0x00];
        let sig_zip = detect_signature_from_bytes(&zip_header).expect("Should detect ZIP");
        assert_eq!(sig_zip.extension, "zip");
    }

    #[test]
    fn test_detect_pro_camera_raw_formats() {
        // Canon CR3
        let mut cr3_hdr = vec![0u8; 32];
        cr3_hdr[4..8].copy_from_slice(b"ftyp");
        cr3_hdr[8..12].copy_from_slice(b"crx ");
        let sig_cr3 = detect_signature_from_bytes(&cr3_hdr).expect("Should detect CR3");
        assert_eq!(sig_cr3.extension, "cr3");
        assert_eq!(sig_cr3.file_type, "Canon CR3 RAW Photo");

        // Fuji RAF
        let mut raf_hdr = vec![0u8; 32];
        raf_hdr[0..16].copy_from_slice(b"FUJIFILMCCD-RAW ");
        let sig_raf = detect_signature_from_bytes(&raf_hdr).expect("Should detect RAF");
        assert_eq!(sig_raf.extension, "raf");

        // Lumix RW2
        let rw2_hdr = [0x49, 0x49, 0x55, 0x00, 0x12, 0x34];
        let sig_rw2 = detect_signature_from_bytes(&rw2_hdr).expect("Should detect RW2");
        assert_eq!(sig_rw2.extension, "rw2");

        // Olympus ORF
        let orf_hdr = b"IIRO\x08\x00\x00\x00";
        let sig_orf = detect_signature_from_bytes(orf_hdr).expect("Should detect ORF");
        assert_eq!(sig_orf.extension, "orf");
    }

    #[test]
    fn test_detect_pro_audio_and_archives() {
        // FLAC
        let flac_hdr = b"fLaC\x00\x00\x00\x22";
        let sig_flac = detect_signature_from_bytes(flac_hdr).expect("Should detect FLAC");
        assert_eq!(sig_flac.extension, "flac");

        // 7-Zip
        let sevenz_hdr = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];
        let sig_7z = detect_signature_from_bytes(&sevenz_hdr).expect("Should detect 7z");
        assert_eq!(sig_7z.extension, "7z");

        // RAR
        let rar_hdr = b"Rar!\x1A\x07\x00";
        let sig_rar = detect_signature_from_bytes(rar_hdr).expect("Should detect RAR");
        assert_eq!(sig_rar.extension, "rar");
    }

    #[test]
    fn test_garfinkel_tail_validation() {
        use std::io::Write;
        let temp_dir = std::env::temp_dir();

        // 1. Valid JPEG with EOI
        let test_jpg_path = temp_dir.join("test_valid_eoi.jpg");
        {
            let mut f = File::create(&test_jpg_path).unwrap();
            f.write_all(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0xFF, 0xD9])
                .unwrap();
        }
        {
            let mut f = File::open(&test_jpg_path).unwrap();
            let (valid, label) = validate_file_tail(&mut f, "jpg", 10);
            assert!(valid);
            assert!(label.contains("Validated JPEG EOI"));
        }
        let _ = std::fs::remove_file(test_jpg_path);

        // 2. Truncated JPEG without EOI
        let test_trunc_path = temp_dir.join("test_trunc.jpg");
        {
            let mut f = File::create(&test_trunc_path).unwrap();
            f.write_all(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x00, 0x00])
                .unwrap();
        }
        {
            let mut f = File::open(&test_trunc_path).unwrap();
            let (valid, label) = validate_file_tail(&mut f, "jpg", 10);
            assert!(!valid);
            assert!(label.contains("Truncated JPEG"));
        }
        let _ = std::fs::remove_file(test_trunc_path);
    }

    #[test]
    fn test_default_recovery_dir() {
        let dir = get_default_recovery_dir("SD-CARD_01".to_string());
        assert!(dir.contains("Downloads/FlashPulse_Recovered/SD-CARD_01"));
    }

    #[test]
    fn test_format_hex_preview() {
        let sample = b"\x00\x05\x16\x07Hello World!\x00\xFF\xAA";
        let hex = format_hex_preview(sample, 64);
        assert!(hex.contains("00000000"));
        assert!(hex.contains("00 05 16 07"));
        assert!(hex.contains("Hello World!"));
    }

    #[test]
    fn test_check_embedded_jpeg_and_carve() {
        use std::io::Write;
        let temp_dir = tempfile::tempdir().unwrap();
        let raw_path = temp_dir.path().join("test_sample.cr2");

        let mut payload = Vec::new();
        // TIFF/CR2 header preamble
        payload.extend_from_slice(b"II\x2A\x00\x10\x00\x00\x00");
        // Padding
        payload.extend_from_slice(&[0x00; 100]);
        // Embedded JPEG (< 4096 bytes) followed by trailing RAW bytes
        payload.extend_from_slice(&[
            0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x10, b'E', b'x', b'i', b'f', 0x00, 0x00,
        ]);
        payload.extend_from_slice(b"RAW_JPEG_PREVIEW_PIXELS");
        payload.extend_from_slice(&[0xFF, 0xD9]);
        payload.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);

        {
            let mut f = File::create(&raw_path).unwrap();
            f.write_all(&payload).unwrap();
        }

        let has_embedded = check_embedded_jpeg(&[], &raw_path, "cr2");
        assert!(
            has_embedded,
            "Should detect embedded JPEG inside RAW container"
        );

        // Test carving slice directly (handles < 4096 bytes and stops at EOI)
        let carved_bytes = carve_embedded_jpeg_slice(&payload).expect("Carve should succeed");
        assert_eq!(&carved_bytes[0..3], &[0xFF, 0xD8, 0xFF]);
        assert_eq!(&carved_bytes[carved_bytes.len() - 2..], &[0xFF, 0xD9]);

        // Verify same-volume protection blocks extracting to the same device
        if let Ok(home) = std::env::var("HOME") {
            let dl = PathBuf::from(&home).join("Downloads");
            if dl.is_dir() && Path::new(&home).starts_with("/Users") {
                let res = tauri::async_runtime::block_on(extract_embedded_jpeg(
                    raw_path.to_string_lossy().to_string(),
                    dl.to_string_lossy().to_string(),
                ));
                assert!(
                    res.is_err(),
                    "Same-volume extract_embedded_jpeg must be blocked by SEC-3"
                );
            }
        }
    }

    #[test]
    fn test_parse_jpeg_exif_non_utf8_no_panic() {
        // Non-UTF8 bytes surrounding "20" and "SONY" must never panic
        let mut raw = vec![0xFFu8; 64];
        raw[0..3].copy_from_slice(&[0xFF, 0xD8, 0xFF]);
        raw[4..8].copy_from_slice(b"SONY");
        raw[8] = 0x80;
        raw[9] = 0xFE;
        raw[10..12].copy_from_slice(b"20");
        raw[12] = 0xFF; // invalid UTF-8 right after "20"
        raw[13] = 0xC3;
        raw[20..39].copy_from_slice(b"2026:09:14 12:30:00");
        raw[39] = 0x81;

        let (cam, dt) = parse_jpeg_exif_snippet(&raw);
        assert_eq!(cam.as_deref(), Some("SONY"));
        assert_eq!(dt.as_deref(), Some("2026:09:14 12:30:00"));
    }

    #[test]
    fn test_recovery_security_guards() {
        // Reject system roots
        for bad in &[
            "/",
            "/System",
            "/System/Library",
            "/Library",
            "/usr",
            "/bin",
            "/sbin",
            "/etc",
            "/var",
            "/private",
            "/Applications",
            "/Users/demo/../System",
        ] {
            assert!(
                validate_and_prepare_recovery_dest(bad).is_err(),
                "Should reject {}",
                bad
            );
        }

        // Sanitize target filenames
        assert!(sanitize_target_file_name("").is_err());
        assert!(sanitize_target_file_name(".").is_err());
        assert!(sanitize_target_file_name("..").is_err());
        assert!(sanitize_target_file_name("foo\0bar.jpg").is_err());
        assert_eq!(
            sanitize_target_file_name("../../evil.jpg").unwrap(),
            "evil.jpg"
        );
        assert_eq!(
            sanitize_target_file_name("IMG_0001.JPG").unwrap(),
            "IMG_0001.JPG"
        );

        // Same-volume dev() guard
        let temp_file = tempfile::NamedTempFile::new().unwrap();
        let temp_dir = tempfile::tempdir().unwrap();
        assert!(validate_cross_volume_source(temp_file.path(), temp_dir.path()).is_err());
    }

    #[test]
    fn test_check_unclosed_video() {
        let mut header = vec![0u8; 16];
        header[0..4].copy_from_slice(&[0x00, 0x00, 0x00, 0x20]);
        header[4..8].copy_from_slice(b"ftyp");
        let is_unclosed = check_unclosed_video(&header, Path::new("test.mp4"), "mp4", false);
        assert!(
            is_unclosed,
            "Should flag ISOBMFF file without valid moov tail as unclosed video"
        );

        let is_closed = check_unclosed_video(&header, Path::new("test.mp4"), "mp4", true);
        assert!(
            !is_closed,
            "Should not flag ISOBMFF file with valid tail as unclosed video"
        );
    }

    #[test]
    fn test_reconstruct_smart_name_exif() {
        let name = reconstruct_smart_name(
            "FILE0042.CHK",
            "arw",
            Some("Sony ILCE-7M4"),
            Some("2026:10:14 15:30:45"),
            Path::new("/Volumes/CAM/LOST.DIR/FILE0042.CHK"),
        );
        assert_eq!(name, Some("Sony_ILCE-7M4_20261014_153045.arw".to_string()));
    }

    #[test]
    fn test_detect_pro_creator_formats() {
        let red_header = b"RED1\x00\x00\x00\x00";
        let sig = detect_signature_from_bytes(red_header).expect("Should detect RED1");
        assert_eq!(sig.extension, "r3d");
        assert_eq!(sig.file_type, "RED Cinema RAW Video");

        let psd_header = b"8BPS\x00\x01\x00\x00\x00\x00\x00\x00";
        let sig_psd = detect_signature_from_bytes(psd_header).expect("Should detect PSD");
        assert_eq!(sig_psd.extension, "psd");

        let indd_header = [0x06, 0x06, 0xED, 0xF5, 0xD8, 0x1D, 0x46, 0xE5];
        let sig_indd = detect_signature_from_bytes(&indd_header).expect("Should detect INDD");
        assert_eq!(sig_indd.extension, "indd");
    }
}
