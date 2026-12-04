//! Mockable OS command traits and pure removable-drive safety firewall.

use crate::validation::{strip_partition_to_whole_disk, validate_bsd_partition};
use plist::Dictionary;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Component, Path};

/// Abstraction over `diskutil info -plist <target>` for deterministic fault-injection testing.
pub trait DiskCommandRunner {
    /// Execute `diskutil info -plist <target>` and return raw plist bytes.
    fn diskutil_info_plist(&self, target: &str) -> Result<Vec<u8>, String>;
}

/// Production [`DiskCommandRunner`] invoking macOS `diskutil info -plist`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemDiskCommandRunner;

impl DiskCommandRunner for SystemDiskCommandRunner {
    fn diskutil_info_plist(&self, target: &str) -> Result<Vec<u8>, String> {
        let output = std::process::Command::new("diskutil")
            .args(["info", "-plist", target])
            .output()
            .map_err(|e| format!("Failed to invoke diskutil info for '{}': {}", target, e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("diskutil info failed for '{}': {}", target, stderr));
        }

        Ok(output.stdout)
    }
}

/// Metadata returned once a partition passes all removable-drive safety invariants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedRemovableDevice {
    pub device_node: String,
    pub parent_whole_disk: String,
    pub mount_point: Option<String>,
    pub bus_protocol: String,
}

fn parse_plist_dict(bytes: &[u8], label: &str) -> Result<Dictionary, String> {
    if bytes.is_empty() {
        return Err(format!(
            "Empty plist response from diskutil for '{}'",
            label
        ));
    }
    let val = plist::from_bytes::<plist::Value>(bytes)
        .or_else(|_| plist::Value::from_reader_xml(Cursor::new(bytes)))
        .map_err(|e| format!("Failed to parse diskutil plist for '{}': {}", label, e))?;
    val.into_dictionary()
        .ok_or_else(|| format!("Expected root <dict> in diskutil plist for '{}'", label))
}

fn validate_lexical_volumes_mount(mount_point: &str) -> Result<String, String> {
    if mount_point.contains('\0') {
        return Err("Security Violation: Mount point contains null bytes".to_string());
    }
    let trimmed = mount_point.trim();
    if trimmed.is_empty() {
        return Err("Mount point cannot be empty".to_string());
    }

    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(format!(
            "Security Violation: Mount point '{}' must be absolute",
            trimmed
        ));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Security Violation: Mount point cannot contain '..' traversal".to_string());
    }

    let normalized = trimmed.trim_end_matches('/');
    let norm_path = Path::new(normalized);
    let comps: Vec<Component<'_>> = norm_path.components().collect();
    // Must be /Volumes/<name> (at least RootDir, Normal("Volumes"), Normal(<name>))
    if comps.len() < 3 {
        return Err(format!(
            "Security Violation: Removable mount point '{}' must reside under /Volumes/<volume>",
            trimmed
        ));
    }
    match (comps.first(), comps.get(1)) {
        (Some(Component::RootDir), Some(Component::Normal(top))) if *top == "Volumes" => {}
        _ => {
            return Err(format!(
                "Security Violation: Removable mount point '{}' must reside under /Volumes/<volume>",
                trimmed
            ));
        }
    }

    Ok(normalized.to_string())
}

fn checked_parent(dict: &Dictionary) -> Result<&str, String> {
    let parent = dict
        .get("ParentWholeDisk")
        .and_then(|v| v.as_string())
        .ok_or("Missing parent disk")?;
    let id = dict
        .get("DeviceIdentifier")
        .and_then(|v| v.as_string())
        .ok_or("Missing device identifier")?;
    if !valid_whole(parent)
        || strip_partition_to_whole_disk(id) != parent
        || dict
            .get("APFSContainerReference")
            .is_some_and(|v| v.as_string() != Some(parent))
    {
        return Err("Inconsistent parent disk".into());
    }
    Ok(parent)
}

