<script lang="ts">
  import RetroDriveLoader from "./RetroDriveLoader.svelte";
  import { mechanics, type DriveMechanicId, type HistoricalMechanic } from "./retroStorageData";

  type MuseumCategory = "all" | "early" | "magnetic" | "hybrid" | "enterprise";

  function mechanicsForCategory(category: MuseumCategory) {
    if (category === "all") return mechanics;
    return mechanics.filter(
      (era) => era.category === category || (category === "magnetic" && era.category === "optical"),
    );
  }

  function accessLatency(era: HistoricalMechanic) {
    if (era.rpmOrSpeed.includes("0 RPM")) return "6 μs";
    if (era.year < 1970) return "600 ms";
    if (era.year < 2000) return "8.5 ms";
    return "0.1 ms (Cached)";
  }

  let {
    isOpen = $bindable(false),
  }: {
    isOpen: boolean;
  } = $props();

  // Active category filter
  let categoryFilter = $state<MuseumCategory>("all");

  // Selected era ID
  let selectedId = $state<DriveMechanicId>("ramac");
  let simSpeed = $state<number>(1); // 0.5, 1, 2

  const filteredMechanics = $derived(mechanicsForCategory(categoryFilter));

  const currentMechanic = $derived.by(() => {
    const found = mechanics.find(m => m.id === selectedId);
    return found || mechanics[2]; // Default to RAMAC
  });

  const currentIndex = $derived(mechanics.findIndex(m => m.id === currentMechanic.id));

  function selectEra(id: DriveMechanicId) {
    selectedId = id;
  }

  function setCategory(cat: MuseumCategory) {
    categoryFilter = cat;
    const available = mechanicsForCategory(cat);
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
    <div class="museum-card" role="dialog" aria-modal="true" aria-labelledby="museum-title" tabindex="-1" onclick={(e) => e.stopPropagation()}>

      <!-- Museum Header -->
      <div class="museum-header">
        <div class="header-left">
          <div class="museum-logo-icon">🏛️</div>
          <div>
            <div class="museum-pretitle">PHYSICAL STORAGE ARCHIVE & MECHANICAL KINEMATICS MUSEUM</div>
            <h2 id="museum-title" class="museum-title">The Mechanical Drive Museum (1944–2026)</h2>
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
            aria-pressed={categoryFilter === "all"}
            onclick={() => setCategory("all")}
          >
            All Eras ({mechanics.length})
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "early"}
            aria-pressed={categoryFilter === "early"}
            onclick={() => setCategory("early")}
          >
            📜 Early Mechanical & Core (1944–1953)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "magnetic"}
            aria-pressed={categoryFilter === "magnetic"}
            onclick={() => setCategory("magnetic")}
          >
            💽 Magnetic Platters & Tape (1956–1982)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "hybrid"}
            aria-pressed={categoryFilter === "hybrid"}
            onclick={() => setCategory("hybrid")}
          >
            ⚡ Hybrid Disks, DRAM & Flash (1995–2010)
          </button>
          <button
            class="filter-pill"
            class:active={categoryFilter === "enterprise"}
            aria-pressed={categoryFilter === "enterprise"}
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
            aria-pressed={simSpeed === 0.5}
            onclick={() => simSpeed = 0.5}
            title="0.5x Slow-Motion (Observe mechanical linkage)"
          >
            0.5× Slow
          </button>
          <button
            class="speed-btn"
            class:active={simSpeed === 1}
            aria-pressed={simSpeed === 1}
            onclick={() => simSpeed = 1}
            title="1x Real-Time Speed"
          >
            1× Real
          </button>
          <button
            class="speed-btn"
            class:active={simSpeed === 2}
            aria-pressed={simSpeed === 2}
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
              aria-pressed={selectedId === era.id}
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
                    <span class="c-val">{accessLatency(currentMechanic)}</span>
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

<style lang="postcss">
  @import "./retro-museum/retroMuseum.css";
</style>
