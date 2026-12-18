//! Pure-Rust SD card register and manufacturer/controller decoding.
//!
//! Centralizes the shared MID lookup tables, controller architecture metadata,
//! and bounds-checked CSD hex parsing so `health` and `commands::sd_card` cannot
//! drift apart. Re-exports [`compute_crc7`] from [`crate::carving`] as the single
//! source of truth.

pub use crate::carving::compute_crc7;

/// Decoded controller architecture metadata for a given SD Manufacturer ID (MID).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdControllerIntel {
    pub architecture: &'static str,
    pub core: &'static str,
    pub wear_leveling: &'static str,
    pub wear_tier: &'static str,
    pub notes: &'static str,
}

/// Parses an ASCII hex MID string (with optional surrounding whitespace and
/// `0x`/`0X` prefix) into a single byte without heap allocation.
#[inline]
pub fn normalize_mid_byte(mid_hex: &str) -> Option<u8> {
    let trimmed = mid_hex.trim().as_bytes();
    let hex =
        if trimmed.len() >= 2 && trimmed[0] == b'0' && (trimmed[1] == b'x' || trimmed[1] == b'X') {
            &trimmed[2..]
        } else {
            trimmed
        };
    if hex.is_empty() || hex.len() > 2 {
        return None;
    }
    let mut val: u8 = 0;
    for &b in hex {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        };
        val = (val << 4) | digit;
    }
    Some(val)
}

/// Decode SD Association / JEDEC Manufacturer ID (MID) into `(display_name, oem_code)`.
pub fn decode_manufacturer_id(mid_hex: &str) -> (&'static str, &'static str) {
    match normalize_mid_byte(mid_hex) {
        Some(0x01) => ("Panasonic", "PN"),
        Some(0x02) => ("Kingston / Toshiba", "KS"),
        Some(0x03) => ("SanDisk", "SD"),
        Some(0x13) => ("Kioxia / Toshiba", "TM"),
        Some(0x1b) => ("Samsung", "SM"),
        Some(0x1d) => ("Corsair", "CS"),
        Some(0x27) => ("Phison", "PH"),
        Some(0x28) => ("Lexar / Micron", "LX"),
        Some(0x31) => ("Silicon Power", "SP"),
        Some(0x41) => ("Kingston Technology", "KG"),
        Some(0x45) => ("Adata", "AD"),
        Some(0x74) => ("Transcend", "TS"),
        Some(0x76) => ("Patriot", "PE"),
        Some(0x82) => ("Sony", "SN"),
        Some(0x89) => ("Intel / Micron", "IM"),
        Some(0x9c) => ("Angelbird", "AB"),
        Some(0xad) => ("SK Hynix", "SK"),
        Some(0xef) => ("Winbond", "WB"),
        _ => ("Generic / Unbranded", "??"),
    }
}

/// Decode SD Manufacturer ID (MID) into the formal vendor label used in drive health reports.
pub fn decode_sd_manufacturer_name(mid_hex: &str) -> &'static str {
    match normalize_mid_byte(mid_hex) {
        Some(0x1b) => "Samsung Semiconductor",
        Some(0x03) => "SanDisk",
        Some(0x13) => "Toshiba / Kioxia",
        Some(0x27) => "Phison Electronics",
        Some(0x28) => "Lexar / Longsys",
        Some(0x1d) => "Corsair",
        Some(0x74) => "Transcend",
        Some(0x02 | 0x41) => "Kingston Technology",
        Some(0x89) => "Intel / Micron",
        Some(0xad) => "SK Hynix",
        Some(0xef) => "Winbond",
        _ => "Standard SD Vendor",
    }
}

