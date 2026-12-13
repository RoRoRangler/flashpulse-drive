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

/// Abstraction over Linux `lsblk -J` and `findmnt -n -o SOURCE /` for fault-injection testing.
pub trait LinuxDiskCommandRunner {
    /// Execute `lsblk -J -b -o ...` and return raw JSON bytes.
    fn lsblk_json(&self) -> Result<Vec<u8>, String>;
    /// Execute `findmnt -n -o SOURCE /` and return the root mount source string.
    fn findmnt_root_source(&self) -> Result<String, String>;
}

/// Production [`LinuxDiskCommandRunner`] invoking Linux `lsblk` and `findmnt`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemLinuxDiskCommandRunner;

impl LinuxDiskCommandRunner for SystemLinuxDiskCommandRunner {
    fn lsblk_json(&self) -> Result<Vec<u8>, String> {
        let output = std::process::Command::new("lsblk")
            .args([
                "-J",
                "-b",
                "-o",
                "NAME,KNAME,PKNAME,PATH,TYPE,RM,HOTPLUG,TRAN,RO,SIZE,MOUNTPOINT,MOUNTPOINTS,UUID,PARTUUID,MODEL,VENDOR,FSTYPE",
            ])
            .output()
            .map_err(|e| format!("Failed to invoke lsblk: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("lsblk failed: {stderr}"));
        }

        Ok(output.stdout)
    }

    fn findmnt_root_source(&self) -> Result<String, String> {
        let output = std::process::Command::new("findmnt")
            .args(["-n", "-o", "SOURCE", "/"])
            .output()
            .map_err(|e| format!("Failed to invoke findmnt /: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("findmnt / failed: {stderr}"));
        }

        let src = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if src.is_empty() {
            return Err("findmnt / returned empty source".into());
        }
        Ok(src)
    }
}

fn de_bool_or_int<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match val {
        Some(serde_json::Value::Bool(b)) => b,
        Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0) != 0,
        Some(serde_json::Value::String(s)) => {
            matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
        }
        _ => false,
    })
}

fn de_opt_u64_or_str<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match val {
        Some(serde_json::Value::Number(n)) => n.as_u64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<u64>().ok(),
        _ => None,
    })
}

/// Typed representation of a block device entry from `lsblk -J -b`.
#[derive(Debug, Clone, Deserialize)]
pub struct LsblkDevice {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kname: Option<String>,
    #[serde(default)]
    pub pkname: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(rename = "type", default)]
    pub dev_type: String,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub rm: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub hotplug: bool,
    #[serde(default)]
    pub tran: Option<String>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub ro: bool,
    #[serde(default, deserialize_with = "de_opt_u64_or_str")]
    pub size: Option<u64>,
    #[serde(default)]
    pub mountpoint: Option<String>,
    #[serde(default)]
    pub mountpoints: Vec<Option<String>>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub partuuid: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub fstype: Option<String>,
    #[serde(default)]
    pub children: Vec<LsblkDevice>,
}

#[derive(Debug, Deserialize)]
struct LsblkRoot {
    blockdevices: Vec<LsblkDevice>,
}

impl LsblkDevice {
    /// Canonical `/dev/<name>` path for this entry.
    pub fn canonical_dev_path(&self) -> String {
        if let Some(p) = self
            .path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return p.to_string();
        }
        format!("/dev/{}", self.name.trim().trim_start_matches("/dev/"))
    }

    /// Collect all non-empty mount points reported in either `mountpoint` or `mountpoints`.
    pub fn all_mounts(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(mp) = self
            .mountpoint
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            out.push(mp.to_string());
        }
        for mp in self.mountpoints.iter().flatten() {
            let trimmed = mp.trim();
            if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
                out.push(trimmed.to_string());
            }
        }
        out
    }
}

