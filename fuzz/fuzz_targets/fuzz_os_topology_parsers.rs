#![no_main]

use flashpulse_core::os_traits::parse_lsblk_blockdevices;
use flashpulse_core::validation::extract_apfs_backing_whole_disks;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let disks = extract_apfs_backing_whole_disks(data);
    for d in disks {
        assert!(!d.is_empty());
    }
    let _ = parse_lsblk_blockdevices(data);
});