/// Decode controller architecture, core, and wear-leveling tier from a hex MID byte.
pub fn decode_controller_intel(mid_hex: &str) -> SdControllerIntel {
    match normalize_mid_byte(mid_hex) {
        Some(0x1b) => SdControllerIntel {
            architecture: "Samsung Dual-Core ARM Cortex-R / Proprietary 32-bit FTL",
            core: "Dual-Core 32-bit ARM Cortex-R",
            wear_leveling: "Tier A (Global Static & Dynamic Wear Leveling, Hardware Bad-Block Remap)",
            wear_tier: "Tier A",
            notes: "Samsung in-house ASIC controllers feature hardware dual-core ARM CPUs running deterministic wear-leveling firmware. Factory bad blocks (typically 15-25% from wafer fab) are remapped via hardware look-up tables with minimal write amplification (Bunnie Huang & Sean Cross, 30C3).",
        },
        Some(0x03) => SdControllerIntel {
            architecture: "SanDisk / Western Digital Proprietary 32-bit RISC FTL Engine",
            core: "32-bit RISC Microcontroller Core",
            wear_leveling: "Tier A (Global Static Wear Leveling & Background Block Refresh)",
            wear_tier: "Tier A",
            notes: "SanDisk cards contain custom high-efficiency 32-bit RISC microcontrollers. Firmware continuously monitors unselected wordline charge drift and autonomously migrates cold data to worn blocks before retention fails.",
        },
        Some(0x27) => SdControllerIntel {
            architecture: "Phison PS8210 / PS8035 Series (Embedded 32-bit RISC / 8051)",
            core: "32-bit RISC Core with DSP Acceleration",
            wear_leveling: "Tier B+ (Dynamic & Static Wear Leveling, Updatable ISP Firmware)",
            wear_tier: "Tier B+",
            notes: "Phison controllers are widely deployed in prosumer and industrial SD cards. They feature an embedded 32-bit RISC processor with external In-System Programming (ISP) flash and strong BCH/LDPC ECC engines.",
        },
        Some(0x13) => SdControllerIntel {
            architecture: "Kioxia / Toshiba BiCS Controller (Custom 32-bit ARM Architecture)",
            core: "Custom 32-bit ARM Core",
            wear_leveling: "Tier A (Global Static Wear Leveling & Charge-Pump Regulated)",
            wear_tier: "Tier A",
            notes: "Toshiba/Kioxia BiCS 3D NAND controllers utilize ARM-based embedded controllers designed for high write endurance and thermal charge-pump regulation.",
        },
        Some(0x74) => SdControllerIntel {
            architecture: "Transcend / SMI SM268x Series (Silicon Motion 32-bit ARM RISC)",
            core: "Silicon Motion 32-bit ARM RISC",
            wear_leveling: "Tier B+ (Global Dynamic Wear Leveling, Page-Level Mapping)",
            wear_tier: "Tier B+",
            notes: "Silicon Motion (SMI) microcontrollers feature 32-bit RISC cores with dynamic wear leveling and hardware page-level mapping tables.",
        },
        Some(0x01) => SdControllerIntel {
            architecture: "Panasonic Industrial Tough-Engine (32-bit Real-Time Controller)",
            core: "32-bit Industrial ARM Microcontroller",
            wear_leveling: "Tier A+ (Dual-Partition Redundant FTL, Power-Fail Immune)",
            wear_tier: "Tier A+",
            notes: "Panasonic industrial cards feature hardware supercapacitors or autonomous power-fail safe state commit engines, preventing FTL corruption during sudden loss of power.",
        },
        Some(0x02 | 0x41) => SdControllerIntel {
            architecture: "Kingston SDB Controller Series (Custom 32-bit RISC Engine)",
            core: "32-bit RISC Architecture",
            wear_leveling: "Tier B (Standard Dynamic & Static Wear Leveling)",
            wear_tier: "Tier B",
            notes: "Kingston controllers balance write amplification and ECC latency for mainstream video recording and sequential photo captures.",
        },
        Some(0x82 | 0x9c) => SdControllerIntel {
            architecture: "AppoTech AX211 / AX215 (8051 8-bit Microcontroller Core)",
            core: "8-bit 8051 Legacy Microcontroller Core",
            wear_leveling: "Tier C (Coarse / Localized Dynamic-Only Wear Leveling)",
            wear_tier: "Tier C",
            notes: "AppoTech AX211/AX215 controllers use an 8-bit 8051 core (Bunnie Huang & Sean Cross 30C3). They rely on naive dynamic wear-leveling that thrashes active erase blocks when localized writes occur, making them vulnerable to early burnout under repeated small file writes.",
        },
        _ => SdControllerIntel {
            architecture: "Standard Embedded Microcontroller (ARM / 8051 FTL Architecture)",
            core: "Embedded ARM / 8051 Microcontroller",
            wear_leveling: "Tier B (Standard Dynamic Wear Leveling)",
            wear_tier: "Tier B",
            notes: "Contains an embedded autonomous microcontroller running custom FTL firmware that manages bad block remapping and defect tables transparently from the OS (Bunnie Huang & Sean Cross 30C3).",
        },
    }
}

/// Decode a single ASCII hex nibble without allocation.
#[inline]
fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decode two ASCII hex bytes into a single byte without allocation or panicking.
#[inline]
pub fn parse_hex_pair(hi: u8, lo: u8) -> Option<u8> {
    Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?)
}

