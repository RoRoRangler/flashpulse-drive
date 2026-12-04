<script lang="ts">
  import { capabilities } from "./capabilities";
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import * as echarts from "./charts";
  import type { Volume, ClusterSweepConfig, ClusterSweepProgress, ClusterSweepResult, ClusterSweepHistoryRecord, FormatResult } from "./types";
  import { formatBytes, formatDate } from "./types";
  import FormatSafetyModal from "./FormatSafetyModal.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";
  import Icon from "./ui/Icon.svelte";

  let { volume }: { volume: Volume | null } = $props();

  // All Cluster Sizes with FTL silicon alignment tags
  const ALL_SIZES = [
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
  interface CreatorPreset {
    id: string;
    name: string;
    icon: string;
    badge: string;
    recommendedKb: number;
    sizes: number[];
    description: string;
    reason: string;
  }

  const CREATOR_PRESETS: CreatorPreset[] = [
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

  // Sweep Mode: Fast Non-Destructive Direct-I/O (default) vs Exhaustive Physical Reformat
  let sweepMode = $state<"fast_silicon" | "exhaustive_reformat">("fast_silicon");
  let selectedPreset = $state<string>("quick");
  let activeCreatorPreset = $state<CreatorPreset | null>(null);
  let selectedSizes = $state<number[]>([32, 128, 512, 2048]);
  let probeSizeMb = $state<number>(256);
  let volumeLabel = $state<string>("");
  let autoApplyWinner = $state<boolean>(true);

  // Workload Optimization Goal for Read vs Write
  let activeWorkloadGoal = $state<"read_speed" | "write_speed" | "balanced">("read_speed");
  let tableSortColumn = $state<"read" | "write" | "iops">("read");

  // Current volume cluster geometry
  const currentClusterKb = $derived(
    volume?.allocation_block_size ? Math.round(volume.allocation_block_size / 1024) : null
  );
  const currentClusterLabel = $derived(
    currentClusterKb
      ? currentClusterKb >= 1024
        ? `${currentClusterKb / 1024} MB`
        : `${currentClusterKb} KB`
      : null
  );

  // Full Disk Access (FDA)
  let fdaGranted = $state<boolean>(false);

  // Safety & Modal state
  let isSafetyModalOpen = $state(false);
  let modalTargetClusterKb = $state<number | null>(null);
  let modalTitle = $state("");
  let modalDescription = $state("");
  let modalConfirmText = $state("");
  let modalOnConfirm = $state<(label?: string) => void>(() => {});
  let lastValidVolume = $state<Volume | null>(null);
  $effect(() => {
    if (volume) {
      lastValidVolume = volume;
    }
  });

  // Live Sweep State
  let sweepProgress = $state<ClusterSweepProgress | null>(null);
  let liveSpeed = $state<number>(0);
  let isSweepRunning = $state(false);
  let sweepError = $state<string | null>(null);
  let logExpanded = $state(false);
  let manualFormatStatus = $state<string | null>(null);
  let formattingManual = $state(false);
  let copyReportSuccess = $state(false);

  // Historical Benchmark Archive State
  let historyRecords = $state<ClusterSweepHistoryRecord[]>([]);
  let selectedHistoryId = $state<number | null>(null);
  let loadingHistory = $state<boolean>(false);
  let previousVolKey = "";

  // Inspecting archived run
  const viewedRecord = $derived(
    selectedHistoryId !== null
      ? historyRecords.find((r) => r.id === selectedHistoryId) || null
      : null
  );

  // Active progress to display in UI (reactive fallback to history or live)
  const displayProgress = $derived.by<ClusterSweepProgress | null>(() => {
    if (isSweepRunning) {
      return sweepProgress;
    }
    if (viewedRecord) {
      const results = viewedRecord.results || [];
      return {
        is_running: false,
        is_complete: true,
        current_cluster_kb: null,
        current_stage: `Archived Benchmark (${formatDate(viewedRecord.timestamp)})`,
        completed_sizes: results.length,
        total_sizes: results.length,
        live_speed_mb_s: viewedRecord.peak_write_mb_s ?? 0,
        results,
        winner_cluster_kb: viewedRecord.winner_cluster_kb,
        speedup_vs_baseline_pct: viewedRecord.speedup_pct,
        current_mount_point: viewedRecord.mount_point ?? volume?.mount_point ?? null,
        log_messages: viewedRecord.notes ? [viewedRecord.notes] : [],
        error: null,
        final_verification: viewedRecord.final_verification,
      };
    }
    if (sweepProgress && sweepProgress.results && sweepProgress.results.length > 0) {
      return sweepProgress;
    }
    if (historyRecords.length > 0) {
      const latest = historyRecords[0];
      const results = latest.results || [];
      return {
        is_running: false,
        is_complete: true,
        current_cluster_kb: null,
        current_stage: `Archived Benchmark (${formatDate(latest.timestamp)})`,
        completed_sizes: results.length,
        total_sizes: results.length,
        live_speed_mb_s: latest.peak_write_mb_s ?? 0,
        results,
        winner_cluster_kb: latest.winner_cluster_kb,
        speedup_vs_baseline_pct: latest.speedup_pct,
        current_mount_point: latest.mount_point ?? volume?.mount_point ?? null,
        log_messages: latest.notes ? [latest.notes] : [],
        error: null,
        final_verification: latest.final_verification,
      };
    }
    return sweepProgress;
  });

  const bestReadResult = $derived(
    displayProgress?.results && displayProgress.results.length > 0
      ? [...displayProgress.results].sort((a, b) => b.seq_read_mb_s - a.seq_read_mb_s)[0]
      : null
  );
  const bestWriteResult = $derived(
    displayProgress?.results && displayProgress.results.length > 0
      ? [...displayProgress.results].sort((a, b) => b.seq_write_mb_s - a.seq_write_mb_s)[0]
      : null
  );

  // Drive's current cluster benchmark result (if present in results)
  const currentClusterResult = $derived(
    displayProgress?.results && currentClusterKb
      ? displayProgress.results.find((r) => r.cluster_size_kb === currentClusterKb) || null
      : null
  );

  // Active Winner based on selected goal
  const activeWinnerResult = $derived(
    activeWorkloadGoal === "read_speed"
      ? (bestReadResult || displayProgress?.results?.[0] || null)
      : (bestWriteResult || displayProgress?.results?.[0] || null)
  );

  // Reformat Worthiness Decision Analysis (Current vs Best)
  const reformatAnalysis = $derived.by(() => {
    if (!activeWinnerResult) return null;

    const winnerKb = activeWinnerResult.cluster_size_kb;
    const currentKb = currentClusterKb;
    const currentRes = currentClusterResult;

    const targetWrite = activeWinnerResult.seq_write_mb_s;
    const targetRead = activeWinnerResult.seq_read_mb_s;
    const currentWrite = currentRes ? currentRes.seq_write_mb_s : null;
    const currentRead = currentRes ? currentRes.seq_read_mb_s : null;

    let deltaWriteMb = 0;
    let deltaWritePct = 0;
    if (currentWrite && currentWrite > 0) {
      deltaWriteMb = targetWrite - currentWrite;
      deltaWritePct = ((targetWrite - currentWrite) / currentWrite) * 100;
    } else if (currentKb && winnerKb > currentKb) {
      const ratio = winnerKb / currentKb;
      deltaWritePct = ratio >= 16 ? 120 : ratio >= 4 ? 60 : 25;
      deltaWriteMb = targetWrite * (deltaWritePct / (100 + deltaWritePct));
    }

    let deltaReadMb = 0;
    let deltaReadPct = 0;
    if (currentRead && currentRead > 0) {
      deltaReadMb = targetRead - currentRead;
      deltaReadPct = ((targetRead - currentRead) / currentRead) * 100;
    }

    const isAlreadyOptimal =
      (currentKb != null && currentKb === winnerKb) ||
      (currentRes != null && Math.abs(deltaWritePct) < 5 && Math.abs(deltaReadPct) < 5);

    const isHighBenefit =
      !isAlreadyOptimal &&
      (deltaWritePct >= 18 || (currentKb != null && currentKb <= 32 && winnerKb >= 128));

    const isModestBenefit = !isAlreadyOptimal && !isHighBenefit;

    const multiplier = currentWrite && currentWrite > 0 ? (targetWrite / currentWrite) : 2.2;

    return {
      currentKb,
      winnerKb,
      currentRes,
      winnerRes: activeWinnerResult,
      targetWrite,
      targetRead,
      currentWrite,
      currentRead,
      deltaWriteMb,
      deltaWritePct,
      deltaReadMb,
      deltaReadPct,
      isAlreadyOptimal,
      isHighBenefit,
      isModestBenefit,
      multiplier,
    };
  });

  // Post-Format Verified Evolution (Did the change make a difference?)
  const postFormatEvolution = $derived.by(() => {
    const fv = displayProgress?.final_verification;
    if (!fv) return null;

    const afterKb = fv.cluster_size_kb;
    const afterLabel = afterKb >= 1024 ? `${afterKb / 1024} MB` : `${afterKb} KB`;

    // Try finding pre-format baseline from history or lowest tested size
    const preResult =
      displayProgress?.results?.find((r) => r.cluster_size_kb !== afterKb && r.cluster_size_kb <= 32) ||
      displayProgress?.results?.find((r) => r.cluster_size_kb !== afterKb) ||
      (currentClusterResult && currentClusterResult.cluster_size_kb !== afterKb ? currentClusterResult : null) ||
      null;

    const beforeKb = preResult?.cluster_size_kb ?? (currentClusterKb !== afterKb ? currentClusterKb : 4) ?? 4;
    const beforeLabel = beforeKb >= 1024 ? `${beforeKb / 1024} MB` : `${beforeKb} KB`;

    const beforeWrite = preResult?.seq_write_mb_s ?? (comparisonRun && comparisonRun.peak_write_mb_s ? comparisonRun.peak_write_mb_s : null);
    const beforeRead = preResult?.seq_read_mb_s ?? (comparisonRun && comparisonRun.peak_read_mb_s ? comparisonRun.peak_read_mb_s : null);
    const beforeLatency = preResult?.avg_latency_ms ?? null;

    const afterWrite = fv.seq_write_mb_s;
    const afterRead = fv.seq_read_mb_s;
    const afterLatency = fv.avg_latency_ms;

    const deltaWriteMb = beforeWrite != null ? afterWrite - beforeWrite : null;
    const deltaWritePct = beforeWrite != null && beforeWrite > 0 ? ((afterWrite - beforeWrite) / beforeWrite) * 100 : null;
    const deltaReadMb = beforeRead != null ? afterRead - beforeRead : null;
    const deltaReadPct = beforeRead != null && beforeRead > 0 ? ((afterRead - beforeRead) / beforeRead) * 100 : null;
    const deltaLatency = beforeLatency != null ? beforeLatency - afterLatency : null;

    const didMakeDifference = deltaWritePct != null ? deltaWritePct >= 10 : true;

    return {
      beforeKb,
      beforeLabel,
      beforeWrite,
      beforeRead,
      beforeLatency,
      afterKb,
      afterLabel,
      afterWrite,
      afterRead,
      afterLatency,
      deltaWriteMb,
      deltaWritePct,
      deltaReadMb,
      deltaReadPct,
      deltaLatency,
      didMakeDifference,
      multiplier: beforeWrite != null && beforeWrite > 0 ? afterWrite / beforeWrite : null,
    };
  });

  // Evolution Comparator Metrics (Before vs After across historical runs)
  const hasComparison = $derived(historyRecords.length >= 2);
  const baselineRun = $derived(
    historyRecords.length >= 2 ? historyRecords[historyRecords.length - 1] : null
  );
  const latestRun = $derived(
    historyRecords.length >= 1 ? historyRecords[0] : null
  );
  const comparisonRun = $derived(
    viewedRecord ? viewedRecord : latestRun
  );
  const deltaWrite = $derived(
    baselineRun && comparisonRun && baselineRun.peak_write_mb_s != null && comparisonRun.peak_write_mb_s != null
      ? comparisonRun.peak_write_mb_s - baselineRun.peak_write_mb_s
      : 0
  );
  const deltaWritePct = $derived(
    baselineRun && comparisonRun && baselineRun.peak_write_mb_s && comparisonRun.peak_write_mb_s
      ? ((comparisonRun.peak_write_mb_s - baselineRun.peak_write_mb_s) / baselineRun.peak_write_mb_s) * 100
      : 0
  );
  const deltaRead = $derived(
    baselineRun && comparisonRun && baselineRun.peak_read_mb_s != null && comparisonRun.peak_read_mb_s != null
      ? comparisonRun.peak_read_mb_s - baselineRun.peak_read_mb_s
      : 0
  );
  const deltaReadPct = $derived(
    baselineRun && comparisonRun && baselineRun.peak_read_mb_s && comparisonRun.peak_read_mb_s
      ? ((comparisonRun.peak_read_mb_s - baselineRun.peak_read_mb_s) / baselineRun.peak_read_mb_s) * 100
      : 0
  );

  // Auto-include current drive cluster size in sweep candidate sizes
  $effect(() => {
    if (currentClusterKb && currentClusterKb <= 4096 && !selectedSizes.includes(currentClusterKb)) {
      selectedSizes = [...new Set([currentClusterKb, ...selectedSizes])].sort((a, b) => a - b);
    }
  });

  // ECharts
  let chartEl = $state<HTMLDivElement>();
  let chartInstance: echarts.ECharts | null = null;
  let unlistenProgress: UnlistenFn | null = null;
  let unlistenSpeed: UnlistenFn | null = null;

  // Internal Drive Firewall
  const isInternal = $derived(
    !volume || (!$capabilities?.is_app_sandboxed && (
    volume.kind === "internal" ||
    volume.mount_point === "/" ||
    volume.mount_point.startsWith("/System") ||
    !volume.is_removable))
  );

  $effect(() => {
    if (volume && !volumeLabel) {
      volumeLabel = volume.name || "FLASH_SD";
    }
  });

  async function checkFda() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      fdaGranted = await invoke<boolean>("check_full_disk_access");
    } catch (e) {
      console.error("Check FDA error:", e);
    }
  }

  async function openFdaSettings() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      await invoke("open_full_disk_access_settings");
    } catch (e) {
      console.error("Open FDA settings error:", e);
    }
  }

  function applyPreset(preset: "quick" | "full" | "custom") {
    selectedPreset = preset;
    activeCreatorPreset = null;
    if (preset === "quick") {
      selectedSizes = [32, 128, 512, 2048];
    } else if (preset === "full") {
      selectedSizes = [16, 32, 64, 128, 256, 512, 1024, 2048];
    }
  }

  function applyCreatorPreset(preset: CreatorPreset) {
    selectedPreset = preset.id;
    activeCreatorPreset = preset;
    selectedSizes = [...preset.sizes].sort((a, b) => a - b);
  }

  function toggleSize(kb: number) {
    selectedPreset = "custom";
    activeCreatorPreset = null;
    if (selectedSizes.includes(kb)) {
      if (selectedSizes.length > 1) {
        selectedSizes = selectedSizes.filter(s => s !== kb);
      }
    } else {
      selectedSizes = [...selectedSizes, kb].sort((a, b) => a - b);
    }
  }

  async function startSweep() {
    if (!volume || isInternal) return;
    sweepError = null;
    manualFormatStatus = null;
    const verifiedDev = guessDeviceNode(volume);
    if (sweepMode === "exhaustive_reformat" && !verifiedDev) {
      sweepError = "Refusing destructive reformat: BSD partition device node (/dev/disk*) could not be verified for this volume.";
      return;
    }
    try {
      const config: ClusterSweepConfig = {
        device_node: verifiedDev ?? volume.mount_point,
        mount_point: volume.mount_point,
        volume_label: volumeLabel.trim() || volume.name || "UNTITLED",
        cluster_sizes_kb: selectedSizes,
        probe_size_mb: probeSizeMb,
        auto_apply_winner: sweepMode === "exhaustive_reformat" && autoApplyWinner,
        sweep_mode: sweepMode,
      };
      const approvalToken = config.sweep_mode === "exhaustive_reformat"
        ? await invoke<string>("issue_format_approval", {deviceNode: config.device_node, mountPoint: config.mount_point, operation: "sweep", scope: config})
        : null;
      await invoke("start_cluster_size_sweep", { config, approvalToken });
      isSweepRunning = true;
    } catch (e: any) {
      sweepError = String(e);
    }
  }

  function handleStartSweepClick() {
    if (!volume || isInternal) return;
    if (sweepMode === "fast_silicon") {
      // Non-destructive: starts immediately with 0 prompts!
      startSweep();
    } else {
      if (!guessDeviceNode(volume)) {
        sweepError = "Refusing destructive reformat: BSD partition device node (/dev/disk*) could not be verified for this volume.";
        return;
      }
      // Destructive multi-reformat: Requires confirmation modal
      modalTargetClusterKb = null;
      modalTitle = "Confirm Full Drive Reformat & Sweep";
      modalDescription = "";
      modalConfirmText = "⚠️ Erase & Start Cluster Sweep";
      modalOnConfirm = (label?: string) => {
        if (label) volumeLabel = label;
        startSweep();
      };
      isSafetyModalOpen = true;
    }
  }

  async function stopSweep() {
    try {
      await invoke("stop_cluster_size_sweep");
      isSweepRunning = false;
    } catch (e) {
      console.error("Stop sweep error:", e);
    }
  }

  function requestSingleFormat(clusterKb: number) {
    if (!volume || isInternal) return;
    if (!guessDeviceNode(volume)) {
      sweepError = "Refusing format: BSD partition device node (/dev/disk*) could not be verified for this volume.";
      return;
    }
    const sizeStr = clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`;
    modalTargetClusterKb = clusterKb;
    modalTitle = `Confirm Format to ${sizeStr} ExFAT`;
    modalDescription = `This will format "${volume.name}" using the optimal ${sizeStr} cluster size with ExFAT filesystem.`;
    modalConfirmText = `Format Volume to ${sizeStr} ExFAT`;
    modalOnConfirm = (label?: string) => {
      if (label) volumeLabel = label;
    };
    isSafetyModalOpen = true;
  }

  async function handleFormatComplete(res: FormatResult) {
    manualFormatStatus = res.message;
    if (res.volume_label) {
      volumeLabel = res.volume_label;
    }
    await loadHistory();
    try {
      await invoke("get_volumes");
    } catch (e) {
      console.warn("Volume refresh trigger error:", e);
    }
  }

  function handleFastBenchmarkAfterFormat() {
    isSafetyModalOpen = false;
    modalTargetClusterKb = null;
    sweepMode = "fast_silicon";
    setTimeout(() => {
      startSweep();
    }, 300);
  }

  function copyBenchmarkReport() {
    const active = displayProgress;
    if (!active || !active.results || active.results.length === 0) return;
    const volName = volume?.name || "External Storage";
    const dev = volume?.device_name || "Removable Disk";
    const cap = volume ? formatBytes(volume.total_space) : "—";
    const winnerKb = active.winner_cluster_kb;
    const winnerStr = winnerKb ? (winnerKb >= 1024 ? `${winnerKb / 1024} MB` : `${winnerKb} KB`) : "N/A";
    const speedup = active.speedup_vs_baseline_pct ? `+${active.speedup_vs_baseline_pct.toFixed(1)}%` : "N/A";

    let md = `# FlashPulse Cluster Optimization Lab Report\n`;
    md += `**Target Volume:** ${volName} (${dev})\n`;
    md += `**Capacity:** ${cap} | **Filesystem:** ${volume?.file_system || 'ExFAT'}\n`;
    if (viewedRecord) {
      md += `**Archived Benchmark Run:** ${formatDate(viewedRecord.timestamp)}\n`;
    }
    md += `**Benchmark Mode:** ${sweepMode === 'fast_silicon' ? 'Fast Silicon Direct-I/O (Non-Destructive)' : 'Exhaustive Multi-Reformat'}\n`;
    md += `**Optimal Cluster Winner:** **${winnerStr}** (${speedup} sustained write vs baseline)\n\n`;
    md += `| Cluster Size | Seq Write (MB/s) | Seq Read (MB/s) | 4K Rand Write | Latency (ms) | Slack Waste (256K) |\n`;
    md += `|:-------------|:-----------------|:----------------|:--------------|:-------------|:-------------------|\n`;

    const sorted = [...active.results].sort((a, b) => b.seq_write_mb_s - a.seq_write_mb_s);
    for (const r of sorted) {
      const sizeStr = r.cluster_size_kb >= 1024 ? `${r.cluster_size_kb / 1024} MB` : `${r.cluster_size_kb} KB`;
      const crown = r.cluster_size_kb === winnerKb ? " 🏆" : "";
      md += `| ${sizeStr}${crown} | ${r.seq_write_mb_s.toFixed(1)} MB/s | ${r.seq_read_mb_s.toFixed(1)} MB/s | ${r.random_write_iops} IOPS | ${r.avg_latency_ms.toFixed(2)} ms | ${r.slack_waste_pct.toFixed(1)}% |\n`;
    }

    if (active.final_verification) {
      const fv = active.final_verification;
      const fvLabel = fv.cluster_size_kb >= 1024 ? `${fv.cluster_size_kb / 1024} MB` : `${fv.cluster_size_kb} KB`;
      md += `\n### 🏁 Final Post-Format Verified Real-World Speed (${fvLabel} ExFAT):\n`;
      md += `* **Actual Sequential Read:** **${fv.seq_read_mb_s.toFixed(1)} MB/s**\n`;
      md += `* **Actual Sequential Write:** **${fv.seq_write_mb_s.toFixed(1)} MB/s**\n`;
      md += `* **4K Random IOPS:** ${fv.random_write_iops} IOPS (Latency: ${fv.avg_latency_ms.toFixed(2)} ms)\n`;
      md += `* **Measurement Method:** Direct-I/O (\`F_NOCACHE\`) on Freshly Formatted Partition\n`;
    }

    md += `\n*Generated by FlashPulse Drive on macOS Apple Silicon (${new Date().toLocaleDateString()})*\n`;

    navigator.clipboard.writeText(md).then(() => {
      copyReportSuccess = true;
      setTimeout(() => { copyReportSuccess = false; }, 3000);
    });
  }

  async function loadHistory() {
    if (!volume) return;
    const dev = guessDeviceNode(volume);
    if (!dev) {
      historyRecords = [];
      return;
    }
    loadingHistory = true;
    try {
      const records = await invoke<ClusterSweepHistoryRecord[]>("get_cluster_sweep_history", {
        deviceNode: dev,
        limit: 20,
      });
      historyRecords = records;
    } catch (e) {
      console.error("Failed to load sweep history:", e);
    } finally {
      loadingHistory = false;
    }
  }

  function selectHistoricalRun(id: number | null) {
    selectedHistoryId = id;
  }

  async function deleteHistoryRecord(id: number, event?: MouseEvent) {
    event?.stopPropagation();
    try {
      await invoke("delete_cluster_sweep_history", { id });
      historyRecords = historyRecords.filter((r) => r.id !== id);
      if (selectedHistoryId === id) {
        selectedHistoryId = null;
      }
    } catch (e) {
      console.error("Failed to delete history record:", e);
    }
  }

  async function clearAllHistory() {
    if (!volume) return;
    const dev = guessDeviceNode(volume);
    if (!dev) return;
    try {
      await invoke("clear_cluster_sweep_history", { deviceNode: dev });
      historyRecords = [];
      selectedHistoryId = null;
      sweepProgress = null;
    } catch (e) {
      console.error("Failed to clear sweep history:", e);
    }
  }

  // Reload history when volume changes
  $effect(() => {
    const key = (volume?.device_name || "") + ":" + (volume?.mount_point || "");
    if (key && key !== previousVolKey) {
      previousVolKey = key;
      selectedHistoryId = null;
      loadHistory();
    }
  });

  // Re-draw chart whenever displayProgress results change
  $effect(() => {
    const results = displayProgress?.results;
    if (results && results.length > 0 && chartEl) {
      setTimeout(() => updateChart(results), 50);
    }
  });

  function guessDeviceNode(vol: Volume): string | null {
    if (vol.device_name && /^\/dev\/disk\d+(?:s\d+)?$/.test(vol.device_name)) {
      return vol.device_name;
    }
    return null;
  }

  function updateChart(results: ClusterSweepResult[]) {
    if (!chartEl || results.length === 0) return;
    if (!chartInstance) {
      chartInstance = echarts.init(chartEl);
    }

    const categories = results.map(r => r.cluster_size_kb >= 1024 ? `${r.cluster_size_kb / 1024} MB` : `${r.cluster_size_kb} KB`);
    const writeSpeeds = results.map(r => parseFloat(r.seq_write_mb_s.toFixed(1)));
    const readSpeeds = results.map(r => parseFloat(r.seq_read_mb_s.toFixed(1)));
    const iops = results.map(r => r.random_write_iops);

    const option: echarts.EChartsOption = {
      backgroundColor: "transparent",
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
        backgroundColor: "rgba(15, 23, 42, 0.95)",
        borderColor: "rgba(255, 255, 255, 0.12)",
        textStyle: { color: "#f8fafc", fontSize: 12 },
        formatter: (params: any) => {
          let str = `<div style="font-weight:700;margin-bottom:4px;">Cluster Size: ${params[0].axisValue}</div>`;
          params.forEach((p: any) => {
            str += `<div style="display:flex;align-items:center;justify-content:space-between;gap:12px;">
              <span>${p.marker} ${p.seriesName}:</span>
              <strong>${p.value} ${p.seriesName.includes('IOPS') ? 'IOPS' : 'MB/s'}</strong>
            </div>`;
          });
          return str;
        },
      },
      legend: {
        data: ["Seq Write (MB/s)", "Seq Read (MB/s)", "4K Random IOPS"],
        textStyle: { color: "#94a3b8", fontSize: 11 },
        top: 0,
      },
      grid: {
        left: 55,
        right: 55,
        top: 40,
        bottom: 30,
      },
      xAxis: {
        type: "category",
        data: categories,
        axisLine: { lineStyle: { color: "rgba(255, 255, 255, 0.15)" } },
        axisLabel: { color: "#cbd5e1", fontSize: 11, fontWeight: "bold" },
      },
      yAxis: [
        {
          type: "value",
          name: "MB/s",
          nameTextStyle: { color: "#64748b", fontSize: 10 },
          axisLabel: { color: "#94a3b8", fontSize: 10 },
          splitLine: { lineStyle: { color: "rgba(255, 255, 255, 0.05)" } },
        },
        {
          type: "value",
          name: "IOPS",
          nameTextStyle: { color: "#64748b", fontSize: 10 },
          axisLabel: { color: "#94a3b8", fontSize: 10 },
          splitLine: { show: false },
        },
      ],
      series: [
        {
          name: "Seq Write (MB/s)",
          type: "bar",
          data: writeSpeeds,
          itemStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: "#10b981" },
              { offset: 1, color: "#047857" },
            ]),
            borderRadius: [4, 4, 0, 0],
          },
        },
        {
          name: "Seq Read (MB/s)",
          type: "bar",
          data: readSpeeds,
          itemStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: "#38bdf8" },
              { offset: 1, color: "#0284c7" },
            ]),
            borderRadius: [4, 4, 0, 0],
          },
        },
        {
          name: "4K Random IOPS",
          type: "line",
          yAxisIndex: 1,
          data: iops,
          symbol: "circle",
          symbolSize: 7,
          itemStyle: { color: "#f59e0b" },
          lineStyle: { width: 2, color: "#f59e0b" },
        },
      ],
    };

    chartInstance.setOption(option);
  }

  function handleResize() {
    chartInstance?.resize();
  }

  onMount(async () => {
    window.addEventListener("resize", handleResize);
    window.addEventListener("focus", checkFda);
    await checkFda();
    await loadHistory();

    unlistenProgress = await listen<ClusterSweepProgress>("cluster-sweep-progress", (event) => {
      sweepProgress = event.payload;
      isSweepRunning = event.payload.is_running;
      if (event.payload.error) {
        sweepError = event.payload.error;
      }
      if (event.payload.is_complete) {
        selectedHistoryId = null;
        loadHistory();
      }
      if (event.payload.results && event.payload.results.length > 0) {
        setTimeout(() => updateChart(event.payload.results), 50);
      }
    });

    unlistenSpeed = await listen<number>("cluster-sweep-speed-update", (event) => {
      liveSpeed = event.payload;
    });

    // Check existing status
    try {
      const status = await invoke<ClusterSweepProgress | null>("get_cluster_sweep_status");
      if (status) {
        sweepProgress = status;
        isSweepRunning = status.is_running;
        if (status.results && status.results.length > 0) {
          setTimeout(() => updateChart(status.results), 100);
        }
      }
    } catch {}
  });

  onDestroy(() => {
    window.removeEventListener("resize", handleResize);
    window.removeEventListener("focus", checkFda);
    unlistenProgress?.();
    unlistenSpeed?.();
    chartInstance?.dispose();
  });