/// Parse raw JSON output from `lsblk -J`.
pub fn parse_lsblk_blockdevices(bytes: &[u8]) -> Result<Vec<LsblkDevice>, String> {
    if bytes.is_empty() {
        return Err("Empty JSON response from lsblk".into());
    }
    let root: LsblkRoot =
        serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse lsblk JSON: {e}"))?;
    Ok(root.blockdevices)
}

/// Validate a lexical Linux removable mount point (`/media/...`, `/run/media/<user>/<name>`, or `/mnt/<name>`).
pub fn validate_linux_lexical_mount(mount_point: &str) -> Result<String, String> {
    if mount_point.contains('\0') {
        return Err("Security Violation: Mount point contains null bytes".into());
    }
    let trimmed = mount_point.trim();
    if trimmed.is_empty() {
        return Err("Mount point cannot be empty".into());
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(format!(
            "Security Violation: Mount point '{}' must be absolute",
            trimmed
        ));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Security Violation: Mount point cannot contain '..' traversal".into());
    }

    let normalized = trimmed.trim_end_matches('/');
    let comps: Vec<Component<'_>> = Path::new(normalized).components().collect();
    let allowed = match (comps.first(), comps.get(1), comps.get(2)) {
        (Some(Component::RootDir), Some(Component::Normal(top)), Some(_))
            if *top == "media" || *top == "mnt" =>
        {
            comps.len() >= 3
        }
        (Some(Component::RootDir), Some(Component::Normal(top)), Some(Component::Normal(sub)))
            if *top == "run" && *sub == "media" =>
        {
            comps.len() >= 5
        }
        _ => false,
    };

    if !allowed {
        return Err(format!(
            "Security Violation: Removable mount point '{}' must reside under /media/<vol>, /run/media/<user>/<vol>, or /mnt/<vol>",
            trimmed
        ));
    }

    Ok(normalized.to_string())
}

#[derive(Debug, Clone)]
struct FlatLsblkNode<'a> {
    dev: &'a LsblkDevice,
    tree_parents: Vec<String>,
}

fn collect_lsblk_nodes<'a>(
    nodes: &'a [LsblkDevice],
    parent_name: Option<&str>,
    out: &mut std::collections::BTreeMap<String, FlatLsblkNode<'a>>,
) {
    for node in nodes {
        let short = node.name.trim().trim_start_matches("/dev/").to_string();
        if !short.is_empty() {
            let entry = out.entry(short).or_insert_with(|| FlatLsblkNode {
                dev: node,
                tree_parents: Vec::new(),
            });
            if let Some(p) = parent_name {
                if !entry.tree_parents.iter().any(|existing| existing == p) {
                    entry.tree_parents.push(p.to_string());
                }
            }
            if let Some(pk) = node
                .pkname
                .as_deref()
                .map(|s| s.trim().trim_start_matches("/dev/"))
                .filter(|s| !s.is_empty())
            {
                if !entry.tree_parents.iter().any(|existing| existing == pk) {
                    entry.tree_parents.push(pk.to_string());
                }
            }
        }
        collect_lsblk_nodes(&node.children, Some(node.name.trim()), out);
    }
}

fn strip_findmnt_subvolume(source: &str) -> &str {
    let trimmed = source.trim();
    match (trimmed.find('['), trimmed.ends_with(']')) {
        (Some(idx), true) if idx > 0 => &trimmed[..idx],
        _ => trimmed,
    }
}

fn is_system_linux_mount(mp: &str) -> bool {
    matches!(
        mp,
        "/" | "/boot" | "/boot/efi" | "/usr" | "/var" | "/home" | "[SWAP]"
    ) || mp.starts_with("/boot/")
}

fn resolve_top_level_disks(
    start_name: &str,
    nodes: &std::collections::BTreeMap<String, FlatLsblkNode<'_>>,
) -> Vec<String> {
    let mut visited = HashSet::new();
    let mut stack = vec![start_name.trim().trim_start_matches("/dev/").to_string()];
    let mut roots = HashSet::new();

    while let Some(curr) = stack.pop() {
        if !visited.insert(curr.clone()) {
            continue;
        }
        if let Some(entry) = nodes.get(&curr) {
            if entry.dev.dev_type == "disk" || entry.tree_parents.is_empty() {
                roots.insert(curr);
            } else {
                for p in &entry.tree_parents {
                    stack.push(p.clone());
                }
            }
        } else {
            roots.insert(crate::validation::strip_linux_partition_to_whole_disk(
                &curr,
            ));
        }
    }

    roots.into_iter().collect()
}

