<script lang="ts">
  import RetroDriveLoader from "./RetroDriveLoader.svelte";
import { mechanics, type DriveMechanicId, type HistoricalMechanic } from "./retroStorageData";

  let {
    isOpen = $bindable(false),
  }: {
    isOpen: boolean;
  } = $props();

  // Active category filter
  let categoryFilter = $state<"all" | "early" | "magnetic" | "hybrid" | "enterprise">("all");

  // Selected era ID
  let selectedId = $state<DriveMechanicId>("ramac");
  let simSpeed = $state<number>(1); // 0.5, 1, 2

  const filteredMechanics = $derived.by(() => {
    if (categoryFilter === "all") return mechanics;
    if (categoryFilter === "early") return mechanics.filter(m => m.category === "early");
    if (categoryFilter === "magnetic") return mechanics.filter(m => m.category === "magnetic" || m.category === "optical");
    if (categoryFilter === "hybrid") return mechanics.filter(m => m.category === "hybrid");
    if (categoryFilter === "enterprise") return mechanics.filter(m => m.category === "enterprise");
    return mechanics;
  });

  const currentMechanic = $derived.by(() => {
    const found = mechanics.find(m => m.id === selectedId);
    return found || mechanics[2]; // Default to RAMAC
  });

  const currentIndex = $derived(mechanics.findIndex(m => m.id === currentMechanic.id));

  function selectEra(id: DriveMechanicId) {
    selectedId = id;
  }

  function setCategory(cat: "all" | "early" | "magnetic" | "hybrid" | "enterprise") {
    categoryFilter = cat;
    const available = cat === "all" ? mechanics : mechanics.filter(m => {
      if (cat === "early") return m.category === "early";
      if (cat === "magnetic") return m.category === "magnetic" || m.category === "optical";
      if (cat === "hybrid") return m.category === "hybrid";
      if (cat === "enterprise") return m.category === "enterprise";
      return true;
    });
    if (available.length > 0 && !available.some(m => m.id === selectedId)) {
      selectedId = available[0].id;
    }
  }

  function nextEra() {
    const nextIdx = (currentIndex + 1) % mechanics.length;
    selectedId = mechanics[nextIdx].id;
  }

  function prevEra() {
    const prevIdx = (currentIndex - 1 + mechanics.length) % mechanics.length;
    selectedId = mechanics[prevIdx].id;
  }

  function toggleSpeed() {
    if (simSpeed === 1) simSpeed = 2;
    else if (simSpeed === 2) simSpeed = 0.5;
    else simSpeed = 1;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!isOpen) return;
    if (e.key === "Escape") {
      isOpen = false;
    } else if (e.key === "ArrowRight" || e.key === "ArrowDown" || e.key === "]") {
      e.preventDefault();
      nextEra();
    } else if (e.key === "ArrowLeft" || e.key === "ArrowUp" || e.key === "[") {
      e.preventDefault();
      prevEra();
    } else if (e.key === " ") {
      e.preventDefault();
      toggleSpeed();
    } else if (e.key >= "1" && e.key <= "9") {
      const idx = parseInt(e.key, 10) - 1;
      if (idx < mechanics.length) {
        selectedId = mechanics[idx].id;
      }
    } else if (e.key === "0") {
      if (mechanics.length >= 10) {
        selectedId = mechanics[9].id;
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="museum-backdrop" onclick={(e) => { if (e.target === e.currentTarget) isOpen = false; }}>
    <div class="museum-card" onclick={(e) => e.stopPropagation()}>

      <!-- Museum Header -->
      <div class="museum-header">
        <div class="header-left">
          <div class="museum-logo-icon">🏛️</div>
          <div>
            <div class="museum-pretitle">PHYSICAL STORAGE ARCHIVE & MECHANICAL KINEMATICS MUSEUM</div>
            <h2 class="museum-title">The Mechanical Drive Museum (1944–2026)</h2>
            <p class="museum-desc">
              Explore the physical machines that stored human knowledge: from spinning platters and vacuum tape to DRAM cache buffers, SSHD hybrids, and Helium OptiNAND.
            </p>
          </div>
        </div>
        <button class="modal-close-btn" onclick={() => isOpen = false} title="Close Museum (Esc)">✕</button>
      </div>

      <!-- Category Filter Pills & Speed Controls -->
      <div class="filter-and-controls-bar">
        <div class="category-pills">
          <button
            class="filter-pill"
            class:active={categoryFilter === "all"}
            onclick={() => setCategory("all")}
          >
            All Eras ({mechanics.length})
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "early"}
            onclick={() => setCategory("early")}
          >
            📜 Early Mechanical & Core (1944–1953)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "magnetic"}
            onclick={() => setCategory("magnetic")}
          >
            💽 Magnetic Platters & Tape (1956–1982)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "hybrid"}
            onclick={() => setCategory("hybrid")}
          >
            ⚡ Hybrid Disks, DRAM & Flash (1995–2010)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "enterprise"}
            onclick={() => setCategory("enterprise")}
          >
            🚀 Modern Helium & Dual Actuators (2022+)
          </button>
        </div>

        <div class="speed-controls">
          <span class="speed-label">Kinematics:</span>
          <button
            class="speed-btn"
            class:active={simSpeed === 0.5}
            onclick={() => simSpeed = 0.5}
            title="0.5x Slow-Motion (Observe mechanical linkage)"
          >
            0.5× Slow
          </button>
          <button
            class="speed-btn"
            class:active={simSpeed === 1}
            onclick={() => simSpeed = 1}
            title="1x Real-Time Speed"
          >
            1× Real
          </button>
          <button
            class="speed-btn"
            class:active={simSpeed === 2}
            onclick={() => simSpeed = 2}
            title="2x High Speed"
          >
            2× Fast
          </button>
        </div>
      </div>

      <!-- Historical Timeline Selector Strip (Horizontally Scrollable) -->
      <div class="timeline-strip-container">
        <div class="timeline-strip">
          {#each filteredMechanics as era, index}
            <button
              class="timeline-node"
              class:active={selectedId === era.id}
              onclick={() => selectEra(era.id)}
              style="--node-accent: {era.accentColor};"
              title="{era.title} ({era.year})"
            >
              <div class="node-year-badge">{era.year}</div>
              <div class="node-title-row">
                <span class="node-category-tag">{era.badgeLabel}</span>
              </div>
              <div class="node-name">{era.title}</div>
              <div class="node-rpm font-mono">{era.rpmOrSpeed}</div>
              {#if selectedId === era.id}
                <div class="active-indicator-bar" style="background: {era.accentColor};"></div>
              {/if}
            </button>
          {/each}
        </div>
      </div>

      <!-- Main Display Stage -->
      <div class="museum-stage-wrapper">
        <!-- Stage Left: Hero SVG Viewer & Plaque -->
        <div class="stage-left">
          <div class="hero-viewer-card" style="--mech-accent: {currentMechanic.accentColor};">
            <div class="hero-viewer-header">
              <span class="hero-epoch-badge" style="background: {currentMechanic.accentColor}22; color: {currentMechanic.accentColor}; border: 1px solid {currentMechanic.accentColor}44;">
                {currentMechanic.era}
              </span>
              <span class="hero-hotkey-hint">Press 1-0 or ← → to switch</span>
            </div>

            <!-- The Hero Loader Animated SVG Component with Kinematics Dock & Acoustic Profile -->
            <div class="hero-svg-canvas">
              <RetroDriveLoader
                size="hero"
                mechanicId={currentMechanic.id}
                playbackSpeed={simSpeed}
                showPlaque={false}
                interactive={true}
                label={null}
              />
            </div>

            <!-- Mini Technical Caption -->
            <div class="hero-caption">
              <div class="caption-title">{currentMechanic.title}</div>
              <div class="caption-subtitle">{currentMechanic.subtitle}</div>
              <div class="caption-specs font-mono">{currentMechanic.specs}</div>
            </div>
          </div>
        </div>

        <!-- Stage Right: Curatorial Deep-Dive & Physics Architecture -->
        <div class="stage-right">
          <div class="curatorial-scroll-container">

            <!-- Evolutionary Breakthrough Card -->
            <div class="curatorial-card">
              <div class="card-tag" style="color: {currentMechanic.accentColor};">
                💡 WHY THIS MECHANICAL INNOVATION HAPPENED
              </div>
              <h3 class="card-headline">{currentMechanic.transitionDriver}</h3>
              <p class="curatorial-body">
                {currentMechanic.curatorialNote}
              </p>
            </div>

            <!-- Full Engineering Specifications Matrix -->
            <div class="curatorial-card">
              <div class="card-tag">📊 PHYSICAL SPECIFICATIONS MATRIX</div>
              <div class="specs-grid">
                <div class="spec-row">
                  <span class="spec-k">Year Introduced</span>
                  <span class="spec-v font-mono">{currentMechanic.year}</span>
                </div>
                {#if currentMechanic.inventor}
                  <div class="spec-row">
                    <span class="spec-k">Inventor / Lead</span>
                    <span class="spec-v highlight-cyan">{currentMechanic.inventor}</span>
                  </div>
                {/if}
                {#if currentMechanic.patentOrLab}
                  <div class="spec-row">
                    <span class="spec-k">Patent / Laboratory</span>
                    <span class="spec-v">{currentMechanic.patentOrLab}</span>
                  </div>
                {/if}
                <div class="spec-row">
                  <span class="spec-k">Rotational / Media Speed</span>
                  <span class="spec-v font-mono highlight">{currentMechanic.rpmOrSpeed}</span>
                </div>
                {#if currentMechanic.acousticSignature}
                  <div class="spec-row">
                    <span class="spec-k">Acoustic Signature</span>
                    <span class="spec-v font-mono highlight-purple">{currentMechanic.acousticSignature}</span>
                  </div>
                {/if}
                <div class="spec-row">
                  <span class="spec-k">Seek Technology</span>
                  <span class="spec-v">{currentMechanic.seekTech}</span>
                </div>
                <div class="spec-row">
                  <span class="spec-k">Areal / Storage Density</span>
                  <span class="spec-v font-mono">{currentMechanic.density}</span>
                </div>
                <div class="spec-row">
                  <span class="spec-k">Max Sustained Bandwidth</span>
                  <span class="spec-v font-mono highlight-green">{currentMechanic.transferRate}</span>
                </div>
                <div class="spec-row">
                  <span class="spec-k">Power Consumption</span>
                  <span class="spec-v font-mono">{currentMechanic.powerDraw}</span>
                </div>
              </div>
            </div>

            <!-- Comparison: Physical Media vs Modern Solid-State Flash -->
            <div class="curatorial-card comparison-section">
              <div class="card-tag">🔬 EVOLUTIONARY LEAP TO MODERN SILICON</div>
              <div class="comparison-grid">
                <div class="comp-col past">
                  <div class="comp-header">THEN ({currentMechanic.year})</div>
                  <div class="comp-stat">
                    <span class="c-label">Access Latency:</span>
                    <span class="c-val">{currentMechanic.rpmOrSpeed.includes("0 RPM") ? "6 μs" : (currentMechanic.year < 1970 ? "600 ms" : (currentMechanic.year < 2000 ? "8.5 ms" : "0.1 ms (Cached)"))}</span>
                  </div>
                  <div class="comp-stat">
                    <span class="c-label">Moving Hardware:</span>
                    <span class="c-val">{currentMechanic.year === 1953 ? "Woven copper wires" : "Motors, platters, voice coils"}</span>
                  </div>
                  <div class="comp-stat">
                    <span class="c-label">Wear Mechanism:</span>
                    <span class="c-val">{currentMechanic.year === 1982 && currentMechanic.id === "optical" ? "Laser diode degradation" : "Bearing wear & head contact"}</span>
                  </div>
                </div>

                <div class="comp-col now">
                  <div class="comp-header">NOW (2026 Silicon Flash)</div>
                  <div class="comp-stat">
                    <span class="c-label">Access Latency:</span>
                    <span class="c-val highlight-cyan">0.025 ms (Microseconds)</span>
                  </div>
                  <div class="comp-stat">
                    <span class="c-label">Moving Hardware:</span>
                    <span class="c-val highlight-green">0 moving parts (Solid-State)</span>
                  </div>
                  <div class="comp-stat">
                    <span class="c-label">Wear Mechanism:</span>
                    <span class="c-val highlight-purple">Dielectric SiO₂ lattice fatigue</span>
                  </div>
                </div>
              </div>
            </div>

            <!-- Archival Curatorial Anecdote -->
            <div class="archival-anecdote-box" style="border-left: 3px solid {currentMechanic.accentColor};">
              <div class="quote-header">
                <span class="quote-icon">📜</span>
                <span class="quote-title">ARCHIVAL HISTORICAL ANECDOTE</span>
              </div>
              <p class="quote-text">
                “{currentMechanic.anecdote}”
              </p>
            </div>

          </div>
        </div>
      </div>

      <!-- Museum Footer -->
      <div class="museum-footer">
        <div class="museum-footer-left">
          <span class="footer-badge">10 HISTORICAL ERAS</span>
          <span class="footer-hint">Use <strong>← / →</strong> or <strong>1-0</strong> to navigate eras · <strong>Space</strong> for speed</span>
        </div>
        <button class="museum-close-action" onclick={() => isOpen = false}>Return to App</button>
      </div>

    </div>
  </div>
{/if}

<style>
  .museum-backdrop {
    position: fixed;
    inset: 0;
    z-index: 100000;
    background: rgba(6, 9, 18, 0.88);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    animation: museumFade 0.2s ease-out;
  }

  @keyframes museumFade {
    from { opacity: 0; transform: scale(0.98); }
    to { opacity: 1; transform: scale(1); }
  }

  .museum-card {
    background: #0f172a;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 18px;
    width: 100%;
    max-width: 1080px;
    height: 90vh;
    min-height: 600px;
    max-height: 840px;
    display: flex;
    flex-direction: column;
    box-shadow: 0 24px 72px rgba(0, 0, 0, 0.8), 0 0 32px rgba(99, 102, 241, 0.15);
    overflow: hidden;
  }

  /* Header */
  .museum-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    padding: 18px 24px 14px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    background: rgba(15, 23, 42, 0.95);
    flex-shrink: 0;
  }

  .header-left {
    display: flex;
    gap: 16px;
    align-items: flex-start;
  }

  .museum-logo-icon {
    font-size: 28px;
    line-height: 1;
    background: rgba(245, 158, 11, 0.15);
    border: 1px solid rgba(245, 158, 11, 0.3);
    padding: 8px;
    border-radius: 10px;
  }

  .museum-pretitle {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: #f59e0b;
    margin-bottom: 2px;
  }

  .museum-title {
    font-size: 20px;
    font-weight: 700;
    color: #f8fafc;
    margin: 0 0 4px;
    letter-spacing: -0.01em;
  }

  .museum-desc {
    font-size: 12px;
    color: #94a3b8;
    margin: 0;
    line-height: 1.4;
  }

  .modal-close-btn {
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
    color: #94a3b8;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    font-size: 16px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s ease;
  }
  .modal-close-btn:hover {
    background: rgba(255, 255, 255, 0.15);
    color: #ffffff;
  }

  /* Filter and Kinematics Controls Bar */
  .filter-and-controls-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 24px;
    background: rgba(15, 23, 42, 0.7);
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    gap: 12px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }

  .category-pills {
    display: flex;
    gap: 6px;
    overflow-x: auto;
  }

  .filter-pill {
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #94a3b8;
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
    white-space: nowrap;
  }
  .filter-pill:hover {
    color: #f1f5f9;
    background: rgba(255, 255, 255, 0.1);
  }
  .filter-pill.active {
    background: rgba(99, 102, 241, 0.2);
    border-color: rgba(99, 102, 241, 0.5);
    color: #a5b4fc;
    font-weight: 600;
  }

  .speed-controls {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .speed-label {
    font-size: 11px;
    color: #64748b;
    margin-right: 4px;
  }

  .speed-btn {
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #94a3b8;
    padding: 3px 8px;
    border-radius: 4px;
    font-size: 10px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .speed-btn:hover {
    color: #fff;
  }
  .speed-btn.active {
    background: rgba(56, 189, 248, 0.2);
    border-color: #38bdf8;
    color: #38bdf8;
    font-weight: 600;
  }

  /* Timeline Strip Selector */
  .timeline-strip-container {
    background: rgba(11, 17, 33, 0.9);
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding: 10px 24px;
    overflow-x: auto;
    flex-shrink: 0;
  }

  .timeline-strip {
    display: flex;
    gap: 10px;
    min-width: max-content;
  }

  .timeline-node {
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    cursor: pointer;
    transition: all 0.18s ease;
    min-width: 140px;
    position: relative;
    overflow: hidden;
    text-align: left;
  }

  .timeline-node:hover {
    background: rgba(255, 255, 255, 0.07);
    border-color: rgba(255, 255, 255, 0.18);
    transform: translateY(-2px);
  }

  .timeline-node.active {
    background: rgba(255, 255, 255, 0.09);
    border-color: var(--node-accent, #6366f1);
    box-shadow: 0 0 16px rgba(0, 0, 0, 0.5), inset 0 0 12px rgba(255, 255, 255, 0.04);
  }

  .node-year-badge {
    font-size: 11px;
    font-weight: 700;
    color: var(--node-accent, #94a3b8);
  }

  .node-title-row {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .node-category-tag {
    font-size: 8px;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.04em;
    background: rgba(255, 255, 255, 0.06);
    color: #94a3b8;
    padding: 1px 4px;
    border-radius: 3px;
  }

  .node-name {
    font-size: 11px;
    font-weight: 600;
    color: #f1f5f9;
    white-space: nowrap;
  }

  .node-rpm {
    font-size: 9px;
    color: #64748b;
  }

  .active-indicator-bar {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 3px;
    border-radius: 3px 3px 0 0;
  }

  /* Main Stage Area */
  .museum-stage-wrapper {
    display: grid;
    grid-template-columns: 460px 1fr;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  /* Stage Left: Hero SVG Viewer */
  .stage-left {
    padding: 16px 20px;
    border-right: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    background: radial-gradient(circle at center, rgba(30, 41, 59, 0.4) 0%, rgba(15, 23, 42, 0.8) 100%);
    overflow-y: auto;
  }

  .hero-viewer-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    max-width: 420px;
    background: rgba(15, 23, 42, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 14px;
    padding: 16px;
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.5);
  }

  .hero-viewer-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    margin-bottom: 12px;
  }

  .hero-epoch-badge {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 4px;
    text-transform: uppercase;
  }

  .hero-hotkey-hint {
    font-size: 10px;
    color: #64748b;
  }

  .hero-svg-canvas {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 200px;
  }

  .hero-caption {
    width: 100%;
    text-align: left;
    margin-top: 14px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    padding-top: 12px;
  }

  .caption-title {
    font-size: 15px;
    font-weight: 700;
    color: #f8fafc;
  }

  .caption-subtitle {
    font-size: 11px;
    color: #94a3b8;
    margin-bottom: 6px;
  }

  .caption-specs {
    font-size: 10px;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.08);
    border: 1px solid rgba(56, 189, 248, 0.18);
    padding: 4px 8px;
    border-radius: 4px;
  }

  /* Stage Right: Curatorial Deep-Dive */
  .stage-right {
    overflow-y: auto;
    padding: 20px 24px;
    background: rgba(15, 23, 42, 0.4);
  }

  .curatorial-scroll-container {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 600px;
  }

  .curatorial-card {
    background: rgba(255, 255, 255, 0.025);
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 12px;
    padding: 16px;
  }

  .card-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: #94a3b8;
    text-transform: uppercase;
    margin-bottom: 6px;
  }

  .card-headline {
    font-size: 14px;
    font-weight: 700;
    color: #f8fafc;
    margin: 0 0 8px;
    line-height: 1.4;
  }

  .curatorial-body {
    font-size: 12px;
    color: #cbd5e1;
    line-height: 1.55;
    margin: 0;
  }

  /* Specs Matrix */
  .specs-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .spec-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 4px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    font-size: 11px;
  }
  .spec-row:last-child {
    border-bottom: none;
  }

  .spec-k {
    color: #94a3b8;
  }

  .spec-v {
    color: #e2e8f0;
    font-weight: 500;
  }
  .spec-v.highlight {
    color: #f59e0b;
    font-weight: 600;
  }
  .spec-v.highlight-green {
    color: #4ade80;
    font-weight: 600;
  }

  /* Comparison Grid */
  .comparison-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    margin-top: 8px;
  }

  .comp-col {
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .comp-col.now {
    border-color: rgba(56, 189, 248, 0.25);
    background: rgba(56, 189, 248, 0.03);
  }

  .comp-header {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: #94a3b8;
    margin-bottom: 2px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    padding-bottom: 4px;
  }
  .comp-col.now .comp-header {
    color: #38bdf8;
  }

  .comp-stat {
    display: flex;
    flex-direction: column;
    font-size: 10px;
  }

  .c-label {
    color: #64748b;
  }
  .c-val {
    color: #e2e8f0;
    font-weight: 600;
  }
  .highlight-cyan { color: #38bdf8; }
  .highlight-green { color: #4ade80; }
  .highlight-purple { color: #c084fc; }

  /* Archival Anecdote */
  .archival-anecdote-box {
    background: rgba(0, 0, 0, 0.35);
    border-radius: 0 8px 8px 0;
    padding: 12px 14px;
  }

  .quote-header {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }

  .quote-icon { font-size: 12px; }
  .quote-title {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: #94a3b8;
  }

  .quote-text {
    font-size: 11px;
    font-style: italic;
    color: #e2e8f0;
    line-height: 1.5;
    margin: 0;
  }

  /* Footer */
  .museum-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 24px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    background: rgba(15, 23, 42, 0.95);
    flex-shrink: 0;
  }

  .museum-footer-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .footer-badge {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: rgba(245, 158, 11, 0.15);
    color: #f59e0b;
    border: 1px solid rgba(245, 158, 11, 0.3);
    padding: 2px 6px;
    border-radius: 4px;
  }

  .footer-hint {
    font-size: 11px;
    color: #64748b;
  }

  .museum-close-action {
    background: var(--flashpulse-accent, #6366f1);
    color: #ffffff;
    border: none;
    border-radius: 6px;
    padding: 6px 14px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: opacity 0.15s ease;
  }
  .museum-close-action:hover {
    opacity: 0.9;
  }

  @media (max-width: 860px) {
    .museum-stage-wrapper {
      grid-template-columns: 1fr;
      overflow-y: auto;
    }
    .stage-left {
      border-right: none;
      border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    }
  }
</style>