/// Parse a whitespace-separated hex register dump safely without panicking on
/// odd lengths, invalid hex digits, or non-ASCII bytes.
pub fn parse_csd_hex_bytes(raw_hex: &str) -> (String, Vec<u8>) {
    let hex_str: String = raw_hex.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes: Vec<u8> = hex_str
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|&[hi, lo]| parse_hex_pair(hi, lo))
        .collect();
    (hex_str, bytes)
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(8)]
    fn proof_decode_manufacturer_id_no_panic_and_nonempty() {
        let buf: [u8; 6] = kani::any();
        for &b in &buf {
            kani::assume(b.is_ascii());
        }
        let len: usize = kani::any();
        kani::assume(len <= buf.len());
        if let Ok(s) = std::str::from_utf8(&buf[..len]) {
            let (name, oem) = decode_manufacturer_id(s);
            assert!(!name.is_empty());
            assert!(!oem.is_empty());
            let health_name = decode_sd_manufacturer_name(s);
            assert!(!health_name.is_empty());
            let intel = decode_controller_intel(s);
            assert!(!intel.wear_tier.is_empty());
        }
    }

    #[kani::proof]
    fn proof_parse_hex_pair_total_and_exact() {
        let hi: u8 = kani::any();
        let lo: u8 = kani::any();
        let res = parse_hex_pair(hi, lo);
        let hi_ok = hi.is_ascii_hexdigit();
        let lo_ok = lo.is_ascii_hexdigit();
        assert_eq!(res.is_some(), hi_ok && lo_ok);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_mid_byte_handles_case_prefix_and_invalid() {
        assert_eq!(normalize_mid_byte("0x1b"), Some(0x1b));
        assert_eq!(normalize_mid_byte("  0X1B "), Some(0x1b));
        assert_eq!(normalize_mid_byte("03"), Some(0x03));
        assert_eq!(normalize_mid_byte("3"), Some(0x03));
        assert_eq!(normalize_mid_byte("generic"), None);
        assert_eq!(normalize_mid_byte(""), None);
        assert_eq!(normalize_mid_byte("0x123"), None);
        assert_eq!(normalize_mid_byte("0x"), None);
        assert_eq!(normalize_mid_byte("zz"), None);
    }

    #[test]
    fn manufacturer_decoders_match_expected_labels() {
        assert_eq!(decode_manufacturer_id("0x1b"), ("Samsung", "SM"));
        assert_eq!(decode_manufacturer_id("0x03"), ("SanDisk", "SD"));
        assert_eq!(decode_manufacturer_id("0x01"), ("Panasonic", "PN"));
        assert_eq!(
            decode_manufacturer_id("unknown"),
            ("Generic / Unbranded", "??")
        );

        assert_eq!(decode_sd_manufacturer_name("0x1b"), "Samsung Semiconductor");
        assert_eq!(decode_sd_manufacturer_name("0x03"), "SanDisk");
        assert_eq!(decode_sd_manufacturer_name("0x13"), "Toshiba / Kioxia");
        assert_eq!(decode_sd_manufacturer_name("0x27"), "Phison Electronics");
        assert_eq!(decode_sd_manufacturer_name("0x28"), "Lexar / Longsys");
        assert_eq!(decode_sd_manufacturer_name("0x02"), "Kingston Technology");
        assert_eq!(decode_sd_manufacturer_name("0x41"), "Kingston Technology");
        assert_eq!(decode_sd_manufacturer_name("invalid"), "Standard SD Vendor");
    }

    #[test]
    fn parse_csd_hex_bytes_handles_whitespace_odd_len_and_utf8() {
        let (hex_str, bytes) = parse_csd_hex_bytes("40 0E 00 32 5");
        assert_eq!(hex_str, "400E00325");
        assert_eq!(bytes, vec![0x40, 0x0e, 0x00, 0x32]);

        let (utf8_hex, utf8_bytes) = parse_csd_hex_bytes("é0 ab zz");
        assert_eq!(utf8_hex, "é0abzz");
        // UTF-8 "é" is 2 bytes, so byte chunks are ["é"], ["0a"], ["bz"].
        assert_eq!(utf8_bytes, vec![0x0a]);

        let (utf8_aligned_hex, utf8_aligned_bytes) = parse_csd_hex_bytes("é ab zz");
        assert_eq!(utf8_aligned_hex, "éabzz");
        assert_eq!(utf8_aligned_bytes, vec![0xab]);
    }

    #[test]
    fn crc7_reexport_matches_sd_cmd0() {
        assert_eq!(compute_crc7(&[0x40, 0x00, 0x00, 0x00, 0x00]), 0x4A);
    }
}
