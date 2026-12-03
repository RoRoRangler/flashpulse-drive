<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { WearLevelingSimResult, WearBlockState } from "./types";

  let selectedAlgorithm = $state<"none" | "dynamic" | "global_static">("global_static");
  let totalWrites = $state(240);
  let isStreaming = $state(false);
  let streamInterval: any = null;
  let loading = $state(false);
  let hoveredBlock = $state<WearBlockState | null>(null);

  let simResult = $state<WearLevelingSimResult | null>(null);

  async function runSimulation(algo = selectedAlgorithm, writes = totalWrites) {
    loading = true;
    try {
      simResult = await invoke<WearLevelingSimResult>("simulate_wear_leveling", {
        algorithm: algo,
        totalWrites: writes,
      });
    } catch (e) {
      console.error("Failed to run wear leveling simulation:", e);
    } finally {
      loading = false;
    }
  }

  function changeAlgorithm(algo: "none" | "dynamic" | "global_static") {
    selectedAlgorithm = algo;
    runSimulation(algo, totalWrites);
  }

  function addWrites(amount: number) {
    totalWrites = Math.min(10000, totalWrites + amount);
    runSimulation(selectedAlgorithm, totalWrites);
  }

  function resetSim() {
    stopStream();
    totalWrites = 0;
    runSimulation(selectedAlgorithm, 0);
  }

  function toggleStream() {
    if (isStreaming) {
      stopStream();
    } else {
      isStreaming = true;
      streamInterval = setInterval(() => {
        if (totalWrites >= 5000) {
          stopStream();
          return;
        }
        totalWrites += 20;
        runSimulation(selectedAlgorithm, totalWrites);
      }, 350);
    }
  }

  function stopStream() {
    isStreaming = false;
    if (streamInterval) {
      clearInterval(streamInterval);
      streamInterval = null;
    }
  }

  onMount(() => {
    runSimulation("global_static", 240);
  });

  onDestroy(() => {
    stopStream();
  });

  function getBlockColor(block: WearBlockState, maxPe: number): string {
    if (block.is_bad) return "#ef4444";
    if (block.is_overprovisioned) return "rgba(168, 85, 247, 0.45)";
    if (block.pe_cycles === 0) {
      return block.is_cold_data ? "rgba(59, 130, 246, 0.45)" : "rgba(255, 255, 255, 0.08)";
    }
    const ratio = Math.min(1, block.pe_cycles / Math.max(1, maxPe));
    if (ratio < 0.25) return "rgba(34, 197, 94, 0.55)";
    if (ratio < 0.55) return "rgba(234, 179, 8, 0.65)";
    if (ratio < 0.8) return "rgba(249, 115, 22, 0.75)";
    return "rgba(239, 68, 68, 0.85)";
  }
</script>

