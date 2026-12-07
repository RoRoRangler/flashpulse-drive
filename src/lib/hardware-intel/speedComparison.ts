import type { HardwareIntelReport } from "../types";

export function getComparisonTiers(rustIntel: HardwareIntelReport | null, archType: string) {
  return rustIntel?.speed_tiers?.map(t => ({
    id: t.id,
    name: t.name,
    tech: t.tech,
    typicalRead: t.typical_read_mb_s,
    typicalWrite: t.typical_write_mb_s,
    busLimit: t.bus_limit,
    isCurrent: t.is_current,
  })) ?? [
    {
      id: "apple_silicon",
      name: "Apple Silicon Unified NVMe",
      tech: "Direct SoC Fabric + 3D TLC V-NAND",
      typicalRead: 5500,
      typicalWrite: 4800,
      busLimit: "PCIe 4.0 x4 (8 GB/s)",
      isCurrent: archType === "apple_silicon",
    }
  ];
}

export function getBarWidth(mb_s: number): string {
  const maxSpeed = 6000;
  return `${Math.min(100, Math.max(3, (mb_s / maxSpeed) * 100))}%`;
}