fn valid_whole(id: &str) -> bool {
    id.strip_prefix("disk")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn read_parent<R: DiskCommandRunner>(runner: &R, id: &str) -> Result<Dictionary, String> {
    let dict = parse_plist_dict(&runner.diskutil_info_plist(&format!("/dev/{id}"))?, id)?;
    if dict.get("DeviceIdentifier").and_then(|v| v.as_string()) != Some(id) {
        return Err("Inconsistent parent plist identity".into());
    }
    Ok(dict)
}

fn physical_stores(dict: &Dictionary) -> Result<Option<HashSet<String>>, String> {
    let Some(value) = dict.get("APFSPhysicalStores") else {
        return Ok(None);
    };
    let items = value
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("Missing physical stores")?;
    let mut disks = HashSet::new();
    for item in items {
        let id = if let Some(d) = item.as_dictionary() {
            let a = d.get("APFSPhysicalStore");
            let b = d.get("DeviceIdentifier");
            if a.is_some() && b.is_some() && a != b {
                return Err("Conflicting physical store identifiers".into());
            }
            a.or(b).and_then(|v| v.as_string())
        } else {
            item.as_string()
        }
        .ok_or("Malformed physical store")?;
        let whole = strip_partition_to_whole_disk(id);
        if !valid_whole(&whole) || !id.starts_with(&whole) {
            return Err("Invalid physical store identifier".into());
        }
        disks.insert(whole);
    }
    Ok(Some(disks))
}

fn collect_boot_backing_disks<R: DiskCommandRunner>(runner: &R) -> Result<HashSet<String>, String> {
    let mut boot_disks = HashSet::new();
    boot_disks.insert("disk0".to_string());

    for mount in ["/", "/System/Volumes/Data"] {
        let bytes = runner
            .diskutil_info_plist(mount)
            .map_err(|e| format!("Cannot resolve boot disk backing stores: {e}"))?;
        let root = parse_plist_dict(&bytes, mount)?;
        let parent = checked_parent(&root)?;
        let container = read_parent(runner, parent)?;
        let stores =
            physical_stores(&container)?.ok_or("Missing boot container physical stores")?;
        if physical_stores(&root)?.is_some_and(|reported| reported != stores) {
            return Err("Inconsistent boot container physical stores".into());
        }
        boot_disks.insert(parent.to_owned());
        boot_disks.extend(stores);
    }
    Ok(boot_disks)
}

/// Validate that `device_node` is a safely removable, non-boot partition using an
/// injectable [`DiskCommandRunner`].
///
/// Enforces:
/// 1. Strict BSD partition grammar (`validate_bsd_partition`, rejecting `disk0*`).
/// 2. APFS `APFSPhysicalStores` / `ParentWholeDisk` resolution for `/` and `/System/Volumes/Data`.
/// 3. `Internal == false` (rejects internal drives regardless of `BusProtocol`).
/// 4. `Removable || Ejectable` (`Removable`, `RemovableMedia`, `RemovableMediaOrExternalDevice`, or `Ejectable`).
/// 5. Mount-point bijection between `canonical_mount_point` and `diskutil`'s `MountPoint`.
pub fn validate_removable_drive_with_runner<R: DiskCommandRunner>(
    runner: &R,
    device_node: &str,
    canonical_mount_point: Option<&str>,
) -> Result<ValidatedRemovableDevice, String> {
    let validated_dev = validate_bsd_partition(device_node.trim())?;
    let boot_disks = collect_boot_backing_disks(runner)?;

    let target_bytes = runner.diskutil_info_plist(&validated_dev).map_err(|e| {
        format!(
            "Target device '{}' not found or unreadable: {}",
            validated_dev, e
        )
    })?;
    let target_dict = parse_plist_dict(&target_bytes, &validated_dev)?;

    if target_dict
        .get("DeviceIdentifier")
        .and_then(|v| v.as_string())
        != validated_dev.strip_prefix("/dev/")
    {
        return Err("Target identifier changed".into());
    }
    let target_parent = checked_parent(&target_dict)?.to_owned();
    if target_parent.is_empty() || target_parent == "disk0" || boot_disks.contains(&target_parent) {
        return Err(format!(
            "Security Firewall Blocked: Device '{}' shares physical/container disk '{}' with macOS boot storage",
            validated_dev, target_parent
        ));
    }

    let parent = read_parent(runner, &target_parent)?;
    let target_backing = physical_stores(&parent)?;
    let reported = physical_stores(&target_dict)?;
    if (reported.is_some() && reported != target_backing)
        || (target_dict.contains_key("APFSContainerReference") && target_backing.is_none())
    {
        return Err("Inconsistent target physical stores".into());
    }
    let target_backing = target_backing.unwrap_or_default();
    for backing in &target_backing {
        if backing == "disk0" || boot_disks.contains(backing) {
            return Err(format!(
                "Security Firewall Blocked: Device '{}' backing store '{}' is part of macOS boot storage",
                validated_dev, backing
            ));
        }
    }

    // Strict Internal == false
    let is_internal = target_dict.get("Internal").and_then(|v| v.as_boolean());
    if is_internal != Some(false) {
        return Err(format!(
            "Security Firewall Blocked: Device '{}' is internal or lacks Internal=false flag (Internal={:?})",
            validated_dev, is_internal
        ));
    }

    // Strict Removable || Ejectable
    let is_removable = target_dict.get("Removable").and_then(|v| v.as_boolean()) == Some(true)
        || target_dict
            .get("RemovableMedia")
            .and_then(|v| v.as_boolean())
            == Some(true)
        || target_dict
            .get("RemovableMediaOrExternalDevice")
            .and_then(|v| v.as_boolean())
            == Some(true);
    let is_ejectable = target_dict.get("Ejectable").and_then(|v| v.as_boolean()) == Some(true);

    let bus_protocol = target_dict
        .get("BusProtocol")
        .and_then(|v| v.as_string())
        .unwrap_or("")
        .to_string();

    if !is_removable && !is_ejectable {
        return Err(format!(
            "Security Firewall Blocked: Device '{}' is neither removable nor ejectable (Protocol: {})",
            validated_dev, bus_protocol
        ));
    }

    // Mount-point bijection
    let diskutil_mp_norm = match target_dict
        .get("MountPoint")
        .and_then(|v| v.as_string())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(mp) => Some(validate_lexical_volumes_mount(mp)?),
        None => None,
    };

    let resolved_mount = match (canonical_mount_point, diskutil_mp_norm) {
        (Some(expected), Some(actual)) => {
            let expected_norm = validate_lexical_volumes_mount(expected)?;
            if expected_norm != actual {
                return Err(format!(
                    "Security Firewall Blocked: Supplied mount point '{}' does not match diskutil MountPoint '{}'",
                    expected_norm, actual
                ));
            }
            Some(actual)
        }
        (Some(expected), None) => {
            let expected_norm = validate_lexical_volumes_mount(expected)?;
            return Err(format!(
                "Security Firewall Blocked: Supplied mount point '{}' does not match unmounted device '{}'",
                expected_norm, validated_dev
            ));
        }
        (None, Some(actual)) => Some(actual),
        (None, None) => None,
    };

    Ok(ValidatedRemovableDevice {
        device_node: validated_dev,
        parent_whole_disk: target_parent,
        mount_point: resolved_mount,
        bus_protocol,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockDiskRunner {
        responses: HashMap<String, Result<Vec<u8>, String>>,
    }

    impl MockDiskRunner {
        fn new() -> Self {
            let mut runner = Self {
                responses: HashMap::new(),
            };
            for n in 3..=8 {
                let id = format!("disk{n}");
                runner.insert_xml(
                    &format!("/dev/{id}"),
                    &device_plist(&id, &id, false, true, true, "USB", None),
                );
            }
            for (id, store) in [("disk3", "disk0s2"), ("disk5", "disk4s2")] {
                runner.insert_xml(
                    &format!("/dev/{id}"),
                    &root_apfs_synthesized_plist(id, store).replace(&format!("{id}s1s1"), id),
                );
            }
            runner.insert_xml(
                "/System/Volumes/Data",
                &root_apfs_synthesized_plist("disk3", "disk0s2"),
            );
            runner
        }

        fn insert_xml(&mut self, target: &str, xml: &str) {
            self.responses
                .insert(target.to_string(), Ok(xml.as_bytes().to_vec()));
        }

        fn insert_err(&mut self, target: &str, err: &str) {
            self.responses
                .insert(target.to_string(), Err(err.to_string()));
        }
    }

    impl DiskCommandRunner for MockDiskRunner {
        fn diskutil_info_plist(&self, target: &str) -> Result<Vec<u8>, String> {
            self.responses
                .get(target)
                .cloned()
                .unwrap_or_else(|| Err(format!("No mock diskutil entry for '{}'", target)))
        }
    }

    fn root_apfs_synthesized_plist(container: &str, physical_store: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>DeviceIdentifier</key>
    <string>{container}s1s1</string>
    <key>ParentWholeDisk</key>
    <string>{container}</string>
    <key>APFSPhysicalStores</key>
    <array>
        <dict>
            <key>APFSPhysicalStore</key>
            <string>{physical_store}</string>
        </dict>
    </array>
    <key>Internal</key>
    <true/>
    <key>MountPoint</key>
    <string>/</string>
</dict>
</plist>"#
        )
    }

    fn device_plist(
        dev_id: &str,
        parent: &str,
        internal: bool,
        removable: bool,
        ejectable: bool,
        bus: &str,
        mount_point: Option<&str>,
    ) -> String {
        let mp_entry = match mount_point {
            Some(mp) => format!("<key>MountPoint</key><string>{mp}</string>"),
            None => String::new(),
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>DeviceIdentifier</key>
    <string>{dev_id}</string>
    <key>ParentWholeDisk</key>
    <string>{parent}</string>
    <key>Internal</key>
    <{internal}/>
    <key>Removable</key>
    <{removable}/>
    <key>Ejectable</key>
    <{ejectable}/>
    <key>BusProtocol</key>
    <string>{bus}</string>
    {mp_entry}
</dict>
</plist>"#
        )
    }

    proptest::proptest! {
        #[test]
        fn generated_container_evidence(
            boot in proptest::collection::vec(10u8..24, 1..5),
            data in proptest::collection::vec(10u8..24, 1..5),
            target in proptest::collection::vec(10u8..24, 1..5),
            endpoint in 0usize..6,
            fault in 0u8..4,
        ) {
            let mut runner = MockDiskRunner::new();
            let paths = ["/", "/System/Volumes/Data", "/dev/disk3", "/dev/disk4", "/dev/disk8", "/dev/disk8s1"];
            for (container, stores, mount) in [("disk3", &boot, Some(paths[0])), ("disk4", &data, Some(paths[1])), ("disk8", &target, None)] {
                let entries: String = stores.iter().map(|n| format!("<string>disk{n}s2</string>")).collect();
                let mut plist = root_apfs_synthesized_plist(container, "");
                let start = plist.find("<array>").unwrap() + "<array>".len();
                let end = plist.find("</array>").unwrap();
                plist.replace_range(start..end, &entries);
                if let Some(path) = mount { runner.insert_xml(path, &plist); }
                runner.insert_xml(&format!("/dev/{container}"), &plist.replace(&format!("{container}s1s1"), container));
            }
            runner.insert_xml(paths[5], &device_plist("disk8s1", "disk8", false, true, true, "USB", None));
            let path = paths[endpoint];
            match fault {
                1 => { runner.responses.remove(path); }
                2 => runner.insert_xml(path, "<plist><"),
                3 => runner.insert_xml(path, &device_plist("disk99", "disk98", false, true, true, "USB", None)),
                _ => {}
            }
            let approved = validate_removable_drive_with_runner(&runner, paths[5], None).is_ok();
            proptest::prop_assert_eq!(approved, fault == 0 && target.iter().all(|n| !boot.contains(n) && !data.contains(n)));
        }

        #[test]
        fn approval_excludes_boot_store(n in 1u8..40, backing in 0u8..24) {
            let mut runner = MockDiskRunner::new();
            let boot = root_apfs_synthesized_plist("disk3","disk12s2");
            for path in ["/","/System/Volumes/Data"] {runner.insert_xml(path,&boot);}
            runner.insert_xml("/dev/disk3",&boot.replace("disk3s1s1","disk3"));
            let parent = format!("disk{n}");
            let id = format!("{parent}s1");
            if n != 3 {
                let store = format!("disk{backing}s2");
                let container = root_apfs_synthesized_plist(&parent,&store)
                    .replace(&format!("{parent}s1s1"),&parent);
                runner.insert_xml(&format!("/dev/{parent}"),&container);
            }
            runner.insert_xml(&format!("/dev/{id}"),&device_plist(&id,&parent,false,true,true,"USB",None));
            let ok = validate_removable_drive_with_runner(&runner,&format!("/dev/{id}"),None).is_ok();
            proptest::prop_assert_eq!(ok,!matches!(n,3|12) && !matches!(backing,0|3|12));
        }
    }

    #[test]
    fn refuses_unresolved_boot_container() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.responses.remove("/dev/disk3");
        assert!(collect_boot_backing_disks(&runner).is_err());
        for invalid in [
            "bad xml".to_string(),
            root_apfs_synthesized_plist("disk4", "disk0s2"),
            root_apfs_synthesized_plist("disk3", "disk7s1").replace("disk3s1s1", "disk3"),
        ] {
            runner.insert_xml("/dev/disk3", &invalid);
            assert!(collect_boot_backing_disks(&runner).is_err());
        }
    }

    #[test]
    fn test_rejects_apfs_physical_store_disk0s2_and_synthesized_disk3_boot() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.insert_xml(
            "/System/Volumes/Data",
            &root_apfs_synthesized_plist("disk3", "disk0s2"),
        );
        runner.insert_xml(
            "/dev/disk0s2",
            &device_plist("disk0s2", "disk0", true, false, false, "Apple Fabric", None),
        );
        runner.insert_xml(
            "/dev/disk3s5",
            &device_plist("disk3s5", "disk3", false, true, true, "USB", None),
        );

        let err_phys = validate_removable_drive_with_runner(&runner, "/dev/disk0s2", None)
            .expect_err("physical boot store disk0s2 must be blocked");
        assert!(err_phys.contains("disk0"));

        let err_synth = validate_removable_drive_with_runner(&runner, "/dev/disk3s5", None)
            .expect_err("synthesized boot container disk3 must be blocked");
        assert!(err_synth.contains("boot storage"));
    }

    #[test]
    fn test_rejects_external_thunderbolt_boot_disk() {
        let mut runner = MockDiskRunner::new();
        // Root OS is booted off external Thunderbolt disk4s2 -> synthesized disk5
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk5", "disk4s2"));
        runner.insert_xml(
            "/dev/disk4s2",
            &device_plist(
                "disk4s2",
                "disk4",
                false,
                true,
                true,
                "Thunderbolt",
                Some("/Volumes/ExtBoot"),
            ),
        );

        let err =
            validate_removable_drive_with_runner(&runner, "/dev/disk4s2", Some("/Volumes/ExtBoot"))
                .expect_err("external Thunderbolt macOS boot disk must be blocked");
        assert!(err.contains("boot storage"));
    }

    #[test]
    fn test_rejects_internal_nvme_even_if_thunderbolt_protocol() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.insert_xml(
            "/dev/disk6s1",
            &device_plist(
                "disk6s1",
                "disk6",
                true, // Internal == true!
                true,
                true,
                "Thunderbolt",
                Some("/Volumes/InternalNVMe"),
            ),
        );

        let err = validate_removable_drive_with_runner(
            &runner,
            "/dev/disk6s1",
            Some("/Volumes/InternalNVMe"),
        )
        .expect_err("internal drive must be blocked regardless of BusProtocol");
        assert!(err.contains("internal"));
    }

    #[test]
    fn test_rejects_non_removable_non_ejectable_external_drive() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.insert_xml(
            "/dev/disk7s1",
            &device_plist(
                "disk7s1",
                "disk7",
                false,
                false,
                false,
                "Thunderbolt",
                Some("/Volumes/FixedArray"),
            ),
        );

        let err = validate_removable_drive_with_runner(
            &runner,
            "/dev/disk7s1",
            Some("/Volumes/FixedArray"),
        )
        .expect_err("non-removable/non-ejectable device must be blocked");
        assert!(err.contains("neither removable nor ejectable"));
    }

    #[test]
    fn test_rejects_mount_point_mismatch() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.insert_xml(
            "/dev/disk4s1",
            &device_plist(
                "disk4s1",
                "disk4",
                false,
                true,
                true,
                "Secure Digital",
                Some("/Volumes/BACKUP"),
            ),
        );

        let err =
            validate_removable_drive_with_runner(&runner, "/dev/disk4s1", Some("/Volumes/SDCARD"))
                .expect_err("mismatched mount point must be blocked");
        assert!(err.contains("does not match"));
    }

    #[test]
    fn test_rejects_diskutil_failure() {
        let mut runner = MockDiskRunner::new();
        runner.insert_err("/", "diskutil crashed");
        let err_root = validate_removable_drive_with_runner(&runner, "/dev/disk4s1", None)
            .expect_err("root diskutil failure must fail closed");
        assert!(err_root.contains("boot disk backing stores"));

        let mut runner2 = MockDiskRunner::new();
        runner2.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner2.insert_err("/dev/disk4s1", "Could not find disk");
        let err_target = validate_removable_drive_with_runner(&runner2, "/dev/disk4s1", None)
            .expect_err("target diskutil failure must fail closed");
        assert!(err_target.contains("not found or unreadable"));
    }

    #[test]
    fn test_accepts_valid_external_removable_sd_card() {
        let mut runner = MockDiskRunner::new();
        runner.insert_xml("/", &root_apfs_synthesized_plist("disk3", "disk0s2"));
        runner.insert_xml(
            "/System/Volumes/Data",
            &root_apfs_synthesized_plist("disk3", "disk0s2"),
        );
        runner.insert_xml(
            "/dev/disk4s1",
            &device_plist(
                "disk4s1",
                "disk4",
                false,
                true,
                true,
                "Secure Digital",
                Some("/Volumes/SDCARD"),
            ),
        );

        let res =
            validate_removable_drive_with_runner(&runner, "/dev/disk4s1", Some("/Volumes/SDCARD"))
                .expect("valid removable SD card must be accepted");

        assert_eq!(res.device_node, "/dev/disk4s1");
        assert_eq!(res.parent_whole_disk, "disk4");
        assert_eq!(res.mount_point.as_deref(), Some("/Volumes/SDCARD"));
        assert_eq!(res.bus_protocol, "Secure Digital");
    }
}
