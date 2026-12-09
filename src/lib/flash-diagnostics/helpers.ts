export const diagnosticTells = [
  {
    id: 1, label: "Latency Jitter",
    badge: "Tell #1 (USENIX FAST '12)",
    title: "Tail Write Latency Jitter ($p95 / $p99 Tail Spike)",
    description: "As flash cells wear down from repeated Program/Erase cycles, electrons get stuck in dielectric lattice traps. The internal charge pump must issue repetitive Incremental Step Pulse Programming (ISPP) voltage retry pulses, causing tail write latency ($p99$) to explode long before the drive reports errors.",
  },
  {
    id: 2, label: "FTL Pumping",
    badge: "Tell #2 (Bunnie Huang 30C3)",
    title: "FTL Pumping Wear-Level Torture Test",
    description: "Tests how the memory controller reacts when the same 2 MB address range is rewritten 25 times in place. High-grade controllers (Samsung, SanDisk, Phison) maintain steady write speed by scattering writes to cold blocks across the entire flash array. Cheap counterfeit cards thrash the same physical erase block, triggering catastrophic thermal throttling and speed collapse.",
  },
  {
    id: 3, label: "Factory Age & Retention",
    badge: "Tell #3 (JEDEC JESD218A)",
    title: "Factory Calendar Age & Unpowered Retention Lifespan",
    description: "",
  },
  {
    id: 4, label: "Read Disturb",
    badge: "Tell #4 (CMU SAFARI Tech Report)",
    title: "Read Disturb & Pass-Through Soft ECC Latency Probe",
    description: "Reading data from a NAND flash card requires applying pass-through voltage (+6V) to all adjacent unread wordlines. If a card is read thousands of times without writes, neighbor cells accumulate weak parasitic charge, causing subtle threshold shifts that trigger soft ECC correction and slow down read throughput.",
  },
  {
    id: 5, label: "Controller Remapping",
    badge: "Tell #5 (Bunnie Huang Teardown)",
    title: "Controller Bad-Block Table & FTL Virtualization",
    description: "Raw NAND flash silicon is inherently imperfect: between 5% and 20% of blocks fail testing at the silicon foundry. To make low-cost flash commercially viable, the embedded ARM / 8051 controller maintains an internal bad block table in reserved sectors, completely hiding physical flaws from macOS.",
  },
  {
    id: 6, label: "Thermal & Charge Pumps",
    badge: "Tell #6 (IEEE Micro / ACM SIGMETRICS)",
    title: "Thermal Dissipation & Dickson Charge Pump Stresses",
    description: "Flash writes are energetically expensive. On-chip Dickson charge pumps oscillate capacitors at high frequencies to boost 3.3V up to +18.5V tunneling bias. In compact SD cards and USB thumb drives lacking heatsinks, sustained write bursts quickly elevate silicon junction temperatures above 60°C, accelerating electron leakage and oxide breakdown.",
  },
];

export function formatRetention(years: number | null | undefined): string {
  return years ? `~${years.toFixed(1)} Years` : "5–10 Years";
}