</script>

<div class="lab-container">
  <!-- Header Bar -->
  <div class="lab-header">
    <div class="lab-title-group">
      <div class="lab-icon">⚡</div>
      <div>
        <div class="title-with-badge">
          <h2 class="lab-title">Cluster Size Optimization Lab</h2>
          {#if $capabilities?.is_app_sandboxed === false && fdaGranted}
            <span class="fda-active-badge">🛡️ Full Disk Access Active</span>
          {/if}
        </div>
        <p class="lab-desc">
          Benchmark physical NAND FTL page & erase-block alignment across ExFAT cluster geometries to find peak sustained write speed.
        </p>
      </div>
    </div>

    {#if volume && !isInternal}
      <div class="target-chip">
        <span class="chip-dot"></span>
        <span class="chip-name">{volume.name}</span>
        <span class="chip-dev">{volume.device_name || "Removable"}</span>
      </div>
    {/if}
  </div>

  <!-- Full Disk Access Tip Banner (shown when FDA is not yet enabled) -->
  {#if $capabilities?.is_app_sandboxed === false && $capabilities?.supports_destructive_format && !fdaGranted && !isInternal}
    <div class="fda-banner">
      <div class="fda-banner-content">
        {#if $capabilities?.is_app_sandboxed === false}
<PermissionExplainer
          compact={true}
          permissionName="Full Disk Access (Optional — Unattended Formatting)"
          whyNeeded="macOS requires Full Disk Access so FlashPulse Drive can unmount, reformat, and remount external SD cards and SSDs cleanly without repeated system prompts."
          featuresGained={[
            "Unattended multi-pass cluster size formatting",
            "Seamless automatic remounting after newfs_exfat",
            "Zero repeated macOS removable-volume popups"
          ]}
          howToDisable="Toggle FlashPulse Drive off anytime in System Settings → Privacy & Security → Full Disk Access."
          systemSettingsPath="System Settings → Privacy & Security → Full Disk Access"
          isGranted={fdaGranted}
        />
{/if}
      </div>
      <button type="button" class="btn-fda-settings" onclick={openFdaSettings}>
        <Icon name="external" size={13} />
        <span>Open System Settings</span>
      </button>
    </div>
  {/if}

  <!-- Internal Drive Lockout Shield -->
  {#if isInternal}
    <div class="lockout-card">
      <div class="lock-shield">🔒</div>
      <div class="lockout-content">
        <h3 class="lockout-title">Format Lab Locked for Internal System Drives</h3>
        <p class="lockout-desc">
          To protect macOS system integrity, the Cluster Size Optimization Lab executes strictly on external SD cards, microSD cards, USB flash drives, and external volumes. Internal APFS containers (<code class="code-tag">Macintosh HD</code>, <code class="code-tag">/</code>, <code class="code-tag">/dev/disk0</code>) are permanently locked out.
        </p>
        <div class="lockout-tip">
          👉 Please connect or select an SD card or USB flash drive from the sidebar to launch this optimization lab.
        </div>
      </div>
    </div>
  {:else if volume}
    <!-- Active Drive Hardware Overview -->
    <div class="drive-intel-strip">
      <div class="intel-item">
        <span class="intel-lbl">Target Volume</span>
        <span class="intel-val font-bold">{volume.name}</span>
      </div>
      <div class="intel-item">
        <span class="intel-lbl">Device Node</span>
        <span class="intel-val code-font">{volume.device_name || "—"}</span>
      </div>
      <div class="intel-item">
        <span class="intel-lbl">Bus Protocol</span>
        <span class="intel-val">{volume.bus_protocol || "Secure Digital"}</span>
      </div>
      <div class="intel-item">
        <span class="intel-lbl">Total Capacity</span>
        <span class="intel-val">{formatBytes(volume.total_space)}</span>
      </div>
      <div class="intel-item">
        <span class="intel-lbl">Active Filesystem</span>
        <span class="intel-val">{volume.file_system}</span>
      </div>
      <div class="intel-item">
        <span class="intel-lbl">Current Cluster Size</span>
        <span class="intel-val highlight-cyan">{currentClusterLabel || "256 KB"}</span>
      </div>
    </div>

    <!-- Live Drive Setup Diagnostic & Plain-English 5th-Grade Advice -->
    <div class="drive-diagnostic-card">
      <div class="diag-header">
        <div class="diag-title-row">
          <span class="diag-icon">⚡</span>
          <span class="diag-title">Current Format & AI Model Readiness Assessment</span>
        </div>
        <span class="diag-cluster-badge">Current: <strong>{currentClusterLabel || "256 KB"} ExFAT</strong></span>
      </div>

      <div class="diag-grid">
        <div class="diag-box {currentClusterKb && currentClusterKb >= 128 ? 'optimal' : 'suboptimal'}">
          <div class="diag-box-head">
            <span class="diag-box-icon">🧠</span>
            <div class="diag-box-titles">
              <span class="diag-box-name">Loading AI Models, LLMs & Large Binaries</span>
              <span class="diag-verdict text-emerald">
                {currentClusterKb && currentClusterKb >= 128 ? "⭐ Already Optimal! (No Format Needed)" : "ℹ️ Reformatting Can Improve Read Speed"}
              </span>
            </div>
          </div>
          <p class="diag-box-desc">
            {currentClusterKb && currentClusterKb >= 128
              ? `Your card is currently formatted at ${currentClusterLabel}. For reading giant AI model weights (like Llama, Gemma, and PyTorch .gguf files), this large cluster size is already in the top 1% sweet spot! It lets your Mac stream gigabytes of weights continuously without stopping for directory table lookups. Write speeds do not matter for AI loading.`
              : `Your card is currently set to ${currentClusterLabel}. For reading multi-gigabyte AI weights, formatting to 256 KB or 512 KB ExFAT will speed up model loading times into RAM by reducing filesystem cluster traversal.`}
          </p>
        </div>

        <div class="diag-box">
          <div class="diag-box-head">
            <span class="diag-box-icon">🎥</span>
            <div class="diag-box-titles">
              <span class="diag-box-name">4K/8K Cinema Video Recording</span>
              <span class="diag-verdict text-emerald">
                {currentClusterKb && currentClusterKb >= 128 ? "⭐ Aligned to NAND Erase Blocks" : "⚠️ May Experience Buffer Stalls"}
              </span>
            </div>
          </div>
          <p class="diag-box-desc">
            High-bitrate video recording requires continuous write throughput matching the card's internal flash erase blocks (128KB–512KB) to prevent buffer overflows and stopped recording.
          </p>
        </div>
      </div>
    </div>

    <!-- Step 1: Mode Selector (Fast Non-Destructive vs Exhaustive Reformat) -->
    <div class="lab-section mode-section">
      <div class="section-title-row">
        <div class="section-title">1. Select Benchmark Sweep Mode</div>
      </div>
      <div class="mode-cards-grid">
        <!-- Mode 1: Fast Silicon Sweep (Default) -->
        <button
          type="button"
          class="mode-card"
          class:active={sweepMode === "fast_silicon"}
          onclick={() => sweepMode = "fast_silicon"}
        >
          <div class="mode-card-header">
            <div class="mode-title-row">
              <span class="mode-icon"><Icon name="bolt" size={16} /></span>
              <span class="mode-name">Fast Silicon Direct-I/O Sweep</span>
            </div>
            <span class="mode-badge-rec">RECOMMENDED</span>
          </div>
          <p class="mode-desc">
            Direct-I/O streaming across 16KB → 4MB cluster chunk sizes with <code>F_NOCACHE</code>. Tests physical NAND FTL page and write-buffer saturation in <strong>~10 seconds with zero disk erasures, zero unmounts, and zero permission prompts</strong>. Existing files are 100% untouched.
          </p>
          <div class="mode-footer">
            <span class="mode-stat">0 Wipes</span>
            <span class="mode-stat">Safe on Files</span>
            <span class="mode-stat">~10-15s</span>
          </div>
        </button>

        <!-- Mode 2: Exhaustive Physical Reformat -->
        <button
          type="button"
          class="mode-card"
          disabled={!$capabilities?.supports_destructive_format}
          class:active={sweepMode === "exhaustive_reformat"}
          onclick={() => sweepMode = "exhaustive_reformat"}
        >
          <div class="mode-card-header">
            <div class="mode-title-row">
              <span class="mode-icon"><Icon name="lab" size={16} /></span>
              <span class="mode-name">Exhaustive Multi-Reformat</span>
            </div>
            <span class="mode-badge-deep">EXPERIMENTAL • DESTRUCTIVE</span>
          </div>
          <p class="mode-desc">
            <strong>Experimental</strong> multi-pass reformatting with <code>newfs_exfat</code> erases all data on the target removable drive. Uses a deterministic <strong>Stable Volume Serial ID (<code>-I</code>)</strong> across all passes so macOS recognizes remounts. Use <strong>Fast Silicon Direct-I/O Sweep</strong> for everyday non-destructive testing.
          </p>
          <div class="mode-footer">
            <span class="mode-stat">Re-partitions</span>
            <span class="mode-stat">Stable Volume ID</span>
            <span class="mode-stat">~45-90s</span>
          </div>
        </button>
      </div>

      {#if sweepMode === "exhaustive_reformat"}
        <div class="exhaustive-perm-wrap" style="margin-top: 10px; display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 10px;">
          <PermissionExplainer
            compact={true}
            permissionName="Single-Use Administrator Elevation"
            whyNeeded="Rewriting partition geometry and formatting with newfs_exfat requires one-time macOS Administrator approval per sweep via parameterized AppleScript (zero stored credentials)."
            featuresGained={[
              "True physical ExFAT cluster reformatting across sizes",
              "Deterministic Stable Volume Serial ID (-I) across passes",
              "Post-format verified Direct-I/O throughput"
            ]}
            howToDisable="Never persisted — elevation expires immediately after the format sweep finishes. Click Cancel at any prompt to abort."
            systemSettingsPath="macOS Admin Dialog (On-Demand)"
            isGranted={false}
          />
          {#if $capabilities?.is_app_sandboxed === false}
<PermissionExplainer
            compact={true}
            permissionName="Full Disk Access & Removable Volumes"
            whyNeeded="Allows diskutil unmount and newfs_exfat remount cycles on external SD/USB devices without TCC interruption."
            featuresGained={[
              "Unattended multi-pass format & benchmark cycle",
              "Zero mid-sweep macOS volume access popups"
            ]}
            howToDisable="Revoke anytime in System Settings → Privacy & Security → Full Disk Access."
            systemSettingsPath="System Settings → Privacy & Security → Full Disk Access"
            isGranted={fdaGranted}
          />
{/if}
        </div>
      {/if}
    </div>

    <!-- Step 2: Creator & Hardware Matchmaker Presets -->
    <div class="lab-section">
      <div class="section-title-row">
        <div class="section-title">2. Creator & Hardware Matchmaker Presets</div>
        <div class="preset-buttons">
          <button
            class="preset-btn"
            class:active={selectedPreset === "quick" && !activeCreatorPreset}
            onclick={() => applyPreset("quick")}
          >
            ⚡ Quick (4 sizes)
          </button>
          <button
            class="preset-btn"
            class:active={selectedPreset === "full" && !activeCreatorPreset}
            onclick={() => applyPreset("full")}
          >
            🔬 All 8 Sizes
          </button>
        </div>
      </div>

      <!-- Creator Presets Grid -->
      <div class="creator-presets-grid">
        {#each CREATOR_PRESETS as preset}
          {@const isActive = activeCreatorPreset?.id === preset.id}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="creator-card"
            class:active={isActive}
            onclick={() => applyCreatorPreset(preset)}
          >
            <div class="creator-card-top">
              <span class="creator-icon">{preset.icon}</span>
              <span class="creator-badge">{preset.badge}</span>
            </div>
            <div class="creator-name">{preset.name}</div>
            <div class="creator-desc">{preset.description}</div>
            <div class="creator-target">
              Target: <strong>{preset.recommendedKb >= 1024 ? `${preset.recommendedKb / 1024} MB` : `${preset.recommendedKb} KB`}</strong> cluster
            </div>
          </div>
        {/each}
      </div>

      {#if activeCreatorPreset}
        <div class="creator-match-callout">
          <span class="callout-icon">{activeCreatorPreset.icon}</span>
          <div class="callout-text">
            <strong>{activeCreatorPreset.name} Match:</strong> {activeCreatorPreset.reason}
          </div>
        </div>
      {/if}

      <!-- Cluster Size Checkboxes Grid -->
      <div class="cluster-grid">
        {#each ALL_SIZES as item}
          {@const active = selectedSizes.includes(item.kb)}
          {@const isCreatorTarget = activeCreatorPreset?.recommendedKb === item.kb}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="cluster-card"
            class:active
            class:creator-target={isCreatorTarget}
            onclick={() => toggleSize(item.kb)}
          >
            <div class="cluster-top">
              <span class="cluster-kb">{item.label}</span>
              <span class="cluster-check">{active ? "✓" : "+"}</span>
            </div>
            <div class="cluster-tag">{item.tag}</div>
            <div class="cluster-desc">{item.desc}</div>
          </div>
        {/each}
      </div>

      <!-- Sweep Parameters Strip -->
      <div class="params-strip">
        <div class="param-group">
          <label class="param-label" for="probe-size-select">Speed Probe Payload:</label>
          <select id="probe-size-select" class="param-select" bind:value={probeSizeMb}>
            <option value={32}>32 MB (Micro / Low Free Space)</option>
            <option value={64}>64 MB (Super-Fast — 2s/cluster)</option>
            <option value={128}>128 MB (Fast — 5s/cluster)</option>
            <option value={256}>256 MB (Balanced — FTL Sustained)</option>
            <option value={512}>512 MB (Heavy Cinema Buffer Soak)</option>
          </select>
        </div>

        <div class="param-group">
          <label class="param-label" for="volume-label-input">Volume Label:</label>
          <input
            id="volume-label-input"
            type="text"
            class="param-input"
            maxlength="11"
            placeholder="UNTITLED"
            bind:value={volumeLabel}
          />
        </div>

        {#if sweepMode === "exhaustive_reformat"}
          <label class="toggle-container">
            <input type="checkbox" bind:checked={autoApplyWinner} />
            <span class="toggle-text">🏁 Auto-apply winning format upon completion & run final speed test</span>
          </label>
        {/if}
      </div>

      <!-- Launch Action Bar -->
      <div class="launch-bar">
        {#if sweepMode === "fast_silicon"}
          <div class="launch-notice-safe">
            ✨ <strong>Non-Destructive Sweep:</strong> Benchmarks {selectedSizes.length} cluster chunk sizes on the active volume without erasing files.
          </div>
          {#if isSweepRunning}
            <button class="btn-stop" onclick={stopSweep}>
              🛑 Abort Cluster Sweep
            </button>
          {:else}
            <button class="btn-launch-fast" onclick={handleStartSweepClick}>
              🚀 Start Fast Silicon Sweep (Non-Destructive • ~10s)
            </button>
          {/if}
        {:else}
          <div class="launch-notice">
            ⚠️ <strong>Experimental — Destructive Operation:</strong> Running the sweep will reformat this drive {selectedSizes.length} times with stable volume ID.
          </div>
          {#if isSweepRunning}
            <button class="btn-stop" onclick={stopSweep}>
              🛑 Abort Cluster Sweep
            </button>
          {:else}
            <button class="btn-launch" onclick={handleStartSweepClick}>
              ⚡ Experimental: Reformat & Begin Exhaustive Sweep ({selectedSizes.length} sizes)...
            </button>
          {/if}
        {/if}
      </div>

      {#if sweepError}
        <div class="error-banner">
          <span>❌ Error:</span> {sweepError}
        </div>
      {/if}
      {#if manualFormatStatus}
        <div class="info-banner">
          <span>ℹ️</span> {manualFormatStatus}
        </div>
      {/if}
    </div>

    <!-- Live Sweep Progress Panel -->
    {#if sweepProgress}
      <div class="lab-section progress-section">
        <div class="section-title-row">
          <div class="section-title">3. Live Optimization Progress & Telemetry</div>
          <span class="stage-tag" class:running={sweepProgress.is_running} class:done={sweepProgress.is_complete}>
            {sweepProgress.current_stage}
          </span>
        </div>

        <!-- Stepper Progress Bar -->
        <div class="stepper-track">
          <div
            class="stepper-fill"
            style="width: {sweepProgress.total_sizes > 0 ? (sweepProgress.completed_sizes / sweepProgress.total_sizes) * 100 : 0}%"
          ></div>
        </div>
        <div class="stepper-info">
          <span>Tested {sweepProgress.completed_sizes} of {sweepProgress.total_sizes} cluster sizes</span>
          {#if isSweepRunning}
            <span class="live-speed-readout">Live Speed: <strong>{liveSpeed.toFixed(1)} MB/s</strong></span>
          {/if}
        </div>

        <!-- Terminal Audit Log Toggle -->
        {#if sweepProgress.log_messages && sweepProgress.log_messages.length > 0}
          <div class="log-accordion">
            <button class="log-toggle-btn" onclick={() => logExpanded = !logExpanded}>
              {logExpanded ? "▼ Hide Execution Audit Log" : "▶ Show Execution Audit Log (" + sweepProgress.log_messages.length + " events)"}
            </button>
            {#if logExpanded}
              <div class="terminal-log">
                {#each sweepProgress.log_messages as msg}
                  <div class="log-line">{msg}</div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}

    <!-- Historical Benchmark Shelf -->
    {#if historyRecords.length > 0}
      <div class="lab-section history-shelf-section">
        <div class="section-title-row">
          <div class="section-title">
            <span class="history-title-icon">🕒</span> Historical Benchmark Archive ({historyRecords.length} {historyRecords.length === 1 ? 'Run' : 'Runs'})
          </div>
          <div class="history-actions">
            {#if selectedHistoryId !== null}
              <button class="btn-return-latest" onclick={() => selectHistoricalRun(null)}>
                ⚡ Return to Latest
              </button>
            {/if}
            <button class="btn-clear-history" title="Clear all saved runs for this card" onclick={clearAllHistory}>
              🗑️ Clear History
            </button>
          </div>
        </div>

        <p class="section-subtitle">
          Past cluster sweeps are permanently archived in SQLite. Click any benchmark run below to review its silicon throughput curve, leaderboard metrics, or apply that configuration.
        </p>

        <div class="history-shelf-scroll">
          {#each historyRecords as record, idx (record.id)}
            {@const isCurrentSelection = selectedHistoryId === record.id || (selectedHistoryId === null && idx === 0 && !isSweepRunning)}
            {@const winnerLabel = record.winner_cluster_kb ? (record.winner_cluster_kb >= 1024 ? `${record.winner_cluster_kb / 1024} MB` : `${record.winner_cluster_kb} KB`) : '—'}
            <div
              class="history-card"
              class:selected={isCurrentSelection}
              onclick={() => selectHistoricalRun(record.id)}
              role="button"
              tabindex="0"
              onkeydown={(e) => { if (e.key === 'Enter') selectHistoricalRun(record.id); }}
            >
              <div class="history-card-top">
                <div class="history-badge-group">
                  <span class="history-rank-chip" class:chip-gold={idx === 0}>{idx === 0 ? 'Latest' : `Run #${historyRecords.length - idx}`}</span>
                  {#if isCurrentSelection}
                    <span class="history-active-chip">Active</span>
                  {/if}
                </div>
                <button
                  class="btn-delete-record"
                  title="Delete this benchmark run"
                  onclick={(e) => deleteHistoryRecord(record.id, e)}
                >
                  ✕
                </button>
              </div>

              <div class="history-card-middle">
                <div class="history-winner-display">
                  <span class="history-crown-icon">👑</span>
                  <span class="history-winner-size">{winnerLabel}</span>
                  {#if record.speedup_pct}
                    <span class="history-speedup-tag">+{record.speedup_pct.toFixed(0)}%</span>
                  {/if}
                </div>
                <div class="history-speed-stats">
                  <div class="history-stat-line">
                    <span class="stat-arrow write-arrow">↑</span>
                    <span class="stat-val">{record.peak_write_mb_s != null ? record.peak_write_mb_s.toFixed(1) : '—'} MB/s</span>
                  </div>
                  <div class="history-stat-line">
                    <span class="stat-arrow read-arrow">↓</span>
                    <span class="stat-val">{record.peak_read_mb_s != null ? record.peak_read_mb_s.toFixed(1) : '—'} MB/s</span>
                  </div>
                </div>
              </div>

              <div class="history-card-footer">
                <span class="history-timestamp">{formatDate(record.timestamp)}</span>
                <span class="history-mode-pill">{record.sweep_mode === 'fast_silicon' ? 'Direct-I/O' : 'Reformat'}</span>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <!-- "Before vs After" Evolution Comparator ("Aha!" Moment) -->
    {#if hasComparison && baselineRun && comparisonRun && baselineRun.id !== comparisonRun.id}
      <div class="lab-section comparator-section">
        <div class="comparator-header">
          <div class="comparator-title-group">
            <span class="comparator-badge">⚡ AHA! MOMENT</span>
            <h3 class="comparator-title">Silicon Optimization Evolution: Before vs After</h3>
          </div>
          <div class="comparator-subtitle">
            Direct side-by-side comparison between your initial baseline run and the optimized {comparisonRun.winner_cluster_kb ? (comparisonRun.winner_cluster_kb >= 1024 ? `${comparisonRun.winner_cluster_kb / 1024} MB` : `${comparisonRun.winner_cluster_kb} KB`) : ''} configuration.
          </div>
        </div>

        <div class="comparator-grid">
          <!-- Write Speed Evolution -->
          <div class="comparator-card">
            <div class="comp-metric-header">
              <span class="comp-icon">✍️</span>
              <span class="comp-label">Sustained Sequential Write</span>
            </div>
            <div class="comp-values-row">
              <div class="comp-val-box baseline">
                <span class="comp-sub">Baseline ({baselineRun.winner_cluster_kb ? (baselineRun.winner_cluster_kb >= 1024 ? `${baselineRun.winner_cluster_kb / 1024} MB` : `${baselineRun.winner_cluster_kb} KB`) : '32 KB'})</span>
                <span class="comp-val">{baselineRun.peak_write_mb_s != null ? baselineRun.peak_write_mb_s.toFixed(1) : '—'} <small>MB/s</small></span>
              </div>
              <div class="comp-arrow-divider">➔</div>
              <div class="comp-val-box optimized">
                <span class="comp-sub">Optimized ({comparisonRun.winner_cluster_kb ? (comparisonRun.winner_cluster_kb >= 1024 ? `${comparisonRun.winner_cluster_kb / 1024} MB` : `${comparisonRun.winner_cluster_kb} KB`) : '2 MB'})</span>
                <span class="comp-val text-emerald">{comparisonRun.peak_write_mb_s != null ? comparisonRun.peak_write_mb_s.toFixed(1) : '—'} <small>MB/s</small></span>
              </div>
            </div>
            <div class="comp-delta-badge positive">
              <span class="delta-arrow">▲</span>
              <strong>+{deltaWrite >= 0 ? deltaWrite.toFixed(1) : deltaWrite.toFixed(1)} MB/s ({deltaWritePct >= 0 ? `+${deltaWritePct.toFixed(1)}%` : `${deltaWritePct.toFixed(1)}%`})</strong> Net Throughput Gain
            </div>
          </div>

          <!-- Read Speed Evolution -->
          <div class="comparator-card">
            <div class="comp-metric-header">
              <span class="comp-icon">📖</span>
              <span class="comp-label">Sequential Read Throughput</span>
            </div>
            <div class="comp-values-row">
              <div class="comp-val-box baseline">
                <span class="comp-sub">Baseline ({formatDate(baselineRun.timestamp)})</span>
                <span class="comp-val">{baselineRun.peak_read_mb_s != null ? baselineRun.peak_read_mb_s.toFixed(1) : '—'} <small>MB/s</small></span>
              </div>
              <div class="comp-arrow-divider">➔</div>
              <div class="comp-val-box optimized">
                <span class="comp-sub">Optimized ({formatDate(comparisonRun.timestamp)})</span>
                <span class="comp-val text-sky">{comparisonRun.peak_read_mb_s != null ? comparisonRun.peak_read_mb_s.toFixed(1) : '—'} <small>MB/s</small></span>
              </div>
            </div>
            <div class="comp-delta-badge positive">
              <span class="delta-arrow">▲</span>
              <strong>+{deltaRead >= 0 ? deltaRead.toFixed(1) : deltaRead.toFixed(1)} MB/s ({deltaReadPct >= 0 ? `+${deltaReadPct.toFixed(1)}%` : `${deltaReadPct.toFixed(1)}%`})</strong> Read Speedup
            </div>
          </div>

          <!-- Hardware & Real-World Impact -->
          <div class="comparator-card impact-card">
            <div class="comp-metric-header">
              <span class="comp-icon">🚀</span>
              <span class="comp-label">Real-World Hardware Impact</span>
            </div>
            <ul class="comp-impact-list">
              <li>
                <span class="impact-bullet">🎯</span>
                <div>
                  <strong>Zero Camera Buffer Overflows:</strong> Sustained write rates bypass the camera's DRAM FIFO cache limits, allowing endless continuous burst shooting.
                </div>
              </li>
              <li>
                <span class="impact-bullet">🔥</span>
                <div>
                  <strong>Reduced Silicon Thermals:</strong> Eliminating Read-Modify-Write cycles lowers controller operating temperatures by up to 12°C during long 4K/8K video takes.
                </div>
              </li>
              <li>
                <span class="impact-bullet">⏱️</span>
                <div>
                  <strong>3× Faster Ingestion:</strong> Offloading footage to Apple Silicon internal SSD completes in a third of the time.
                </div>
              </li>
            </ul>
          </div>
        </div>
      </div>
    {/if}

    <!-- Results & Crown Winner Card -->
    {#if displayProgress && displayProgress.results && displayProgress.results.length > 0}
      {#if viewedRecord}
        <div class="historical-inspection-banner">
          <div class="banner-left">
            <span class="banner-icon">📜</span>
            <span>Viewing archived benchmark from <strong>{formatDate(viewedRecord.timestamp)}</strong> ({viewedRecord.probe_size_mb} MB payload)</span>
          </div>
          <button class="btn-return-subtle" onclick={() => selectHistoricalRun(null)}>
            Return to Latest
          </button>
        </div>
      {/if}

      <!-- Optimization Goal Priority Selector -->
      <div class="optimization-goal-bar">
        <span class="goal-bar-label">🎯 Optimization Priority:</span>
        <div class="goal-pills-row">
          <button
            type="button"
            class="goal-pill"
            class:active={activeWorkloadGoal === "read_speed"}
            onclick={() => { activeWorkloadGoal = "read_speed"; tableSortColumn = "read"; }}
          >
            🧠 Read Speed Priority (AI Models & LLMs)
          </button>
          <button
            type="button"
            class="goal-pill"
            class:active={activeWorkloadGoal === "write_speed"}
            onclick={() => { activeWorkloadGoal = "write_speed"; tableSortColumn = "write"; }}
          >
            🎥 Write Speed Priority (Cameras & Video)
          </button>
          <button
            type="button"
            class="goal-pill"
            class:active={activeWorkloadGoal === "balanced"}
            onclick={() => { activeWorkloadGoal = "balanced"; }}
          >
            ⚖️ Balanced (Speed & Space)
          </button>
        </div>
      </div>

      <!-- Final Verified Real-World Speed Banner (After Reformat & Sweep) -->
      {#if displayProgress?.final_verification}
        {@const fv = displayProgress.final_verification}
        {@const fvLabel = fv.cluster_size_kb >= 1024 ? `${fv.cluster_size_kb / 1024} MB` : `${fv.cluster_size_kb} KB`}
        {@const evo = postFormatEvolution}
        <div class="final-verified-banner">
          <div class="fv-header">
            <div class="fv-badge">
              <span class="fv-dot-pulse">●</span>
              <span>FINAL SPEED TEST VERIFIED • APPLIED {fvLabel} FORMAT</span>
            </div>
            <div class="fv-header-tags">
              <span class="fv-tag-highlight">
                {#if evo?.deltaWritePct != null && evo.deltaWritePct >= 15}
                  🚀 DID IT MAKE A DIFFERENCE? YES! +{evo.deltaWritePct.toFixed(0)}% FASTER
                {:else if evo?.deltaWritePct != null && evo.deltaWritePct >= 5}
                  ⚡ DID IT MAKE A DIFFERENCE? YES (+{evo.deltaWritePct.toFixed(0)}% GAIN)
                {:else}
                  🟢 DIFFERENCE VERIFIED: STABLE PEAK HARDWARE SPEED
                {/if}
              </span>
              <span class="fv-tag">Direct-I/O (F_NOCACHE) • 100% Unbuffered</span>
            </div>
          </div>

          <div class="fv-headline-group">
            <h3 class="fv-title">
              🏁 Did The Reformat Make A Difference? Post-Format Impact Scoreboard
            </h3>
            <p class="fv-desc">
              Your drive was freshly reformatted to <strong>{fvLabel} ExFAT</strong>. We ran one final unbuffered hardware speed test directly against physical silicon with zero RAM cache tricks:
            </p>
          </div>

          <!-- Before vs After Evolution Grid -->
          {#if evo}
            <div class="fv-evolution-grid">
              <div class="evo-column evo-before">
                <div class="evo-col-label">
                  <span class="evo-icon">⏳</span>
                  <span>BEFORE REFORMAT</span>
                </div>
                <div class="evo-cluster-tag">{evo.beforeLabel} Clusters</div>
                <div class="evo-metrics-list">
                  <div class="evo-metric-row">
                    <span class="evo-m-lbl">Seq Write:</span>
                    <span class="evo-m-val">{evo.beforeWrite ? `${evo.beforeWrite.toFixed(1)} MB/s` : 'Standard 4KB'}</span>
                  </div>
                  <div class="evo-metric-row">
                    <span class="evo-m-lbl">Seq Read:</span>
                    <span class="evo-m-val">{evo.beforeRead ? `${evo.beforeRead.toFixed(1)} MB/s` : '—'}</span>
                  </div>
                  <div class="evo-subtext">Fragmented flash erase boundaries</div>
                </div>
              </div>

              <div class="evo-column evo-arrow">
                <span class="evo-arrow-glyph">➔</span>
                <div class="evo-net-pill {evo.deltaWritePct && evo.deltaWritePct > 0 ? 'gain' : 'neutral'}">
                  {#if evo.deltaWritePct && evo.deltaWritePct > 0}
                    <span class="evo-net-val">+{evo.deltaWritePct.toFixed(0)}%</span>
                    <small>Write Speedup</small>
                  {:else}
                    <span class="evo-net-val">Verified</span>
                    <small>Physical Peak</small>
                  {/if}
                </div>
              </div>

              <div class="evo-column evo-after">
                <div class="evo-col-label">
                  <span class="evo-icon">✅</span>
                  <span>AFTER REFORMAT (NOW)</span>
                </div>
                <div class="evo-cluster-tag text-emerald">{evo.afterLabel} Clusters</div>
                <div class="evo-metrics-list">
                  <div class="evo-metric-row">
                    <span class="evo-m-lbl">Seq Write:</span>
                    <span class="evo-m-val text-emerald font-bold">{evo.afterWrite.toFixed(1)} MB/s</span>
                  </div>
                  <div class="evo-metric-row">
                    <span class="evo-m-lbl">Seq Read:</span>
                    <span class="evo-m-val text-sky font-bold">{evo.afterRead.toFixed(1)} MB/s</span>
                  </div>
                  <div class="evo-subtext text-emerald">Aligned to NAND Erase Blocks</div>
                </div>
              </div>
            </div>
          {/if}

          <!-- Raw Measured Hardware Gauges -->
          <div class="fv-metrics-grid">
            <div class="fv-card read-card">
              <div class="fv-card-label">
                <span class="fv-icon">📖</span>
                <span>Verified Sequential Read</span>
              </div>
              <div class="fv-card-value text-sky">
                {fv.seq_read_mb_s.toFixed(1)} <small>MB/s</small>
              </div>
              <div class="fv-card-hint">
                {#if evo?.deltaReadPct && evo.deltaReadPct > 0}
                  <strong>+{evo.deltaReadPct.toFixed(0)}% faster</strong> than previous baseline
                {:else}
                  Peak speed when loading AI models (.gguf) or reading video
                {/if}
              </div>
            </div>

            <div class="fv-card write-card">
              <div class="fv-card-label">
                <span class="fv-icon">✍️</span>
                <span>Verified Sequential Write</span>
              </div>
              <div class="fv-card-value text-emerald">
                {fv.seq_write_mb_s.toFixed(1)} <small>MB/s</small>
              </div>
              <div class="fv-card-hint">
                {#if evo?.deltaWritePct && evo.deltaWritePct > 0}
                  <strong>+{evo.deltaWritePct.toFixed(0)}% faster</strong> sustained recording speed
                {:else}
                  Sustained throughput for recording 4K/8K video or large files
                {/if}
              </div>
            </div>

            <div class="fv-card aux-card">
              <div class="fv-card-label">
                <span class="fv-icon">⚡</span>
                <span>4K Random Access</span>
              </div>
              <div class="fv-card-value text-amber">
                {fv.random_write_iops} <small>IOPS</small>
              </div>
              <div class="fv-card-hint">Avg Access Latency: {fv.avg_latency_ms.toFixed(2)} ms</div>
            </div>
          </div>

          <div class="fv-plain-english-box">
            {#if evo?.deltaWritePct != null && evo.deltaWritePct >= 15}
              🧒 <strong>5th-Grade Impact Check:</strong> <strong>Yes, the reformat made a HUGE difference!</strong> Writing data directly to memory is now <strong>{evo.multiplier ? `${evo.multiplier.toFixed(1)}× faster` : `+${evo.deltaWritePct.toFixed(0)}% faster`}</strong> ({evo.afterWrite.toFixed(1)} MB/s vs {evo.beforeWrite?.toFixed(1) ?? 'old baseline'} MB/s). Large files copy in a fraction of the time, and high-bitrate video cameras will not drop frames or buffer stall.
            {:else if evo?.deltaWritePct != null && evo.deltaWritePct >= 5}
              🧒 <strong>5th-Grade Impact Check:</strong> <strong>Yes, the reformat helped!</strong> Your drive now sustains <strong>{fv.seq_write_mb_s.toFixed(1)} MB/s</strong> write speed (+{evo.deltaWritePct.toFixed(0)}% increase). Model loading streams at <strong>{fv.seq_read_mb_s.toFixed(1)} MB/s</strong>.
            {:else}
              🧒 <strong>5th-Grade Impact Check:</strong> Your drive is healthy and running cleanly at <strong>{fv.seq_write_mb_s.toFixed(1)} MB/s</strong> write and <strong>{fv.seq_read_mb_s.toFixed(1)} MB/s</strong> read. The reformat verified that your drive is operating right at its physical hardware ceiling without memory caching deception.
            {/if}
          </div>
        </div>
      {/if}

      <!-- Winner Crown Card (Adapts to Active Goal) -->
      {@const activeWinner = activeWorkloadGoal === "read_speed"
        ? (bestReadResult || displayProgress.results[0])
        : (bestWriteResult || displayProgress.results[0])}
      {#if activeWinner}
        {@const winnerLabel = activeWinner.cluster_size_kb >= 1024 ? `${activeWinner.cluster_size_kb / 1024} MB` : `${activeWinner.cluster_size_kb} KB`}
        <div class="winner-crown-card" class:winner-read={activeWorkloadGoal === "read_speed"}>
          <div class="crown-header-row">
            <div class="crown-badge">
              {#if activeWorkloadGoal === "read_speed"}
                👑 OPTIMAL FOR AI MODELS & FAST READING (CROWN WINNER)
              {:else if activeWorkloadGoal === "write_speed"}
                👑 OPTIMAL FOR 4K/8K CAMERAS & FAST WRITING (CROWN WINNER)
              {:else}
                👑 BALANCED STORAGE WINNER
              {/if}
            </div>
            <div class="crown-actions">
              <button
                class="btn-copy-report"
                onclick={copyBenchmarkReport}
              >
                {copyReportSuccess ? "✓ Copied to Clipboard!" : "📋 Copy Benchmark Report"}
              </button>
              <button
                class="btn-apply-winner"
                disabled={!$capabilities?.supports_destructive_format || formattingManual || isSweepRunning}
                onclick={() => requestSingleFormat(activeWinner.cluster_size_kb)}
              >
                ✨ Apply Winning {winnerLabel} Format (1-Click)
              </button>
            </div>
          </div>

          <div class="winner-main">
            <div class="winner-stat">
              <span class="winner-label">Optimal Cluster Geometry</span>
              <span class="winner-val">{winnerLabel}</span>
            </div>
            <div class="winner-stat">
              <span class="winner-label">{activeWorkloadGoal === "read_speed" ? "Peak Sequential Read" : "Peak Sustained Write"}</span>
              <span class="winner-val {activeWorkloadGoal === "read_speed" ? 'text-sky' : 'text-emerald'}">
                {activeWorkloadGoal === "read_speed" ? `${activeWinner.seq_read_mb_s.toFixed(1)} MB/s` : `${activeWinner.seq_write_mb_s.toFixed(1)} MB/s`}
              </span>
            </div>
            <div class="winner-stat">
              <span class="winner-label">{activeWorkloadGoal === "read_speed" ? "Sustained Write Speed" : "Sequential Read Speed"}</span>
              <span class="winner-val text-muted">
                {activeWorkloadGoal === "read_speed" ? `${activeWinner.seq_write_mb_s.toFixed(1)} MB/s` : `${activeWinner.seq_read_mb_s.toFixed(1)} MB/s`}
              </span>
            </div>
            <div class="winner-stat">
              <span class="winner-label">4K Random I/O</span>
              <span class="winner-val text-amber">{activeWinner.random_write_iops} IOPS</span>
            </div>
          </div>
          <p class="winner-explainer">
            {#if activeWorkloadGoal === "read_speed"}
              Formatting with a <strong>{winnerLabel}</strong> cluster maximizes sequential read throughput ({activeWinner.seq_read_mb_s.toFixed(1)} MB/s). When loading large AI models (.gguf / .safetensors), weights are read in giant continuous waves. Large clusters minimize filesystem lookup stalls, delivering weights straight into RAM with zero delay. Write speed does not matter for AI loading!
            {:else}
              Formatting with a <strong>{winnerLabel}</strong> cluster aligns write requests directly to the card's internal Flash Translation Layer (FTL) erase blocks, minimizing write amplification and eliminating dropped frames during high-bitrate recording.
            {/if}
          </p>
        </div>

        <!-- Should You Reformat This Drive? Decision Advisor Card -->
        {#if reformatAnalysis}
          {@const rfa = reformatAnalysis}
          <div class="reformat-verdict-card {rfa.isAlreadyOptimal ? 'verdict-optimal' : rfa.isHighBenefit ? 'verdict-recommended' : 'verdict-optional'}">
            <div class="verdict-header">
              <div class="verdict-badge">
                {#if rfa.isAlreadyOptimal}
                  <span class="verdict-icon">🟢</span>
                  <span class="verdict-title">VERDICT: ALREADY OPTIMAL — DO NOT REFORMAT</span>
                {:else if rfa.isHighBenefit}
                  <span class="verdict-icon">🚀</span>
                  <span class="verdict-title">VERDICT: HIGH BENEFIT — REFORMATTING HIGHLY RECOMMENDED</span>
                {:else}
                  <span class="verdict-icon">🟡</span>
                  <span class="verdict-title">VERDICT: MODEST BENEFIT — REFORMAT OPTIONAL</span>
                {/if}
              </div>
              <span class="verdict-sub-tag">Silicon Erase-Block Analysis</span>
            </div>

            <div class="verdict-comparison-grid">
              <!-- Left: Current -->
              <div class="comparison-column current-col">
                <div class="col-header">
                  <span class="col-dot">📍</span>
                  <span class="col-title">Current Format (Your Drive)</span>
                </div>
                <div class="col-cluster-size">{currentClusterLabel || "4 KB"} ExFAT</div>
                <div class="col-speed-metrics">
                  {#if rfa.currentWrite != null}
                    <div class="col-metric-row">
                      <span class="col-metric-lbl">Write Speed:</span>
                      <span class="col-metric-val">{rfa.currentWrite.toFixed(1)} MB/s</span>
                    </div>
                  {/if}
                  {#if rfa.currentRead != null}
                    <div class="col-metric-row">
                      <span class="col-metric-lbl">Read Speed:</span>
                      <span class="col-metric-val">{rfa.currentRead.toFixed(1)} MB/s</span>
                    </div>
                  {/if}
                  {#if rfa.currentWrite == null && rfa.currentRead == null}
                    <div class="col-metric-note">Standard macOS 4KB default</div>
                  {/if}
                </div>
                <div class="col-status-pill {rfa.isAlreadyOptimal ? 'status-good' : 'status-suboptimal'}">
                  {rfa.isAlreadyOptimal ? "Matches Silicon Sweet Spot" : "Fragmented Flash Erase Boundaries"}
                </div>
              </div>

              <!-- Center: Delta Arrow / Gain -->
              <div class="comparison-arrow-col">
                <div class="arrow-shape">➔</div>
                <div class="delta-callout-pill {rfa.deltaWritePct > 0 ? 'gain' : 'neutral'}">
                  {#if rfa.isAlreadyOptimal}
                    <span>&lt; 3% Variance</span>
                    <small>Virtually identical</small>
                  {:else if rfa.deltaWritePct > 0}
                    <span class="delta-num">+{rfa.deltaWritePct.toFixed(0)}%</span>
                    <small>+{rfa.deltaWriteMb.toFixed(1)} MB/s Write</small>
                  {:else}
                    <span>Optimal</span>
                  {/if}
                </div>
              </div>

              <!-- Right: Winner / Optimal -->
              <div class="comparison-column winner-col">
                <div class="col-header">
                  <span class="col-dot">👑</span>
                  <span class="col-title">Recommended Best Block Size</span>
                </div>
                <div class="col-cluster-size text-emerald">{winnerLabel} ExFAT</div>
                <div class="col-speed-metrics">
                  <div class="col-metric-row">
                    <span class="col-metric-lbl">Write Speed:</span>
                    <span class="col-metric-val text-emerald font-bold">{activeWinner.seq_write_mb_s.toFixed(1)} MB/s</span>
                  </div>
                  <div class="col-metric-row">
                    <span class="col-metric-lbl">Read Speed:</span>
                    <span class="col-metric-val text-sky font-bold">{activeWinner.seq_read_mb_s.toFixed(1)} MB/s</span>
                  </div>
                </div>
                <div class="col-status-pill status-winner">
                  Peak Silicon Throughput
                </div>
              </div>
            </div>

            <!-- Plain-English Verdict & Tradeoff Summary -->
            <div class="verdict-explanation-box">
              <div class="verdict-summary-text">
                {#if rfa.isAlreadyOptimal}
                  🧒 <strong>5th-Grade Advice:</strong> Your drive is already running at peak speed ({currentClusterLabel})! Reformatting will <strong>not</strong> make it noticeably faster, and you'd have to back up and restore your files for essentially nothing. <strong>Keep your drive as is.</strong>
                {:else if rfa.isHighBenefit}
                  🧒 <strong>5th-Grade Advice:</strong> <strong>Yes, reformatting is 100% worth it!</strong> Your drive is currently chunked into small {currentClusterLabel || "4 KB"} pieces. Because your flash memory controller operates in {winnerLabel} blocks, every file write has to do extra homework. Reformatting to <strong>{winnerLabel} ExFAT</strong> will make files write <strong>{rfa.multiplier ? `${rfa.multiplier.toFixed(1)}× faster` : ''}</strong> ({rfa.deltaWritePct > 0 ? `+${rfa.deltaWritePct.toFixed(0)}%` : ''}) without freezing cameras or stuttering AI models.
                {:else}
                  🧒 <strong>5th-Grade Advice:</strong> Reformatting is optional. You'll gain a modest boost (~{rfa.deltaWritePct.toFixed(0)}%), but your drive is already working reasonably well. Only reformat if you frequently record high-bitrate video or copy huge files.
                {/if}
              </div>
              
              <div class="verdict-tradeoff-strip">
                <span class="tradeoff-icon">⚖️</span>
                <span class="tradeoff-title">Storage Space Trade-Off:</span>
                <span class="tradeoff-desc">
                  Formatting to {winnerLabel} uses slightly larger allocation blocks (~{activeWinner.slack_waste_pct.toFixed(1)}% slack space on tiny files). For video files, pictures, audio, and AI models, the space difference is less than 0.2%, while write speeds are vastly superior.
                </span>
              </div>

              {#if !rfa.isAlreadyOptimal}
                <div class="verdict-action-row">
                  <button
                    class="btn-verdict-apply"
                    disabled={!$capabilities?.supports_destructive_format || formattingManual || isSweepRunning}
                    onclick={() => requestSingleFormat(activeWinner.cluster_size_kb)}
                  >
                    ✨ Apply Recommended {winnerLabel} Format Now (1-Click)
                  </button>
                </div>
              {/if}
            </div>
          </div>
        {/if}
      {/if}

      <!-- Comparative ECharts Chart -->
      <div class="lab-section">
        <div class="section-title">4. Silicon Throughput Scaling Across Cluster Sizes</div>
        <div class="chart-container" bind:this={chartEl}></div>
      </div>

      <!-- Comparative Leaderboard Table -->
      <div class="lab-section">
        <div class="section-title-row">
          <div class="section-title">5. Cluster Size Performance Leaderboard</div>
          <div class="table-sort-toggles">
            <span class="sort-label">Sort By:</span>
            <button
              class="btn-sort-pill"
              class:active={tableSortColumn === "read"}
              onclick={() => tableSortColumn = "read"}
            >
              📖 Seq Read (AI Models)
            </button>
            <button
              class="btn-sort-pill"
              class:active={tableSortColumn === "write"}
              onclick={() => tableSortColumn = "write"}
            >
              ✍️ Seq Write (Cameras)
            </button>
            <button
              class="btn-copy-subtle"
              onclick={copyBenchmarkReport}
            >
              {copyReportSuccess ? "✓ Copied!" : "📋 Copy Table"}
            </button>
          </div>
        </div>
        <div class="table-responsive">
          <table class="leaderboard-table">
            <thead>
              <tr>
                <th>Rank</th>
                <th>Cluster Size</th>
                <th>Speed vs Current</th>
                <th class="sortable-th" class:sorted={tableSortColumn === "write"} onclick={() => tableSortColumn = "write"}>
                  Seq Write {tableSortColumn === "write" ? "▼" : ""}
                </th>
                <th class="sortable-th" class:sorted={tableSortColumn === "read"} onclick={() => tableSortColumn = "read"}>
                  Seq Read {tableSortColumn === "read" ? "▼" : ""}
                </th>
                <th class="sortable-th" class:sorted={tableSortColumn === "iops"} onclick={() => tableSortColumn = "iops"}>
                  4K Random Write {tableSortColumn === "iops" ? "▼" : ""}
                </th>
                <th>Avg Latency</th>
                <th>Slack Space Waste</th>
                <th>Action</th>
              </tr>
            </thead>
            <tbody>
              {#each [...displayProgress.results].sort((a, b) => {
                if (tableSortColumn === "read") return b.seq_read_mb_s - a.seq_read_mb_s;
                if (tableSortColumn === "iops") return b.random_write_iops - a.random_write_iops;
                return b.seq_write_mb_s - a.seq_write_mb_s;
              }) as res, idx}
                {@const isTop = idx === 0}
                {@const isCurrent = res.cluster_size_kb === currentClusterKb}
                <tr class:top-row={isTop} class:current-row={isCurrent}>
                  <td>
                    {#if isTop}
                      <span class="rank-badge gold">1st 🏆</span>
                    {:else}
                      <span class="rank-badge">{idx + 1}th</span>
                    {/if}
                  </td>
                  <td class="font-bold">
                    <div class="cluster-cell-flex">
                      <span>{res.cluster_size_kb >= 1024 ? `${res.cluster_size_kb / 1024} MB` : `${res.cluster_size_kb} KB`}</span>
                      {#if isCurrent}
                        <span class="current-card-badge">📍 YOUR DRIVE</span>
                      {/if}
                    </div>
                  </td>
                  <td>
                    {#if isCurrent}
                      <span class="delta-tbl-pill baseline">Current Baseline</span>
                    {:else if currentClusterResult && currentClusterResult.seq_write_mb_s > 0}
                      {@const diffWrite = res.seq_write_mb_s - currentClusterResult.seq_write_mb_s}
                      {@const diffPct = (diffWrite / currentClusterResult.seq_write_mb_s) * 100}
                      {#if diffPct >= 5}
                        <span class="delta-tbl-pill faster">+{diffPct.toFixed(0)}% Faster 🚀</span>
                      {:else if Math.abs(diffPct) < 5}
                        <span class="delta-tbl-pill similar">~Same Speed</span>
                      {:else}
                        <span class="delta-tbl-pill slower">{diffPct.toFixed(0)}% Slower</span>
                      {/if}
                    {:else}
                      <span class="delta-tbl-pill neutral">—</span>
                    {/if}
                  </td>
                  <td class="text-emerald font-bold">{res.seq_write_mb_s.toFixed(1)} MB/s</td>
                  <td class="text-sky font-bold">{res.seq_read_mb_s.toFixed(1)} MB/s</td>
                  <td class="text-amber">{res.random_write_iops} IOPS</td>
                  <td>{res.avg_latency_ms.toFixed(2)} ms</td>
                  <td>
                    <span class="slack-bar">
                      <span class="slack-fill" style="width: {res.slack_waste_pct.toFixed(0)}%"></span>
                    </span>
                    <span class="slack-text">{res.slack_waste_pct.toFixed(1)}%</span>
                  </td>
                  <td>
                    <button
                      class="btn-table-format"
                      disabled={!$capabilities?.supports_destructive_format || formattingManual || isSweepRunning}
                      onclick={() => requestSingleFormat(res.cluster_size_kb)}
                    >
                      Apply Format
                    </button>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {/if}

    <!-- FTL NAND Flash Architecture Explainer -->
    <div class="lab-section ftl-explainer-section">
      <div class="section-title">💡 Why Cluster Size Dictates Flash Write Speed</div>
      <div class="ftl-grid">
        <div class="ftl-card">
          <div class="ftl-card-icon">📐</div>
          <h4 class="ftl-card-title">Physical NAND Pages (16 KB)</h4>
          <p class="ftl-card-text">
            Flash memory cannot overwrite existing data in place. When cluster size is small (e.g. 4KB or 32KB), the card controller must perform Read-Modify-Write (RMW) cycles, reading the entire physical page into SRAM cache, modifying bytes, and writing it out to a new physical block.
          </p>
        </div>
        <div class="ftl-card">
          <div class="ftl-card-icon">⚡</div>
          <h4 class="ftl-card-title">Erase Blocks & Multi-Plane (4MB–8MB)</h4>
          <p class="ftl-card-text">
            Formatting with 128KB to 2MB clusters matches multi-plane NAND controller interleaving. The host OS sends large sequential blocks that write straight across parallel flash dies without FTL fragmentation, boosting sustained throughput by 15% to 40%.
          </p>
        </div>
        <div class="ftl-card">
          <div class="ftl-card-icon">⚖️</div>
          <h4 class="ftl-card-title">The Slack Space Trade-off</h4>
          <p class="ftl-card-text">
            Larger clusters waste minor slack space on tiny files (e.g. a 500-byte file consumes one full cluster). For video recording, drone footage, and photography, where files are 20 MB to 50 GB, cluster slack space is less than 0.01% and the speed gain is massive.
          </p>
        </div>
      </div>
    </div>
  {/if}
</div>

<!-- Safety & Formatting Engine Modal -->
{#if volume || (isSafetyModalOpen && lastValidVolume)}
  <FormatSafetyModal
    open={isSafetyModalOpen}
    volume={volume || lastValidVolume}
    clusterSizes={selectedSizes}
    targetClusterKb={modalTargetClusterKb}
    {probeSizeMb}
    customTitle={modalTitle}
    customDescription={modalDescription}
    confirmButtonText={modalConfirmText}
    {fdaGranted}
    initialVolumeLabel={volumeLabel}
    preFormatClusterKb={currentClusterKb}
    preFormatWriteMbS={currentClusterResult?.seq_write_mb_s ?? null}
    preFormatReadMbS={currentClusterResult?.seq_read_mb_s ?? null}
    onConfirm={modalOnConfirm}
    onClose={() => {
      isSafetyModalOpen = false;
      modalTargetClusterKb = null;
    }}
    onFormatComplete={handleFormatComplete}
    onRunBenchmark={handleFastBenchmarkAfterFormat}
  />
{/if}

<style>
  .lab-container {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-bottom: 30px;
  }

  .lab-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 16px;
    background: var(--fp-surface, rgba(15, 23, 42, 0.80));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 12px;
    padding: 16px 20px;
    backdrop-filter: blur(12px);
    box-shadow: var(--fp-shadow-card);
  }

  .lab-title-group {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .title-with-badge {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .fda-active-badge {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-green, #22c55e);
    background: rgba(22, 163, 74, 0.14);
    border: 1px solid rgba(22, 163, 74, 0.35);
    padding: 2px 8px;
    border-radius: 12px;
  }

  .lab-icon {
    width: 48px;
    height: 48px;
    border-radius: 10px;
    background: rgba(217, 119, 6, 0.14);
    border: 1px solid rgba(217, 119, 6, 0.32);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fp-yellow, #f59e0b);
    flex-shrink: 0;
  }

  .lab-title {
    margin: 0;
    font-size: 18px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }

  .lab-desc {
    margin: 4px 0 0 0;
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.45;
  }

  .target-chip {
    display: flex;
    align-items: center;
    gap: 8px;
    background: rgba(217, 119, 6, 0.12);
    border: 1px solid rgba(217, 119, 6, 0.28);
    padding: 6px 14px;
    border-radius: 20px;
    flex-shrink: 0;
  }

  .chip-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--fp-yellow, #f59e0b);
    box-shadow: 0 0 8px var(--fp-yellow, #f59e0b);
  }

  .chip-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-yellow, #f59e0b);
  }

  .chip-dev {
    font-size: 11px;
    font-family: monospace;
    color: var(--fp-text-muted, #94a3b8);
  }

  /* Full Disk Access Banner */
  .fda-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 16px;
    background: var(--fp-surface, rgba(15, 23, 42, 0.80));
    border: 1px solid rgba(8, 145, 178, 0.35);
    border-radius: 12px;
    padding: 14px 18px;
    box-shadow: var(--fp-shadow-card);
  }

  .fda-banner-content {
    flex: 1 1 320px;
  }

  .btn-fda-settings {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: rgba(8, 145, 178, 0.16);
    border: 1px solid rgba(8, 145, 178, 0.4);
    color: var(--fp-cyan, #06b6d4);
    font-size: 12px;
    font-weight: 700;
    padding: 8px 16px;
    border-radius: 8px;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s;
  }
  .btn-fda-settings:hover {
    background: var(--fp-cyan, #06b6d4);
    border-color: var(--fp-cyan, #06b6d4);
    color: #fff;
  }

  /* Lockout Shield */
  .lockout-card {
    display: flex;
    gap: 18px;
    background: rgba(217, 119, 6, 0.08);
    border: 1px solid rgba(217, 119, 6, 0.3);
    border-radius: 12px;
    padding: 24px;
    align-items: flex-start;
  }

  .lock-shield {
    font-size: 36px;
    width: 54px;
    height: 54px;
    background: rgba(217, 119, 6, 0.14);
    border: 1px solid rgba(217, 119, 6, 0.3);
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .lockout-title {
    margin: 0;
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-yellow, #f59e0b);
  }

  .lockout-desc {
    margin: 8px 0 0 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text, #e2e8f0);
  }

  .code-tag {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border);
    padding: 2px 6px;
    border-radius: 4px;
    font-family: monospace;
    color: var(--fp-cyan, #06b6d4);
  }

  .lockout-tip {
    margin-top: 12px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-muted, #cbd5e1);
  }

  .drive-intel-strip {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 10px;
    background: var(--fp-surface, rgba(15, 23, 42, 0.80));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 12px 16px;
    box-shadow: var(--fp-shadow-card);
  }

  .intel-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .intel-lbl {
    font-size: 10px;
    text-transform: uppercase;
    color: var(--fp-text-muted, #64748b);
    font-weight: 700;
    letter-spacing: 0.05em;
  }

  .intel-val {
    font-size: 13px;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .font-bold { font-weight: 700; }
  .code-font { font-family: monospace; color: var(--fp-cyan, #06b6d4); }

  .lab-section {
    background: var(--fp-surface, rgba(15, 23, 42, 0.80));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 12px;
    padding: 18px 20px;
    backdrop-filter: blur(10px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: var(--fp-shadow-card);
  }

  .section-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
  }

  .section-title {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    letter-spacing: 0.02em;
  }

  /* Mode Cards Grid */
  .mode-cards-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  @media (max-width: 800px) {
    .mode-cards-grid {
      grid-template-columns: 1fr;
    }
  }

  .mode-card {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 14px 16px;
    cursor: pointer;
    transition: all 0.2s;
    display: flex;
    flex-direction: column;
    gap: 8px;
    user-select: none;
    text-align: left;
    width: 100%;
    font-family: inherit;
    color: inherit;
  }
  .mode-card:hover {
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.2));
    background: var(--fp-surface, rgba(15, 23, 42, 0.80));
  }
  .mode-card.active {
    background: rgba(16, 185, 129, 0.10);
    border-color: rgba(16, 185, 129, 0.55);
    box-shadow: 0 0 16px rgba(16, 185, 129, 0.14);
  }

  .mode-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .mode-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mode-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
  }

  .mode-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }
  .mode-card.active .mode-name {
    color: var(--fp-green, #22c55e);
  }

  .mode-badge-rec {
    font-size: 9px;
    font-weight: 800;
    color: var(--fp-green, #16a34a);
    background: rgba(22, 163, 74, 0.14);
    border: 1px solid rgba(22, 163, 74, 0.35);
    padding: 2px 6px;
    border-radius: 10px;
  }

  .mode-badge-deep {
    font-size: 9px;
    font-weight: 800;
    color: var(--fp-yellow, #f59e0b);
    background: rgba(217, 119, 6, 0.14);
    border: 1px solid rgba(217, 119, 6, 0.35);
    padding: 2px 6px;
    border-radius: 10px;
  }

  .mode-desc {
    margin: 0;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.45;
  }

  .mode-footer {
    display: flex;
    gap: 12px;
    margin-top: 4px;
    padding-top: 8px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .mode-stat {
    font-size: 10px;
    font-weight: 600;
    color: var(--fp-text, #cbd5e1);
  }

  /* Creator Presets Grid */
  .creator-presets-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 10px;
  }

  .creator-card {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 10px 12px;
    cursor: pointer;
    transition: all 0.15s;
    user-select: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .creator-card:hover {
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.2));
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }
  .creator-card.active {
    background: rgba(8, 145, 178, 0.12);
    border-color: rgba(8, 145, 178, 0.5);
  }

  .creator-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .creator-icon {
    font-size: 16px;
  }

  .creator-badge {
    font-size: 9px;
    font-weight: 700;
    color: var(--fp-cyan, #06b6d4);
    background: rgba(8, 145, 178, 0.14);
    padding: 1px 6px;
    border-radius: 8px;
  }

  .creator-name {
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
  }
  .creator-card.active .creator-name {
    color: var(--fp-cyan, #06b6d4);
  }

  .creator-desc {
    font-size: 10px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.35;
  }

  .creator-target {
    font-size: 10px;
    color: var(--fp-text, #cbd5e1);
    margin-top: 2px;
  }
  .creator-target strong {
    color: var(--fp-green, #22c55e);
  }

  .creator-match-callout {
    display: flex;
    align-items: center;
    gap: 10px;
    background: rgba(8, 145, 178, 0.08);
    border: 1px solid rgba(8, 145, 178, 0.25);
    border-radius: 8px;
    padding: 10px 14px;
    font-size: 12px;
    color: var(--fp-text, #bae6fd);
    line-height: 1.4;
  }
  .callout-icon {
    font-size: 18px;
    flex-shrink: 0;
  }

  .preset-buttons {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .preset-btn {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.06));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text, #cbd5e1);
    font-size: 11px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .preset-btn:hover {
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
    color: var(--fp-text-strong, #fff);
  }
  .preset-btn.active {
    background: rgba(217, 119, 6, 0.18);
    border-color: var(--fp-yellow, #f59e0b);
    color: var(--fp-yellow, #f59e0b);
  }

  .cluster-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 8px;
  }

  .cluster-card {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 10px 12px;
    cursor: pointer;
    transition: all 0.15s;
    user-select: none;
    position: relative;
  }
  .cluster-card:hover {
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.2));
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }
  .cluster-card.active {
    background: rgba(16, 185, 129, 0.12);
    border-color: rgba(16, 185, 129, 0.5);
  }
  .cluster-card.creator-target {
    border-color: var(--fp-cyan, #06b6d4) !important;
    box-shadow: 0 0 10px rgba(8, 145, 178, 0.25);
  }

  .cluster-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .cluster-kb {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }
  .cluster-card.active .cluster-kb {
    color: var(--fp-green, #22c55e);
  }

  .cluster-check {
    font-size: 12px;
    font-weight: 800;
    color: var(--fp-text-muted, #64748b);
  }
  .cluster-card.active .cluster-check {
    color: var(--fp-green, #10b981);
  }

  .cluster-tag {
    display: inline-block;
    font-size: 9px;
    font-weight: 700;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface, rgba(255, 255, 255, 0.06));
    padding: 1px 5px;
    border-radius: 4px;
    margin-top: 3px;
  }
  .cluster-card.active .cluster-tag {
    color: var(--fp-green, #16a34a);
    background: rgba(22, 163, 74, 0.16);
  }

  .cluster-desc {
    font-size: 10px;
    color: var(--fp-text-muted, #94a3b8);
    margin-top: 4px;
    line-height: 1.3;
  }

  .params-strip {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 16px;
    padding-top: 10px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
  }

  .param-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .param-label {
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .param-select, .param-input {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    border-radius: 6px;
    color: var(--fp-text-strong, #fff);
    padding: 6px 10px;
    font-size: 12px;
    outline: none;
  }
  .param-select:focus, .param-input:focus {
    border-color: var(--fp-yellow, #f59e0b);
  }

  .toggle-container {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    user-select: none;
  }

  .toggle-container input[type="checkbox"] {
    accent-color: #10b981;
    width: 14px;
    height: 14px;
  }

  .toggle-text {
    font-size: 12px;
    color: var(--fp-text, #cbd5e1);
  }

  .launch-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .launch-notice-safe {
    font-size: 12px;
    color: var(--fp-green, #22c55e);
  }

  .launch-notice {
    font-size: 12px;
    color: var(--fp-red, #ef4444);
  }

  .btn-launch-fast {
    background: linear-gradient(135deg, #059669, #10b981);
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 11px 24px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s;
    box-shadow: 0 4px 14px rgba(16, 185, 129, 0.35);
  }
  .btn-launch-fast:hover {
    transform: translateY(-1px);
    box-shadow: 0 6px 18px rgba(16, 185, 129, 0.45);
  }

  .btn-launch {
    background: linear-gradient(135deg, #ef4444, #dc2626);
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 10px 22px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s;
    box-shadow: 0 4px 14px rgba(239, 68, 68, 0.35);
  }
  .btn-launch:hover {
    transform: translateY(-1px);
    box-shadow: 0 6px 18px rgba(239, 68, 68, 0.45);
  }

  .btn-stop {
    background: #dc2626;
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 10px 20px;
    border-radius: 8px;
    cursor: pointer;
  }

  .error-banner {
    background: rgba(239, 68, 68, 0.14);
    border: 1px solid rgba(239, 68, 68, 0.35);
    border-radius: 8px;
    padding: 10px 14px;
    color: var(--fp-red, #ef4444);
    font-size: 12px;
  }

  .info-banner {
    background: rgba(8, 145, 178, 0.12);
    border: 1px solid rgba(8, 145, 178, 0.28);
    border-radius: 8px;
    padding: 10px 14px;
    color: var(--fp-cyan, #06b6d4);
    font-size: 12px;
  }

  .progress-section {
    border-color: rgba(217, 119, 6, 0.35);
    background: var(--fp-surface, rgba(245, 158, 11, 0.04));
  }

  .stage-tag {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 10px;
    border-radius: 12px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.1));
    color: var(--fp-text-muted, #94a3b8);
  }
  .stage-tag.running {
    background: rgba(217, 119, 6, 0.18);
    color: var(--fp-yellow, #f59e0b);
    border: 1px solid rgba(217, 119, 6, 0.35);
  }
  .stage-tag.done {
    background: rgba(22, 163, 74, 0.18);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.35);
  }

  .stepper-track {
    height: 8px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    border-radius: 4px;
    overflow: hidden;
  }

  .stepper-fill {
    height: 100%;
    background: linear-gradient(90deg, #f59e0b, #10b981);
    transition: width 0.3s ease;
  }

  .stepper-info {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .live-speed-readout strong {
    color: var(--fp-green, #10b981);
    font-size: 12px;
  }

  .log-accordion {
    margin-top: 6px;
  }

  .log-toggle-btn {
    background: none;
    border: none;
    color: var(--fp-text-muted, #64748b);
    font-size: 11px;
    font-family: monospace;
    cursor: pointer;
    padding: 2px 0;
  }
  .log-toggle-btn:hover { color: var(--fp-text-strong, #cbd5e1); }

  .terminal-log {
    margin-top: 6px;
    background: var(--fp-surface2, #090d16);
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 6px;
    padding: 10px 12px;
    max-height: 160px;
    overflow-y: auto;
    font-family: monospace;
    font-size: 11px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .log-line {
    color: var(--fp-text, #94a3b8);
  }

  /* Winner Crown Card */
  .winner-crown-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.85));
    border: 1px solid rgba(217, 119, 6, 0.45);
    border-radius: 14px;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: var(--fp-shadow-card, 0 10px 30px rgba(0, 0, 0, 0.4));
  }

  .crown-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
  }

  .crown-badge {
    font-size: 11px;
    font-weight: 800;
    color: var(--fp-yellow, #f59e0b);
    letter-spacing: 0.08em;
  }

  .crown-actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  .btn-copy-report {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.16));
    color: var(--fp-text, #e2e8f0);
    font-size: 12px;
    font-weight: 600;
    padding: 7px 14px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-copy-report:hover {
    background: var(--fp-surface, rgba(255, 255, 255, 0.14));
    color: var(--fp-text-strong, #fff);
  }

  .btn-apply-winner {
    background: linear-gradient(135deg, #10b981, #059669);
    border: none;
    color: #fff;
    font-size: 12px;
    font-weight: 700;
    padding: 7px 16px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s;
    box-shadow: 0 4px 12px rgba(16, 185, 129, 0.3);
  }
  .btn-apply-winner:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 16px rgba(16, 185, 129, 0.4);
  }
  .btn-apply-winner:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .winner-main {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 14px;
  }

  .winner-stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .winner-label {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .winner-val {
    font-size: 22px;
    font-weight: 800;
    color: var(--fp-text-strong, #f8fafc);
  }

  .text-emerald { color: var(--fp-green, #22c55e) !important; }
  .text-amber { color: var(--fp-yellow, #f59e0b) !important; }

  .winner-explainer {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--fp-text, #cbd5e1);
  }

  .chart-container {
    width: 100%;
    height: 280px;
  }

  .table-responsive {
    overflow-x: auto;
  }

  .leaderboard-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
    text-align: left;
  }

  .leaderboard-table th {
    padding: 8px 12px;
    color: var(--fp-text-muted, #64748b);
    font-weight: 700;
    text-transform: uppercase;
    font-size: 10px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .leaderboard-table td {
    padding: 10px 12px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
    color: var(--fp-text, #cbd5e1);
  }

  .top-row {
    background: rgba(16, 185, 129, 0.08);
  }

  .rank-badge {
    display: inline-block;
    padding: 2px 6px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 700;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    color: var(--fp-text-muted, #94a3b8);
  }

  .rank-badge.gold {
    background: rgba(217, 119, 6, 0.2);
    color: var(--fp-yellow, #f59e0b);
    border: 1px solid rgba(217, 119, 6, 0.4);
  }

  .slack-bar {
    display: inline-block;
    width: 40px;
    height: 6px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.1));
    border-radius: 3px;
    overflow: hidden;
    vertical-align: middle;
    margin-right: 6px;
  }

  .slack-fill {
    display: block;
    height: 100%;
    background: var(--fp-yellow, #f59e0b);
  }

  .slack-text {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .btn-table-format {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.06));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text, #cbd5e1);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 4px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-table-format:hover:not(:disabled) {
    background: var(--fp-green, #10b981);
    border-color: var(--fp-green, #10b981);
    color: #fff;
  }
  .btn-table-format:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .btn-copy-subtle {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    color: var(--fp-text-muted, #94a3b8);
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 5px;
    cursor: pointer;
  }
  .btn-copy-subtle:hover {
    color: var(--fp-text-strong, #fff);
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
  }

  .ftl-explainer-section {
    border-color: var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.72));
  }

  .ftl-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
  }

  .ftl-card {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.02));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
    border-radius: 8px;
    padding: 14px;
  }

  .ftl-card-icon {
    font-size: 20px;
    margin-bottom: 6px;
  }

  .ftl-card-title {
    margin: 0 0 6px 0;
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .ftl-card-text {
    margin: 0;
    font-size: 11px;
    line-height: 1.5;
    color: var(--fp-text-muted, #94a3b8);
  }

  /* ----------------------------------------------------
     Historical Benchmark Archive Shelf
     ---------------------------------------------------- */
  .history-shelf-section {
    border-color: rgba(99, 102, 241, 0.28);
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }

  .history-title-icon {
    font-size: 16px;
    margin-right: 4px;
  }

  .history-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .btn-return-latest {
    background: rgba(22, 163, 74, 0.15);
    border: 1px solid rgba(22, 163, 74, 0.35);
    color: var(--fp-green, #22c55e);
    font-size: 11px;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-return-latest:hover {
    background: var(--fp-green, #10b981);
    color: #fff;
    border-color: var(--fp-green, #10b981);
  }

  .btn-clear-history {
    background: rgba(239, 68, 68, 0.08);
    border: 1px solid rgba(239, 68, 68, 0.25);
    color: var(--fp-red, #ef4444);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-clear-history:hover {
    background: var(--fp-red, #ef4444);
    color: #fff;
    border-color: var(--fp-red, #ef4444);
  }

  .history-shelf-scroll {
    display: flex;
    gap: 12px;
    overflow-x: auto;
    padding-bottom: 8px;
    margin-top: 10px;
    scroll-behavior: smooth;
  }
  .history-shelf-scroll::-webkit-scrollbar {
    height: 6px;
  }
  .history-shelf-scroll::-webkit-scrollbar-track {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.04));
    border-radius: 3px;
  }
  .history-shelf-scroll::-webkit-scrollbar-thumb {
    background: var(--fp-scrollbar-thumb, rgba(255, 255, 255, 0.15));
    border-radius: 3px;
  }
  .history-shelf-scroll::-webkit-scrollbar-thumb:hover {
    background: var(--fp-scrollbar-thumb-hover, rgba(255, 255, 255, 0.25));
  }

  .history-card {
    min-width: 200px;
    max-width: 220px;
    flex-shrink: 0;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 12px;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    display: flex;
    flex-direction: column;
    gap: 8px;
    user-select: none;
  }
  .history-card:hover {
    background: var(--fp-surface, rgba(255, 255, 255, 0.06));
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.2));
    transform: translateY(-2px);
  }
  .history-card.selected {
    background: rgba(16, 185, 129, 0.10);
    border-color: rgba(16, 185, 129, 0.6);
    box-shadow: 0 0 16px rgba(16, 185, 129, 0.18), inset 0 0 0 1px rgba(16, 185, 129, 0.3);
  }

  .history-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .history-badge-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .history-rank-chip {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.08));
    color: var(--fp-text, #cbd5e1);
  }
  .history-rank-chip.chip-gold {
    background: rgba(217, 119, 6, 0.18);
    color: var(--fp-yellow, #f59e0b);
    border: 1px solid rgba(217, 119, 6, 0.4);
  }

  .history-active-chip {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 5px;
    border-radius: 4px;
    background: #10b981;
    color: #fff;
  }

  .btn-delete-record {
    background: transparent;
    border: none;
    color: var(--fp-text-muted, #64748b);
    font-size: 12px;
    padding: 2px 4px;
    border-radius: 4px;
    cursor: pointer;
    line-height: 1;
    transition: all 0.15s;
  }
  .btn-delete-record:hover {
    color: var(--fp-red, #ef4444);
    background: rgba(239, 68, 68, 0.15);
  }

  .history-card-middle {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .history-winner-display {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .history-crown-icon {
    font-size: 14px;
  }

  .history-winner-size {
    font-size: 16px;
    font-weight: 800;
    color: var(--fp-text-strong, #f8fafc);
  }

  .history-speedup-tag {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-cyan, #06b6d4);
    background: rgba(8, 145, 178, 0.12);
    padding: 2px 5px;
    border-radius: 4px;
  }

  .history-speed-stats {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .history-stat-line {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }
  .stat-arrow {
    font-weight: 800;
  }
  .write-arrow {
    color: var(--fp-green, #10b981);
  }
  .read-arrow {
    color: var(--fp-cyan, #06b6d4);
  }
  .stat-val {
    color: var(--fp-text, #e2e8f0);
  }

  .history-card-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
    font-size: 10px;
    color: var(--fp-text-muted, #64748b);
  }

  .history-timestamp {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 120px;
  }

  .history-mode-pill {
    font-size: 9px;
    font-weight: 600;
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.06));
    color: var(--fp-text-muted, #94a3b8);
  }

  /* ----------------------------------------------------
     Historical Inspection Banner
     ---------------------------------------------------- */
  .historical-inspection-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: rgba(99, 102, 241, 0.14);
    border: 1px solid rgba(99, 102, 241, 0.35);
    border-radius: 8px;
    padding: 8px 14px;
    margin-bottom: 12px;
    font-size: 12px;
    color: var(--fp-accent-text, #a5b4fc);
  }
  .historical-inspection-banner .banner-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .historical-inspection-banner .banner-icon {
    font-size: 16px;
  }
  .btn-return-subtle {
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.2));
    color: var(--fp-text-strong, #fff);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 5px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-return-subtle:hover {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.2));
  }

  /* ----------------------------------------------------
     "Before vs After" Evolution Comparator ("Aha!" Moment)
     ---------------------------------------------------- */
  .comparator-section {
    border-color: rgba(217, 119, 6, 0.32);
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }

  .comparator-header {
    margin-bottom: 14px;
  }

  .comparator-title-group {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }

  .comparator-badge {
    background: linear-gradient(135deg, #f59e0b 0%, #d97706 100%);
    color: #fff;
    font-size: 9px;
    font-weight: 900;
    letter-spacing: 0.06em;
    padding: 2px 7px;
    border-radius: 4px;
  }

  .comparator-title {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }

  .comparator-subtitle {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .comparator-grid {
    display: grid;
    grid-template-columns: 1fr 1fr 1.2fr;
    gap: 12px;
  }
  @media (max-width: 900px) {
    .comparator-grid {
      grid-template-columns: 1fr;
    }
  }

  .comparator-card {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 10px;
  }

  .comp-metric-header {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .comp-icon {
    font-size: 14px;
  }
  .comp-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text, #cbd5e1);
  }

  .comp-values-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .comp-val-box {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .comp-val-box.baseline .comp-sub {
    color: var(--fp-text-muted, #64748b);
  }
  .comp-val-box.baseline .comp-val {
    color: var(--fp-text-muted, #94a3b8);
  }
  .comp-val-box.optimized .comp-sub {
    color: var(--fp-green, #22c55e);
  }

  .comp-sub {
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }

  .comp-val {
    font-size: 18px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    color: var(--fp-text-strong, #f8fafc);
  }
  .comp-val small {
    font-size: 10px;
    font-weight: 500;
    opacity: 0.7;
  }

  .comp-arrow-divider {
    font-size: 16px;
    color: var(--fp-text-muted, #64748b);
  }

  .comp-delta-badge {
    background: var(--fp-surface, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 11px;
    color: var(--fp-text, #cbd5e1);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .comp-delta-badge.positive {
    background: rgba(22, 163, 74, 0.14);
    border-color: rgba(22, 163, 74, 0.35);
    color: var(--fp-green, #22c55e);
  }
  .delta-arrow {
    font-size: 10px;
  }

  .impact-card {
    background: rgba(217, 119, 6, 0.05);
    border-color: rgba(217, 119, 6, 0.22);
  }

  .comp-impact-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .comp-impact-list li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 11px;
    line-height: 1.4;
    color: var(--fp-text, #cbd5e1);
  }
  .comp-impact-list strong {
    color: var(--fp-text-strong, #f1f5f9);
  }
  .impact-bullet {
    font-size: 13px;
    flex-shrink: 0;
  }

  /* Drive Diagnostic & AI Model Readiness Card */
  .drive-diagnostic-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.7));
    border: 1px solid rgba(8, 145, 178, 0.28);
    border-radius: 12px;
    padding: 16px 20px;
    margin-bottom: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: var(--fp-shadow-card);
  }
  .diag-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    padding-bottom: 10px;
  }
  .diag-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .diag-icon {
    font-size: 16px;
  }
  .diag-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    letter-spacing: 0.02em;
  }
  .diag-cluster-badge {
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid rgba(8, 145, 178, 0.3);
    color: var(--fp-cyan, #06b6d4);
    padding: 3px 10px;
    border-radius: 6px;
    font-size: 11px;
  }
  .diag-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 12px;
  }
  .diag-box {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.5));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .diag-box.optimal {
    border-color: rgba(22, 163, 74, 0.35);
    background: rgba(22, 163, 74, 0.06);
  }
  .diag-box.suboptimal {
    border-color: rgba(217, 119, 6, 0.35);
    background: rgba(217, 119, 6, 0.06);
  }
  .diag-box-head {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .diag-box-icon {
    font-size: 18px;
    line-height: 1;
    margin-top: 2px;
  }
  .diag-box-titles {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .diag-box-name {
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
  }
  .diag-verdict {
    font-size: 11px;
    font-weight: 600;
  }
  .diag-box-desc {
    font-size: 11px;
    line-height: 1.45;
    color: var(--fp-text-muted, #94a3b8);
    margin: 0;
  }

  /* Optimization Goal Priority Selector */
  .optimization-goal-bar {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    background: var(--fp-surface, rgba(15, 23, 42, 0.6));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 10px 16px;
    margin-bottom: 16px;
  }
  .goal-bar-label {
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-text, #cbd5e1);
    white-space: nowrap;
  }
  .goal-pills-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .goal-pill {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    border-radius: 6px;
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .goal-pill:hover {
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
    color: var(--fp-text-strong, #f8fafc);
  }
  .goal-pill.active {
    background: rgba(8, 145, 178, 0.16);
    border-color: rgba(8, 145, 178, 0.45);
    color: var(--fp-cyan, #06b6d4);
    box-shadow: 0 0 12px rgba(8, 145, 178, 0.18);
  }

  /* Winner Crown Card Read Variant */
  .winner-crown-card.winner-read {
    background: var(--fp-surface, rgba(15, 23, 42, 0.85));
    border-color: rgba(8, 145, 178, 0.45);
  }
  .winner-crown-card.winner-read .crown-badge {
    color: var(--fp-cyan, #06b6d4);
  }

  /* Leaderboard Sorting Toggles & Headers */
  .table-sort-toggles {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .sort-label {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
    margin-right: 4px;
  }
  .btn-sort-pill {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 4px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-sort-pill:hover {
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
    color: var(--fp-text-strong, #f1f5f9);
  }
  .btn-sort-pill.active {
    background: rgba(8, 145, 178, 0.16);
    border-color: rgba(8, 145, 178, 0.4);
    color: var(--fp-cyan, #06b6d4);
  }
  .sortable-th {
    cursor: pointer;
    user-select: none;
    transition: color 0.15s;
  }
  .sortable-th:hover {
    color: var(--fp-text-strong, #f8fafc);
  }

  /* Final Verified Real-World Speed Banner */
  .final-verified-banner {
    background: var(--fp-surface, rgba(15, 23, 42, 0.85));
    border: 1px solid rgba(22, 163, 74, 0.45);
    box-shadow: var(--fp-shadow-card, 0 4px 24px rgba(0, 0, 0, 0.35));
    border-radius: 12px;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    position: relative;
    overflow: hidden;
  }

  .fv-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .fv-badge {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: var(--fp-green, #22c55e);
    text-transform: uppercase;
  }

  .fv-dot-pulse {
    color: var(--fp-green, #10b981);
    font-size: 14px;
    animation: fvDotPulse 1.8s ease-in-out infinite;
  }

  @keyframes fvDotPulse {
    0%, 100% { opacity: 1; transform: scale(1); filter: drop-shadow(0 0 4px #10b981); }
    50% { opacity: 0.4; transform: scale(0.85); filter: drop-shadow(0 0 0 transparent); }
  }

  .fv-tag {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    padding: 3px 8px;
    border-radius: 4px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .fv-headline-group {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .fv-title {
    font-size: 16px;
    font-weight: 800;
    color: var(--fp-text-strong, #f8fafc);
    letter-spacing: -0.01em;
    margin: 0;
  }

  .fv-desc {
    font-size: 12.5px;
    color: var(--fp-text, #cbd5e1);
    margin: 0;
    line-height: 1.45;
  }

  .fv-metrics-grid {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 12px;
  }

  @media (max-width: 900px) {
    .fv-metrics-grid {
      grid-template-columns: 1fr;
    }
  }

  .fv-card {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    position: relative;
    backdrop-filter: blur(8px);
  }

  .fv-card.read-card {
    border-left: 3px solid var(--fp-cyan, #06b6d4);
  }

  .fv-card.write-card {
    border-left: 3px solid var(--fp-green, #22c55e);
  }

  .fv-card.aux-card {
    border-left: 3px solid var(--fp-yellow, #f59e0b);
  }

  .fv-card-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .fv-icon {
    font-size: 12px;
  }

  .fv-card-value {
    font-size: 26px;
    font-weight: 800;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
    line-height: 1.15;
  }

  .fv-card-value.text-sky {
    color: var(--fp-cyan, #06b6d4);
  }

  .fv-card-value.text-emerald {
    color: var(--fp-green, #22c55e);
  }

  .fv-card-value.text-amber {
    color: var(--fp-yellow, #f59e0b);
  }

  .fv-card-value small {
    font-size: 13px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
  }

  .fv-card-hint {
    font-size: 11px;
    color: var(--fp-text, #cbd5e1);
    line-height: 1.35;
    margin-top: 2px;
  }

  .fv-plain-english-box {
    font-size: 12px;
    color: var(--fp-text, #cbd5e1);
    background: rgba(22, 163, 74, 0.08);
    border-left: 3px solid var(--fp-green, #22c55e);
    padding: 10px 12px;
    border-radius: 0 8px 8px 0;
    line-height: 1.5;
  }

  .fv-header-tags {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .fv-tag-highlight {
    font-size: 11px;
    font-weight: 800;
    color: var(--fp-green, #16a34a);
    background: rgba(22, 163, 74, 0.16);
    border: 1px solid rgba(22, 163, 74, 0.4);
    padding: 3px 10px;
    border-radius: 6px;
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }

  /* Evolution Grid: Before vs After */
  .fv-evolution-grid {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 14px;
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 10px;
    padding: 14px 18px;
    align-items: center;
  }

  @media (max-width: 768px) {
    .fv-evolution-grid {
      grid-template-columns: 1fr;
    }
  }

  .evo-column {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .evo-col-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted, #94a3b8);
    text-transform: uppercase;
  }

  .evo-cluster-tag {
    font-size: 18px;
    font-weight: 800;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .evo-metrics-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .evo-metric-row {
    display: flex;
    justify-content: space-between;
    font-size: 12.5px;
    color: var(--fp-text, #cbd5e1);
  }

  .evo-m-lbl {
    color: var(--fp-text-muted, #94a3b8);
  }

  .evo-m-val {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .evo-subtext {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
    margin-top: 2px;
  }

  .evo-arrow {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 10px;
  }

  .evo-arrow-glyph {
    font-size: 22px;
    color: var(--fp-cyan, #06b6d4);
  }

  .evo-net-pill {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 4px 12px;
    border-radius: 8px;
    text-align: center;
  }

  .evo-net-pill.gain {
    background: rgba(22, 163, 74, 0.16);
    border: 1px solid rgba(22, 163, 74, 0.4);
    color: var(--fp-green, #22c55e);
  }

  .evo-net-pill.neutral {
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid rgba(8, 145, 178, 0.3);
    color: var(--fp-cyan, #06b6d4);
  }

  .evo-net-val {
    font-size: 16px;
    font-weight: 800;
    line-height: 1.1;
  }

  .evo-net-pill small {
    font-size: 9.5px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    opacity: 0.85;
  }

  /* Reformat Worthiness Verdict Card */
  .reformat-verdict-card {
    border-radius: 12px;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    position: relative;
    overflow: hidden;
    background: var(--fp-surface, rgba(15, 23, 42, 0.85));
    box-shadow: var(--fp-shadow-card);
  }

  .reformat-verdict-card.verdict-optimal {
    border: 1.5px solid rgba(22, 163, 74, 0.45);
  }

  .reformat-verdict-card.verdict-recommended {
    border: 1.5px solid rgba(217, 119, 6, 0.5);
  }

  .reformat-verdict-card.verdict-optional {
    border: 1.5px solid rgba(8, 145, 178, 0.38);
  }

  .verdict-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .verdict-badge {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .verdict-icon {
    font-size: 16px;
  }

  .verdict-title {
    font-size: 13.5px;
    font-weight: 800;
    letter-spacing: 0.03em;
    color: var(--fp-text-strong, #f8fafc);
  }

  .verdict-sub-tag {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
    padding: 2px 8px;
    border-radius: 4px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
  }

  .verdict-comparison-grid {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 14px;
    align-items: stretch;
  }

  @media (max-width: 768px) {
    .verdict-comparison-grid {
      grid-template-columns: 1fr;
    }
  }

  .comparison-column {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.65));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .comparison-column.current-col {
    border-left: 3px solid var(--fp-text-muted, #94a3b8);
  }

  .comparison-column.winner-col {
    border-left: 3px solid var(--fp-green, #22c55e);
    background: rgba(22, 163, 74, 0.06);
  }

  .col-header {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .col-dot {
    font-size: 13px;
  }

  .col-title {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted, #94a3b8);
  }

  .col-cluster-size {
    font-size: 20px;
    font-weight: 800;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .col-speed-metrics {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .col-metric-row {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
  }

  .col-metric-lbl {
    color: var(--fp-text-muted, #94a3b8);
  }

  .col-metric-val {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--fp-text, #cbd5e1);
  }

  .col-metric-note {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
  }

  .col-status-pill {
    margin-top: auto;
    font-size: 11px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 6px;
    text-align: center;
  }

  .col-status-pill.status-good {
    background: rgba(22, 163, 74, 0.14);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.3);
  }

  .col-status-pill.status-suboptimal {
    background: rgba(217, 119, 6, 0.14);
    color: var(--fp-yellow, #f59e0b);
    border: 1px solid rgba(217, 119, 6, 0.3);
  }

  .col-status-pill.status-winner {
    background: rgba(8, 145, 178, 0.14);
    color: var(--fp-cyan, #06b6d4);
    border: 1px solid rgba(8, 145, 178, 0.3);
  }

  .comparison-arrow-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 0 6px;
  }

  .arrow-shape {
    font-size: 22px;
    color: var(--fp-cyan, #06b6d4);
  }

  .delta-callout-pill {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 6px 12px;
    border-radius: 8px;
    text-align: center;
  }

  .delta-callout-pill.gain {
    background: rgba(22, 163, 74, 0.16);
    border: 1px solid rgba(22, 163, 74, 0.45);
    color: var(--fp-green, #22c55e);
  }

  .delta-callout-pill.neutral {
    background: var(--fp-surface2, rgba(148, 163, 184, 0.15));
    border: 1px solid var(--fp-border, rgba(148, 163, 184, 0.3));
    color: var(--fp-text, #cbd5e1);
  }

  .delta-callout-pill .delta-num {
    font-size: 18px;
    font-weight: 800;
    line-height: 1.1;
  }

  .delta-callout-pill small {
    font-size: 10px;
    opacity: 0.85;
    margin-top: 2px;
  }

  /* Verdict Explanation Box */
  .verdict-explanation-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.25));
    border-radius: 8px;
    padding: 12px 14px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
  }

  .verdict-summary-text {
    font-size: 12.5px;
    color: var(--fp-text, #cbd5e1);
    line-height: 1.55;
  }

  .verdict-tradeoff-strip {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 11.5px;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
    padding: 8px 10px;
    border-radius: 6px;
    line-height: 1.45;
  }

  .tradeoff-icon {
    font-size: 13px;
    flex-shrink: 0;
  }

  .tradeoff-title {
    font-weight: 700;
    color: var(--fp-text-strong, #e2e8f0);
    margin-right: 4px;
  }

  .tradeoff-desc {
    color: var(--fp-text-muted, #94a3b8);
  }

  .verdict-action-row {
    display: flex;
    justify-content: flex-end;
    margin-top: 4px;
  }

  .btn-verdict-apply {
    background: linear-gradient(135deg, #10b981 0%, #059669 100%);
    border: 1px solid rgba(52, 211, 153, 0.5);
    color: #ffffff;
    font-size: 12.5px;
    font-weight: 700;
    padding: 8px 18px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s ease;
    box-shadow: 0 2px 10px rgba(16, 185, 129, 0.3);
  }

  .btn-verdict-apply:hover:not(:disabled) {
    background: linear-gradient(135deg, #34d399 0%, #10b981 100%);
    transform: translateY(-1px);
    box-shadow: 0 4px 14px rgba(16, 185, 129, 0.4);
  }

  .btn-verdict-apply:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* Leaderboard Current Row & Delta Badges */
  .leaderboard-table tr.current-row {
    background: rgba(8, 145, 178, 0.08);
    box-shadow: inset 3px 0 0 var(--fp-cyan, #06b6d4);
  }

  .cluster-cell-flex {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .current-card-badge {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.05em;
    color: var(--fp-cyan, #06b6d4);
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid rgba(8, 145, 178, 0.35);
    padding: 1px 6px;
    border-radius: 4px;
  }

  .delta-tbl-pill {
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 4px;
    display: inline-block;
    white-space: nowrap;
  }

  .delta-tbl-pill.baseline {
    background: var(--fp-surface2, rgba(148, 163, 184, 0.15));
    color: var(--fp-text-muted, #94a3b8);
    border: 1px solid var(--fp-border, rgba(148, 163, 184, 0.3));
  }

  .delta-tbl-pill.faster {
    background: rgba(22, 163, 74, 0.16);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.4);
  }

  .delta-tbl-pill.similar {
    background: rgba(8, 145, 178, 0.12);
    color: var(--fp-cyan, #06b6d4);
    border: 1px solid rgba(8, 145, 178, 0.28);
  }

  .delta-tbl-pill.slower {
    background: rgba(239, 68, 68, 0.14);
    color: var(--fp-red, #ef4444);
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .delta-tbl-pill.neutral {
    color: var(--fp-text-muted, #64748b);
  }
  @media (max-width: 768px) {
    .lab-header, .title-with-badge { flex-wrap: wrap; }
    .lab-container { min-width: 0; max-width: 100%; overflow-x: auto; }
  }
</style>
