import type { DriveHealth, HardwareIntelReport, Volume } from "../types";

// Determine drive category
type DriveArchType = "apple_silicon" | "nvme_ssd" | "sd_card" | "usb_ssd" | "usb_flash" | "hdd";

// Verify whether the health payload strictly corresponds to the currently selected volume
export function isHealthForCurrentVolume(volume: Volume | null, health: DriveHealth | null): boolean {
  if (!volume || !health) return false;
  if (volume.mount_point === "/" && (health.drive_type === "apple_silicon" || health.device.includes("disk0") || health.device.includes("disk3"))) {
    return true;
  }
  if (volume.device_name && health.device) {
    const volDev = volume.device_name.replace("/dev/", "");
    const healthDev = health.device.replace("/dev/", "");
    return healthDev.includes(volDev) || volDev.includes(healthDev);
  }
  return false;
}

export function getArchType(volume: Volume | null, health: DriveHealth | null, rustIntel: HardwareIntelReport | null): DriveArchType {
  if (rustIntel?.arch_type) return rustIntel.arch_type as DriveArchType;
  if (!volume) return "apple_silicon";

  // Check volume.kind first as primary authoritative indicator for the currently selected drive
  if (volume.kind === "sd_card") return "sd_card";
  if (volume.kind === "external_ssd") return "usb_ssd";
  if (volume.kind === "usb") return "usb_flash";

  // For internal root volume (detect Intel Mac vs Apple Silicon):
  if (volume.kind === "internal" || volume.mount_point === "/") {
    if (health?.drive_type === "hdd") {
      return "hdd";
    }
    if (volume.bus_protocol === "PCI-Express" || volume.bus_protocol === "SATA" || health?.drive_type === "ssd") {
      return "nvme_ssd";
    }
    if (health?.drive_type === "apple_silicon" || volume.bus_protocol === "Apple Fabric") {
      return "apple_silicon";
    }
    return "apple_silicon";
  }

  // Fall back to health ONLY if health matches this current volume (prevents cross-drive state pollution)
  if (isHealthForCurrentVolume(volume, health) && health) {
    if (health.drive_type === "sd_card") return "sd_card";
    if (health.drive_type === "apple_silicon") return "apple_silicon";
    if (health.interface === "thunderbolt") return "usb_ssd";
    if (health.interface === "usb") return "usb_flash";
    if (health.drive_type === "hdd") return "hdd";
  }
  return "nvme_ssd";
}

// Longevity estimation
export function getLongevityStats(volume: Volume | null, health: DriveHealth | null, rustIntel: HardwareIntelReport | null) {
  if (rustIntel) {
    return {
      writtenTb: rustIntel.written_tb.toFixed(1),
      estimatedTotalTbw: rustIntel.estimated_total_tbw,
      percentUsed: rustIntel.percent_used.toFixed(1),
      projectedYearsLeft: rustIntel.projected_years_left,
      tbPerYear: rustIntel.tb_per_year.toFixed(1),
    };
  }

  const healthMatches = isHealthForCurrentVolume(volume, health);
  const writtenTb = healthMatches ? (health?.data_written_tb ?? 0) : 0;
  const capacityGb = (healthMatches ? health?.capacity_bytes : null) ?? volume?.total_space ?? 1_000_000_000_000;
  const capGb = capacityGb / 1e9;

  // Standard industry TBW: ~600 TBW per 1000 GB for modern 3D TLC NAND
  const estimatedTotalTbw = Math.max(150, Math.round(capGb * 0.6));
  const percentUsed = Math.min(100, (writtenTb / estimatedTotalTbw) * 100);
  const tbRemaining = Math.max(0, estimatedTotalTbw - writtenTb);

  // If power on hours available, calculate yearly write rate
  const hours = (healthMatches ? health?.power_on_hours : null) ?? 1000;
  const years = Math.max(0.2, hours / (24 * 365.25));
  const tbPerYear = Math.max(0.5, writtenTb / years);
  const projectedYearsLeft = Math.round(tbRemaining / tbPerYear);

  return {
    writtenTb: writtenTb.toFixed(1),
    estimatedTotalTbw,
    percentUsed: percentUsed.toFixed(1),
    projectedYearsLeft: projectedYearsLeft > 100 ? "100+" : projectedYearsLeft.toString(),
    tbPerYear: tbPerYear.toFixed(1),
  };
}
