// Workload Tier Definitions for Silicon Scaling Analysis
interface WorkloadTier {
  id: string;
  bytes: number;
  shortLabel: string;
  axisLabel: string;
  category: "random" | "sequential";
  icon: string;
  useCase: string;
  targetBadge: string;
  targetMinMbS: number;
  targetIops?: number;
  desc: string;
}

export const WORKLOAD_TIERS: WorkloadTier[] = [
  {
    id: "4k_random",
    bytes: 4 * 1024,
    shortLabel: "4 KB Random",
    axisLabel: "4 KB\nRandom",
    category: "random",
    icon: "📱",
    useCase: "App Performance & OS Boot (A1/A2)",
    targetBadge: "Target: A1 (1.5 MB/s)",
    targetMinMbS: 1.5,
    targetIops: 1500,
    desc: "Simulates OS boot disks (Raspberry Pi), SQLite queries, and app data caches. Heavily bound by FTL IOPS.",
  },
  {
    id: "16k_random",
    bytes: 16 * 1024,
    shortLabel: "16 KB Random",
    axisLabel: "16 KB\nClustered",
    category: "random",
    icon: "🗂️",
    useCase: "Database & Filesystem Metadata",
    targetBadge: "Target: A2 Clustered",
    targetMinMbS: 4.0,
    targetIops: 500,
    desc: "Tests Flash Translation Layer (FTL) page remapping and clustered filesystem metadata flushes.",
  },
  {
    id: "1m_seq",
    bytes: 1024 * 1024,
    shortLabel: "1 MB Sequential",
    axisLabel: "1 MB\nPhoto RAW",
    category: "sequential",
    icon: "📷",
    useCase: "Photo RAW & Continuous Bursts",
    targetBadge: "Target: Class 10 (10 MB/s)",
    targetMinMbS: 10.0,
    desc: "Standard mirrorless/DSLR camera continuous RAW photo bursts and standard 1080p video ingest.",
  },
  {
    id: "16m_seq",
    bytes: 16 * 1024 * 1024,
    shortLabel: "16 MB Sequential",
    axisLabel: "16 MB\n4K Cinema",
    category: "sequential",
    icon: "🎬",
    useCase: "4K UHD Cinema Streams (ProRes/XAVC)",
    targetBadge: "Target: V30/V60 (30–60 MB/s)",
    targetMinMbS: 30.0,
    desc: "High-bitrate 4K 60p, ProRes 422 HQ video recording. Requires steady multi-plane NAND allocation.",
  },
  {
    id: "64m_seq",
    bytes: 64 * 1024 * 1024,
    shortLabel: "64 MB Sequential",
    axisLabel: "64 MB\n8K Cinema",
    category: "sequential",
    icon: "🎥",
    useCase: "8K Cinema & Deep Buffer Soak",
    targetBadge: "Target: V90 (90 MB/s)",
    targetMinMbS: 60.0,
    desc: "Prolonged massive buffer stream. Exposes thermal throttling, SLC cache overflow, and FTL garbage collection stalls.",
  },
];