fn subtree_has_system_mount(node: &LsblkDevice) -> bool {
    if node.all_mounts().iter().any(|m| is_system_linux_mount(m)) {
        return true;
    }
    node.children.iter().any(subtree_has_system_mount)
}

/// Validate a Linux removable partition using an injectable [`LinuxDiskCommandRunner`].
///
/// Enforces:
/// 1. Strict Linux partition syntax (`validate_linux_partition`).
/// 2. Boot/system backing disk isolation via `findmnt /` + `lsblk -J` parent graph
///    (covering LUKS `crypt`, LVM `lvm`, MD RAID `md`, and Btrfs `[/subvol]`).
/// 3. Non-read-only invariant (`ro == false` on target and parent disk).
/// 4. Removable or hotplug hardware invariant (`rm || hotplug`).
/// 5. Mount-point bijection against `/media/*`, `/run/media/*`, or `/mnt/*`.
pub fn validate_linux_removable_drive_with_runner<R: LinuxDiskCommandRunner>(
    runner: &R,
    device_node: &str,
    canonical_mount_point: Option<&str>,
) -> Result<ValidatedRemovableDevice, String> {
    let validated_dev = crate::validation::validate_linux_partition(device_node.trim())?;
    let lsblk_bytes = runner.lsblk_json()?;
    let blockdevices = parse_lsblk_blockdevices(&lsblk_bytes)?;
    let root_source_raw = runner.findmnt_root_source()?;
    let root_source = strip_findmnt_subvolume(&root_source_raw);

    let mut nodes = std::collections::BTreeMap::new();
    collect_lsblk_nodes(&blockdevices, None, &mut nodes);

    let mut boot_disks = HashSet::new();
    let root_short = root_source.trim_start_matches("/dev/");
    if !root_short.is_empty() {
        for disk in resolve_top_level_disks(root_short, &nodes) {
            boot_disks.insert(disk);
        }
    }
    for (name, entry) in &nodes {
        if entry
            .dev
            .all_mounts()
            .iter()
            .any(|m| is_system_linux_mount(m))
        {
            for disk in resolve_top_level_disks(name, &nodes) {
                boot_disks.insert(disk);
            }
        }
    }
    if boot_disks.is_empty() {
        return Err("Cannot resolve Linux boot backing storage devices".into());
    }

    let target_short = validated_dev
        .strip_prefix("/dev/")
        .unwrap_or(&validated_dev);
    let target_node = nodes.get(target_short).ok_or_else(|| {
        format!(
            "Target device '{}' not found in lsblk topology",
            validated_dev
        )
    })?;

    if target_node.dev.dev_type != "part" {
        return Err(format!(
            "Security Firewall Blocked: Target '{}' is type '{}', expected partition",
            validated_dev, target_node.dev.dev_type
        ));
    }

    let parent_disks = resolve_top_level_disks(target_short, &nodes);
    let primary_parent = parent_disks
        .first()
        .cloned()
        .unwrap_or_else(|| crate::validation::strip_linux_partition_to_whole_disk(target_short));

    for disk in &parent_disks {
        if boot_disks.contains(disk) {
            return Err(format!(
                "Security Firewall Blocked: Device '{}' shares physical disk '{}' with Linux system storage",
                validated_dev, disk
            ));
        }
        if let Some(parent_entry) = nodes.get(disk) {
            if parent_entry.dev.ro {
                return Err(format!(
                    "Security Firewall Blocked: Parent disk '{}' is marked read-only",
                    disk
                ));
            }
            if subtree_has_system_mount(parent_entry.dev) {
                return Err(format!(
                    "Security Firewall Blocked: Physical disk '{}' hosts a mounted Linux system filesystem",
                    disk
                ));
            }
        }
    }

    if target_node.dev.ro {
        return Err(format!(
            "Security Firewall Blocked: Target partition '{}' is read-only",
            validated_dev
        ));
    }

    let parent_entry = nodes.get(&primary_parent).map(|e| e.dev);
    let is_removable = target_node.dev.rm
        || target_node.dev.hotplug
        || parent_entry.is_some_and(|p| p.rm || p.hotplug);
    if !is_removable {
        let tran = target_node
            .dev
            .tran
            .as_deref()
            .or_else(|| parent_entry.and_then(|p| p.tran.as_deref()))
            .unwrap_or("unknown");
        return Err(format!(
            "Security Firewall Blocked: Device '{}' is internal/non-removable (tran={}, rm={}, hotplug={})",
            validated_dev, tran, target_node.dev.rm, target_node.dev.hotplug
        ));
    }

    let bus_protocol = target_node
        .dev
        .tran
        .as_deref()
        .or_else(|| parent_entry.and_then(|p| p.tran.as_deref()))
        .unwrap_or(if target_short.starts_with("mmcblk") {
            "mmc"
        } else {
            ""
        })
        .to_string();

    let lsblk_mounts = target_node.dev.all_mounts();
    let lsblk_mount_norm = match lsblk_mounts.first() {
        Some(mp) => Some(validate_linux_lexical_mount(mp)?),
        None => None,
    };

    let resolved_mount = match (canonical_mount_point, lsblk_mount_norm) {
        (Some(expected), Some(_actual)) => {
            let expected_norm = validate_linux_lexical_mount(expected)?;
            let mut matched = false;
            for mp in &lsblk_mounts {
                if validate_linux_lexical_mount(mp).ok().as_deref() == Some(expected_norm.as_str())
                {
                    matched = true;
                    break;
                }
            }
            if !matched {
                return Err(format!(
                    "Security Firewall Blocked: Supplied mount point '{}' does not match lsblk mounts {:?}",
                    expected_norm, lsblk_mounts
                ));
            }
            Some(expected_norm)
        }
        (Some(expected), None) => {
            let expected_norm = validate_linux_lexical_mount(expected)?;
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
        parent_whole_disk: primary_parent,
        mount_point: resolved_mount,
        bus_protocol,
    })
}

