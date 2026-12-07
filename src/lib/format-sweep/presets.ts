// All Cluster Sizes with FTL silicon alignment tags
export const ALL_SIZES = [
  { kb: 16, label: "16 KB", desc: "Small files / Legacy SD", tag: "NAND Page" },
  { kb: 32, label: "32 KB", desc: "FAT32 Default Baseline", tag: "FAT32 Base" },
  { kb: 64, label: "64 KB", desc: "SDXC Standard 64-128GB", tag: "SDXC Default" },
  { kb: 128, label: "128 KB", desc: "NAND Page Aligned / Gaming", tag: "FTL Page" },
  { kb: 256, label: "256 KB", desc: "High Speed ExFAT Default", tag: "ExFAT Standard" },
  { kb: 512, label: "512 KB", desc: "Cinema 4K / All-Intra 600M", tag: "🎥 Cinema 4K" },
  { kb: 1024, label: "1 MB", desc: "Erase Block Multi-Plane", tag: "Erase Block" },
  { kb: 2048, label: "2 MB", desc: "Ultra-High Video Stream", tag: "Multi-Plane" },
];

// Creator & Hardware Matchmaker Presets
export interface CreatorPreset {
  id: string;
  name: string;
  icon: string;
  badge: string;
  recommendedKb: number;
  sizes: number[];
  description: string;
  reason: string;
}

export const CREATOR_PRESETS: CreatorPreset[] = [
  {
    id: "ai_models",
    name: "AI Models & LLM Weights",
    icon: "🧠",
    badge: "Fastest Read Speed",
    recommendedKb: 256,
    sizes: [64, 128, 256, 512, 1024, 2048],
    description: "High-speed sequential reading for Llama, Gemma, Mistral, and PyTorch checkpoints (.gguf, .safetensors).",
    reason: "Big 256 KB buckets eliminate filesystem cluster lookups, delivering multi-gigabyte weights into RAM at peak bus speed without stopping.",
  },
  {
    id: "sony_fx3",
    name: "Sony FX3 / A7SIII",
    icon: "🎥",
    badge: "Cinema 4K",
    recommendedKb: 512,
    sizes: [32, 128, 256, 512, 1024, 2048],
    description: "XAVC S-I 4K All-Intra (600 Mbps) video capture.",
    reason: "Matches Sony camera internal write chunk buffers to eliminate buffer overflows and recording dropouts.",
  },
  {
    id: "canon_raw",
    name: "Canon Cinema RAW",
    icon: "🎬",
    badge: "8K RAW",
    recommendedKb: 128,
    sizes: [32, 64, 128, 256, 512],
    description: "EOS R5 / C70 / R5C 8K RAW / Cinema RAW Light capture.",
    reason: "Optimized continuous streaming pipeline for sustained 2600 Mbps RAW data rate without dropped frames.",
  },
  {
    id: "braw_pocket",
    name: "Blackmagic RAW",
    icon: "📹",
    badge: "BRAW Q0/3:1",
    recommendedKb: 1024,
    sizes: [64, 128, 256, 512, 1024, 2048],
    description: "Pocket Cinema 4K/6K & Pyxis constant quality BRAW.",
    reason: "Large 1 MB erase-block multi-plane writes prevent dropped frames during high-rate capture.",
  },
  {
    id: "steam_deck",
    name: "Steam Deck & Switch",
    icon: "🎮",
    badge: "Handheld Gaming",
    recommendedKb: 128,
    sizes: [32, 64, 128, 256, 512],
    description: "MicroSD game library storage for handheld consoles.",
    reason: "Optimal 4K random read and sequential texture streaming speed for fast game load times.",
  },
  {
    id: "raspberry_pi",
    name: "Raspberry Pi OS",
    icon: "🥧",
    badge: "SBC Root FS",
    recommendedKb: 64,
    sizes: [16, 32, 64, 128],
    description: "Boot microSD for Raspberry Pi 4/5 and Linux SBCs.",
    reason: "Balanced small-file allocation and reduced write wear on OS boot root filesystems.",
  },
];
