# Fuzzing Harnesses (`flashpulse-core`)

`fuzz/` is excluded from the default Cargo workspace so stable `cargo test --workspace` and CI never require nightly `libfuzzer-sys`.

## Targets

1. `fuzz_carving_jpeg_exif`: Exercises SD CRC7 (`<= 0x7F`), pattern verification, EXIF tag extraction, signature detection, and bounded embedded JPEG carving on arbitrary byte slices.
2. `fuzz_os_topology_parsers`: Feeds untrusted bytes into Apple `diskutil` XML plist parser (`extract_apfs_backing_whole_disks`) and Linux `lsblk` JSON parser (`parse_lsblk_blockdevices`).
3. `fuzz_path_guard`: Fuzzes deletion path policies (`validate_raw_deletion_path`, `validate_deletion_path_policy`), recovery destination checks, and recovery filename sanitization.
4. `fuzz_validators`: Fuzzes BSD/Linux device/partition validators, Time Machine snapshot grammar, FAT/ExFAT volume label sanitization, API key validation, and HTTPS SSRF checks.

## Running Locally

Requires Rust nightly + `cargo-fuzz`:

```bash
cargo install cargo-fuzz
cargo +nightly fuzz run fuzz_validators -- -max_total_time=30
cargo +nightly fuzz run fuzz_os_topology_parsers -- -max_total_time=30
cargo +nightly fuzz run fuzz_carving_jpeg_exif -- -max_total_time=30
cargo +nightly fuzz run fuzz_path_guard -- -max_total_time=30
```