/// Validate a Linux removable mount point by resolving its backing partition in `lsblk`
/// and running [`validate_linux_removable_drive_with_runner`].
pub fn validate_linux_mount_point_with_runner<R: LinuxDiskCommandRunner>(
    runner: &R,
    mount_point: &str,
) -> Result<ValidatedRemovableDevice, String> {
    let norm = validate_linux_lexical_mount(mount_point)?;
    let bytes = runner.lsblk_json()?;
    let blockdevices = parse_lsblk_blockdevices(&bytes)?;
    let mut nodes = std::collections::BTreeMap::new();
    collect_lsblk_nodes(&blockdevices, None, &mut nodes);

    let matching_dev = nodes
        .values()
        .find(|entry| {
            entry.dev.dev_type == "part"
                && entry
                    .dev
                    .all_mounts()
                    .iter()
                    .any(|m| m.trim_end_matches('/') == norm)
        })
        .map(|entry| entry.dev.canonical_dev_path())
        .ok_or_else(|| {
            format!(
                "Security Firewall Blocked: Mount point '{}' is not backed by an active partition",
                norm
            )
        })?;

    validate_linux_removable_drive_with_runner(runner, &matching_dev, Some(&norm))
}

/// Extract Linux [`crate::approval_fsm::MediaIdentity`] for `device_node` from `lsblk -J -b` output.
pub fn extract_linux_media_identity_from_lsblk(
    bytes: &[u8],
    device_node: &str,
) -> Result<crate::approval_fsm::MediaIdentity, String> {
    let device = crate::validation::validate_linux_partition(device_node.trim())?;
    let blockdevices = parse_lsblk_blockdevices(bytes)?;
    let mut nodes = std::collections::BTreeMap::new();
    collect_lsblk_nodes(&blockdevices, None, &mut nodes);

    let short = device.strip_prefix("/dev/").unwrap_or(&device);
    let entry = nodes
        .get(short)
        .ok_or_else(|| format!("Target identifier '{}' missing in lsblk", device))?;
    let size = entry
        .dev
        .size
        .filter(|n| *n > 0)
        .ok_or_else(|| "Missing target size".to_string())?;
    let media_uuid = entry
        .dev
        .partuuid
        .as_deref()
        .or(entry.dev.uuid.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    Ok(crate::approval_fsm::MediaIdentity {
        device,
        size,
        media_uuid,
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

    struct MockLinuxDiskRunner {
        lsblk: Result<Vec<u8>, String>,
        root_source: Result<String, String>,
    }

    impl MockLinuxDiskRunner {
        fn new(lsblk_json: &str, root_source: &str) -> Self {
            Self {
                lsblk: Ok(lsblk_json.as_bytes().to_vec()),
                root_source: Ok(root_source.to_string()),
            }
        }
    }

    impl LinuxDiskCommandRunner for MockLinuxDiskRunner {
        fn lsblk_json(&self) -> Result<Vec<u8>, String> {
            self.lsblk.clone()
        }

        fn findmnt_root_source(&self) -> Result<String, String> {
            self.root_source.clone()
        }
    }

    fn sample_linux_topology_json() -> &'static str {
        r#"{
  "blockdevices": [
    {
      "name": "nvme0n1",
      "path": "/dev/nvme0n1",
      "type": "disk",
      "rm": false,
      "hotplug": false,
      "tran": "nvme",
      "ro": false,
      "size": 1000204886016,
      "children": [
        {
          "name": "nvme0n1p1",
          "pkname": "nvme0n1",
          "path": "/dev/nvme0n1p1",
          "type": "part",
          "rm": false,
          "hotplug": false,
          "ro": false,
          "size": 536870912,
          "mountpoint": "/boot/efi"
        },
        {
          "name": "nvme0n1p2",
          "pkname": "nvme0n1",
          "path": "/dev/nvme0n1p2",
          "type": "part",
          "rm": false,
          "hotplug": false,
          "ro": false,
          "size": 999666909184,
          "children": [
            {
              "name": "cryptroot",
              "pkname": "nvme0n1p2",
              "path": "/dev/mapper/cryptroot",
              "type": "crypt",
              "rm": false,
              "ro": false,
              "size": 999650131968,
              "children": [
                {
                  "name": "vg0-root",
                  "pkname": "cryptroot",
                  "path": "/dev/mapper/vg0-root",
                  "type": "lvm",
                  "rm": false,
                  "ro": false,
                  "size": 999650131968,
                  "mountpoints": ["/"]
                }
              ]
            }
          ]
        }
      ]
    },
    {
      "name": "sda",
      "path": "/dev/sda",
      "type": "disk",
      "rm": 0,
      "hotplug": 0,
      "tran": "sata",
      "ro": 0,
      "size": 2000398934016,
      "children": [
        {
          "name": "sda1",
          "pkname": "sda",
          "path": "/dev/sda1",
          "type": "part",
          "rm": 0,
          "hotplug": 0,
          "ro": 0,
          "size": 2000397885440,
          "mountpoints": ["/mnt/internal-data"]
        }
      ]
    },
    {
      "name": "sdb",
      "path": "/dev/sdb",
      "type": "disk",
      "rm": 1,
      "hotplug": 1,
      "tran": "usb",
      "ro": 0,
      "size": "64000000000",
      "children": [
        {
          "name": "sdb1",
          "pkname": "sdb",
          "path": "/dev/sdb1",
          "type": "part",
          "rm": "1",
          "hotplug": true,
          "tran": "usb",
          "ro": 0,
          "size": "63999000000",
          "partuuid": "11112222-3333-4444-5555-666677778888",
          "mountpoints": ["/run/media/demo/SDCARD"]
        }
      ]
    },
    {
      "name": "mmcblk0",
      "path": "/dev/mmcblk0",
      "type": "disk",
      "rm": false,
      "hotplug": true,
      "ro": false,
      "size": 128000000000,
      "children": [
        {
          "name": "mmcblk0p1",
          "pkname": "mmcblk0",
          "path": "/dev/mmcblk0p1",
          "type": "part",
          "rm": false,
          "hotplug": true,
          "ro": false,
          "size": 127999000000,
          "uuid": "AABB-CCDD",
          "mountpoint": "/media/demo/CAM_SD"
        }
      ]
    },
    {
      "name": "sdc",
      "path": "/dev/sdc",
      "type": "disk",
      "rm": true,
      "hotplug": true,
      "tran": "usb",
      "ro": true,
      "size": 32000000000,
      "children": [
        {
          "name": "sdc1",
          "pkname": "sdc",
          "path": "/dev/sdc1",
          "type": "part",
          "rm": true,
          "hotplug": true,
          "ro": false,
          "size": 31999000000,
          "mountpoint": "/media/demo/LOCKED_SD"
        }
      ]
    }
  ]
}"#
    }

    #[test]
    fn test_linux_blocks_luks_lvm_boot_disk_and_sibling_efi() {
        let runner = MockLinuxDiskRunner::new(sample_linux_topology_json(), "/dev/mapper/vg0-root");
        let err = validate_linux_removable_drive_with_runner(&runner, "/dev/nvme0n1p1", None)
            .expect_err("sibling partition on LUKS+LVM boot disk must be blocked");
        assert!(err.contains("Linux system storage") || err.contains("nvme0n1"));
    }

    #[test]
    fn test_linux_blocks_btrfs_subvolume_boot_disk() {
        let btrfs = r#"{
          "blockdevices": [{
            "name": "sda", "path": "/dev/sda", "type": "disk", "rm": true, "hotplug": true, "tran": "usb", "ro": false, "size": 256000000000,
            "children": [
              {"name": "sda1", "pkname": "sda", "path": "/dev/sda1", "type": "part", "rm": true, "hotplug": true, "ro": false, "size": 1000000000, "mountpoint": "/mnt/usb_boot_sibling"},
              {"name": "sda2", "pkname": "sda", "path": "/dev/sda2", "type": "part", "rm": true, "hotplug": true, "ro": false, "size": 255000000000, "mountpoint": "/"}
            ]
          }]
        }"#;
        let runner = MockLinuxDiskRunner::new(btrfs, "/dev/sda2[/@]");
        let err = validate_linux_removable_drive_with_runner(
            &runner,
            "/dev/sda1",
            Some("/mnt/usb_boot_sibling"),
        )
        .expect_err("partition on external USB Linux Btrfs boot disk must be blocked");
        assert!(err.contains("Linux system storage"));
    }

    #[test]
    fn test_linux_blocks_internal_non_removable_sata() {
        let runner = MockLinuxDiskRunner::new(sample_linux_topology_json(), "/dev/mapper/vg0-root");
        let err = validate_linux_removable_drive_with_runner(
            &runner,
            "/dev/sda1",
            Some("/mnt/internal-data"),
        )
        .expect_err("internal non-removable SATA drive must be blocked");
        assert!(err.contains("internal/non-removable"));
    }

    #[test]
    fn test_linux_blocks_read_only_parent_or_partition() {
        let runner = MockLinuxDiskRunner::new(sample_linux_topology_json(), "/dev/mapper/vg0-root");
        let err = validate_linux_removable_drive_with_runner(
            &runner,
            "/dev/sdc1",
            Some("/media/demo/LOCKED_SD"),
        )
        .expect_err("read-only media must be blocked");
        assert!(err.contains("read-only"));
    }

    #[test]
    fn test_linux_rejects_mount_mismatch_and_runner_failures() {
        let runner = MockLinuxDiskRunner::new(sample_linux_topology_json(), "/dev/mapper/vg0-root");
        let err_mismatch = validate_linux_removable_drive_with_runner(
            &runner,
            "/dev/sdb1",
            Some("/media/demo/WRONG"),
        )
        .expect_err("mount mismatch must be blocked");
        assert!(err_mismatch.contains("does not match"));

        let err_lsblk = MockLinuxDiskRunner {
            lsblk: Err("lsblk crashed".into()),
            root_source: Ok("/dev/nvme0n1p2".into()),
        };
        assert!(validate_linux_removable_drive_with_runner(&err_lsblk, "/dev/sdb1", None).is_err());

        let err_findmnt = MockLinuxDiskRunner {
            lsblk: Ok(sample_linux_topology_json().as_bytes().to_vec()),
            root_source: Err("findmnt failed".into()),
        };
        assert!(
            validate_linux_removable_drive_with_runner(&err_findmnt, "/dev/sdb1", None).is_err()
        );
    }

    #[test]
    fn test_linux_accepts_valid_usb_and_mmcblk_and_media_identity() {
        let runner = MockLinuxDiskRunner::new(sample_linux_topology_json(), "/dev/mapper/vg0-root");
        let usb = validate_linux_removable_drive_with_runner(
            &runner,
            "/dev/sdb1",
            Some("/run/media/demo/SDCARD"),
        )
        .expect("USB partition with int/string flags must pass");
        assert_eq!(usb.device_node, "/dev/sdb1");
        assert_eq!(usb.parent_whole_disk, "sdb");
        assert_eq!(usb.mount_point.as_deref(), Some("/run/media/demo/SDCARD"));
        assert_eq!(usb.bus_protocol, "usb");

        let mmc = validate_linux_mount_point_with_runner(&runner, "/media/demo/CAM_SD")
            .expect("mmcblk mount lookup must resolve cleanly");
        assert_eq!(mmc.device_node, "/dev/mmcblk0p1");
        assert_eq!(mmc.parent_whole_disk, "mmcblk0");
        assert_eq!(mmc.bus_protocol, "mmc");

        let media = extract_linux_media_identity_from_lsblk(
            sample_linux_topology_json().as_bytes(),
            "/dev/sdb1",
        )
        .expect("media identity extraction");
        assert_eq!(media.size, 63999000000);
        assert_eq!(
            media.media_uuid.as_deref(),
            Some("11112222-3333-4444-5555-666677778888")
        );
    }

    #[test]
    fn test_linux_lexical_mount_policy() {
        assert!(validate_linux_lexical_mount("/media/demo/SDCARD").is_ok());
        assert!(validate_linux_lexical_mount("/run/media/demo/SDCARD").is_ok());
        assert!(validate_linux_lexical_mount("/mnt/usb").is_ok());
        assert!(validate_linux_lexical_mount("/").is_err());
        assert!(validate_linux_lexical_mount("/media").is_err());
        assert!(validate_linux_lexical_mount("/run/media").is_err());
        assert!(validate_linux_lexical_mount("/run/media/demo").is_err());
        assert!(validate_linux_lexical_mount("/home/demo").is_err());
        assert!(validate_linux_lexical_mount("/run/media/demo/../etc").is_err());
    }

    proptest::proptest! {
        #[test]
        fn prop_linux_lexical_mount_never_allows_root_or_traversal(s in ".*") {
            if s.contains("..") || s.contains('\0') || s == "/" || s == "/home" || s == "/etc" {
                proptest::prop_assert!(validate_linux_lexical_mount(&s).is_err());
            }
            if let Ok(norm) = validate_linux_lexical_mount(&s) {
                proptest::prop_assert!(
                    norm.starts_with("/media/")
                        || norm.starts_with("/run/media/")
                        || norm.starts_with("/mnt/")
                );
                proptest::prop_assert!(!norm.contains(".."));
            }
        }
    }
}