<div class="wear-sim-card">
  <div class="sim-header">
    <div class="header-left">
      <div class="badge-row">
        <span class="badge-lab">FTL Silicon Simulation</span>
        <span class="badge-algo">{simResult?.algorithm ?? "Global Static"}</span>
      </div>
      <h3 class="sim-title">NAND Wear-Leveling Matrix & P/E Cycle Equalizer</h3>
      <p class="sim-subtitle">
        Watch how the card's embedded ARM controller prevents premature die death by proactively shuffling cold archival files onto fatigued blocks.
      </p>
    </div>

    <!-- Algorithm Selector Pill Tabs -->
    <div class="algo-tabs" role="tablist">
      <button
        type="button"
        role="tab"
        aria-selected={selectedAlgorithm === "none"}
        class="tab-btn"
        class:active={selectedAlgorithm === "none"}
        onclick={() => changeAlgorithm("none")}
      >
        ❌ No Wear Leveling
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={selectedAlgorithm === "dynamic"}
        class="tab-btn"
        class:active={selectedAlgorithm === "dynamic"}
        onclick={() => changeAlgorithm("dynamic")}
      >
        ⚡ Dynamic Only
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={selectedAlgorithm === "global_static"}
        class="tab-btn"
        class:active={selectedAlgorithm === "global_static"}
        onclick={() => changeAlgorithm("global_static")}
      >
        ✨ Global Static (ARM FTL)
      </button>
    </div>
  </div>

  <!-- Realtime Matrix & Metrics Layout -->
  <div class="sim-body">
    <!-- Left: 64-Block NAND Grid -->
    <div class="grid-pane">
      <div class="grid-legend">
        <span class="legend-item"><span class="dot cold"></span> Cold File (Archival)</span>
        <span class="legend-item"><span class="dot low"></span> Low P/E</span>
        <span class="legend-item"><span class="dot med"></span> Mid P/E</span>
        <span class="legend-item"><span class="dot high"></span> High P/E</span>
        <span class="legend-item"><span class="dot op"></span> Over-Provisioned</span>
        <span class="legend-item"><span class="dot bad"></span> Bad/Retired</span>
      </div>

      <div class="nand-grid" class:pulsing={isStreaming}>
        {#if simResult}
          {#each simResult.blocks as block}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="nand-cell"
              class:bad={block.is_bad}
              class:cold={block.is_cold_data}
              class:op={block.is_overprovisioned}
              style="background: {getBlockColor(block, simResult.max_block_pe)};"
              onmouseenter={() => (hoveredBlock = block)}
              onmouseleave={() => (hoveredBlock = null)}
            >
              <span class="cell-id">#{block.block_id}</span>
              <span class="cell-pe">{block.pe_cycles}</span>
            </div>
          {/each}
        {/if}
      </div>

      <!-- Live Hover Detail Bar -->
      <div class="hover-bar">
        {#if hoveredBlock}
          <div class="hover-info animate-fade">
            <span class="hover-tag">Block #{hoveredBlock.block_id}</span>
            <span class="hover-cycles"><strong>{hoveredBlock.pe_cycles}</strong> P/E Cycles</span>
            <span class="hover-state">
              {#if hoveredBlock.is_bad}
                ⚠️ RETIRED (Exceeded Dielectric Endurance)
              {:else if hoveredBlock.is_overprovisioned}
                🛡️ FTL Reserve Block (Wear Spare)
              {:else if hoveredBlock.is_cold_data}
                ❄️ Stagnant Cold Data (Untouched Photo/OS)
              {:else}
                🔥 Dynamic Read/Write Target
              {/if}
            </span>
          </div>
        {:else}
          <span class="hover-hint">Hover any of the 64 flash blocks to inspect its individual P/E fatigue level</span>
        {/if}
      </div>
    </div>

    <!-- Right: Physics & Endurance Stats -->
    <div class="stats-pane">
      <div class="stat-card">
        <span class="stat-label">TOTAL HOST WRITES</span>
        <span class="stat-value">{totalWrites.toLocaleString()}</span>
        <span class="stat-sub">Sectors committed to flash pool</span>
      </div>

      <div class="stat-grid-2">
        <div class="stat-subcard">
          <span class="stat-sublabel">WEAR DEVIATION (σ)</span>
          <span
            class="stat-subval"
            style="color: {simResult && simResult.std_dev_pe < 10 ? '#22c55e' : simResult && simResult.std_dev_pe < 35 ? '#f59e0b' : '#ef4444'}"
          >
            {simResult ? simResult.std_dev_pe.toFixed(1) : "—"}
          </span>
          <span class="stat-subnote">Lower = flatter, healthier wear</span>
        </div>

        <div class="stat-subcard">
          <span class="stat-sublabel">PEAK BLOCK CYCLES</span>
          <span class="stat-subval warning">{simResult?.max_block_pe ?? 0}</span>
          <span class="stat-subnote">Worn block ceiling</span>
        </div>
      </div>

      <div class="stat-card highlight">
        <span class="stat-label">PROJECTED WRITE ENDURANCE</span>
        <span class="stat-value text-accent">
          {simResult ? (simResult.projected_lifespan_writes / 1000).toFixed(0) + "k Writes" : "—"}
        </span>
        <span class="stat-sub">
          {#if selectedAlgorithm === "none"}
            ⚠️ 4× Premature Death: Metadata tables burn out fast.
          {:else if selectedAlgorithm === "dynamic"}
            ⚡ 44× Endurance: Free blocks shared, cold files stranded.
          {:else}
            ✨ 60× Maximum Longevity: 100% of physical silicon utilized!
          {/if}
        </span>
      </div>

      <!-- Interactive Controls -->
      <div class="sim-controls">
        <button type="button" class="btn-ctrl" onclick={() => addWrites(25)} disabled={isStreaming}>
          +25 Writes
        </button>
        <button type="button" class="btn-ctrl" onclick={() => addWrites(100)} disabled={isStreaming}>
          +100 Writes
        </button>
        <button
          type="button"
          class="btn-stream"
          class:active={isStreaming}
          onclick={toggleStream}
        >
          {isStreaming ? "⏸ Pause Stream" : "▶ Auto-Stream"}
        </button>
        <button type="button" class="btn-reset" onclick={resetSim}>
          ↺ Reset
        </button>
      </div>

      <!-- Scientific Takeaway -->
      <div class="sim-explanation">
        <p>{simResult?.explanation}</p>
      </div>
    </div>
  </div>
</div>

<style>
  .wear-sim-card {
    background: rgba(15, 23, 42, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 14px;
    padding: 20px;
    margin: 16px 0;
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
  }

  .sim-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    flex-wrap: wrap;
    gap: 16px;
    margin-bottom: 20px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding-bottom: 16px;
  }

  .badge-row {
    display: flex;
    gap: 8px;
    margin-bottom: 6px;
  }

  .badge-lab, .badge-algo {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 3px 8px;
    border-radius: 4px;
  }

  .badge-lab {
    background: rgba(99, 102, 241, 0.2);
    color: #a5b4fc;
    border: 1px solid rgba(99, 102, 241, 0.4);
  }

  .badge-algo {
    background: rgba(56, 189, 248, 0.18);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.35);
  }

  .sim-title {
    font-size: 16px;
    font-weight: 800;
    color: #ffffff;
    margin: 0 0 4px;
  }

  .sim-subtitle {
    font-size: 12px;
    color: #94a3b8;
    max-width: 600px;
    margin: 0;
    line-height: 1.4;
  }

  .algo-tabs {
    display: flex;
    gap: 6px;
    background: rgba(0, 0, 0, 0.35);
    padding: 4px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .tab-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 11px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .tab-btn:hover {
    color: #ffffff;
    background: rgba(255, 255, 255, 0.05);
  }

  .tab-btn.active {
    background: #3b82f6;
    color: #ffffff;
    box-shadow: 0 2px 8px rgba(59, 130, 246, 0.4);
  }

  .sim-body {
    display: grid;
    grid-template-columns: 1.2fr 1fr;
    gap: 20px;
  }

  @media (max-width: 900px) {
    .sim-body {
      grid-template-columns: 1fr;
    }
  }

  .grid-pane {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .grid-legend {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 10px;
    color: #94a3b8;
    background: rgba(0, 0, 0, 0.25);
    padding: 8px 12px;
    border-radius: 6px;
  }

  .legend-item {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }

  .dot.cold { background: rgba(59, 130, 246, 0.7); }
  .dot.low { background: rgba(34, 197, 94, 0.7); }
  .dot.med { background: rgba(234, 179, 8, 0.7); }
  .dot.high { background: rgba(249, 115, 22, 0.85); }
  .dot.op { background: rgba(168, 85, 247, 0.7); }
  .dot.bad { background: #ef4444; }

  .nand-grid {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 6px;
    background: rgba(0, 0, 0, 0.35);
    padding: 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .nand-cell {
    aspect-ratio: 1;
    border-radius: 6px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    font-size: 10px;
    cursor: crosshair;
    transition: transform 0.15s ease, box-shadow 0.15s ease;
    border: 1px solid rgba(255, 255, 255, 0.1);
  }

  .nand-cell:hover {
    transform: scale(1.15);
    z-index: 10;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.6);
    border-color: #ffffff;
  }

  .nand-cell.op {
    border: 1.5px dashed rgba(192, 132, 252, 0.6);
  }

  .nand-cell.bad {
    animation: cellDeath 1s infinite alternate;
  }

  @keyframes cellDeath {
    from { opacity: 0.7; }
    to { opacity: 1; filter: drop-shadow(0 0 6px #ef4444); }
  }

  .cell-id {
    font-size: 8px;
    color: rgba(255, 255, 255, 0.5);
    font-family: monospace;
  }

  .cell-pe {
    font-size: 11px;
    font-weight: 800;
    color: #ffffff;
    font-family: monospace;
  }

  .hover-bar {
    min-height: 38px;
    background: rgba(0, 0, 0, 0.35);
    border-radius: 6px;
    padding: 8px 12px;
    display: flex;
    align-items: center;
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .hover-hint {
    font-size: 11px;
    color: #64748b;
    font-style: italic;
  }

  .hover-info {
    display: flex;
    gap: 12px;
    align-items: center;
    font-size: 11px;
    color: #e2e8f0;
  }

  .hover-tag {
    font-weight: 800;
    color: #38bdf8;
    font-family: monospace;
  }

  .hover-state {
    color: #a5b4fc;
  }

  .stats-pane {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .stat-card {
    background: rgba(0, 0, 0, 0.3);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 10px;
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .stat-card.highlight {
    border-color: rgba(56, 189, 248, 0.3);
    background: rgba(56, 189, 248, 0.08);
  }

  .stat-label {
    font-size: 10px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #94a3b8;
  }

  .stat-value {
    font-size: 22px;
    font-weight: 800;
    color: #ffffff;
    font-family: monospace;
  }

  .stat-value.text-accent {
    color: #38bdf8;
  }

  .stat-sub {
    font-size: 11px;
    color: #94a3b8;
  }

  .stat-grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .stat-subcard {
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .stat-sublabel {
    font-size: 9px;
    font-weight: 700;
    color: #94a3b8;
  }

  .stat-subval {
    font-size: 18px;
    font-weight: 800;
    font-family: monospace;
    color: #ffffff;
  }

  .stat-subval.warning {
    color: #f59e0b;
  }

  .stat-subnote {
    font-size: 9px;
    color: #64748b;
  }

  .sim-controls {
    display: flex;
    gap: 8px;
    margin-top: 4px;
    flex-wrap: wrap;
  }

  .btn-ctrl, .btn-stream, .btn-reset {
    font-size: 11px;
    font-weight: 700;
    padding: 8px 14px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
    border: 1px solid transparent;
  }

  .btn-ctrl {
    background: rgba(255, 255, 255, 0.08);
    color: #ffffff;
    border-color: rgba(255, 255, 255, 0.1);
  }

  .btn-ctrl:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.15);
  }

  .btn-stream {
    background: #3b82f6;
    color: #ffffff;
  }

  .btn-stream:hover {
    background: #2563eb;
  }

  .btn-stream.active {
    background: #f59e0b;
  }

  .btn-reset {
    background: transparent;
    color: #94a3b8;
    border-color: rgba(255, 255, 255, 0.1);
  }

  .btn-reset:hover {
    color: #ffffff;
    border-color: rgba(255, 255, 255, 0.2);
  }

  .sim-explanation {
    background: rgba(0, 0, 0, 0.25);
    border-left: 3px solid #3b82f6;
    padding: 10px 14px;
    border-radius: 6px;
    font-size: 11px;
    line-height: 1.45;
    color: #cbd5e1;
    margin-top: 4px;
  }

  .sim-explanation p {
    margin: 0;
  }

  .animate-fade {
    animation: fadeIn 0.2s ease-in-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(2px); }
    to { opacity: 1; transform: translateY(0); }
  }
</style>
